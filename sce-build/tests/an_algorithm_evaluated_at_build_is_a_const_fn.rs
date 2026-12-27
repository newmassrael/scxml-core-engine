// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! An algorithm evaluated at build (docs/adr/0231) is, in Rust, a `const fn`,
//! held to the documents under `sce-build/tests/fixtures/build_time/`:
//!
//! * `build_checksum` reads each byte of what it is lent at an index its loop
//!   proves inside and walks the same bytes again; `build_scaled` compares a
//!   value of an enum and checks a sum it cannot prove; `build_swapped` builds
//!   a record and returns it; `build_combined` calls two of them, one for its
//!   failure alone and one for its value, and hands either failure on.
//! * Each is a `pub const fn`, and its body holds no `?`, no `for` and no
//!   `==` of two values of an enum, none of which a constant evaluates.
//! * A program whose constants call them compiles, and each constant is the
//!   value the call answers at run time: the overflow the sum cannot prove is
//!   the same failure at build as where it runs (D2).
//! * A constant that takes the value of a call that fails is a compile error,
//!   as a proven read past the end is (the runtime's own doctests).
//! * A construct no constant evaluates, and a call of an algorithm that is not
//!   evaluated at build, are refused by name (D5).

use crate::common;

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::generator::Language;
use sce_build::ForgeCompileOptions;

/// The fixtures, in the order a crate of their units declares them.
const UNITS: [&str; 6] = [
    "build_level.scxml",
    "build_point.scxml",
    "build_checksum.scxml",
    "build_scaled.scxml",
    "build_swapped.scxml",
    "build_combined.scxml",
];

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/build_time")
}

/// The Rust unit of the document at `path`, whose file is named for its
/// stem, as `(file, text)`.
fn unit_at(path: &Path) -> (String, String) {
    let output =
        sce_build::compile_forge_file(path, Language::Rust, &[], &ForgeCompileOptions::default())
            .unwrap_or_else(|e| {
                panic!("{} does not generate on Rust: {}", path.display(), e.error)
            });
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .expect("a UTF-8 file name");
    output
        .files
        .into_iter()
        .find(|(file, _)| file.strip_suffix(".rs") == Some(stem))
        .unwrap_or_else(|| panic!("{}: no Rust unit named for it", path.display()))
}

/// The Rust unit of the fixture `name`.
fn unit(name: &str) -> (String, String) {
    unit_at(&fixtures().join(name))
}

/// What Rust says of the document `text`, written as `name` beside the
/// fixtures and the documents `others` (each `(name, text)`): the refusal's
/// text, or a panic where the document is generated.
fn refused(name: &str, text: &str, others: &[(&str, &str)]) -> String {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for fixture in UNITS {
        std::fs::copy(fixtures().join(fixture), dir.path().join(fixture)).expect("copy a fixture");
    }
    for (other, written) in others {
        std::fs::write(dir.path().join(other), written).expect("write a document beside it");
    }
    let path = dir.path().join(name);
    std::fs::write(&path, text).expect("write the document");
    match sce_build::compile_forge_file(&path, Language::Rust, &[], &ForgeCompileOptions::default())
    {
        Ok(_) => panic!("{name} is generated, and a constant cannot evaluate it:\n{text}"),
        Err(refusal) => refusal.error.to_string(),
    }
}

/// Whether `text` holds `needle`, with `text` in the failure.
fn holds(text: &str, needle: &str) {
    assert!(text.contains(needle), "the unit holds `{needle}`:\n{text}");
}

/// Each algorithm the fixtures declare evaluated at build is a `const fn`,
/// and its body is written as a constant evaluates it: a slice walked by its
/// own pattern, a failure handed on by a `match`, and two values of an enum
/// compared by the numbers they carry. Turns red where the template prints
/// `pub fn` for such an algorithm, or where a body of one is written as any
/// other algorithm's is.
#[test]
fn an_algorithm_evaluated_at_build_is_a_const_fn() {
    let (_, checksum) = unit("build_checksum.scxml");
    holds(
        &checksum,
        "pub const fn build_checksum(data: &[u8]) -> u32 {",
    );
    holds(&checksum, "sce_forge_runtime::algorithm::proven::at(");
    holds(
        &checksum,
        "sce_forge_runtime::algorithm::proven::u32::add(i, 1)",
    );
    holds(&checksum, "let mut sce_walk_b: &[_] = data;");
    holds(
        &checksum,
        "while let [sce_first_b, sce_rest_b @ ..] = sce_walk_b {",
    );
    holds(&checksum, "let b = *sce_first_b;");
    assert!(
        !checksum.contains("for "),
        "no loop of an iterator:\n{checksum}"
    );

    let (_, scaled) = unit("build_scaled.scxml");
    holds(&scaled, "pub const fn build_scaled(");
    holds(&scaled, ".to_underlying() == ");
    holds(
        &scaled,
        "sce_forge_runtime::algorithm::checked::u16::add(p.x, p.y)",
    );
    holds(&scaled, "Err(sce_failure) => return Err(sce_failure)");
    assert!(
        !scaled.contains(")?"),
        "no failure handed on by `?`:\n{scaled}"
    );

    let (_, swapped) = unit("build_swapped.scxml");
    holds(&swapped, "pub const fn build_swapped(");

    let (_, combined) = unit("build_combined.scxml");
    holds(&combined, "pub const fn build_combined(");
    holds(
        &combined,
        "if let Err(sce_failure) = build_scaled::build_scaled(",
    );
    assert!(
        !combined.contains(")?"),
        "no failure handed on by `?`:\n{combined}"
    );
}

/// The same documents with the attribute left out are the functions they
/// were: an algorithm says where it is evaluated, and one that says nothing is
/// evaluated where it runs alone. Turns red where every algorithm is printed a
/// `const fn`.
#[test]
fn an_algorithm_that_says_nothing_stays_a_fn() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let text = std::fs::read_to_string(fixtures().join("build_checksum.scxml"))
        .expect("read the fixture")
        .replace(" evaluated-at-build=\"true\"", "");
    let path = dir.path().join("build_checksum.scxml");
    std::fs::write(&path, text).expect("write the document");
    let (_, checksum) = unit_at(&path);
    holds(&checksum, "pub fn build_checksum(data: &[u8]) -> u32 {");
    holds(&checksum, "for &b in data.iter() {");
}

/// A program of the units whose constants call the algorithms, built and run:
/// each constant is the value the call answers at run time, the overflow the
/// sum cannot prove among them. Turns red where a body is written with a
/// construct no constant evaluates, or where the runtime's checked sum judges
/// an overflow at build otherwise than where it runs.
#[test]
fn a_constant_of_the_caller_is_the_value_the_call_answers_at_run_time() {
    let Some(rustc) = sce_build::toolchain::require_any_or_skip(
        &["rustc"],
        "build a program whose constants call generated algorithms",
    ) else {
        return;
    };
    let crate_dir = tempfile::tempdir().expect("a scratch directory");
    let modules = write_units(crate_dir.path());
    let runtime = tempfile::tempdir().expect("a scratch directory for the runtime");
    let flags = common::rust_runtime::rustc_flags(runtime.path());

    let lib = crate_dir.path().join("lib.rs");
    std::fs::write(&lib, &modules).expect("write the crate root");
    let checked = Command::new(&rustc)
        .args([
            "--edition=2021",
            "--crate-type=lib",
            "--emit=metadata",
            "-D",
            "warnings",
            "--out-dir",
        ])
        .arg(crate_dir.path().join("out"))
        .arg(&lib)
        .args(&flags)
        .output()
        .expect("rustc runs");
    assert!(
        checked.status.success(),
        "the generated Rust does not compile under -D warnings:\n{}",
        String::from_utf8_lossy(&checked.stderr)
    );

    let main = crate_dir.path().join("main.rs");
    std::fs::write(&main, format!("{modules}{PROGRAM}")).expect("write the program");
    let program = crate_dir.path().join("probe");
    let built = Command::new(&rustc)
        .args(["--edition=2021", "--crate-type=bin", "-o"])
        .arg(&program)
        .arg(&main)
        .args(&flags)
        .output()
        .expect("rustc runs");
    assert!(
        built.status.success(),
        "the program whose constants call the algorithms does not build:\n{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let ran = Command::new(&program).output().expect("the program runs");
    assert!(
        ran.status.success(),
        "a constant is not the value the call answers at run time:\n{}",
        String::from_utf8_lossy(&ran.stderr)
    );
}

/// A constant that takes the value of a call that fails is refused where the
/// crate is built: the sum of 65535 and 1 is the overflow it is at run time,
/// and the constant's own `panic!` of it is an error of the evaluation
/// (E0080). Turns red where the checked sum answers a value at build.
#[test]
fn a_constant_of_a_failed_call_is_a_compile_error() {
    let Some(rustc) = sce_build::toolchain::require_any_or_skip(
        &["rustc"],
        "build a constant of a generated algorithm that fails",
    ) else {
        return;
    };
    let crate_dir = tempfile::tempdir().expect("a scratch directory");
    let modules = write_units(crate_dir.path());
    let runtime = tempfile::tempdir().expect("a scratch directory for the runtime");
    let flags = common::rust_runtime::rustc_flags(runtime.path());
    let lib = crate_dir.path().join("lib.rs");
    std::fs::write(&lib, format!("{modules}{OVERFLOWED}")).expect("write the crate root");
    let out = Command::new(&rustc)
        .args([
            "--edition=2021",
            "--crate-type=lib",
            "--emit=metadata",
            "--out-dir",
        ])
        .arg(crate_dir.path().join("out"))
        .arg(&lib)
        .args(&flags)
        .output()
        .expect("rustc runs");
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success() && said.contains("E0080"),
        "a constant of a call that overflows is an error of its evaluation:\n{said}"
    );
}

/// An algorithm evaluated at build whose body takes the larger of two numbers,
/// which Rust's `Ord` computes, is refused at the expression by name.
#[test]
fn a_construct_no_constant_evaluates_is_refused_by_name() {
    let why = refused(
        "build_larger.scxml",
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="build_larger" version="1.0">
  <sce:signature evaluated-at-build="true">
    <sce:param name="a" type="uint16"/>
    <sce:param name="b" type="uint16"/>
    <sce:return type="uint16"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="max(a, b)"/>
  </sce:body>
</scxml>
"#,
        &[],
    );
    assert!(
        why.contains("`max` or `min`") && why.contains("docs/adr/0231, D5"),
        "{why}"
    );
}

/// An algorithm evaluated at build that calls one that is not is refused at
/// the import by name: a `const fn` calls only functions that are `const`.
#[test]
fn a_call_of_an_algorithm_not_evaluated_at_build_is_refused_by_name() {
    let why = refused(
        "build_caller.scxml",
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="build_caller" version="1.0">
  <sce:import kind="algorithm" src="build_plain.scxml" as="Plain"/>
  <sce:signature evaluated-at-build="true">
    <sce:param name="a" type="uint16"/>
    <sce:return type="uint16"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="Plain(a)"/>
  </sce:body>
</scxml>
"#,
        &[("build_plain.scxml", PLAIN)],
    );
    assert!(
        why.contains("which is not evaluated at build") && why.contains("'Plain'"),
        "{why}"
    );
}

/// An algorithm that says nothing of where it is evaluated: a `fn`, which no
/// constant calls.
const PLAIN: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="build_plain" version="1.0">
  <sce:signature>
    <sce:param name="a" type="uint16"/>
    <sce:return type="uint16"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="a"/>
  </sce:body>
</scxml>
"#;

/// Every unit of [`UNITS`] written into `dir`, and the module lines of a
/// crate root that declares them.
fn write_units(dir: &Path) -> String {
    let mut modules = String::new();
    for name in UNITS {
        let (file, text) = unit(name);
        std::fs::write(dir.join(&file), text).expect("write the unit");
        modules.push_str(&format!("pub mod {};\n", file.trim_end_matches(".rs")));
    }
    modules
}

/// Constants that call each algorithm, and a `main` that calls each again
/// with its arguments hidden from the compiler (`black_box`), so the second
/// call runs where the program runs.
const PROGRAM: &str = r#"
use build_level::BuildLevel;
use build_point::BuildPointPayload;
use sce_forge_runtime::algorithm::AlgorithmError;
use std::hint::black_box;

const DATA: [u8; 4] = [1, 2, 3, 4];
const CHECKSUM: u32 = build_checksum::build_checksum(&DATA);
const SCALED: u16 = match build_scaled::build_scaled(BuildPointPayload { x: 3, y: 4 }, BuildLevel::High) {
    Ok(value) => value,
    Err(_) => panic!("3 + 4 fits a uint16"),
};
const OVERFLOWED: Result<u16, AlgorithmError> =
    build_scaled::build_scaled(BuildPointPayload { x: 65535, y: 1 }, BuildLevel::High);
const SWAPPED: BuildPointPayload = build_swapped::build_swapped(BuildPointPayload { x: 1, y: 2 });
const COMBINED: u32 = match build_combined::build_combined(&DATA, 3, 4, BuildLevel::Low) {
    Ok(value) => value,
    Err(_) => panic!("nothing overflows at the low level"),
};

fn main() {
    let data = black_box(DATA);
    assert_eq!(CHECKSUM, 66);
    assert_eq!(CHECKSUM, build_checksum::build_checksum(&data));
    assert_eq!(SCALED, 7);
    assert_eq!(
        Some(SCALED),
        build_scaled::build_scaled(black_box(BuildPointPayload { x: 3, y: 4 }), black_box(BuildLevel::High)).ok()
    );
    assert!(matches!(OVERFLOWED, Err(AlgorithmError::Overflow)));
    assert!(matches!(
        build_scaled::build_scaled(black_box(BuildPointPayload { x: 65535, y: 1 }), black_box(BuildLevel::High)),
        Err(AlgorithmError::Overflow)
    ));
    let swapped = build_swapped::build_swapped(black_box(BuildPointPayload { x: 1, y: 2 }));
    assert_eq!((SWAPPED.x, SWAPPED.y), (2, 1));
    assert_eq!((SWAPPED.x, SWAPPED.y), (swapped.x, swapped.y));
    assert_eq!(COMBINED, 66 ^ 3);
    assert_eq!(
        Some(COMBINED),
        build_combined::build_combined(&data, black_box(3), black_box(4), black_box(BuildLevel::Low)).ok()
    );
}
"#;

/// A constant that takes the value of a call whose sum overflows.
const OVERFLOWED: &str = r#"
pub const OVERFLOWED: u16 = match build_scaled::build_scaled(
    build_point::BuildPointPayload { x: 65535, y: 1 },
    build_level::BuildLevel::High,
) {
    Ok(value) => value,
    Err(_) => panic!("65535 + 1 overflows a uint16"),
};
"#;
