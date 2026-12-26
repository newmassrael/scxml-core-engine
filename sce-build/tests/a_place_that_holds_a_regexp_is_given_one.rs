// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A place that holds a `regexp[N]`, a statechart's variable or an algorithm's parameter, local
//! and return, is given a value only if it is one (docs/adr/0149, D3), and a text is tested
//! against what it holds (D1).
//!
//! # What is held
//!
//! * Every lane holds a variable of the type, starts it at a literal, gives it the regular
//!   expression an event carries and the `regexp(t)` of a text, and reads it back out of a saved
//!   state by its own check, at the variable's bound and the build's states.
//! * A literal the grammar stops in, or past the place's bytes, a text no check made one and an
//!   absent value are refused where they are written, by the one judge
//!   (`sce-build/src/forge/regexp_value.rs`), whatever the lane.
//! * A statement that writes a text no expression states writes no such place.
//! * `matches` and `search` take one as their regular expression on Rust, and every other lane
//!   refuses them by name.

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::generator::Language;
use tempfile::tempdir;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// The schema of `rule.set`: one regular expression of at most 16 bytes.
const RULE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="event-schema" name="event_rule" sce:event-name="rule.set">
  <datamodel>
    <data id="pattern" sce:type="regexp[16]" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// The algorithm that answers the regular expression it is handed, or `.*` where `keep` is
/// false.
const KEPT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="kept" version="1.0">
  <sce:signature>
    <sce:param name="r" type="regexp[16]"/>
    <sce:param name="keep" type="bool"/>
    <sce:return type="regexp[16]"/>
  </sce:signature>
  <sce:body>
    <sce:if cond="keep"><sce:return expr="r"/></sce:if>
    <sce:return expr="'.*'"/>
  </sce:body>
</scxml>
"#;

/// The algorithm that answers whether the regular expression it is handed has a byte.
const HOLDS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="holds" version="1.0">
  <sce:signature>
    <sce:param name="r" type="regexp[16]"/>
    <sce:return type="bool"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="len(r) &gt; 0"/>
  </sce:body>
</scxml>
"#;

/// A statechart that holds the regular expression `pattern`, started at `start`, one it may not
/// hold, `spare`, a shorter one, `brief`, and the texts `t` and `id`, and runs `content` on each
/// `rule.set`, under a condition, so that a `content` that sends the event again is no loop without
/// end (docs/adr/0169, D2). It imports `kept` where `content` calls it.
fn holder_starting(start: &str, content: &str) -> String {
    let kept = if content.contains("kept(") {
        r#"<sce:import kind="algorithm" src="kept.scxml" as="kept"/>"#
    } else {
        ""
    };
    format!(
        r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static" name="rule_holder">
  <sce:import kind="event-schema" src="event_rule.scxml" as="Rule"/>
  {kept}
  <datamodel>
    <data id="pattern" sce:type="regexp[16]" expr="{start}" sce:direction="out"/>
    <data id="spare" sce:type="optional&lt;regexp[16]&gt;" expr="null"/>
    <data id="brief" sce:type="regexp[8]" expr="'a'"/>
    <data id="t" sce:type="string[16]" expr="'x'"/>
    <data id="long" sce:type="string[32]" expr="'x'"/>
    <data id="id" sce:type="string[64]" expr="''"/>
    <data id="ok" sce:type="bool" expr="false" sce:direction="out"/>
  </datamodel>
  <state id="idle">
    <transition event="rule.set" cond="!ok" target="idle">
      {content}
    </transition>
  </state>
</scxml>
"##
    )
}

/// [`holder_starting`] a literal of the type.
fn holder(content: &str) -> String {
    holder_starting("'a+(b|c)'", content)
}

/// `<assign location=at expr=value/>`.
fn assign(at: &str, value: &str) -> String {
    format!(r#"<assign location="{at}" expr="{value}"/>"#)
}

/// `sce-codegen <command> <document>`, the schema and the algorithm beside it: whether it
/// succeeded, with what it said and every file it wrote.
fn codegen(command: &[&str], name: &str, document: &str) -> (bool, String, String) {
    let dir = tempdir().expect("tempdir");
    for (file, text) in [
        ("event_rule.scxml", RULE),
        ("kept.scxml", KEPT),
        ("holds.scxml", HOLDS),
    ] {
        std::fs::write(dir.path().join(file), text).expect("write what the document imports");
    }
    let path = dir.path().join(name);
    std::fs::write(&path, document).expect("write the document");
    let out = dir.path().join("out");
    std::fs::create_dir_all(&out).expect("an output directory");
    let mut run = Command::new(env!("CARGO_BIN_EXE_sce-codegen"));
    run.arg("--workspace-root")
        .arg(repo_root())
        .arg("--error-format=json")
        .args(command);
    if command.first() == Some(&"generate") {
        run.arg("-o").arg(&out);
    }
    let output = run.arg(&path).output().expect("invoke sce-codegen");
    let mut written = String::new();
    for entry in std::fs::read_dir(&out).expect("read the output").flatten() {
        if let Ok(text) = std::fs::read_to_string(entry.path()) {
            written.push_str(&text);
        }
    }
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stderr).into_owned()
            + &String::from_utf8_lossy(&output.stdout),
        written,
    )
}

/// The statechart `document` is refused on every lane by `code`, saying `why`.
fn refused(document: &str, code: &str, why: &str) {
    for lang in Language::ALL {
        let name = lang.canonical_name();
        let (ok, said, _) = codegen(&["check", "-l", name], "rule_holder.scxml", document);
        assert!(!ok, "{name} refuses `{why}`:\n{said}");
        assert!(
            said.contains(&format!("\"code\":\"{code}\"")),
            "{name}: {said}"
        );
        assert!(said.contains(why), "{name}: expected `{why}` in:\n{said}");
    }
}

/// Pinned by the arms of `regexp_value::judge` that take one, and by each lane's saved reader of
/// `StaticField::regexp_states`: a lane whose template reads the variable as a text turns it red.
#[test]
fn a_statechart_holds_a_regexp_in_a_variable_on_every_lane() {
    let document = holder(&format!(
        "{}{}{}{}",
        assign("spare", "pattern"),
        assign("pattern", "_event.data.pattern"),
        assign("pattern", "regexp(t)"),
        assign("pattern", "spare ?? (ok ? brief : 'x*')"),
    ));
    for lang in Language::ALL {
        let name = lang.canonical_name();
        let (ok, said, written) =
            codegen(&["generate", "-l", name], "rule_holder.scxml", &document);
        assert!(ok, "{name} holds a regular expression:\n{said}");
        let reader = match lang {
            Language::Rust => "saved_state::regexp::<16, SceStorage>(",
            Language::Kotlin => "SavedValues.regexp(",
            Language::Cpp => "savedOwnedRegexp<16, ::SCE::Forge::Heap, 1024>",
            Language::C11 => "sce_saved_read_regexp(",
            Language::Go => "sce.SavedRegexp(16, 1024)",
            Language::Swift => "capacity: 16, states: 1024",
            Language::Python => "saved_regexp(16, 1024)",
        };
        assert!(
            written.contains(reader),
            "{name} reads a saved variable by its check, `{reader}`"
        );
    }
    let (ok, said, _) = codegen(&["lower"], "rule_holder.scxml", &document);
    assert!(ok, "the Interpreter holds a regular expression:\n{said}");
}

/// Pinned by the bound a return of the type states (`static_imports::returned_length`): a call of an
/// algorithm that returns one is one, on the lane that lowers a call that returns a text, and every
/// other lane refuses it by name.
#[test]
fn a_call_that_returns_a_regexp_is_one() {
    let document = holder(&assign("pattern", "kept(brief, ok)"));
    for lang in Language::ALL {
        let name = lang.canonical_name();
        let (ok, said, _) = codegen(&["check", "-l", name], "rule_holder.scxml", &document);
        if *lang == Language::Rust {
            assert!(ok, "rust takes what `kept` returns:\n{said}");
        } else {
            assert!(
                !ok && said.contains("an imported algorithm that returns a text"),
                "{name} refuses the call by name:\n{said}"
            );
        }
    }
}

/// Pinned by `regexp_value::judge`: the literal's check, its bound, and the arm nothing else
/// reaches, a text.
#[test]
fn a_value_that_is_no_regexp_is_given_to_no_variable() {
    refused(
        &holder(&assign("pattern", "t")),
        "expression/unsupported-construct",
        "a value no check made a regular expression, given to `pattern`, a regexp[16]",
    );
    refused(
        &holder(&assign("pattern", "ok ? pattern : t")),
        "expression/unsupported-construct",
        "a value no check made a regular expression",
    );
    refused(
        &holder(&assign("pattern", "'(a'")),
        "expression/invalid-regexp",
        "stops at byte 2",
    );
    refused(
        &holder(&assign("brief", "pattern")),
        "expression/type-mismatch",
        "a regular expression of `brief`, a regexp[8]",
    );
    refused(
        &holder(&assign("pattern", "regexp(long)")),
        "expression/type-mismatch",
        "a regexp[32]",
    );
    refused(
        &holder(&assign("pattern", "spare")),
        "expression/type-mismatch",
        "which may be absent",
    );
    refused(
        &holder(&assign("pattern", "kept(t, ok)")),
        "expression/unsupported-construct",
        "given to the parameter of `kept`, a regexp[16]",
    );
    refused(
        &holder_starting("'(a'", ""),
        "expression/invalid-regexp",
        "stops at byte 2",
    );
}

/// Pinned by `Judge::regexps_unwritten`: a `<send>` writes its id to a string alone.
#[test]
fn a_text_no_expression_states_is_written_to_no_regexp() {
    let send = |at: &str| {
        format!(
            r##"<send event="rule.set" target="#_internal" idlocation="{at}"><param name="pattern" expr="pattern"/></send>"##
        )
    };
    let wide = holder(&send("id")).replace("regexp[16]\" expr", "regexp[64]\" expr");
    let wide = wide.replace("expr=\"pattern\"", "expr=\"brief\"");
    let (ok, said, _) = codegen(&["check", "-l", "rust"], "rule_holder.scxml", &wide);
    assert!(ok, "an id is written to a string:\n{said}");
    refused(
        &wide.replace("idlocation=\"id\"", "idlocation=\"pattern\""),
        "scxml/static-datamodel-rule",
        "the text written here is held to no check",
    );
}

/// An algorithm that takes `r`, the text `t` and `keep`, returns a `regexp[16]` and runs `body`.
fn algorithm(body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="chosen" version="1.0">
  <sce:import kind="algorithm" src="kept.scxml" as="kept"/>
  <sce:import kind="algorithm" src="holds.scxml" as="holds"/>
  <sce:signature>
    <sce:param name="r" type="regexp[16]"/>
    <sce:param name="t" type="string[16]"/>
    <sce:param name="keep" type="bool"/>
    <sce:return type="regexp[16]"/>
  </sce:signature>
  <sce:body>
    {body}
  </sce:body>
</scxml>
"#
    )
}

/// Pinned by `AlgorithmWalk::regexp_held` at each place a body gives a regular expression to, and
/// by the parser, which takes no local of the type for a text buffer.
#[test]
fn an_algorithm_holds_a_regexp_where_it_was_given_one() {
    let (ok, said, _) = codegen(
        &["check", "-l", "rust"],
        "chosen.scxml",
        &algorithm(
            r#"<sce:var name="held" type="regexp[16]" init="r"/>
    <sce:if cond="keep &amp;&amp; holds(r)"><sce:assign target="held" expr="'b*'"/></sce:if>
    <sce:return expr="held"/>"#,
        ),
    );
    assert!(ok, "a local is given a regular expression:\n{said}");
    for (body, why) in [
        (
            r#"<sce:return expr="t"/>"#,
            "given to the algorithm's return, a regexp[16]",
        ),
        (
            r#"<sce:var name="held" type="regexp[16]" init="t"/><sce:return expr="held"/>"#,
            "given to the local `held`, a regexp[16]",
        ),
        (
            r#"<sce:var name="held" type="regexp[16]" init="r"/><sce:assign target="held" expr="t"/><sce:return expr="held"/>"#,
            "given to `held`, a regexp[16]",
        ),
        (
            r#"<sce:if cond="holds(t)"><sce:return expr="r"/></sce:if><sce:return expr="'b*'"/>"#,
            "given to the parameter of `holds`, a regexp[16]",
        ),
        // A regular expression a callee returns is written out as a text is, into a buffer alone.
        (
            r#"<sce:return expr="kept(r, keep)"/>"#,
            "of an algorithm that returns a text (regexp[16])",
        ),
        (
            r#"<sce:var name="held" type="regexp[16]"/><sce:return expr="held"/>"#,
            "init",
        ),
    ] {
        let (ok, said, _) = codegen(&["check", "-l", "rust"], "chosen.scxml", &algorithm(body));
        assert!(!ok, "`{body}` gives a text:\n{said}");
        assert!(said.contains(why), "expected `{why}` in:\n{said}");
    }
}

/// Pinned by `regexp_literal::rust_value_test` and the bound `bound_rust_regexp_tests` reads: the
/// automaton's storage is the build's states and the value's own bytes.
#[test]
fn a_text_is_tested_against_the_regexp_a_place_holds() {
    for (call, made) in [
        (
            "matches(t, pattern)",
            "::sce_forge_runtime::algorithm::matches_value::<1024, 16>(",
        ),
        (
            "search(t, brief)",
            "::sce_forge_runtime::algorithm::search_value::<1024, 8>(",
        ),
        (
            "matches(t, regexp(long))",
            "::sce_forge_runtime::algorithm::matches_value::<1024, 32>(",
        ),
    ] {
        let document = holder(&assign("ok", call));
        for lang in Language::ALL {
            let name = lang.canonical_name();
            let (ok, said, written) =
                codegen(&["generate", "-l", name], "rule_holder.scxml", &document);
            if *lang == Language::Rust {
                assert!(ok, "rust tests `{call}`:\n{said}");
                let flat: String = written.split_whitespace().collect();
                let made: String = made.split_whitespace().collect();
                assert!(flat.contains(&made), "`{call}` calls `{made}`");
            } else {
                assert!(
                    !ok && said.contains("\"code\":\"generate/unsupported-feature\"")
                        && said.contains("the lanes that serve it are rust"),
                    "{name} refuses `{call}` by name:\n{said}"
                );
            }
        }
    }
    // A regular expression made of a literal is that literal, which the build compiles.
    let (ok, said, written) = codegen(
        &["generate", "-l", "rust"],
        "rule_holder.scxml",
        &holder(&assign("ok", "matches(t, regexp('a+'))")),
    );
    assert!(
        ok && written.contains("SCE_REGEXP_TABLE") && !written.contains("matches_value"),
        "a literal is compiled when the machine is built:\n{said}"
    );
}
