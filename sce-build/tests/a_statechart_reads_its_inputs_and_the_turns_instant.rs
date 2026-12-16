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

use sce_build::generator::Language;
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
    run_beside(args, doc, &[])
}

/// [`run`] with each document of `beside`, a file of
/// `sce-build/tests/fixtures/static_datamodel`, beside `probe.scxml`, where an import
/// of the probe finds it.
fn run_beside(args: &[&str], doc: &str, beside: &[&str]) -> (bool, String) {
    let dir = tempdir().expect("tempdir");
    for name in beside {
        std::fs::copy(
            repo_root()
                .join("sce-build/tests/fixtures/static_datamodel")
                .join(name),
            dir.path().join(name),
        )
        .expect("copy a document the probe imports");
    }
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

/// Every source `generate` wrote into `dir` whose extension is one of `extensions`,
/// joined in the order of their names.
fn generated_sources(dir: &Path, extensions: &[&str]) -> String {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
        .expect("the output directory")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| {
            path.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| extensions.contains(&e))
        })
        .collect();
    paths.sort();
    paths
        .iter()
        .map(|path| std::fs::read_to_string(path).expect("a generated source"))
        .collect()
}

/// The extensions of the sources `generate` writes a `language` machine into.
fn machine_sources(language: Language) -> &'static [&'static str] {
    match language {
        Language::Rust => &["rs"],
        Language::C11 => &["h", "c"],
        Language::Cpp => &["h", "inl"],
        Language::Go => &["go"],
        Language::Python => &["py"],
        Language::Kotlin => &["kt"],
        Language::Swift => &["swift"],
    }
}

/// `generate -l <lane>` of `doc`: whether it passed, what it printed, and the sources it
/// wrote of the machine ([`machine_sources`]).
fn generate(lane: &str, doc: &str) -> (bool, String, String) {
    generate_beside(lane, doc, &[])
}

/// [`generate`] with the documents of `beside` beside the probe ([`run_beside`]).
fn generate_beside(lane: &str, doc: &str, beside: &[&str]) -> (bool, String, String) {
    let out_dir = tempdir().expect("an output directory");
    let out_path = out_dir.path().to_str().expect("a utf-8 path").to_string();
    let mut args = vec!["generate", "-l", lane, "-o", out_path.as_str()];
    if lane == "go" {
        args.extend(["--go-module-prefix", "example.test/generated"]);
    }
    let (ok, out) = run_beside(&args, doc, beside);
    let language: Language = lane.parse().expect("a lane the generator has");
    (
        ok,
        out,
        generated_sources(out_dir.path(), machine_sources(language)),
    )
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

/// What the Rust machine's turn sample reaches its host by: the policy's own host,
/// or, where the machine is printed lent its host by each call as well, the host
/// the policy's slot answers for what the call lends, one sample for both forms and
/// for the engine (docs/adr/0235).
fn sample_host(rust: &str) -> &'static str {
    if rust.contains("HostLend<L>") {
        "self.actions.sce_host(sce_lend)."
    } else {
        "self.actions."
    }
}

/// docs/adr/0172, D2 to D4: the Rust machine's host interface answers the input, its
/// policy holds the turn's sample and takes it as the engine opens the turn, and every
/// read of the input or the instant is a read of that sample.
#[test]
fn a_rust_machine_samples_its_inputs_and_the_instant_as_a_turn_opens() {
    let (ok, out, rust) = generate("rust", &well_formed());
    assert!(ok, "Rust generates the machine:\n{out}");
    for held in [
        "fn heard_ms(&self) -> u64;".to_string(),
        "fn open_turn(&mut self, now_ms: u64)".to_string(),
        "self.sce_now_ms = now_ms;".to_string(),
        format!("v_heard_ms: {}heard_ms(),", sample_host(&rust)),
        "self.sce_inputs.v_heard_ms".to_string(),
    ] {
        assert!(rust.contains(&held), "no `{held}` in:\n{rust}");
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
        format!("pub fn set_heard_ms(&self, value: {ty})"),
        format!("v_heard_ms: {}heard_ms().get(),", sample_host(&rust)),
        "v_heard_ms: u64,".to_string(),
    ] {
        assert!(rust.contains(&held), "no `{held}` in:\n{rust}");
    }
    let (ok, out, rust) = generate("rust", &well_formed());
    assert!(ok, "Rust generates the machine:\n{out}");
    assert!(
        rust.contains(&format!("v_heard_ms: {}heard_ms(),", sample_host(&rust)))
            && !rust.contains("Ranged"),
        "an input that declares no range is answered in its own type:\n{rust}"
    );
}

/// A machine that reads no instant holds none, and one with no input asks its host for
/// none; a machine with neither takes no sample and keeps the default `open_turn`.
#[test]
fn a_rust_machine_holds_only_the_sample_it_reads() {
    let (ok, out, rust) = generate("rust", &input_only());
    assert!(ok, "Rust generates the machine:\n{out}");
    assert!(rust.contains("_now_ms: u64)"), "{rust}");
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

/// docs/adr/0172, D7: no lane refuses an input or a read of the instant. Every lane the
/// generator has lowers the document that reads both, the one that reads its input
/// alone and the one that reads the instant alone: its machine asks its host for the
/// input by the input's method, and reads the instant from the turn's sample.
#[test]
fn every_lane_lowers_an_input_and_the_instant() {
    for &language in Language::ALL {
        let lane = language.canonical_name();
        // The method the lane's host interface answers `heard_ms` by, and the place its
        // machine holds the turn's instant in.
        let (asks, instant) = match language {
            Language::Rust => ("heard_ms", "sce_now_ms"),
            Language::Cpp => ("heardMs", "sce_now_ms_"),
            Language::C11 => ("heard_ms", "(sm->turn_now_us / 1000u)"),
            Language::Go => ("HeardMs", "sceNowMs"),
            Language::Python => ("heard_ms", "_sce_now_ms"),
            Language::Kotlin | Language::Swift => ("heardMs", "sceNowMs"),
        };
        for (doc, input, now) in [
            (well_formed(), Some(asks), Some(instant)),
            (input_only(), Some(asks), None),
            (instant_only(), None, Some(instant)),
        ] {
            let (ok, out, source) = generate(lane, &doc);
            assert!(ok, "{lane} lowers the machine:\n{out}");
            assert!(!out.contains("(docs/adr/0172, D7)"), "{lane}:\n{out}");
            for read in [input, now].into_iter().flatten() {
                assert!(source.contains(read), "{lane}: no `{read}` in:\n{source}");
            }
        }
    }
}

/// A machine that reads its input in a guard and holds no timer, so it delays no send:
/// the turn it samples in is opened for the input alone.
fn input_without_a_timer() -> String {
    r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="a" datamodel="sce-static" name="probe">
  <datamodel>
    <data id="ready" sce:type="bool" sce:direction="in"/>
  </datamodel>
  <state id="a"><transition event="go" cond="ready" target="b"/></state>
  <state id="b"><transition event="back" target="a"/></state>
</scxml>
"#
    .to_string()
}

/// [`input_without_a_timer`] with its guard reading the instant in place of the input.
fn instant_without_a_timer() -> String {
    input_without_a_timer()
        .replace(
            r#"    <data id="ready" sce:type="bool" sce:direction="in"/>"#,
            r#"    <data id="seen" sce:type="uint64" expr="0"/>"#,
        )
        .replace(r#"cond="ready""#, r#"cond="_x.now_ms &gt; seen""#)
}

/// How many times `needle` stands in `text`.
fn count(text: &str, needle: &str) -> usize {
    text.matches(needle).count()
}

/// docs/adr/0172, D2 to D4: the C11 machine's table of acts answers the input, the
/// machine holds the turn's sample and takes it as `begin_turn` opens the turn, at the
/// clock reading its scheduler holds, and every read of the input or the instant is a
/// read of that sample.
#[test]
fn a_c11_machine_samples_its_inputs_and_the_instant_as_a_turn_opens() {
    let (ok, out, c) = generate("c11", &well_formed());
    assert!(ok, "C11 generates the machine:\n{out}");
    for held in [
        "uint64_t (*heard_ms)(void *user_data);",
        "typedef struct probe_turn_inputs {\n    uint64_t v_heard_ms;\n} probe_turn_inputs_t;",
        "probe_turn_inputs_t sce_inputs;",
        "sm->turn_now_us = sce_clock_read(&sm->clock);",
        "sm->sce_inputs.v_heard_ms = sm->actions.heard_ms(sm->actions.user_data);",
    ] {
        assert!(c.contains(held), "no `{held}` in:\n{c}");
    }
    // The guard reads the sample, besides the line that takes it, and the instant is
    // read by the guard besides the scheduler's clock and the line that takes it.
    assert!(count(&c, "sm->sce_inputs.v_heard_ms") >= 2, "{c}");
    assert!(count(&c, "sm->turn_now_us") >= 3, "{c}");
    // The instant a guard reads is the whole milliseconds of the turn's reading,
    // which the clock counts in microseconds (docs/adr/0134).
    assert!(c.contains("(sm->turn_now_us / 1000u)"), "{c}");
}

/// docs/adr/0172, D1a and D4: a C11 host answers an input that declares a range in a type
/// of its own, made only through its checked constructor or its constant macro, and the
/// sample holds the number it carries; an input that declares none is answered in its
/// own type.
#[test]
fn a_c11_host_answers_a_ranged_input_in_a_type_of_its_own() {
    let ranged = lease_with(r#" sce:range-min="1" sce:range-max="9223372036854775807""#);
    let (ok, out, c) = generate("c11", &ranged);
    assert!(ok, "C11 generates the machine:\n{out}");
    for held in [
        "#define PROBE_INPUT_HEARD_MS_MIN UINT64_C(1)",
        "#define PROBE_INPUT_HEARD_MS_MAX UINT64_C(9223372036854775807)",
        "typedef struct probe_input_heard_ms {\n    uint64_t value;\n} probe_input_heard_ms_t;",
        "static inline bool probe_input_heard_ms_from(uint64_t value, probe_input_heard_ms_t *out)",
        "#define PROBE_INPUT_HEARD_MS_OF(LITERAL)",
        "probe_input_heard_ms_t (*heard_ms)(void *user_data);",
        "sm->sce_inputs.v_heard_ms = sm->actions.heard_ms(sm->actions.user_data).value;",
        "    uint64_t v_heard_ms;\n",
    ] {
        assert!(c.contains(held), "no `{held}` in:\n{c}");
    }
    let (ok, out, c) = generate("c11", &well_formed());
    assert!(ok, "C11 generates the machine:\n{out}");
    assert!(
        !c.contains("probe_input_heard_ms"),
        "an input that declares no range is answered in its own type:\n{c}"
    );
}

/// A C11 machine opens a turn to sample an input though it holds no scheduler, and reads
/// no clock for it; one that reads the instant holds the scheduler's clock though it
/// delays no send, which it is built with (`_init_with_clock`).
#[test]
fn a_c11_machine_opens_turns_for_the_sample_it_reads() {
    let (ok, out, c) = generate("c11", &input_without_a_timer());
    assert!(ok, "C11 generates the machine:\n{out}");
    for held in [
        "    .begin_turn = engine_begin_turn,\n",
        "    bool in_turn;\n",
        "sm->sce_inputs.v_ready = sm->actions.ready(sm->actions.user_data);",
    ] {
        assert!(c.contains(held), "no `{held}` in:\n{c}");
    }
    for absent in ["turn_now_us", "scheduled_queue"] {
        assert!(!c.contains(absent), "`{absent}` in:\n{c}");
    }

    let (ok, out, c) = generate("c11", &instant_without_a_timer());
    assert!(ok, "C11 generates the machine:\n{out}");
    for held in [
        "sm->turn_now_us = sce_clock_read(&sm->clock);",
        "_init_with_clock(",
    ] {
        assert!(c.contains(held), "no `{held}` in:\n{c}");
    }
    assert!(!c.contains("sce_inputs"), "{c}");
}

/// docs/adr/0172, D2 to D4: the C++ machine's host interface answers the input, its
/// policy holds the turn's sample and takes it in `openTurn`, which the engine calls as
/// it opens the turn, and every read of the input or the instant is a read of that
/// sample.
#[test]
fn a_cpp_machine_samples_its_inputs_and_the_instant_as_a_turn_opens() {
    let (ok, out, cpp) = generate("cpp", &well_formed());
    assert!(ok, "C++ generates the machine:\n{out}");
    for held in [
        "virtual uint64_t heardMs() const = 0;",
        "uint64_t sce_now_ms_ = 0;",
        "uint64_t v_heard_ms = 0;",
        "SceInputs sce_inputs_;",
        "void openTurn(uint64_t nowMs) {",
        "sce_now_ms_ = nowMs;",
        "sce_inputs_.v_heard_ms = actions_->heardMs();",
    ] {
        assert!(cpp.contains(held), "no `{held}` in:\n{cpp}");
    }
    // The guard reads the sample, besides its declaration and the line that takes it.
    assert!(count(&cpp, "sce_inputs_.v_heard_ms") >= 2, "{cpp}");
    assert!(count(&cpp, "sce_now_ms_") >= 3, "{cpp}");
    assert!(!cpp.contains("sce/forge/ranged.h"), "{cpp}");
}

/// docs/adr/0172, D1a: a C++ host answers an input that declares a range in the forge
/// runtime's ranged integer, and the sample holds its number.
#[test]
fn a_cpp_host_answers_a_ranged_input_in_its_ranged_integer() {
    let ranged = lease_with(r#" sce:range-min="1" sce:range-max="9223372036854775807""#);
    let (ok, out, cpp) = generate("cpp", &ranged);
    assert!(ok, "C++ generates the machine:\n{out}");
    for held in [
        "#include <sce/forge/ranged.h>",
        "virtual ::SCE::Forge::Ranged<uint64_t, UINT64_C(1), UINT64_C(9223372036854775807)> heardMs() const = 0;",
        "sce_inputs_.v_heard_ms = actions_->heardMs().get();",
    ] {
        assert!(cpp.contains(held), "no `{held}` in:\n{cpp}");
    }
}

/// A C++ policy holds only the sample its machine reads: no instant for one that reads
/// an input alone, and no input for one that reads the instant alone.
#[test]
fn a_cpp_policy_holds_only_the_sample_it_reads() {
    let (ok, out, cpp) = generate("cpp", &input_only());
    assert!(ok, "C++ generates the machine:\n{out}");
    assert!(cpp.contains("void openTurn(uint64_t) {"), "{cpp}");
    assert!(!cpp.contains("sce_now_ms_"), "{cpp}");

    let (ok, out, cpp) = generate("cpp", &instant_only());
    assert!(ok, "C++ generates the machine:\n{out}");
    assert!(cpp.contains("sce_now_ms_ = nowMs;"), "{cpp}");
    assert!(!cpp.contains("sce_inputs_"), "{cpp}");

    let neither = instant_only().replace("_x.now_ms &lt; lease_ms", "lease_ms &gt; 0");
    let (ok, out, cpp) = generate("cpp", &neither);
    assert!(ok, "C++ generates the machine:\n{out}");
    for absent in ["openTurn(", "sce_now_ms_", "sce_inputs_"] {
        assert!(!cpp.contains(absent), "`{absent}` in:\n{cpp}");
    }
}

/// docs/adr/0172, D2 to D4: the Go machine's host interface answers the input, its
/// policy holds the turn's sample and takes it in `OpenTurn`, which the engine calls as
/// it opens the turn (`sce.TurnOpener`), and every read of the input or the instant is a
/// read of that sample.
#[test]
fn a_go_machine_samples_its_inputs_and_the_instant_as_a_turn_opens() {
    let (ok, out, go) = generate("go", &well_formed());
    assert!(ok, "Go generates the machine:\n{out}");
    for held in [
        "\tHeardMs() uint64\n",
        "type sceInputsProbe struct {\n\tvHeardMs uint64\n}\n",
        "\tsceNowMs uint64\n",
        "\tsceInputs sceInputsProbe\n",
        "\t\tsceInputs: sceInputsProbe{\n\t\t\tvHeardMs: 0,\n\t\t},\n",
        "var _ sce.TurnOpener = (*ProbePolicy)(nil)",
        "func (p *ProbePolicy) OpenTurn(nowMs int64) {\n",
        "\tp.sceNowMs = uint64(nowMs)\n",
        "\tp.sceInputs.vHeardMs = p.actions.HeardMs()\n",
    ] {
        assert!(go.contains(held), "no `{held}` in:\n{go}");
    }
    // The guard and the delay read the sample, besides the line that takes it.
    assert!(count(&go, "p.sceInputs.vHeardMs") >= 3, "{go}");
    assert!(count(&go, "p.sceNowMs") >= 3, "{go}");
    assert!(!go.contains("sce-forge-runtime/ranged"), "{go}");
}

/// docs/adr/0172, D1a and D4: a Go host answers an input that declares a range in a type
/// of its own over the forge runtime's `ranged.Of`, made only by its checked
/// constructor, and the sample holds the number it carries; an input that declares none
/// is answered in its own type.
#[test]
fn a_go_host_answers_a_ranged_input_in_a_type_of_its_own() {
    let ranged = lease_with(r#" sce:range-min="1" sce:range-max="9223372036854775807""#);
    let (ok, out, go) = generate("go", &ranged);
    assert!(ok, "Go generates the machine:\n{out}");
    for held in [
        "\t\"github.com/newmassrael/sce-forge-runtime/ranged\"\n",
        "type ProbeInputHeardMs = ranged.Of[uint64, ProbeInputHeardMsRange]\n",
        "func (ProbeInputHeardMsRange) Most() uint64 { return 9223372036854775807 }\n",
        "func NewProbeInputHeardMs(value uint64) (ProbeInputHeardMs, bool) {\n",
        "\tHeardMs() ProbeInputHeardMs\n",
        "\tp.sceInputs.vHeardMs = p.actions.HeardMs().Get()\n",
        "type sceInputsProbe struct {\n\tvHeardMs uint64\n}\n",
    ] {
        assert!(go.contains(held), "no `{held}` in:\n{go}");
    }
    let (ok, out, go) = generate("go", &well_formed());
    assert!(ok, "Go generates the machine:\n{out}");
    assert!(
        !go.contains("ProbeInputHeardMs"),
        "an input that declares no range is answered in its own type:\n{go}"
    );
}

/// A Go policy holds only the sample its machine reads: no instant for one that reads an
/// input alone, no input for one that reads the instant alone, and no sample at all, nor
/// `OpenTurn`, for one that reads neither.
#[test]
fn a_go_policy_holds_only_the_sample_it_reads() {
    let (ok, out, go) = generate("go", &input_only());
    assert!(ok, "Go generates the machine:\n{out}");
    assert!(
        go.contains("func (p *ProbePolicy) OpenTurn(_ int64) {"),
        "{go}"
    );
    assert!(!go.contains("sceNowMs"), "{go}");

    let (ok, out, go) = generate("go", &instant_only());
    assert!(ok, "Go generates the machine:\n{out}");
    assert!(go.contains("\tp.sceNowMs = uint64(nowMs)\n"), "{go}");
    assert!(!go.contains("sceInputs"), "{go}");

    let neither = instant_only().replace("_x.now_ms &lt; lease_ms", "lease_ms &gt; 0");
    let (ok, out, go) = generate("go", &neither);
    assert!(ok, "Go generates the machine:\n{out}");
    for absent in ["OpenTurn(", "TurnOpener", "sceNowMs", "sceInputs"] {
        assert!(!go.contains(absent), "`{absent}` in:\n{go}");
    }
}

/// docs/adr/0172, D2 to D4: the Python machine's host protocol answers the input, its
/// policy holds the turn's sample and takes it in `open_turn`, which the engine calls as
/// it opens the turn, every read of the input or the instant is a read of that sample,
/// and the module names the method that answers each input by the input's id.
#[test]
fn a_python_machine_samples_its_inputs_and_the_instant_as_a_turn_opens() {
    let (ok, out, python) = generate("python", &well_formed());
    assert!(ok, "Python generates the machine:\n{out}");
    for held in [
        "    def heard_ms(self) -> int:\n",
        "class _ProbeInputs:\n",
        "    __slots__ = (\"v_heard_ms\",)\n",
        "        self.v_heard_ms: int = 0\n",
        "        self._sce_now_ms: int = 0\n",
        "        self._sce_inputs = _ProbeInputs()\n",
        "    def open_turn(self, now_ms: int) -> None:\n",
        "        self._sce_now_ms = now_ms\n",
        "        self._sce_inputs.v_heard_ms = self._actions.heard_ms()\n",
        "    \"inputs\": {\n        \"heard_ms\": \"heard_ms\",\n    },\n",
    ] {
        assert!(python.contains(held), "no `{held}` in:\n{python}");
    }
    // The guard and the delay read the sample, besides the line that takes it.
    assert!(
        count(&python, "self._sce_inputs.v_heard_ms") >= 3,
        "{python}"
    );
    assert!(count(&python, "self._sce_now_ms") >= 4, "{python}");
    assert!(!python.contains("sce_ranged"), "{python}");
}

/// docs/adr/0172, D1a and D4: a Python host answers an input that declares a range in a
/// class of its own over the forge runtime's `Ranged`, which refuses a number outside
/// it, and the sample holds the number it carries; an input that declares none is
/// answered in its own type.
#[test]
fn a_python_host_answers_a_ranged_input_in_a_class_of_its_own() {
    let ranged = lease_with(r#" sce:range-min="1" sce:range-max="9223372036854775807""#);
    let (ok, out, python) = generate("python", &ranged);
    assert!(ok, "Python generates the machine:\n{out}");
    for held in [
        "import sce_forge_runtime.ranged as sce_ranged\n",
        "class ProbeInputHeardMs(sce_ranged.Ranged):\n",
        "    LEAST = 1\n    MOST = 9223372036854775807\n",
        "    def heard_ms(self) -> ProbeInputHeardMs:\n",
        "        self._sce_inputs.v_heard_ms = self._actions.heard_ms().get()\n",
        "        self.v_heard_ms: int = 0\n",
    ] {
        assert!(python.contains(held), "no `{held}` in:\n{python}");
    }
    let (ok, out, python) = generate("python", &well_formed());
    assert!(ok, "Python generates the machine:\n{out}");
    assert!(
        !python.contains("ProbeInputHeardMs"),
        "an input that declares no range is answered in its own type:\n{python}"
    );
}

/// A Python policy holds only the sample its machine reads, and names no input it does
/// not hold.
#[test]
fn a_python_policy_holds_only_the_sample_it_reads() {
    let (ok, out, python) = generate("python", &input_only());
    assert!(ok, "Python generates the machine:\n{out}");
    assert!(
        python.contains("    def open_turn(self, now_ms: int) -> None:\n"),
        "{python}"
    );
    assert!(!python.contains("_sce_now_ms"), "{python}");

    let (ok, out, python) = generate("python", &instant_only());
    assert!(ok, "Python generates the machine:\n{out}");
    assert!(
        python.contains("        self._sce_now_ms = now_ms\n"),
        "{python}"
    );
    for absent in ["_sce_inputs", "\"inputs\":"] {
        assert!(!python.contains(absent), "`{absent}` in:\n{python}");
    }

    let neither = instant_only().replace("_x.now_ms &lt; lease_ms", "lease_ms &gt; 0");
    let (ok, out, python) = generate("python", &neither);
    assert!(ok, "Python generates the machine:\n{out}");
    for absent in ["def open_turn(", "_sce_now_ms", "_sce_inputs"] {
        assert!(!python.contains(absent), "`{absent}` in:\n{python}");
    }
}

/// A Go or Python machine that holds no variable of its own and reads an input in a
/// guard has what its guard's lowering calls, the forge runtime's `algorithm` and, in
/// Python, the guard's evaluation, which a machine with no variable had none of.
#[test]
fn a_go_or_python_machine_of_inputs_alone_has_what_its_guards_call() {
    let (ok, out, go) = generate("go", &input_without_a_timer());
    assert!(ok, "Go generates the machine:\n{out}");
    for held in [
        "\tscealgorithm \"github.com/newmassrael/sce-forge-runtime/algorithm\"\n",
        "\t_ scealgorithm.Failure\n",
        "\t\t\tvReady: false,\n",
        "\tp.sceInputs.vReady = p.actions.Ready()\n",
    ] {
        assert!(go.contains(held), "no `{held}` in:\n{go}");
    }

    let (ok, out, python) = generate("python", &input_without_a_timer());
    assert!(ok, "Python generates the machine:\n{out}");
    for held in [
        "import sce_forge_runtime.algorithm as sce_algorithm\n",
        "    def _sce_condition(self, thunk, on_failure, failed) -> bool:\n",
        "        self.v_ready: bool = False\n",
        "        self._sce_inputs.v_ready = self._actions.ready()\n",
    ] {
        assert!(python.contains(held), "no `{held}` in:\n{python}");
    }
}

/// An input of an enum, whose variants' values begin past zero: before the first turn the
/// Go and Python samples hold the enum's first variant, a value of its type, as each
/// lane names a variant.
#[test]
fn a_go_or_python_sample_of_an_enum_input_holds_a_variant_before_the_first_turn() {
    let doc = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="a" datamodel="sce-static" name="probe">
  <sce:import kind="enum" src="enum_item_status.scxml" as="Status"/>
  <datamodel>
    <data id="status" sce:type="enum:Status" sce:direction="in"/>
  </datamodel>
  <state id="a"><transition event="go" cond="status === Status.done" target="b"/></state>
  <state id="b"><transition event="back" target="a"/></state>
</scxml>
"#;
    let beside = ["enum_item_status.scxml"];
    let (ok, out, go) = generate_beside("go", doc, &beside);
    assert!(ok, "Go generates the machine:\n{out}");
    for held in [
        "\tStatus() ProbeStatusEnum\n",
        "\t\t\tvStatus: ProbeStatusEnumOpen,\n",
    ] {
        assert!(go.contains(held), "no `{held}` in:\n{go}");
    }
    let (ok, out, python) = generate_beside("python", doc, &beside);
    assert!(ok, "Python generates the machine:\n{out}");
    for held in [
        "    def status(self) -> ProbeStatusEnum:\n",
        "        self.v_status: ProbeStatusEnum = ProbeStatusEnum.OPEN\n",
    ] {
        assert!(python.contains(held), "no `{held}` in:\n{python}");
    }
}

/// docs/adr/0172, D2 to D4: the Kotlin machine's host interface answers the input and its
/// recorder holds the value a test gives it, the machine holds the turn's sample and takes
/// it in `openTurn`, which the engine calls as it opens the turn, and every read of the
/// input or the instant is a read of that sample.
#[test]
fn a_kotlin_machine_samples_its_inputs_and_the_instant_as_a_turn_opens() {
    let (ok, out, kotlin) = generate("kotlin", &well_formed());
    assert!(ok, "Kotlin generates the machine:\n{out}");
    for held in [
        "    fun heardMs(): ULong\n",
        "fun setHeardMs(value: ULong) {",
        "override fun heardMs(): ULong =",
        "private var sceNowMs: ULong = 0uL",
        "var vHeardMs: ULong = 0uL",
        "private val sceInputs = SceInputs()",
        "override fun openTurn(nowMs: Long) {",
        "sceNowMs = nowMs.toULong()",
        "sceInputs.vHeardMs = actions.heardMs()\n",
    ] {
        assert!(kotlin.contains(held), "no `{held}` in:\n{kotlin}");
    }
    // The guard reads the sample, besides the line that takes it, and the instant is
    // read by the guard besides its declaration and the line that takes it.
    assert!(count(&kotlin, "sceInputs.vHeardMs") >= 2, "{kotlin}");
    assert!(count(&kotlin, "sceNowMs") >= 3, "{kotlin}");
}

/// docs/adr/0172, D1a: a Kotlin host answers an input that declares a range in a type of
/// its own, made only through its checked `of`, and the sample holds the number it
/// carries; an input that declares none is answered in its own type.
#[test]
fn a_kotlin_host_answers_a_ranged_input_in_a_type_of_its_own() {
    let ranged = lease_with(r#" sce:range-min="1" sce:range-max="9223372036854775807""#);
    let (ok, out, kotlin) = generate("kotlin", &ranged);
    assert!(ok, "Kotlin generates the machine:\n{out}");
    for held in [
        "value class ProbeInputHeardMs private constructor(val value: ULong) {",
        "const val MIN: ULong = 1u\n",
        "const val MAX: ULong = 9223372036854775807u\n",
        "fun of(value: ULong): ProbeInputHeardMs? = if (value >= MIN && value <= MAX) ProbeInputHeardMs(value) else null",
        "    fun heardMs(): ProbeInputHeardMs\n",
        "sceInputs.vHeardMs = actions.heardMs().value\n",
        "var vHeardMs: ULong = 0uL",
    ] {
        assert!(kotlin.contains(held), "no `{held}` in:\n{kotlin}");
    }
    let (ok, out, kotlin) = generate("kotlin", &well_formed());
    assert!(ok, "Kotlin generates the machine:\n{out}");
    assert!(
        !kotlin.contains("ProbeInputHeardMs"),
        "an input that declares no range is answered in its own type:\n{kotlin}"
    );
}

/// docs/adr/0172, D2 to D4: the Swift machine's host protocol answers the input and its
/// recorder holds the value a test gives it, the policy holds the turn's sample and takes
/// it in `openTurn`, which the engine calls as it opens the turn, and every read of the
/// input or the instant is a read of that sample.
#[test]
fn a_swift_machine_samples_its_inputs_and_the_instant_as_a_turn_opens() {
    let (ok, out, swift) = generate("swift", &well_formed());
    assert!(ok, "Swift generates the machine:\n{out}");
    for held in [
        "    func heardMs() -> UInt64\n",
        "public func setHeardMs(_ value: UInt64) {",
        "public func heardMs() -> UInt64 {",
        "private var sceNowMs: UInt64 = 0",
        "var vHeardMs: UInt64 = 0",
        "private var sceInputs = SceInputs()",
        "public func openTurn(nowMs: Int64) {",
        "self.sceNowMs = UInt64(nowMs)",
        "self.sceInputs.vHeardMs = self.actions.heardMs()\n",
    ] {
        assert!(swift.contains(held), "no `{held}` in:\n{swift}");
    }
    // The guard reads the sample, besides the line that takes it, and the instant too.
    assert!(count(&swift, "self.sceInputs.vHeardMs") >= 2, "{swift}");
    assert!(count(&swift, "self.sceNowMs") >= 2, "{swift}");
}

/// docs/adr/0172, D1a: a Swift host answers an input that declares a range in a type of
/// its own, made only through its failable initializer, and the sample holds the number
/// it carries; an input that declares none is answered in its own type.
#[test]
fn a_swift_host_answers_a_ranged_input_in_a_type_of_its_own() {
    let ranged = lease_with(r#" sce:range-min="1" sce:range-max="9223372036854775807""#);
    let (ok, out, swift) = generate("swift", &ranged);
    assert!(ok, "Swift generates the machine:\n{out}");
    for held in [
        "public struct ProbeInputHeardMs: Hashable, Sendable {",
        "public static let range: ClosedRange<UInt64> = 1...9223372036854775807\n",
        "public init?(_ value: UInt64) {",
        "    func heardMs() -> ProbeInputHeardMs\n",
        "self.sceInputs.vHeardMs = self.actions.heardMs().value\n",
        "var vHeardMs: UInt64 = 0",
    ] {
        assert!(swift.contains(held), "no `{held}` in:\n{swift}");
    }
    let (ok, out, swift) = generate("swift", &well_formed());
    assert!(ok, "Swift generates the machine:\n{out}");
    assert!(
        !swift.contains("ProbeInputHeardMs"),
        "an input that declares no range is answered in its own type:\n{swift}"
    );
}

/// A Kotlin machine and a Swift policy hold only the sample they read: no instant for one
/// that reads an input alone, no input for one that reads the instant alone, and no
/// `openTurn` of their own for one that reads neither, which keeps the engine's, taking
/// nothing.
#[test]
fn a_kotlin_machine_and_a_swift_policy_hold_only_the_sample_they_read() {
    let neither = instant_only().replace("_x.now_ms &lt; lease_ms", "lease_ms &gt; 0");
    for (lane, opens, instant, inputs) in [
        (
            "kotlin",
            "override fun openTurn(nowMs: Long) {",
            "sceNowMs",
            "sceInputs",
        ),
        (
            "swift",
            "public func openTurn(nowMs: Int64) {",
            "sceNowMs",
            "sceInputs",
        ),
    ] {
        let (ok, out, code) = generate(lane, &input_only());
        assert!(ok, "{lane} generates the machine:\n{out}");
        assert!(
            code.contains(opens) && code.contains(inputs),
            "{lane}:\n{code}"
        );
        assert!(!code.contains(instant), "{lane}:\n{code}");

        let (ok, out, code) = generate(lane, &instant_only());
        assert!(ok, "{lane} generates the machine:\n{out}");
        assert!(
            code.contains(opens) && code.contains(instant),
            "{lane}:\n{code}"
        );
        assert!(!code.contains(inputs), "{lane}:\n{code}");

        let (ok, out, code) = generate(lane, &neither);
        assert!(ok, "{lane} generates the machine:\n{out}");
        for absent in ["openTurn(", instant, inputs] {
            assert!(!code.contains(absent), "{lane}: `{absent}` in:\n{code}");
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
/// from the sample the Interpreter takes as each turn opens, `$SceTurn`, an input held
/// to its type by the library's `input`; the `<data>` that installs the library
/// declares the document's inputs, `$SceTurnInputs`, and an input's own `<data>` is no
/// variable of the lowered document.
#[test]
fn the_interpreters_lowering_reads_the_turns_sample() {
    let lowered = sce_build::forge::static_js::lower_source(&well_formed(), "probe")
        .unwrap_or_else(|e| panic!("the Interpreter lowers an input and the instant: {e:?}"));
    let read = attribute_text(&lowered);
    for held in [
        "$SceTurn.now_ms",
        "$SceStatic.input($SceTurn.inputs, 'heard_ms', 'uint64')",
        "globalThis.$SceTurnInputs = [\"heard_ms\"];",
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
        read.contains("globalThis.$SceTurnInputs = [];") && read.contains("$SceTurn.now_ms"),
        "{read}"
    );
    assert!(!read.contains("$SceStatic.input("), "{read}");
    let read = attribute_text(
        &sce_build::forge::static_js::lower_source(&input_only(), "probe")
            .unwrap_or_else(|e| panic!("an input alone lowers: {e:?}")),
    );
    assert!(
        read.contains("globalThis.$SceTurnInputs = [\"heard_ms\"];")
            && !read.contains("$SceTurn.now_ms"),
        "{read}"
    );

    // A document that takes no sample declares none, so the Interpreter takes none.
    let neither = instant_only().replace("_x.now_ms &lt; lease_ms", "lease_ms &gt; 0");
    let read = attribute_text(
        &sce_build::forge::static_js::lower_source(&neither, "probe")
            .unwrap_or_else(|e| panic!("a document that samples nothing lowers: {e:?}")),
    );
    assert!(!read.contains("$SceTurn"), "{read}");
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
