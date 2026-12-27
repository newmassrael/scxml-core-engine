// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// End-to-end probe for `sce-codegen verify-generator`, and for what the
// binary may carry besides the digest it checks (the section on what the
// build hands the compiler, below).
//
// The unit tests beside `generator_witness.rs` pin the digest's algebra.
// This target pins the thing that actually decides whether the check is
// worth having: that the *real binary*, invoked the way a build system
// invokes it, says yes to a tree it was built from and no to one it was
// not.
//
// That distinction is not academic here. The previous attempt at this
// check passed a two-way probe locally and still had to be reverted the
// same day, because the probe never crossed the boundary the check lives
// on: the tree arrives on a build machine through `rsync -rlpgoD
// --checksum`, without `-t`, so every file's mtime is rewritten and every
// source looks newer than the binary. A timestamp comparison refused every
// remote configure for a generator that was current.
//
// So the probe below moves the tree instead of editing it in place: it
// copies the witness set to a different prefix — which is what the
// transfer does — and asserts the verdict does not change. Then it edits
// one byte and asserts it does. A check that only ever ran against the
// checkout it was built in could pass the second half and still be the
// same defect.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

mod common;

use sce_build::generator_witness::Scope;

fn sce_codegen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

struct Verdict {
    status: i32,
    stderr: String,
}

impl Verdict {
    /// The `code` of the single NDJSON record, or `None` on success.
    fn code(&self) -> Option<String> {
        let line = self.stderr.lines().find(|l| l.starts_with('{'))?;
        let key = "\"code\":\"";
        let start = line.find(key)? + key.len();
        let rest = &line[start..];
        Some(rest[..rest.find('"')?].to_string())
    }
}

fn verify_generator(root: &Path) -> Verdict {
    let out = Command::new(sce_codegen_bin())
        .arg("verify-generator")
        .arg("--root")
        .arg(root)
        .arg("--error-format=json")
        .output()
        .expect("sce-codegen runs");
    Verdict {
        status: out.status.code().expect("no signal"),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

/// Copy the witness set — and only the witness set — into `dest`.
///
/// Deliberately not a copy of the whole repository: a witness that
/// silently depended on a file outside its declared set would still pass
/// against a full copy. Reproducing exactly what
/// `generator_witness::WITNESS_FILES` and `WITNESS_TREES` name is what
/// makes a green verdict here evidence that the declared set is the real
/// one.
fn stage_witness_set(dest: &Path) {
    let src = repo_root();
    for file in sce_build::generator_witness::WITNESS_FILES {
        let to = dest.join(file);
        std::fs::create_dir_all(to.parent().expect("witness member has a parent"))
            .expect("create parent");
        std::fs::copy(src.join(file), &to).unwrap_or_else(|e| panic!("copy {file}: {e}"));
    }
    for tree in sce_build::generator_witness::WITNESS_TREES {
        copy_tree(&src.join(tree), &dest.join(tree));
    }
}

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("create dir");
    for entry in std::fs::read_dir(from).expect("read dir") {
        let entry = entry.expect("dir entry");
        let path = entry.path();
        let target = to.join(entry.file_name());
        if entry.file_type().expect("file type").is_dir() {
            copy_tree(&path, &target);
        } else {
            std::fs::copy(&path, &target).expect("copy file");
        }
    }
}

/// The binary under test was built by cargo from this checkout moments
/// ago, so it must agree with it. A red here means the embedded digest is
/// not being refreshed when sources change — the failure mode that makes
/// the whole check refuse correct builds.
#[test]
fn the_binary_agrees_with_the_tree_it_was_built_from() {
    let verdict = verify_generator(&repo_root());
    assert_eq!(
        verdict.status, 0,
        "a freshly built generator was called stale: {}",
        verdict.stderr
    );
    assert!(
        verdict.stderr.is_empty(),
        "success must be silent — this runs on every configure: {}",
        verdict.stderr
    );
}

/// The boundary the previous attempt died on, stated as a test.
///
/// Same bytes, different prefix, no mtime relationship preserved — which
/// is what arrives on a build machine. The verdict must be identical to
/// the one taken in the original checkout.
#[test]
fn the_same_bytes_at_a_different_prefix_are_still_fresh() {
    let scratch = tempfile::tempdir().expect("scratch dir");
    stage_witness_set(scratch.path());

    let verdict = verify_generator(scratch.path());
    assert_eq!(
        verdict.status, 0,
        "the witness read something outside its declared set, or read the \
         checkout location into the digest: {}",
        verdict.stderr
    );
}

/// The other direction: one byte of one generator source, changed after
/// the binary was built. This is the actual field failure — a tree whose
/// sources are current, generating with a binary that predates them.
#[test]
fn a_source_edit_the_binary_predates_is_refused() {
    let scratch = tempfile::tempdir().expect("scratch dir");
    stage_witness_set(scratch.path());
    assert_eq!(
        verify_generator(scratch.path()).status,
        0,
        "the staged copy must start out fresh, or the edit below proves nothing"
    );

    let edited = scratch.path().join("sce-build/src/generator_witness.rs");
    let mut bytes = std::fs::read(&edited).expect("read a staged source");
    bytes.extend_from_slice(b"\n// one byte the binary never saw\n");
    std::fs::write(&edited, &bytes).expect("write a staged source");

    let verdict = verify_generator(scratch.path());
    assert_eq!(
        verdict.status, 20,
        "an edited generator source did not refuse: {}",
        verdict.stderr
    );
    assert_eq!(
        verdict.code().as_deref(),
        Some("cli/generator-source-drift"),
        "wrong code on stderr: {}",
        verdict.stderr
    );
    assert!(
        verdict
            .stderr
            .contains("cargo build --bin sce-codegen --features cli -p sce-build"),
        "the refusal must carry the command that repairs it: {}",
        verdict.stderr
    );
}

/// Deletion rather than edit. A source file that vanishes is the direction
/// an edit-only probe cannot reach, and it is the one a partial transfer
/// produces.
#[test]
fn a_deleted_source_is_refused() {
    let scratch = tempfile::tempdir().expect("scratch dir");
    stage_witness_set(scratch.path());
    std::fs::remove_file(scratch.path().join("sce-build/src/generator_witness.rs"))
        .expect("remove a staged source");

    let verdict = verify_generator(scratch.path());
    assert_eq!(
        verdict.status, 20,
        "a deleted generator source did not refuse: {}",
        verdict.stderr
    );
    assert_eq!(
        verdict.code().as_deref(),
        Some("cli/generator-source-drift")
    );
}

/// A tree with no witness in it is not a tree that disagrees. Reporting it
/// as drift would send the reader to rebuild against something that was
/// never the problem — the misattribution this repository has paid for
/// three times in gates that could not run.
#[test]
fn a_tree_without_the_witness_set_is_unverifiable_not_stale() {
    let scratch = tempfile::tempdir().expect("scratch dir");
    stage_witness_set(scratch.path());
    std::fs::remove_file(scratch.path().join("Cargo.lock")).expect("remove the lock");

    let verdict = verify_generator(scratch.path());
    assert_eq!(
        verdict.status, 20,
        "a tree missing a witness member was accepted: {}",
        verdict.stderr
    );
    assert_eq!(
        verdict.code().as_deref(),
        Some("cli/generator-source-unverifiable"),
        "an unreadable tree was reported as drift: {}",
        verdict.stderr
    );
    assert!(
        verdict.stderr.contains("Cargo.lock"),
        "the refusal must name the member it could not read: {}",
        verdict.stderr
    );
}

/// `verify-generator --list-sources` on `root`: its exit status, and what it
/// printed on stdout, one path a line.
fn listed_sources(root: &Path) -> (i32, Vec<String>) {
    let out = Command::new(sce_codegen_bin())
        .arg("verify-generator")
        .arg("--root")
        .arg(root)
        .arg("--list-sources")
        .output()
        .expect("sce-codegen runs");
    (
        out.status.code().expect("no signal"),
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(str::to_string)
            .collect(),
    )
}

/// A current binary asked for its sources lists the set its digest was taken
/// over, each member under the root it was asked of, and nothing else: what
/// a build that runs it watches (`sce-codegen-build`'s `Generator::watched`,
/// the Bazel plan rule's `ctx.watch`) is the set the comparison reads. A
/// binary that is refused lists nothing, so no build watches the sources of
/// a comparison that failed.
#[test]
fn a_current_binary_lists_the_set_its_digest_is_taken_over() {
    let scratch = tempfile::tempdir().expect("scratch dir");
    stage_witness_set(scratch.path());
    let expected: Vec<String> =
        sce_build::generator_witness::witness_paths(scratch.path(), Scope::Program)
            .expect("the staged set is read")
            .iter()
            .map(|path| path.display().to_string())
            .collect();
    let (status, listed) = listed_sources(scratch.path());
    assert_eq!(status, 0, "the staged copy is current");
    assert!(
        listed.len() > sce_build::generator_witness::WITNESS_FILES.len(),
        "the list holds the trees' members as well as the named files: {listed:?}"
    );
    assert_eq!(listed, expected);

    let edited = scratch.path().join("sce-build/src/generator_witness.rs");
    let mut bytes = std::fs::read(&edited).expect("read a staged source");
    bytes.extend_from_slice(b"\n// one byte the binary never saw\n");
    std::fs::write(&edited, &bytes).expect("write a staged source");
    let (status, listed) = listed_sources(scratch.path());
    assert_eq!(status, 20, "an edited generator source did not refuse");
    assert!(listed.is_empty(), "a refused binary listed {listed:?}");
}

// ── The declared set against what the compiler read ───────────────────
//
// The tests above stage exactly the declared set and ask whether the
// verdict holds there, which proves the digest reads nothing outside it.
// They cannot prove the converse: that every file the binary compiles in
// is inside it. A file pulled in by `include_str!` from outside
// `sce-build/src` and `stdlib` (the Rust and Go harnesses `w3c_suite.rs`
// writes beside the W3C machines, a runtime's `policy` source, a schema)
// changes what the generator emits without moving the digest, so
// `verify-generator` calls a stale binary current and an action key built
// on the digest (ADR 0097, answer 1) names two generators alike.
//
// The compiler knows the set exactly. Cargo writes it next to the binary
// as a Make-format dep-info file (`<bin>.d`): every source file rustc read
// for the binary and for the local packages it links, every file a macro
// included, and every file a local build script watches. The test reads
// that list and requires each local member of it to be a witness member.
//
// Cargo writes the list of a binary it is asked for by name, and none for one
// it builds because a test runs it. The test took the list that lay beside its
// binary until 2026-12-27, and a build directory that several trees use held
// the list of the tree that had last asked: a run of this one was red by a
// source another had. So the test asks cargo itself, for the build it runs in.

/// The checkout file a file of the build directory is the copy of, by its
/// path from the workspace root: `<OUT_DIR>/<OUT_DIR_TREE>/<path>`, where the
/// build script puts each file the library compiles in from outside its
/// package. `None` for any other file the build wrote.
fn copied_checkout_file(path: &Path) -> Option<PathBuf> {
    let parts: Vec<_> = path.components().collect();
    let at = parts.windows(2).position(|pair| {
        pair[0].as_os_str() == "out"
            && pair[1].as_os_str() == sce_build::generator_witness::OUT_DIR_TREE
    })?;
    Some(parts[at + 2..].iter().collect())
}

/// The paths a Make-format dep-info file declares as the prerequisites of
/// its one target. Cargo escapes a space inside a path as `\ `.
fn dep_info_prerequisites(text: &str) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for line in text.lines() {
        let Some((_, prerequisites)) = line.split_once(": ") else {
            continue;
        };
        let mut current = String::new();
        let mut chars = prerequisites.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '\\' if chars.peek() == Some(&' ') => {
                    current.push(' ');
                    chars.next();
                }
                ' ' => {
                    if !current.is_empty() {
                        paths.push(PathBuf::from(std::mem::take(&mut current)));
                    }
                }
                _ => current.push(c),
            }
        }
        if !current.is_empty() {
            paths.push(PathBuf::from(current));
        }
    }
    paths
}

/// The packages and the features this test was built with, as arguments of
/// cargo: those a suite names that runs it among others
/// (scripts/gates/workspace-tests.sh), or this package alone with the features
/// it has here.
///
/// Cargo compiles a crate again for another selection, so a selection that is
/// not the one of this run costs a build of the generator, and answers the same.
fn this_builds_selection() -> Vec<String> {
    if let Ok(selection) = std::env::var("SCE_SUITE_SELECTION") {
        return selection.split_whitespace().map(str::to_string).collect();
    }
    let mut features = vec!["cli"];
    if cfg!(feature = "remote-cache") {
        features.push("remote-cache");
    }
    if cfg!(feature = "ffi") {
        features.push("ffi");
    }
    ["-p", "sce-build", "--features", &features.join(",")]
        .map(str::to_string)
        .to_vec()
}

/// `sce-codegen` as cargo builds it from this checkout for this test, with its
/// list of sources beside it. What the test was built with is up to date, so
/// cargo compiles nothing and writes the list.
fn sce_codegen_with_its_list() -> PathBuf {
    let built_in = sce_codegen_bin();
    let profile = built_in
        .parent()
        .and_then(Path::file_name)
        .and_then(|name| name.to_str())
        .expect("the binary sits in <target>/<profile>");
    // A test's profile writes where `dev` does.
    let profile = if profile == "debug" { "test" } else { profile };
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    // The test is named beside the binary because cargo counts the features a
    // package's `[dev-dependencies]` turn on only in a command that builds a
    // test.
    let built = Command::new(cargo)
        .current_dir(repo_root())
        .args(["build", "--message-format=json", "--profile", profile])
        .args(this_builds_selection())
        .args(["--bin", "sce-codegen", "--test", "generator_source_witness"])
        .output()
        .expect("cargo starts");
    assert!(
        built.status.success(),
        "cargo builds sce-codegen as it built it for this test: {}",
        String::from_utf8_lossy(&built.stderr)
    );
    String::from_utf8_lossy(&built.stdout)
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter(|message| message["reason"] == "compiler-artifact")
        .filter(|message| message["target"]["name"] == "sce-codegen")
        .find_map(|message| message["executable"].as_str().map(PathBuf::from))
        .expect("cargo names the binary it was asked for")
}

/// Each file of this checkout the compiler read to build `sce-codegen`, as a
/// path relative to the checkout. Files outside the checkout (the registry,
/// the toolchain) and files the build itself wrote (under the target
/// directory, wherever it is linked to) are not sources of this tree.
fn compiled_in_sources() -> Vec<PathBuf> {
    let bin = sce_codegen_with_its_list();
    let dep_info = bin.with_extension("d");
    let text = std::fs::read_to_string(&dep_info).unwrap_or_else(|e| {
        panic!(
            "cargo writes the binary's dep-info at {}, and it could not be read: {e}",
            dep_info.display()
        )
    });
    let root = repo_root()
        .canonicalize()
        .expect("the checkout has a canonical path");
    let target = bin
        .parent()
        .and_then(Path::parent)
        .expect("the binary sits in <target>/<profile>")
        .canonicalize()
        .expect("the target directory has a canonical path");
    let mut sources: Vec<PathBuf> = dep_info_prerequisites(&text)
        .into_iter()
        .filter_map(|path| {
            let canonical = path.canonicalize().unwrap_or_else(|e| {
                panic!(
                    "the dep-info at {} names {}, which is not on disk: {e}",
                    dep_info.display(),
                    path.display()
                )
            });
            // A directory is a watch on its listing (a build script re-runs
            // when a file is added to it), and the files it lists are what a
            // witness covers.
            if canonical.is_dir() {
                return None;
            }
            // The build directory is the build's own output, but for the
            // copies of checkout files the build script puts in OUT_DIR
            // (`checkout_file!`), each read here as the file it copies.
            if canonical.starts_with(&target) {
                return copied_checkout_file(&canonical);
            }
            canonical.strip_prefix(&root).ok().map(Path::to_path_buf)
        })
        .collect();
    sources.sort();
    sources.dedup();
    sources
}

#[test]
fn every_file_of_this_tree_the_binary_compiles_in_is_witnessed() {
    let root = repo_root();
    let witnessed: std::collections::BTreeSet<PathBuf> =
        sce_build::generator_witness::witness_paths(&root, Scope::Program)
            .expect("the witness set of this checkout is readable")
            .into_iter()
            .map(|path| {
                path.strip_prefix(&root)
                    .expect("a witness member is under the checkout")
                    .to_path_buf()
            })
            .collect();
    let sources = compiled_in_sources();
    assert!(
        sources.iter().any(|p| p.starts_with("sce-build/src")),
        "the dep-info named no source of sce-build at all, so it is not the \
         binary's: {sources:?}"
    );

    // The exemptions: the run-time files, the template tree and the schemas a
    // run reads (`RUN_TIME_TREE`, `RUN_TIME_SCHEMAS`), which a run on this
    // checkout reads from disk as inputs of each generation, and which the
    // run-time digest names for a run that reads the copies compiled in.
    // Nothing of git is exempt. The build script read the HEAD and the ref it names until
    // 2026-11, for a commit stamp, and that made every commit a new binary; a
    // file of `.git` in this list now means the build reads the commit again.
    let unwitnessed: Vec<&PathBuf> = sources
        .iter()
        .filter(|path| {
            !witnessed.contains(*path)
                && !path.starts_with(sce_build::generator_witness::RUN_TIME_TREE)
                && !sce_build::generator_witness::RUN_TIME_SCHEMAS
                    .iter()
                    .any(|schema| path.as_path() == Path::new(schema))
        })
        .collect();
    assert!(
        unwitnessed.is_empty(),
        "sce-codegen compiles in files its witness does not cover, so editing \
         one changes what it emits and leaves GENERATOR_SOURCE_DIGEST where it \
         was. Add each to generator_witness::WITNESS_FILES (or its directory to \
         WITNESS_TREES):\n  {}",
        unwitnessed
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>()
            .join("\n  ")
    );
}

/// The local packages the package in `dir` is built from, itself among them, each
/// by its directory from the root: what its manifest and theirs name by a path as
/// a dependency of the library or of the build script, whatever feature or
/// platform asks for it.
fn packages_built_into(dir: &str) -> BTreeSet<PathBuf> {
    let root = repo_root()
        .canonicalize()
        .expect("the checkout has a canonical path");
    let mut found = BTreeSet::new();
    let mut pending = vec![PathBuf::from(dir)];
    while let Some(package) = pending.pop() {
        if !found.insert(package.clone()) {
            continue;
        }
        let file = root.join(&package).join("Cargo.toml");
        let text = std::fs::read_to_string(&file)
            .unwrap_or_else(|e| panic!("read {}: {e}", file.display()));
        let manifest: toml::Table =
            toml::from_str(&text).unwrap_or_else(|e| panic!("{} is no TOML: {e}", file.display()));
        let of_a_platform = manifest
            .get("target")
            .and_then(toml::Value::as_table)
            .into_iter()
            .flat_map(|targets| targets.values())
            .filter_map(toml::Value::as_table);
        let tables = std::iter::once(&manifest)
            .chain(of_a_platform)
            .flat_map(|table| [table.get("dependencies"), table.get("build-dependencies")])
            .flatten()
            .filter_map(toml::Value::as_table);
        for path in tables
            .flat_map(|table| table.values())
            .filter_map(|dependency| dependency.get("path")?.as_str())
        {
            let below = root
                .join(&package)
                .join(path)
                .canonicalize()
                .unwrap_or_else(|e| panic!("{} names {path}: {e}", file.display()));
            pending.push(
                below
                    .strip_prefix(&root)
                    .expect("a local package is under the checkout")
                    .to_path_buf(),
            );
        }
    }
    found
}

/// Each package the program can link is witnessed: its manifest, its build script and
/// its sources.
///
/// `every_file_of_this_tree_the_binary_compiles_in_is_witnessed` reads what one build
/// compiled in, and a build of the generator alone leaves an optional dependency out
/// that another package of one cargo run turns on for both. The manifests name it in
/// every build, so the run that misses it need not be the one of the whole workspace.
#[test]
fn every_package_the_program_can_link_is_witnessed() {
    let root = repo_root();
    let witnessed: BTreeSet<PathBuf> =
        sce_build::generator_witness::witness_paths(&root, Scope::Program)
            .expect("the witness set of this checkout is readable")
            .into_iter()
            .collect();
    let packages = packages_built_into("sce-build");
    assert!(
        packages.contains(Path::new("backends/rust/runtime-digest")),
        "the runtime's optional dependency is not read off its manifest: {packages:?}"
    );
    let mut missing = Vec::new();
    for package in &packages {
        let dir = root.join(package);
        let mut sources = BTreeMap::new();
        if dir.join("src").is_dir() {
            files_under(&dir, &dir.join("src"), &mut sources);
        }
        let build_script = Path::new("build.rs");
        missing.extend(
            sources
                .keys()
                .map(PathBuf::as_path)
                .chain([Path::new("Cargo.toml"), build_script])
                .map(|file| dir.join(file))
                .filter(|file| file.is_file() && !witnessed.contains(file))
                .map(|file| file.display().to_string()),
        );
    }
    assert!(
        missing.is_empty(),
        "the program can be linked with what its witness does not cover. Name each in \
         generator_witness::WITNESS_FILES (or its directory in WITNESS_TREES):\n  {}",
        missing.join("\n  ")
    );
}

/// The digest of the generation is of the packages `sce-gen-commands` is built from
/// and of no other the program links: a source of one it left out would change what
/// is generated under the name of what was not, and one it need not have would name
/// every generated file anew for a change of a judge.
///
/// What a package outside them gives is a file the core or the emitter compiles in
/// (`Library::that_compiles_in`), and the examples of the kinds, which stand beside
/// the manifest of the topmost package.
#[test]
fn the_digest_of_the_generation_is_of_what_its_commands_are_compiled_from() {
    use sce_build::generator_witness::{witness_paths, Library, WITNESS_FILES};

    let root = repo_root();
    let relative = |scope| -> BTreeSet<PathBuf> {
        witness_paths(&root, scope)
            .expect("the witness set of this checkout is readable")
            .iter()
            .map(|path| {
                path.strip_prefix(&root)
                    .expect("a witness member is under the checkout")
                    .to_path_buf()
            })
            .collect()
    };
    let program = relative(Scope::Program);
    let generation = relative(Scope::Generation);
    let of_the_commands = packages_built_into("sce-build/crates/commands");
    let of_the_program = packages_built_into("sce-build");
    assert!(
        of_the_commands.is_subset(&of_the_program) && of_the_commands != of_the_program,
        "the program links the commands and more: {of_the_commands:?}"
    );

    let mut wrong = Vec::new();
    for file in &program {
        // The deepest package that holds the file, as cargo counts one.
        let package = of_the_program
            .iter()
            .filter(|package| file.starts_with(package))
            .max_by_key(|package| package.components().count());
        let copied_by_a_printer = WITNESS_FILES
            .iter()
            .filter(|named| Path::new(named) == file)
            .any(|named| {
                matches!(
                    Library::that_compiles_in(named),
                    Some(Library::Core | Library::Emitter)
                )
            });
        let expected = match package {
            _ if copied_by_a_printer => true,
            _ if file.starts_with("sce-build/kind-examples") => true,
            Some(package) => of_the_commands.contains(package),
            // The lock file and the standard library, and what a judge compiles in.
            None => file == Path::new("Cargo.lock") || file.starts_with("stdlib"),
        };
        if expected != generation.contains(file) {
            wrong.push(format!(
                "{} {}",
                file.display(),
                if expected {
                    "is compiled into the commands and is not of their digest"
                } else {
                    "is of the digest of the commands and not compiled into them"
                }
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "sce-build/src/generator_witness.rs, BESIDE_THE_GENERATION, does not name the \
         packages that stand beside the generation:\n  {}",
        wrong.join("\n  ")
    );
}

/// The parser above, on the two shapes cargo writes: a plain list, and a path
/// holding an escaped space. A parser that split on every space would turn the
/// second into two paths that do not exist and fail the test above for a
/// reason that is not the tree's.
#[test]
fn a_dep_info_line_is_read_path_by_path() {
    let text = "/t/debug/sce-codegen: /r/a.rs /r/dir\\ with\\ space/b.rs  /r/c.rs\n\n/r/a.rs:\n";
    assert_eq!(
        dep_info_prerequisites(text),
        vec![
            PathBuf::from("/r/a.rs"),
            PathBuf::from("/r/dir with space/b.rs"),
            PathBuf::from("/r/c.rs"),
        ]
    );
}

// ── What the build hands the compiler, and what the binary carries ────
//
// A build output may carry only what is derived from the inputs that made
// it. Then two builds of the same sources write the same bytes whatever
// commit, worktree or machine they ran at, and a build system that compares
// artifacts by content keeps the work downstream of a generator that did not
// change instead of redoing it on every commit.
//
// The property itself (build the generator at two commits of the same
// sources, generate one document with each, compare the bytes) is not a test
// here, and cannot be one: it compiles the generator twice inside a test of
// that same generator, each compile minutes long and near 5 GB at its peak,
// under a cargo that already holds the target directory this test runs from.
// It is held by the halves it is made of instead, each cheap to check:
//
// - the files the compiler reads are the witness set and the template tree
//   (`every_file_of_this_tree_the_binary_compiles_in_is_witnessed`, with no
//   exemption for git);
// - every value the build script hands the compiler is one this tree
//   determines (`the_build_script_hands_the_compiler_only_what_the_tree_determines`);
// - the binary carries no commit (`the_binary_carries_no_commit`);
// - a run reads no commit either: one document generates the same files and
//   the same manifest at two commits
//   (`a_document_generates_the_same_output_at_two_commits`), and two runs over
//   one input agree (`codegen_invocation_determinism.rs`).
//
// What none of them reaches is the toolchain and the directory a build runs
// in, which rustc writes into the binary for code that can panic; a build
// that must match across machines pins those beside the sources.

/// The build script hands the compiler the digest of the witness and the level
/// Cargo builds at, and watches files of the tree, and nothing else.
///
/// The dep-info test above cannot see a value the script computes some other
/// way and passes as an environment variable, because such a value is no
/// file: the commit `git rev-parse` printed, a clock, a host name. Each would
/// make the binary differ between two builds of the same sources. So every
/// variable the script sets is named here with what it is derived from, and
/// every path it watches has to be an input of the tree; a watch on a git ref
/// is what the commit stamp needed, and it re-ran the script on every commit.
///
/// This is the script of `sce-build` alone. The core has its own, which says the
/// digest of the run-time schemas, the emitter one that says the digest of
/// every run-time file, and the commands one that says the digest of what
/// generates, and each asks the same of its own
/// (`tests::the_build_script_hands_the_compiler_only_what_the_tree_determines` of
/// `sce-build/crates/commands/src/lib.rs`,
/// `generator_witness::tests::the_cores_build_script_hands_the_compiler_only_what_the_tree_determines`,
/// `run_time_templates::tests::the_emitters_build_script_hands_the_compiler_only_what_the_tree_determines`).
#[test]
fn the_build_script_hands_the_compiler_only_what_the_tree_determines() {
    use sce_build::generator_witness::{
        digest_hex, RUN_TIME_SCHEMAS, RUN_TIME_TREE, WITNESS_FILES, WITNESS_TREES,
    };
    let root = repo_root();
    let digest =
        digest_hex(&root, Scope::Program).expect("the witness set of this checkout is readable");
    common::build_instructions::BuildScript {
        out_dir: Path::new(env!("OUT_DIR")),
        package: Path::new(env!("CARGO_MANIFEST_DIR")),
        root: &root,
        derived: &[
            ("SCE_PROGRAM_SOURCE_DIGEST", &digest),
            // The profile's, which two builds of one kind share, and read by
            // the tests alone: no program holds it.
            ("SCE_BUILD_OPT_LEVEL", env!("SCE_BUILD_OPT_LEVEL")),
        ],
        inputs: &[
            WITNESS_FILES,
            WITNESS_TREES,
            RUN_TIME_SCHEMAS,
            &[RUN_TIME_TREE],
        ]
        .concat(),
    }
    .says_only_what_the_tree_determines();
}

/// The commit `HEAD` names in this checkout.
fn head_commit() -> String {
    let out = Command::new("git")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .arg("-C")
        .arg(repo_root())
        .args(["rev-parse", "HEAD"])
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git rev-parse HEAD failed in the checkout: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout)
        .expect("git prints an object name in ASCII")
        .trim()
        .to_string()
}

/// The binary does not carry the commit it was built at.
///
/// The consequence the two tests above are for, checked on the artifact
/// itself, whatever route a commit would take into it: a build script, a
/// dependency that reads git, a macro. Twelve hex digits are the shortest
/// spelling the commit stamp used, so any longer one contains them; a source
/// cannot contain the id of the commit that holds it, so nothing the binary
/// legitimately embeds can.
#[test]
fn the_binary_carries_no_commit() {
    let head = head_commit();
    assert!(
        head.len() >= 40 && head.chars().all(|c| c.is_ascii_hexdigit()),
        "HEAD is not an object name: {head:?}"
    );
    let short = &head.as_bytes()[..12];
    let binary = std::fs::read(sce_codegen_bin()).expect("read the binary");
    assert!(
        !binary.windows(short.len()).any(|window| window == short),
        "sce-codegen carries the commit it was built at ({}), so every commit \
         builds a new binary when no source of it changed. Name the generator \
         by GENERATOR_SOURCE_DIGEST and leave the commit out of the build.",
        &head[..12]
    );
}

/// A statechart small enough to generate in a moment.
const SAMPLE_DOCUMENT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       initial="a" version="1.0" datamodel="ecmascript" name="sample">
  <state id="a"><transition event="go" target="b"/></state>
  <state id="b"/>
</scxml>
"#;

/// `git <args>` in `dir`, a scratch repository; its output, trimmed.
fn git_in(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .args([
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
        ])
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?} in {}: {}",
        dir.display(),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// Every file under `dir`, by its path relative to `root`.
fn files_under(root: &Path, dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
    for entry in std::fs::read_dir(dir).expect("read dir") {
        let path = entry.expect("dir entry").path();
        if path.is_dir() {
            files_under(root, &path, out);
        } else {
            let relative = path
                .strip_prefix(root)
                .expect("a file under the root")
                .to_path_buf();
            out.insert(relative, std::fs::read(&path).expect("read a written file"));
        }
    }
}

/// `generate` of the sample in `repo` into `repo/out`: the manifest it
/// printed, and every file it wrote by its path under `out`.
fn generate_sample_in(repo: &Path) -> (String, BTreeMap<PathBuf, Vec<u8>>) {
    let out_dir = repo.join("out");
    if out_dir.exists() {
        std::fs::remove_dir_all(&out_dir).expect("clear the output of the last run");
    }
    let run = Command::new(sce_codegen_bin())
        .current_dir(repo)
        .args([
            "generate",
            "sample.scxml",
            "--language",
            "rust",
            "--output-dir",
            "out",
        ])
        .output()
        .expect("sce-codegen runs");
    assert!(
        run.status.success(),
        "generate refused the sample: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    let mut files = BTreeMap::new();
    files_under(&out_dir, &out_dir, &mut files);
    assert!(
        !files.is_empty(),
        "generate wrote nothing, so a comparison of what it wrote proves nothing"
    );
    (String::from_utf8_lossy(&run.stdout).into_owned(), files)
}

/// One document generates the same files and the same manifest at two
/// commits of the checkout that holds it.
///
/// The run half of the property this section is about: the binary is one
/// build, so what differs between the two runs is the commit and nothing
/// else. A generator that read the commit of the tree it generates in, to
/// stamp a header or the manifest, would write two outputs here.
#[test]
fn a_document_generates_the_same_output_at_two_commits() {
    let scratch = tempfile::tempdir().expect("scratch dir");
    let repo = scratch.path();
    std::fs::write(repo.join("sample.scxml"), SAMPLE_DOCUMENT).expect("write the sample");
    git_in(repo, &["init", "-q"]);
    git_in(repo, &["add", "sample.scxml"]);
    git_in(repo, &["commit", "-q", "-m", "first"]);
    let first_commit = git_in(repo, &["rev-parse", "HEAD"]);
    let first = generate_sample_in(repo);

    git_in(repo, &["commit", "-q", "--allow-empty", "-m", "second"]);
    let second_commit = git_in(repo, &["rev-parse", "HEAD"]);
    assert_ne!(
        first_commit, second_commit,
        "the second commit must be another commit, or the comparison below proves nothing"
    );
    let second = generate_sample_in(repo);

    assert_eq!(
        first.0, second.0,
        "the manifest of one document differs between two commits of its checkout"
    );
    assert_eq!(
        first.1.keys().collect::<Vec<_>>(),
        second.1.keys().collect::<Vec<_>>(),
        "one document wrote different files at two commits of its checkout"
    );
    for (path, bytes) in &first.1 {
        assert!(
            second.1.get(path) == Some(bytes),
            "{} differs between two commits of the checkout that holds its document",
            path.display()
        );
    }
}

// ── The CMake half ────────────────────────────────────────────────────
//
// The tests above prove the binary reaches the right verdict. They say
// nothing about whether anything acts on it, and a check nobody runs is
// the same as no check — `cmake/SCEFindCodegen.cmake` is where it becomes
// a refusal.
//
// Driven with a stub generator rather than a mutated checkout, because the
// module deliberately points `--root` at this repository: making the real
// verdict flip would mean editing the tree the developer is working in.
// The stub decides the verdict; what is under test here is what CMake does
// with it. Composed with the tests above — which prove the real binary
// produces that verdict from a real tree — the chain is covered end to end.

fn cmake_bin() -> Option<PathBuf> {
    let probe = Command::new("cmake").arg("--version").output().ok()?;
    probe.status.success().then(|| PathBuf::from("cmake"))
}

/// Configure a throwaway project that includes the real module, with
/// `SCE_CODEGEN` pre-set to a stub exiting `code`. Returns CMake's own
/// exit status and combined output.
fn configure_with_stub_generator(dir: &Path, code: i32) -> (bool, String) {
    configure_including_with_stub_generator(dir, code, "SCEFindCodegen.cmake")
}

/// [`configure_with_stub_generator`], the project including `module` of
/// `cmake/` instead.
fn configure_including_with_stub_generator(dir: &Path, code: i32, module: &str) -> (bool, String) {
    let stub = dir.join("stub-sce-codegen");
    common::executable::install_executable(
        &stub,
        format!(
            "#!/bin/sh\n\
             echo 'stub refusal: rebuild it with: cargo build --bin sce-codegen \
             --features cli -p sce-build' >&2\n\
             exit {code}\n"
        ),
    )
    .expect("install stub");

    std::fs::write(
        dir.join("CMakeLists.txt"),
        format!(
            "cmake_minimum_required(VERSION 3.16)\n\
             project(sce_witness_probe NONE)\n\
             set(SCE_CODEGEN \"{}\" CACHE FILEPATH \"\" FORCE)\n\
             include(\"{}/cmake/{module}\")\n",
            stub.display(),
            repo_root().display()
        ),
    )
    .expect("write CMakeLists");

    let out = Command::new(cmake_bin().expect("cmake probed"))
        .arg("-S")
        .arg(dir)
        .arg("-B")
        .arg(dir.join("b"))
        .output()
        .expect("cmake runs");
    let mut combined = String::from_utf8_lossy(&out.stdout).into_owned();
    combined.push_str(&String::from_utf8_lossy(&out.stderr));
    (out.status.success(), combined)
}

#[test]
fn cmake_stops_when_the_generator_reports_it_is_stale() {
    let Some(_) = cmake_bin() else {
        // Loud rather than silent. A skip that reads like a pass is how a
        // gate ends up believed on a machine where it never ran.
        panic!("cmake is absent, so the CMake half of this witness went unchecked");
    };
    let scratch = tempfile::tempdir().expect("scratch dir");
    let (ok, output) = configure_with_stub_generator(scratch.path(), 20);

    assert!(
        !ok,
        "configure continued past a generator that reported itself stale:\n{output}"
    );
    assert!(
        output.contains("cargo build --bin sce-codegen"),
        "the refusal dropped the repair command on its way through CMake:\n{output}"
    );
}

/// The plan module every generation is declared through holds a generator
/// its includer named to the checkout as well. It used to resolve one only
/// when none was named, and so asked nothing of a binary a harness passed
/// in with `-DSCE_CODEGEN=`: a generator of other sources wrote code for the
/// checkout's runtimes with no word. The stub's own sentence in the output
/// is what says the question was asked, rather than the configure failing
/// later for a reason of its own.
#[test]
fn the_plan_module_holds_a_generator_its_includer_named_to_the_checkout() {
    let Some(_) = cmake_bin() else {
        panic!("cmake is absent, so the CMake half of this witness went unchecked");
    };
    let scratch = tempfile::tempdir().expect("scratch dir");
    let (ok, output) =
        configure_including_with_stub_generator(scratch.path(), 20, "SCECodegenPlan.cmake");

    assert!(
        !ok,
        "configure continued past a named generator that reported itself stale:\n{output}"
    );
    assert!(
        output.contains("stub refusal") && output.contains("cargo build --bin sce-codegen"),
        "the plan module did not ask the named generator whether it is current:\n{output}"
    );
}

#[test]
fn cmake_proceeds_when_the_generator_reports_it_is_current() {
    let Some(_) = cmake_bin() else {
        panic!("cmake is absent, so the CMake half of this witness went unchecked");
    };
    let scratch = tempfile::tempdir().expect("scratch dir");
    let (ok, output) = configure_with_stub_generator(scratch.path(), 0);

    assert!(
        ok,
        "configure refused a generator that reported itself current — the \
         false-refusal direction that got the previous attempt reverted:\n{output}"
    );
}

/// The omission that keeps the check from refusing builds that are
/// correct. A native `sce-codegen` reads the Jinja2 tree from disk per
/// run, so an edited template is already in effect for the binary CMake
/// invokes; demanding a rebuild for one would be a false refusal, which is
/// exactly what got the mtime attempt reverted — a `cargo fmt` there was
/// enough to stop the next C++ build.
#[test]
fn a_template_edit_does_not_demand_a_rebuild() {
    let scratch = tempfile::tempdir().expect("scratch dir");
    stage_witness_set(scratch.path());
    let templates = scratch.path().join("tools/codegen/templates");
    std::fs::create_dir_all(&templates).expect("create template dir");
    std::fs::write(
        templates.join("state_machine.jinja2"),
        b"edited after the build",
    )
    .expect("write a template");

    let verdict = verify_generator(scratch.path());
    assert_eq!(
        verdict.status, 0,
        "a template edit demanded a generator rebuild it does not need: {}",
        verdict.stderr
    );
}
