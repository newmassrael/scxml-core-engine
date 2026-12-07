// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A byte string is written as text, and a text read back as the byte string,
//! by standard documents generic over the bound of what they take
//! (docs/adr/0166; docs/adr/0192, D5): `sce:std/text/base64url`,
//! `sce:std/text/hex` and `sce:std/text/base32` take `bytes[$N]` and return
//! the text of N bytes at the bound an expression of N states, and
//! `sce:std/text/base64url_bytes` takes `string[$M]` and returns the bytes of
//! a base64url text of M characters, refusing a text that is no such text.
//!
//! * Each instance is generated on Rust under its unit's name, with the bound
//!   of its return evaluated at its argument and no parameter left in it; the
//!   encoders are proved and declare no failure, the decoder declares one.
//! * The instances are compiled and run at the least bound each takes (1 for
//!   an encoder; 2 for the decoder, whose return at 1 would hold no byte), at
//!   a bound in between and at the bound of a 32-byte tag and its text. What
//!   they write is held to RFC 4648 section 10's vectors and to a model in
//!   this file that is no copy of the documents: it shifts bits through an
//!   accumulator where they cut groups, and reads a character by a search of
//!   the alphabet where the decoder computes its value. The inputs are every
//!   length up to the bound, of seeded pseudo-random bytes, and the texts the
//!   decoder refuses.
//! * A byte string past an encoder's bound is refused, not cut: the text of
//!   N + 1 bytes is longer than the text of N.

mod common;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::instance::CanonicalArgument;
use sce_build::forge::symbol_mangling::instance_unit_name;
use sce_build::forge::type_param;
use sce_build::generator::Language;
use sce_build::{compile_forge_file, ForgeCompileOptions};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// A generic standard document of `stdlib/text` and how it is instantiated
/// and called.
#[derive(Clone, Copy, Debug)]
enum Generic {
    Base64url,
    Hex,
    Base32,
    Base64urlBytes,
}

impl Generic {
    /// The document's name, its file under `stdlib/text` without `.scxml`.
    fn document(self) -> &'static str {
        match self {
            Generic::Base64url => "base64url",
            Generic::Hex => "hex",
            Generic::Base32 => "base32",
            Generic::Base64urlBytes => "base64url_bytes",
        }
    }

    /// The bound parameter the document declares.
    fn parameter(self) -> &'static str {
        match self {
            Generic::Base64urlBytes => "M",
            Generic::Base64url | Generic::Hex | Generic::Base32 => "N",
        }
    }

    /// The bound of the return of the instance at `bound`: the characters
    /// of a text of `bound` bytes, rounded up, which the document's return
    /// states as `(4 * $N + 2) / 3` and `(8 * $N + 4) / 5`.
    fn returned(self, bound: u32) -> u32 {
        match self {
            Generic::Base64url => (4 * bound).div_ceil(3),
            Generic::Hex => 2 * bound,
            Generic::Base32 => (8 * bound).div_ceil(5),
            Generic::Base64urlBytes => (3 * bound) / 4,
        }
    }

    /// The bounds each document is instantiated at: the least it takes, one
    /// in between, and the bound of a 32-byte tag (the decoder's, the 43
    /// characters of its base64url text).
    fn bounds(self) -> [u32; 3] {
        match self {
            Generic::Base64url | Generic::Hex | Generic::Base32 => [1, 5, 32],
            Generic::Base64urlBytes => [2, 8, 43],
        }
    }
}

const ALL: [Generic; 4] = [
    Generic::Base64url,
    Generic::Hex,
    Generic::Base32,
    Generic::Base64urlBytes,
];

/// An instance: its generic, its bound, the name of its unit's function, and
/// the Rust unit generated for it.
struct Instance {
    generic: Generic,
    bound: u32,
    function: String,
    unit: String,
}

/// The Rust unit of the instance of `generic` at `bound`, generated as
/// `sce-codegen generate --bound-arg` generates it: the generic as the root,
/// under the argument the command line gives it.
fn instance(generic: Generic, bound: u32) -> Instance {
    let path = repo_root()
        .join("stdlib/text")
        .join(format!("{}.scxml", generic.document()));
    let arguments =
        type_param::arguments_from_flags(&[], &[format!("{}={bound}", generic.parameter())], &[])
            .expect("a bound argument");
    let output = {
        let _arguments = type_param::scope(&arguments);
        compile_forge_file(&path, Language::Rust, &[], &ForgeCompileOptions::default())
            .unwrap_or_else(|e| {
                panic!(
                    "{} at {bound} does not generate on Rust: {}",
                    generic.document(),
                    e.error
                )
            })
    };
    let function = sce_build::filters::to_snake_case(instance_unit_name(
        generic.document(),
        &[CanonicalArgument::Bound {
            name: generic.parameter().to_string(),
            value: bound,
        }],
    ));
    let files: Vec<String> = output.files.iter().map(|(file, _)| file.clone()).collect();
    let unit = output
        .files
        .into_iter()
        .find(|(file, _)| file.strip_suffix(".rs") == Some(function.as_str()))
        .unwrap_or_else(|| {
            panic!(
                "{} at {bound}: no Rust unit named {function}: {files:?}",
                generic.document()
            )
        })
        .1;
    Instance {
        generic,
        bound,
        function,
        unit,
    }
}

fn compact(source: &str) -> String {
    source.chars().filter(|c| !c.is_whitespace()).collect()
}

/// Each instance is the document its argument makes: the return's bound is
/// the number its expression evaluates to, no parameter is left, an encoder
/// writes into the caller's text of that bound and declares no failure, each
/// character appended by the proved conversion, and the decoder builds the
/// bytes in the caller's byte string of its bound and declares its failure.
#[test]
fn each_instance_is_written_at_the_bound_its_argument_makes() {
    for generic in ALL {
        for bound in generic.bounds() {
            let made = instance(generic, bound);
            let code = compact(&made.unit);
            let returned = generic.returned(bound);
            let what = format!("{} at {bound}", generic.document());
            let parameter = format!("${}", generic.parameter());
            assert!(
                !made.unit.contains(&parameter),
                "{what}: `{parameter}` is left in the unit:\n{}",
                made.unit
            );
            assert!(
                code.contains(&format!("fn{}", made.function)),
                "{what}: the function is named for the instance:\n{}",
                made.unit
            );
            let held: Vec<String> = match generic {
                Generic::Base64urlBytes => vec![
                    format!("out:&mutSceBytes<{returned},SceStorage>"),
                    "AlgorithmError".to_string(),
                    ".as_bytes()".to_string(),
                ],
                Generic::Base64url | Generic::Hex | Generic::Base32 => vec![
                    format!(
                        "out:&mut::sce_forge_runtime::portable::SceString<{returned},SceStorage>)\
                         ->Result<(),CapacityExceeded>"
                    ),
                    "&[u8]".to_string(),
                    ".unwrap_or(char::REPLACEMENT_CHARACTER))?;".to_string(),
                ],
            };
            for held in held {
                assert!(
                    code.contains(&held),
                    "{what}: no `{held}` in the unit:\n{}",
                    made.unit
                );
            }
            if !matches!(generic, Generic::Base64urlBytes) {
                assert!(
                    !code.contains("AlgorithmError"),
                    "{what} declares no failure of its own:\n{}",
                    made.unit
                );
            }
        }
    }
}

// The model the instances are held to.

const BASE64URL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
const BASE32: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
const HEX: &[u8; 16] = b"0123456789abcdef";

/// `bytes` written `width` bits a character from `alphabet`, most significant
/// first, the last character filled with zero bits and no padding: the bits
/// are shifted into an accumulator a byte at a time and taken out a
/// character at a time.
fn written(bytes: &[u8], alphabet: &[u8], width: u32) -> String {
    let mut held: u64 = 0;
    let mut count = 0;
    let mut out = String::new();
    for &byte in bytes {
        held = (held << 8) | u64::from(byte);
        count += 8;
        while count >= width {
            count -= width;
            out.push(char::from(
                alphabet[((held >> count) as usize) & ((1 << width) - 1)],
            ));
        }
        held &= (1 << count) - 1;
    }
    if count > 0 {
        out.push(char::from(
            alphabet[((held << (width - count)) as usize) & ((1 << width) - 1)],
        ));
    }
    out
}

/// What the model writes for an encoder.
fn encoded(generic: Generic, bytes: &[u8]) -> String {
    match generic {
        Generic::Base64url => written(bytes, BASE64URL, 6),
        Generic::Hex => written(bytes, HEX, 4),
        Generic::Base32 => written(bytes, BASE32, 5),
        Generic::Base64urlBytes => unreachable!("the decoder writes bytes"),
    }
}

/// The bytes the base64url text `text` stands for, or `None` where it is
/// no unpadded base64url text, each character found by a search of the
/// alphabet: a length of 1 modulo 4, a byte outside the alphabet, or bits
/// left over past the last byte that are not zero.
fn decoded(text: &str) -> Option<Vec<u8>> {
    if text.len() % 4 == 1 {
        return None;
    }
    let mut held: u32 = 0;
    let mut count = 0;
    let mut out = Vec::new();
    for byte in text.bytes() {
        let value = BASE64URL.iter().position(|&c| c == byte)?;
        held = (held << 6) | value as u32;
        count += 6;
        if count >= 8 {
            count -= 8;
            out.push((held >> count) as u8);
            held &= (1 << count) - 1;
        }
    }
    (held == 0).then_some(out)
}

/// RFC 4648 section 10's inputs.
const RFC_4648_INPUTS: [&str; 7] = ["", "f", "fo", "foo", "foob", "fooba", "foobar"];

/// The model writes RFC 4648 section 10's vectors (base32 and base64 without
/// their padding, hex in lower case) and reads each base64url text back, so
/// a fault the model and the documents shared would not pass for agreement.
#[test]
fn the_model_writes_rfc_4648s_vectors() {
    let base64url = ["", "Zg", "Zm8", "Zm9v", "Zm9vYg", "Zm9vYmE", "Zm9vYmFy"];
    let base32 = [
        "",
        "MY",
        "MZXQ",
        "MZXW6",
        "MZXW6YQ",
        "MZXW6YTB",
        "MZXW6YTBOI",
    ];
    let hex = [
        "",
        "66",
        "666f",
        "666f6f",
        "666f6f62",
        "666f6f6261",
        "666f6f626172",
    ];
    for (i, input) in RFC_4648_INPUTS.iter().enumerate() {
        assert_eq!(encoded(Generic::Base64url, input.as_bytes()), base64url[i]);
        assert_eq!(encoded(Generic::Base32, input.as_bytes()), base32[i]);
        assert_eq!(encoded(Generic::Hex, input.as_bytes()), hex[i]);
        assert_eq!(decoded(base64url[i]).as_deref(), Some(input.as_bytes()));
    }
    for refused in REFUSED_TEXTS {
        assert_eq!(decoded(refused), None, "the model refuses {refused:?}");
    }
}

/// Texts the decoder refuses: a length of 1 modulo 4, bits past the last byte
/// that are not zero, padding, a character of the standard alphabet that is
/// not base64url's, and a character past U+007F.
const REFUSED_TEXTS: [&str; 7] = ["Z", "Zh", "Zm9", "Zm9vY", "Zg==", "Zm9v+A", "Zm\u{e9}"];

/// A sequence of pseudo-random bytes from a seed (xorshift64).
struct Random(u64);

impl Random {
    fn take(&mut self, count: u32) -> Vec<u8> {
        (0..count)
            .map(|_| {
                self.0 ^= self.0 << 13;
                self.0 ^= self.0 >> 7;
                self.0 ^= self.0 << 17;
                (self.0 >> 24) as u8
            })
            .collect()
    }
}

/// One call of the probe: the Rust statement that prints its result, and the
/// line the model expects it to print.
struct Call {
    statement: String,
    expected: String,
}

/// The calls of an encoder's instance: RFC 4648's inputs that fit, a byte
/// string of every length up to the bound, and one a byte past it, refused.
fn encoder_calls(made: &Instance, module: &str, random: &mut Random) -> Vec<Call> {
    let returned = made.generic.returned(made.bound);
    let mut inputs: Vec<Vec<u8>> = RFC_4648_INPUTS
        .iter()
        .map(|input| input.as_bytes().to_vec())
        .filter(|input| input.len() as u32 <= made.bound)
        .collect();
    inputs.extend((0..=made.bound).map(|length| random.take(length)));
    let mut calls: Vec<Call> = inputs
        .into_iter()
        .map(|input| Call {
            statement: format!(
                "{{ let mut out = Text::<{returned}>::new(); \
                 match {module}::{}(&{input:?}, &mut out) {{ \
                 Ok(()) => out.to_string(), Err(_) => \"refused\".to_string() }} }}",
                made.function
            ),
            expected: encoded(made.generic, &input),
        })
        .collect();
    let past = random.take(made.bound + 1);
    calls.push(Call {
        statement: format!(
            "{{ let mut out = Text::<{returned}>::new(); \
             match {module}::{}(&{past:?}, &mut out) {{ \
             Ok(()) => out.to_string(), Err(_) => \"refused\".to_string() }} }}",
            made.function
        ),
        expected: "refused".to_string(),
    });
    calls
}

/// The calls of the decoder's instance: the base64url text of a byte string
/// of every length whose text fits the bound, read back to its bytes, and
/// every refused text that fits, refused as a precondition.
fn decoder_calls(made: &Instance, module: &str, random: &mut Random) -> Vec<Call> {
    let returned = made.generic.returned(made.bound);
    let call = |text: &str, expected: String| Call {
        statement: format!(
            "{{ let mut out = Bytes::<{returned}>::new(); \
             match {module}::{}({text:?}, &mut out) {{ \
             Ok(()) => hex(out.as_slice()), \
             Err(failure) => failure.contract_name().to_string() }} }}",
            made.function
        ),
        expected,
    };
    let mut calls: Vec<Call> = (0..=returned)
        .map(|length| {
            let bytes = random.take(length);
            let text = written(&bytes, BASE64URL, 6);
            let expected = decoded(&text).expect("the model reads what it wrote");
            assert_eq!(expected, bytes, "the model reads back what it wrote");
            call(&text, written(&expected, HEX, 4))
        })
        .collect();
    calls.extend(
        REFUSED_TEXTS
            .iter()
            .copied()
            .filter(|text| text.len() as u32 <= made.bound)
            .map(|text| call(text, "precondition".to_string())),
    );
    calls
}

/// Every instance is compiled into one program and run: each call prints its
/// line, numbered, and the lines are the model's.
#[test]
fn every_instance_writes_and_reads_the_texts_the_model_does() {
    if !tool_present("rustc", "--version") {
        return;
    }
    let mut random = Random(0x5ce0_d5d5_0192_0166);
    let mut modules = String::new();
    let mut calls = Vec::new();
    for generic in ALL {
        for bound in generic.bounds() {
            let made = instance(generic, bound);
            let module = format!("{}_{bound}", generic.document());
            writeln!(modules, "mod {module} {{\n{}\n}}", made.unit).expect("write a module");
            calls.extend(match generic {
                Generic::Base64urlBytes => decoder_calls(&made, &module, &mut random),
                Generic::Base64url | Generic::Hex | Generic::Base32 => {
                    encoder_calls(&made, &module, &mut random)
                }
            });
        }
    }
    let mut main = String::new();
    for (i, call) in calls.iter().enumerate() {
        writeln!(main, "    println!(\"{i}:{{}}\", {});", call.statement).expect("write a call");
    }
    let dir = scratch();
    std::fs::write(
        dir.join("main.rs"),
        format!(
            "{modules}\n\
             type Text<const M: usize> = ::sce_forge_runtime::portable::SceString<M, ::sce_forge_runtime::portable::Inline>;\n\
             type Bytes<const M: usize> = ::sce_forge_runtime::portable::SceBytes<M, ::sce_forge_runtime::portable::Inline>;\n\
             fn hex(bytes: &[u8]) -> String {{\n\
             \x20   bytes.iter().map(|b| format!(\"{{b:02x}}\")).collect()\n\
             }}\n\
             fn main() {{\n{main}}}\n"
        ),
    )
    .expect("write the program");
    let mut compile = Command::new("rustc");
    compile
        .args(["--edition", "2021", "main.rs", "-o", "probe"])
        .args(common::rust_runtime::rustc_flags(&dir.join("runtime")))
        .current_dir(&dir);
    run(compile, "rustc");
    let mut probe = Command::new(dir.join("probe"));
    probe.current_dir(&dir);
    let printed = run(probe, "the compiled Rust probe");
    let _ = std::fs::remove_dir_all(&dir);
    let expected: Vec<String> = calls
        .iter()
        .enumerate()
        .map(|(i, call)| format!("{i}:{}", call.expected))
        .collect();
    let printed: Vec<&str> = printed.lines().collect();
    assert_eq!(
        printed.len(),
        expected.len(),
        "one line per call:\n{}",
        printed.join("\n")
    );
    let wrong: Vec<String> = expected
        .iter()
        .zip(&printed)
        .zip(&calls)
        .filter(|((expected, printed), _)| expected.as_str() != **printed)
        .map(|((expected, printed), call)| {
            format!(
                "{}\n  printed  {printed}\n  expected {expected}",
                call.statement
            )
        })
        .collect();
    assert!(
        wrong.is_empty(),
        "{} of {} calls differ from the model:\n{}",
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
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn scratch() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sce-text-generics-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create the scratch folder");
    dir
}

fn tool_present(tool: &str, flag: &str) -> bool {
    let present = Command::new(tool)
        .arg(flag)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if !present {
        assert!(
            std::env::var_os("SCE_REQUIRE_ALL_COMPILERS").is_none(),
            "{tool} is required (SCE_REQUIRE_ALL_COMPILERS is set) and is absent"
        );
        eprintln!("not run: {tool} is not installed here");
    }
    present
}
