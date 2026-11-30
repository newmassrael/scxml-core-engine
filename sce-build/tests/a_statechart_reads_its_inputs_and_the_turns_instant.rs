// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// An input a statechart's host provides, and the turn's instant (docs/adr/0172, D1 to D3;
// docs/SCE_ACCEPTED_SUBSET.md §2.15, "An input the host provides" and "The turn's
// instant"): `<data sce:direction="in">` declares a value the host holds, which the
// machine reads and never writes, of a type the host hands by value, with no value of the
// document's; one nothing reads is refused, and an initial value reads neither it nor
// `_x.now_ms`, the instant the turn opened at. An input may declare its range (D1a),
// which is held where it is declared. Each refusal is the well-formed document with one
// thing changed, so the refusal is the change's and nothing else's.

use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::tempdir;

fn sce_codegen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// Run `sce-codegen --error-format=json <args…> probe.scxml` and return
/// `(exit_ok, output)`.
fn run(args: &[&str], doc: &str) -> (bool, String) {
    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("probe.scxml");
    std::fs::write(&path, doc).expect("write probe");
    let out = Command::new(sce_codegen_bin())
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(args)
        .arg(&path)
        .output()
        .expect("invoke sce-codegen");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout),
    )
}

/// A lease kept as docs/adr/0172, D3 writes it: `heard_ms` is the input the host holds,
/// `extra` ends its declaration, `start` is a variable declared after it, and `body`
/// stands in the transition that re-arms the lease. The input is declared on line
/// [`INPUT_LINE`], the variable on line [`START_LINE`], and the body on line
/// [`BODY_LINE`].
fn lease(extra: &str, start: &str, body: &str) -> String {
    format!(
        r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="open" datamodel="sce-static" name="probe">
  <datamodel>
    <data id="heard_ms" sce:type="uint64" sce:direction="in"{extra}/>
    <data id="lease_ms" sce:type="uint64" expr="{start}"/>
  </datamodel>
  <state id="open">
    <onentry><send event="lease.check" id="lease" delayexpr="lease_ms + 'ms'"/></onentry>
    <transition event="lease.check" cond="_x.now_ms &lt; heard_ms + lease_ms" type="internal">
{body}
    </transition>
    <transition event="lease.check" target="closing"/>
  </state>
  <final id="closing"/>
</scxml>
"#
    )
}

const INPUT_LINE: u32 = 5;
const START_LINE: u32 = 6;
const BODY_LINE: u32 = 11;

/// The lazy re-arm: the lease comes due one lease after the instant the peer was last
/// heard, measured from the instant the turn opened at.
const REARM: &str = r#"      <send event="lease.check" id="lease" delayexpr="(heard_ms + lease_ms - _x.now_ms) + 'ms'"/>"#;

/// The document as docs/adr/0172 writes it.
fn well_formed() -> String {
    lease("", "1000", REARM)
}

/// Assert a refusal carries `code` and is placed on `line`.
fn assert_refused_at(out: &str, code: &str, line: u32) {
    let record = out
        .lines()
        .find(|l| l.contains(&format!("\"code\":\"{code}\"")))
        .unwrap_or_else(|| panic!("expected {code}, got:\n{out}"));
    assert!(
        record.contains(&format!("\"line\":{line},"))
            || record.contains(&format!("\"line\":{line}}}")),
        "{code} must be placed on line {line}:\n{record}"
    );
}

/// `doc` is refused by `check` with `code` on `line`.
fn refused_at(doc: &str, code: &str, line: u32) -> String {
    let (ok, out) = run(&["check"], doc);
    assert!(!ok, "expected {code}:\n{out}");
    assert_refused_at(&out, code, line);
    out
}

/// The judge reads an input as a value of its type and `_x.now_ms` as a `uint64`, in a
/// guard and in a `delayexpr`.
#[test]
fn an_input_and_the_turns_instant_are_read_by_the_judge() {
    let (ok, out) = run(&["check"], &well_formed());
    assert!(
        ok,
        "the judge takes an input and the turn's instant:\n{out}"
    );
    for ty in ["int8", "uint16", "int32", "bool"] {
        let doc = well_formed()
            .replace(
                r#"sce:type="uint64" sce:direction="in""#,
                &format!(r#"sce:type="{ty}" sce:direction="in""#),
            )
            .replace(
                "_x.now_ms &lt; heard_ms + lease_ms",
                "_x.now_ms &lt; lease_ms",
            )
            .replace(REARM, r#"      <log expr="heard_ms"/>"#);
        let (ok, out) = run(&["check"], &doc);
        assert!(ok, "an input of {ty} is read as one:\n{out}");
    }
}

/// The instant is a `uint64`: a place of another type does not take it.
#[test]
fn the_turns_instant_is_read_as_a_uint64() {
    let doc = lease(
        "",
        "1000",
        r#"      <if cond="_x.now_ms"><log expr="1"/></if>"#,
    );
    let (ok, out) = run(&["check"], &doc);
    assert!(!ok, "a guard takes a bool, and the instant is none:\n{out}");
    assert!(out.contains("\"code\":\"expression/"), "{out}");
}

/// The host's value is the only one an input holds.
#[test]
fn an_input_takes_no_value_of_the_documents() {
    for (doc, actual) in [
        (lease(r#" expr="0""#, "1000", REARM), Some("0")),
        (
            well_formed().replace(r#"sce:direction="in"/>"#, r#"sce:direction="in">5</data>"#),
            None,
        ),
        (
            well_formed().replace(
                r#"sce:direction="in"/>"#,
                r#"sce:direction="in"><sce:set name="x" expr="1"/></data>"#,
            ),
            None,
        ),
    ] {
        let out = refused_at(&doc, "validation/input-initialized", INPUT_LINE);
        if let Some(actual) = actual {
            assert!(
                out.contains(&format!("\"actual\":\"{actual}\"")),
                "the expression as written is the record's `actual`:\n{out}"
            );
        }
    }
}

/// An input is a fixed-width integer, `bool` or an enum, which the host hands by value.
#[test]
fn an_input_is_of_a_type_its_host_hands_by_value() {
    for written in [
        "string[8]",
        "float64",
        "bytes[4]",
        "list&lt;uint8&gt;[2]",
        "optional&lt;uint64&gt;",
    ] {
        let doc = well_formed().replace(
            r#"sce:type="uint64" sce:direction="in""#,
            &format!(r#"sce:type="{written}" sce:direction="in""#),
        );
        let out = refused_at(&doc, "validation/input-type", INPUT_LINE);
        assert!(
            out.contains("fixed-width integer") && out.contains("enum:<alias>"),
            "the refusal names the accepted types:\n{out}"
        );
    }
}

/// The input of [`lease`] with `extra` on its declaration, as the parser reads it.
fn declared_range(extra: &str) -> Option<sce_build::model::InputRange> {
    sce_build::parser::SCXMLParser::new()
        .parse_string(&lease(extra, "1000", REARM), "probe")
        .expect("the document parses")
        .variables
        .iter()
        .find(|v| v.id == "heard_ms")
        .expect("the input is a variable of the model")
        .input_range
}

/// docs/adr/0172, D1a: an input declares its range with `sce:range-min` and
/// `sce:range-max`, either left out for an open end at its type's own, and the judge
/// takes it.
#[test]
fn an_input_declares_its_range() {
    use sce_build::model::InputRange;
    assert_eq!(
        declared_range(""),
        None,
        "an input that declares none has none"
    );
    let to_the_largest_delay = r#" sce:range-min="1" sce:range-max="9223372036854775807""#;
    assert_eq!(
        declared_range(to_the_largest_delay),
        Some(InputRange {
            min: 1,
            max: i128::from(i64::MAX),
        })
    );
    assert_eq!(
        declared_range(r#" sce:range-min="0x10""#),
        Some(InputRange {
            min: 16,
            max: i128::from(u64::MAX),
        }),
        "an open most value is the type's"
    );
    assert_eq!(
        declared_range(r#" sce:range-max="100""#),
        Some(InputRange { min: 0, max: 100 }),
        "an open least value is the type's"
    );
    assert_eq!(
        declared_range(r#" sce:range-min="7" sce:range-max="7""#),
        Some(InputRange { min: 7, max: 7 }),
        "a range of one value"
    );
    let (ok, out) = run(&["check"], &lease_with(to_the_largest_delay));
    assert!(ok, "the judge takes an input's range:\n{out}");
}

/// [`well_formed`] with `extra` on the input's declaration.
fn lease_with(extra: &str) -> String {
    lease(extra, "1000", REARM)
}

/// A bound is an integer of the input's type and the most value is at least the
/// least: each is refused on the input's line, the bound as written the record's
/// `actual`.
#[test]
fn a_range_that_is_no_range_of_the_input_is_refused() {
    for (extra, actual) in [
        (r#" sce:range-min="low""#, "low"),
        (r#" sce:range-min="1.5""#, "1.5"),
        (r#" sce:range-min="-1""#, "-1"),
        (
            r#" sce:range-max="18446744073709551616""#,
            "18446744073709551616",
        ),
        (r#" sce:range-min="200" sce:range-max="100""#, "100"),
    ] {
        let out = refused_at(&lease_with(extra), "validation/input-range", INPUT_LINE);
        assert!(
            out.contains(&format!("\"actual\":\"{actual}\"")),
            "the bound as written is the record's `actual`{extra}:\n{out}"
        );
    }
    let out = refused_at(
        &lease_with(r#" sce:range-min="200" sce:range-max="100""#),
        "validation/input-range",
        INPUT_LINE,
    );
    assert!(
        out.contains("sce:range-max") && out.contains("sce:range-min=\\\"200\\\""),
        "a crossed range names its most value and the least it is below:\n{out}"
    );
}

/// Only an input of a fixed-width integer has a range: one on a `bool` input is
/// refused, and on a variable that is no input the two attributes are read by nothing.
#[test]
fn a_range_bounds_an_integer_input_alone() {
    let boolean = lease(
        r#" sce:range-min="0""#,
        "1000",
        r#"      <log expr="heard_ms"/>"#,
    )
    .replace(
        r#"sce:type="uint64" sce:direction="in""#,
        r#"sce:type="bool" sce:direction="in""#,
    )
    .replace(
        "_x.now_ms &lt; heard_ms + lease_ms",
        "_x.now_ms &lt; lease_ms",
    );
    let out = refused_at(&boolean, "validation/input-range", INPUT_LINE);
    assert!(out.contains("fixed-width integer"), "{out}");
    let internal =
        well_formed().replace(r#"expr="1000"/>"#, r#"expr="1000" sce:range-max="5000"/>"#);
    refused_at(&internal, "validation/sce-attribute-unread", START_LINE);
}

/// A value has one source: an input names none but its host.
#[test]
fn an_input_has_one_source() {
    for from in ["deployment", "journal"] {
        let doc = lease(&format!(r#" sce:from="{from}""#), "1000", REARM);
        refused_at(&doc, "scxml/static-datamodel-rule", INPUT_LINE);
    }
}

/// Every statement that writes an input, or a place inside one, is refused on its own
/// row, with the place as written as the record's `actual`.
#[test]
fn every_statement_that_writes_an_input_is_refused() {
    for body in [
        r#"      <assign location="heard_ms" expr="1"/>"#,
        r##"      <send event="go" target="#_internal" idlocation="heard_ms"/>"##,
    ] {
        let doc = lease("", "1000", &format!("{REARM}\n{body}"));
        let out = refused_at(&doc, "validation/input-assigned", BODY_LINE + 1);
        assert!(
            out.contains("\"actual\":\"heard_ms\""),
            "the place written is the record's `actual`:\n{out}"
        );
    }
}

/// `_x.now_ms` is the platform's, and no statement writes it.
#[test]
fn no_statement_writes_the_turns_instant() {
    let doc = lease(
        "",
        "1000",
        &format!("{REARM}\n      <assign location=\"_x.now_ms\" expr=\"1\"/>"),
    );
    let out = refused_at(&doc, "scxml/static-datamodel-rule", BODY_LINE + 1);
    assert!(out.contains("docs/adr/0172, D3"), "{out}");
}

/// A turn asks the host for every input, so one nothing reads is refused.
#[test]
fn an_input_nothing_reads_is_refused() {
    let doc = lease("", "1000", r#"      <log expr="lease_ms"/>"#).replace(
        "_x.now_ms &lt; heard_ms + lease_ms",
        "_x.now_ms &lt; lease_ms",
    );
    let out = refused_at(&doc, "validation/input-unread", INPUT_LINE);
    assert!(out.contains("\"actual\":\"heard_ms\""), "{out}");
}

/// The machine is built before any turn opens, so an initial value reads neither an
/// input nor the instant.
#[test]
fn an_initial_value_reads_no_sample_of_a_turn() {
    for start in ["heard_ms", "_x.now_ms", "_x.now_ms + 1"] {
        let doc = lease("", start, REARM);
        let (ok, out) = run(&["check"], &doc);
        assert!(!ok, "an initial value of `{start}` is refused:\n{out}");
        assert_refused_at(&out, "scxml/static-datamodel-rule", START_LINE);
        assert!(out.contains("docs/adr/0172"), "{out}");
    }
}

/// An input is a method of the host interface beside each act, so an act of its name is
/// refused, naming every backend that would declare the two as one.
#[test]
fn an_input_named_as_an_act_is_refused() {
    let doc = well_formed().replace(
        "<onentry>",
        r#"<onentry><sce:action name="heardMs" effect="notice"/>"#,
    );
    let out = refused_at(&doc, "validation/colliding-code-identifier", INPUT_LINE);
    assert!(
        out.contains("input 'heard_ms'") && out.contains("host action 'heardMs'"),
        "{out}"
    );
}

/// Every Rust source `generate` wrote into `dir`, joined.
fn generated_rust(dir: &Path) -> String {
    let mut text = String::new();
    for entry in std::fs::read_dir(dir).expect("the output directory") {
        let path = entry.expect("an entry").path();
        if path.extension().is_some_and(|e| e == "rs") {
            text.push_str(&std::fs::read_to_string(&path).expect("a generated source"));
        }
    }
    text
}

/// `generate -l <lane>` of `doc`: whether it passed, what it printed, and the Rust it
/// wrote (empty for any other lane).
fn generate(lane: &str, doc: &str) -> (bool, String, String) {
    let out_dir = tempdir().expect("an output directory");
    let out_path = out_dir.path().to_str().expect("a utf-8 path").to_string();
    let mut args = vec!["generate", "-l", lane, "-o", out_path.as_str()];
    if lane == "go" {
        args.extend(["--go-module-prefix", "example.test/generated"]);
    }
    let (ok, out) = run(&args, doc);
    let rust = if lane == "rust" {
        generated_rust(out_dir.path())
    } else {
        String::new()
    };
    (ok, out, rust)
}

/// The lease with its input taken out and its guard reading the instant alone.
fn instant_only() -> String {
    lease("", "1000", r#"      <log expr="lease_ms"/>"#)
        .replace(
            r#"    <data id="heard_ms" sce:type="uint64" sce:direction="in"/>"#,
            "",
        )
        .replace(
            "_x.now_ms &lt; heard_ms + lease_ms",
            "_x.now_ms &lt; lease_ms",
        )
}

/// The lease with its guard reading the input alone and no read of the instant.
fn input_only() -> String {
    lease("", "1000", r#"      <log expr="heard_ms"/>"#).replace(
        "_x.now_ms &lt; heard_ms + lease_ms",
        "heard_ms &lt; lease_ms",
    )
}

/// docs/adr/0172, D2 to D4: the Rust machine's host interface answers the input, its
/// policy holds the turn's sample and takes it as the engine opens the turn, and every
/// read of the input or the instant is a read of that sample.
#[test]
fn a_rust_machine_samples_its_inputs_and_the_instant_as_a_turn_opens() {
    let (ok, out, rust) = generate("rust", &well_formed());
    assert!(ok, "Rust generates the machine:\n{out}");
    for held in [
        "fn heard_ms(&self) -> u64;",
        "fn open_turn(&mut self, now_ms: u64)",
        "self.sce_now_ms = now_ms;",
        "heard_ms: self.actions.heard_ms(),",
        "self.sce_inputs.heard_ms",
    ] {
        assert!(rust.contains(held), "no `{held}` in:\n{rust}");
    }
}

/// docs/adr/0172, D1a and D4: the host of an input that declares a range answers it in
/// the runtime's ranged integer of its width, the recording host is given one, and the
/// sample holds the number it carries; an input that declares none is answered in its
/// own type.
#[test]
fn a_rust_host_answers_a_ranged_input_in_its_ranged_integer() {
    let ranged = lease_with(r#" sce:range-min="1" sce:range-max="9223372036854775807""#);
    let (ok, out, rust) = generate("rust", &ranged);
    assert!(ok, "Rust generates the machine:\n{out}");
    let ty = "::sce_rust_runtime::RangedU64<1, 9223372036854775807>";
    for held in [
        format!("fn heard_ms(&self) -> {ty};"),
        format!("pub fn set_heard_ms(&mut self, value: {ty})"),
        "heard_ms: self.actions.heard_ms().get(),".to_string(),
        "heard_ms: u64,".to_string(),
    ] {
        assert!(rust.contains(&held), "no `{held}` in:\n{rust}");
    }
    let (ok, out, rust) = generate("rust", &well_formed());
    assert!(ok, "Rust generates the machine:\n{out}");
    assert!(
        rust.contains("heard_ms: self.actions.heard_ms(),") && !rust.contains("Ranged"),
        "an input that declares no range is answered in its own type:\n{rust}"
    );
}

/// A machine that reads no instant holds none, and one with no input asks its host for
/// none; a machine with neither takes no sample and keeps the default `open_turn`.
#[test]
fn a_rust_machine_holds_only_the_sample_it_reads() {
    let (ok, out, rust) = generate("rust", &input_only());
    assert!(ok, "Rust generates the machine:\n{out}");
    assert!(
        rust.contains("fn open_turn(&mut self, _now_ms: u64)"),
        "{rust}"
    );
    assert!(!rust.contains("sce_now_ms"), "{rust}");

    let (ok, out, rust) = generate("rust", &instant_only());
    assert!(ok, "Rust generates the machine:\n{out}");
    assert!(rust.contains("self.sce_now_ms = now_ms;"), "{rust}");
    assert!(!rust.contains("sce_inputs"), "{rust}");

    let neither = instant_only().replace("_x.now_ms &lt; lease_ms", "lease_ms &gt; 0");
    let (ok, out, rust) = generate("rust", &neither);
    assert!(ok, "Rust generates the machine:\n{out}");
    for absent in ["fn open_turn(", "sce_now_ms", "sce_inputs"] {
        assert!(!rust.contains(absent), "`{absent}` in:\n{rust}");
    }
}

/// docs/adr/0172, D7: every generated lane but Rust refuses an input and a read of the
/// instant by name, naming the record.
#[test]
fn every_other_lane_refuses_an_input_and_the_instant_by_name() {
    for (doc, named) in [(input_only(), "heard_ms"), (instant_only(), "_x.now_ms")] {
        for &language in sce_build::generator::Language::ALL {
            if language == sce_build::generator::Language::Rust {
                continue;
            }
            let lane = language.canonical_name();
            let (ok, out, _) = generate(lane, &doc);
            assert!(!ok, "{lane} lowers no {named} yet:\n{out}");
            assert!(
                out.contains("\"code\":\"generate/unsupported-feature\"")
                    && out.contains(named)
                    && out.contains("(docs/adr/0172, D7)"),
                "{lane}:\n{out}"
            );
        }
    }
}

/// `text` with the entities an XML attribute value is written with read back, so an
/// expression of the lowered document is matched as the Interpreter reads it.
fn attribute_text(text: &str) -> String {
    text.replace("&apos;", "'")
        .replace("&quot;", "\"")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// docs/adr/0172, D2 to D4: the Interpreter's lowering reads the instant and each input
/// from the sample the Interpreter takes as each turn opens, `SceTurn`, an input held
/// to its type by the library's `input`; the `<data>` that installs the library
/// declares the document's inputs, `SceTurnInputs`, and an input's own `<data>` is no
/// variable of the lowered document.
#[test]
fn the_interpreters_lowering_reads_the_turns_sample() {
    let lowered = sce_build::forge::static_js::lower_source(&well_formed(), "probe")
        .unwrap_or_else(|e| panic!("the Interpreter lowers an input and the instant: {e:?}"));
    let read = attribute_text(&lowered);
    for held in [
        "SceTurn.now_ms",
        "SceStatic.input(SceTurn.inputs, 'heard_ms', 'uint64')",
        "globalThis.SceTurnInputs = [\"heard_ms\"];",
    ] {
        assert!(read.contains(held), "no `{held}` in:\n{read}");
    }
    assert!(
        !lowered.contains(r#"<data id="heard_ms""#) && !read.contains("_x.now_ms"),
        "the input is no variable and the instant is read from the sample:\n{read}"
    );

    // A document that reads the instant alone takes a sample of no input, and one
    // that reads an input alone reads no instant.
    let read = attribute_text(
        &sce_build::forge::static_js::lower_source(&instant_only(), "probe")
            .unwrap_or_else(|e| panic!("the instant alone lowers: {e:?}")),
    );
    assert!(
        read.contains("globalThis.SceTurnInputs = [];") && read.contains("SceTurn.now_ms"),
        "{read}"
    );
    assert!(!read.contains("SceStatic.input("), "{read}");
    let read = attribute_text(
        &sce_build::forge::static_js::lower_source(&input_only(), "probe")
            .unwrap_or_else(|e| panic!("an input alone lowers: {e:?}")),
    );
    assert!(
        read.contains("globalThis.SceTurnInputs = [\"heard_ms\"];")
            && !read.contains("SceTurn.now_ms"),
        "{read}"
    );

    // A document that takes no sample declares none, so the Interpreter takes none.
    let neither = instant_only().replace("_x.now_ms &lt; lease_ms", "lease_ms &gt; 0");
    let read = attribute_text(
        &sce_build::forge::static_js::lower_source(&neither, "probe")
            .unwrap_or_else(|e| panic!("a document that samples nothing lowers: {e:?}")),
    );
    assert!(!read.contains("SceTurn"), "{read}");
}

/// docs/adr/0168, stage 2, step 2, and docs/adr/0172, D5: a turn's sample keeps no
/// machine out of the compiled class. A machine whose guards read an input or
/// `_x.now_ms` is printed as its own transition body, as one reading a variable of its
/// own is; one that reads them through content the class still refuses, a computed delay
/// not proven a time, is printed over its tables, and the same delay over an input whose
/// declared range keeps it a time is of the class (D1a).
#[test]
fn a_machine_whose_guards_read_a_turns_sample_is_of_the_compiled_class() {
    let machine = |data: &str, read: &str, entry: &str| {
        format!(
            r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="a" datamodel="sce-static" name="probe">
  <datamodel>
    {data}
  </datamodel>
  <state id="a">{entry}<transition event="go" cond="{read}" target="b"/></state>
  <state id="b"><transition event="back" target="a"/></state>
</scxml>
"#
        )
    };
    let form = |doc: &str| {
        let (ok, out, rust) = generate("rust", doc);
        assert!(ok, "{out}");
        if rust.contains("MachineForm::Compiled") {
            "compiled"
        } else if rust.contains("MachineForm::Tables") {
            "tables"
        } else {
            panic!("the machine names no form:\n{rust}")
        }
    };
    let own = r#"<data id="ready" sce:type="bool" expr="false"/>"#;
    let input = r#"<data id="ready" sce:type="bool" sce:direction="in"/>"#;
    for (data, read) in [
        (own, "ready"),
        (input, "ready"),
        (own, "ready || _x.now_ms === 0"),
    ] {
        assert_eq!(
            form(&machine(data, read, "")),
            "compiled",
            "a guard that reads `{read}` keeps the class"
        );
    }
    let rearm = r#"<onentry><send event="back" delayexpr="saturatingSub(heard_ms, _x.now_ms) + 'ms'"/></onentry>"#;
    let heard = |extra: &str| {
        format!(r#"<data id="heard_ms" sce:type="uint64" sce:direction="in"{extra}/>"#)
    };
    assert_eq!(
        form(&machine(&heard(""), "heard_ms &gt; 0", rearm)),
        "tables",
        "a delay of any uint64 can pass the largest delay, so it is not proven a time"
    );
    assert_eq!(
        form(&machine(
            &heard(r#" sce:range-max="60000""#),
            "heard_ms &gt; 0",
            rearm
        )),
        "compiled",
        "over the declared range the delay is proven a time"
    );
}
