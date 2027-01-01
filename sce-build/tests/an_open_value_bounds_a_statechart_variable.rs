// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// An open value (docs/adr/0206, D1, D2 and D5; docs/SCE_ACCEPTED_SUBSET.md §2.15, "A
// value its opener gives"): `<data sce:from="open">` declares a value whoever opens the
// machine gives once, and a bound of a statechart's own variable may name it
// (`bytes[@room]`). The declaration holds its rules, every statement that would write
// the value is refused on its own code, an open bound stands only where it names an
// open value of the document, a whole collection is taken into a place of open bound
// only where the build proves it fits, and every lane refuses the machine by name
// until it opens one: Rust opens one whose open bounds are those of a map whose values
// lie in stripes (step 3), and refuses every other open bound naming that shape.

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

/// Run `sce-codegen <args…> probe.scxml` with JSON diagnostics, `siblings` written
/// beside the document, and return `(exit_ok, output)`.
fn run(args: &[&str], doc: &str, siblings: &[(&str, &str)]) -> (bool, String) {
    let dir = tempdir().expect("tempdir");
    for (name, text) in siblings {
        std::fs::write(dir.path().join(name), text).expect("write sibling");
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

/// A child that declares an open value of its own.
const OPENED_CHILD: &str = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="run" datamodel="sce-static" name="child">
  <datamodel>
    <data id="cells" sce:type="uint32" sce:from="open"/>
  </datamodel>
  <state id="run"/>
</scxml>
"#;

fn check(args: &[&str], doc: &str) -> (bool, String) {
    run(args, doc, &[("child.scxml", OPENED_CHILD)])
}

/// A statechart whose open values are `room` (at least 4, at most 64) and
/// `instances`, with variables whose bounds name them. `room`'s declaration
/// ends with `extra` on line [`ROOM_LINE`]; `decl` is one more declaration,
/// on line [`DECL_LINE`]; the `go` transition holds `body`, a statement
/// of which stands on line [`BODY_LINE`].
fn statechart(extra: &str, decl: &str, body: &str) -> String {
    format!(
        r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="sce-static" name="probe">
  <datamodel>
    <data id="room" sce:type="uint32" sce:from="open" sce:range-min="4" sce:range-max="64"{extra}/>
    <data id="instances" sce:type="uint16" sce:from="open"/>
    <data id="last" sce:type="map&lt;uint32, bytes[@room]&gt;[@instances]"/>
    <data id="rows" sce:type="list&lt;uint32&gt;[@instances]"/>
    <data id="name" sce:type="string[@room]" expr="'ab'"/>
    <data id="count" sce:type="uint32" expr="room"/>
{decl}
  </datamodel>
  <state id="s">
    <transition event="go" type="internal">
{body}
    </transition>
  </state>
</scxml>
"#
    )
}

const ROOM_LINE: u32 = 5;
const NAME_LINE: u32 = 9;
const DECL_LINE: u32 = 11;
const BODY_LINE: u32 = 15;

/// A body that reads both values and writes the variables they bound.
const READS: &str = r#"      <assign location="count" expr="room"/>
      <sce:append target="rows" expr="count"/>"#;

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

/// A machine whose variables are bounded by its open values, read in an
/// initial value and in a guard's statements, keeps every rule.
#[test]
fn an_open_value_bounds_the_variables_that_name_it() {
    let (ok, out) = check(&["check"], &statechart("", "", READS));
    assert!(ok, "the judge takes an open value and its bounds:\n{out}");
}

/// Every statement that writes an open value is refused as
/// `validation/open-value-assigned`, on its own row, the place as written its
/// `actual`.
#[test]
fn every_statement_that_writes_an_open_value_is_refused() {
    let writes = [
        r#"      <assign location="room" expr="1"/>"#,
        r#"      <foreach array="rows" item="room"><assign location="count" expr="1"/></foreach>"#,
        r#"      <foreach array="rows" item="count" index="room"><assign location="count" expr="1"/></foreach>"#,
    ];
    for body in writes {
        let (ok, out) = check(&["check"], &statechart("", "", body));
        assert!(!ok, "a write of `room` is refused:\n{out}");
        assert_refused_at(&out, "validation/open-value-assigned", BODY_LINE);
        assert!(
            out.contains("\"actual\":\"room\""),
            "the place written is the record's `actual`:\n{out}"
        );
    }
}

/// The declaration takes nothing the document would give it, is no input and
/// no output, is an unsigned integer of at most 32 bits with a range of its
/// type, and stands in the document's own datamodel.
#[test]
fn a_declaration_of_an_open_value_holds_its_rules() {
    for extra in [
        r#" expr="4""#,
        r#" sce:direction="out""#,
        r#" sce:direction="in""#,
    ] {
        let (ok, out) = check(&["check"], &statechart(extra, "", READS));
        assert!(!ok, "`{extra}` beside sce:from=\"open\" is refused:\n{out}");
        assert_refused_at(&out, "scxml/static-datamodel-rule", ROOM_LINE);
    }
    for (from, to) in [
        (
            r#"sce:type="uint32" sce:from="open""#,
            r#"sce:type="uint64" sce:from="open""#,
        ),
        (
            r#"sce:type="uint32" sce:from="open""#,
            r#"sce:type="int32" sce:from="open""#,
        ),
        (r#"sce:range-max="64""#, r#"sce:range-max="3""#),
    ] {
        let doc = statechart("", "", READS).replacen(from, to, 1);
        let (ok, out) = check(&["check"], &doc);
        assert!(!ok, "`{to}` is refused:\n{out}");
        assert_refused_at(&out, "scxml/static-datamodel-rule", ROOM_LINE);
    }
    let doc = statechart("", "", READS).replacen(
        "  <state id=\"s\">\n",
        "  <state id=\"s\">\n    <datamodel><data id=\"late\" sce:type=\"uint8\" sce:from=\"open\"/></datamodel>\n",
        1,
    );
    let (ok, out) = check(&["check"], &doc);
    assert!(!ok, "an open value of a state is refused:\n{out}");
    assert_refused_at(&out, "scxml/static-datamodel-rule", 14);
}

/// An open bound names an open value of the document, and bounds a variable of
/// the machine's own: one naming nothing, one in a value the machine is
/// handed, and one in an event's field are `validation/open-bound-misplaced`.
#[test]
fn an_open_bound_stands_only_where_it_names_an_open_value() {
    for decl in [
        r#"    <data id="cells" sce:type="list&lt;uint8&gt;[@cell]"/>"#,
        r#"    <data id="cfg" sce:type="list&lt;uint8&gt;[@room]" sce:from="deployment"/>"#,
    ] {
        let (ok, out) = check(&["check"], &statechart("", decl, READS));
        assert!(!ok, "`{decl}` is refused:\n{out}");
        assert_refused_at(&out, "validation/open-bound-misplaced", DECL_LINE);
    }
    let schema = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="frame" sce:event-name="frame">
  <datamodel>
    <data id="payload" sce:type="bytes[@room]" sce:direction="in"/>
  </datamodel>
</scxml>
"#;
    let (ok, out) = run(&["check"], schema, &[]);
    assert!(!ok, "an event's field names no open value:\n{out}");
    assert_refused_at(&out, "validation/open-bound-misplaced", 5);
}

/// A whole map taken into a place of open bound is proved where its own bound
/// is that open value or at most the least it admits, and refused as
/// `validation/open-bound-unproved` otherwise; a text's initial value is held
/// to that least.
#[test]
fn a_whole_value_written_against_an_open_bound_is_proved_or_refused() {
    let decl = r#"    <data id="fixed" sce:type="map&lt;uint32, uint8&gt;[8]"/>
    <data id="few" sce:type="map&lt;uint32, uint8&gt;[4]"/>
    <data id="cells" sce:type="map&lt;uint32, uint8&gt;[@room]"/>"#;
    let (ok, out) = check(
        &["check"],
        &statechart("", decl, r#"      <assign location="cells" expr="few"/>"#),
    );
    assert!(ok, "a map of at most the least fits:\n{out}");
    let (ok, out) = check(
        &["check"],
        &statechart("", decl, r#"      <assign location="cells" expr="fixed"/>"#),
    );
    assert!(!ok, "a map past the least is not proved:\n{out}");
    assert_refused_at(&out, "validation/open-bound-unproved", BODY_LINE + 2);
    let doc = statechart("", "", READS).replacen("expr=\"'ab'\"", "expr=\"'abcde'\"", 1);
    let (ok, out) = check(&["check"], &doc);
    assert!(!ok, "an initial text past the least is refused:\n{out}");
    assert_refused_at(&out, "scxml/static-datamodel-rule", NAME_LINE);
}

/// A child session is started by its parent, which has no storage to lend it:
/// an `<invoke>` of a child that declares an open value is refused at the
/// invoke.
#[test]
fn a_child_that_declares_an_open_value_is_refused_at_its_invoke() {
    let doc = r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="sce-static" name="probe">
  <datamodel>
    <data id="count" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="s">
    <invoke id="worker" type="scxml" src="child.scxml"/>
  </state>
</scxml>
"#;
    let (ok, out) = check(&["check"], doc);
    assert!(!ok, "a child with an open value is refused:\n{out}");
    assert_refused_at(&out, "scxml/static-datamodel-rule", 8);
    assert!(out.contains("cells"), "the child's value is named:\n{out}");
}

/// Every lane but Rust opens no machine with an open value yet, and every
/// backend but Rust, and the Interpreter's lowering, refuses the document by
/// name. Rust opens one (docs/adr/0206, "Order of work", step 3) and holds an
/// open bound only in a map whose values lie in stripes: the list of
/// `instances` rows is refused by name, naming that shape.
#[test]
fn every_lane_refuses_a_machine_with_an_open_value_by_name() {
    let doc = statechart("", "", READS);
    for language in Language::ALL {
        let name = language.canonical_name();
        let (ok, out) = check(&["check", "-l", name], &doc);
        assert!(!ok, "{name} opens no machine with an open list yet:\n{out}");
        let landing = if *language == Language::Rust {
            "docs/adr/0206, D4"
        } else {
            "docs/adr/0206, D7"
        };
        assert!(
            out.contains("\"code\":\"generate/unsupported-feature\"") && out.contains(landing),
            "{name} refuses it by name, naming {landing}:\n{out}"
        );
    }
    let (ok, out) = check(&["lower"], &doc);
    assert!(
        !ok,
        "the Interpreter opens no machine with an open value:\n{out}"
    );
    assert!(
        out.contains("generate/unsupported-feature") && out.contains("docs/adr/0206, D7"),
        "the Interpreter refuses it by name:\n{out}"
    );
}

/// A statechart whose one open bound is that of a map whose values lie in
/// stripes (docs/adr/0206, D4): `frames`, a frame of at most `room` bytes for
/// each of at most `instances` keys, declared with `attrs` beside its type,
/// `decl` one more declaration, and the `go` transition holding `body`.
fn striped(attrs: &str, decl: &str, body: &str) -> String {
    format!(
        r#"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="sce-static" name="probe">
  <datamodel>
    <data id="room" sce:type="uint16" sce:from="open" sce:range-min="4" sce:range-max="64"/>
    <data id="instances" sce:type="uint8" sce:from="open" sce:range-min="1"/>
    <data id="frames" sce:type="map&lt;uint32, bytes[@room]&gt;[@instances]"{attrs}/>
    <data id="held" sce:type="uint32" expr="0"/>
    <data id="last" sce:type="bytes[64]" expr="''"/>
{decl}
  </datamodel>
  <state id="s">
    <transition event="go" type="internal">
{body}
    </transition>
  </state>
</scxml>
"#
    )
}

/// A body that puts into the map, counts it, asks it, reads a key of it, walks
/// it lent where it stands, and removes from it and empties it.
const STRIPED_WRITES: &str = r#"      <sce:put target="frames" key="held" expr="last"/>
      <assign location="held" expr="len(frames)"/>
      <if cond="has(frames, 7)"><assign location="last" expr="frames[7]"/></if>
      <foreach array="frames" item="frame" sce:key="sensor"><assign location="held" expr="held + len(frame)"/></foreach>
      <sce:remove target="frames" key="7"/>
      <sce:clear target="frames"/>"#;

/// Rust opens a machine whose open bounds are those of a map whose values lie
/// in stripes (docs/adr/0206, "Order of work", step 3): the values it reads, the
/// runs it is lent and its one constructor that takes them, the map over those
/// runs, a put that answers a value past the open width, and a read of a key
/// through the stripe that holds it.
#[test]
fn rust_opens_a_machine_whose_open_bounds_are_a_striped_maps() {
    let doc = striped("", "", STRIPED_WRITES);
    let out_dir = tempdir().expect("an output directory");
    let out = out_dir.path().to_str().expect("a utf-8 path").to_string();
    let (ok, printed) = check(&["generate", "-l", "rust", "-o", out.as_str()], &doc);
    assert!(ok, "Rust opens the machine:\n{printed}");
    let code: String = std::fs::read_dir(out_dir.path())
        .expect("the output directory")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|e| e == "rs"))
        .map(|path| std::fs::read_to_string(path).expect("a generated file"))
        .collect();
    for part in [
        "pub struct ProbeOpen",
        "pub struct ProbeNeeds",
        "pub struct ProbeLent<'sce_open>",
        "::sce_rust_runtime::StripedMap<'sce_open, u32, u8,",
        "::sce_rust_runtime::open::striped_map::<",
        "pub fn open(",
        "::sce_rust_runtime::portable::stripes::value",
    ] {
        assert!(code.contains(part), "the machine holds `{part}`:\n{code}");
    }
    assert!(
        !code.contains("pub fn new_with_session_id("),
        "a machine opened with values has no constructor that takes none:\n{code}"
    );
}

/// Every other way of holding the striped map is refused by name on Rust,
/// naming the shape it holds (docs/adr/0206, D4): published to a host, walked by
/// a body that writes it, taken whole from another map, and an open bound of
/// any other variable.
#[test]
fn rust_refuses_what_it_does_not_hold_of_a_striped_map_by_name() {
    let cases = [
        (
            striped(r#" sce:direction="out""#, "", STRIPED_WRITES),
            "is lent to no host",
        ),
        (
            striped(
                "",
                "",
                r#"      <foreach array="frames" item="frame" sce:key="sensor"><sce:remove target="frames" key="sensor"/></foreach>"#,
            ),
            "is walked where it stands",
        ),
        (
            striped(
                "",
                r#"    <data id="spare" sce:type="map&lt;uint32, bytes[@room]&gt;[@instances]"/>"#,
                r#"      <assign location="frames" expr="spare"/>"#,
            ),
            "taken whole into or out of no other map",
        ),
        (
            striped(
                "",
                r#"    <data id="rows" sce:type="list&lt;uint32&gt;[@instances]"/>"#,
                STRIPED_WRITES,
            ),
            "only in a map whose count and whose values' bound are open values",
        ),
        (
            striped(
                "",
                r#"    <data id="sorted" sce:type="map&lt;uint32, bytes[@room], lookup:sorted&gt;[@instances]"/>"#,
                STRIPED_WRITES,
            ),
            // docs/adr/0263, D6: its values lie in no stripes.
            "whose values lie in no stripes",
        ),
    ];
    for (doc, part) in cases {
        let (ok, out) = check(&["check", "-l", "rust"], &doc);
        assert!(!ok, "Rust refuses it:\n{out}");
        assert!(
            out.contains("\"code\":\"generate/unsupported-feature\"")
                && out.contains(part)
                && out.contains("docs/adr/0206, D4"),
            "Rust refuses it by name, `{part}`:\n{out}"
        );
    }
}
