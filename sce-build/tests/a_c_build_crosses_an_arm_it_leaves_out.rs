// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A C11 build without an arm's feature crosses the arm (docs/adr/0072,
//! amendment of 2026-12-15).
//!
//! The C11 codec of `backends/rust/forge-conformance/fixtures/codec_crossed_request.scxml`
//! holds an arm its build crosses as `{codec}_crossed_t`, the tag the frame
//! named and the bytes of the body, under the kind `..._BODY_KIND_CROSSED`
//! every build has; a build that sets `SCE_FEATURE_CROSSED_ARM` to 0 reads the
//! query's frames past by the program the runtime's interpreter
//! (`sce/c/forge/cross.h`) runs, and includes no header of the query.
//!
//! The interpreter's own test (`cross_runtime_test.c`) and the codec's harness
//! (`crossed_arm_test.c`, in both builds) are compiled and run here where a C
//! compiler is found, as the C conformance project's `cross_runtime_c`,
//! `crossed_arm_on_c` and `crossed_arm_off_c` tests run them.

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::generator::Language;
use sce_build::{DocumentLabel, ForgeCompileOptions};

/// A directory of the repository.
fn repository(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(rel)
        .canonicalize()
        .unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// The C11 files of the crossed request and of every codec it holds, by file
/// name, each generated from its own document: the put and the query beside
/// the request, the query's extension entries in `tests/forge/resources`. The
/// zbuf of an entry is bounded by a u32 length, which no C array holds, so the
/// build gives it the capacity the C conformance run gives it
/// (`tests/forge/conformance/deploy.yaml`).
fn generate() -> Vec<(String, String)> {
    let fixtures = repository("backends/rust/forge-conformance/fixtures");
    let resources = repository("tests/forge/resources");
    let options = ForgeCompileOptions {
        codec_capacities: [(
            "codec_zenoh_ext_zbuf".to_string(),
            [("value".to_string(), 256)].into(),
        )]
        .into(),
        ..ForgeCompileOptions::default()
    };
    let documents = [
        (&fixtures, "codec_crossed_put"),
        (&fixtures, "codec_crossed_query"),
        (&fixtures, "codec_crossed_request"),
        (&resources, "codec_zenoh_ext_entry"),
        (&resources, "codec_zenoh_ext_unit"),
        (&resources, "codec_zenoh_ext_zint"),
        (&resources, "codec_zenoh_ext_zbuf"),
    ];
    let mut files: Vec<(String, String)> = Vec::new();
    for (dir, stem) in documents {
        let text = std::fs::read_to_string(dir.join(format!("{stem}.scxml")))
            .unwrap_or_else(|e| panic!("read {stem}: {e}"));
        let output = sce_build::compile_forge_with_imports(
            &text,
            DocumentLabel::symmetric(stem),
            Language::C11,
            dir,
            &options,
        )
        .unwrap_or_else(|e| panic!("{stem} generates for C11: {e}"));
        for (name, code) in output.files {
            let base = Path::new(&name)
                .file_name()
                .and_then(|n| n.to_str())
                .expect("a generated file has a name")
                .to_string();
            if !files.iter().any(|(seen, _)| *seen == base) {
                files.push((base, code));
            }
        }
    }
    files
}

/// The request's own header.
fn request(files: &[(String, String)]) -> &str {
    files
        .iter()
        .find(|(name, _)| name == "codec_crossed_request.h")
        .map(|(_, code)| code.as_str())
        .unwrap_or_else(|| {
            panic!(
                "no codec_crossed_request.h among {:?}",
                files.iter().map(|f| &f.0).collect::<Vec<_>>()
            )
        })
}

/// A fresh directory for one compilation.
fn scratch(label: &str) -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!(
        "sce_crossed_c_{label}_{}_{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).expect("make the scratch directory");
    dir
}

/// Run `command` in `dir`, fail with what it said where it fails, and answer
/// what it printed.
fn run(mut command: Command, dir: &Path, what: &str) -> String {
    let out = command
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("run {what}: {e}"));
    assert!(
        out.status.success(),
        "{what} failed in {}:\n{}{}",
        dir.display(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// Compile `source` with `gcc` as C11 under the C conformance project's
/// warnings, every warning an error, with `defines`, against the runtime and
/// `dir`, and run it: what it printed.
fn compile_and_run(gcc: &Path, dir: &Path, source: &Path, defines: &[&str], what: &str) -> String {
    let mut build = Command::new(gcc);
    build
        .args(["-std=c11", "-Wall", "-Wextra", "-Wpedantic", "-Werror"])
        .args(defines)
        .arg(format!(
            "-I{}",
            repository("backends/c/forge-runtime/include").display()
        ))
        .arg(format!(
            "-I{}",
            repository("backends/c/runtime/include").display()
        ))
        .arg(format!("-I{}", dir.display()))
        .arg(source)
        .args(["-o", "program"]);
    run(build, dir, &format!("gcc of {what}"));
    run(Command::new(dir.join("program")), dir, what)
}

/// The header holds a crossed arm in every build and reads one only where the
/// build crosses it: the kind and the member that hold it are under no guard,
/// the function that crosses an arm and the include of the query under the
/// macro's, and the query's case of the decode crosses it where the macro is
/// 0.
///
/// Turns red where the C11 printer refuses the codec (`prints_crossed_arm`),
/// or where the template's `#else` case of a crossed arm refuses its tag.
#[test]
fn the_c_header_crosses_the_query_where_its_feature_is_off() {
    let files = generate();
    let header = request(&files);
    for wanted in [
        "CODEC_CROSSED_REQUEST_BODY_KIND_CROSSED,",
        "codec_crossed_request_crossed_t crossed;",
        "#define CODEC_CROSSED_REQUEST_CROSSED_MAX ",
        "#if !SCE_FEATURE_CROSSED_ARM\n/* docs/adr/0072, amendment of 2026-12-15: read past the body",
        "static inline sce_forge_codec_status_t codec_crossed_request_cross_read(",
        "#if SCE_FEATURE_CROSSED_ARM\n#include \"codec_crossed_query.h\"",
        "#include \"sce/c/forge/cross.h\"",
        "sce_forge_codec_status_t (*crossed)(void *ctx, const codec_crossed_request_crossed_t *arm);",
    ] {
        assert!(header.contains(wanted), "no `{wanted}` in:\n{header}");
    }
    assert!(
        !header.contains("SCE_FORGE_CODEC_VARIANT_ARM_NOT_BUILT;"),
        "a crossed arm's tag is refused somewhere:\n{header}"
    );
    // The query's crossing reads past its body with the routine the program
    // starts it at, in the decode and in the dispatch.
    assert_eq!(
        header
            .matches("codec_crossed_request_cross_read(cursor, ")
            .count(),
        4,
        "the query and the catch-all are crossed in the decode and in the dispatch:\n{header}"
    );
}

/// The interpreter of the crossing's program reads past each body the Rust
/// runtime's own tests read past, to the same verdict and the same bytes.
///
/// Turns red where `sce/c/forge/cross.h` departs from
/// `sce_forge_runtime::cross` on any program of `cross_runtime_test.c`.
#[test]
fn the_c_interpreter_reads_each_program_as_the_rust_one_does() {
    let Some(gcc) = sce_build::toolchain::require_or_skip(
        "gcc",
        "compile and run the C crossing's interpreter",
    ) else {
        return;
    };
    let dir = scratch("runtime");
    let printed = compile_and_run(
        &gcc,
        &dir,
        &repository("backends/c/forge-runtime/tests/conformance/cross_runtime_test.c"),
        &[],
        "the interpreter's test",
    );
    assert!(printed.contains("cross_runtime_c: ok"), "{printed}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The C11 request, compiled with its feature on and with it off, reads a
/// batch of a query and a put frame by frame, writes every frame back as it
/// was read, refuses a query cut short, starts its default at the query, and
/// hands the query to its function or to `crossed` (`crossed_arm_test.c`).
/// The build without the feature includes no header of the query, which the
/// harness holds at compile time.
///
/// Turns red where the decode's `#else` case of the query or of the
/// catch-all does not cross it, where the encode does not write a crossed
/// arm's bytes, or where the include of the query is not guarded.
#[test]
fn the_c_request_reads_a_batch_in_both_builds() {
    let Some(gcc) =
        sce_build::toolchain::require_or_skip("gcc", "compile and run the crossed C request")
    else {
        return;
    };
    let files = generate();
    for (defines, build) in [
        (&[][..], "crossed-arm on"),
        (&["-DSCE_FEATURE_CROSSED_ARM=0"][..], "crossed-arm off"),
    ] {
        let dir = scratch("request");
        for (name, code) in &files {
            std::fs::write(dir.join(name), code).expect("write a generated header");
        }
        let printed = compile_and_run(
            &gcc,
            &dir,
            &repository("backends/c/forge-runtime/tests/conformance/crossed_arm_test.c"),
            defines,
            build,
        );
        assert!(
            printed.contains(&format!("crossed_arm_c ({build}): ok")),
            "{build}: {printed}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
