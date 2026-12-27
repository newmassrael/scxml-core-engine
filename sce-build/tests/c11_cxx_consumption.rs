// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
//! C++ consumption contract for the C11 backend's headers.
//!
//! Every header the C11 backend publishes, and every header it
//! generates, wraps its declarations in `#ifdef __cplusplus extern "C"`.
//! That wrapper states a contract — the same state machine an MCU
//! compiles as C11 is linkable from a C++ application — and nothing
//! checked it until this suite.
//!
//! It was not being met. `_Static_assert` is a C11 keyword with no C++
//! spelling, and it appeared in `sce/sample.h` and in every generated
//! `_sm.h`. A C++ translation unit including any of them failed to
//! parse: GCC rejected them outright, Clang accepted them as an
//! extension and rejected them again under `-Werror`. The headers now
//! spell the assertion through `SCE_STATIC_ASSERT`
//! (`backends/c/runtime/include/sce/portability.h`), which lowers to
//! `static_assert` in C++ and `_Static_assert` in C11.
//!
//! Why this lives here rather than only in CTest: the CTest gate
//! (`c11_headers_are_cxx_consumable`) scans the built tree and covers
//! more headers, but the C11 backend has no CI job, so nothing runs it
//! on push. These tests carry no `required-features`, so they run under
//! plain `cargo test --workspace` — which is what pre-push stage 4 and
//! `rust-workspace-tests.yml` both execute. The two gates overlap on
//! purpose; this one is the copy that runs unattended.
//!
//! Compiling each header as its own translation unit is deliberate. A
//! header that only parses after some other header was included first
//! is not consumable on its own terms, and self-containedness is part
//! of what `extern "C"` promises here.

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::generator::Language;
use sce_build::{compile_scxml_lang, compile_scxml_with_imports, ForgeCompileOptions};
use tempfile::tempdir;

/// Locate a C++ driver.
///
/// Deliberately not skip-on-absent. A skip reads as a pass, and this
/// repository cannot be built at all without a C++ compiler — so an
/// absent one is an environment fault worth failing on, not a reason to
/// stop checking the contract.
fn cxx_compiler() -> String {
    for name in ["c++", "g++", "clang++"] {
        if Command::new(name)
            .arg("--version")
            .output()
            .is_ok_and(|out| out.status.success())
        {
            return name.to_string();
        }
    }
    panic!(
        "no C++ compiler found (tried c++, g++, clang++). This suite pins the \
         `extern \"C\"` contract the C11 headers publish; without a compiler it \
         cannot be checked, and reporting a pass would claim coverage that did \
         not happen."
    );
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent directory")
        .to_path_buf()
}

fn core_include_dir() -> PathBuf {
    repo_root().join("backends/c/runtime/include")
}

fn forge_include_dir() -> PathBuf {
    repo_root().join("backends/c/forge-runtime/include")
}

/// The include root of the C seam runtime (`sce_seam_runtime_c`), from which a
/// standard seam's header is named `seams/generated/<seam>.h`. A C11 consumer
/// links it beside the C forge runtime (`sce_add_forge`, cmake/SCECodegen.cmake;
/// docs/adr/0111, the amendments of 2026-12-07), and the forge runtime's pump of
/// a batching link, `sce/c/forge/link_batch.h`, names the lending seam's header
/// from it.
fn seam_include_dir() -> PathBuf {
    repo_root().join("backends/c/runtime")
}

/// The include roots of the C runtimes, as a consumer of their published
/// headers is given them: the C runtime, the C forge runtime and the C seam
/// runtime, each an exported target of its own.
fn published_include_dirs() -> [PathBuf; 3] {
    [core_include_dir(), forge_include_dir(), seam_include_dir()]
}

/// Compile one header as a standalone C++17 translation unit.
///
/// The header is included by absolute path so the check lands on this
/// exact file rather than whichever same-named header the include path
/// happens to resolve first.
fn compile_header_as_cxx17(header: &Path, include_dirs: &[PathBuf]) -> Result<(), String> {
    compile_header_as_cxx(header, include_dirs, &["-std=c++17"])
}

/// What a C++ program that includes a C runtime's header is held to: ISO
/// C++20, where an extension the compiler accepts is a warning and every
/// warning an error.
const PEDANTIC_CXX20: [&str; 3] = ["-std=c++20", "-Wpedantic", "-Werror"];

/// Compile one header as a standalone C++ translation unit, with `options`
/// (the standard among them) before the include directories.
fn compile_header_as_cxx(
    header: &Path,
    include_dirs: &[PathBuf],
    options: &[&str],
) -> Result<(), String> {
    let dir = tempdir().expect("tempdir");
    let tu = dir.path().join("tu.cpp");
    std::fs::write(
        &tu,
        format!(
            "#include \"{}\"\nint main() {{ return 0; }}\n",
            header.display()
        ),
    )
    .expect("write translation unit");

    let mut cmd = Command::new(cxx_compiler());
    cmd.args(options).arg("-fsyntax-only");
    for inc in include_dirs {
        cmd.arg(format!("-I{}", inc.display()));
    }
    cmd.arg(&tu);

    let out = cmd.output().expect("run C++ compiler");
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).to_string())
    }
}

fn headers_in(dir: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", dir.display()))
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|ext| ext == "h"))
        .collect();
    found.sort();
    found
}

/// Every hand-written public header compiles standalone as C++17.
///
/// The directory is walked rather than listing files, so a header added
/// later is covered without anyone remembering to register it. An empty
/// directory fails instead of passing over an empty set.
#[test]
fn published_c_headers_compile_as_cxx17() {
    // Each directory is read without descending, so the test profile's runtime
    // (`sce/test/`), which a generated test component and the tables of a
    // test include, is a root of its own.
    let roots = [
        core_include_dir().join("sce"),
        core_include_dir().join("sce/test"),
        forge_include_dir().join("sce/c/forge"),
    ];
    let include_dirs = published_include_dirs();

    let mut checked = 0usize;
    let mut failures = Vec::new();
    for root in &roots {
        let headers = headers_in(root);
        assert!(
            !headers.is_empty(),
            "no headers under {} — the gate cannot report a pass over an empty set",
            root.display()
        );
        for header in headers {
            checked += 1;
            if let Err(stderr) = compile_header_as_cxx17(&header, &include_dirs) {
                failures.push(format!("{}\n{stderr}", header.display()));
            }
        }
    }

    assert!(
        failures.is_empty(),
        "{} of {checked} published header(s) do not compile as C++17, though each \
         opens `extern \"C\"` and so claims to be consumable from C++:\n---\n{}",
        failures.len(),
        failures.join("\n---\n")
    );
}

/// Every header of the C runtimes compiles standalone as C++20 under
/// `-Wpedantic -Werror`.
///
/// A C++ program that calls a C library generated in the C11 lane includes
/// these headers beside the C++ forge runtime's (docs/adr/0111, order step 4),
/// so each is held to ISO C++ and not to what a compiler accepts of C in C++.
/// An index designator, a compound literal, a flexible array member, an
/// anonymous struct and a variable-length array each pass the C++17 test above
/// as an extension and fail here. C++20 because a standard seam's initial state
/// is a designated initializer. The roots are the C runtime (`sce/`, its test
/// profile and its generated enumerations), the C forge runtime and the
/// standard seams' headers, each read without descending; an empty root fails.
/// The CTest row `c11_runtime_headers_are_pedantic_cxx20` scans the same trees.
#[test]
fn c_runtime_headers_compile_as_pedantic_cxx20() {
    let roots = [
        core_include_dir().join("sce"),
        core_include_dir().join("sce/test"),
        core_include_dir().join("sce/generated"),
        forge_include_dir().join("sce/c/forge"),
        seam_include_dir().join("seams/generated"),
    ];
    let include_dirs = published_include_dirs();

    let mut checked = 0usize;
    let mut failures = Vec::new();
    for root in &roots {
        let headers = headers_in(root);
        assert!(
            !headers.is_empty(),
            "no headers under {} — the gate cannot report a pass over an empty set",
            root.display()
        );
        for header in headers {
            checked += 1;
            if let Err(stderr) = compile_header_as_cxx(&header, &include_dirs, &PEDANTIC_CXX20) {
                failures.push(format!("{}\n{stderr}", header.display()));
            }
        }
    }

    assert!(
        failures.is_empty(),
        "{} of {checked} C runtime header(s) do not compile as C++20 under -Wpedantic \
         -Werror, though a C++ unit includes them beside the C++ forge runtime:\n---\n{}",
        failures.len(),
        failures.join("\n---\n")
    );
}

/// A generated C11 state-machine header compiles standalone as C++17.
///
/// This is the shape that broke: `state_machine.h.jinja2` emitted three
/// `_Static_assert` invariants below an `extern "C"` block, so every one
/// of the generated `_sm.h` headers was unparseable as C++.
#[test]
fn generated_c11_state_machine_header_compiles_as_cxx17() {
    let dir = tempdir().expect("tempdir");
    let scxml_path = dir.path().join("cxx_consumption_probe.scxml");
    std::fs::write(
        &scxml_path,
        r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
       initial="s0" name="cxx_consumption_probe">
  <state id="s0">
    <transition event="go" target="s1"/>
  </state>
  <final id="s1"/>
</scxml>"##,
    )
    .expect("write probe scxml");

    let template_dir = sce_build::find_template_dir_for(Language::C11);
    let output = compile_scxml_lang(
        scxml_path.to_str().expect("utf-8 path"),
        &template_dir,
        Language::C11,
    )
    .expect("C11 codegen succeeds for the probe machine");

    let (header_name, header_body) = output
        .files
        .iter()
        .find(|(name, _)| name.ends_with(".h"))
        .expect("C11 codegen emits a header");

    // The macro, not the keyword — this is the regression that made
    // every generated header unparseable as C++.
    assert!(
        header_body.contains("SCE_STATIC_ASSERT("),
        "generated header lost its compile-time invariants:\n{header_body}"
    );
    assert!(
        !header_body.contains("_Static_assert("),
        "generated header writes the C11 keyword directly; it opens `extern \"C\"` \
         and so must spell the assertion through SCE_STATIC_ASSERT:\n{header_body}"
    );

    let staged = dir.path().join(header_name);
    if let Some(parent) = staged.parent() {
        std::fs::create_dir_all(parent).expect("create output dir");
    }
    std::fs::write(&staged, header_body).expect("stage generated header");

    let include_dirs = [core_include_dir(), dir.path().to_path_buf()];
    if let Err(stderr) = compile_header_as_cxx17(&staged, &include_dirs) {
        panic!(
            "generated C11 state-machine header does not compile as C++17, though it \
             opens `extern \"C\"`:\n{stderr}"
        );
    }
}

/// A generated C11 algorithm header that writes its value through `sce_out_`
/// compiles standalone as C++17 and as C11.
///
/// The place is declared `T *SCE_RESTRICT sce_out_` (docs/adr/0175, D11):
/// no argument overlaps it. C++ has no `restrict`, so a header that wrote the
/// C keyword would stop parsing in every C++ unit that includes it; the macro
/// `sce/portability.h` declares is `restrict` in C and `__restrict` in C++,
/// and the header includes it. Turns red where `render_algorithm` declares
/// the place with the bare keyword, or where the algorithm template stops
/// including `sce/portability.h` for it.
#[test]
fn generated_c11_algorithm_header_with_a_restricted_place_compiles_as_cxx17_and_c11() {
    let fixture = repo_root().join("tests/forge/resources/algorithm_checked_arith.scxml");
    let output = sce_build::compile_forge_file(
        &fixture,
        Language::C11,
        &[],
        &sce_build::ForgeCompileOptions::default(),
    )
    .unwrap_or_else(|e| {
        panic!(
            "C11 codegen succeeds for algorithm_checked_arith: {}",
            e.error
        )
    });

    let dir = tempdir().expect("tempdir");
    for (name, body) in &output.files {
        let staged = dir.path().join(name);
        if let Some(parent) = staged.parent() {
            std::fs::create_dir_all(parent).expect("create output dir");
        }
        std::fs::write(&staged, body).expect("stage generated file");
    }
    let header = dir.path().join("algorithm_checked_arith.h");
    let body = std::fs::read_to_string(&header)
        .unwrap_or_else(|e| panic!("C11 codegen writes algorithm_checked_arith.h: {e}"));
    assert!(
        body.contains("int32_t *SCE_RESTRICT sce_out_")
            && body.contains("#include \"sce/portability.h\""),
        "the place is declared through SCE_RESTRICT, which the header includes:\n{body}"
    );
    assert!(
        !body.contains("*restrict "),
        "the header writes the C keyword, which no C++ unit parses:\n{body}"
    );

    let include_dirs = [
        core_include_dir(),
        forge_include_dir(),
        dir.path().to_path_buf(),
    ];
    if let Err(stderr) = compile_header_as_cxx17(&header, &include_dirs) {
        panic!(
            "generated C11 algorithm header does not compile as C++17, though a C++ unit \
             includes it:\n{stderr}"
        );
    }

    let tu = dir.path().join("tu.c");
    std::fs::write(
        &tu,
        format!(
            "#include \"{}\"\nint main(void) {{ return 0; }}\n",
            header.display()
        ),
    )
    .expect("write translation unit");
    let mut cmd = Command::new(cxx_compiler());
    cmd.args(["-x", "c", "-std=c11", "-fsyntax-only"]);
    for inc in &include_dirs {
        cmd.arg(format!("-I{}", inc.display()));
    }
    let out = cmd.arg(&tu).output().expect("run C compiler");
    assert!(
        out.status.success(),
        "generated C11 algorithm header does not compile as C11:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// The probes a read of a C11 map looks a key up by (`SCE_MAP_KEY_*`,
/// `sce/c/forge/map.h`) write, in a C++ unit, the canonical bytes of the value
/// they are made of.
///
/// A generated algorithm that reads a map is an inline function of its header,
/// so a C++ unit that includes the header compiles its probes. In C a probe is
/// the address of a compound literal; C++ has none and takes the address of no
/// temporary, so there each is an object that answers the address of the value
/// it holds. The program compares each probe with a key a map holds, under C++17
/// and under ISO C++20 with every warning an error. Red where a probe is a
/// compound literal again, or where it answers another value or the address of
/// one that is gone.
#[test]
fn the_probes_of_a_c_map_key_read_the_same_key_in_cxx() {
    const PROGRAM: &str = r#"#include "sce/c/forge/map.h"

#include <cstdio>

static int failures = 0;

static void expect(bool held, const char *what) {
    if (!held) {
        std::fprintf(stderr, "%s\n", what);
        ++failures;
    }
}

int main() {
    const uint16_t seven = 7u;
    const int32_t minus_one = -1;
    const bool yes = true;
    const char *red = "red";
    const uint8_t octets[] = {0x00u, 0xffu};
    const sce_forge_bytes_view_t two = {octets, sizeof(octets)};
    expect(sce_map_same_key(&seven, sce_map_key_uint16, SCE_MAP_KEY_UINT(7), sce_map_key_uint64), "the probe of 7");
    expect(!sce_map_same_key(&seven, sce_map_key_uint16, SCE_MAP_KEY_UINT(8), sce_map_key_uint64), "the probe of 8");
    expect(sce_map_same_key(&minus_one, sce_map_key_int32, SCE_MAP_KEY_INT(-1), sce_map_key_int64), "the probe of -1");
    expect(sce_map_same_key(&yes, sce_map_key_bool, SCE_MAP_KEY_BOOL(true), sce_map_key_bool), "the probe of true");
    expect(!sce_map_same_key(&yes, sce_map_key_bool, SCE_MAP_KEY_BOOL(false), sce_map_key_bool), "the probe of false");
    expect(sce_map_same_key(&red, sce_map_key_text_at, SCE_MAP_KEY_TEXT("red"), sce_map_key_text_at),
           "the probe of a text");
    expect(!sce_map_same_key(&red, sce_map_key_text_at, SCE_MAP_KEY_TEXT("blue"), sce_map_key_text_at),
           "the probe of another text");
    expect(sce_map_same_key(&two, sce_map_key_bytes_view, SCE_MAP_KEY_BYTES(two), sce_map_key_bytes_view),
           "the probe of a byte string");
    return failures == 0 ? 0 : 1;
}
"#;
    let dir = tempdir().expect("tempdir");
    let source = dir.path().join("probes.cpp");
    std::fs::write(&source, PROGRAM).expect("write the program");
    for (label, options) in [
        ("C++17", &["-std=c++17"][..]),
        ("C++20", &PEDANTIC_CXX20[..]),
    ] {
        let program = dir.path().join(format!("probes_{}", &label[3..]));
        let mut command = Command::new(cxx_compiler());
        command.args(options);
        for inc in published_include_dirs() {
            command.arg(format!("-I{}", inc.display()));
        }
        let built = command
            .arg(&source)
            .arg("-o")
            .arg(&program)
            .output()
            .expect("run the C++ compiler");
        assert!(
            built.status.success(),
            "a {label} unit that looks a key of a C map up does not compile:\n{}",
            String::from_utf8_lossy(&built.stderr)
        );
        let ran = Command::new(&program).output().expect("run the program");
        assert!(
            ran.status.success(),
            "a probe made in {label} reads another key than the value it is made of:\n{}",
            String::from_utf8_lossy(&ran.stderr)
        );
    }
}

/// Write the C11 of the forge document `document` into `out`.
fn generate_a_forge_unit(document: &Path, out: &Path) {
    let output = sce_build::compile_forge_file(
        document,
        Language::C11,
        &[],
        &ForgeCompileOptions::default(),
    )
    .unwrap_or_else(|e| panic!("{} generates for C11: {}", document.display(), e.error));
    write_output(&output, out);
}

/// A test template that replaces octets of its parameter (`<sce:replace>`) matches
/// the same values in a C unit and in a C++ unit that includes its header.
///
/// Its `_matches` is an inline function of the header and compares a value with
/// octets no string literal can write, since the parameter gives some of them. In C
/// they are an array written as a compound literal; C++ takes the address of no
/// temporary array, so there an object of the expression holds them
/// (`SCE_FORGE_BYTES_WRITTEN`, `sce/c/forge/bytes.h`). The program asks for the octet
/// written in its place, for the parameter's octets before and after it, and for the
/// parameter's length. Red where the header writes the compound literal itself, and
/// where the object answers another octet or the address of one that is gone.
#[test]
fn a_replacement_of_a_template_matches_the_same_values_in_c_and_in_cxx() {
    const PROGRAM: &str = r#"#include "echo_changed.h"

#include <stdio.h>
#include <string.h>

static int failures = 0;

static void expect(bool held, const char *what) {
    if (!held) {
        fprintf(stderr, "%s\n", what);
        ++failures;
    }
}

static bool matches(uint8_t first, uint8_t second, uint8_t third, uint8_t fourth, unsigned len) {
    const uint8_t given[4] = {0x01u, 0x02u, 0x03u, 0x04u};
    const uint8_t held[4] = {first, second, third, fourth};
    sce_static_bytes_4_t param;
    echo_changed_value_t value;
    memset(&param, 0, sizeof(param));
    memset(&value, 0, sizeof(value));
    memcpy(param.data, given, sizeof(given));
    param.len = 4u;
    memcpy(value.cookie.data, held, sizeof(held));
    value.cookie.len = len;
    return echo_changed_matches(&value, param);
}

int main(void) {
    expect(matches(0x01u, 0xffu, 0x03u, 0x04u, 4u), "the parameter with its octet replaced");
    expect(!matches(0x01u, 0x02u, 0x03u, 0x04u, 4u), "the parameter as it was given");
    expect(!matches(0x09u, 0xffu, 0x03u, 0x04u, 4u), "another octet before the one replaced");
    expect(!matches(0x01u, 0xffu, 0x03u, 0x09u, 4u), "another octet after the one replaced");
    expect(!matches(0x01u, 0xffu, 0x03u, 0x04u, 3u), "fewer octets than the parameter holds");
    return failures == 0 ? 0 : 1;
}
"#;
    let dir = tempdir().expect("tempdir");
    let documents = repo_root().join("sce-build/tests/fixtures/ttcn3_export");
    for document in ["cookie_echo.scxml", "echo_changed.scxml"] {
        generate_a_forge_unit(&documents.join(document), dir.path());
    }
    for (label, language, standard) in [("C11", "c", "-std=c11"), ("C++17", "c++", "-std=c++17")] {
        let source = dir.path().join(format!("replaced_{language}.txt"));
        std::fs::write(&source, PROGRAM).expect("write the program");
        let program = dir.path().join(format!("replaced_{language}"));
        let mut command = Command::new(cxx_compiler());
        command.args(["-x", language, standard]);
        for inc in published_include_dirs() {
            command.arg(format!("-I{}", inc.display()));
        }
        let built = command
            .arg(format!("-I{}", dir.path().display()))
            .arg(&source)
            .arg("-o")
            .arg(&program)
            .output()
            .expect("run the compiler");
        assert!(
            built.status.success(),
            "a {label} unit that includes the header of a template that replaces octets does \
             not compile:\n{}",
            String::from_utf8_lossy(&built.stderr)
        );
        let ran = Command::new(&program).output().expect("run the program");
        assert!(
            ran.status.success(),
            "the template matches other values in {label}:\n{}",
            String::from_utf8_lossy(&ran.stderr)
        );
    }
}

/// The directory of the documents of the links and of the machines that import
/// them.
const LINK_EVENTS: &str = "tests/forge/conformance/link_events";

/// The documents `document` imports whose units its own includes, each after what
/// it imports itself, `document` left out: those the integration build generates
/// beside a machine. An event schema is read into the machine that imports it,
/// which includes no unit of it, and no link of these includes the unit of a
/// document of the standard library. A header that came to include either would
/// not find it here, and the gate would say so.
fn imported_beside(document: &Path, found: &mut Vec<PathBuf>) {
    let text = std::fs::read_to_string(document)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", document.display()));
    let dir = document.parent().expect("a document is in a directory");
    for import in text.split("<sce:import ").skip(1) {
        let tag = import.split_once("/>").map_or(import, |(tag, _)| tag);
        let (_, rest) = tag
            .split_once("src=\"")
            .unwrap_or_else(|| panic!("{}: an import names no src: {tag}", document.display()));
        let src = rest.split('"').next().unwrap_or_default();
        if src.starts_with("sce:std/") || tag.contains("kind=\"event-schema\"") {
            continue;
        }
        let path = dir.join(src);
        if !found.contains(&path) {
            imported_beside(&path, found);
            found.push(path);
        }
    }
}

/// Write each file of `output` into `out`.
fn write_output(output: &sce_build::generator::GeneratedOutput, out: &Path) {
    for (name, body) in &output.files {
        std::fs::write(out.join(name), body).expect("write a generated file");
    }
}

/// The C11 of `machine` and of every document it imports, written into `out`:
/// the machine's header beside those of the units it includes.
fn generate_with_what_it_imports(machine: &Path, out: &Path) {
    let mut imported = Vec::new();
    imported_beside(machine, &mut imported);
    let imported: Vec<&Path> = imported.iter().map(PathBuf::as_path).collect();
    let outputs = compile_scxml_with_imports(
        &[machine],
        &imported,
        &sce_build::find_template_dir_for(Language::C11),
        Language::C11,
        &ForgeCompileOptions::default(),
        None,
    )
    .unwrap_or_else(|e| panic!("{} generates for C11: {e:?}", machine.display()));
    for (_, output) in &outputs {
        write_output(output, out);
    }
}

/// The C11 of `static_code_bits` and of the algorithm it calls, which looks a key
/// of a map up in the body its header holds. The two are generated apart, as the
/// integration build generates them: the records the machine holds have no C11
/// unit, since one of them holds a map (docs/adr/0108, D13).
fn generate_a_machine_and_its_map_algorithm(out: &Path) {
    let fixtures = repo_root().join("sce-build/tests/fixtures/static_datamodel");
    let machine = compile_scxml_lang(
        fixtures
            .join("static_code_bits.scxml")
            .to_str()
            .expect("utf-8 path"),
        &sce_build::find_template_dir_for(Language::C11),
        Language::C11,
    )
    .expect("static_code_bits generates for C11");
    write_output(&machine, out);
    let algorithm = sce_build::compile_forge_file(
        &fixtures.join("algorithm_code_bits.scxml"),
        Language::C11,
        &[],
        &ForgeCompileOptions::default(),
    )
    .unwrap_or_else(|e| panic!("algorithm_code_bits generates for C11: {}", e.error));
    write_output(&algorithm, out);
    let header = std::fs::read_to_string(out.join("code_bits.h"))
        .expect("the header static_code_bits includes for its algorithm");
    assert!(
        header.contains("SCE_MAP_KEY_TEXT("),
        "the algorithm looks a key up by a probe in its header:\n{header}"
    );
}

/// Run the CTest gate `c11_headers_are_cxx_consumable`
/// (`backends/c/tests/cxx_consumption_gate.cmake`) over the headers under
/// `roots`, given `inbox_options` as what a deployment with an inbox compiles
/// with: whether it passed, and what it said.
fn ctest_gate(roots: &[PathBuf], inbox_options: Option<&str>) -> (bool, String) {
    let work = tempdir().expect("tempdir");
    let joined = |dirs: &[PathBuf]| {
        dirs.iter()
            .map(|dir| dir.display().to_string())
            .collect::<Vec<_>>()
            .join("|")
    };
    let mut command = Command::new("cmake");
    command
        .arg(format!("-DSCE_CXX_COMPILER={}", cxx_compiler()))
        .arg("-DSCE_CXX_STANDARD=17")
        .arg(format!("-DSCE_SCAN_ROOTS={}", joined(roots)))
        .arg(format!(
            "-DSCE_INCLUDE_DIRS={}",
            joined(&published_include_dirs())
        ))
        .arg(format!("-DSCE_WORK_DIR={}", work.path().display()));
    if let Some(options) = inbox_options {
        command.arg(format!("-DSCE_INBOX_OPTIONS={options}"));
    }
    let out = command
        .arg("-P")
        .arg(repo_root().join("backends/c/tests/cxx_consumption_gate.cmake"))
        .output()
        .expect("run cmake, which configures this repository's C and C++ trees");
    (
        out.status.success(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

/// `said` on one line: CMake breaks the lines of a message where it is wide.
fn one_line(said: &str) -> String {
    said.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What a deployment that declares an inbox compiles its machines with, as the
/// CTest gate is given it.
const INBOX_OPTIONS: &str = "-DSCE_MAX_INBOX=16|-DSCE_INBOX_ATOMIC_RMW_WIDTH=64";

/// The header of each machine the C11 integration programs run over a link, and
/// of each unit it includes, is one a C++ unit includes: the CTest gate, run
/// over them as they are generated, passes. `static_code_bits` stands among them
/// for the machines whose algorithm looks a key of a map up in its header.
///
/// The machines are those `backends/c/tests/CMakeLists.txt` registers from the
/// directory of the links, so one added there is held here. Red where the header
/// of a machine does not find its link's, where a probe of a map key is C alone,
/// and where a machine that keeps host handles is not compiled as the deployment
/// it asks for.
#[test]
fn generated_c11_headers_of_a_machine_and_its_links_are_cxx_consumable() {
    let registered = std::fs::read_to_string(repo_root().join("backends/c/tests/CMakeLists.txt"))
        .expect("read the C11 integration build");
    let mut machines: Vec<PathBuf> = registered
        .lines()
        .filter_map(|line| line.trim().strip_prefix("SCXML_FILE \""))
        .filter_map(|rest| rest.split('"').next()?.rsplit('/').next())
        .map(|name| repo_root().join(LINK_EVENTS).join(name))
        .filter(|path| path.is_file())
        .collect();
    machines.sort();
    machines.dedup();
    assert!(
        machines
            .iter()
            .any(|path| path.ends_with("link_events_subscribers.scxml"))
            && machines.len() >= 20,
        "the machines over links are read from the C11 integration build, not {machines:?}"
    );

    let dir = tempdir().expect("tempdir");
    let mut roots: Vec<PathBuf> = machines
        .iter()
        .map(|machine| {
            let out = dir
                .path()
                .join(machine.file_stem().expect("a document has a name"));
            std::fs::create_dir_all(&out).expect("an output directory");
            generate_with_what_it_imports(machine, &out);
            out
        })
        .collect();
    let map_algorithm = dir.path().join("static_code_bits");
    std::fs::create_dir_all(&map_algorithm).expect("an output directory");
    generate_a_machine_and_its_map_algorithm(&map_algorithm);
    roots.push(map_algorithm);
    let (passed, said) = ctest_gate(&roots, Some(INBOX_OPTIONS));
    assert!(
        passed,
        "a generated C11 header opens `extern \"C\"` and no C++ unit includes it:\n{said}"
    );
}

/// The CTest gate compiles a header that asks for an inbox as the deployment it
/// asks for, and holds it to that: one that compiles there passes, one that is C
/// alone is refused there too, and with no such deployment to compile it as,
/// both are. A header refused is counted once, whatever the compiler quotes of
/// it: a `;` in the message splits a list of CMake.
#[test]
fn the_ctest_gate_holds_a_header_to_the_deployment_it_asks_for() {
    const ASKS: &str = "#ifndef SCE_MAX_INBOX\n\
        #error \"m keeps host handles: declare SCE_MAX_INBOX above zero (docs/adr/0111, D3)\"\n\
        #endif\n";
    let dir = tempdir().expect("tempdir");
    let root = |name: &str, body: &str| {
        let root = dir.path().join(name);
        std::fs::create_dir_all(&root).expect("a scan root");
        std::fs::write(root.join("m_sm.h"), format!("{ASKS}{body}")).expect("write a header");
        root
    };
    let sound = root("sound", "typedef struct { int held; } m_t;\n");
    let c_alone = root("c_alone", "_Static_assert(1, \"C alone\");\n");

    let (passed, said) = ctest_gate(std::slice::from_ref(&sound), Some(INBOX_OPTIONS));
    assert!(
        passed,
        "a header is compiled as the deployment it asks for:\n{said}"
    );
    let (passed, said) = ctest_gate(&[sound.clone(), c_alone], Some(INBOX_OPTIONS));
    assert!(
        !passed && one_line(&said).contains("1 of 2 header(s) do not compile"),
        "a header that is C alone under an inbox is refused, and it alone:\n{said}"
    );
    let (passed, said) = ctest_gate(&[sound], None);
    assert!(
        !passed && one_line(&said).contains("declare SCE_MAX_INBOX above zero"),
        "with no deployment to compile it as, the header's refusal stands:\n{said}"
    );
}

/// `SCE_STATIC_ASSERT` diagnoses a false condition in both languages.
///
/// A macro that expands to nothing would satisfy every "compiles as
/// C++" check above while silently dropping the layout invariants it
/// replaced. Compiling a deliberately false assertion is what
/// distinguishes a working lowering from an inert one.
#[test]
fn static_assert_macro_rejects_a_false_condition_in_both_languages() {
    let dir = tempdir().expect("tempdir");
    let body = "#include <sce/portability.h>\n\
                SCE_STATIC_ASSERT(sizeof(char) == 99, \"deliberately false\");\n\
                int main(void) { return 0; }\n";

    let cases: [(&str, &str, &str); 2] = [
        ("C++17", "probe.cpp", "-std=c++17"),
        ("C11", "probe.c", "-std=c11"),
    ];
    for (label, filename, std_flag) in cases {
        let src = dir.path().join(filename);
        std::fs::write(&src, body).expect("write probe");
        let out = Command::new(cxx_compiler())
            .arg("-x")
            .arg(if filename.ends_with(".c") { "c" } else { "c++" })
            .arg(std_flag)
            .arg("-fsyntax-only")
            .arg(format!("-I{}", core_include_dir().display()))
            .arg(&src)
            .output()
            .expect("run compiler");
        assert!(
            !out.status.success(),
            "SCE_STATIC_ASSERT accepted a false condition under {label} — the macro \
             is inert there, so every invariant written through it is unchecked"
        );
    }
}
