// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// `datamodel="sce-static"` lowered to the ecmascript document the Interpreter
// runs (docs/SCE_ACCEPTED_SUBSET.md §2.15) — every statechart the shared
// fixture directory holds, through the same entry `sce-codegen lower` uses.
//
// What is held here is the lowering's own contract, with no engine to run it:
// a document is either lowered to something the Interpreter can read, or
// refused with `generate/unsupported-feature` naming the construct, or with
// `codegen/standard-host-type-not-served` naming a standard host type the
// Interpreter's host does not serve, or with `codegen/text-codec-not-served`
// naming a print or a lift by a codec the Interpreter's runtime holds no
// printer or reader for — never passed through half lowered. Whether the lowered document then BEHAVES as
// the generated backends do is the C++ suite's question
// (`tests/integration/AStaticDatamodelRunsLoweredUnderTheInterpreterTest.cpp`,
// which replays the scenarios the AOT backends replay).
//
// Nothing is listed: the fixtures are found by what they declare, so a new
// one is judged the day it is added.

use std::path::{Path, PathBuf};

use sce_build::forge::static_js::{
    lower_documents, lower_file, lower_file_set, lower_source, LoweredDocument,
};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/static_datamodel")
}

/// Every statechart under the fixture directory that declares
/// `datamodel="sce-static"`, sorted so a failure names the same one each run.
fn static_statecharts() -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(fixtures())
        .expect("the fixture directory")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "scxml"))
        .filter(|path| {
            std::fs::read_to_string(path)
                .expect("a readable fixture")
                .contains(r#"datamodel="sce-static""#)
        })
        .collect();
    found.sort();
    found
}

fn scxml_element<'a, 'input>(
    node: roxmltree::Node<'a, 'input>,
    name: &str,
) -> Option<roxmltree::Node<'a, 'input>> {
    node.children().find(|n| {
        n.is_element()
            && n.tag_name().name() == name
            && n.tag_name().namespace() == Some("http://www.w3.org/2005/07/scxml")
    })
}

#[test]
fn every_fixture_is_lowered_or_refused_by_name() {
    let mut lowered = Vec::new();
    let mut refused = Vec::new();
    let mut unserved = Vec::new();
    let mut unprinted = Vec::new();
    let mut untyped = Vec::new();
    for path in static_statecharts() {
        let name = path.file_stem().unwrap().to_string_lossy().into_owned();
        // The set, not the document: a hybrid `<invoke>` starts a document of
        // its own, which is lowered beside the one that invokes it.
        match lower_file_set(path.to_str().unwrap(), Vec::new()) {
            Ok(documents) => {
                for LoweredDocument { file_name, text } in &documents {
                    let name = format!("{name} ({file_name})");
                    let document = text;
                    let parsed = roxmltree::Document::parse(document)
                        .unwrap_or_else(|e| panic!("{name}: the lowered document is not XML: {e}"));
                    let root = parsed.root_element();
                    assert_eq!(
                        root.attribute("datamodel"),
                        Some("ecmascript"),
                        "{name}: the Interpreter runs an ecmascript document"
                    );
                    // The library is installed before anything that reads it,
                    // and only when something does.
                    let calls_the_library = document.contains("$SceStatic.");
                    let first_data = scxml_element(root, "datamodel")
                        .and_then(|datamodel| scxml_element(datamodel, "data"));
                    if calls_the_library {
                        assert_eq!(
                            first_data.and_then(|d| d.attribute("id")),
                            Some("SceStaticInstalled"),
                            "{name}: the library is the document's first <data>"
                        );
                    }
                    // A lowered document is an ecmascript one, and lowering
                    // that again changes nothing.
                    assert_eq!(
                        &lower_source(document, &name).expect("lowers again"),
                        document,
                        "{name}: lowering is idempotent"
                    );
                }
                lowered.push(name);
            }
            Err(refusal) => {
                let text = format!("{refusal:?}");
                // A machine that runs a standard host type the Interpreter's
                // host does not serve is refused as a backend that does not
                // serve it refuses it (docs/adr/0107, D8), and is no construct
                // the lowering lacks.
                if text.contains("CodegenStandardHostTypeNotServed") {
                    unserved.push(name);
                    continue;
                }
                // A machine that prints a value as the JSON text of its schema, or
                // lifts a text by the grammar of a text codec, is refused as every
                // lane whose runtime holds no printer or reader refuses it
                // (docs/adr/0185, D8; docs/adr/0163, D12), and is no construct the
                // lowering lacks.
                if text.contains("CodegenTextCodecNotServed") {
                    unprinted.push(name);
                    continue;
                }
                assert!(
                    text.contains("UnsupportedFeature"),
                    "{name}: a document it cannot lower is refused as an unsupported feature, \
                     not by another error: {text}"
                );
                // A machine that holds a JSON object of a shape no schema declares
                // is refused by the type, which a lane whose event data is a value
                // of a script engine cannot hold (docs/adr/0163, "Amendment
                // (2026-12-25)", A5), and is no construct the lowering lacks.
                if text.contains("the ecmascript lowering does not serve one") {
                    untyped.push(name);
                    continue;
                }
                refused.push((name, text));
            }
        }
    }
    // Floor: a scan that found nothing to lower would pass. What is lowered
    // today — scalars, checked integers, the typed payload, lists, records,
    // calls of scalar algorithms, a `<send>`'s `<param>`s, a `<final>`'s
    // `<donedata>`, a child session written inline, a hybrid `<invoke>`
    // with the candidates it may start, and an invocation a host runs — is at
    // least these forty-one machines, and the floor rises as the lowering grows.
    assert!(
        lowered.len() >= 41,
        "lowered {lowered:?}, refused {:?}",
        refused.iter().map(|(n, _)| n).collect::<Vec<_>>()
    );
    // The pairs of a `<send>` and of a `<donedata>` are expressions the walk
    // lowers, in the attribute each is written in, and the Interpreter's own
    // elements read them once when they run: so the fixtures that send
    // themselves their `<param>`s or hand their done event its pairs lower, an
    // enum value among them as the name its enum declares, one that carries on
    // what the event it is on carried, and one that names the variables it sends
    // in a `namelist` or names a record in a `<content expr>`, a `<send>`'s or a
    // `<donedata>`'s, or computes its delay in a `delayexpr` or the name of its
    // event in an `eventexpr`, or the id of the send a `<cancel>` removes in a
    // `sendidexpr`, or the variable a `<send>`'s generated id is written to in
    // an `idlocation`, which the Interpreter reads itself, or the route a
    // `targetexpr` computes among the `sce:targets` the document declares, which
    // the lowering holds the value to, or the processor a `typeexpr` computes
    // among its `sce:types`, held to the same way; a child that declares `<sce:action>`s,
    // inline or as a candidate of a hybrid `<invoke>`, which the engine gives the
    // host its parent's host answers; and children that send to Mesh peers, inline
    // and as a candidate with a child of its own, which the engine gives the router
    // its parent's factory answers (SCE_MESH.md, Child Sessions in Mesh).
    for name in [
        "static_child_mesh",
        "static_send_params",
        "static_send_namelist",
        "static_send_content",
        "static_composed_content",
        "static_composed_relay",
        "static_send_delay",
        "static_send_event",
        "static_send_target",
        "static_send_type",
        "static_send_idlocation",
        "static_child_host",
        "static_child_host_hybrid",
        "static_cancel_expr",
        "static_wire_enum",
        // ... and the conversions between a value of an enum and the number its
        // variant declares, which read the library's table (docs/adr/0047).
        "static_enum_number",
        "static_payload_relay",
        "static_donedata",
        "static_donedata_content",
        "static_donedata_record",
        "static_invoke",
        "static_invoke_params",
        "static_invoke_string",
        "static_invoke_optional",
        "static_invoke_hybrid",
        "static_invoke_hybrid_saved",
        // ... and a child named by `src`, here the standard shared record list
        // (`sce:std/shared/record_list.scxml`), lowered from the library and
        // written beside its parent.
        "record_list_parent",
        // ... and a sibling document named by `src` under four ids of one
        // state, lowered once and written beside its parent.
        "static_invoke_channels",
        // ... and a map and a set, held as the array of their entries
        // (docs/adr/0108, "Order of work", step 4).
        "static_map",
        "static_map_full",
        "static_map_record",
        "static_map_composite_key",
        "static_set",
        "static_map_order",
        // ... and a table lent to an algorithm that writes it in place, by a
        // `<sce:call>` whose answer the machine takes (docs/adr/0108, "Order of
        // work", step 7).
        "static_map_take",
        // ... and the map an algorithm returns, taken whole by an `<assign>`
        // (D5).
        "static_map_returned",
        // ... and a map whose value is a map, a list or a record that holds a
        // list, each written through its place, the path to it copied (D12).
        "static_map_nested",
        "static_map_list",
        "static_map_record_list",
        // ... and a list whose element is a record that holds a list, each
        // record appended a copy the list holds (D13 item 1).
        "static_record_list_rows",
        // ... and a map whose value is a record that holds a map, the inner
        // map written through its place (D13 item 2).
        "static_map_record_map",
        // ... and a map and a set walked in the order of the comparison their
        // types name, a put of an absent key placed by the library's binary
        // search under the comparison's function (docs/adr/0207, "Order of
        // work", step 3).
        "static_map_key_order",
        // ... and such a map lent to an algorithm that writes it in place,
        // returned by one in another order and built by one for itself, each
        // put handed the function of the comparison the algorithm's own
        // import names (docs/adr/0207, D6).
        "static_map_key_order_lent",
        // ... and a list of texts, an array of strings each held to its
        // element's bound (docs/adr/0086, section 7.3), alone and beside the
        // table a router keeps by key expression and by peer.
        "static_list_text",
        "linkstate_interest",
        // ... and a record's field that takes a list or a map whole, from a call
        // of an algorithm and from a variable, the call lent a list of texts
        // (docs/adr/0223, D1 and D6).
        "static_whole_field",
        "static_code_bits",
        // ... and a regular expression supplied at run time, held by a
        // variable, made of a text and handed to an algorithm
        // (docs/adr/0149, D3).
        "static_regexp",
        // ... and a list of a payload that may be absent, measured, indexed and
        // walked where a test proves it present (docs/adr/0055, section 3;
        // docs/adr/0086, section 6).
        "static_optional_list_payload",
    ] {
        assert!(
            lowered.iter().any(|lowered_name| lowered_name == name),
            "{name} is lowered for the Interpreter: lowered {lowered:?}"
        );
    }
    // An invocation a host runs is served by the invoker the host registered on the
    // machine (docs/adr/0084, D4 and D7), so the four machines of the standard host
    // features lower: their requests are lowered as a `<send>`'s pairs are, and the
    // element is the author's.
    for name in [
        "static_host_clock",
        "static_host_http",
        "static_host_kv",
        "static_host_notify",
    ] {
        assert!(
            lowered.iter().any(|lowered_name| lowered_name == name),
            "{name} is lowered for the Interpreter: lowered {lowered:?}"
        );
    }
    // A host operation is performed by the host installed on the machine
    // (`INativeActionHost`), so `static_host_call` lowers: its arguments are
    // expressions, lowered as any are. So does the tree whose parent calls its
    // host inside a transition while its inline child runs a host invocation
    // (docs/adr/0084, D2 as amended at step 10), which the Interpreter's inbox
    // test runs from the document `sce-codegen lower` makes of it.
    for name in ["static_host_call", "static_invoke_ending_order"] {
        assert!(
            lowered.iter().any(|lowered_name| lowered_name == name),
            "{name} is lowered for the Interpreter: lowered {lowered:?}"
        );
    }
    // An action states its effect, and the Interpreter reads `effect` and
    // `released-by` as the generated engines do (docs/adr/0038), so the machine
    // that states a duty with its release lowers too: the two attributes travel
    // in the document as the author wrote them.
    assert!(
        lowered.iter().any(|name| name == "static_host_duty"),
        "static_host_duty is lowered for the Interpreter: lowered {lowered:?}"
    );
    let duty = lowered_fixture("static_host_duty");
    assert!(
        duty.contains(
            r#"<sce:action name="start_keepalive" effect="duty" released-by="stop_keepalive"/>"#
        ),
        "the effect and the release are carried as written: {duty}"
    );
    // Signing and sealing are served on the generated Rust and C++ lanes and not
    // on the Interpreter's (docs/adr/0107, D7 and D8), and passwords and the
    // import of a key on the generated Rust lane alone (docs/adr/0183, D1;
    // docs/adr/0193, D7), so their machines are the ones refused as a type the
    // lane does not serve.
    assert_eq!(
        unserved,
        [
            "static_child_exchange",
            "static_host_cose",
            "static_host_exchange",
            "static_host_password",
            "static_host_totp"
        ],
        "the machines refused a standard host type the Interpreter does not serve"
    );
    // A print and a lift by the grammar of a text codec are served on Rust alone
    // (docs/adr/0185, D8; docs/adr/0163, D12), so the machine that lifts a
    // version by its grammar and the machine that prints are the ones refused as
    // a text codec the Interpreter does not serve.
    assert_eq!(
        unprinted,
        ["static_lift_version", "static_print"],
        "the machines refused a text codec the Interpreter holds no reader or printer for"
    );
    // A JSON object of no schema is held on Rust alone, in a variable, in a
    // record and in a case of a union (docs/adr/0163, "Amendment (2026-12-25)",
    // A5), so the two machines that hold one are the ones refused by its type.
    assert_eq!(
        untyped,
        ["static_json_object", "static_json_object_union"],
        "the machines refused a JSON object of no schema"
    );
    // What is refused says which construct, so an author knows what to change.
    for (name, text) in &refused {
        assert!(
            text.contains("has no ecmascript lowering"),
            "{name}: the refusal names the construct: {text}"
        );
    }
}

fn lowered_fixture(machine: &str) -> String {
    let path = fixtures().join(format!("{machine}.scxml"));
    lower_file(path.to_str().unwrap(), Vec::new())
        .unwrap_or_else(|e| panic!("{machine} does not lower: {e:?}"))
}

/// A record is declared by one `<data>` built whole from its fields, read as
/// the author wrote it, and written a field at a time as an `<assign>` of the
/// whole record — through the library, which returns the record changed in that
/// field and leaves the one it was given alone.
#[test]
fn a_record_is_built_whole_and_written_a_field_at_a_time() {
    let out = lowered_fixture("static_record_fields");
    let document = roxmltree::Document::parse(&out).expect("well-formed");
    // The attributes as a reader decodes them, which is what the script engine
    // is handed: `'` is written `&apos;` in the text of the document.
    let attribute = |name: &str| -> Vec<(String, String)> {
        document
            .descendants()
            .filter(|n| n.is_element())
            .filter_map(|n| {
                n.attribute(name)
                    .map(|v| (n.tag_name().name().to_string(), v.to_string()))
            })
            .collect()
    };
    let expr = attribute("expr");
    let has = |element: &str, value: &str| expr.contains(&(element.to_string(), value.to_string()));
    assert!(
        has("data", "({'year': 2026, 'month': 9, 'dayOfMonth': 24})"),
        "the record is built whole from its fields: {expr:?}"
    );
    assert!(
        has(
            "assign",
            "$SceStatic.set(shown, 'dayOfMonth', $SceStatic.U8.add(shown.dayOfMonth, 1))"
        ),
        "a field written from the record's own value: {expr:?}"
    );
    assert!(
        has(
            "assign",
            "$SceStatic.set(shown, 'year', $SceStatic.field(_event.data, 'year', 'uint16'))"
        ),
        "a field replaced from the typed payload: {expr:?}"
    );
    assert!(
        attribute("cond").contains(&(
            "transition".to_string(),
            "shown.dayOfMonth < 28".to_string()
        )),
        "a read of a field, in a guard that cannot fail, is the author's"
    );
    // The `<sce:set>`s are gone as elements — the header comment that names
    // them is the author's, and stays.
    assert!(
        !document
            .descendants()
            .any(|n| n.is_element() && n.tag_name().name() == "set"),
        "{out}"
    );
}

/// A payload's text and byte-string fields are read through the library's
/// `field` with the bound their schema declares, so a delivery past it is
/// refused wherever an expression reads the field, the top level included, and
/// not only where the value is written somewhere narrower (docs/adr/0086,
/// section 4.4). `static_record_string`'s `label` is `string[8]` and
/// `static_payload_bytes`'s `frame` is `bytes[8]`.
#[test]
fn a_payload_text_and_byte_string_are_read_held_to_their_bound() {
    for (machine, read) in [
        (
            "static_record_string",
            "$SceStatic.field(_event.data, 'label', {string: 8})",
        ),
        (
            "static_payload_bytes",
            "$SceStatic.field(_event.data, 'frame', {bytes: 8})",
        ),
    ] {
        let out = lowered_fixture(machine);
        let document = roxmltree::Document::parse(&out).expect("well-formed");
        let reads: Vec<&str> = document
            .descendants()
            .filter(|n| n.is_element())
            .flat_map(|n| [n.attribute("expr"), n.attribute("cond")])
            .flatten()
            .collect();
        assert!(
            reads.iter().any(|value| value.contains(read)),
            "{machine}: every read of the field holds its bound, `{read}`: {reads:?}"
        );
        let unbounded = read.split(", {").next().unwrap_or(read).to_string() + ", '";
        assert!(
            !reads.iter().any(|value| value.contains(&unbounded)),
            "{machine}: no read of the field is held to no bound: {reads:?}"
        );
    }
}

/// The Interpreter reads a delivery whole at its door, as every generated machine
/// lifts it when it takes the event (docs/adr/0086, sections 4.2 and 4.4): the
/// library is installed with the record of each event whose payload the document
/// reads, and the engine takes an `error.execution` in a refused delivery's place
/// before any transition is selected. No guard or content is rewritten for the
/// door: a refused delivery reaches none of them, so each stands as the lowering
/// wrote it. `static_payload_bytes` reads `framed.taken`, a `uint8` and a
/// `bytes[8]`.
#[test]
fn a_delivery_is_read_whole_at_the_interpreters_door() {
    let out = lowered_fixture("static_payload_bytes");
    let document = roxmltree::Document::parse(&out).expect("well-formed");
    let scxml = |n: &roxmltree::Node<'_, '_>, name: &str| {
        n.is_element()
            && n.tag_name().name() == name
            && n.tag_name().namespace() == Some("http://www.w3.org/2005/07/scxml")
    };
    let library = document
        .descendants()
        .find(|n| scxml(n, "data") && n.attribute("id") == Some("SceStaticInstalled"))
        .and_then(|n| n.attribute("expr"))
        .expect("the library is installed");
    assert!(
        library.contains(
            "$SceStatic.door(\"framed.taken\", {record: {'sensor': 'uint8', 'frame': {bytes: 8}}});"
        ),
        "the door of the event is installed with its record: {library}"
    );
    let transitions: Vec<roxmltree::Node<'_, '_>> = document
        .descendants()
        .filter(|n| scxml(n, "transition") && n.attribute("event") == Some("framed.taken"))
        .collect();
    assert!(
        !transitions.is_empty(),
        "the document takes framed.taken:\n{out}"
    );
    assert!(
        !out.contains("$SceStatic.admitted"),
        "no guard or content is held to the door:\n{out}"
    );
    // A document whose payload no expression reads has no door to install.
    let counter = lowered_fixture("static_counter");
    assert!(
        !counter.contains("$SceStatic.door("),
        "no door where no payload is read"
    );
}

/// The door holds wherever an event's type is known, whatever the data model
/// (docs/adr/0086, section 4.2, amended 2026-11-09): an `ecmascript` document
/// whose guard reads a payload through its schema is lowered with the library
/// installed and the door of that event, in a `<datamodel>` of its own when it
/// declares none, and nothing else of it changes. `statechart_lifted` guards
/// `job.completed` on `elapsed_ms`, a `uint32`.
#[test]
fn an_ecmascript_document_is_given_the_door_of_each_event_it_reads_through_a_schema() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/event_schema/statechart_lifted.scxml");
    let out = lower_file(path.to_str().unwrap(), Vec::new())
        .unwrap_or_else(|e| panic!("statechart_lifted does not lower: {e:?}"));
    let document = roxmltree::Document::parse(&out).expect("well-formed");
    let scxml = |n: &roxmltree::Node<'_, '_>, name: &str| {
        n.is_element()
            && n.tag_name().name() == name
            && n.tag_name().namespace() == Some("http://www.w3.org/2005/07/scxml")
    };
    let root = document.root_element();
    assert_eq!(root.attribute("datamodel"), Some("ecmascript"));
    let library = document
        .descendants()
        .find(|n| scxml(n, "data") && n.attribute("id") == Some("SceStaticInstalled"))
        .and_then(|n| n.attribute("expr"))
        .unwrap_or_else(|| panic!("the library is installed:\n{out}"));
    assert!(
        library.contains("$SceStatic.door(\"job.completed\", {record: {'elapsed_ms': 'uint32'}});"),
        "the door of the event is installed with its record: {library}"
    );
    let guard = document
        .descendants()
        .find(|n| scxml(n, "transition") && n.attribute("event") == Some("job.completed"))
        .and_then(|n| n.attribute("cond"));
    assert_eq!(
        guard,
        Some("_event.data.elapsed_ms === 0"),
        "the guard stands as written"
    );
    // The lowered document holds its doors, and lowering it again installs
    // none a second time: the `<data>` that installs them is told by what it
    // installs, and no id is kept for it (docs/adr/0213, D11).
    let mut held = std::collections::BTreeMap::new();
    let schema = "schema_job_completed_minimal.scxml";
    held.insert(
        schema.to_string(),
        std::fs::read_to_string(path.with_file_name(schema)).expect("the schema's fixture"),
    );
    held.insert("statechart_lifted.scxml".to_string(), out.clone());
    let again = lower_documents("statechart_lifted.scxml", &held)
        .unwrap_or_else(|e| panic!("the lowered document lowers again: {e:?}"));
    assert_eq!(
        again.first().map(|document| document.text.as_str()),
        Some(out.as_str()),
        "lowering what was lowered changes nothing"
    );
}

/// The names `written`, a script or an expression, binds: each parameter of a
/// function literal and each `var`.
fn bound_names(written: &str) -> Vec<&str> {
    let parameters = written
        .split("function (")
        .skip(1)
        .filter_map(|rest| rest.split(')').next())
        .flat_map(|list| list.split(','))
        .map(str::trim)
        .filter(|name| !name.is_empty());
    let declared = written.match_indices("var ").filter_map(|(at, word)| {
        let begins = written[..at]
            .chars()
            .next_back()
            .is_none_or(|before| !(before.is_ascii_alphanumeric() || before == '_'));
        if !begins {
            return None;
        }
        written[at + word.len()..].split([' ', '=', ';']).next()
    });
    parameters.chain(declared).collect()
}

/// docs/adr/0213, D11: a variable is a global of the script's scope under its
/// id, and nothing the lowering binds there is a name an id can be. Over every
/// fixture that lowers, each name a lowered statement or expression binds
/// outside the `<data>` that installs the library holds a `$`, which no XML
/// name does. The fixtures are found by what they declare, so a construct one
/// of them gains is asked the day it is added. Turns red where the lowering
/// binds a name a variable could have.
#[test]
fn nothing_the_lowering_binds_beside_the_variables_is_a_name_a_document_can_give() {
    let mut bound = std::collections::BTreeSet::new();
    for path in static_statecharts() {
        let Ok(documents) = lower_file_set(path.to_str().unwrap(), Vec::new()) else {
            continue;
        };
        for LoweredDocument { file_name, text } in &documents {
            let parsed = roxmltree::Document::parse(text)
                .unwrap_or_else(|e| panic!("{file_name}: the lowered document is not XML: {e}"));
            let elements = parsed.descendants().filter(|n| n.is_element()).filter(|n| {
                !n.attribute("expr")
                    .is_some_and(|installs| installs.contains("globalThis.$SceStatic = "))
            });
            for element in elements {
                let script = if element.tag_name().name() == "script" {
                    element.text()
                } else {
                    None
                };
                let written = element.attributes().map(|a| a.value()).chain(script);
                for written in written {
                    for name in bound_names(written) {
                        assert!(
                            name.starts_with('$'),
                            "{file_name}: `{name}` is bound beside the variables in `{written}`"
                        );
                        bound.insert(name.to_string());
                    }
                }
            }
        }
    }
    for wanted in ["$sceWrote", "$sceOutcome"] {
        assert!(
            bound.contains(wanted),
            "`{wanted}` is bound by a fixture's lowering: the scan is broken, not the \
             lowering: {bound:?}"
        );
    }
}

/// The names a script reads from an ECMAScript scope without declaring them:
/// the function and constructor properties of the global object and the
/// objects beside them (ECMA-262, "The Global Object"), `console`, which a host
/// adds, and `In`, the predicate an SCXML processor provides. The three value
/// properties (`undefined`, `NaN`, `Infinity`) and `eval` are left out: no
/// variable takes one (`validation/reserved-code-identifier`), so a read of
/// one by its name reads the language's.
const SCOPE_NAMES: [&str; 58] = [
    "AggregateError",
    "Array",
    "ArrayBuffer",
    "Atomics",
    "BigInt",
    "BigInt64Array",
    "BigUint64Array",
    "Boolean",
    "DataView",
    "Date",
    "Error",
    "EvalError",
    "FinalizationRegistry",
    "Float32Array",
    "Float64Array",
    "Function",
    "In",
    "Int16Array",
    "Int32Array",
    "Int8Array",
    "JSON",
    "Map",
    "Math",
    "Number",
    "Object",
    "Promise",
    "Proxy",
    "RangeError",
    "ReferenceError",
    "Reflect",
    "RegExp",
    "Set",
    "SharedArrayBuffer",
    "String",
    "Symbol",
    "SyntaxError",
    "TypeError",
    "URIError",
    "Uint16Array",
    "Uint32Array",
    "Uint8Array",
    "Uint8ClampedArray",
    "WeakMap",
    "WeakRef",
    "WeakSet",
    "console",
    "decodeURI",
    "decodeURIComponent",
    "encodeURI",
    "encodeURIComponent",
    "escape",
    "globalThis",
    "isFinite",
    "isNaN",
    "parseFloat",
    "parseInt",
    "unescape",
    "window",
];

/// The names of [`SCOPE_NAMES`] that `script` reads from its scope, in the
/// order it reads them: an identifier outside a string literal that is no
/// member of another value (it follows no `.`) and no key of an object
/// literal (`{name:` or `, name:`). A parameter and a local of that name are
/// answered too; the caller knows which names the script binds.
fn scope_reads(script: &str) -> Vec<&'static str> {
    // The script with each string literal out of it.
    let mut code = String::with_capacity(script.len());
    let mut chars = script.chars();
    while let Some(c) = chars.next() {
        if c == '\'' || c == '"' {
            while let Some(inside) = chars.next() {
                if inside == '\\' {
                    chars.next();
                } else if inside == c {
                    break;
                }
            }
            code.push_str("''");
        } else {
            code.push(c);
        }
    }
    let of_a_name = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '$';
    let mut reads = Vec::new();
    let mut at = 0;
    while at < code.len() {
        let rest = &code[at..];
        let first = rest.chars().next().expect("a character");
        if !of_a_name(first) {
            at += first.len_utf8();
            continue;
        }
        let end = rest.find(|c: char| !of_a_name(c)).unwrap_or(rest.len());
        let name = &rest[..end];
        let before = code[..at].trim_end().chars().next_back();
        let after = rest[end..].trim_start().chars().next();
        let a_member = before == Some('.');
        let a_key = after == Some(':') && matches!(before, Some('{' | ','));
        if !a_member && !a_key {
            if let Some(read) = SCOPE_NAMES.iter().find(|known| **known == name) {
                reads.push(*read);
            }
        }
        at += end;
    }
    reads
}

/// The parts of the expression of the `<data>` that installs the library:
/// the parameters of the function the library is, the body of that function,
/// and what the installer writes beside the library (the algorithms, the
/// doors, the inputs of a turn's sample).
fn installed_parts(installer: &str) -> (Vec<&str>, &str, String) {
    const OPENING: &str = "(function () { globalThis.$SceStatic = (function (";
    let opened = installer
        .strip_prefix(OPENING)
        .unwrap_or_else(|| panic!("the installer opens with the library: {installer}"));
    let (parameters, rest) = opened
        .split_once(") { ")
        .expect("the library names its parameters");
    let closing = format!(" }})({parameters});");
    let (body, beside) = rest
        .split_once(closing.as_str())
        .unwrap_or_else(|| panic!("the library is called with the objects it names: {parameters}"));
    // The installer writes the inputs of a turn's sample into the scope
    // itself, as it runs, which is before any variable is initialised.
    let beside = beside.replace(" globalThis.$SceTurnInputs = [", " [");
    (parameters.split(", ").collect(), body, beside)
}

/// docs/adr/0213, D11: a variable is a global of the script's scope under its
/// id, and an id may be the name of an object of the language (`Math`,
/// `String`, `Number`), which the generated backends hold like any other
/// variable. So nothing the lowering writes reads such an object, or `In`, by
/// its name once a variable could hold that name. Over every fixture that
/// lowers:
///
/// - an expression of the document reads a name of the scope only as a
///   variable or a loop's variable the document declares, or as one the
///   expression binds itself;
/// - what the installer writes beside the library (the algorithms, the doors)
///   reads none;
/// - the library reads each one as a parameter of the function it is, and is
///   called with the objects of those names, when it is installed, which is
///   before the first variable is initialised.
///
/// The fixtures are found by what they declare, so a construct one of them
/// gains is asked the day it is added. Turns red where a lowered expression,
/// an installed algorithm or the library reads an object by its own name.
#[test]
fn nothing_the_lowering_writes_reads_an_object_of_the_language_by_its_name() {
    assert_eq!(
        scope_reads(
            "Math.trunc(a / b) + x.Math + 'Math' + f({Math: 1}) + $SceStatic.String(n) + In('s')"
        ),
        ["Math", "In"],
        "the scan reads a script as it says"
    );
    // The attributes the Interpreter evaluates as script (§scxml-5.9).
    const EVALUATED: [&str; 10] = [
        "expr",
        "cond",
        "array",
        "location",
        "srcexpr",
        "eventexpr",
        "targetexpr",
        "typeexpr",
        "delayexpr",
        "sendidexpr",
    ];
    let mut libraries = 0usize;
    let mut through_the_library = 0usize;
    for path in static_statecharts() {
        let Ok(documents) = lower_file_set(path.to_str().unwrap(), Vec::new()) else {
            continue;
        };
        for LoweredDocument { file_name, text } in &documents {
            let parsed = roxmltree::Document::parse(text)
                .unwrap_or_else(|e| panic!("{file_name}: the lowered document is not XML: {e}"));
            let mut declared = std::collections::BTreeSet::new();
            for element in parsed.descendants().filter(|n| n.is_element()) {
                let names: &[&str] = match element.tag_name().name() {
                    "data" => &["id"],
                    "foreach" => &["item", "index"],
                    _ => &[],
                };
                declared.extend(names.iter().filter_map(|name| element.attribute(*name)));
            }
            for element in parsed.descendants().filter(|n| n.is_element()) {
                let installs = element
                    .attribute("expr")
                    .filter(|expr| expr.contains("globalThis.$SceStatic = "));
                if let Some(installer) = installs {
                    let (parameters, body, beside) = installed_parts(installer);
                    libraries += 1;
                    for read in scope_reads(body) {
                        assert!(
                            parameters.contains(&read),
                            "{file_name}: the library reads `{read}` from the scope it is \
                             called in, and is handed {parameters:?}"
                        );
                    }
                    for parameter in &parameters {
                        assert!(
                            scope_reads(body).contains(parameter),
                            "{file_name}: the library is handed `{parameter}` and reads it \
                             nowhere"
                        );
                    }
                    let bound = bound_names(&beside);
                    for read in scope_reads(&beside) {
                        assert!(
                            bound.contains(&read),
                            "{file_name}: `{read}` is read by its name beside the library: \
                             {beside}"
                        );
                    }
                    continue;
                }
                let script = if element.tag_name().name() == "script" {
                    element.text()
                } else {
                    None
                };
                let written = element
                    .attributes()
                    .filter(|a| a.namespace().is_none() && EVALUATED.contains(&a.name()))
                    .map(|a| a.value())
                    .chain(script);
                for written in written {
                    through_the_library += written.matches("$SceStatic.String(").count();
                    let bound = bound_names(written);
                    for read in scope_reads(written) {
                        assert!(
                            declared.contains(read) || bound.contains(&read),
                            "{file_name}: `{written}` reads `{read}` by its name"
                        );
                    }
                }
            }
        }
    }
    assert!(
        libraries > 0 && through_the_library > 0,
        "a fixture installs the library and writes a 64-bit integer as its digits through it \
         ({libraries} installed, {through_the_library} written): the scan is broken, not the \
         lowering"
    );
}

/// An algorithm the document imports travels in it: installed by the library's
/// `<data>` under `$SceStatic.algorithms`, and called by that name from the
/// guard that calls it — the function a generated machine would have linked.
#[test]
fn an_imported_algorithm_travels_in_the_document_and_is_called_by_its_name() {
    let out = lowered_fixture("static_record");
    let document = roxmltree::Document::parse(&out).expect("well-formed");
    let installer = document
        .descendants()
        .find(|n| n.attribute("id") == Some("SceStaticInstalled"))
        .and_then(|n| n.attribute("expr"))
        .expect("the library is installed");
    assert!(
        installer.contains(
            "$SceStatic.algorithms.month_length = function (year, month) { var days = 31;"
        ),
        "the algorithm is installed beside the library: {installer}"
    );
    let guard = document
        .descendants()
        .filter(|n| n.attribute("event") == Some("next"))
        .find_map(|n| n.attribute("cond"))
        .expect("the guard that calls it");
    assert_eq!(
        guard, "shown.dayOfMonth < $SceStatic.algorithms.month_length(shown.year, shown.month)",
        "the call reads the record's fields, and fails as an expression of the document does"
    );

    // A may-fail algorithm keeps its preconditions, and the document that
    // calls it says nothing of how a failure is passed on: it is a throw.
    let sync = lowered_fixture("sync_client");
    assert!(
        sync.contains("$SceStatic.require("),
        "a precondition of sync_failure is checked: {sync}"
    );
}

/// A document under another data model is not this lowering's to change.
#[test]
fn a_document_under_another_data_model_is_returned_as_written() {
    let ecmascript = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="ecmascript" initial="s">
  <datamodel><data id="n" expr="1 + 2"/></datamodel>
  <state id="s"/>
</scxml>"#;
    assert_eq!(lower_source(ecmascript, "plain").unwrap(), ecmascript);
}

/// The text a `<final>`'s `<donedata>` carries is the string it spells on every
/// backend, so it is finished in the document: an engine reads `42` as a number
/// and `"42"` as the string, and the lowered `<content>` is the second.
#[test]
fn a_donedata_text_is_finished_to_the_string_it_spells() {
    let lowered = lowered_fixture("static_donedata_content");
    assert!(
        lowered.contains("<content>&quot;42&quot;</content>"),
        "the text is written as the JSON string it spells: {lowered}"
    );
    // The pairs are expressions the walk lowers where each is written.
    let pairs = lowered_fixture("static_donedata");
    assert!(
        pairs.contains(r#"<param name="total" expr="$SceStatic.U32.mul(count, 2)"/>"#),
        "a pair's checked operation is a library call: {pairs}"
    );
}

/// A `<content>` that holds an element is read by an engine as a document, where
/// the generated backends carry it as a string: refused by name, not lowered to
/// something that answers differently.
#[test]
fn a_donedata_content_holding_an_element_is_refused_by_name() {
    let document = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" datamodel="sce-static" initial="s">
  <datamodel><data id="n" sce:type="uint32" expr="0"/></datamodel>
  <state id="s"><transition event="go" target="d"/></state>
  <final id="d"><donedata><content><result code="7">finished</result></content></donedata></final>
</scxml>"#;
    let refusal = lower_source(document, "xml_content").expect_err("a document it cannot lower");
    let text = format!("{refusal:?}");
    assert!(
        text.contains("UnsupportedFeature") && text.contains("holding an element"),
        "the refusal names the construct: {text}"
    );
}

/// The text of a `<send>`'s inline `<content>` is the string it spells on every
/// backend, as a `<donedata>`'s is, so it is finished in the document: an engine
/// reads `42` as a number and `"42"` as the string. A `<content>` that holds an
/// element is refused by name, for the reason a `<donedata>`'s is.
#[test]
fn a_send_content_is_finished_to_the_string_it_spells() {
    let send = |content: &str| {
        format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" datamodel="sce-static" initial="s">
  <datamodel><data id="n" sce:type="uint32" expr="0"/></datamodel>
  <state id="s"><transition event="go" type="internal"><send event="note"><content>{content}</content></send></transition></state>
</scxml>"#
        )
    };
    let lowered = lower_source(&send("42"), "send_text").expect("a text content lowers");
    assert!(
        lowered.contains("<content>&quot;42&quot;</content>"),
        "the text is written as the JSON string it spells: {lowered}"
    );
    let refusal = lower_source(&send(r#"<item code="7">ready</item>"#), "send_xml")
        .expect_err("a content holding an element");
    let text = format!("{refusal:?}");
    assert!(
        text.contains("UnsupportedFeature") && text.contains("holds an element"),
        "the refusal names the construct: {text}"
    );
}

/// A `<send>`'s `<content expr>` that names one value is the event's whole data,
/// which the Interpreter's own `<send>` evaluates when it runs: the expression is
/// lowered in the attribute it is written in, and stays a `<content expr>` — no
/// pair is made of it, as one is of a record's fields.
#[test]
fn a_send_content_that_names_a_value_is_lowered_in_its_attribute() {
    let document = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" datamodel="sce-static" initial="s">
  <datamodel><data id="n" sce:type="uint32" expr="0"/></datamodel>
  <state id="s"><transition event="go" type="internal"><send event="note"><content expr="n + 1"/></send></transition></state>
</scxml>"#;
    let lowered =
        lower_source(document, "send_value").expect("a content that names a value lowers");
    assert!(
        lowered.contains(r#"<content expr=""#),
        "the value is still the content's expression: {lowered}"
    );
    assert!(
        !lowered.contains("<param"),
        "a value is not made into a pair: {lowered}"
    );
    assert!(
        lowered.contains(r#"datamodel="ecmascript""#),
        "the document is the ecmascript one the Interpreter runs: {lowered}"
    );
}

/// The same for a `<final>`'s `<donedata>`: the Interpreter's own element
/// evaluates the `<content expr>` when the state is entered, so the expression is
/// lowered in the attribute it is written in and no pair is made of it.
#[test]
fn a_donedata_content_that_names_a_value_is_lowered_in_its_attribute() {
    let document = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" datamodel="sce-static" initial="s">
  <datamodel><data id="n" sce:type="uint32" expr="0"/></datamodel>
  <state id="s"><transition event="go" target="d"/></state>
  <final id="d"><donedata><content expr="n + 1"/></donedata></final>
</scxml>"#;
    let lowered =
        lower_source(document, "donedata_value").expect("a content that names a value lowers");
    assert!(
        lowered.contains(r#"<content expr=""#),
        "the value is still the content's expression: {lowered}"
    );
    assert!(
        !lowered.contains("<param"),
        "a value is not made into a pair: {lowered}"
    );
}

/// A `<content expr>` that names a record, a `<send>`'s or a `<donedata>`'s, is
/// the event's data, the record of the pairs the generated backends carry
/// (docs/adr/0086, section 5.2, amended 2026-12-03): the attribute is rewritten to
/// the object of each field's id with the value its pair was lowered to, so the
/// Interpreter's own element sends what they send, field for field, and not the
/// place it names read whole.
#[test]
fn a_content_that_names_a_record_is_lowered_to_the_object_of_its_pairs() {
    for machine in ["static_send_content", "static_donedata_record"] {
        let lowered = lowered_fixture(machine);
        let parsed = roxmltree::Document::parse(&lowered).expect("well-formed");
        let contents: Vec<&str> = parsed
            .descendants()
            .filter(|n| n.is_element() && n.tag_name().name() == "content")
            .filter_map(|n| n.attribute("expr"))
            .collect();
        assert!(
            !contents.is_empty(),
            "{machine}: the <content expr> stands: {lowered}"
        );
        for expr in contents {
            assert!(
                expr.starts_with("({") && expr.contains("'layout': ") && expr.contains("'zoom': "),
                "{machine}: the content is the object of its pairs: {expr}"
            );
        }
    }
}

/// An invocation a host runs keeps its element, typed request and result
/// included, and its `<param>`s are lowered in the attributes they are written
/// in (docs/adr/0084, D7): a 64-bit integer crosses as the text of its digits, as
/// a `<send>`'s does, and an operation the model checks is the library's call, so
/// the Interpreter computes what the generated backends compute.
#[test]
fn a_host_run_invoke_keeps_its_element_and_lowers_its_params() {
    let lowered = lowered_fixture("static_host_notify");
    let parsed = roxmltree::Document::parse(&lowered).expect("well-formed");
    let invoke = |id: &str| {
        parsed
            .descendants()
            .find(|n| {
                n.is_element() && n.tag_name().name() == "invoke" && n.attribute("id") == Some(id)
            })
            .unwrap_or_else(|| panic!("the <invoke id=\"{id}\"> stands: {lowered}"))
    };
    let param = |id: &str, name: &str| -> String {
        invoke(id)
            .children()
            .find(|n| n.is_element() && n.attribute("name") == Some(name))
            .and_then(|n| n.attribute("expr"))
            .unwrap_or_else(|| panic!("<invoke id=\"{id}\"> keeps <param name=\"{name}\">"))
            .to_string()
    };
    let post = invoke("post");
    assert_eq!(post.attribute("type"), Some("sce-host-notify-post"));
    assert_eq!(
        post.attribute(("http://sce.dev/ext", "request")),
        Some("NotifyPostRequest"),
        "the typed request travels as written"
    );
    assert_eq!(param("post", "id"), "id", "a string is read as it is held");
    let at = param("post", "at_ms");
    assert!(
        at.starts_with("$SceStatic.String(") && at.contains("at_ms"),
        "a 64-bit integer crosses as the text of its digits: {at}"
    );
    let far = param("far", "at_ms");
    assert!(
        far.starts_with("$SceStatic.String(")
            && far["$SceStatic.String(".len()..].contains("$SceStatic.")
            && !far.contains("at_ms + 1"),
        "the sum the model checks is the library's, carried as its digits: {far}"
    );
}

/// A model's generation is the one host-run type the lowering refuses
/// (docs/adr/0087, section 7.1): its request's `answer_schema` and the table it
/// is resolved in are written by the build, and the lowered document would
/// carry neither. Refused by name, naming the type and its state.
#[test]
fn a_model_generation_is_refused_by_name() {
    let path = fixtures().join("static_host_model.scxml");
    let refusal = lower_file_set(path.to_str().unwrap(), Vec::new()).expect_err("a refusal");
    let text = format!("{refusal:?}");
    assert!(
        text.contains("UnsupportedFeature")
            && text.contains("a model's generation")
            && text.contains("sce-host-model-generate"),
        "the refusal names the model's generation: {text}"
    );
}

/// The reference harness (docs/adr/0087, sections 6 and 7.1) asks its host's model
/// through the same host-run type, so the Interpreter refuses the harness by the
/// name of its generation, naming the type and the state that holds the call: the
/// refusal is the one section 7.1 states, and no other construct of the harness
/// (its templates, its lift, its enum conversions, its bound read by name) is what
/// stands in the way.
#[test]
fn the_reference_harness_is_refused_by_the_name_of_its_generation() {
    let path = fixtures().join("static_model_harness.scxml");
    let refusal = lower_file_set(path.to_str().unwrap(), Vec::new()).expect_err("a refusal");
    let text = format!("{refusal:?}");
    assert!(
        text.contains("UnsupportedFeature")
            && text.contains("a model's generation")
            && text.contains("sce-host-model-generate")
            && text.contains("`generate`"),
        "the refusal names the harness's generation and its state: {text}"
    );
}

/// The Interpreter is a lane of the table of standard host types, and its host
/// serves no COSE operation (docs/adr/0107, D7 and D8): the lowering refuses the
/// machine that signs and seals on its first `<invoke>` of one, under the code a
/// backend that does not serve the type refuses it with, naming the type, the
/// `interpreter` lane and the lanes that serve it, from files and from memory
/// alike.
#[test]
fn a_standard_host_type_the_interpreter_does_not_serve_is_refused_by_name() {
    use sce_build::forge::diagnostic::ToDiagnostics;
    let path = fixtures().join("static_host_cose.scxml");
    let refusal = lower_file_set(path.to_str().unwrap(), Vec::new()).expect_err("a refusal");
    let diagnostic = &refusal.to_diagnostics()[0];
    assert_eq!(
        diagnostic.code.as_str(),
        "codegen/standard-host-type-not-served"
    );
    assert_eq!(
        diagnostic.message,
        "<invoke id=\"sign\"> runs the standard host type 'sce-host-cose-sign1', which the \
         interpreter lane does not serve: it is served on rust, cpp"
    );
    assert!(
        refusal.location.line.is_some_and(|line| line > 1),
        "the refusal is placed on the <invoke>, not on the document: {refusal:?}"
    );

    let held = held_with_its_imports("static_host_cose.scxml");
    let from_memory = lower_documents("static_host_cose.scxml", &held).expect_err("a refusal");
    assert_eq!(
        from_memory.to_diagnostics()[0].code.as_str(),
        "codegen/standard-host-type-not-served"
    );
}

/// An inline child is a `sce-static` document of its own, lowered where it stands
/// in its parent's text, and a string it bounds is handed through that bound: the
/// Interpreter holds no bound, so the lowered `<param>` carries it.
#[test]
fn an_inline_child_is_lowered_where_it_stands_and_its_bound_is_carried() {
    let lowered = lowered_fixture("static_invoke_string");
    assert_eq!(
        lowered
            .matches(r#"initial="waiting" datamodel="ecmascript""#)
            .count(),
        3,
        "each of the three children is an ecmascript document: {lowered}"
    );
    assert!(
        lowered.contains(r#"<param name="title" expr="$SceStatic.bounded(lengthy, 4)"/>"#),
        "a string the child bounds is handed through the bound: {lowered}"
    );
}

/// A child's variable of `optional<T>` is handed the whole optional value its
/// `<param>` computes (docs/adr/0055, step 10): an optional value as it is, held
/// through the bound the child declares for its text; a value of `T` as the value,
/// which the Interpreter's optional is, held through the same bound; and `??` as
/// the library's call.
#[test]
fn a_childs_optional_variable_is_handed_the_optional_value_and_its_bound() {
    let lowered = lowered_fixture("static_invoke_optional");
    assert_eq!(
        lowered
            .matches(r#"initial="waiting" datamodel="ecmascript""#)
            .count(),
        6,
        "each of the six children is an ecmascript document: {lowered}"
    );
    assert!(
        lowered.contains(r#"<param name="label" expr="$SceStatic.bounded(lengthy, 4)"/>"#),
        "a text of the parent's handed to a child's optional text is held to its bound: {lowered}"
    );
    assert!(
        lowered.contains("$SceStatic.mapPresent(label, "),
        "an optional text is handed with its present value held to the child's bound: {lowered}"
    );
    assert!(
        lowered.contains("$SceStatic.otherwise(size, "),
        "`size ?? 0` is the library's call: {lowered}"
    );
}

/// A `sce-static` statechart whose one state holds `invokes`, with a string
/// `pick` a hybrid `<invoke>` among them may name its candidate by.
fn parent_starting(invokes: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" datamodel="sce-static" initial="s">
  <datamodel>
    <data id="n" sce:type="uint32" expr="0"/>
    <data id="pick" sce:type="string" sce:capacity="32" expr="'child.scxml'"/>
  </datamodel>
  <state id="s">{invokes}</state>
</scxml>"#
    )
}

/// A `sce-static` child that adds to a counter it holds, so its lowering calls
/// the library: `$SceStatic.U8.add(k, 1)`.
fn counting_child() -> String {
    r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" datamodel="sce-static" initial="a">
  <datamodel><data id="k" sce:type="uint8" expr="0"/></datamodel>
  <state id="a"><transition event="go" target="a"><assign location="k" expr="k + 1"/></transition></state>
</scxml>"#
        .to_string()
}

/// The `src` of every `<invoke>` of `document`, in document order.
fn invoke_srcs(document: &str) -> Vec<String> {
    let parsed = roxmltree::Document::parse(document).expect("well-formed");
    parsed
        .descendants()
        .filter(|n| n.is_element() && n.tag_name().name() == "invoke")
        .filter_map(|n| n.attribute("src").map(str::to_string))
        .collect()
}

/// The fixture `name` and every document beside it that it imports, and those
/// import in turn: the set a caller with no file system hands over, read from
/// what the documents declare so an import a fixture gains is held with it. A
/// library name (`sce:std/...`) is built in, so it stays out of the set.
fn held_with_its_imports(name: &str) -> std::collections::BTreeMap<String, String> {
    let mut held = std::collections::BTreeMap::new();
    let mut pending = vec![name.to_string()];
    while let Some(next) = pending.pop() {
        if held.contains_key(&next) {
            continue;
        }
        let text = std::fs::read_to_string(fixtures().join(&next)).expect("a fixture");
        {
            let parsed = roxmltree::Document::parse(&text).expect("well-formed");
            pending.extend(
                parsed
                    .descendants()
                    .filter(|n| {
                        n.is_element()
                            && n.tag_name().name() == "import"
                            && n.tag_name().namespace() == Some("http://sce.dev/ext")
                    })
                    .filter_map(|n| n.attribute("src"))
                    .filter(|src| !src.starts_with("sce:std/"))
                    .map(str::to_string),
            );
        }
        held.insert(next, text);
    }
    held
}

/// The names of a lowered set, the document asked for first.
fn names_of(set: &[LoweredDocument]) -> Vec<&str> {
    set.iter().map(|d| d.file_name.as_str()).collect()
}

/// A child named by `src` has no place in its parent's text, and the Interpreter
/// loads it from beside the invoking document: it is lowered as a document of its
/// own and written beside the parent under the name the `src` says, which is left
/// as the author wrote it. The single-document entry refuses the pair, naming the
/// way to ask for the set.
#[test]
fn a_child_named_by_src_is_lowered_beside_its_parent() {
    let (_dir, parent) = written(&[
        (
            "parent.scxml",
            parent_starting(r#"<invoke type="scxml" id="c" src="child.scxml"/>"#),
        ),
        ("child.scxml", counting_child()),
    ]);
    let set = lower_file_set(parent.to_str().unwrap(), Vec::new()).expect("lowers");
    assert_eq!(names_of(&set), ["parent.scxml", "child.scxml"]);
    assert_eq!(
        invoke_srcs(&set[0].text),
        ["child.scxml"],
        "a `src` that names the file the child is written as is the author's: {}",
        set[0].text
    );
    assert!(
        set[1].text.contains(r#"datamodel="ecmascript""#)
            && set[1].text.contains("$SceStatic.U8.add(k, 1)"),
        "the child is lowered as a document of its own: {}",
        set[1].text
    );

    let refusal = lower_file(parent.to_str().unwrap(), Vec::new()).expect_err("a refusal");
    let text = format!("{refusal:?}");
    assert!(
        text.contains("UnsupportedFeature")
            && text.contains("by `src`")
            && text.contains("--out-dir"),
        "the refusal names the child and the option: {text}"
    );
}

/// A statechart of the standard library has no file: it is lowered from the text
/// the generator embeds, written under its own stem, and the parent's `src`, a
/// library name the Interpreter could not load, becomes that file's name. Nothing
/// stands beside the parent for it, so a set held in memory needs no entry.
#[test]
fn a_standard_child_is_lowered_from_the_library_under_its_stem() {
    let held = std::collections::BTreeMap::from([(
        "keeper.scxml".to_string(),
        parent_starting(
            r#"<invoke type="scxml" id="list" src="sce:std/shared/record_list.scxml"/>"#,
        ),
    )]);
    let set = lower_documents("keeper.scxml", &held).expect("lowers");
    assert_eq!(names_of(&set), ["keeper.scxml", "record_list.scxml"]);
    assert_eq!(
        invoke_srcs(&set[0].text),
        ["record_list.scxml"],
        "the library name is rewritten to the file the child is written as: {}",
        set[0].text
    );
    assert!(
        set[1].text.contains(r#"datamodel="ecmascript""#),
        "the standard child is lowered as a document of its own"
    );
}

/// The set is every document a lowered one may start, at every depth: a child
/// named by `src` brings the child it names by `src` in turn.
#[test]
fn a_child_named_by_src_brings_the_children_it_names_in_turn() {
    let (_dir, parent) = written(&[
        (
            "parent.scxml",
            parent_starting(r#"<invoke type="scxml" id="c" src="middle.scxml"/>"#),
        ),
        (
            "middle.scxml",
            parent_starting(r#"<invoke type="scxml" id="c" src="leaf.scxml"/>"#),
        ),
        ("leaf.scxml", counting_child()),
    ]);
    let set = lower_file_set(parent.to_str().unwrap(), Vec::new()).expect("lowers");
    assert_eq!(
        names_of(&set),
        ["parent.scxml", "middle.scxml", "leaf.scxml"]
    );
    for document in &set {
        assert!(
            document.text.contains(r#"datamodel="ecmascript""#),
            "{}: every document of the set is lowered",
            document.file_name
        );
    }
}

/// One document reached by two `<invoke>`s by `src` — one spelled with a `file:`
/// scheme — and as the candidate of a hybrid one is lowered once, and every
/// `src` names the one file it is written as.
#[test]
fn a_child_reached_twice_is_lowered_once() {
    let (_dir, parent) = written(&[
        (
            "parent.scxml",
            parent_starting(
                r#"<invoke type="scxml" id="c" src="child.scxml"/><invoke type="scxml" id="d" src="file:child.scxml"/><invoke type="scxml" id="h" srcexpr="pick" sce:candidates="child.scxml"/>"#,
            ),
        ),
        ("child.scxml", counting_child()),
    ]);
    let set = lower_file_set(parent.to_str().unwrap(), Vec::new()).expect("lowers");
    assert_eq!(names_of(&set), ["parent.scxml", "child.scxml"]);
    assert_eq!(
        invoke_srcs(&set[0].text),
        ["child.scxml", "child.scxml"],
        "the `file:` spelling is rewritten to the file's name: {}",
        set[0].text
    );
}

/// A child is written under its stem and started by that name, so two documents
/// of one stem — a parent's child, and the child a candidate in another directory
/// names by the same `src` — cannot stand in one directory: refused, naming the
/// stem.
#[test]
fn two_documents_started_under_one_stem_are_refused_by_name() {
    let (_dir, parent) = written(&[
        (
            "parent.scxml",
            parent_starting(
                r#"<invoke type="scxml" id="h" srcexpr="pick" sce:candidates="sub/middle.scxml"/><invoke type="scxml" id="c" src="child.scxml"/>"#,
            ),
        ),
        ("child.scxml", counting_child()),
        (
            "sub/middle.scxml",
            parent_starting(r#"<invoke type="scxml" id="c" src="child.scxml"/>"#),
        ),
        ("sub/child.scxml", counting_child()),
    ]);
    let refusal = lower_file_set(parent.to_str().unwrap(), Vec::new()).expect_err("a refusal");
    let text = format!("{refusal:?}");
    assert!(
        text.contains("UnsupportedFeature") && text.contains("the one stem `child`"),
        "the refusal names the stem: {text}"
    );
}

/// A `src` that names a Mesh peer rather than a document has no document to
/// lower beside its parent: refused by name.
#[test]
fn a_src_that_names_a_peer_is_refused_by_name() {
    let (_dir, parent) = written(&[(
        "parent.scxml",
        parent_starting(r##"<invoke type="scxml" id="c" src="#peer"/>"##),
    )]);
    let refusal = lower_file_set(parent.to_str().unwrap(), Vec::new()).expect_err("a refusal");
    let text = format!("{refusal:?}");
    assert!(
        text.contains("UnsupportedFeature")
            && text.contains("`#peer`")
            && text.contains("names no document"),
        "the refusal names the `src`: {text}"
    );
}

/// A `srcexpr` names the child by a value, which is a hybrid `<invoke>`: with no
/// `sce:candidates` there is no finite set of documents to lower, and the
/// document is refused where it is read, naming the attribute to declare.
#[test]
fn a_srcexpr_with_no_candidates_is_refused_by_name() {
    let (_dir, parent) = written(&[(
        "parent.scxml",
        parent_starting(r#"<invoke type="scxml" id="c" srcexpr="pick"/>"#),
    )]);
    let refusal = lower_file_set(parent.to_str().unwrap(), Vec::new()).expect_err("a refusal");
    let text = format!("{refusal:?}");
    assert!(
        text.contains("sce:candidates"),
        "the refusal names the attribute: {text}"
    );
}

/// A document lowered from memory alone has nothing beside it, so one whose
/// `<invoke>` starts a document of its own is refused by name rather than lowered
/// into a parent that starts a file nobody wrote.
#[test]
fn a_document_from_memory_that_starts_another_is_refused_by_name() {
    let refusal = lower_source(
        &parent_starting(r#"<invoke type="scxml" id="c" src="child.scxml"/>"#),
        "alone",
    )
    .expect_err("a refusal");
    let text = format!("{refusal:?}");
    assert!(
        text.contains("UnsupportedFeature") && text.contains("`child`"),
        "the refusal names the document it starts: {text}"
    );
}

/// A string's bound a deployment may move (`sce:limit`) is held by every
/// expression that writes the string, at the number the build gave the name.
/// The attributes that declare it stay as the author wrote them and are carried
/// by nothing more in an ecmascript document, the name as the bound it names is,
/// so the lowered document reads again and lowers to itself.
#[test]
fn a_named_bound_is_held_by_the_expressions_and_the_lowered_document_reads_again() {
    let document = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" datamodel="sce-static" initial="s">
  <datamodel>
    <data id="long" sce:type="string" sce:capacity="16" expr="'abcdef'"/>
    <data id="named" sce:type="string" sce:capacity="4" sce:limit="named_text" expr="''"/>
  </datamodel>
  <state id="s"><transition event="go" type="internal"><assign location="named" expr="long"/></transition></state>
</scxml>"#;
    let limits = sce_build::limits::Limits::none()
        .with("named_text", 8)
        .expect("a limit");
    let _scope = sce_build::limits::scope(&limits);
    let lowered = lower_source(document, "named").expect("lowers");
    let parsed = roxmltree::Document::parse(&lowered).expect("well-formed");
    let assigned: Vec<&str> = parsed
        .descendants()
        .filter(|n| n.is_element() && n.tag_name().name() == "assign")
        .filter_map(|n| n.attribute("expr"))
        .collect();
    assert_eq!(
        assigned,
        ["$SceStatic.bounded(long, 8)"],
        "the bound is the number the build gave the name: {lowered}"
    );
    assert!(
        lowered.contains(r#"sce:limit="named_text""#),
        "the author's attributes are kept: {lowered}"
    );
    assert_eq!(
        lower_source(&lowered, "named").expect("the lowered document reads again"),
        lowered,
        "lowering is idempotent"
    );
}

/// A string a `namelist` hands a child is handed as the Interpreter holds it,
/// with no expression to carry the bound the child declared for it, so the
/// bound would go unkept: refused by name, where a `<param>` carries it.
#[test]
fn a_namelist_name_that_hands_a_child_a_bounded_string_is_refused_by_name() {
    let document = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" datamodel="sce-static" initial="s">
  <datamodel><data id="title" sce:type="string" sce:capacity="8" expr="'abc'"/></datamodel>
  <state id="s">
    <invoke type="scxml" id="c" namelist="title">
      <content>
        <scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="w" datamodel="sce-static">
          <datamodel><data id="title" sce:type="string" sce:capacity="4" expr="'ab'"/></datamodel>
          <state id="w"/>
        </scxml>
      </content>
    </invoke>
  </state>
</scxml>"#;
    let refusal = lower_source(document, "namelist").expect_err("a document it cannot lower");
    let text = format!("{refusal:?}");
    assert!(
        text.contains("UnsupportedFeature") && text.contains("namelist"),
        "the refusal names the construct: {text}"
    );
}

/// The `<invoke>` of a hybrid parent: `srcexpr="pick"` among `candidates`, with
/// `attributes` beside them and `params` inside.
fn hybrid_parent(candidates: &str, attributes: &str, params: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" datamodel="sce-static" initial="s">
  <datamodel>
    <data id="pick" sce:type="string" sce:capacity="32" expr="'a.scxml'"/>
    <data id="text" sce:type="string" sce:capacity="16" expr="'abc'"/>
  </datamodel>
  <state id="s">
    <invoke type="scxml" id="c" srcexpr="pick" sce:candidates="{candidates}" {attributes}>{params}</invoke>
  </state>
</scxml>"#
    )
}

/// A candidate that declares the string `t`, bounded to `capacity`.
fn candidate_holding(capacity: u32) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" datamodel="sce-static" initial="w">
  <datamodel><data id="t" sce:type="string" sce:capacity="{capacity}" expr="'ab'"/></datamodel>
  <state id="w"/>
</scxml>"#
    )
}

/// `files` written into a fresh directory, and the path of the first.
fn written(files: &[(&str, String)]) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().expect("a temporary directory");
    for (name, text) in files {
        let path = dir.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).expect("a directory");
        std::fs::write(path, text).expect("a document is written");
    }
    let first = dir.path().join(files[0].0);
    (dir, first)
}

/// A hybrid `<invoke>` starts a document of its own, which the Interpreter loads
/// at run time from beside the invoking one: the lowering is the invoking
/// document and each candidate, lowered, and the value is reduced to the stem of
/// the one it names by the library, which answers the name that candidate is
/// written under.
#[test]
fn a_hybrid_invoke_is_lowered_with_the_candidates_it_may_start() {
    let path = fixtures().join("static_invoke_hybrid.scxml");
    let set = lower_file_set(path.to_str().unwrap(), Vec::new()).expect("lowers");
    let names: Vec<&str> = set.iter().map(|d| d.file_name.as_str()).collect();
    assert_eq!(
        names,
        [
            "static_invoke_hybrid.scxml",
            "static_hybrid_first.scxml",
            "static_hybrid_second.scxml"
        ],
        "the document asked for, then each candidate under its stem"
    );
    let parent = &set[0].text;
    assert_eq!(
        parent
            .matches(
                r#"srcexpr="$SceStatic.candidate(pick, [&quot;static_hybrid_first&quot;, &quot;static_hybrid_second&quot;])""#
            )
            .count(),
        4,
        "each of the four invokes names its candidate through the library: {parent}"
    );
    for candidate in &set[1..] {
        assert!(
            candidate.text.contains(r#"datamodel="ecmascript""#),
            "{}: a candidate is lowered as a document of its own",
            candidate.file_name
        );
    }
}

/// The documents it would have to start are other files, so the single-document
/// entry refuses one, naming the way to ask for the set.
#[test]
fn a_hybrid_invoke_is_refused_where_one_document_is_asked_for() {
    let path = fixtures().join("static_invoke_hybrid.scxml");
    let refusal = lower_file(path.to_str().unwrap(), Vec::new()).expect_err("a refusal");
    let text = format!("{refusal:?}");
    assert!(
        text.contains("UnsupportedFeature") && text.contains("--out-dir"),
        "the refusal names the option: {text}"
    );
}

/// The Interpreter carries one expression in an attribute, and an argument is
/// handed to every candidate: two candidates that take it as strings bounded
/// differently would need two expressions for the one written, so it is refused,
/// naming it.
#[test]
fn an_argument_the_candidates_bound_differently_is_refused_by_name() {
    let params = r#"<param name="t" expr="text"/>"#;
    let (_dir, parent) = written(&[
        ("parent.scxml", hybrid_parent("a.scxml b.scxml", "", params)),
        ("a.scxml", candidate_holding(4)),
        ("b.scxml", candidate_holding(8)),
    ]);
    let refusal = lower_file_set(parent.to_str().unwrap(), Vec::new()).expect_err("a refusal");
    let text = format!("{refusal:?}");
    assert!(
        text.contains("UnsupportedFeature") && text.contains("`text`") && text.contains("two ways"),
        "the refusal names the argument: {text}"
    );

    // Bounded alike, the one expression serves both.
    let (_dir, parent) = written(&[
        ("parent.scxml", hybrid_parent("a.scxml b.scxml", "", params)),
        ("a.scxml", candidate_holding(4)),
        ("b.scxml", candidate_holding(4)),
    ]);
    let set = lower_file_set(parent.to_str().unwrap(), Vec::new()).expect("lowers");
    assert!(
        set[0]
            .text
            .contains(r#"<param name="t" expr="$SceStatic.bounded(text, 4)"/>"#),
        "{}",
        set[0].text
    );
}

/// A `namelist` name is carried as the Interpreter holds it, with no expression
/// to carry a bound: one that lands in a string a candidate bounds is refused,
/// naming the candidate.
#[test]
fn a_namelist_name_a_candidate_bounds_is_refused_by_name() {
    let (_dir, parent) = written(&[
        (
            "parent.scxml",
            hybrid_parent("a.scxml b.scxml", r#"namelist="t""#, "")
                .replace(r#"<data id="text""#, r#"<data id="t""#),
        ),
        ("a.scxml", candidate_holding(4)),
        ("b.scxml", candidate_holding(4)),
    ]);
    let refusal = lower_file_set(parent.to_str().unwrap(), Vec::new()).expect_err("a refusal");
    let text = format!("{refusal:?}");
    assert!(
        text.contains("UnsupportedFeature")
            && text.contains("namelist")
            && text.contains("hybrid")
            && text.contains("`a`"),
        "the refusal names the construct and the candidate: {text}"
    );
}

/// A candidate is written under its stem and a value is matched by it, so two
/// candidates of one stem — even one a candidate names in turn — cannot stand in
/// one directory.
#[test]
fn two_candidates_of_one_stem_are_refused_by_name() {
    let (_dir, parent) = written(&[
        ("parent.scxml", hybrid_parent("a.scxml b.scxml", "", "")),
        ("a.scxml", candidate_holding(4)),
        ("b.scxml", hybrid_parent("sub/a.scxml", "", "")),
        ("sub/a.scxml", candidate_holding(4)),
    ]);
    let refusal = lower_file_set(parent.to_str().unwrap(), Vec::new()).expect_err("a refusal");
    let text = format!("{refusal:?}");
    assert!(
        text.contains("UnsupportedFeature") && text.contains("the one stem `a`"),
        "the refusal names the stem: {text}"
    );
}

/// A caller with no file system hands the documents over, and gets the lowering
/// it would get from files: for every fixture, the set lowered from memory is the
/// set lowered from the directory, byte for byte, and a fixture the directory
/// refuses is refused from memory. The imported algorithms, the event-schemas and
/// the candidates of a hybrid `<invoke>` all stand beside the fixtures, so none of
/// them is a case this leaves out.
#[test]
fn documents_held_in_memory_lower_as_the_files_do() {
    let mut held = std::collections::BTreeMap::new();
    for entry in std::fs::read_dir(fixtures()).expect("the fixture directory") {
        let path = entry.expect("an entry").path();
        if path.extension().is_some_and(|ext| ext == "scxml") {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            held.insert(name, std::fs::read_to_string(&path).expect("a fixture"));
        }
    }
    let mut lowered_from_both = 0;
    for statechart in static_statecharts() {
        let name = statechart
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let from_files = lower_file_set(statechart.to_str().unwrap(), Vec::new());
        let from_memory = lower_documents(&name, &held);
        match (from_files, from_memory) {
            (Ok(files), Ok(memory)) => {
                assert_eq!(files, memory, "{name}: lowered from memory as from files");
                lowered_from_both += 1;
            }
            (Err(_), Err(_)) => {}
            (files, memory) => panic!(
                "{name}: files give {:?} and memory gives {:?}",
                files.map(|set| set.len()),
                memory.map(|set| set.len())
            ),
        }
    }
    assert!(
        lowered_from_both >= 40,
        "the comparison covered {lowered_from_both} fixtures: the scan is broken, not the lowering"
    );
}

/// A name the set lacks is a file that is not there, and not a read of the disk:
/// a set holding a statechart without the algorithm it imports refuses it.
#[test]
fn a_document_the_set_lacks_is_a_file_that_is_not_there() {
    let text = std::fs::read_to_string(fixtures().join("static_payload.scxml")).expect("a fixture");
    let held = std::collections::BTreeMap::from([("static_payload.scxml".to_string(), text)]);
    // `schema_day.scxml` stands beside it on disk, and is not in the set.
    assert!(fixtures().join("schema_day.scxml").exists());
    lower_documents("static_payload.scxml", &held).expect_err("its schema is not in the set");

    // The standard library is built in, so a statechart that imports only that
    // needs nothing beside it.
    let text = std::fs::read_to_string(fixtures().join("sync_client.scxml")).expect("a fixture");
    let held = std::collections::BTreeMap::from([("sync_client.scxml".to_string(), text)]);
    lower_documents("sync_client.scxml", &held).expect("the standard library needs no entry");
}

/// A bounded-collection is a kind of its own, run by every generated backend,
/// but a `sce-static` statechart has no variable of it, so no statechart could
/// hand the Interpreter's copy of an algorithm one to loop over. Lowering that
/// loop would be code nothing reaches, so it is refused, and the refusal says
/// why. The day a statechart can hold one, these three are the algorithms to
/// lower with it.
#[test]
fn an_algorithm_looping_over_a_bounded_collection_is_refused_by_name() {
    let resources = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/forge/resources");
    for name in [
        "algorithm_keyexpr_match_first",
        "algorithm_bc_iter_minimal",
        "algorithm_keyexpr_field_match",
    ] {
        let path = resources.join(format!("{name}.scxml"));
        let refusal = sce_build::forge::static_js::lower_algorithm_document(path.to_str().unwrap())
            .expect_err("a loop over a bounded-collection has no lowering");
        let text = format!("{refusal:?}");
        assert!(
            text.contains("UnsupportedFeature")
                && text.contains("a loop over a bounded-collection import"),
            "{name}: the refusal names the construct and the reason: {text}"
        );
    }
}

/// The value of the attribute `name` of each SCXML element `element` of
/// `document` whose attribute `key` is `value` (any, where `key` is empty), in
/// document order, as a reader decodes it.
fn attributes_of(
    document: &roxmltree::Document<'_>,
    element: &str,
    (key, value): (&str, &str),
    name: &str,
) -> Vec<String> {
    document
        .descendants()
        .filter(|n| {
            n.is_element()
                && n.tag_name().name() == element
                && n.tag_name().namespace() == Some("http://www.w3.org/2005/07/scxml")
                && (key.is_empty() || n.attribute(key) == Some(value))
        })
        .filter_map(|n| n.attribute(name).map(str::to_string))
        .collect()
}

/// The read of the whole data of `batch.sent` in `document`, a lowered
/// statechart that takes the payload's `late` whole into its variable `late`:
/// that `<assign>` is the read and the field after it, since a list the
/// Interpreter holds is copied as it is.
fn batch_payload_read(document: &roxmltree::Document<'_>) -> String {
    let late = attributes_of(document, "assign", ("location", "late"), "expr");
    assert_eq!(late.len(), 1, "one <assign> takes `late` whole: {late:?}");
    late[0]
        .strip_suffix(".late")
        .unwrap_or_else(|| panic!("`late` is the read of the data and its field: {}", late[0]))
        .to_string()
}

/// The descriptor the door of `batch.sent` is installed with in `document`, a
/// lowered statechart: the type between `$SceStatic.door("batch.sent", ` and the
/// `, true)` that marks it composed.
fn batch_door(document: &roxmltree::Document<'_>) -> String {
    let library = attributes_of(document, "data", ("id", "SceStaticInstalled"), "expr");
    assert_eq!(library.len(), 1, "one <data> installs the library");
    let open = "$SceStatic.door(\"batch.sent\", ";
    let at = library[0]
        .find(open)
        .unwrap_or_else(|| panic!("the door of batch.sent is installed: {}", library[0]));
    let rest = &library[0][at + open.len()..];
    let end = rest
        .find(", true);")
        .unwrap_or_else(|| panic!("the door of batch.sent is a composed one: {rest}"));
    rest[..end].to_string()
}

/// The data of an event whose schema holds a composed value is read whole by
/// its door when the event is taken, handed the descriptor of the schema's
/// record with every bound at every depth in it, and its defaults
/// (docs/adr/0086, sections 4 and 6), and the value the door read is what every
/// expression reads, through the library's `taken`. Every read of a part of it
/// is that value and the fields, elements and lengths after it: the `<foreach>`
/// that walks a list of the data, the one that walks a list an enclosing loop's
/// item holds, the length, and the list taken whole. No field of it is read on
/// its own through `field`, which would refuse that field alone and leave the
/// rest of the delivery unread.
#[test]
fn a_composed_payload_is_read_whole_and_at_any_depth_through_the_library() {
    let out = lowered_fixture("static_composed_payload");
    let document = roxmltree::Document::parse(&out).expect("well-formed");
    let read = batch_payload_read(&document);
    assert_eq!(read, "$SceStatic.taken('batch.sent', _event.data)");
    let door = batch_door(&document);
    assert!(
        door.starts_with(
            "{record: {'items': {list: {record: {'id': 'uint32', \
             'amount': 'int64', 'label': {string: 8}, 'level': ['low', 'high'"
        ),
        "{door}"
    );
    for part in [
        "'due': {optional: 'int64'}, 'blob': {bytes: 4}, 'tags': {list: {string: 8}, max: 4}}}, \
         max: 3}",
        "'grid': {list: {list: 'uint8', max: 2}, max: 2}",
        "'maybe': {list: {optional: 'uint16'}, max: 2}",
        "'spare': {optional: {list: 'uint8', max: 2}}",
        "'note': {string: 4}",
    ] {
        assert!(door.contains(part), "the door holds `{part}`: {door}");
    }
    assert!(
        door.ends_with("'late': {list: 'uint8', max: 2}}, defaults: {\"late\":[]}}"),
        "a list the second revision added reads empty where a delivery lacks it: {door}"
    );
    assert_eq!(
        attributes_of(&document, "foreach", ("", ""), "array"),
        [
            format!("{read}.items"),
            "row.tags".to_string(),
            format!("{read}.grid"),
            "cells".to_string()
        ],
        "{out}"
    );
    let measured = attributes_of(&document, "assign", ("location", "item_count"), "expr");
    assert!(
        measured.len() == 1 && measured[0].contains(&format!("{read}.items.length")),
        "the length of a list of the data: {measured:?}"
    );
    assert!(
        !out.contains("$SceStatic.field(_event.data"),
        "no field of a composed payload is read on its own: {out}"
    );
}

/// The first element of each transition taken on `event` in `document` that
/// holds one, as its name and its text, in document order.
fn first_elements(document: &roxmltree::Document<'_>, event: &str) -> Vec<(String, String)> {
    document
        .descendants()
        .filter(|n| n.is_element() && n.tag_name().name() == "transition")
        .filter(|n| n.attribute("event") == Some(event))
        .filter_map(|n| n.children().find(|child| child.is_element()))
        .map(|first| {
            (
                first.tag_name().name().to_string(),
                first.text().unwrap_or_default().to_string(),
            )
        })
        .collect()
}

/// An event whose composed payload the machine reads is read whole by its door
/// when the event is taken, before any transition is selected (docs/adr/0086,
/// section 4.2): a delivery outside its type is refused whole and
/// `error.execution` taken in its place, as on the generated backends. So no
/// transition on the event opens its content with a read of its own: each
/// stands as the lowering wrote it, the one that counts the delivery before it
/// reads the data too.
#[test]
fn a_composed_payload_is_read_whole_at_its_door_and_no_content_reads_it_again() {
    for machine in ["static_composed_payload", "static_composed_send"] {
        let out = lowered_fixture(machine);
        let document = roxmltree::Document::parse(&out).expect("well-formed");
        assert!(
            batch_door(&document).starts_with("{record: {"),
            "{machine}: {out}"
        );
        let opened = first_elements(&document, "batch.sent");
        assert!(!opened.is_empty(), "{machine}: {out}");
        for (name, _) in &opened {
            assert_ne!(name, "script", "{machine}: {out}");
        }
        assert!(
            !out.contains("$SceStatic.payload("),
            "{machine}: no expression reads the data whole again: {out}"
        );
    }
}

/// `text`, an SCXML document in the default namespace, written with the prefix
/// `s` for the SCXML namespace instead: every element but the `sce:` ones takes
/// the prefix, in comments too, which no reader reads.
fn with_scxml_prefix(text: &str) -> String {
    let text = text.replacen(
        "xmlns=\"http://www.w3.org/2005/07/scxml\"",
        "xmlns:s=\"http://www.w3.org/2005/07/scxml\"",
        1,
    );
    let mut out = String::with_capacity(text.len() + 512);
    let mut rest = text.as_str();
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        let (open, name) = match rest[at..].strip_prefix("</") {
            Some(name) => ("</", name),
            None => ("<", &rest[at + 1..]),
        };
        out.push_str(open);
        if name.starts_with(|c: char| c.is_ascii_lowercase()) && !name.starts_with("sce:") {
            out.push_str("s:");
        }
        rest = name;
    }
    out.push_str(rest);
    out
}

/// Every fixture of the directory by its file name, with `root` among them in
/// place of the file of its name: the set a document that imports its siblings
/// is lowered from.
fn beside_the_fixtures(root: (&str, String)) -> std::collections::BTreeMap<String, String> {
    let mut documents: std::collections::BTreeMap<String, String> = std::fs::read_dir(fixtures())
        .expect("the fixture directory")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "scxml"))
        .map(|path| {
            (
                path.file_name().unwrap().to_string_lossy().into_owned(),
                std::fs::read_to_string(&path).expect("a fixture"),
            )
        })
        .collect();
    documents.insert(root.0.to_string(), root.1);
    documents
}

/// Every element the lowering writes into a document whose SCXML namespace has
/// a prefix stands in that namespace, under the document's own prefix: the
/// `<data>` that installs the library and the doors, the `<data>` of a list, and
/// the `<script>` a lift becomes. An element written with no prefix would stand
/// in no namespace, and an engine would read it as no executable content at all.
#[test]
fn an_element_the_lowering_writes_takes_the_documents_scxml_prefix() {
    const SCXML: &str = "http://www.w3.org/2005/07/scxml";
    for machine in ["static_composed_payload", "static_lift"] {
        let source = std::fs::read_to_string(fixtures().join(format!("{machine}.scxml")))
            .expect("a fixture");
        // Under its own name, in place of the fixture as written.
        let root = format!("{machine}.scxml");
        let documents = beside_the_fixtures((root.as_str(), with_scxml_prefix(&source)));
        let lowered = lower_documents(&root, &documents)
            .unwrap_or_else(|e| panic!("{machine}, prefixed, does not lower: {e:?}"));
        let out = &lowered[0].text;
        let document = roxmltree::Document::parse(out).expect("well-formed");
        let unbound: Vec<String> = document
            .descendants()
            .filter(|n| n.is_element() && n.tag_name().namespace().is_none())
            .map(|n| n.tag_name().name().to_string())
            .collect();
        assert!(
            unbound.is_empty(),
            "{machine}: elements in no namespace {unbound:?}: {out}"
        );
        let library = document
            .descendants()
            .find(|n| n.attribute("id") == Some("SceStaticInstalled"))
            .expect("the library is installed");
        assert_eq!(library.tag_name().namespace(), Some(SCXML), "{machine}");
        // A lift becomes a `<script>`; a composed payload is read by its door,
        // in the library's `<data>`, and opens no transition with one.
        if machine == "static_lift" {
            let scripts = document
                .descendants()
                .filter(|n| {
                    n.is_element()
                        && n.tag_name().name() == "script"
                        && n.tag_name().namespace() == Some(SCXML)
                })
                .count();
            assert!(scripts > 0, "{machine}: no <s:script> was written: {out}");
            assert!(out.contains("<s:script>"), "{machine}: {out}");
        }
    }
}

/// What a `<send>` carries where a `<param>` names a composed value: the value
/// as it crosses (docs/adr/0086, section 5.3), a list mapped element by element
/// only where an element changes, here a record whose 64-bit integers cross as
/// the text of their digits, a value that may be absent kept `null`; a list a
/// variable holds is named as it is, and a literal is left as written.
#[test]
fn a_composed_value_is_sent_by_its_name_as_the_value_its_param_carries() {
    const ITEM_CROSSES: &str =
        ".items.map(function ($sceElement) { return ({'id': $sceElement.id, \
         'amount': $SceStatic.String($sceElement.amount), 'label': $sceElement.label, 'level': \
         $sceElement.level, 'due': $SceStatic.mapPresent($sceElement.due, function ($sceElement) { \
         return $SceStatic.String($sceElement); }), 'blob': $sceElement.blob, 'tags': $sceElement.tags}); })";
    let out = lowered_fixture("static_composed_send");
    let document = roxmltree::Document::parse(&out).expect("well-formed");
    let read = batch_payload_read(&document);
    let param = |name: &str| {
        let carried = attributes_of(&document, "param", ("name", name), "expr");
        assert_eq!(carried.len(), 1, "one <param name=\"{name}\">: {carried:?}");
        carried[0].clone()
    };
    assert_eq!(param("items"), format!("{read}{ITEM_CROSSES}"));
    for field in ["grid", "levels", "maybe", "spare"] {
        assert_eq!(param(field), format!("{read}.{field}"), "{field}");
    }
    assert_eq!(param("late"), "late");
    assert_eq!(param("note"), "'echo'");
}
