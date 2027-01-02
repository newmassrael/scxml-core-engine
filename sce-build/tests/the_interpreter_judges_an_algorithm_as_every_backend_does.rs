// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The Interpreter's lowering of an algorithm runs the judges of its body that
//! every backend's route runs before it renders one (`judge_algorithm_body`,
//! `sce-build/crates/emit/src/lib.rs`), so the Interpreter refuses the documents the
//! backends refuse, with the judge's own diagnostic, in the algorithm's
//! document: here an integer operation the range analysis cannot prove safe in
//! a body that does not declare `may-fail` (SCE_FORGE.md §3.4.1), which a
//! backend refuses and the Interpreter used to lower and run.
//!
//! What a statement gets wrong is met where the statement is lowered, after the
//! judges, by the Interpreter as by every lane. The Interpreter told all of it as
//! `generate/unsupported-feature` of the whole algorithm, in words of its own,
//! which says that another lane generates the document. None does. The code, the
//! words and the place are the lanes', and that code is left to what ECMAScript
//! has no lowering for.

use std::path::Path;

use sce_build::forge::codegen_matrix::emitting_in_part;
use sce_build::forge::diagnostic::{Diagnostic, DiagnosticCode, ToDiagnostics};
use sce_build::forge::model::ForgeKind;
use sce_build::forge::static_js::{lower_algorithm_document, lower_file_set};
use sce_build::generator::Language;
use sce_build::{compile_forge_file, ForgeCompileOptions};

/// The algorithm `probe_increment`, which returns its `uint8` parameter plus
/// one, `may-fail` or not, written into a scratch directory; what the
/// Interpreter's lowering of it answers, as the code of the refusal and the
/// file it is located in, or the installed text.
fn lowered(may_fail: bool) -> Result<String, (DiagnosticCode, String, String)> {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let fail = if may_fail { r#" may-fail="true""# } else { "" };
    let text = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" sce:kind="algorithm" name="probe_increment" version="1.0">
  <sce:signature>
    <sce:param name="n" type="uint8"/>
    <sce:return type="uint8"{fail}/>
  </sce:signature>
  <sce:body>
    <sce:return expr="n + 1"/>
  </sce:body>
</scxml>
"#
    );
    let path = dir.path().join("probe_increment.scxml");
    std::fs::write(&path, text).expect("write the probe");
    lower_algorithm_document(path.to_str().expect("a utf-8 path"))
        .map(|lowered| lowered.install)
        .map_err(|refusal| {
            let record = refusal.error.to_diagnostics().remove(0);
            (
                record.code,
                refusal.location.file.clone(),
                refusal.error.to_string(),
            )
        })
}

/// Pinned by the call of `judge_algorithm_body` in `static_js_algorithm::judge`:
/// without it the body is lowered to a function whose checked addition throws
/// where a backend refused the document.
#[test]
fn an_undeclared_integer_failure_is_refused_as_every_backend_refuses_it() {
    let (code, file, why) = lowered(false).expect_err("`n + 1` may overflow a uint8");
    assert!(
        matches!(code, DiagnosticCode::AlgorithmUndeclaredIntegerFailure),
        "{code:?}: {why}"
    );
    assert!(file.ends_with("probe_increment.scxml"), "{file}: {why}");
    // Declared, the failure is the function's to throw where it runs.
    let installed = lowered(true).unwrap_or_else(|(code, _, why)| panic!("{code:?}: {why}"));
    assert!(
        installed.contains("$SceStatic.algorithms.probe_increment = function (n) { "),
        "{installed}"
    );
}

/// A document of the forge kind `kind` named `name`, its root holding
/// `attributes` and the document `content`.
fn document(kind: &str, name: &str, attributes: &str, content: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="{kind}" name="{name}"{attributes}>
{content}
</scxml>
"#
    )
}

/// An algorithm `name` of the signature `params` and `returns`, its body `body`.
fn algorithm(name: &str, imports: &str, params: &str, returns: &str, body: &str) -> String {
    let content = format!(
        "{imports}
  <sce:signature>
    {params}
    <sce:return {returns}/>
  </sce:signature>
  <sce:body>
{body}
  </sce:body>"
    );
    document("algorithm", name, "", &content)
}

/// What the probes import, by alias: the record `Page` of a number and a text of at
/// most four bytes, the record `Note` of a number, the union `Shape` of a page or
/// nothing with its tag `Tag`, the algorithm `halved` of a number and `listed`,
/// which returns a list.
const IMPORTS: &str = r#"  <sce:import kind="event-schema" src="probe_page.scxml" as="Page"/>
  <sce:import kind="event-schema" src="probe_note.scxml" as="Note"/>
  <sce:import kind="enum" src="probe_tag.scxml" as="Tag"/>
  <sce:import kind="union" src="probe_shape.scxml" as="Shape"/>
  <sce:import kind="algorithm" src="probe_halved.scxml" as="halved"/>
  <sce:import kind="algorithm" src="probe_listed.scxml" as="listed"/>"#;

/// The parameters of every probe.
const PARAMS: &str = r#"<sce:param name="n" type="uint32"/>
    <sce:param name="page" type="record:Page"/>
    <sce:param name="note" type="record:Note"/>
    <sce:param name="shape" type="union:Shape"/>"#;

/// Writes what [`IMPORTS`] names into `dir`.
fn write_imports(dir: &Path) {
    let number = r#"<sce:param name="n" type="uint32"/>"#;
    let documents = [
        (
            "probe_page",
            document(
                "event-schema",
                "probe_page",
                r#" sce:event-name="probe.page""#,
                r#"  <datamodel>
    <data id="count" sce:type="uint32" sce:direction="in"/>
    <data id="label" sce:type="string[4]" sce:direction="in"/>
  </datamodel>"#,
            ),
        ),
        (
            "probe_note",
            document(
                "event-schema",
                "probe_note",
                r#" sce:event-name="probe.note""#,
                r#"  <datamodel>
    <data id="count" sce:type="uint32" sce:direction="in"/>
  </datamodel>"#,
            ),
        ),
        (
            "probe_tag",
            document(
                "enum",
                "probe_tag",
                r#" sce:underlying-type="uint8""#,
                r#"  <datamodel>
    <data id="variants">
      <sce:variant name="dot" value="0"/>
      <sce:variant name="sheet" value="1"/>
    </data>
  </datamodel>"#,
            ),
        ),
        (
            "probe_shape",
            document(
                "union",
                "probe_shape",
                "",
                r#"  <sce:import kind="enum" src="probe_tag.scxml" as="Tag"/>
  <sce:import kind="event-schema" src="probe_page.scxml" as="Page"/>
  <datamodel>
    <data id="kind" sce:type="enum:Tag">
      <sce:case variant="dot"/>
      <sce:case variant="sheet" record="Page"/>
    </data>
  </datamodel>"#,
            ),
        ),
        (
            "probe_halved",
            algorithm(
                "probe_halved",
                "",
                number,
                r#"type="uint32""#,
                r#"    <sce:return expr="n / 2"/>"#,
            ),
        ),
        (
            "probe_listed",
            algorithm(
                "probe_listed",
                "",
                number,
                r#"type="list&lt;uint32&gt;[4]" may-fail="true""#,
                r#"    <sce:var name="out" type="list&lt;uint32&gt;[4]"/>
    <sce:append target="out" expr="n"/>
    <sce:return expr="out"/>"#,
            ),
        ),
    ];
    for (name, text) in documents {
        std::fs::write(dir.join(format!("{name}.scxml")), text).expect("write a document");
    }
}

/// One thing a statement gets wrong.
struct Fault {
    what: &'static str,
    returns: &'static str,
    /// The body, `{it}` where it is right or wrong.
    body: &'static str,
    right: &'static str,
    wrong: &'static str,
    /// The code of the refusal, and what of the document it names.
    code: DiagnosticCode,
    names: &'static str,
}

/// The return of a number.
const NUMBER: &str = r#"type="uint32" may-fail="true""#;

/// What a statement gets wrong that no judge before the lowering refuses, one of
/// each refusal the lowering of a statement makes.
const FAULTS: &[Fault] = &[
    Fault {
        what: "a name nothing declares",
        returns: NUMBER,
        body: r#"    <sce:return expr="n + {it}"/>"#,
        right: "n",
        wrong: "missing",
        code: DiagnosticCode::ExpressionUnknownIdentifier,
        names: "missing",
    },
    Fault {
        what: "a value of another type than its local",
        returns: NUMBER,
        body: r#"    <sce:var name="held" type="uint32" init="{it}"/>
    <sce:return expr="held"/>"#,
        right: "n",
        wrong: "'one'",
        code: DiagnosticCode::ExpressionTypeMismatch,
        names: "'one'",
    },
    Fault {
        what: "a read of a field its record does not declare",
        returns: NUMBER,
        body: r#"    <sce:return expr="{it}"/>"#,
        right: "page.count",
        wrong: "page.missing",
        code: DiagnosticCode::ExpressionUnknownMember,
        names: "page.missing",
    },
    Fault {
        what: "a write to a field its record does not declare",
        returns: NUMBER,
        body: r#"    <sce:var name="held" type="record:Note">
      <sce:set name="count" expr="n"/>
    </sce:var>
    <sce:assign target="{it}" expr="1"/>
    <sce:return expr="held.count"/>"#,
        right: "held.count",
        wrong: "held.missing",
        code: DiagnosticCode::ExpressionUnknownMember,
        names: "held.missing",
    },
    Fault {
        what: "a record assigned whole",
        returns: NUMBER,
        body: r#"    <sce:var name="held" type="record:Note">
      <sce:set name="count" expr="n"/>
    </sce:var>
    <sce:assign target="{it}" expr="note.count"/>
    <sce:return expr="held.count"/>"#,
        right: "held.count",
        wrong: "held",
        code: DiagnosticCode::ExpressionUnsupportedConstruct,
        names: "held",
    },
    Fault {
        what: "a record local built without a field of its record",
        returns: NUMBER,
        body: r#"    <sce:var name="held" type="{it}">
      <sce:set name="count" expr="n"/>
    </sce:var>
    <sce:return expr="held.count"/>"#,
        right: "record:Note",
        wrong: "record:Page",
        code: DiagnosticCode::ValidationAttributeRuleViolated,
        names: "held",
    },
    Fault {
        what: "a text past the bound of the field it is written to",
        returns: NUMBER,
        body: r#"    <sce:var name="held" type="record:Page">
      <sce:set name="count" expr="n"/>
      <sce:set name="label" expr="{it}"/>
    </sce:var>
    <sce:return expr="held.count"/>"#,
        right: "'four'",
        wrong: "'longer'",
        code: DiagnosticCode::ExpressionTypeMismatch,
        names: "'longer'",
    },
    Fault {
        what: "an append to no buffer",
        returns: NUMBER,
        body: r#"    <sce:var name="held" type="uint32" init="0"/>
    <sce:var name="out" type="list&lt;uint32&gt;[4]"/>
    <sce:append target="{it}" expr="n"/>
    <sce:return expr="len(out) + held"/>"#,
        right: "out",
        wrong: "held",
        code: DiagnosticCode::AlgorithmAppendTargetNotBuffer,
        names: "held",
    },
    Fault {
        what: "a truth value appended to a byte string",
        returns: r#"type="bytes[4]" may-fail="true""#,
        body: r#"    <sce:var name="out" type="bytes[4]"/>
    <sce:append target="out" expr="{it}"/>
    <sce:return expr="out"/>"#,
        right: "'a'",
        wrong: "n === 1",
        code: DiagnosticCode::AlgorithmAppendTypeMismatch,
        names: "n === 1",
    },
    Fault {
        what: "a truth value appended to a text",
        returns: r#"type="string[4]" may-fail="true""#,
        body: r#"    <sce:var name="out" type="string[4]"/>
    <sce:append target="out" expr="{it}"/>
    <sce:return expr="out"/>"#,
        right: "'a'",
        wrong: "n === 1",
        code: DiagnosticCode::AlgorithmAppendTypeMismatch,
        names: "n === 1",
    },
    Fault {
        what: "a record of another schema appended",
        returns: NUMBER,
        body: r#"    <sce:var name="out" type="list&lt;record:Page&gt;[4]"/>
    <sce:append target="out" expr="{it}"/>
    <sce:return expr="len(out)"/>"#,
        right: "page",
        wrong: "note",
        code: DiagnosticCode::ExpressionUnsupportedConstruct,
        names: "note",
    },
    Fault {
        what: "a record appended to a list of unions",
        returns: NUMBER,
        body: r#"    <sce:var name="out" type="list&lt;union:Shape&gt;[4]"/>
    <sce:append target="out" expr="{it}"/>
    <sce:return expr="len(out)"/>"#,
        right: "shape",
        wrong: "page",
        code: DiagnosticCode::ExpressionUnsupportedConstruct,
        names: "page",
    },
    Fault {
        what: "a walk of a number",
        returns: NUMBER,
        body: r#"    <sce:var name="out" type="list&lt;uint32&gt;[4]"/>
    <sce:append target="out" expr="n"/>
    <sce:foreach item="each" in="{it}">
      <sce:if cond="each &gt; 3">
        <sce:return expr="each"/>
      </sce:if>
    </sce:foreach>
    <sce:return expr="0"/>"#,
        right: "out",
        wrong: "n",
        code: DiagnosticCode::AlgorithmForeachSourceNotIterable,
        names: "n",
    },
    Fault {
        what: "a call statement of another number of arguments",
        returns: NUMBER,
        body: r#"    <sce:call target="halved" args="{it}"/>
    <sce:return expr="n"/>"#,
        right: "n",
        wrong: "n, n",
        code: DiagnosticCode::AlgorithmCallArgCountMismatch,
        names: "n, n",
    },
    Fault {
        what: "a call statement of a name nothing declares",
        returns: NUMBER,
        body: r#"    <sce:call target="{it}" args="n"/>
    <sce:return expr="n"/>"#,
        right: "halved",
        wrong: "missing",
        code: DiagnosticCode::AlgorithmCallTargetUnknown,
        names: "missing",
    },
    Fault {
        what: "a name nothing declares, handed to a call statement",
        returns: NUMBER,
        body: r#"    <sce:call target="halved" args="{it}"/>
    <sce:return expr="n"/>"#,
        right: "n",
        wrong: "missing",
        code: DiagnosticCode::ExpressionUnknownIdentifier,
        names: "missing",
    },
    Fault {
        what: "a name nothing declares, handed to the call a list is taken whole from",
        returns: NUMBER,
        body: r#"    <sce:var name="out" type="list&lt;uint32&gt;[4]"/>
    <sce:assign target="out" expr="listed({it})"/>
    <sce:return expr="len(out)"/>"#,
        right: "n",
        wrong: "missing",
        code: DiagnosticCode::ExpressionUnknownIdentifier,
        names: "missing",
    },
    Fault {
        what: "a value returned where a record is",
        returns: r#"type="record:Page""#,
        body: r#"    <sce:return expr="{it}"/>"#,
        right: "page",
        wrong: "note",
        code: DiagnosticCode::ExpressionUnsupportedConstruct,
        names: "note",
    },
    Fault {
        what: "a text returned beside the buffer the body builds it in",
        returns: r#"type="string[4]" may-fail="true""#,
        body: r#"    <sce:var name="out" type="string[4]"/>
    <sce:append target="out" expr="'a'"/>
    <sce:if cond="n &gt; 1">
      <sce:return expr="{it}"/>
    </sce:if>
    <sce:return expr="out"/>"#,
        right: "out",
        wrong: "'b'",
        code: DiagnosticCode::ExpressionUnsupportedConstruct,
        names: "'b'",
    },
    Fault {
        what: "a map returned that is not the body's own",
        returns: r#"type="map&lt;uint32, uint32&gt;[4]" may-fail="true""#,
        body: r#"    <sce:var name="out" type="map&lt;uint32, uint32&gt;[4]"/>
    <sce:put target="out" key="n" expr="n"/>
    <sce:return expr="{it}"/>"#,
        right: "out",
        wrong: "n",
        code: DiagnosticCode::ExpressionUnsupportedConstruct,
        names: "n",
    },
];

/// What a route tells an author of a document it refuses: the code, the words, what
/// of the document is wrong and the place it stands at.
#[derive(Debug, PartialEq)]
struct Told {
    code: DiagnosticCode,
    message: String,
    actual: Option<String>,
    line: Option<u32>,
    col: Option<u32>,
}

impl Told {
    fn of(record: Diagnostic) -> Self {
        let at = record.location;
        Told {
            code: record.code,
            message: record.message,
            actual: record.actual,
            line: at.as_ref().and_then(|at| at.line),
            col: at.as_ref().and_then(|at| at.col),
        }
    }
}

/// What the lane of `language` tells of the document at `path`, or the Interpreter
/// where there is none; `None` where it takes the document.
fn told(path: &Path, language: Option<Language>) -> Option<Told> {
    let refusal = match language {
        Some(language) => {
            let options = ForgeCompileOptions {
                go_module_prefix: Some("example.com/probe".to_string()),
                ..ForgeCompileOptions::default()
            };
            compile_forge_file(path, language, &[], &options).err()
        }
        None => lower_algorithm_document(path.to_str().expect("a utf-8 path")).err(),
    }?;
    Some(Told::of(refusal.to_diagnostics().remove(0)))
}

/// Each fault of [`FAULTS`] is told by the Interpreter as by every lane that takes
/// the body with the fault repaired: the same code, words, text and place. Red with
/// a statement of `static_js_algorithm.rs` that wraps what it is refused as in a
/// refusal of its own, or that lowers what every lane refuses.
#[test]
fn what_a_statement_gets_wrong_is_told_as_every_backend_tells_it() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    write_imports(dir.path());
    let path = dir.path().join("probe.scxml");
    let write = |fault: &Fault, it: &str| {
        let body = fault.body.replace("{it}", it);
        let text = algorithm("probe", IMPORTS, PARAMS, fault.returns, &body);
        std::fs::write(&path, &text).expect("write the probe");
        text
    };
    let mut wrong = Vec::new();
    for fault in FAULTS {
        write(fault, fault.right);
        let lanes: Vec<Language> = emitting_in_part(ForgeKind::Algorithm)
            .filter(|language| told(&path, Some(*language)).is_none())
            .collect();
        if !lanes.contains(&Language::Rust) {
            let why = told(&path, Some(Language::Rust));
            wrong.push(format!(
                "{}: repaired, Rust refuses it: {why:?}",
                fault.what
            ));
            continue;
        }
        if let Some(why) = told(&path, None) {
            wrong.push(format!("{}: repaired, it is refused: {why:?}", fault.what));
            continue;
        }
        let text = write(fault, fault.wrong);
        let Some(interpreted) = told(&path, None) else {
            wrong.push(format!("{}: is lowered", fault.what));
            continue;
        };
        let named = interpreted.line.and_then(|line| {
            let row = text.lines().nth(line as usize - 1)?;
            row.get(interpreted.col? as usize - 1..)
        });
        // The number of arguments a call hands is counted in the words, and quoted
        // from the document by no lane.
        let quoted =
            (fault.code != DiagnosticCode::AlgorithmCallArgCountMismatch).then_some(fault.names);
        if interpreted.code != fault.code
            || interpreted.actual.as_deref() != quoted
            || !named.is_some_and(|rest| rest.starts_with(fault.names))
        {
            wrong.push(format!("{}: {interpreted:?}, at {named:?}", fault.what));
        }
        for language in lanes {
            let lane = told(&path, Some(language));
            if lane.as_ref() != Some(&interpreted) {
                wrong.push(format!(
                    "{}: {language:?} tells {lane:?}, the Interpreter {interpreted:?}",
                    fault.what
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// What ECMAScript has no lowering for is no fault of the document: a record that
/// holds a list, which Rust takes, is told as a lack, where the parameter names the
/// record, in words that name the backends that hold one and no other backend. Red
/// where the words are of the language the Interpreter reads the imports in.
#[test]
fn what_the_interpreter_alone_lacks_is_told_as_its_own() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    std::fs::write(
        dir.path().join("probe_order.scxml"),
        document(
            "event-schema",
            "probe_order",
            r#" sce:event-name="probe.order""#,
            r#"  <datamodel>
    <data id="lines" sce:type="list&lt;uint32&gt;[4]" sce:direction="in"/>
  </datamodel>"#,
        ),
    )
    .expect("write the record");
    let path = dir.path().join("probe.scxml");
    let text = algorithm(
        "probe",
        r#"  <sce:import kind="event-schema" src="probe_order.scxml" as="Order"/>"#,
        r#"<sce:param name="order" type="record:Order"/>"#,
        r#"type="uint32""#,
        r#"    <sce:foreach item="each" in="order.lines">
      <sce:if cond="each &gt; 3">
        <sce:return expr="each"/>
      </sce:if>
    </sce:foreach>
    <sce:return expr="0"/>"#,
    );
    let named_at = text
        .lines()
        .position(|row| row.contains("record:Order"))
        .map(|row| row as u32 + 1);
    std::fs::write(&path, text).expect("write the probe");
    assert_eq!(told(&path, Some(Language::Rust)), None);
    let interpreted = told(&path, None).expect("the Interpreter holds no list of a record");
    assert_eq!(
        (interpreted.code, interpreted.line),
        (DiagnosticCode::GenerateUnsupportedFeature, named_at),
        "{}",
        interpreted.message
    );
    assert!(
        interpreted.message.contains("the field `lines`"),
        "{}",
        interpreted.message
    );
    for language in Language::ALL {
        assert_eq!(
            interpreted
                .message
                .split(|c: char| !c.is_ascii_alphanumeric())
                .any(|word| word == language.canonical_name()),
            *language == Language::Rust,
            "{language:?}: {}",
            interpreted.message
        );
    }
}

/// A decimal is a type ECMAScript has no number for (docs/adr/0162, D12), which
/// the lowering says and no judge of the document: a statechart that holds none
/// and calls an algorithm that does is refused where it calls it, and the
/// algorithm's own document, which another lane takes, is told of no fault. Red
/// where the refusal is a judgement of the algorithm, or stands in its document.
#[test]
fn a_decimal_an_algorithm_holds_is_refused_where_the_interpreter_calls_it() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let path = dir.path().join("probe_tenths.scxml");
    std::fs::write(
        &path,
        algorithm(
            "probe_tenths",
            "",
            r#"<sce:param name="n" type="uint8"/>"#,
            r#"type="bool" may-fail="true""#,
            r#"    <sce:var name="held" type="decimal(4, 1)" init="n"/>
    <sce:return expr="held &gt; 2.5"/>"#,
        ),
    )
    .expect("write the algorithm");
    assert_eq!(told(&path, Some(Language::Rust)), None);
    let caller = dir.path().join("probe_caller.scxml");
    std::fs::write(
        &caller,
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="sce-static" name="probe_caller" initial="open">
  <sce:import kind="algorithm" src="probe_tenths.scxml" as="Past"/>
  <datamodel>
    <data id="n" sce:type="uint8" expr="3"/>
    <data id="past" sce:type="bool" expr="false"/>
  </datamodel>
  <state id="open">
    <transition event="go" type="internal">
      <assign location="past" expr="Past(n)"/>
    </transition>
  </state>
</scxml>
"#,
    )
    .expect("write the statechart");
    let refusal = lower_file_set(caller.to_str().expect("a utf-8 path"), Vec::new())
        .expect_err("ECMAScript has no decimal");
    let why = refusal.error.to_string();
    let record = refusal.error.to_diagnostics().remove(0);
    assert!(
        matches!(record.code, DiagnosticCode::GenerateUnsupportedFeature),
        "{:?}: {why}",
        record.code
    );
    assert!(why.contains("decimal(4, 1)"), "{why}");
    assert!(
        refusal.location.file.ends_with("probe_caller.scxml"),
        "{}: {why}",
        refusal.location.file
    );
}
