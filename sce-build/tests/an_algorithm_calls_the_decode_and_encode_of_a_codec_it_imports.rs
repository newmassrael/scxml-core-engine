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
//!   lane listed there is held to generating the algorithm.
//! * The value of a codec, `record:<alias>`, is a type of the algorithm's scope
//!   (D1): a route that holds no such value refuses an algorithm that names it
//!   by name, where it renders the record. A lane that lowers the call holds
//!   the value of a codec whose every field is a number or a `bool`, and holds
//!   it whole: the value of any other codec, and a value held as a part of
//!   another, it refuses by name (D7).
//! * An encode writes a parameter or a local of its codec's own record, named
//!   by its name (D2), alike on every route.
//! * Rust lowers the call (D7): its units compile with every warning of an
//!   algorithm an error, and a program of them decodes a frame, answers it
//!   encoded again, and fails as the codec for a frame that ends early, for
//!   octets a decode left unread and for a value an encode refuses.
//! * An encode appended whole counts, in the proof of a byte string returned
//!   with no `may-fail` (SCE_FORGE.md §4.12), as the most bytes its codec
//!   writes: a body those bounds keep within its buffer is proven and its
//!   function answers nothing, and one they can carry past it is refused
//!   (`algorithm/append-past-capacity`) until it declares `may-fail`.
//! * A Rust machine whose action calls such an algorithm is generated: the
//!   failure of a codec's call reaches the machine as the algorithm's.
//! * A statechart's call of a codec is refused by name where its expression is
//!   judged, on every lane, until its lowering lands (D7).

use crate::common;

use std::path::Path;
use std::process::Command;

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

/// A codec of two numbers whose encode refuses an offset past the sixty-two
/// bits a QUIC variable-length integer carries, and so declares
/// `sce:encode-may-fail` (docs/adr/0198): a value a lane that lowers a call of
/// a codec holds, of a codec whose encode can fail.
const WIDE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:encode-may-fail="true" sce:default-endian="big" name="wide">
  <datamodel>
    <sce:field id="kind" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="offset" sce:type="uint64" sce:byte="1" sce:bit-size="quic-varint"/>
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
    <sce:param name="raw" type="bytes[256]"/>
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

/// Writes a value of `codec` (`Hello`, `Shared` or `Wide`) as its bytes,
/// declaring `may-fail` when `may_fail` says so: the algorithm
/// `write_<codec>`, lower case, which [`writer_file`] names the file of.
fn writer(codec: &str, may_fail: bool) -> String {
    let src = codec.to_lowercase();
    let declared = if may_fail { r#" may-fail="true""# } else { "" };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="write_{src}" version="1.0">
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

/// The file the algorithm [`writer`] writes for `codec` is staged under.
fn writer_file(codec: &str) -> String {
    format!("write_{}.scxml", codec.to_lowercase())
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
    <sce:param name="raw" type="bytes[256]"/>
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

/// Builds a hello from its fields and answers it as its codec's bytes: the
/// encode of a record the body builds.
const BUILD: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="build_hello" version="1.0">
  <sce:import kind="codec" src="hello.scxml" as="Hello"/>
  <sce:signature>
    <sce:param name="first" type="uint8"/>
    <sce:return type="bytes[4]"/>
  </sce:signature>
  <sce:body>
    <sce:var name="greeting" type="record:Hello">
      <sce:set name="msgId" expr="first"/>
      <sce:set name="length" expr="2"/>
      <sce:set name="payload" expr="513"/>
    </sce:var>
    <sce:var name="out" type="bytes[4]"/>
    <sce:append target="out" expr="Hello.encode(greeting)"/>
    <sce:return expr="out"/>
  </sce:body>
</scxml>
"#;

/// Writes a hello it is handed twice into six bytes, which hold one frame and
/// half of the next: an encode past the bound of the byte buffer. No proof
/// holds the second frame within the six bytes, so the algorithm declares
/// `may-fail` (SCE_FORGE.md §4.12).
const TWICE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="twice_hello" version="1.0">
  <sce:import kind="codec" src="hello.scxml" as="Hello"/>
  <sce:signature>
    <sce:param name="value" type="record:Hello"/>
    <sce:return type="bytes[6]" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="out" type="bytes[6]"/>
    <sce:append target="out" expr="Hello.encode(value)"/>
    <sce:append target="out" expr="Hello.encode(value)"/>
    <sce:return expr="out"/>
  </sce:body>
</scxml>
"#;

/// Answers the hello it is handed: the value of a codec returned whole, by the
/// name of the parameter that holds it.
const PASS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="pass_hello" version="1.0">
  <sce:import kind="codec" src="hello.scxml" as="Hello"/>
  <sce:signature>
    <sce:param name="value" type="record:Hello"/>
    <sce:return type="record:Hello"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="value"/>
  </sce:body>
</scxml>
"#;

/// Counts the hellos of a list it is handed: the value of a codec held as the
/// element of a list, a part of another value.
const COUNT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="count_hellos" version="1.0">
  <sce:import kind="codec" src="hello.scxml" as="Hello"/>
  <sce:signature>
    <sce:param name="values" type="list&lt;record:Hello&gt;[64]"/>
    <sce:return type="uint32"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="len(values)"/>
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

/// A `sce-static` machine whose action hands the frame it holds to the
/// algorithm that decodes it and answers it encoded again ([`ANSWER`]), and
/// keeps the answer.
const CALLER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static" name="hello_caller">
  <sce:import kind="algorithm" src="answer_hello.scxml" as="Answer"/>
  <datamodel>
    <data id="frame" sce:type="bytes[8]" expr="''"/>
    <data id="reply" sce:type="bytes[8]" expr="''"/>
  </datamodel>
  <state id="idle">
    <transition event="hello"><assign location="reply" expr="Answer(frame)"/></transition>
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
    let file = writer_file("Hello");
    let dir = staged(&[("hello.scxml", HELLO), (file.as_str(), text.as_str())]);
    every_route_refuses_by_name(
        &dir.path().join(&file),
        "Hello.encode",
        line_of(&text, "Hello.encode(value)"),
    );
}

/// The encode of a codec that declares `sce:encode-may-fail` can fail, so it
/// stands only in an algorithm that declares `may-fail`: one that does not is
/// refused at the call before the value it names is asked for, and one that
/// does is generated where the call is lowered.
#[test]
fn an_encode_that_can_fail_stands_only_where_the_failure_has_a_caller() {
    for (codec, document) in [("Shared", SHARED), ("Wide", WIDE)] {
        let refused = writer(codec, false);
        let source = format!("{}.scxml", codec.to_lowercase());
        let file = writer_file(codec);
        let dir = staged(&[
            (source.as_str(), document),
            (file.as_str(), refused.as_str()),
        ]);
        let said = Route::Lane(Language::Rust)
            .first_said(&dir.path().join(&file))
            .unwrap_or_else(|| panic!("{codec}: the encode is admitted"));
        assert_eq!(
            said.code,
            DiagnosticCode::AlgorithmCodecCallWithoutMayFail,
            "{codec}: {}",
            said.message
        );
        let call = format!("{codec}.encode");
        assert_eq!(said.actual.as_deref(), Some(call.as_str()));
        let why = format!(
            "algorithm 'write_{}': `{call}` can fail",
            codec.to_lowercase()
        );
        assert!(said.message.contains(&why), "{codec}: {}", said.message);
    }

    // The value of `Wide` is two numbers, which a lane that lowers the call
    // holds, so the algorithm that declares `may-fail` is generated there.
    let declared = writer("Wide", true);
    let file = writer_file("Wide");
    let dir = staged(&[("wide.scxml", WIDE), (file.as_str(), declared.as_str())]);
    every_route_refuses_by_name(
        &dir.path().join(&file),
        "Wide.encode",
        line_of(&declared, "Wide.encode(value)"),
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

/// An encode writes a parameter or a local of its codec's own record, named
/// by its name (D2): the record of another codec and a byte string are refused
/// where the argument is written, alike on every route.
#[test]
fn an_encode_writes_a_record_of_its_own_codec_by_name_on_every_route() {
    let cases = [
        (
            "a record of another codec",
            r#"    <sce:var name="other" type="record:Shared" init="Shared.decode(raw)"/>
    <sce:append target="out" expr="Hello.encode(other)"/>"#,
            "Hello.encode(other)",
        ),
        (
            "a byte string",
            r#"    <sce:append target="out" expr="Hello.encode(raw)"/>"#,
            "Hello.encode(raw)",
        ),
    ];
    let mut failures = Vec::new();
    for (what, body, call) in cases {
        let text = placed(body);
        let dir = staged(&[
            ("hello.scxml", HELLO),
            ("shared.scxml", SHARED),
            ("placed.scxml", text.as_str()),
        ]);
        let path = dir.path().join("placed.scxml");
        let line = line_of(&text, call);
        for route in routes() {
            match route.first_said(&path) {
                Some(said) => {
                    let at = said.location.as_ref().and_then(|location| location.line);
                    if said.code != DiagnosticCode::ExpressionUnsupportedConstruct
                        || !said
                            .message
                            .contains("is not the name of a parameter or a local of record:Hello")
                        || at != Some(line)
                    {
                        failures.push(format!(
                            "{what}: {route:?}: {:?} at line {at:?}: {}",
                            said.code, said.message
                        ));
                    }
                }
                None => failures.push(format!("{what}: {route:?}: the encode was admitted")),
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A lane that lowers a call of a codec holds the value of a codec whose every
/// field is a number or a `bool` (D7): an algorithm that names the value of
/// any other codec is refused there by name, with the field that keeps the
/// value out.
#[test]
fn a_lane_that_lowers_the_call_refuses_the_value_of_a_codec_it_does_not_hold() {
    assert!(
        !CODEC_CALL_BACKENDS.is_empty(),
        "no lane lowers a call of a codec"
    );
    let text = writer("Shared", true);
    let file = writer_file("Shared");
    let dir = staged(&[("shared.scxml", SHARED), (file.as_str(), text.as_str())]);
    for language in CODEC_CALL_BACKENDS {
        let said = Route::Lane(*language)
            .first_said(&dir.path().join(&file))
            .unwrap_or_else(|| panic!("{language:?}: the value of `shared` is held"));
        assert_eq!(
            said.code,
            DiagnosticCode::GenerateUnsupportedFeature,
            "{language:?}: {}",
            said.message
        );
        for piece in [
            "`record:Shared` is the value of the codec `shared`",
            "declares the field `alpha` as bytes",
            "docs/adr/0205",
        ] {
            assert!(
                said.message.contains(piece),
                "{language:?} names {piece}: {}",
                said.message
            );
        }
    }
}

/// A lane that lowers a call of a codec holds the value whole (D7): as the
/// element of a list it is a part of another value, refused by name where the
/// type is written.
#[test]
fn a_lane_that_lowers_the_call_holds_the_value_of_a_codec_whole() {
    assert!(
        !CODEC_CALL_BACKENDS.is_empty(),
        "no lane lowers a call of a codec"
    );
    let dir = staged(&[("hello.scxml", HELLO), ("count_hellos.scxml", COUNT)]);
    let path = dir.path().join("count_hellos.scxml");
    let line = line_of(COUNT, r#"name="values""#);
    for language in CODEC_CALL_BACKENDS {
        let said = Route::Lane(*language)
            .first_said(&path)
            .unwrap_or_else(|| panic!("{language:?}: a list of the value is held"));
        assert_eq!(
            said.code,
            DiagnosticCode::GenerateUnsupportedFeature,
            "{language:?}: {}",
            said.message
        );
        for piece in [
            "the parameter `values`",
            "holds `record:Hello`, the value of a codec, as a part of another value",
        ] {
            assert!(
                said.message.contains(piece),
                "{language:?} names {piece}: {}",
                said.message
            );
        }
        let at = said.location.as_ref().and_then(|location| location.line);
        assert_eq!(at, Some(line), "{language:?}: {}", said.message);
    }
}

/// The Rust unit of the document at `path`: its file name and its text.
fn rust_unit(path: &Path) -> (String, String) {
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .expect("a utf-8 stem");
    compile_forge_file(path, Language::Rust, &[], &ForgeCompileOptions::default())
        .unwrap_or_else(|refused| panic!("{} does not generate: {}", path.display(), refused.error))
        .files
        .into_iter()
        .find(|(file, _)| file.strip_suffix(".rs") == Some(stem))
        .unwrap_or_else(|| panic!("{}: no unit named for it", path.display()))
}

/// The attributes the Rust unit `unit` writes on its function `symbol`: the
/// lines of `#[...]` directly above the line that declares it.
fn attributes_of<'u>(unit: &'u str, symbol: &str) -> Vec<&'u str> {
    let lines: Vec<&str> = unit.lines().collect();
    let declared = lines
        .iter()
        .position(|line| {
            line.strip_prefix("pub fn ")
                .and_then(|rest| rest.strip_prefix(symbol))
                .is_some_and(|rest| rest.starts_with(['<', '(']))
        })
        .unwrap_or_else(|| panic!("the unit declares no function `{symbol}`:\n{unit}"));
    lines
        .iter()
        .take(declared)
        .rev()
        .take_while(|line| line.starts_with("#["))
        .copied()
        .collect()
}

/// What Rust writes for a call of a codec (D7). Turns red where a decode is
/// not held to the whole byte string (`rust_codec_call::decoded`), where the
/// encode of a codec that refuses no value is not written through the buffer
/// or the one that can refuse is not folded by `append_encoded`
/// (`rust_codec_call::encoded`), where a parameter takes the value and is
/// not lent it (`record_param_type` in `sce-build/crates/emit/src/forge/generator.rs`),
/// and where a body that calls a codec, which is never a lone return, is
/// hinted inline as one no larger than its call
/// (`algorithm_body_no_larger_than_a_call` in `sce-build/crates/emit/src/forge/generator.rs`).
#[test]
fn rust_decodes_the_whole_byte_string_and_encodes_into_the_buffer() {
    let wide = writer("Wide", true);
    let wide_file = writer_file("Wide");
    let dir = staged(&[
        ("hello.scxml", HELLO),
        ("wide.scxml", WIDE),
        ("answer_hello.scxml", ANSWER),
        ("read_id.scxml", READ_ID),
        (wide_file.as_str(), wide.as_str()),
    ]);
    let (_, answer) = rust_unit(&dir.path().join("answer_hello.scxml"));
    for expected in [
        "use super::hello::Hello;",
        "let greeting: Hello = sce_forge_runtime::algorithm::decode_whole(raw, Hello::decode)?;",
        "greeting.encode(&mut sce_forge_runtime::algorithm::BufferSink::new(&mut *out))?;",
    ] {
        assert!(
            answer.contains(expected),
            "the Rust answer holds `{expected}`:\n{answer}"
        );
    }
    let (_, written) = rust_unit(&dir.path().join(&wide_file));
    for expected in [
        "value: &Wide",
        "sce_forge_runtime::algorithm::append_encoded(&mut *out, |sce_sink| \
         value.encode(sce_sink))?;",
    ] {
        assert!(
            written.contains(expected),
            "the Rust writer holds `{expected}`:\n{written}"
        );
    }
    // A body that calls a codec calls a function another document generates,
    // so it is no leaf and carries no inline hint; one that reads the value
    // and calls nothing is a leaf. The body of an algorithm that returns a
    // byte string is its `<symbol>_into` (docs/adr/0210, D8), and `<symbol>`
    // is one call of it, hinted whatever the body calls.
    for (what, unit, symbol) in [
        ("answer", &answer, "answer_hello"),
        ("writer", &written, "write_wide"),
    ] {
        assert!(
            !attributes_of(unit, &format!("{symbol}_into")).contains(&"#[inline]"),
            "the body of the Rust {what} calls a codec and is hinted inline:\n{unit}"
        );
        assert!(
            attributes_of(unit, symbol).contains(&"#[inline]"),
            "the Rust {what} is one call of its body and carries no inline hint:\n{unit}"
        );
    }
    let (_, read) = rust_unit(&dir.path().join("read_id.scxml"));
    assert!(
        attributes_of(&read, "read_id").contains(&"#[inline]"),
        "the Rust reader calls nothing and carries no inline hint:\n{read}"
    );
}

/// SCE_FORGE.md §4.12: an encode appended whole adds at most the most bytes
/// its codec writes, which is what the proof of a body that declares no
/// `may-fail` reads of it. Two frames of four bytes are refused in a buffer
/// of six at the second, by `algorithm/append-past-capacity`, and one frame in
/// a buffer of four is proven: its `<symbol>` answers nothing, and reads what
/// its body answers over the whole destination as proven. Turns red where the
/// proof reads no bound of an encode (`text_bound::called_bound`, read by
/// `int_ranges::appended_length`), or where a body that calls a codec is left
/// unjudged and its function answers nothing all the same.
#[test]
fn an_encode_is_counted_by_the_most_bytes_its_codec_writes() {
    let undeclared = TWICE.replacen(r#" may-fail="true""#, "", 1);
    assert_ne!(undeclared, TWICE, "the fixture no longer declares may-fail");
    let dir = staged(&[
        ("hello.scxml", HELLO),
        ("build_hello.scxml", BUILD),
        ("twice_hello.scxml", undeclared.as_str()),
    ]);
    let said = Route::Lane(Language::Rust)
        .first_said(&dir.path().join("twice_hello.scxml"))
        .unwrap_or_else(|| panic!("two frames of four bytes are admitted into six"));
    assert_eq!(
        said.code,
        DiagnosticCode::AlgorithmAppendPastCapacity,
        "{}",
        said.message
    );
    assert!(
        said.message.contains(
            "the append of `Hello.encode(value)` to `out` is not proven to keep it within its 6 \
             bytes (it can reach 8 bytes)"
        ),
        "{}",
        said.message
    );
    let (_, built) = rust_unit(&dir.path().join("build_hello.scxml"));
    let proven = "sce_forge_runtime::algorithm::proven::appended(\
                  build_hello_into(first, &mut out.destination()))";
    assert!(
        built.contains(proven),
        "the Rust builder holds no `{proven}`:\n{built}"
    );
}

/// A codec whose fields are written in turn, each `sce:byte` the turn of its
/// field and no byte of the frame: a `vle` number of five bytes at most and
/// two numbers of eight, twenty-one bytes at most. Read as the byte each field
/// starts at, the last would end at byte ten and the frame at fifteen.
const IN_TURN: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="frame">
  <datamodel>
    <sce:field id="seq" sce:type="uint32" sce:byte="0" sce:bit-size="vle"/>
    <sce:field id="sent" sce:type="uint64" sce:byte="1" sce:bit-size="64"/>
    <sce:field id="acked" sce:type="uint64" sce:byte="2" sce:bit-size="64"/>
  </datamodel>
</scxml>
"#;

/// Writes a value of [`IN_TURN`] into a byte buffer of `holds` bytes and
/// declares no `may-fail`: the algorithm `write_frame_<holds>`.
fn frame_writer(holds: u32) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="write_frame_{holds}" version="1.0">
  <sce:import kind="codec" src="frame.scxml" as="Frame"/>
  <sce:signature>
    <sce:param name="value" type="record:Frame"/>
    <sce:return type="bytes[{holds}]"/>
  </sce:signature>
  <sce:body>
    <sce:var name="out" type="bytes[{holds}]"/>
    <sce:append target="out" expr="Frame.encode(value)"/>
    <sce:return expr="out"/>
  </sce:body>
</scxml>
"#
    )
}

/// docs/adr/0205, D4, where the proof of an append reads the one size of a
/// codec (`codec_size`): an encode appended whole counts as the largest frame
/// of its codec, each field written in turn at its own width. A buffer of that
/// many bytes is proven to hold the frame, and one a byte short is refused
/// until the algorithm declares `may-fail`. Turns red where the bound of an
/// encode (`codec_call::signatures`) counts a field written in turn up to the
/// byte its `sce:byte` names, fifteen for this codec, which proves a frame of
/// twenty-one bytes into twenty.
#[test]
fn an_encode_of_fields_written_in_turn_is_counted_at_the_width_of_each() {
    let exact = frame_writer(21);
    let short = frame_writer(20);
    let dir = staged(&[
        ("frame.scxml", IN_TURN),
        ("write_frame_21.scxml", exact.as_str()),
        ("write_frame_20.scxml", short.as_str()),
    ]);
    let rust = Route::Lane(Language::Rust);
    if let Some(said) = rust.first_said(&dir.path().join("write_frame_21.scxml")) {
        panic!(
            "a frame of twenty-one bytes is refused in twenty-one: {}",
            said.message
        );
    }
    let said = rust
        .first_said(&dir.path().join("write_frame_20.scxml"))
        .unwrap_or_else(|| panic!("a frame of twenty-one bytes is admitted into twenty"));
    assert_eq!(
        said.code,
        DiagnosticCode::AlgorithmAppendPastCapacity,
        "{}",
        said.message
    );
    assert!(
        said.message.contains(
            "the append of `Frame.encode(value)` to `out` is not proven to keep it within its 20 \
             bytes (it can reach 21 bytes)"
        ),
        "{}",
        said.message
    );
}

/// The program [`the_rust_of_a_call_of_a_codec_compiles_and_runs`] builds
/// over the generated units: what each algorithm answers, and how it fails.
const PROBE: &str = r#"
use sce_forge_runtime::algorithm::AlgorithmError;
use sce_forge_runtime::codec::CodecError;

type Bytes<const N: usize> = sce_forge_runtime::portable::SceBytes<N, sce_forge_runtime::portable::Inline>;

fn main() {
    // A whole frame of the first message is answered with the frame again.
    let mut out = Bytes::<8>::new();
    assert_eq!(answer_hello::answer_hello(&[1, 2, 3, 4], &mut out), Ok(()));
    assert_eq!(out.as_slice(), &[1, 2, 3, 4]);
    // Any other message is answered with nothing.
    assert_eq!(answer_hello::answer_hello(&[9, 2, 3, 4], &mut out), Ok(()));
    assert!(out.as_slice().is_empty());
    // A frame that ends early fails as the codec, with the codec's own failure.
    let short = answer_hello::answer_hello(&[1, 2, 3], &mut out);
    assert_eq!(short, Err(AlgorithmError::Codec(CodecError::NeedMoreBytes)));
    assert_eq!(short.map_err(AlgorithmError::contract_name), Err("codec"));
    // An octet the decode leaves unread is a failure of the codec.
    assert_eq!(
        answer_hello::answer_hello(&[1, 2, 3, 4, 5], &mut out),
        Err(AlgorithmError::Codec(CodecError::UnreadBytes))
    );

    // A record the body builds is written as its codec's bytes. The frame's
    // four bytes are the most its codec writes and the buffer holds four, so
    // the append is proven and the call answers nothing.
    let mut built = Bytes::<4>::new();
    build_hello::build_hello(7, &mut built);
    assert_eq!(built.as_slice(), &[7, 2, 2, 1]);

    // A record lent to a parameter is written twice, and the second frame
    // does not fit the six bytes the algorithm returns.
    let hello = hello::Hello { msg_id: 7, length: 2, payload: 0x0304 };
    let mut twice = Bytes::<6>::new();
    assert_eq!(
        twice_hello::twice_hello(&hello, &mut twice),
        Err(AlgorithmError::CapacityExceeded)
    );
    // It is answered whole as a value of its own, the caller's left as it was.
    assert_eq!(pass_hello::pass_hello(&hello), hello);

    // The encode of a codec that can refuse a value: an offset a QUIC
    // variable-length integer carries is written, and one past its sixty-two
    // bits fails as the codec.
    let mut frame = Bytes::<64>::new();
    let near = wide::Wide { kind: 5, offset: 37 };
    assert_eq!(write_wide::write_wide(&near, &mut frame), Ok(()));
    assert_eq!(frame.as_slice(), &[5, 37]);
    let far = wide::Wide { kind: 5, offset: 1 << 62 };
    assert_eq!(
        write_wide::write_wide(&far, &mut frame),
        Err(AlgorithmError::Codec(CodecError::VleWidthOverflow))
    );
}
"#;

/// The units of two codecs and of the algorithms that call them, beside each
/// other, each algorithm compiled with every warning an error, and a program of
/// them ([`PROBE`]) that runs: a frame decoded and answered encoded again, a
/// record built and written, a record lent and returned, and the three
/// failures, a frame that ends early, an octet left unread and a value the
/// encode refuses, each the algorithm's `codec` with the codec's own.
#[test]
fn the_rust_of_a_call_of_a_codec_compiles_and_runs() {
    let Some(rustc) = sce_build::toolchain::require_any_or_skip(
        &["rustc"],
        "compile and run generated algorithms that call a codec",
    ) else {
        return;
    };
    let wide = writer("Wide", true);
    let wide_file = writer_file("Wide");
    let dir = staged(&[
        ("hello.scxml", HELLO),
        ("wide.scxml", WIDE),
        ("answer_hello.scxml", ANSWER),
        ("build_hello.scxml", BUILD),
        ("twice_hello.scxml", TWICE),
        ("pass_hello.scxml", PASS),
        (wide_file.as_str(), wide.as_str()),
    ]);
    let crate_dir = tempfile::tempdir().expect("a scratch directory");
    // An algorithm's unit is held to a consumer's deny of warnings here. A
    // codec's unit is held to it where codecs are tested, in a crate that
    // declares the features its unit names.
    let mut checked = String::new();
    let mut modules = String::new();
    for (name, is_algorithm) in [
        ("hello.scxml", false),
        ("wide.scxml", false),
        ("answer_hello.scxml", true),
        ("build_hello.scxml", true),
        ("twice_hello.scxml", true),
        ("pass_hello.scxml", true),
        (wide_file.as_str(), true),
    ] {
        let (file, text) = rust_unit(&dir.path().join(name));
        std::fs::write(crate_dir.path().join(&file), text).expect("write the unit");
        let module = file.trim_end_matches(".rs");
        if is_algorithm {
            checked.push_str("#[deny(warnings)]\n");
        }
        checked.push_str(&format!("pub mod {module};\n"));
        modules.push_str(&format!("pub mod {module};\n"));
    }
    let runtime = tempfile::tempdir().expect("a scratch directory for the runtime");
    let flags = common::rust_runtime::rustc_flags(runtime.path());

    let lib = crate_dir.path().join("lib.rs");
    std::fs::write(&lib, &checked).expect("write the crate root");
    let compiled = Command::new(&rustc)
        .args([
            "--edition=2021",
            "--crate-type=lib",
            "--emit=metadata",
            "--out-dir",
        ])
        .arg(crate_dir.path().join("out"))
        .arg(&lib)
        .args(&flags)
        .output()
        .expect("rustc runs");
    assert!(
        compiled.status.success(),
        "the generated Rust does not compile with an algorithm's warnings denied:\n{}",
        String::from_utf8_lossy(&compiled.stderr)
    );

    let main = crate_dir.path().join("main.rs");
    std::fs::write(&main, format!("{modules}{PROBE}")).expect("write the program");
    let program = crate_dir.path().join("probe");
    let built = Command::new(&rustc)
        .args(["--edition=2021", "--crate-type=bin", "-o"])
        .arg(&program)
        .arg(&main)
        .args(&flags)
        .output()
        .expect("rustc runs");
    assert!(
        built.status.success(),
        "the program of the generated units does not build:\n{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let ran = Command::new(&program).output().expect("the program runs");
    assert!(
        ran.status.success(),
        "an algorithm does not answer as it should:\n{}",
        String::from_utf8_lossy(&ran.stderr)
    );
}

/// A Rust machine whose action calls an algorithm that calls a codec is
/// generated: the machine lends the frame it holds and hands the call a
/// destination, and a failure of the decode leaves the call as the algorithm's
/// failure, by the `?` every failed call of an algorithm leaves by (D3). The
/// machine needs no lowering of its own of a codec's call. Turns red where a
/// machine is refused the algorithm for the codec it imports.
#[test]
fn a_rust_machine_calls_an_algorithm_that_calls_a_codec() {
    let dir = staged(&[
        ("hello.scxml", HELLO),
        ("answer_hello.scxml", ANSWER),
        ("hello_caller.scxml", CALLER),
    ]);
    let path = dir.path().join("hello_caller.scxml");
    let generated = compile_scxml_lang_typed(
        path.to_str().expect("a utf-8 path"),
        &find_template_dir_for(Language::Rust),
        Language::Rust,
    )
    .unwrap_or_else(|refused| panic!("the machine is refused: {:?}", refused.to_diagnostics()));
    // Every space removed, so a spelling is asked about and not the
    // formatter's choice of spaces.
    let code: String = generated
        .files
        .iter()
        .flat_map(|(_, text)| text.chars())
        .filter(|c| !c.is_whitespace())
        .collect();
    for held in ["&(self.v_frame)", ",&mutsce_out)?;"] {
        assert!(
            code.contains(held),
            "no `{held}` in the Rust of the machine:\n{code}"
        );
    }
}
