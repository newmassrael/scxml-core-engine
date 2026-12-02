// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A Go file is built on every target whatever its document is named.
//!
//! Go reads the end of a file's name as a build constraint (`_arm`, `_linux`,
//! `_linux_amd64`) and `_test` as a test, and the generator names a Go file
//! after its document. A codec called `codec_variant_dispatch_at_arm` was
//! written to `codec_variant_dispatch_at_arm.go`, which Go builds for 32-bit ARM
//! only, and the conformance package that imported it failed on amd64 with
//! "build constraints exclude all Go files". Every Go file name the generator
//! derives from a document's name is made by `sce_build::go_file_name`; this
//! holds the generator to it, and holds that module's reading and its tables to
//! the Go toolchain's own where one is installed.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::generator::Language;
use sce_build::go_file_name::{
    go_file_name, go_ignores_the_file, go_reads_a_target_constraint, go_reads_a_test_file,
    GO_KNOWN_ARCH, GO_KNOWN_OS, GO_SYSLIST_VERSION, GO_TEST_SUFFIX,
};
use sce_build::{compile_forge_with_imports, DocumentLabel, ForgeCompileOptions};

/// The directory of the resources.
fn resources() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/forge/resources")
}

/// Every ending Go reads off a file name: each GOOS, each GOARCH, a
/// GOOS_GOARCH pair, and `test`; and `plain`, which Go reads as nothing.
fn endings() -> Vec<String> {
    GO_KNOWN_OS
        .iter()
        .chain(GO_KNOWN_ARCH)
        .copied()
        .chain(["linux_amd64", "windows_arm64", "test", "plain"])
        .map(str::to_string)
        .collect()
}

/// The resources generated under every ending, and how many test files the Go
/// output of each holds: a codec writes one file, and an algorithm with a test
/// vector writes its file and a test file beside it.
const RESOURCES: &[(&str, &str, usize)] = &[
    ("codec_length_ref_uint16_be", "codec_named", 0),
    ("algorithm_crc16", "algorithm_named", 1),
];

/// The names of the Go files the resource `resource` generates when it is
/// named `name`.
fn go_files(resource: &str, name: &str) -> Vec<String> {
    let path = resources().join(format!("{resource}.scxml"));
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
        .replace(&format!("name=\"{resource}\""), &format!("name=\"{name}\""));
    let options = ForgeCompileOptions {
        go_module_prefix: Some("example.com/sce-forge".to_string()),
        ..ForgeCompileOptions::default()
    };
    compile_forge_with_imports(
        &text,
        DocumentLabel::symmetric(name),
        Language::Go,
        &resources(),
        &options,
    )
    .unwrap_or_else(|e| panic!("{name} generates on Go: {:?}", e.error))
    .files
    .into_iter()
    .map(|(file, _)| file)
    .collect()
}

/// Every Go file name the resources are generated into under every ending.
fn generated_names() -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for (resource, prefix, _) in RESOURCES {
        for ending in endings() {
            names.extend(go_files(resource, &format!("{prefix}_{ending}")));
        }
    }
    names
}

/// Turns red where the forge Go printer names a document's file
/// `<name>.go` or its test file `<name>_test.go` without
/// `go_file_name`: `codec_named_arm.go` is built for ARM only, and
/// `algorithm_named_arm_test.go` is a test for ARM only.
#[test]
fn a_document_named_with_an_ending_go_reads_is_written_to_a_file_go_builds_everywhere() {
    for (resource, prefix, tests) in RESOURCES {
        for ending in endings() {
            let name = format!("{prefix}_{ending}");
            let files = go_files(resource, &name);
            let own = go_file_name(&name, "");
            assert!(
                files.contains(&own),
                "{name}: its own file is {own}, and the files are {files:?}"
            );
            let constrained: Vec<&String> = files
                .iter()
                .filter(|file| go_reads_a_target_constraint(file))
                .collect();
            assert!(
                constrained.is_empty(),
                "{name}: Go builds {constrained:?} on some targets only"
            );
            let test_files = files
                .iter()
                .filter(|file| go_reads_a_test_file(file))
                .count();
            assert_eq!(
                test_files, *tests,
                "{name}: the files Go reads as tests are not the ones written as tests: {files:?}"
            );
        }
    }
    // A name Go reads as nothing is the name it always was.
    assert_eq!(
        go_file_name("codec_named_plain", ""),
        "codec_named_plain.go"
    );
    assert_eq!(
        go_file_name("algorithm_named_plain", GO_TEST_SUFFIX),
        "algorithm_named_plain_test.go"
    );
}

/// The Go program that asks `go/build` itself: for each target named on its
/// command line, every file of the directory it is handed that `MatchFile`
/// leaves out on that target, one `<target> <file>` line each.
const MATCH_FILE: &str = "package main

import (
\t\"fmt\"
\t\"go/build\"
\t\"os\"
\t\"strings\"
)

func main() {
\tdir := os.Args[1]
\tentries, err := os.ReadDir(dir)
\tif err != nil {
\t\tfmt.Fprintln(os.Stderr, err)
\t\tos.Exit(2)
\t}
\tfor _, target := range os.Args[2:] {
\t\tgoos, goarch, _ := strings.Cut(target, \"/\")
\t\tctxt := build.Default
\t\tctxt.GOOS = goos
\t\tctxt.GOARCH = goarch
\t\tfor _, entry := range entries {
\t\t\tok, err := ctxt.MatchFile(dir, entry.Name())
\t\t\tif err != nil {
\t\t\t\tfmt.Fprintln(os.Stderr, entry.Name(), err)
\t\t\t\tos.Exit(2)
\t\t\t}
\t\t\tif !ok {
\t\t\t\tfmt.Printf(\"%s %s\\n\", target, entry.Name())
\t\t\t}
\t\t}
\t}
}
";

/// The targets the installed Go builds for (`go tool dist list`).
fn go_targets(go: &Path) -> Vec<String> {
    let out = Command::new(go)
        .args(["tool", "dist", "list"])
        .output()
        .expect("go tool dist list runs");
    assert!(
        out.status.success(),
        "go tool dist list failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

/// Every generated name is one `go/build` builds on every target the installed
/// Go builds for; and a panel of names, each ending Go reads with and without
/// a test suffix, and each beginning the go tool skips, is left out somewhere
/// exactly where `go_reads_a_target_constraint` or `go_ignores_the_file` says,
/// so the module reads names as Go does.
///
/// Turns red where a generated name keeps an ending Go reads or a beginning
/// the go tool skips, and where `GO_KNOWN_OS` or `GO_KNOWN_ARCH` holds a token
/// Go does not read or the reading drops one of `goodOSArchFile`'s rules.
#[test]
fn go_builds_every_generated_name_on_every_target() {
    let Some(go) =
        sce_build::toolchain::require_or_skip("go", "ask go/build which files it builds")
    else {
        return;
    };
    let mut generated = generated_names();
    // A document whose name begins as a name the go tool skips, with each
    // suffix the generator writes: the name `go_file_name` gives it.
    for stem in ["_draft", ".draft", "_draft_arm", "-draft", ""] {
        let stem = stem.replace('-', "_");
        for suffix in ["", GO_TEST_SUFFIX, "_sm", "_unsupported"] {
            generated.insert(go_file_name(&stem, suffix));
        }
    }
    let mut panel: BTreeSet<String> = BTreeSet::new();
    for ending in endings() {
        panel.insert(format!("x_{ending}.go"));
        panel.insert(format!("x_{ending}{GO_TEST_SUFFIX}.go"));
        panel.insert(format!("{ending}.go"));
    }
    panel.insert("x_unix.go".to_string());
    for skipped in ["_x.go", ".x.go", "_x_test.go", "_sm.go"] {
        panel.insert(skipped.to_string());
    }

    let files = tempfile::tempdir().expect("tempdir");
    for name in generated.iter().chain(&panel) {
        std::fs::write(files.path().join(name), "package p\n").expect("write a file");
    }
    let program_dir = tempfile::tempdir().expect("tempdir");
    let program = program_dir.path().join("match_file.go");
    std::fs::write(&program, MATCH_FILE).expect("write the program");
    let targets = go_targets(&go);
    assert!(
        targets.len() >= 20 && targets.iter().any(|t| t == "linux/amd64"),
        "implausible target list: {targets:?}"
    );
    let out = Command::new(&go)
        .arg("run")
        .arg(&program)
        .arg(files.path())
        .args(&targets)
        .current_dir(program_dir.path())
        .output()
        .expect("go runs the MatchFile program");
    assert!(
        out.status.success(),
        "the MatchFile program failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let mut left_out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let (target, name) = line.split_once(' ').expect("<target> <file>");
        left_out
            .entry(name.to_string())
            .or_default()
            .push(target.to_string());
    }

    // The program sees a constraint where there is one, or it measures nothing.
    assert!(
        left_out
            .get("x_arm.go")
            .is_some_and(|targets| targets.iter().any(|t| t == "linux/amd64")),
        "go/build builds x_arm.go on linux/amd64, so the program reads no constraint: \
         {left_out:?}"
    );
    let built_somewhere_only: Vec<(&String, &Vec<String>)> = generated
        .iter()
        .filter_map(|name| left_out.get(name).map(|targets| (name, targets)))
        .collect();
    assert!(
        built_somewhere_only.is_empty(),
        "generated files go/build leaves out, with the targets: {built_somewhere_only:?}"
    );
    let misread: Vec<(&String, bool)> = panel
        .iter()
        .filter(|name| {
            left_out.contains_key(*name)
                != (go_reads_a_target_constraint(name) || go_ignores_the_file(name))
        })
        .map(|name| (name, left_out.contains_key(name)))
        .collect();
    assert!(
        misread.is_empty(),
        "names go_reads_a_target_constraint and go_ignores_the_file read otherwise \
         than go/build (name, go/build leaves it out somewhere): {misread:?}"
    );
}

/// The keys of the map `var <name> = map[string]bool{` in `source`, or `None`
/// where `source` declares no such map.
fn map_keys(source: &str, names: &[&str]) -> Option<BTreeSet<String>> {
    let mut lines = source.lines();
    lines.find(|line| {
        names.iter().any(|name| {
            line.trim_start()
                .starts_with(&format!("var {name} = map[string]bool{{"))
        })
    })?;
    Some(
        lines
            .take_while(|line| line.trim() != "}")
            .filter_map(|line| line.trim().strip_prefix('"')?.split('"').next())
            .map(str::to_string)
            .collect(),
    )
}

/// Every GOOS and GOARCH the installed Go reads off a file name is in the
/// tables. Go only adds to its lists, so a table read from an older release
/// misses a newer one's token, and this names it.
#[test]
fn the_tables_hold_every_token_the_installed_go_reads() {
    let Some(go) =
        sce_build::toolchain::require_or_skip("go", "read Go's own GOOS and GOARCH lists")
    else {
        return;
    };
    let out = Command::new(&go)
        .args(["env", "GOROOT"])
        .output()
        .expect("go env GOROOT runs");
    assert!(out.status.success(), "go env GOROOT failed");
    let root = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
    // Where the lists are: `internal/syslist` in a current Go, `go/build`
    // (lower-cased) in an older one.
    let source = ["src/internal/syslist/syslist.go", "src/go/build/syslist.go"]
        .iter()
        .find_map(|file| std::fs::read_to_string(root.join(file)).ok())
        .unwrap_or_else(|| panic!("no syslist.go under {}", root.display()));
    let os = map_keys(&source, &["KnownOS", "knownOS"]).expect("Go's syslist declares KnownOS");
    let arch =
        map_keys(&source, &["KnownArch", "knownArch"]).expect("Go's syslist declares KnownArch");
    assert!(
        os.len() >= 10 && arch.len() >= 10,
        "implausible lists: {os:?} {arch:?}"
    );
    let missing_os: Vec<&String> = os
        .iter()
        .filter(|t| !GO_KNOWN_OS.contains(&t.as_str()))
        .collect();
    let missing_arch: Vec<&String> = arch
        .iter()
        .filter(|t| !GO_KNOWN_ARCH.contains(&t.as_str()))
        .collect();
    assert!(
        missing_os.is_empty() && missing_arch.is_empty(),
        "the Go at {} reads GOOS {missing_os:?} and GOARCH {missing_arch:?} off a file name, \
         which GO_KNOWN_OS and GO_KNOWN_ARCH (read from {GO_SYSLIST_VERSION}) do not hold",
        root.display()
    );
}
