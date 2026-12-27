// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A value answers a flag by an accessor over the number its carrier is held
//! in, so a flag whose carrier the value holds no number of has none
//! (docs/adr/0081 §3).
//!
//! A tag that is a whole field of flags, and a length that is one, are what the
//! arm and the bytes say: the encode derives them, and C11, C++, Go, Kotlin and
//! Python hold neither. Their templates printed the accessors of the flags all
//! the same, over a member the value does not have, and the C11 decode handed
//! the body of a default arm the bits of that member, so of four lanes nothing
//! compiled. A length whose content a gate decides is stated while the content
//! is absent and derived while it is there: it is no number of flags either.
//!
//! A Rust value holds each field in its struct but the members of a group, whose
//! number lies in the arm the value holds, so it answers every flag but those. A
//! Swift value presents a flag as a property of its own and not by an accessor.
//!
//! The physical reading of a number with a unit (`sce:quantity`) is an accessor
//! over the same number, by the same rule: a length the encode derives has none
//! where the value holds no length, and a field a gate decides has none on any
//! backend, since the value holds an optional number of it. Swift prints none.

use crate::common;

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::generator::Language;
use sce_build::toolchain::require_or_skip;
use sce_build::{DocumentLabel, ForgeCompileOptions};

/// A codec `name` with the root attributes `root`, of `imports` and the
/// elements `body`.
fn codec(name: &str, root: &str, imports: &str, body: &str) -> String {
    format!(
        r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec"{root} sce:default-endian="big" name="{name}">
  {imports}
  <datamodel>
    {body}
  </datamodel>
</scxml>"#
    )
}

/// The documents, each after those it imports. `plain` holds its carrier.
/// `tagged` has a tag that is the whole of it, with a body the bits of one of
/// its flags pick the arm of. `measured` has a length that is one, `grouped`
/// one whose content a flag of another carrier gates, which the value holds in
/// the group of the gate, and `stated` one that two such gates share, which it
/// holds beside them: that one's encode refuses two lengths that differ.
/// `scaled` has numbers with a unit: `temp`, which the value holds, `span`, the
/// length of a content, `kept`, that of a gated one, and `reading`, which a gate
/// decides.
fn documents() -> Vec<(&'static str, String)> {
    const HEAD: &str = r#"<sce:flags id="head" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="low" bit="0" width="5"/>
      <sce:flag name="pick" bit="5" width="2"/>
      <sce:flag name="last" bit="7"/>
    </sce:flags>"#;
    const V: &str = r#"<sce:field id="v" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>"#;
    vec![
        ("one", codec("one", "", "", V)),
        (
            "by_pick",
            codec(
                "by_pick",
                "",
                r#"<sce:import src="one.scxml" kind="codec" as="one"/>"#,
                r#"<sce:variant>
      <sce:arm value="0x00" type="one" default="true"/>
      <sce:default type="one"/>
    </sce:variant>"#,
            ),
        ),
        ("plain", codec("plain", "", "", HEAD)),
        (
            "tagged",
            codec(
                "tagged",
                "",
                r#"<sce:import src="one.scxml" kind="codec" as="one"/>
  <sce:import src="by_pick.scxml" kind="codec" as="by_pick">
    <sce:variant-dispatch flag="head.pick"/>
  </sce:import>"#,
                &format!(
                    r#"{HEAD}
    <sce:variant tag="head">
      <sce:arm value="0x01" type="one" default="true"/>
      <sce:default type="by_pick"/>
    </sce:variant>"#
                ),
            ),
        ),
        (
            "measured",
            codec(
                "measured",
                "",
                "",
                &format!(
                    r#"{HEAD}
    <sce:field id="content" sce:type="bytes" sce:byte="1" sce:bit-size="length-ref"
               sce:length-field="head" sce:max-size="8"/>"#
                ),
            ),
        ),
        (
            "grouped",
            codec(
                "grouped",
                "",
                "",
                &format!(
                    r#"{HEAD}
    <sce:flags id="there" sce:type="uint8" sce:byte="1" sce:bit-size="8">
      <sce:flag name="more" bit="0"/>
    </sce:flags>
    <sce:field id="content" sce:type="bytes" sce:byte="2" sce:bit-size="length-ref"
               sce:length-field="head" sce:max-size="8" sce:present-if="there.more"/>"#
                ),
            ),
        ),
        (
            "stated",
            codec(
                "stated",
                r#" sce:encode-may-fail="true""#,
                "",
                &format!(
                    r#"{HEAD}
    <sce:flags id="there" sce:type="uint8" sce:byte="1" sce:bit-size="8">
      <sce:flag name="more" bit="0"/>
      <sce:flag name="other" bit="1"/>
    </sce:flags>
    <sce:field id="content" sce:type="bytes" sce:byte="2" sce:bit-size="length-ref"
               sce:length-field="head" sce:max-size="8" sce:present-if="there.more"/>
    <sce:field id="second" sce:type="bytes" sce:byte="3" sce:bit-size="length-ref"
               sce:length-field="head" sce:max-size="8" sce:present-if="there.other"/>"#
                ),
            ),
        ),
        (
            "scaled",
            codec(
                "scaled",
                "",
                "",
                r#"<sce:flags id="there" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="more" bit="0"/>
      <sce:flag name="other" bit="1"/>
    </sce:flags>
    <sce:field id="temp" sce:type="int8" sce:byte="1" sce:bit-size="8"
               sce:quantity="celsius" sce:scale="0.5" sce:offset="-40"/>
    <sce:field id="span" sce:type="uint8" sce:byte="2" sce:bit-size="8" sce:quantity="m"/>
    <sce:field id="kept" sce:type="uint8" sce:byte="3" sce:bit-size="8" sce:quantity="m"/>
    <sce:field id="content" sce:type="bytes" sce:byte="4" sce:bit-size="length-ref"
               sce:length-field="span" sce:max-size="8"/>
    <sce:field id="reading" sce:type="uint8" sce:byte="5" sce:bit-size="8"
               sce:quantity="s" sce:present-if="there.more"/>
    <sce:field id="noted" sce:type="bytes" sce:byte="6" sce:bit-size="length-ref"
               sce:length-field="kept" sce:max-size="8" sce:present-if="there.other"/>"#,
            ),
        ),
    ]
}

/// The codecs whose encode derives the carrier `head`, so that a value printed
/// from its plan holds no number of it, or holds one at times.
const NOT_ALWAYS_HELD: [&str; 4] = ["tagged", "measured", "grouped", "stated"];

/// Every file `language` writes for the document `name`: its path and text.
fn generated(language: Language, name: &str) -> Vec<(String, String)> {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let set = documents();
    for (stem, text) in &set {
        write(dir.path(), &format!("{stem}.scxml"), text);
    }
    let (_, text) = set
        .iter()
        .find(|(stem, _)| *stem == name)
        .expect("a document of the set");
    let mut options = ForgeCompileOptions::default();
    if matches!(language, Language::Go) {
        options.go_module_prefix = Some("example.com/sce-flags".to_string());
    }
    sce_build::compile_forge_with_imports(
        text,
        DocumentLabel::symmetric(name),
        language,
        dir.path(),
        &options,
    )
    .unwrap_or_else(|refused| panic!("{name} generates for {language:?}: {refused}"))
    .files
}

/// Write `text` as `dir`/`name`.
fn write(dir: &Path, name: &str, text: &str) {
    std::fs::write(dir.join(name), text).unwrap_or_else(|e| panic!("write {name}: {e}"));
}

/// How `language` declares the getter and the setter of the flag `flag`, one
/// lower-case word, of the codec `codec`; `None` for a language whose value
/// presents its flags by no accessor.
fn accessors(language: Language, codec: &str, flag: &str) -> Option<[String; 2]> {
    let mut title = flag.to_string();
    title[..1].make_ascii_uppercase();
    match language {
        Language::Rust => Some([format!("fn {flag}("), format!("fn set_{flag}(")]),
        Language::C11 => Some([format!(" {codec}_{flag}("), format!(" {codec}_set_{flag}(")]),
        Language::Cpp => Some([format!(" {flag}() const"), format!(" set_{flag}(")]),
        Language::Go => Some([format!(") {title}() "), format!(") Set{title}(")]),
        Language::Kotlin => Some([format!("fun {flag}()"), format!("fun set{title}(")]),
        Language::Python => Some([format!("def {flag}("), format!("def set_{flag}(")]),
        Language::Swift => None,
    }
}

/// Each lane answers the flags of a carrier its value holds, and none of one it
/// does not.
///
/// Turns red where `holds_number` of `render_codec` answers for every carrier,
/// for none, or for one the value states at times.
#[test]
fn a_flag_is_answered_where_its_carrier_is_held() {
    for &language in Language::ALL {
        for name in ["plain"].iter().chain(&NOT_ALWAYS_HELD) {
            let held = match language {
                Language::Rust => *name != "grouped",
                Language::C11
                | Language::Cpp
                | Language::Go
                | Language::Kotlin
                | Language::Python => *name == "plain",
                Language::Swift => continue,
            };
            let code: String = generated(language, name)
                .into_iter()
                .map(|(_, code)| code)
                .collect();
            for flag in ["low", "pick", "last"] {
                for accessor in accessors(language, name, flag).into_iter().flatten() {
                    assert_eq!(
                        code.contains(&accessor),
                        held,
                        "{language:?} on '{name}' declares `{accessor}` where it holds the \
                         carrier, and only there:\n{code}"
                    );
                }
            }
        }
    }
}

/// The flag of a carrier that is held beside one that is not keeps its
/// accessors.
///
/// Turns red where `holds_number` asks of the codec and not of the field.
#[test]
fn a_flag_beside_a_length_keeps_its_accessors() {
    for &language in Language::ALL {
        let Some(declared) = accessors(language, "stated", "more") else {
            continue;
        };
        let code: String = generated(language, "stated")
            .into_iter()
            .map(|(_, code)| code)
            .collect();
        for accessor in declared {
            assert!(
                code.contains(&accessor),
                "{language:?} declares no `{accessor}` in:\n{code}"
            );
        }
    }
}

/// Each lane reads and writes the physical reading of a number its value holds,
/// and of none it does not.
///
/// Turns red, as the compiles below, where `answers_quantity` of
/// `render_codec` answers for a field the value holds no number of, or an
/// optional one.
#[test]
fn a_physical_reading_is_answered_where_its_number_is_held() {
    for &language in Language::ALL {
        let code: String = generated(language, "scaled")
            .into_iter()
            .map(|(_, code)| code)
            .collect();
        for field in ["temp", "span", "kept", "reading"] {
            let held = match language {
                Language::Rust => matches!(field, "temp" | "span"),
                Language::C11
                | Language::Cpp
                | Language::Go
                | Language::Kotlin
                | Language::Python => field == "temp",
                Language::Swift => false,
            };
            let mut title = field.to_string();
            title[..1].make_ascii_uppercase();
            let accessors = match language {
                Language::Rust | Language::C11 | Language::Cpp | Language::Python => {
                    [format!("{field}_phys("), format!("set_{field}_phys(")]
                }
                Language::Go => [format!("{title}Phys("), format!("Set{title}Phys(")],
                Language::Kotlin | Language::Swift => {
                    [format!("{field}Phys("), format!("set{title}Phys(")]
                }
            };
            for accessor in accessors {
                assert_eq!(
                    code.contains(&accessor),
                    held,
                    "{language:?} declares `{accessor}` where it holds the number, and only \
                     there:\n{code}"
                );
            }
        }
    }
}

/// The C11 decode reads the bits it hands a body off the tag it read, of which
/// the value holds no member.
///
/// Turns red, as the compile below, where `caller_tag_arg_decode` reads the
/// carrier off the value.
#[test]
fn the_c_decode_hands_a_body_the_bits_of_the_tag_it_read() {
    let code: String = generated(Language::C11, "tagged")
        .into_iter()
        .map(|(_, code)| code)
        .collect();
    assert!(
        code.contains("&out->body.arm.default_body, (uint8_t)((_d_head >> 5) & 0x3))"),
        "{code}"
    );
    for member in ["out->head", "self->head"] {
        assert!(
            !code.contains(member),
            "the C value holds no `{member}`:\n{code}"
        );
    }
}

/// A path of the repository.
fn repository(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(rel)
        .canonicalize()
        .unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// The Rust codecs of the set compile.
///
/// Turns red where an accessor reads a member the struct lacks, or one that
/// holds no number at times.
#[test]
fn the_rust_codecs_compile() {
    let Some(rustc) = require_or_skip("rustc", "compile the Rust codecs whose carrier is derived")
    else {
        return;
    };
    let dir = tempfile::tempdir().expect("a scratch folder");
    let mut source = String::new();
    for (name, _) in documents() {
        for (path, code) in generated(Language::Rust, name) {
            if path.ends_with(".rs") {
                source += &format!("#[allow(unused_imports)]\npub mod {name} {{\n{code}\n}}\n");
            }
        }
    }
    write(dir.path(), "lib.rs", &source);
    let out = Command::new(rustc)
        .current_dir(dir.path())
        .args(["--edition", "2021", "--crate-type", "lib"])
        .args(["--emit", "metadata", "lib.rs"])
        .args(common::rust_runtime::rustc_flags(
            &dir.path().join("runtime"),
        ))
        .output()
        .expect("run rustc");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Compile the headers `language` writes for each codec of the set, in one unit
/// `unit`, by `compiler` with `flags`.
fn every_header_compiles(
    language: Language,
    compiler: &Path,
    unit: &str,
    flags: &[&str],
    includes: &[&str],
) {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let mut source = String::new();
    for (name, _) in documents() {
        for (path, code) in generated(language, name) {
            let file = Path::new(&path)
                .file_name()
                .and_then(|n| n.to_str())
                .expect("a generated file has a name");
            write(dir.path(), file, &code);
        }
        source += &format!("#include \"{name}.h\"\n");
    }
    write(dir.path(), unit, &source);
    let mut command = Command::new(compiler);
    command.current_dir(dir.path()).args(flags).args([
        "-Wall",
        "-Wextra",
        "-Werror",
        "-fsyntax-only",
        "-I.",
    ]);
    for include in includes {
        command.arg("-I").arg(repository(include));
    }
    let out = command
        .arg(unit)
        .output()
        .unwrap_or_else(|e| panic!("run the compiler of {language:?}: {e}"));
    assert!(
        out.status.success(),
        "{language:?}:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// The C codecs of the set compile.
///
/// Turns red where an accessor or the decode reads a member the value lacks.
#[test]
fn the_c_codecs_compile() {
    let Some(gcc) = require_or_skip("gcc", "compile the C codecs whose carrier is derived") else {
        return;
    };
    every_header_compiles(
        Language::C11,
        &gcc,
        "unit.c",
        &["-std=c11"],
        &[
            "backends/c/forge-runtime/include",
            "backends/c/runtime/include",
        ],
    );
}

/// The C++ codecs of the set compile.
///
/// Turns red where an accessor reads a member the value lacks.
#[test]
fn the_cpp_codecs_compile() {
    let Some(gxx) = require_or_skip("g++", "compile the C++ codecs whose carrier is derived")
    else {
        return;
    };
    every_header_compiles(
        Language::Cpp,
        &gxx,
        "unit.cpp",
        &["-std=c++17"],
        &["backends/cpp/forge-runtime/include"],
    );
}
