// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The order a map's or a set's type names, `order:<alias>` (docs/adr/0207):
//! the comparison of its key the document imports under that alias, judged by
//! the `sce-static` checker where the type is declared
//! (`validation/map-order-comparison`, D2), and the document's use of that
//! import; refused by name in an algorithm's slot until the step for
//! algorithms lands it, and by every lane until its own step does
//! (`generate/unsupported-feature`, D8); lowered for the Interpreter,
//! whose library puts an absent key at the place a binary search under the
//! comparison finds (D5, "Order of work", step 3); generated for Rust, whose
//! machine holds the map in the runtime's map of that order, a unit type
//! whose comparison calls the generated algorithm (step 4); and generated for
//! C11, whose machine holds it in the type the header's ordered macros declare
//! over a function of the machine's that calls the generated algorithm
//! (step 5).
//!
//! Each refusal is the accepted statechart with its comparison changed, so the
//! refusal is the comparison's and nothing else's.

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::diagnostic::ToDiagnostics;
use sce_build::forge::error::{ForgeError, Located};
use sce_build::forge::event_schema_check::ComposedLowering;
use sce_build::forge::parser::parse_forge;
use sce_build::generator::Language;
use sce_build::DocumentLabel;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// `ty` as an attribute spells it, `<` and `>` escaped.
fn escaped(ty: &str) -> String {
    ty.replace('<', "&lt;").replace('>', "&gt;")
}

/// An algorithm named `name` that imports the event schemas `imports` (an
/// alias and a file beside it), takes one parameter of each type of
/// `params`, named `a`, `b`, `c` in turn, returns `ret`, declaring
/// `may-fail` where `may_fail` holds, and whose body is `body`.
fn algorithm(
    name: &str,
    imports: &[(&str, &str)],
    params: &[&str],
    ret: &str,
    may_fail: bool,
    body: &str,
) -> String {
    let imports: String = imports
        .iter()
        .map(|(alias, src)| {
            format!("\n  <sce:import kind=\"event-schema\" src=\"{src}\" as=\"{alias}\"/>")
        })
        .collect();
    let params: String = params
        .iter()
        .zip(["a", "b", "c"])
        .map(|(ty, name)| {
            format!(
                "\n    <sce:param name=\"{name}\" type=\"{}\"/>",
                escaped(ty)
            )
        })
        .collect();
    let may_fail = if may_fail { r#" may-fail="true""# } else { "" };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="{name}" version="1.0">{imports}
  <sce:signature>{params}
    <sce:return type="{}"{may_fail}/>
  </sce:signature>
  <sce:body>
    {body}
  </sce:body>
</scxml>
"#,
        escaped(ret)
    )
}

/// The comparison of two `uint16` keys, the smaller first.
fn protocol_before() -> String {
    algorithm(
        "protocol_before",
        &[],
        &["uint16", "uint16"],
        "bool",
        false,
        r#"<sce:return expr="a &lt; b"/>"#,
    )
}

/// An event schema named `name` of two `uint32` fields, `low` and `high`.
fn peer(name: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="event-schema" name="{name}" sce:event-name="{name}.sent">
  <datamodel>
    <data id="low" sce:type="uint32" sce:direction="in"/>
    <data id="high" sce:type="uint32" sce:direction="in"/>
  </datamodel>
</scxml>
"#
    )
}

/// A `sce-static` statechart that imports `imports` (a kind, a file beside it
/// and an alias) and declares the variable `offered` of `ty`.
fn statechart(imports: &[(&str, &str, &str)], ty: &str) -> String {
    let imports: String = imports
        .iter()
        .map(|(kind, src, alias)| {
            format!("\n  <sce:import kind=\"{kind}\" src=\"{src}\" as=\"{alias}\"/>")
        })
        .collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="s" datamodel="sce-static" name="probe">{imports}
  <datamodel>
    <data id="offered" sce:type="{}"/>
  </datamodel>
  <state id="s"/>
</scxml>
"#,
        escaped(ty)
    )
}

/// The statechart that imports `protocol_before.scxml` as `ProtocolBefore` and
/// declares `offered` of `ty`.
fn ordered(ty: &str) -> String {
    statechart(
        &[("algorithm", "protocol_before.scxml", "ProtocolBefore")],
        ty,
    )
}

/// The ordered set the accepted statechart declares.
const OFFERED: &str = "set<uint16, order:ProtocolBefore>[16]";

/// `document` written as `probe.scxml` in a scratch directory beside each of
/// `siblings` (a file name and its text); the directory is kept while the
/// returned guard lives.
fn written(document: &str, siblings: &[(&str, String)]) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for (name, text) in siblings {
        std::fs::write(dir.path().join(name), text).expect("write a sibling");
    }
    let path = dir.path().join("probe.scxml");
    std::fs::write(&path, document).expect("write the statechart");
    (dir, path)
}

/// `sce-codegen --error-format=json <args> <path>`: whether it passed, and
/// what it printed.
fn run(args: &[&str], path: &Path) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(args)
        .arg(path)
        .output()
        .expect("invoke sce-codegen");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout),
    )
}

/// `check` of `document` beside `siblings`.
fn check(document: &str, siblings: &[(&str, String)]) -> (bool, String) {
    let (_dir, path) = written(document, siblings);
    run(&["check"], &path)
}

/// docs/adr/0207, D1 and D2: an order that names an algorithm of two keys
/// of the key's type answering `bool` is accepted, of a number, a text whose
/// parameters hold the key's longest, and a record of the schema the key's
/// is, and on a set held at a key of a map; and naming it is the document's
/// use of its import, which a map in put order leaves unused.
#[test]
fn an_order_names_a_comparison_of_the_key_and_uses_its_import() {
    let comparison = || vec![("protocol_before.scxml", protocol_before())];
    for ty in [
        OFFERED,
        "map<uint16, bool, order:ProtocolBefore>[4]",
        "map<uint8, set<uint16, order:ProtocolBefore>[2]>[4]",
    ] {
        let (ok, out) = check(&ordered(ty), &comparison());
        assert!(ok, "{ty} is accepted:\n{out}");
    }
    // A text key, compared by parameters that hold its longest text. That the
    // comparison orders the keys totally is its proof's to say (D3), not the
    // checker's.
    let text_before = algorithm(
        "text_before",
        &[],
        &["string[8]", "string[8]"],
        "bool",
        false,
        r#"<sce:return expr="true"/>"#,
    );
    let (ok, out) = check(
        &statechart(
            &[("algorithm", "text_before.scxml", "TextBefore")],
            "set<string[8], order:TextBefore>[4]",
        ),
        &[("text_before.scxml", text_before)],
    );
    assert!(ok, "a text key is accepted:\n{out}");
    // A record key, compared by an algorithm that imports the same schema.
    let peer_before = algorithm(
        "peer_before",
        &[("Peer", "peer.scxml")],
        &["record:Peer", "record:Peer"],
        "bool",
        false,
        r#"<sce:return expr="a.low &lt; b.low"/>"#,
    );
    let (ok, out) = check(
        &statechart(
            &[
                ("event-schema", "peer.scxml", "Peer"),
                ("algorithm", "peer_before.scxml", "PeerBefore"),
            ],
            "set<record:Peer, order:PeerBefore>[4]",
        ),
        &[
            ("peer.scxml", peer("peer")),
            ("peer_before.scxml", peer_before),
        ],
    );
    assert!(ok, "a record key is accepted:\n{out}");
    // The order is the import's one use: in put order nothing calls it.
    let (ok, out) = check(&ordered("set<uint16>[16]"), &comparison());
    assert!(
        !ok && out.contains("nothing calls `ProtocolBefore`"),
        "an import no order names is unused:\n{out}"
    );
}

/// docs/adr/0207, D2 and D7: each order that names no comparison of its key
/// is refused where the type is declared, as `validation/map-order-comparison`,
/// naming the type, the alias and what does not fit.
#[test]
fn an_order_that_names_no_comparison_of_its_key_is_refused_where_it_is_declared() {
    let refused = |document: &str, siblings: &[(&str, String)], part: &str| {
        let (ok, out) = check(document, siblings);
        assert!(!ok, "expected a refusal holding `{part}`:\n{out}");
        assert!(
            out.contains("\"code\":\"validation/map-order-comparison\"")
                && out.contains("is no comparison of its key")
                && out.contains(part),
            "expected validation/map-order-comparison holding `{part}`:\n{out}"
        );
    };
    // No import goes by the alias.
    refused(
        &statechart(&[], OFFERED),
        &[],
        "no algorithm the document imports goes by that alias",
    );
    // An import of another kind.
    let condition = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="condition" name="protocol_before" version="1.0">
  <datamodel>
    <data id="a" sce:type="uint16" sce:direction="in"/>
    <data id="b" sce:type="uint16" sce:direction="in"/>
    <data id="before" sce:type="bool" sce:direction="out" expr="a &lt; b"/>
  </datamodel>
</scxml>
"#;
    refused(
        &statechart(
            &[("condition", "protocol_before.scxml", "ProtocolBefore")],
            OFFERED,
        ),
        &[("protocol_before.scxml", condition.to_string())],
        "it is imported as a condition, not an algorithm",
    );
    // Each algorithm of another shape, by what does not fit.
    let ret_true = r#"<sce:return expr="true"/>"#;
    let shapes: [(&[&str], &str, bool, String, &str); 6] = [
        (
            &["uint16", "uint16"],
            "bool",
            true,
            ret_true.to_string(),
            "it declares may-fail",
        ),
        (
            &["uint16", "uint16", "uint16"],
            "bool",
            false,
            ret_true.to_string(),
            "it takes 3 parameters, and a comparison takes two keys",
        ),
        (
            &["uint16", "uint16"],
            "uint8",
            false,
            r#"<sce:return expr="1"/>"#.to_string(),
            "it answers no bool",
        ),
        (
            &["uint32", "uint16"],
            "bool",
            false,
            ret_true.to_string(),
            "its parameter 1 takes no `uint16`",
        ),
        // A list a statechart lends: a slot of its value signature that is no key.
        (
            &["list<uint16>", "uint16"],
            "bool",
            false,
            r#"<sce:var name="before" type="bool" init="false"/>
    <sce:foreach item="x" in="a">
      <sce:if cond="x &lt; b">
        <sce:assign target="before" expr="true"/>
      </sce:if>
    </sce:foreach>
    <sce:return expr="before"/>"#
                .to_string(),
            "its parameter 1 takes no `uint16`",
        ),
        // A list returned without may-fail: no statechart calls it.
        (
            &["uint16", "uint16"],
            "list<uint8>[4]",
            false,
            r#"<sce:var name="out" type="list&lt;uint8&gt;[4]"/>
    <sce:return expr="out"/>"#
                .to_string(),
            "no statechart calls it",
        ),
    ];
    for (params, ret, may_fail, body, part) in shapes {
        let comparison = algorithm("protocol_before", &[], params, ret, may_fail, &body);
        refused(
            &ordered(OFFERED),
            &[("protocol_before.scxml", comparison)],
            part,
        );
    }
    // A text key whose comparison's parameters hold fewer bytes than it.
    let text_before = algorithm(
        "text_before",
        &[],
        &["string[4]", "string[4]"],
        "bool",
        false,
        ret_true,
    );
    refused(
        &statechart(
            &[("algorithm", "text_before.scxml", "TextBefore")],
            "set<string[8], order:TextBefore>[4]",
        ),
        &[("text_before.scxml", text_before)],
        "its parameter 1 holds at most 4 bytes",
    );
    // The order of a set held at a key of a map is judged too, by its type.
    refused(
        &statechart(&[], "map<uint8, set<uint16, order:ProtocolBefore>[2]>[4]"),
        &[],
        "the order of `set<uint16, order:ProtocolBefore>[2]`",
    );
}

fn label() -> DocumentLabel<'static> {
    DocumentLabel {
        identifier: "probe",
        diagnostic_label: "probe.scxml",
    }
}

/// The wire code of the first record `refusal` reports.
fn code_of(refusal: &Located<ForgeError>) -> String {
    serde_json::to_value(refusal.error.to_diagnostics()[0].code)
        .expect("a code serialises")
        .as_str()
        .expect("a code is a string")
        .to_string()
}

/// docs/adr/0207, D6 and "Order of work", step 7: an ordered map in an
/// algorithm's parameter or local is refused by name, naming the step that
/// lands it, so no lowering walks it in the order each key was first put.
#[test]
fn an_ordered_map_in_an_algorithm_is_refused_by_name() {
    for (param, body) in [
        ("set<uint16, order:Before>", r#"<sce:return expr="true"/>"#),
        (
            "uint16",
            r#"<sce:var name="held" type="map&lt;uint16, bool, order:Before&gt;[4]"/>
    <sce:return expr="true"/>"#,
        ),
    ] {
        let document = algorithm("probe", &[], &[param], "bool", false, body);
        let refused = parse_forge(&document, label()).expect_err(param);
        assert_eq!(code_of(&refused), "generate/unsupported-feature", "{param}");
        let sentence = refused.to_string();
        assert!(
            sentence.contains("order:Before")
                && sentence.contains("walked in the order of the comparison its type names")
                && sentence.contains("(docs/adr/0207, Order of work, step 7)"),
            "{param}: {sentence}"
        );
    }
}

/// docs/adr/0207, D8: the accepted statechart is generated by each lane
/// whose row of the table of what a lowering holds walks a map in its order
/// (`ComposedLowering::map_orders`), and refused by every other, by name: a
/// lane that holds a map refuses its order, naming this record, and one that
/// holds none refuses the map (docs/adr/0108, D10).
#[test]
fn every_lane_walks_an_ordered_map_or_refuses_it_by_name() {
    let siblings = [("protocol_before.scxml", protocol_before())];
    let (_dir, path) = written(&ordered(OFFERED), &siblings);
    for &language in Language::ALL {
        let lowering = ComposedLowering::of(language);
        let lane = language.canonical_name();
        let out_dir = tempfile::tempdir().expect("an output directory");
        let out_dir = out_dir.path().to_str().expect("a utf-8 path").to_string();
        let mut args = vec!["generate", "-l", lane, "-o", out_dir.as_str()];
        if language == Language::Go {
            args.extend(["--go-module-prefix", "example.test/generated"]);
        }
        let (ok, out) = run(&args, &path);
        if lowering.map_orders {
            assert!(ok, "{lane} walks a map in its order:\n{out}");
            continue;
        }
        assert!(!ok, "{lane} generates no ordered map yet:\n{out}");
        assert!(
            out.contains("\"code\":\"generate/unsupported-feature\"")
                && out.contains("order:ProtocolBefore"),
            "{lane}:\n{out}"
        );
        let record = if lowering.maps {
            "(docs/adr/0207, D8)"
        } else {
            "(docs/adr/0108, D10)"
        };
        assert!(out.contains(record), "{lane} names {record}:\n{out}");
    }
}

/// The machine of `scenarios/static_map_key_order.json`, a map walked highest
/// id first and a set walked lowest protocol first.
fn key_order_fixture() -> PathBuf {
    repo_root().join("sce-build/tests/fixtures/static_datamodel/static_map_key_order.scxml")
}

/// docs/adr/0207, D4, D5 and "Order of work", step 3: the Interpreter's
/// lowering holds an ordered map (its row of the table says so), installs the
/// comparison each order names beside the library though no expression calls
/// it, and hands a put the function it is installed as, in the descriptor the
/// library reads the map by; a remove, which calls no comparison, is handed
/// none.
#[test]
fn the_interpreter_hands_a_put_the_comparison_its_map_is_walked_in() {
    assert!(ComposedLowering::ECMASCRIPT.map_orders);
    let fixture = key_order_fixture();
    let lowered = sce_build::forge::static_js::lower_file(
        fixture.to_str().expect("a utf-8 path"),
        Vec::new(),
    )
    .unwrap_or_else(|refusal| panic!("static_map_key_order does not lower: {refusal}"));
    for installed in [
        "SceStatic.algorithms.id_after = function",
        "SceStatic.algorithms.protocol_before = function",
    ] {
        assert!(
            lowered.contains(installed),
            "the comparison is installed beside the library: no `{installed}`"
        );
    }
    for put in [
        "SceStatic.mapPut(ranked, {key: &apos;integer&apos;, order: SceStatic.algorithms.id_after}, 4, ",
        "SceStatic.mapPut(offered, {key: &apos;integer&apos;, set: true, order: \
         SceStatic.algorithms.protocol_before}, 3, 7)",
    ] {
        assert!(
            lowered.contains(put),
            "a put names the function of its comparison: no `{put}` in\n{lowered}"
        );
    }
    for remove in [
        "SceStatic.mapRemove(ranked, {key: &apos;integer&apos;}, 5)",
        "SceStatic.mapRemove(offered, {key: &apos;integer&apos;, set: true}, 2)",
    ] {
        assert!(
            lowered.contains(remove),
            "a remove names no comparison: no `{remove}` in\n{lowered}"
        );
    }
    // The ordered set of the probe lowers too, its comparison installed by
    // the alias its order names it by.
    let siblings = [("protocol_before.scxml", protocol_before())];
    let (_dir, path) = written(&ordered(OFFERED), &siblings);
    let probe =
        sce_build::forge::static_js::lower_file(path.to_str().expect("a utf-8 path"), Vec::new())
            .unwrap_or_else(|refusal| panic!("the probe does not lower: {refusal}"));
    assert!(
        probe.contains("datamodel=\"ecmascript\""),
        "the lowered document is the Interpreter's own: {probe}"
    );
}

/// `sce-codegen generate -l <lane>` of `path` into a scratch directory,
/// with every document it imports where `with_imports` holds: whether it
/// passed, what it printed, and the text of each file `<stem><suffix>` of
/// `suffixes`, empty where none was written.
fn generated(
    lane: &str,
    path: &Path,
    with_imports: bool,
    suffixes: &[&str],
) -> (bool, String, Vec<String>) {
    let out_dir = tempfile::tempdir().expect("an output directory");
    let out = out_dir.path().to_str().expect("a utf-8 path").to_string();
    let mut args = vec!["generate", "-l", lane, "-o", out.as_str()];
    if with_imports {
        args.push("--with-imports");
    }
    let (ok, printed) = run(&args, path);
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .expect("a document has a name");
    let files = suffixes
        .iter()
        .map(|suffix| {
            std::fs::read_to_string(out_dir.path().join(format!("{stem}{suffix}")))
                .unwrap_or_default()
        })
        .collect();
    (ok, printed, files)
}

/// [`generated`] for Rust: the text of the machine's file, `<stem>_sm.rs`.
fn rust_machine(path: &Path, with_imports: bool) -> (bool, String, String) {
    let (ok, printed, mut files) = generated("rust", path, with_imports, &["_sm.rs"]);
    (ok, printed, files.remove(0))
}

/// [`generated`] for C11: the text of the machine's header, `<stem>_sm.h`,
/// and of its saved unit's, `<stem>_saved.h`.
fn c11_machine(path: &Path, with_imports: bool) -> (bool, String, String, String) {
    let (ok, printed, mut files) = generated("c11", path, with_imports, &["_sm.h", "_saved.h"]);
    let saved = files.remove(1);
    (ok, printed, files.remove(0), saved)
}

/// docs/adr/0207, D1, D5 and "Order of work", step 4: the Rust machine holds
/// a map whose type names its order in the runtime's map of that order, a
/// unit type of the machine's file named after the storage, declared once and
/// made the order of the map's keys by a comparison that calls the generated
/// algorithm with the two keys as its parameters take them: a number by
/// value, a text as the `&str` it lends, and a record as a copy in the type
/// its unit declares, which the map holds it in.
#[test]
fn the_rust_machine_holds_an_ordered_map_in_a_map_of_its_order() {
    assert!(ComposedLowering::of(Language::Rust).map_orders);
    let (ok, printed, machine) = rust_machine(&key_order_fixture(), true);
    assert!(ok, "static_map_key_order is generated for Rust:\n{printed}");
    for part in [
        "pub struct StaticMapKeyOrderIdAfterOrder;",
        "impl ::sce_rust_runtime::MapOrder<u32> for StaticMapKeyOrderIdAfterOrder {",
        "fn before(a: &u32, b: &u32) -> bool {",
        "id_after::id_after(*a, *b)",
        "::sce_rust_runtime::BoundedMap<u32, i32, 4, SceStorage, StaticMapKeyOrderIdAfterOrder>",
        "pub struct StaticMapKeyOrderProtocolBeforeOrder;",
        "impl ::sce_rust_runtime::MapOrder<u16> for StaticMapKeyOrderProtocolBeforeOrder {",
        "protocol_before::protocol_before(*a, *b)",
        "::sce_rust_runtime::BoundedSet<u16, 3, SceStorage, StaticMapKeyOrderProtocolBeforeOrder>",
    ] {
        assert!(
            machine.contains(part),
            "the machine names its order: no `{part}` in\n{machine}"
        );
    }
    for declared in [
        "pub struct StaticMapKeyOrderIdAfterOrder;",
        "impl ::sce_rust_runtime::MapOrder<u32> for StaticMapKeyOrderIdAfterOrder {",
    ] {
        assert_eq!(
            machine.matches(declared).count(),
            1,
            "an order is declared once: `{declared}`"
        );
    }
    // A map of the put order names none: the runtime's default.
    let unordered = statechart(&[], "map<uint8, set<uint16>[2]>[4]");
    let (_dir, path) = written(&unordered, &[]);
    let (ok, printed, machine) = rust_machine(&path, false);
    assert!(ok, "a map of the put order is generated:\n{printed}");
    assert!(
        machine.contains("::sce_rust_runtime::BoundedSet<u16, 2, SceStorage>")
            && !machine.contains("MapOrder"),
        "a map of the put order names no order:\n{machine}"
    );
    // An ordered set held at a key of a map of the put order.
    let siblings = [("protocol_before.scxml", protocol_before())];
    let nested = ordered("map<uint8, set<uint16, order:ProtocolBefore>[2]>[4]");
    let (_dir, path) = written(&nested, &siblings);
    let (ok, printed, machine) = rust_machine(&path, false);
    assert!(ok, "an ordered set held at a key is generated:\n{printed}");
    assert!(
        machine.contains(
            "::sce_rust_runtime::BoundedSet<u16, 2, SceStorage, ProbeProtocolBeforeOrder>"
        ) && machine
            .contains("impl ::sce_rust_runtime::MapOrder<u16> for ProbeProtocolBeforeOrder {"),
        "the set held at a key names its order:\n{machine}"
    );
    // A text key is handed to the comparison as the text it lends.
    let text_before = algorithm(
        "text_before",
        &[],
        &["string[8]", "string[8]"],
        "bool",
        false,
        r#"<sce:return expr="true"/>"#,
    );
    let (_dir, path) = written(
        &statechart(
            &[("algorithm", "text_before.scxml", "TextBefore")],
            "set<string[8], order:TextBefore>[4]",
        ),
        &[("text_before.scxml", text_before)],
    );
    let (ok, printed, machine) = rust_machine(&path, false);
    assert!(ok, "a set ordered by its text key is generated:\n{printed}");
    assert!(
        machine.contains("text_before::text_before(a.as_str(), b.as_str())"),
        "a text key is lent as `&str`:\n{machine}"
    );
    // A record key is handed over as a copy, in the type its unit declares.
    let peer_before = algorithm(
        "peer_before",
        &[("Peer", "peer.scxml")],
        &["record:Peer", "record:Peer"],
        "bool",
        false,
        r#"<sce:return expr="a.low &lt; b.low"/>"#,
    );
    let (_dir, path) = written(
        &statechart(
            &[
                ("event-schema", "peer.scxml", "Peer"),
                ("algorithm", "peer_before.scxml", "PeerBefore"),
            ],
            "set<record:Peer, order:PeerBefore>[4]",
        ),
        &[
            ("peer.scxml", peer("peer")),
            ("peer_before.scxml", peer_before),
        ],
    );
    let (ok, printed, machine) = rust_machine(&path, false);
    assert!(
        ok,
        "a set ordered by its record key is generated:\n{printed}"
    );
    assert!(
        machine.contains(
            "peer_before::peer_before(::core::clone::Clone::clone(a), \
             ::core::clone::Clone::clone(b))"
        ) && machine.contains("pub struct ProbePeerBeforeOrder;"),
        "a record key is handed over as a copy:\n{machine}"
    );
}

/// docs/adr/0207, D4 and D8, with docs/adr/0108, D8: a comparison that builds
/// a map of its own takes the seed of that map from its caller, and a map
/// calls its comparison with two keys alone, where it puts an absent key. The
/// checker accepts such an order and the Interpreter, whose maps take no
/// seed, lowers it; the Rust machine refuses it by name, naming the alias,
/// the seed and this record, before anything of it is written.
#[test]
fn rust_refuses_by_name_an_order_whose_comparison_takes_its_callers_seed() {
    let seen_before = algorithm(
        "seen_before",
        &[],
        &["uint16", "uint16"],
        "bool",
        false,
        r#"<sce:var name="seen" type="set&lt;uint16&gt;[2]"/>
    <sce:return expr="len(seen) == 0 &amp;&amp; a &lt; b"/>"#,
    );
    let document = statechart(
        &[("algorithm", "seen_before.scxml", "SeenBefore")],
        "set<uint16, order:SeenBefore>[4]",
    );
    let siblings = [("seen_before.scxml", seen_before)];
    let (ok, out) = check(&document, &siblings);
    assert!(ok, "the checker accepts the order:\n{out}");
    let (_dir, path) = written(&document, &siblings);
    let lowered =
        sce_build::forge::static_js::lower_file(path.to_str().expect("a utf-8 path"), Vec::new())
            .unwrap_or_else(|refusal| panic!("the Interpreter lowers it: {refusal}"));
    assert!(
        lowered.contains("SceStatic.algorithms.seen_before = function"),
        "the Interpreter installs the comparison:\n{lowered}"
    );
    let (ok, printed, machine) = rust_machine(&path, false);
    assert!(!ok, "Rust generates no such machine:\n{printed}");
    assert!(machine.is_empty(), "nothing of it is written:\n{machine}");
    assert!(
        printed.contains("\"code\":\"generate/unsupported-feature\"")
            && printed.contains("SeenBefore")
            && printed.contains("builds a map of its own under the seed its caller hands it")
            && printed.contains("has no Rust lowering as a comparison")
            && printed.contains("(docs/adr/0207, D8)"),
        "the refusal names the comparison and why:\n{printed}"
    );
}

/// docs/adr/0207, D1, D4, D5 and "Order of work", step 5: the C11 machine
/// holds a map whose type names its order in a type named by the comparison,
/// which `sce/forge/map.h` declares by the macro that takes one, handed a
/// function of the machine's header that calls the generated algorithm with
/// the two keys as its parameters take them: a number by value, a text as its
/// buffer's bytes, and a record by value in the type its unit declares, which
/// the map holds it in. The header includes the comparison's own before the
/// function that calls it, and a restore puts each entry, so the map it
/// keeps is in its order whatever order the saved state wrote.
#[test]
fn the_c11_machine_holds_an_ordered_map_in_a_type_of_its_order() {
    assert!(ComposedLowering::of(Language::C11).map_orders);
    let (ok, printed, header, saved) = c11_machine(&key_order_fixture(), true);
    assert!(ok, "static_map_key_order is generated for C11:\n{printed}");
    let ranked = "sce_static_map_uint32_int32_4_by_id_after";
    let offered = "sce_static_set_uint16_3_by_protocol_before";
    let id_before =
        "static inline bool sce_static_order_id_after_uint32(const void *a, const void *b) {";
    for part in [
        id_before.to_string(),
        "return id_after(*(const uint32_t *)a, *(const uint32_t *)b);".to_string(),
        format!(
            "SCE_MAP_ORDERED_DECLARE({ranked}, uint32_t, int32_t, 4u, {ranked}_key_feed, \
             sce_static_order_id_after_uint32)"
        ),
        "return protocol_before(*(const uint16_t *)a, *(const uint16_t *)b);".to_string(),
        format!(
            "SCE_SET_ORDERED_DECLARE({offered}, uint16_t, 3u, {offered}_key_feed, \
             sce_static_order_protocol_before_uint16)"
        ),
        format!("{ranked}_t"),
        format!("{offered}_t"),
    ] {
        assert!(
            header.contains(&part),
            "the machine's header names its order: no `{part}` in\n{header}"
        );
    }
    assert_eq!(
        header.matches(id_before).count(),
        1,
        "the function an order is called by is declared once"
    );
    // The comparison's unit is included where the types that call it are.
    for (include, called) in [
        ("#include \"id_after.h\"", id_before),
        (
            "#include \"protocol_before.h\"",
            "static inline bool sce_static_order_protocol_before_uint16(",
        ),
    ] {
        let included = header
            .find(include)
            .unwrap_or_else(|| panic!("the header includes the comparison: no `{include}`"));
        let calls = header.find(called).expect("the function that calls it");
        assert!(
            included < calls,
            "`{include}` comes before the function that calls the comparison"
        );
    }
    // A restore puts each entry (D4): the saved form of the type reads into a
    // put of the type's own, which places the key by the comparison.
    assert!(
        saved.contains(&format!("{ranked}_t_saved_read("))
            && saved.contains(&format!("{ranked}_put(into, key, value)"))
            && saved.contains(&format!("{offered}_put(into, key)")),
        "a restore puts each entry:\n{saved}"
    );
    // A map of the put order names no comparison.
    let unordered = statechart(&[], "map<uint8, set<uint16>[2]>[4]");
    let (_dir, path) = written(&unordered, &[]);
    let (ok, printed, header, _) = c11_machine(&path, false);
    assert!(ok, "a map of the put order is generated:\n{printed}");
    assert!(
        header.contains("SCE_SET_DECLARE(sce_static_set_uint16_2, uint16_t, 2u, ")
            && !header.contains("ORDERED_DECLARE")
            && !header.contains("sce_static_order_"),
        "a map of the put order names no order:\n{header}"
    );
    // An ordered set held at a key of a map of the put order: the set's type
    // names its order, and the map's, which names the set's, takes none.
    let siblings = [("protocol_before.scxml", protocol_before())];
    let nested = ordered("map<uint8, set<uint16, order:ProtocolBefore>[2]>[4]");
    let (_dir, path) = written(&nested, &siblings);
    let (ok, printed, header, _) = c11_machine(&path, false);
    assert!(ok, "an ordered set held at a key is generated:\n{printed}");
    let inner = "sce_static_set_uint16_2_by_protocol_before";
    assert!(
        header.contains(&format!(
            "SCE_SET_ORDERED_DECLARE({inner}, uint16_t, 2u, {inner}_key_feed, \
             sce_static_order_protocol_before_uint16)"
        )) && header.contains(&format!(
            "SCE_MAP_NESTED_DECLARE(sce_static_map_uint8_{inner}_4, uint8_t, {inner}, 4u, "
        )) && header.contains("#include \"protocol_before.h\""),
        "the set held at a key names its order:\n{header}"
    );
    // A text key is handed to the comparison as its buffer's bytes.
    let text_before = algorithm(
        "text_before",
        &[],
        &["string[8]", "string[8]"],
        "bool",
        false,
        r#"<sce:return expr="true"/>"#,
    );
    let (_dir, path) = written(
        &statechart(
            &[("algorithm", "text_before.scxml", "TextBefore")],
            "set<string[8], order:TextBefore>[4]",
        ),
        &[("text_before.scxml", text_before)],
    );
    let (ok, printed, header, _) = c11_machine(&path, false);
    assert!(ok, "a set ordered by its text key is generated:\n{printed}");
    assert!(
        header.contains(
            "return text_before(((const sce_static_string_8_t *)a)->data, ((const \
             sce_static_string_8_t *)b)->data);"
        ),
        "a text key is handed over as its bytes:\n{header}"
    );
    // A record key is handed over by value, in the type its unit declares.
    let peer_before = algorithm(
        "peer_before",
        &[("Peer", "peer.scxml")],
        &["record:Peer", "record:Peer"],
        "bool",
        false,
        r#"<sce:return expr="a.low &lt; b.low"/>"#,
    );
    let (_dir, path) = written(
        &statechart(
            &[
                ("event-schema", "peer.scxml", "Peer"),
                ("algorithm", "peer_before.scxml", "PeerBefore"),
            ],
            "set<record:Peer, order:PeerBefore>[4]",
        ),
        &[
            ("peer.scxml", peer("peer")),
            ("peer_before.scxml", peer_before),
        ],
    );
    let (ok, printed, header, _) = c11_machine(&path, false);
    assert!(
        ok,
        "a set ordered by its record key is generated:\n{printed}"
    );
    assert!(
        header
            .contains("return peer_before(*(const PeerPayload_t *)a, *(const PeerPayload_t *)b);")
            && header
                .contains("SCE_SET_ORDERED_DECLARE(sce_static_set_PeerPayload_4_by_peer_before, "),
        "a record key is handed over by value:\n{header}"
    );
}

/// docs/adr/0207, D4 and D8, with docs/adr/0108, D8, on C11: a comparison
/// that builds a map of its own takes the seed of that map from its caller,
/// which a map has none to hand where it puts a key, so the C11 machine
/// refuses it by name as the Rust one does, before anything of it is
/// written.
#[test]
fn c11_refuses_by_name_an_order_whose_comparison_takes_its_callers_seed() {
    let seen_before = algorithm(
        "seen_before",
        &[],
        &["uint16", "uint16"],
        "bool",
        false,
        r#"<sce:var name="seen" type="set&lt;uint16&gt;[2]"/>
    <sce:return expr="len(seen) == 0 &amp;&amp; a &lt; b"/>"#,
    );
    let document = statechart(
        &[("algorithm", "seen_before.scxml", "SeenBefore")],
        "set<uint16, order:SeenBefore>[4]",
    );
    let (_dir, path) = written(&document, &[("seen_before.scxml", seen_before)]);
    let (ok, printed, header, _) = c11_machine(&path, false);
    assert!(!ok, "C11 generates no such machine:\n{printed}");
    assert!(header.is_empty(), "nothing of it is written:\n{header}");
    assert!(
        printed.contains("\"code\":\"generate/unsupported-feature\"")
            && printed.contains("SeenBefore")
            && printed.contains("builds a map of its own under the seed its caller hands it")
            && printed.contains("has no C11 lowering as a comparison")
            && printed.contains("(docs/adr/0207, D8)"),
        "the refusal names the comparison and why:\n{printed}"
    );
}
