// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A regular expression a document writes is compiled when the machine is built (docs/adr/0149,
//! D2 and D4): read by RFC 9485's grammar, held to the bound `regexp_nfa_states`, determinised
//! within `regexp_states` and made minimal, and printed into the Rust unit as a table its walk
//! reads, or as Thompson's automaton where the subset construction stopped; the unit declares the
//! Unicode version its classes were expanded from and asserts it is the runtime's. Every other
//! lane refuses the tests by name (D6).
//!
//! What turns each test red:
//!
//! * `a_regexp_literal_is_compiled_to_its_minimal_automaton`: an automaton printed without
//!   Hopcroft's minimisation (`Dfa::minimal`), which keeps the subset construction's five live
//!   states, or a table printed without its classes of bytes.
//! * `a_regexp_past_its_deterministic_bound_is_printed_as_thompsons_automaton`: a fallback that
//!   refuses past `regexp_states`, a bound not read through `--limit`, or two forms that answer
//!   apart.
//! * `a_regexp_literal_past_its_automaton_bound_is_refused`: a count that is not read from the
//!   expression, or a refusal that names neither the count nor the bound.
//! * `a_unit_that_reads_unicode_declares_the_pins_version`: a unit that declares no version, or
//!   one that is not the pin's.

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::regexp_literal::{self, Automaton};
use sce_build::generator::Language;
use sce_build::limits::{self, Limits};
use sce_rust_regexp::{Refused, Test};
use tempfile::tempdir;

const PIN: &str = include_str!("../../unicode/pin.toml");

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// A `sce-static` statechart that assigns `ok` the value of `call`, which reads the text
/// `name`.
fn statechart(call: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static" name="slug_probe">
  <datamodel>
    <data id="name" sce:type="string[32]" expr="''"/>
    <data id="ok" sce:type="bool" expr="false" sce:direction="out"/>
  </datamodel>
  <state id="idle">
    <transition event="check" type="internal">
      <assign location="ok" expr="{call}"/>
    </transition>
  </state>
</scxml>
"#
    )
}

/// Every file under `dir`, one after another.
fn written_under(dir: &Path) -> String {
    let mut written = String::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(at) = pending.pop() {
        for entry in std::fs::read_dir(&at).expect("read a directory").flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if let Ok(text) = std::fs::read_to_string(&path) {
                written.push_str(&text);
            }
        }
    }
    written
}

/// `sce-codegen <limits> <command> <document>`: whether it succeeded, what it said, and every
/// file it wrote.
fn codegen(limits: &[&str], command: &[&str], document: &str) -> (bool, String, String) {
    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("slug_probe.scxml");
    std::fs::write(&path, document).expect("write the statechart");
    let out = dir.path().join("out");
    std::fs::create_dir_all(&out).expect("an output directory");
    let mut run = Command::new(env!("CARGO_BIN_EXE_sce-codegen"));
    run.arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json");
    for limit in limits {
        run.arg("--limit").arg(limit);
    }
    run.args(command);
    if command.first() == Some(&"generate") {
        run.arg("-o").arg(&out);
    }
    let output = run.arg(&path).output().expect("invoke sce-codegen");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stderr).into_owned()
            + &String::from_utf8_lossy(&output.stdout),
        written_under(&out),
    )
}

/// The Rust unit of the statechart that assigns `call`, generated under `limits`.
fn rust_unit(call: &str, limits: &[&str]) -> String {
    let (ok, said, written) = codegen(limits, &["generate", "-l", "rust"], &statechart(call));
    assert!(ok, "{call} is generated for Rust:\n{said}");
    written
}

/// What the build prints for `regexp` tested by `test`, under `given` limits.
fn printed(regexp: &str, test: Test, given: &[&str]) -> Automaton {
    let given = Limits::parse(given).expect("limits");
    let _scope = limits::scope(&given);
    regexp_literal::automaton(regexp, test)
        .unwrap_or_else(|refused| panic!("{regexp:?} is compiled: {refused:?}"))
}

#[test]
fn a_regexp_literal_is_compiled_to_its_minimal_automaton() {
    // The textbook's example (Aho, Lam, Sethi and Ullman, Example 3.36 and section 3.9.6): the
    // subset construction gives five states, of which two accept the same texts, and the minimal
    // automaton has four, A to D, D accepting. Over bytes, every byte but `a` and `b` goes to a
    // fifth state from which nothing is accepted, and the bytes fall into three classes.
    let Automaton::Table(table) = printed("(a|b)*abb", Test::Matches, &[]) else {
        panic!("(a|b)*abb is determinised within the library bound");
    };
    let classes = table.classes();
    let (other, a, b) = (
        classes[0],
        classes[usize::from(b'a')],
        classes[usize::from(b'b')],
    );
    assert_eq!(
        (other, a, b),
        (0, 1, 2),
        "classes in the order of their least bytes"
    );
    for byte in 0..=u8::MAX {
        if byte != b'a' && byte != b'b' {
            assert_eq!(classes[usize::from(byte)], other, "byte {byte:#04x}");
        }
    }
    // Rows A, B, C, D and the dead state, each over the classes (other, a, b).
    assert_eq!(
        table.transitions(),
        &[4, 1, 0, 4, 1, 2, 4, 1, 3, 4, 1, 0, 4, 4, 4][..]
    );
    assert_eq!(table.accepting(), &[false, false, false, true, false][..]);
    assert_eq!((table.start(), table.dead()), (0, Some(4)));

    let unit = rust_unit("matches(name, '(a|b)*abb')", &[]);
    for printed in [
        "const SCE_REGEXP_NEXT: [u8; 15] = [4, 1, 0, 4, 1, 2, 4, 1, 3, 4, 1, 0, 4, 4, 4]",
        "const SCE_REGEXP_ACCEPTING: [bool; 5] = [false, false, false, true, false]",
        "::sce_forge_runtime::regexp::Table::<u8>::printed(&SCE_REGEXP_CLASSES, &SCE_REGEXP_NEXT, \
         &SCE_REGEXP_ACCEPTING, 0, Some(4))",
        "SCE_REGEXP_TABLE.matches(::core::convert::AsRef::<[u8]>::as_ref(&",
    ] {
        assert!(
            unit.contains(printed),
            "the unit holds `{printed}`:\n{unit}"
        );
    }
}

#[test]
fn a_regexp_past_its_deterministic_bound_is_printed_as_thompsons_automaton() {
    // The automaton remembers the last thirteen letters: 2^13 states, and the dead one.
    let regexp = "(a|b)*a(a|b){12}";
    let Automaton::Thompson(expanded) = printed(regexp, Test::Matches, &[]) else {
        panic!("{regexp} passes regexp_states at its library number, 4096");
    };
    assert_eq!(expanded.states(), 42, "Thompson's automaton of {regexp}");
    let Automaton::Table(table) = printed(regexp, Test::Matches, &["regexp_states=16384"]) else {
        panic!("{regexp} is determinised under regexp_states=16384");
    };
    assert_eq!(table.accepting().len(), 8193);
    assert_eq!(table.dead(), Some(8192));

    // The two forms answer alike on every text of up to fourteen letters, and on texts that hold
    // another byte or are not UTF-8.
    let walk = table.table();
    let mut texts: Vec<Vec<u8>> = vec![Vec::new()];
    let mut layer: Vec<Vec<u8>> = vec![Vec::new()];
    for _ in 0..14 {
        layer = layer
            .iter()
            .flat_map(|text| {
                b"ab".iter().map(move |&letter| {
                    let mut longer = text.clone();
                    longer.push(letter);
                    longer
                })
            })
            .collect();
        texts.extend(layer.iter().cloned());
    }
    texts.extend([
        b"aaaaaaaaaaaaac".to_vec(),
        b"caaaaaaaaaaaaa".to_vec(),
        b"aaaaaaaaaaaaa\xff".to_vec(),
    ]);
    let mut accepted = 0;
    for text in &texts {
        let simulated = expanded.test(Test::Matches, text);
        assert_eq!(walk.matches(text, &mut ()), simulated, "{text:?}");
        accepted += usize::from(simulated);
    }
    // Of thirteen letters, those that begin with `a`; of fourteen, those whose second is `a`.
    assert_eq!(
        accepted,
        2usize.pow(12) + 2usize.pow(13),
        "texts of 13 and 14 letters"
    );

    // And the unit prints each form: Thompson's automaton as it is built, the table under the
    // limit, its states numbered by the narrowest type that holds 8193.
    let call = format!("matches(name, '{regexp}')");
    let thompson = rust_unit(&call, &[]);
    assert!(
        thompson.contains("::sce_forge_runtime::regexp::Thompson<'static, 42>")
            && thompson.contains("SCE_REGEXP_AUTOMATON.matches(")
            && !thompson.contains("::sce_forge_runtime::regexp::Table::<"),
        "Thompson's automaton is printed:\n{thompson}"
    );
    let limited = rust_unit(&call, &["regexp_states=16384"]);
    assert!(
        limited.contains("::sce_forge_runtime::regexp::Table<'static, u16>")
            && limited.contains("const SCE_REGEXP_ACCEPTING: [bool; 8193]")
            && !limited.contains("::sce_forge_runtime::regexp::Thompson<"),
        "the table is printed under the limit"
    );
}

#[test]
fn a_regexp_literal_past_its_automaton_bound_is_refused() {
    // A thousand copies of a thousand states, and the accepting one: counted from the
    // expression, never built.
    assert_eq!(
        regexp_literal::compiled("(a{1000}){1000}").map(|_| ()),
        Err(Refused::TooLarge {
            states: 1_000_001,
            bound: 1024
        })
    );
    let (ok, said, _) = codegen(
        &[],
        &["generate", "-l", "rust"],
        &statechart("matches(name, '(a{1000}){1000}')"),
    );
    assert!(
        !ok && said.contains("\"code\":\"expression/regexp-too-large\"")
            && said.contains("1000001 states")
            && said.contains("`regexp_nfa_states` of 1024"),
        "refused naming the count and the bound:\n{said}"
    );

    // The bound is named, so a build moves it.
    let at = |given: &[&str]| {
        let given = Limits::parse(given).expect("limits");
        let _scope = limits::scope(&given);
        regexp_literal::compiled("a{2000}").map(|compiled| compiled.states())
    };
    assert_eq!(
        at(&[]),
        Err(Refused::TooLarge {
            states: 2001,
            bound: 1024
        })
    );
    assert_eq!(at(&["regexp_nfa_states=2001"]), Ok(2001));
}

#[test]
fn a_regexp_literal_that_is_no_iregexp_is_refused_where_the_grammar_stops() {
    let (ok, said, _) = codegen(
        &[],
        &["generate", "-l", "rust"],
        &statechart("matches(name, 'a{2,1}')"),
    );
    assert!(
        !ok && said.contains("\"code\":\"expression/invalid-regexp\"")
            && said.contains("stops at byte 1 of it"),
        "refused where the grammar stops:\n{said}"
    );
    // A text no check made a regular expression is none (docs/adr/0149, D3).
    let (ok, said, _) = codegen(
        &[],
        &["generate", "-l", "rust"],
        &statechart("search(name, name)"),
    );
    assert!(
        !ok && said.contains("\"code\":\"expression/unsupported-construct\"")
            && said.contains("a value no check made a regular expression"),
        "a text is tested against no text:\n{said}"
    );
}

#[test]
fn a_lane_that_serves_no_test_of_a_text_refuses_one_by_name() {
    let document = statechart("search('xabb', '(a|b)*abb')");
    for lang in Language::ALL {
        let name = lang.canonical_name();
        let (ok, said, _) = codegen(&[], &["generate", "-l", name], &document);
        if *lang == Language::Rust {
            assert!(ok, "rust serves the tests:\n{said}");
        } else {
            assert!(
                !ok && said.contains("\"code\":\"codegen/text-facility-not-served\"")
                    && said.contains("the lanes that serve it are rust")
                    && said.contains("docs/adr/0149, D6"),
                "{name} refuses search by name:\n{said}"
            );
        }
    }
    let (ok, said, _) = codegen(&[], &["lower"], &document);
    assert!(
        !ok && said.contains("on the Interpreter lane"),
        "the Interpreter refuses search by name:\n{said}"
    );
}

#[test]
fn a_unit_that_reads_unicode_declares_the_pins_version() {
    let pin: toml::Table = PIN.parse().expect("unicode/pin.toml is TOML");
    let version = pin["versions"]["unicode"]
        .as_str()
        .expect("unicode/pin.toml names the Unicode version");
    assert_eq!(
        sce_rust_regexp::UNICODE_VERSION,
        version,
        "the runtime's version is the pin's"
    );
    assert!(sce_rust_regexp::is_unicode_version(version));

    let unit = rust_unit(r"matches(name, '\\p{L}+')", &[]);
    let declared = format!("const UNICODE_VERSION: &str = \"{version}\"");
    assert!(
        unit.contains(&declared),
        "the unit declares `{declared}`:\n{unit}"
    );
    assert!(
        unit.contains(
            "const _: () = assert!(::sce_forge_runtime::regexp::is_unicode_version(UNICODE_VERSION)"
        ),
        "the unit asserts the runtime's version is its own"
    );
    // A unit that tests no text reads no Unicode data, and declares no version.
    let plain = rust_unit("name === 'abb'", &[]);
    assert!(
        !plain.contains("UNICODE_VERSION"),
        "a unit that tests no text declares no version"
    );
}
