// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Two texts are compared by standard documents generic over the bound of what
//! they take (docs/adr/0166): `sce:std/text/ascii_lower` gives the text whose
//! equality is equality without regard to the case of ASCII letters,
//! `sce:std/text/ascii_lower_is` says whether a text at hand is that one, and
//! `sce:std/text/text_before` says which of two texts comes first by their UTF-8
//! bytes, the order a map or a set of texts is walked in (docs/adr/0207).
//!
//! * Each is instantiated at the least bound, at one in between and at the bound
//!   of a long identifier, compiled and run, and held to the standard library of
//!   Rust: `str::to_ascii_lowercase` and the order of `[u8]`.
//! * The texts are every length up to the bound in characters of one to four
//!   bytes, so a letter is folded where it follows a longer character and a
//!   character is never cut.
//! * A text past the bound of `ascii_lower` is refused and not cut.
//! * The order and the comparison ask for no failure: every index they read is
//!   proved.

use crate::common;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::instance::CanonicalArgument;
use sce_build::forge::symbol_mangling::instance_unit_name;
use sce_build::forge::type_param;
use sce_build::generator::Language;
use sce_build::toolchain;
use sce_build::{compile_forge_file, ForgeCompileOptions};

/// The bounds each document is instantiated at.
const BOUNDS: [usize; 3] = [1, 9, 64];

/// What the texts are made of: letters of both cases, the characters beside them in
/// ASCII, and characters of two, three and four bytes, letters with a case of their
/// own among them, which no document here folds.
const CHARACTERS: [char; 16] = [
    'a',
    'Z',
    'A',
    'z',
    '@',
    '[',
    '`',
    '{',
    '0',
    '.',
    '\u{c5}',
    '\u{e5}',
    '\u{416}',
    '\u{20ac}',
    '\u{ff21}',
    '\u{10400}',
];

/// An instance of `document` of `stdlib/text` at `bound`: its function's name and
/// the Rust unit generated for it, as `sce-codegen generate --bound-arg` generates
/// it.
fn instance(document: &str, bound: usize) -> (String, String) {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../stdlib/text")
        .join(format!("{document}.scxml"));
    let arguments = type_param::arguments_from_flags(&[], &[format!("N={bound}")], &[])
        .expect("a bound argument");
    let output = {
        let _arguments = type_param::scope(&arguments);
        compile_forge_file(&path, Language::Rust, &[], &ForgeCompileOptions::default())
            .unwrap_or_else(|e| panic!("{document} at {bound} does not generate: {}", e.error))
    };
    let function = sce_build::filters::to_snake_case(instance_unit_name(
        document,
        &[CanonicalArgument::Bound {
            name: "N".to_string(),
            value: u32::try_from(bound).expect("a small bound"),
        }],
    ));
    let files: Vec<String> = output.files.iter().map(|(file, _)| file.clone()).collect();
    let unit = output
        .files
        .into_iter()
        .find(|(file, _)| file.strip_suffix(".rs") == Some(function.as_str()))
        .unwrap_or_else(|| panic!("{document} at {bound}: no unit named {function}: {files:?}"))
        .1;
    (function, unit)
}

/// SplitMix64: the same texts on every run.
struct Random(u64);

impl Random {
    fn below(&mut self, limit: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        let drawn = (z ^ (z >> 31)) % u64::try_from(limit).expect("a small limit");
        usize::try_from(drawn).expect("below a small limit")
    }

    /// A text of `length` bytes: characters drawn until the next would pass it, the
    /// rest filled with a letter.
    fn text(&mut self, length: usize) -> String {
        let mut text = String::new();
        loop {
            let next = CHARACTERS[self.below(CHARACTERS.len())];
            if text.len() + next.len_utf8() > length {
                break;
            }
            text.push(next);
        }
        while text.len() < length {
            text.push('Q');
        }
        text
    }
}

/// One call of a generated function: the expression whose text is printed, and what
/// it must print.
struct Call {
    expression: String,
    expected: String,
}

/// The texts of `bound`: every length up to it, twice.
fn texts(bound: usize, random: &mut Random) -> Vec<String> {
    (0..=bound)
        .chain(0..=bound)
        .map(|length| random.text(length))
        .collect()
}

/// `text` as a Rust literal, and a printed text as one line of ASCII.
fn literal(text: &str) -> String {
    format!("\"{}\"", text.escape_unicode())
}

fn lower_calls(bound: usize, module: &str, function: &str, random: &mut Random) -> Vec<Call> {
    let call = |text: &str, expected: String| Call {
        expression: format!(
            "{{ let mut out = Text::<{bound}>::new(); \
             match {module}::{function}({}, &mut out) {{ \
             Ok(()) => out.as_str().escape_unicode().to_string(), \
             Err(_) => \"refused\".to_string() }} }}",
            literal(text)
        ),
        expected,
    };
    let mut calls: Vec<Call> = texts(bound, random)
        .iter()
        .map(|text| call(text, text.to_ascii_lowercase().escape_unicode().to_string()))
        .collect();
    calls.push(call(&"q".repeat(bound + 1), "refused".to_string()));
    calls
}

fn order_calls(bound: usize, module: &str, function: &str, random: &mut Random) -> Vec<Call> {
    let texts = texts(bound, random);
    // Each text against itself, against the next, against the beginning of itself and
    // against itself with its last character replaced.
    let mut pairs: Vec<(String, String)> = Vec::new();
    for (at, text) in texts.iter().enumerate() {
        pairs.push((text.clone(), text.clone()));
        pairs.push((text.clone(), texts[(at + 1) % texts.len()].clone()));
        let mut shorter = text.clone();
        if shorter.pop().is_some() {
            pairs.push((text.clone(), shorter.clone()));
            let mut other = shorter.clone();
            other.push('m');
            pairs.push((text.clone(), other));
        }
    }
    pairs
        .iter()
        .flat_map(|(a, b)| [(a, b), (b, a)])
        .map(|(a, b)| Call {
            expression: format!("{module}::{function}({}, {})", literal(a), literal(b)),
            expected: (a.as_bytes() < b.as_bytes()).to_string(),
        })
        .collect()
}

/// Each text asked against itself, against itself folded, against another of its
/// length folded, and against itself folded and one letter longer.
fn lowered_calls(bound: usize, module: &str, function: &str, random: &mut Random) -> Vec<Call> {
    let mut calls = Vec::new();
    for text in texts(bound, random) {
        let folded = text.to_ascii_lowercase();
        let other = random.text(text.len()).to_ascii_lowercase();
        let mut longer = folded.clone();
        longer.push('m');
        let asked = [text.clone(), folded.clone(), other, longer];
        for lowered in asked.iter().filter(|lowered| lowered.len() <= bound) {
            calls.push(Call {
                expression: format!(
                    "{module}::{function}({}, {})",
                    literal(&text),
                    literal(lowered)
                ),
                expected: (folded == *lowered).to_string(),
            });
        }
    }
    calls
}

/// The order and the comparison declare no failure: their indices are proved below
/// the lengths of both texts.
#[test]
fn the_order_and_the_comparison_of_two_texts_declare_no_failure() {
    for document in ["text_before", "ascii_lower_is"] {
        for bound in BOUNDS {
            let (_, unit) = instance(document, bound);
            assert!(
                !unit.contains("AlgorithmError"),
                "{document} at {bound} declares a failure:\n{unit}"
            );
        }
    }
}

/// Every instance is compiled into one program and run: each call prints its line, and
/// the lines are what the standard library of Rust says.
#[test]
fn every_instance_folds_and_orders_as_the_standard_library_does() {
    let Some(rustc) = toolchain::require_or_skip("rustc", "run every instance of the two texts")
    else {
        return;
    };
    let mut random = Random(0x5ce0_0238_a5c1_1000);
    let mut modules = String::new();
    let mut calls = Vec::new();
    for bound in BOUNDS {
        for document in ["ascii_lower", "ascii_lower_is", "text_before"] {
            let (function, unit) = instance(document, bound);
            let module = format!("{document}_at_{bound}");
            writeln!(modules, "mod {module} {{\n{unit}\n}}").expect("write a module");
            calls.extend(match document {
                "ascii_lower" => lower_calls(bound, &module, &function, &mut random),
                "ascii_lower_is" => lowered_calls(bound, &module, &function, &mut random),
                _ => order_calls(bound, &module, &function, &mut random),
            });
        }
    }
    let mut main = String::new();
    for call in &calls {
        writeln!(main, "    println!(\"{{}}\", {});", call.expression).expect("write a call");
    }
    let dir = tempfile::tempdir().expect("a scratch directory");
    std::fs::write(
        dir.path().join("main.rs"),
        format!(
            "{modules}\n\
             type Text<const M: usize> = ::sce_forge_runtime::portable::SceString<M, ::sce_forge_runtime::portable::Inline>;\n\
             fn main() {{\n{main}}}\n"
        ),
    )
    .expect("write the program");
    let mut compile = Command::new(rustc);
    compile
        .args(["--edition", "2021", "main.rs", "-o", "probe"])
        .args(common::rust_runtime::rustc_flags(
            &dir.path().join("runtime"),
        ))
        .current_dir(dir.path());
    run(compile, "rustc");
    let mut probe = Command::new(dir.path().join("probe"));
    probe.current_dir(dir.path());
    let printed = run(probe, "the compiled program");
    let printed: Vec<&str> = printed.lines().collect();
    assert_eq!(printed.len(), calls.len(), "one line for each call");
    let wrong: Vec<String> = calls
        .iter()
        .zip(&printed)
        .filter(|(call, printed)| call.expected != **printed)
        .map(|(call, printed)| {
            format!(
                "{}\n  printed  {printed}\n  expected {}",
                call.expression, call.expected
            )
        })
        .collect();
    assert!(
        wrong.is_empty(),
        "{} of {} calls differ:\n{}",
        wrong.len(),
        calls.len(),
        wrong.join("\n")
    );
}

/// Run `command` and return its standard output, or fail with what it said.
fn run(mut command: Command, what: &str) -> String {
    let out = command
        .output()
        .unwrap_or_else(|e| panic!("run {what}: {e}"));
    assert!(
        out.status.success(),
        "{what} failed:\n{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}
