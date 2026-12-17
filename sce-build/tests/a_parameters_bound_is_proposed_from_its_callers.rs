// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A parameter that states no bound is proposed the least bound every call of
//! a set of documents fits (docs/adr/0169, D9 and the amendment of
//! 2026-12-17, `sce-codegen param-bounds`): the most any call hands it, read
//! as the cost of the call reads the length of its argument, through a chain of
//! parameters handed on, from an algorithm's body and a statechart's content
//! alike. A parameter no call reaches has no proposal, and the census reads
//! with `algorithm/param-unbounded` deferred only while it reads.

use std::path::{Path, PathBuf};

use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::import_source::{imported, ImportFailure};
use sce_build::forge::param_bounds::{census, Census, Proposal, Reading, Unstated};
use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::DocumentLabel;
use tempfile::tempdir;

/// An algorithm `name` whose root holds `declarations`, whose signature holds
/// `signature` and whose body holds `body`.
fn algorithm(name: &str, declarations: &str, signature: &str, body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="algorithm" name="{name}">
{declarations}
  <sce:signature>
{signature}
  </sce:signature>
  <sce:body>
{body}
  </sce:body>
</scxml>
"#
    )
}

/// `probe_label`, whose one parameter `s` is a text that states no bound.
fn label() -> String {
    algorithm(
        "probe_label",
        "",
        r#"    <sce:param name="s" type="string"/>
    <sce:return type="bool"/>"#,
        r#"    <sce:return expr="s === 'ok'"/>"#,
    )
}

/// An algorithm `name` that imports `callee` as `alias` and hands it its
/// parameter `param` of `ty` in `body`.
fn caller(name: &str, callee: &str, alias: &str, param: &str, ty: &str, body: &str) -> String {
    algorithm(
        name,
        &format!(r#"  <sce:import kind="algorithm" src="{callee}.scxml" as="{alias}"/>"#),
        &format!(
            r#"    <sce:param name="{param}" type="{ty}"/>
    <sce:return type="bool"/>"#
        ),
        body,
    )
}

/// `documents` written into a directory of their own, each under its name.
fn written(documents: &[(&str, String)]) -> tempfile::TempDir {
    let dir = tempdir().expect("tempdir");
    for (name, text) in documents {
        std::fs::write(dir.path().join(name), text).unwrap_or_else(|e| panic!("{name}: {e}"));
    }
    dir
}

/// The census of `paths`, every document of which is read.
fn read_whole(paths: &[PathBuf]) -> Census {
    let census = census(paths, &[]);
    assert!(census.unread.is_empty(), "{:?}\n{census}", census.unread);
    census
}

/// The parameter `param` of `algorithm` the census lists.
fn listed<'c>(census: &'c Census, algorithm: &str, param: &str) -> &'c Unstated {
    census
        .parameters
        .iter()
        .find(|unstated| unstated.algorithm == algorithm && unstated.param == param)
        .unwrap_or_else(|| panic!("{algorithm}.{param} is not listed:\n{census}"))
}

/// The file name of each caller of `unstated`, its argument and its reading,
/// in the order of the file names.
fn calls_of(unstated: &Unstated) -> Vec<(String, String, Reading)> {
    let mut calls: Vec<(String, String, Reading)> = unstated
        .calls
        .iter()
        .map(|call| {
            let file = call
                .caller
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            (file, call.argument.clone(), call.reading.clone())
        })
        .collect();
    calls.sort_by(|a, b| a.0.cmp(&b.0));
    calls
}

/// Two calls hand `s` a text of at most 8 bytes and one of at most `title=24`:
/// the least bound both fit is 24, spelled by the limit that names it, so a
/// build that moves the limit moves the bound. Red where the join of the calls
/// takes the least of them (`param_bounds::joined`) or where a call of an
/// imported algorithm is not handed to the census (`cost_term::called`).
#[test]
fn the_least_bound_every_call_fits_is_the_most_a_call_hands() {
    let dir = written(&[
        ("probe_label.scxml", label()),
        (
            "caller_a.scxml",
            caller(
                "caller_a",
                "probe_label",
                "Label",
                "name",
                "string[8]",
                r#"    <sce:return expr="Label(name)"/>"#,
            ),
        ),
        (
            "caller_b.scxml",
            caller(
                "caller_b",
                "probe_label",
                "Label",
                "name",
                "string[title=24]",
                r#"    <sce:call target="Label" args="name"/>
    <sce:return expr="true"/>"#,
            ),
        ),
    ]);
    let census = read_whole(&[dir.path().to_path_buf()]);
    assert_eq!(census.parameters.len(), 1, "{census}");
    let unstated = listed(&census, "probe_label", "s");
    assert_eq!(unstated.written, "string");
    assert_eq!(
        unstated.proposal,
        Proposal::Bound {
            written: "string[title=24]".to_string(),
            value: 24,
            limit: Some("title".to_string()),
        },
        "{census}"
    );
    assert_eq!(
        calls_of(unstated),
        vec![
            (
                "caller_a.scxml".to_string(),
                "name".to_string(),
                Reading::AtMost {
                    value: 8,
                    limit: None
                }
            ),
            (
                "caller_b.scxml".to_string(),
                "name".to_string(),
                Reading::AtMost {
                    value: 24,
                    limit: Some("title".to_string())
                }
            ),
        ]
    );
    let text = census.to_string();
    assert!(
        text.contains("type=\"string[title=24]\": the least bound every call below fits"),
        "{text}"
    );
}

/// `outer` hands `middle` a text of at most 12 bytes, and `middle` hands its
/// parameter on to `probe_label`: each is proposed 12, though only `outer` is
/// named, since each algorithm a call reaches is read. Red where the proposals
/// are read in one round rather than to their fixed point (`probe_label.s`
/// then waits on `middle.s`), or where a callee reached by an import is not
/// read (`Reader::calls`).
#[test]
fn a_parameter_handed_on_takes_the_bound_its_first_caller_hands() {
    let dir = written(&[
        ("probe_label.scxml", label()),
        (
            "middle.scxml",
            caller(
                "middle",
                "probe_label",
                "Label",
                "s",
                "string",
                r#"    <sce:return expr="Label(s)"/>"#,
            ),
        ),
        (
            "outer.scxml",
            caller(
                "outer",
                "middle",
                "Middle",
                "name",
                "string[12]",
                r#"    <sce:return expr="Middle(name)"/>"#,
            ),
        ),
    ]);
    let census = read_whole(&[dir.path().join("outer.scxml")]);
    assert_eq!(census.parameters.len(), 2, "{census}");
    for (algorithm, caller, argument) in [
        ("middle", "outer.scxml", "name"),
        ("probe_label", "middle.scxml", "s"),
    ] {
        let unstated = listed(&census, algorithm, "s");
        assert_eq!(
            unstated.proposal,
            Proposal::Bound {
                written: "string[12]".to_string(),
                value: 12,
                limit: None,
            },
            "{algorithm}: {census}"
        );
        assert_eq!(
            calls_of(unstated),
            vec![(
                caller.to_string(),
                argument.to_string(),
                Reading::AtMost {
                    value: 12,
                    limit: None
                }
            )],
            "{algorithm}"
        );
    }
}

/// A parameter no call of the set reaches has no proposal: a host calls it.
/// One handed only a parameter of its caller that states no bound and that no
/// call reaches has none yet, naming the parameter it waits on. Red where an
/// absent call reads as a bound of 0, or where a call that waits reads as one
/// that hands nothing.
#[test]
fn a_parameter_no_call_bounds_has_no_proposal() {
    let dir = written(&[
        ("probe_label.scxml", label()),
        (
            "middle.scxml",
            caller(
                "middle",
                "probe_label",
                "Label",
                "s",
                "string",
                r#"    <sce:return expr="Label(s)"/>"#,
            ),
        ),
    ]);
    let census = read_whole(&[dir.path().join("middle.scxml")]);
    assert_eq!(census.parameters.len(), 2, "{census}");
    let middle = listed(&census, "middle", "s");
    assert_eq!(middle.proposal, Proposal::NoCaller, "{census}");
    assert!(middle.calls.is_empty(), "{census}");
    let label = listed(&census, "probe_label", "s");
    assert_eq!(label.proposal, Proposal::Waits, "{census}");
    assert_eq!(
        calls_of(label),
        vec![(
            "middle.scxml".to_string(),
            "s".to_string(),
            Reading::Waits {
                on: "s".to_string()
            }
        )]
    );
    let text = census.to_string();
    assert!(
        text.contains("no call among the documents read: write the most a host hands it"),
        "{text}"
    );
    assert!(text.contains("no bound yet:"), "{text}");
}

/// A statechart that imports `probe_label` as `Label` and hands it `name`, a
/// variable of `string[32]`, where a transition is taken.
fn statechart() -> String {
    r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" datamodel="sce-static" name="probe" initial="idle">
  <sce:import kind="algorithm" src="probe_label.scxml" as="Label"/>
  <datamodel>
    <data id="name" sce:type="string[32]" expr="''"/>
    <data id="ok" sce:type="bool" expr="false"/>
  </datamodel>
  <state id="idle">
    <transition event="go"><assign location="ok" expr="Label(name)"/></transition>
  </state>
</scxml>
"#
    .to_string()
}

/// A statechart's call hands its variable at the bound its type states, read
/// where the cost of its macrostep is read. Red where the census does not
/// observe a statechart's content (`Reader::named`, `Pipeline::Scxml`).
#[test]
fn a_statechart_hands_its_variable_at_its_bound() {
    let dir = written(&[
        ("probe_label.scxml", label()),
        ("probe.scxml", statechart()),
    ]);
    let census = read_whole(&[dir.path().to_path_buf()]);
    let unstated = listed(&census, "probe_label", "s");
    assert_eq!(
        unstated.proposal,
        Proposal::Bound {
            written: "string[32]".to_string(),
            value: 32,
            limit: None,
        },
        "{census}"
    );
    assert_eq!(
        calls_of(unstated),
        vec![(
            "probe.scxml".to_string(),
            "name".to_string(),
            Reading::AtMost {
                value: 32,
                limit: None
            }
        )]
    );
}

/// A list parameter, the form a downstream consumer met first
/// (`list<uint32>`), is proposed the bound of the list handed to it, in its
/// type's outermost bracket, and the text prints it as an attribute a document
/// can carry. Red where the proposal reads no list's length, or where the text
/// prints `<` into the attribute.
#[test]
fn a_list_parameter_is_proposed_the_bound_of_the_list_handed_to_it() {
    let mix = algorithm(
        "mix",
        "",
        r#"    <sce:param name="lanes" type="list&lt;uint32&gt;"/>
    <sce:return type="uint32"/>"#,
        r#"    <sce:return expr="len(lanes)"/>"#,
    );
    let outer = algorithm(
        "outer_list",
        r#"  <sce:import kind="algorithm" src="mix.scxml" as="Mix"/>"#,
        r#"    <sce:param name="items" type="list&lt;uint32&gt;[16]"/>
    <sce:return type="uint32"/>"#,
        r#"    <sce:return expr="Mix(items)"/>"#,
    );
    let dir = written(&[("mix.scxml", mix), ("outer_list.scxml", outer)]);
    let census = read_whole(&[dir.path().to_path_buf()]);
    let unstated = listed(&census, "mix", "lanes");
    assert_eq!(unstated.written, "list<uint32>");
    assert_eq!(
        unstated.proposal,
        Proposal::Bound {
            written: "list<uint32>[16]".to_string(),
            value: 16,
            limit: None,
        },
        "{census}"
    );
    // The attribute as printed is one a document can carry: read back, it is
    // the type the proposal names.
    let text = census.to_string();
    let attribute = text
        .lines()
        .find_map(|line| {
            line.trim()
                .strip_suffix(": the least bound every call below fits")
        })
        .unwrap_or_else(|| panic!("no bound is proposed:\n{text}"));
    let element = format!("<param {attribute}/>");
    let read = roxmltree::Document::parse(&element)
        .unwrap_or_else(|e| panic!("`{element}` is not read: {e}"));
    assert_eq!(
        read.root_element().attribute("type"),
        Some("list<uint32>[16]"),
        "{text}"
    );
}

/// The code of the refusal an import of `probe_label` meets, from `dir`.
fn import_refusal(dir: &Path, import: &sce_build::forge::model::ForgeImport) -> DiagnosticCode {
    match imported(dir, import) {
        Ok(_) => panic!("probe_label is read, though its parameter states no bound"),
        Err(ImportFailure::Refused(refusal)) => refusal.error.to_diagnostics()[0].code,
        Err(ImportFailure::Unread(error)) => panic!("probe_label is not read: {error}"),
    }
}

/// The refusal is deferred only while the census reads: the import the census
/// read is refused again after it, as before it. Red where the reader does not
/// record that it read the deferral (`param_bounds::deferred`,
/// `Read::ParamBoundsDeferred`), since the import kept from the census would
/// then be given again.
#[test]
fn the_census_defers_the_refusal_only_while_it_reads() {
    let caller_text = caller(
        "caller_a",
        "probe_label",
        "Label",
        "name",
        "string[8]",
        r#"    <sce:return expr="Label(name)"/>"#,
    );
    let dir = written(&[
        ("probe_label.scxml", label()),
        ("caller_a.scxml", caller_text.clone()),
    ]);
    let parsed = parse_forge_with_imports(
        &caller_text,
        DocumentLabel {
            identifier: "caller_a",
            diagnostic_label: "caller_a.scxml",
        },
    )
    .unwrap_or_else(|e| panic!("the caller parses: {e:?}"))
    .expect("a forge document");
    let import = parsed.imports.first().expect("the import of probe_label");
    assert!(matches!(
        import_refusal(dir.path(), import),
        DiagnosticCode::AlgorithmParamUnbounded
    ));
    let census = read_whole(&[dir.path().to_path_buf()]);
    listed(&census, "probe_label", "s");
    assert!(matches!(
        import_refusal(dir.path(), import),
        DiagnosticCode::AlgorithmParamUnbounded
    ));
}
