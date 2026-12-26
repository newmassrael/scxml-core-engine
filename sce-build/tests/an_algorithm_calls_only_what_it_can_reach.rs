// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! An expression of an algorithm calls only what the algorithm can reach: the
//! names of the forge expression layer and the algorithms and codecs the document
//! imports (docs/SCE_ACCEPTED_SUBSET.md §3.4.1). A call of any other name is
//! refused as `expression/unsupported-builtin`, and a read of a name nothing
//! declares as `expression/unknown-identifier`, at the name, wherever in the body the
//! expression stands and however deep the name stands in it, by every route alike.
//!
//! # What was wrong
//!
//! Every forge kind but this one closed its scope over calls and names alike. The
//! context an algorithm's body is typed in was built apart from theirs and closed
//! over names alone, so `thirded(n)` beside no such import was generated with exit 0
//! in every language, as a call of a function nothing defines: a compile error in
//! the compiled ones, and a `NameError` in Python the first time the line ran. The
//! statement form, `<sce:call target="thirded"/>`, was refused all along.
//!
//! Each row is generated first with a callee the document declares in the call's
//! place. A route that takes the document so has no other reason to refuse it.
//!
//! The name is judged before anything else of the body
//! (`forge::algorithm_names`). A rule of types asked first said of an undeclared
//! call appended to a text that its type is unknown; a backend asked first said of
//! an import it does not lower that it does not, where the body calls that import
//! as a function no backend has; and the Interpreter handed the refusal on inside
//! one of its own, `generate/unsupported-feature` of the whole body.

use std::path::Path;

use sce_build::forge::codegen_matrix::emitting_in_part;
use sce_build::forge::diagnostic::{Diagnostic, DiagnosticCode, Fix, ToDiagnostics};
use sce_build::forge::model::ForgeKind;
use sce_build::forge::static_js::lower_algorithm_document;
use sce_build::generator::Language;
use sce_build::{compile_forge_file, ForgeCompileOptions};

/// The name of the call no document declares.
const UNDECLARED: &str = "thirded";

/// The name of the value no document declares.
const UNHEARD: &str = "unheard";

/// A name a probe writes that names nothing there.
struct Fault<'n> {
    name: &'n str,
    /// The name as the probe writes it, which stands on one row.
    written: String,
    code: DiagnosticCode,
}

impl<'n> Fault<'n> {
    /// A call of `name` by an expression.
    fn called(name: &'n str) -> Self {
        Fault {
            name,
            written: format!("{name}("),
            code: DiagnosticCode::ExpressionUnsupportedBuiltin,
        }
    }

    /// A read of `name` by an expression.
    fn read(name: &'n str) -> Self {
        Fault {
            name,
            written: name.to_string(),
            code: DiagnosticCode::ExpressionUnknownIdentifier,
        }
    }

    /// A call of `name` by the statement form.
    fn targeted(name: &'n str) -> Self {
        Fault {
            name,
            written: format!("target=\"{name}\""),
            code: DiagnosticCode::AlgorithmCallTargetUnknown,
        }
    }

    /// What is wrong with `refusal` as the refusal of `text` for this fault:
    /// nothing when it names the name, where the probe writes it.
    fn misplaced(&self, refusal: Option<&Diagnostic>, text: &str) -> Option<String> {
        let Some(refusal) = refusal else {
            return Some("is generated".to_string());
        };
        let row = text
            .lines()
            .position(|line| line.contains(&self.written))
            .map(|index| index as u32 + 1);
        let line = refusal.location.as_ref().and_then(|at| at.line);
        let col = refusal.location.as_ref().and_then(|at| at.col);
        // What stands on that row from the column on, which begins with the name.
        let at_the_name = line
            .zip(col)
            .and_then(|(line, col)| {
                let written = text.lines().nth(line as usize - 1)?;
                Some(written.chars().skip(col as usize - 1).collect::<String>())
            })
            .is_some_and(|written| written.starts_with(self.name));
        if refusal.code != self.code
            || refusal.actual.as_deref() != Some(self.name)
            || line != row
            || !at_the_name
        {
            return Some(format!(
                "is refused as {} of {:?} at {line:?}:{col:?}, not as {} of `{}` at row {row:?}: {}",
                refusal.code.as_str(),
                refusal.actual,
                self.code.as_str(),
                self.name,
                refusal.message
            ));
        }
        None
    }
}

/// A document of the forge kind `kind` named `name`, holding `content`.
fn document(kind: &str, name: &str, content: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="{kind}" name="{name}"{attributes}>
{content}
</scxml>
"#,
        attributes = match kind {
            "enum" => r#" sce:underlying-type="uint8""#,
            "event-schema" => r#" sce:event-name="probe.page""#,
            _ => "",
        }
    )
}

/// An algorithm `name` that takes `params` and returns `returns`, its body `body`.
fn algorithm(name: &str, imports: &str, params: &str, returns: &str, body: &str) -> String {
    document(
        "algorithm",
        name,
        &format!(
            "{imports}
  <sce:signature>
{params}
    <sce:return {returns}/>
  </sce:signature>
  <sce:body>
{body}
  </sce:body>"
        ),
    )
}

/// The number every probe takes.
const N: &str = r#"    <sce:param name="n" type="uint32"/>"#;

/// What a probe imports, each written beside it: the algorithm `halved` of a
/// number, the algorithms that return a record, a list and a text whole, a record,
/// and a union of it with its tag.
fn write_imports(dir: &Path) {
    let page = r#"  <sce:import kind="event-schema" src="probe_page.scxml" as="Page"/>"#;
    let documents = [
        (
            "probe_halved",
            algorithm(
                "probe_halved",
                "",
                N,
                r#"type="uint32""#,
                r#"    <sce:return expr="n / 2"/>"#,
            ),
        ),
        (
            "probe_kept",
            algorithm(
                "probe_kept",
                page,
                r#"    <sce:param name="page" type="record:Page"/>"#,
                r#"type="record:Page""#,
                r#"    <sce:return expr="page"/>"#,
            ),
        ),
        (
            "probe_listed",
            algorithm(
                "probe_listed",
                "",
                N,
                r#"type="list&lt;uint32&gt;[4]" may-fail="true""#,
                r#"    <sce:var name="out" type="list&lt;uint32&gt;[4]"/>
    <sce:append target="out" expr="n"/>
    <sce:return expr="out"/>"#,
            ),
        ),
        (
            "probe_named",
            algorithm(
                "probe_named",
                "",
                N,
                r#"type="string[8]""#,
                r#"    <sce:if cond="n &gt; 1"><sce:return expr="'some'"/></sce:if>
    <sce:return expr="'none'"/>"#,
            ),
        ),
        (
            "probe_scaled",
            document(
                "transform",
                "probe_scaled",
                r#"  <datamodel>
    <data id="level" sce:type="uint32" sce:direction="in"/>
    <data id="scaled" sce:type="uint32" sce:direction="out" expr="level / 2"/>
  </datamodel>"#,
            ),
        ),
        (
            "probe_page",
            document(
                "event-schema",
                "probe_page",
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
    ];
    for (name, text) in documents {
        std::fs::write(dir.join(format!("{name}.scxml")), text).expect("write a document");
    }
}

/// A route an algorithm takes to code: a lane that generates it, or the
/// Interpreter's lowering of it.
#[derive(Clone, Copy, Debug)]
enum Route {
    Lane(Language),
    Interpreter,
}

/// Every route.
fn routes() -> Vec<Route> {
    emitting_in_part(ForgeKind::Algorithm)
        .map(Route::Lane)
        .chain(std::iter::once(Route::Interpreter))
        .collect()
}

/// A directory that holds what a probe imports, and the probe asked of last.
struct Workspace {
    dir: tempfile::TempDir,
}

impl Workspace {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("a scratch directory");
        write_imports(dir.path());
        Workspace { dir }
    }

    /// The first refusal of `text` on `route`, or `None` where the route takes it.
    fn refused(&self, text: &str, route: Route) -> Option<Diagnostic> {
        let path = self.dir.path().join("probe.scxml");
        std::fs::write(&path, text).expect("write the probe");
        let refusal = match route {
            Route::Lane(language) => {
                let options = ForgeCompileOptions {
                    go_module_prefix: Some("example.com/probe".to_string()),
                    ..ForgeCompileOptions::default()
                };
                compile_forge_file(&path, language, &[], &options).err()
            }
            Route::Interpreter => {
                lower_algorithm_document(path.to_str().expect("a utf-8 path")).err()
            }
        };
        refusal.map(|refusal| refusal.to_diagnostics().remove(0))
    }
}

/// A place an expression stands in a body.
struct Place {
    /// What stands there, for a failure to name.
    stands: &'static str,
    imports: &'static str,
    params: &'static str,
    /// The body, the `uint32` that stands there written `{value}`.
    body: &'static str,
}

/// The import of the record.
const PAGE: &str = r#"  <sce:import kind="event-schema" src="probe_page.scxml" as="Page"/>"#;

/// The imports of the union: itself, its tag, and the record of its case.
const SHAPE: &str = r#"  <sce:import kind="event-schema" src="probe_page.scxml" as="Page"/>
  <sce:import kind="enum" src="probe_tag.scxml" as="Tag"/>
  <sce:import kind="union" src="probe_shape.scxml" as="Shape"/>"#;

/// Every place of a body that holds an expression.
const PLACES: &[Place] = &[
    Place {
        stands: "the value returned",
        imports: "",
        params: "",
        body: r#"    <sce:return expr="{value}"/>"#,
    },
    Place {
        stands: "the init of a local",
        imports: "",
        params: "",
        body: r#"    <sce:var name="held" type="uint32" init="{value}"/>
    <sce:return expr="held"/>"#,
    },
    Place {
        stands: "the value assigned",
        imports: "",
        params: "",
        body: r#"    <sce:var name="held" type="uint32" init="0"/>
    <sce:assign target="held" expr="{value}"/>
    <sce:return expr="held"/>"#,
    },
    Place {
        stands: "the condition of a branch",
        imports: "",
        params: "",
        body: r#"    <sce:if cond="({value}) &gt; 1">
      <sce:return expr="1"/>
    </sce:if>
    <sce:return expr="0"/>"#,
    },
    Place {
        stands: "a statement of a branch's other side",
        imports: "",
        params: "",
        body: r#"    <sce:var name="held" type="uint32" init="0"/>
    <sce:if cond="n &gt; 1">
      <sce:assign target="held" expr="1"/>
      <sce:else>
        <sce:assign target="held" expr="{value}"/>
      </sce:else>
    </sce:if>
    <sce:return expr="held"/>"#,
    },
    Place {
        stands: "the condition of a loop",
        imports: "",
        params: "",
        body: r#"    <sce:var name="held" type="uint32" init="0"/>
    <sce:while cond="held &lt; 2 &amp;&amp; ({value}) &gt; 1" max-iter="2">
      <sce:assign target="held" expr="held + 1"/>
    </sce:while>
    <sce:return expr="held"/>"#,
    },
    Place {
        stands: "a statement of a walk",
        imports: "",
        params: r#"    <sce:param name="numbers" type="list&lt;uint32&gt;[4]"/>"#,
        body: r#"    <sce:foreach item="each" in="numbers">
      <sce:if cond="each &gt; n">
        <sce:return expr="{value}"/>
      </sce:if>
    </sce:foreach>
    <sce:return expr="n"/>"#,
    },
    Place {
        stands: "the condition required",
        imports: "",
        params: "",
        body: r#"    <sce:require cond="({value}) &gt; 1"/>
    <sce:return expr="n"/>"#,
    },
    Place {
        stands: "the element appended",
        imports: "",
        params: "",
        body: r#"    <sce:var name="out" type="list&lt;uint32&gt;[4]"/>
    <sce:append target="out" expr="{value}"/>
    <sce:return expr="len(out)"/>"#,
    },
    Place {
        stands: "an index",
        imports: "",
        params: r#"    <sce:param name="numbers" type="list&lt;uint32&gt;[4]"/>"#,
        body: r#"    <sce:return expr="numbers[{value}]"/>"#,
    },
    Place {
        stands: "an argument of a call",
        imports: "",
        params: "",
        body: r#"    <sce:return expr="halved({value})"/>"#,
    },
    Place {
        stands: "an argument of a call statement",
        imports: "",
        params: "",
        body: r#"    <sce:call target="halved" args="{value}"/>
    <sce:return expr="n"/>"#,
    },
    Place {
        stands: "a field of a record local",
        imports: PAGE,
        params: "",
        body: r#"    <sce:var name="held" type="record:Page">
      <sce:set name="count" expr="{value}"/>
    </sce:var>
    <sce:return expr="held.count"/>"#,
    },
    Place {
        stands: "a field of a union local",
        imports: SHAPE,
        params: "",
        body: r#"    <sce:var name="held" type="union:Shape">
      <sce:set name="kind" expr="Tag.sheet"/>
      <sce:set name="count" expr="{value}"/>
    </sce:var>
    <sce:if cond="held.kind === Tag.sheet">
      <sce:return expr="held.count"/>
    </sce:if>
    <sce:return expr="n"/>"#,
    },
    Place {
        stands: "the index of an element copied whole",
        imports: SHAPE,
        params: r#"    <sce:param name="shapes" type="list&lt;union:Shape&gt;[4]"/>"#,
        body: r#"    <sce:var name="held" type="union:Shape" init="shapes[{value}]"/>
    <sce:if cond="held.kind === Tag.sheet">
      <sce:return expr="held.count"/>
    </sce:if>
    <sce:return expr="n"/>"#,
    },
    Place {
        stands: "the key of an entry put",
        imports: "",
        params: "",
        body: r#"    <sce:var name="table" type="map&lt;uint32, uint32&gt;[8]"/>
    <sce:put target="table" key="{value}" expr="n"/>
    <sce:return expr="len(table)"/>"#,
    },
    Place {
        stands: "the value of an entry put",
        imports: "",
        params: "",
        body: r#"    <sce:var name="table" type="map&lt;uint32, uint32&gt;[8]"/>
    <sce:put target="table" key="n" expr="{value}"/>
    <sce:return expr="len(table)"/>"#,
    },
    Place {
        stands: "the key of an entry removed",
        imports: "",
        params: "",
        body: r#"    <sce:var name="table" type="map&lt;uint32, uint32&gt;[8]"/>
    <sce:put target="table" key="n" expr="n"/>
    <sce:remove target="table" key="{value}"/>
    <sce:return expr="len(table)"/>"#,
    },
    Place {
        stands: "the key asked for",
        imports: "",
        params: r#"    <sce:param name="table" type="map&lt;uint32, uint32&gt;[8]"/>"#,
        body: r#"    <sce:return expr="has(table, {value}) ? 1 : 0"/>"#,
    },
    Place {
        stands: "the roots of a search",
        imports: "",
        params: r#"    <sce:param name="lines" type="map&lt;uint32, uint32&gt;[8]"/>"#,
        body: r#"    <sce:var name="people" type="set&lt;uint32&gt;[16]"/>
    <sce:put target="people" key="n"/>
    <sce:var name="up" type="set&lt;uint32&gt;[16]"/>
    <sce:graph id="reporting" nodes="people" edges="lines" tail="key" head="row"/>
    <sce:reach graph="reporting" roots="{value}" reached="up"/>
    <sce:return expr="len(up)"/>"#,
    },
];

/// How `value` stands in a place: the whole of what stands there, held by a total
/// operation, and held by one branch of a choice.
fn forms(value: &str) -> [String; 3] {
    [
        value.to_string(),
        format!("max({value}, 1)"),
        format!("n &gt; 3 ? {value} : 1"),
    ]
}

/// A call and a read of a name nothing declares are refused at the name in every
/// place of a body that holds an expression, whole and inside another operation, on
/// every route that takes the same body where the name is declared, whether or not
/// the algorithm declares `may-fail`. Red for the call with the scope of an
/// algorithm's body left open over calls (`type_ctx::close_the_scope`), and for both
/// on the Interpreter and where a text is appended to with the names judged after the
/// types (`forge::algorithm_names`).
#[test]
fn a_name_nothing_declares_is_refused_wherever_it_stands() {
    let workspace = Workspace::new();
    let mut wrong = Vec::new();
    for place in PLACES {
        // What Rust refused of the body with its names declared, which says why
        // nothing was asked of the place where Rust took no form of it.
        let mut untaken = Some(String::new());
        for returns in [r#"type="uint32""#, r#"type="uint32" may-fail="true""#] {
            let probe = |value: &str| {
                algorithm(
                    "probe",
                    &format!(
                        r#"  <sce:import kind="algorithm" src="probe_halved.scxml" as="halved"/>
{}"#,
                        place.imports
                    ),
                    &format!("{N}\n{}", place.params),
                    returns,
                    &place.body.replace("{value}", value),
                )
            };
            for (declared, undeclared, fault) in [
                (
                    "halved(n)".to_string(),
                    format!("{UNDECLARED}(n)"),
                    Fault::called(UNDECLARED),
                ),
                ("n".to_string(), UNHEARD.to_string(), Fault::read(UNHEARD)),
            ] {
                for (declared, undeclared) in forms(&declared).iter().zip(&forms(&undeclared)) {
                    let (declared, undeclared) = (probe(declared), probe(undeclared));
                    for route in routes() {
                        let rust = matches!(route, Route::Lane(Language::Rust));
                        if let Some(refusal) = workspace.refused(&declared, route) {
                            if rust && untaken.is_some() {
                                untaken = Some(refusal.message);
                            }
                            continue;
                        }
                        if rust {
                            untaken = None;
                        }
                        let refusal = workspace.refused(&undeclared, route);
                        if let Some(what) = fault.misplaced(refusal.as_ref(), &undeclared) {
                            wrong.push(format!("{route:?}: {}: {what}", place.stands));
                        }
                    }
                }
            }
        }
        if let Some(why) = untaken {
            wrong.push(format!(
                "{}: Rust takes no body that holds it, so nothing was asked: {why}",
                place.stands
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A record, a list and a text are taken whole, each by a statement of its own that
/// reads the callee's signature, or the type of the value, before it takes it. What
/// nothing declares has neither to read, and is refused by its name there as
/// anywhere. Red with the scope of an algorithm's body left open over calls, and for
/// the text with the names judged after the types.
#[test]
fn a_value_taken_whole_of_a_name_nothing_declares_is_refused() {
    let workspace = Workspace::new();
    let called = |argument: &str| {
        (
            format!("{UNDECLARED}({argument})"),
            Fault::called(UNDECLARED),
        )
    };
    let mut wrong = Vec::new();
    for (callee, params, returns, body, argument, undeclared) in [
        (
            "kept",
            r#"    <sce:param name="page" type="record:Page"/>"#,
            r#"type="uint32" may-fail="true""#,
            r#"    <sce:var name="held" type="record:Page" init="{value}"/>
    <sce:return expr="held.count"/>"#,
            "page",
            vec![called("page")],
        ),
        (
            "listed",
            N,
            r#"type="uint32" may-fail="true""#,
            r#"    <sce:var name="out" type="list&lt;uint32&gt;[4]"/>
    <sce:assign target="out" expr="{value}"/>
    <sce:return expr="len(out)"/>"#,
            "n",
            vec![called("n")],
        ),
        (
            "named",
            N,
            r#"type="string[16]" may-fail="true""#,
            r#"    <sce:var name="out" type="string[16]"/>
    <sce:append target="out" expr="{value}"/>
    <sce:return expr="out"/>"#,
            "n",
            vec![called("n"), (UNHEARD.to_string(), Fault::read(UNHEARD))],
        ),
    ] {
        let probe = |value: &str| {
            algorithm(
                "probe",
                &format!(
                    r#"{PAGE}
  <sce:import kind="algorithm" src="probe_{callee}.scxml" as="{callee}"/>"#
                ),
                params,
                returns,
                &body.replace("{value}", value),
            )
        };
        let declared = probe(&format!("{callee}({argument})"));
        for route in routes() {
            if let Some(refusal) = workspace.refused(&declared, route) {
                if matches!(route, Route::Lane(Language::Rust)) {
                    wrong.push(format!("{route:?}: `{callee}`: {}", refusal.message));
                }
                continue;
            }
            for (value, fault) in &undeclared {
                let text = probe(value);
                let refusal = workspace.refused(&text, route);
                if let Some(what) = fault.misplaced(refusal.as_ref(), &text) {
                    wrong.push(format!("{route:?}: in place of `{callee}`: {what}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Of the documents a body imports, it calls an algorithm alone: a transform's alias
/// names a function no lane spells in an algorithm, so a call of it is refused at the
/// name, by an expression and by the statement form alike, and what may be called is
/// offered. No route says instead that it does not lower the import: the call is wrong
/// on every one of them, and each takes the document that calls the algorithm. Red
/// with the scope of an algorithm's body left open over calls, and on Swift, which
/// lowers no transform a body uses, with the names judged where each lane lowers.
#[test]
fn an_import_an_algorithm_cannot_call_is_refused_where_it_is_called() {
    let workspace = Workspace::new();
    let probe = |body: &str| {
        algorithm(
            "probe",
            r#"  <sce:import kind="algorithm" src="probe_halved.scxml" as="halved"/>
  <sce:import kind="transform" src="probe_scaled.scxml" as="scaled"/>"#,
            N,
            r#"type="uint32""#,
            body,
        )
    };
    let expression = |callee: &str| {
        probe(&format!(
            r#"    <sce:var name="held" type="uint32" init="halved(n)"/>
    <sce:return expr="max({callee}(n), held)"/>"#
        ))
    };
    let statement = |callee: &str| {
        probe(&format!(
            r#"    <sce:var name="held" type="uint32" init="halved(n)"/>
    <sce:call target="{callee}" args="n"/>
    <sce:return expr="held"/>"#
        ))
    };
    let mut wrong = Vec::new();
    for (declared, text, fault) in [
        (
            expression("halved"),
            expression("scaled"),
            Fault::called("scaled"),
        ),
        (
            statement("halved"),
            statement("scaled"),
            Fault::targeted("scaled"),
        ),
    ] {
        for route in routes() {
            if let Some(refusal) = workspace.refused(&declared, route) {
                wrong.push(format!(
                    "{route:?}: takes no such import: {}",
                    refusal.message
                ));
                continue;
            }
            let refusal = workspace.refused(&text, route);
            if let Some(what) = fault.misplaced(refusal.as_ref(), &text) {
                wrong.push(format!("{route:?}: {what}"));
                continue;
            }
            let offered = match refusal.and_then(|refusal| refusal.fix) {
                Some(Fix::ReplaceOneOf { candidates }) => candidates,
                _ => Vec::new(),
            };
            if !offered.iter().any(|name| name == "halved") {
                wrong.push(format!("{route:?}: does not offer `halved`: {offered:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
