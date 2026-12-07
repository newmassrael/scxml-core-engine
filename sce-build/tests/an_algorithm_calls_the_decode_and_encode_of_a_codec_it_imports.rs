// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! An algorithm calls the decode and the encode of a codec it imports
//! (docs/adr/0205): `Hello.decode(raw)` is the whole `init` of a record local of
//! `record:Hello`, and `Hello.encode(greeting)` the whole value appended to a
//! byte buffer.
//!
//! * The call is judged alike on every route, each lane that generates
//!   algorithms and the Interpreter, where the document is read: a decode can
//!   always fail, an encode where its codec declares `sce:encode-may-fail`, and
//!   a call that can fail stands only in an algorithm that declares
//!   `may-fail` (`algorithm/codec-call-without-may-fail`, D3). A call stands
//!   only where its value is received whole (D4), and a codec answers no third
//!   call (D2).
//! * A route that does not lower the call refuses an algorithm that makes one
//!   by name (`generate/unsupported-feature`), at the first call;
//!   `codegen_matrix::CODEC_CALL_BACKENDS` lists the lanes that lower it, and a
//!   lane that joins it is held to generating the algorithm the day it joins.
//! * The value of a codec, `record:<alias>`, is a type of the algorithm's scope
//!   (D1): a route that holds no such value refuses an algorithm that names it
//!   by name, where it renders the record.
//! * A statechart's call of a codec is refused by name where its expression is
//!   judged, on every lane, until its lowering lands (D7).

use std::path::Path;

use sce_build::forge::codegen_matrix::{emitting_in_part, CODEC_CALL_BACKENDS};
use sce_build::forge::diagnostic::{Diagnostic, DiagnosticCode, ToDiagnostics};
use sce_build::forge::model::ForgeKind;
use sce_build::forge::static_js::lower_algorithm_document;
use sce_build::generator::Language;
use sce_build::{check_forge_files, compile_scxml_lang_typed, find_template_dir_for};
use sce_build::{compile_forge_file, ForgeCompileOptions};

/// A positional codec of four bytes whose encode cannot fail: every value of
/// its fields has a frame.
const HELLO: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="hello">
  <datamodel>
    <data id="msgId" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <data id="length" sce:type="uint8" sce:byte="1" sce:bit-size="8"/>
    <data id="payload" sce:type="uint16" sce:byte="2" sce:bit-size="16"/>
  </datamodel>
</scxml>
"#;

/// A codec whose encode refuses a value whose two byte strings differ in
/// length, since the wire holds one length for both, and so declares
/// `sce:encode-may-fail` (docs/adr/0065).
const SHARED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:encode-may-fail="true" sce:default-endian="big" name="shared">
  <datamodel>
    <sce:field id="span_len" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="alpha" sce:type="bytes" sce:byte="1" sce:bit-size="length-ref"
               sce:length-field="span_len"/>
    <sce:field id="beta" sce:type="bytes" sce:byte="2" sce:bit-size="length-ref"
               sce:length-field="span_len"/>
  </datamodel>
</scxml>
"#;

/// Decodes a hello, and answers it encoded again when it is the first message
/// and with nothing otherwise; a frame that does not decode fails the call.
const ANSWER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="answer_hello" version="1.0">
  <sce:import kind="codec" src="hello.scxml" as="Hello"/>
  <sce:signature>
    <sce:param name="raw" type="bytes"/>
    <sce:return type="bytes[8]" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="greeting" type="record:Hello" init="Hello.decode(raw)"/>
    <sce:var name="out" type="bytes[8]"/>
    <sce:if cond="greeting.msgId === 1">
      <sce:append target="out" expr="Hello.encode(greeting)"/>
    </sce:if>
    <sce:return expr="out"/>
  </sce:body>
</scxml>
"#;

/// Writes a value of `codec` (`Hello` or `Shared`) as its bytes, declaring
/// `may-fail` when `may_fail` says so.
fn writer(codec: &str, may_fail: bool) -> String {
    let src = codec.to_lowercase();
    let declared = if may_fail { r#" may-fail="true""# } else { "" };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="write_value" version="1.0">
  <sce:import kind="codec" src="{src}.scxml" as="{codec}"/>
  <sce:signature>
    <sce:param name="value" type="record:{codec}"/>
    <sce:return type="bytes[64]"{declared}/>
  </sce:signature>
  <sce:body>
    <sce:var name="out" type="bytes[64]"/>
    <sce:append target="out" expr="{codec}.encode(value)"/>
    <sce:return expr="out"/>
  </sce:body>
</scxml>
"#
    )
}

/// A `may-fail` algorithm that imports both codecs, its body `body` between
/// the byte buffer `out` it declares and the return of it.
fn placed(body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="placed" version="1.0">
  <sce:import kind="codec" src="hello.scxml" as="Hello"/>
  <sce:import kind="codec" src="shared.scxml" as="Shared"/>
  <sce:signature>
    <sce:param name="raw" type="bytes"/>
    <sce:return type="bytes[8]" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="out" type="bytes[8]"/>
{body}
    <sce:return expr="out"/>
  </sce:body>
</scxml>
"#
    )
}

/// Reads the first field of a hello it is handed: an algorithm that names the
/// value of the codec, `record:Hello`, and calls no codec.
const READ_ID: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="read_id" version="1.0">
  <sce:import kind="codec" src="hello.scxml" as="Hello"/>
  <sce:signature>
    <sce:param name="value" type="record:Hello"/>
    <sce:return type="uint8"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="value.msgId"/>
  </sce:body>
</scxml>
"#;

/// A `sce-static` machine that answers a frame it holds with the frame its
/// codec writes again: an action that encodes a frame.
const MACHINE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static" name="hello_machine">
  <sce:import kind="codec" src="hello.scxml" as="Hello"/>
  <datamodel>
    <data id="frame" sce:type="bytes[8]" expr="''" sce:direction="out"/>
  </datamodel>
  <state id="idle">
    <transition event="hello" type="internal">
      <assign location="frame" expr="Hello.encode(Hello.decode(frame))"/>
    </transition>
  </state>
</scxml>
"#;

/// A directory holding `documents`, each under its file name.
fn staged(documents: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for (name, text) in documents {
        std::fs::write(dir.path().join(name), text).expect("write a document");
    }
    dir
}

fn options_for(language: Language) -> ForgeCompileOptions {
    let mut options = ForgeCompileOptions::default();
    // Go names every import by its module path.
    if matches!(language, Language::Go) {
        options.go_module_prefix = Some("example.com/consumer/generated".to_string());
    }
    options
}

/// The line (1-based) of the first line of `text` that contains `needle`.
fn line_of(text: &str, needle: &str) -> u32 {
    let index = text
        .lines()
        .position(|line| line.contains(needle))
        .unwrap_or_else(|| panic!("`{needle}` is on no line of the text"));
    u32::try_from(index + 1).expect("a short text")
}

/// A route a document is generated by: a lane that generates algorithms, or
/// the Interpreter's ECMAScript lowering.
#[derive(Debug, Clone, Copy)]
enum Route {
    Lane(Language),
    Interpreter,
}

impl Route {
    /// How a refusal of the route names it.
    fn name(self) -> String {
        match self {
            Route::Lane(language) => format!("the {} lane", language.canonical_name()),
            Route::Interpreter => "the Interpreter".to_string(),
        }
    }

    /// Whether the route lowers a call of a codec.
    fn lowers(self) -> bool {
        match self {
            Route::Lane(language) => CODEC_CALL_BACKENDS.contains(&language),
            Route::Interpreter => false,
        }
    }

    /// The first diagnostic the route gives the document at `path`, or none
    /// when it generates it.
    fn first_said(self, path: &Path) -> Option<Diagnostic> {
        match self {
            Route::Lane(language) => {
                check_forge_files(&[path.to_path_buf()], language, &[], &options_for(language))
                    .remove(0)
                    .diagnostics
                    .into_iter()
                    .next()
            }
            Route::Interpreter => lower_algorithm_document(path.to_str().expect("a utf-8 path"))
                .err()
                .and_then(|refused| refused.to_diagnostics().into_iter().next()),
        }
    }
}

/// Every lane that generates algorithms, and the Interpreter.
fn routes() -> Vec<Route> {
    emitting_in_part(ForgeKind::Algorithm)
        .map(Route::Lane)
        .chain(std::iter::once(Route::Interpreter))
        .collect()
}

/// The words a route that lowers no call of a codec refuses an algorithm by.
fn unlowered_on(route: Route) -> String {
    format!(
        "{} does not lower a call of a codec in an algorithm yet",
        route.name()
    )
}

/// Holds every route to the refusal by name of the algorithm at `path`, at
/// the call `call` written on `line`, or to generating it when the route
/// lowers the call.
fn every_route_refuses_by_name(path: &Path, call: &str, line: u32) {
    let mut failures = Vec::new();
    for route in routes() {
        let said = route.first_said(path);
        match (route.lowers(), said) {
            (true, None) => {}
            (true, Some(said)) => failures.push(format!("{route:?}: refused: {}", said.message)),
            (false, None) => failures.push(format!("{route:?}: the call is lowered")),
            (false, Some(said)) => {
                if said.code != DiagnosticCode::GenerateUnsupportedFeature
                    || !said.message.contains(&unlowered_on(route))
                    || !said.message.contains(&format!("`{call}`"))
                {
                    failures.push(format!(
                        "{route:?}: not refused by name at `{call}`: {:?} {}",
                        said.code, said.message
                    ));
                }
                let at = said.location.as_ref().and_then(|location| location.line);
                if at != Some(line) {
                    failures.push(format!(
                        "{route:?}: refused at line {at:?}, not at the call on line {line}"
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The value of a codec is `record:<alias>` in an algorithm that imports it
/// (D1), a type of the algorithm's scope whether or not its body calls the
/// codec: a route that holds no such value refuses the algorithm by name where
/// it renders the record, and a lane that lowers a call of a codec generates it.
#[test]
fn the_value_of_a_codec_is_a_record_of_the_algorithm_on_every_route() {
    let dir = staged(&[("hello.scxml", HELLO), ("read_id.scxml", READ_ID)]);
    let path = dir.path().join("read_id.scxml");
    let mut failures = Vec::new();
    for route in routes() {
        match (route.lowers(), route.first_said(&path)) {
            (true, None) => {}
            (true, Some(said)) => failures.push(format!("{route:?}: refused: {}", said.message)),
            (false, None) => failures.push(format!("{route:?}: the record is held")),
            (false, Some(said)) => {
                if said.code != DiagnosticCode::GenerateUnsupportedFeature
                    || !said
                        .message
                        .contains("`record:Hello` is the value of the codec `hello`")
                {
                    failures.push(format!(
                        "{route:?}: not refused by name: {:?} {}",
                        said.code, said.message
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// An algorithm that declares `may-fail`, decodes a frame, branches on a field
/// of the value and encodes it again stands on every route; each route that
/// lowers no call of a codec refuses it by name at its first call.
#[test]
fn an_algorithm_that_decodes_and_encodes_is_refused_by_name_where_no_call_is_lowered() {
    let dir = staged(&[("hello.scxml", HELLO), ("answer_hello.scxml", ANSWER)]);
    every_route_refuses_by_name(
        &dir.path().join("answer_hello.scxml"),
        "Hello.decode",
        line_of(ANSWER, "Hello.decode(raw)"),
    );
}

/// A decode can always fail, so an algorithm that does not declare
/// `may-fail` is refused at it, alike on every route.
#[test]
fn a_decode_in_an_algorithm_that_cannot_fail_is_refused_at_the_call_on_every_route() {
    let text = ANSWER.replacen(r#" may-fail="true""#, "", 1);
    assert_ne!(text, ANSWER, "the fixture no longer declares may-fail");
    let dir = staged(&[
        ("hello.scxml", HELLO),
        ("answer_hello.scxml", text.as_str()),
    ]);
    let path = dir.path().join("answer_hello.scxml");
    let line = line_of(&text, "Hello.decode(raw)");
    let mut failures = Vec::new();
    for route in routes() {
        match route.first_said(&path) {
            Some(said) => {
                let at = said.location.as_ref().and_then(|location| location.line);
                if said.code != DiagnosticCode::AlgorithmCodecCallWithoutMayFail
                    || said.actual.as_deref() != Some("Hello.decode")
                    || at != Some(line)
                {
                    failures.push(format!(
                        "{route:?}: {:?} at line {at:?} ({:?}): {}",
                        said.code, said.actual, said.message
                    ));
                }
            }
            None => failures.push(format!("{route:?}: the decode was admitted")),
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The encode of a codec whose every value has a frame cannot fail, so an
/// algorithm that does not declare `may-fail` makes it: no route refuses it
/// for the failure, and a route that lowers no call refuses it by name.
#[test]
fn an_encode_that_cannot_fail_needs_no_may_fail() {
    let text = writer("Hello", false);
    let dir = staged(&[("hello.scxml", HELLO), ("write_value.scxml", text.as_str())]);
    every_route_refuses_by_name(
        &dir.path().join("write_value.scxml"),
        "Hello.encode",
        line_of(&text, "Hello.encode(value)"),
    );
}

/// The encode of a codec that declares `sce:encode-may-fail` can fail, so it
/// stands only in an algorithm that declares `may-fail`.
#[test]
fn an_encode_that_can_fail_stands_only_where_the_failure_has_a_caller() {
    let refused = writer("Shared", false);
    let dir = staged(&[
        ("shared.scxml", SHARED),
        ("write_value.scxml", refused.as_str()),
    ]);
    let said = Route::Lane(Language::Rust)
        .first_said(&dir.path().join("write_value.scxml"))
        .expect("the encode is refused");
    assert_eq!(
        said.code,
        DiagnosticCode::AlgorithmCodecCallWithoutMayFail,
        "{}",
        said.message
    );
    assert_eq!(said.actual.as_deref(), Some("Shared.encode"));
    assert!(
        said.message
            .contains("algorithm 'write_value': `Shared.encode` can fail"),
        "{}",
        said.message
    );

    let declared = writer("Shared", true);
    let dir = staged(&[
        ("shared.scxml", SHARED),
        ("write_value.scxml", declared.as_str()),
    ]);
    every_route_refuses_by_name(
        &dir.path().join("write_value.scxml"),
        "Shared.encode",
        line_of(&declared, "Shared.encode(value)"),
    );
}

/// What the Rust lane says first of the algorithm whose body is `body`
/// ([`placed`]).
fn placed_said(body: &str) -> Diagnostic {
    let dir = staged(&[
        ("hello.scxml", HELLO),
        ("shared.scxml", SHARED),
        ("placed.scxml", placed(body).as_str()),
    ]);
    compile_forge_file(
        &dir.path().join("placed.scxml"),
        Language::Rust,
        &[],
        &ForgeCompileOptions::default(),
    )
    .err()
    .unwrap_or_else(|| panic!("the body is admitted:\n{body}"))
    .to_diagnostics()
    .into_iter()
    .next()
    .expect("a refusal says something")
}

/// A decode stands only as the whole `init` of a record local of its own
/// codec's record, and an encode only as the whole value appended to a byte
/// buffer: anywhere else the value would be held where no place receives it
/// whole.
#[test]
fn a_call_of_a_codec_stands_only_where_its_value_is_received_whole() {
    let decode_rule = "stands only as the whole init of a record local of record:Hello";
    let encode_rule = "stands only as the whole value appended to a byte buffer";
    let cases = [
        (
            "a decode read in a condition",
            r#"    <sce:if cond="Hello.decode(raw).msgId === 1">
      <sce:append target="out" expr="1"/>
    </sce:if>"#,
            decode_rule,
        ),
        (
            "a decode into a record of another codec",
            r#"    <sce:var name="other" type="record:Shared" init="Hello.decode(raw)"/>"#,
            decode_rule,
        ),
        (
            "a decode called as a statement",
            r#"    <sce:call target="Hello.decode" args="raw"/>"#,
            decode_rule,
        ),
        (
            "an encode measured",
            r#"    <sce:var name="greeting" type="record:Hello" init="Hello.decode(raw)"/>
    <sce:var name="n" type="uint32" init="len(Hello.encode(greeting))"/>"#,
            encode_rule,
        ),
        (
            "an encode appended to a list",
            r#"    <sce:var name="greeting" type="record:Hello" init="Hello.decode(raw)"/>
    <sce:var name="items" type="list&lt;uint8&gt;[8]"/>
    <sce:append target="items" expr="Hello.encode(greeting)"/>"#,
            encode_rule,
        ),
    ];
    let mut failures = Vec::new();
    for (what, body, rule) in cases {
        let said = placed_said(body);
        if said.code != DiagnosticCode::ExpressionUnsupportedConstruct
            || !said.message.contains(rule)
        {
            failures.push(format!("{what}: {:?}: {}", said.code, said.message));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A codec answers its decode and its encode and no third call, and each
/// takes one argument.
#[test]
fn a_codec_answers_two_calls_of_one_argument_each() {
    let other =
        placed_said(r#"    <sce:var name="greeting" type="record:Hello" init="Hello.size(raw)"/>"#);
    assert_eq!(
        other.code,
        DiagnosticCode::ExpressionUnsupportedConstruct,
        "{}",
        other.message
    );
    assert!(
        other.message.contains("and no other call"),
        "{}",
        other.message
    );

    let two = placed_said(
        r#"    <sce:var name="greeting" type="record:Hello" init="Hello.decode(raw, raw)"/>"#,
    );
    assert_eq!(
        two.code,
        DiagnosticCode::AlgorithmCallArgCountMismatch,
        "{}",
        two.message
    );
}

/// A machine whose action encodes a frame is refused by name where its
/// expression is judged, on every lane that writes a statechart: no lane lowers
/// a statechart's call of a codec yet.
#[test]
fn a_statechart_that_encodes_a_frame_is_refused_by_name_on_every_lane() {
    let dir = staged(&[("hello.scxml", HELLO), ("hello_machine.scxml", MACHINE)]);
    let path = dir.path().join("hello_machine.scxml");
    let mut failures = Vec::new();
    for language in emitting_in_part(ForgeKind::Statechart) {
        match compile_scxml_lang_typed(
            path.to_str().expect("a utf-8 path"),
            &find_template_dir_for(language),
            language,
        ) {
            Ok(_) => failures.push(format!("{language:?}: the machine is generated")),
            Err(refused) => {
                let said = refused.to_diagnostics().into_iter().next();
                let by_name = said.as_ref().is_some_and(|said| {
                    said.code == DiagnosticCode::ExpressionUnsupportedConstruct
                        && said.message.contains("`Hello.encode(")
                        && said.message.contains("call of a codec yet")
                });
                if !by_name {
                    failures.push(format!("{language:?}: not refused by name: {said:?}"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
