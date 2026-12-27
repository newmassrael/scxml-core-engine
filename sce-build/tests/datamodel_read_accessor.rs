// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// §scxml-5.3: a lowered `<data>` variable is readable, and it is stored once.
//
// SCE used to lower every scalar `<data>` into a typed field on the generated
// machine — `max_turns: i64`, initialised to the document's literal — and emit
// no way to read it. A consumer could not ask a machine what its own budget
// was; the only readable copy was the script engine's, reached with an engine
// handle, a session id and the variable's name spelled as a string. That is
// the gap a downstream consumer reported and worked around in a plugin of
// its own.
//
// The field was worse than useless, and this file's first test is why. A
// `<data>` is typed only when it carries an initialiser
// (`analyzer::classify_variables`), and an initialiser is itself what makes a
// document need a script engine
// (`script_engine_analyzer`, `DatamodelVariableInit`). So the typed field
// existed exactly when the script engine already owned the variable — one
// variable with two representations, of which only the engine's could ever be
// right, since `<assign>` writes there. Kotlin's template had already gated
// the field on `not needs_script_engine`, which by that implication closed it
// entirely; the other four backends emitted it unconditionally.
//
// The invariant is asserted rather than assumed because the accessor's shape
// depends on it: an accessor reads through the script engine, so a typed
// variable that arrived WITHOUT one would emit code referencing a field that
// does not exist. That would be a compile failure in generated code — loud,
// but late and far from its cause. Here it fails at its cause.

use crate::common;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use sce_build::parser::SCXMLParser;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// Parse and analyse a document the way the compile entry points do.
fn model_of(content: &str, label: &str) -> sce_build::model::SCXMLModel {
    let mut parser = SCXMLParser::new();
    let mut model = parser
        .parse_string(content, label)
        .unwrap_or_else(|e| panic!("parse failed for {label}: {:?}", e.error));
    sce_build::analyzer::analyze(&mut model, "");
    model
}

fn doc_with_data(data: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
       name="probe" datamodel="ecmascript" initial="a">
  <datamodel>{data}</datamodel>
  <state id="a"/>
</scxml>"#
    )
}

/// The typed set, spelled once. `runtime` is the classifier's remaining
/// answer and the one that carries no host type, so it is the complement
/// rather than another name in this list.
const TYPED: [&str; 4] = ["int", "string", "bool", "json"];

fn typed_var_ids(model: &sce_build::model::SCXMLModel) -> Vec<String> {
    model
        .variables
        .iter()
        .filter(|v| TYPED.contains(&v.var_type.as_str()))
        .map(|v| v.id.clone())
        .collect()
}

/// The names the backends actually emit an accessor for — the reconciled
/// set across both declaration depths, which is what a consumer sees.
fn readable_ids(model: &sce_build::model::SCXMLModel) -> Vec<String> {
    model
        .readable_variables
        .iter()
        .map(|v| v.id.clone())
        .collect()
}

/// A typed datamodel variable always arrives with a script engine.
///
/// Probed across every branch of the classifier rather than by example: the
/// implication has to hold for the branch that produces each host type, and a
/// single fixture would only exercise whichever branch it happened to use.
#[test]
fn a_typed_datamodel_variable_always_comes_with_a_script_engine() {
    let branches = [
        ("int", r#"<data id="v" expr="40"/>"#),
        ("int (negative)", r#"<data id="v" expr="-7"/>"#),
        ("int (zero)", r#"<data id="v" expr="0"/>"#),
        ("string", r#"<data id="v" expr="&quot;hello&quot;"/>"#),
        ("bool (true)", r#"<data id="v" expr="true"/>"#),
        ("bool (false)", r#"<data id="v" expr="false"/>"#),
    ];

    for (label, data) in branches {
        let model = model_of(&doc_with_data(data), label);
        let typed = typed_var_ids(&model);
        assert_eq!(
            typed,
            vec!["v".to_string()],
            "the {label} branch must produce a typed variable, or this probe is \
             asserting nothing about it"
        );
        assert!(
            model.needs_script_engine,
            "⚠ the {label} branch produced a typed datamodel variable WITHOUT a \
             script engine. Every typed accessor reads through the engine, so a \
             machine in that shape would emit an accessor over a handle it does \
             not have. Repair the accessor emission before this branch can land."
        );
    }
}

/// The type of a `<data>` initialiser is read off the value it denotes, not
/// off the characters it is spelled with.
///
/// The classifier this replaced tested the first and last character for `"`,
/// which is a question about quoting rather than about type. ECMAScript has
/// two spellings for one string literal, and the AI-loop example uses the
/// other one for every string it declares — so its whole editable strategy
/// block, the part of the document a host is meant to edit and read back,
/// reached consumers with no accessor at all. Nothing failed; the accessors
/// were simply absent, which is the shape of gap this file exists to refuse.
///
/// The pairs below are the cases where a character test and a parse disagree.
/// Each is asserted with its counterpart so a repair that merely added `'` to
/// the character test would still fail here: `'42'` and `42` are spelled
/// almost alike and are not the same type, and `1e3` and `1.5` are spelled
/// almost alike and are not either.
#[test]
fn an_initialiser_is_typed_by_what_it_denotes_not_by_how_it_is_spelled() {
    // (label, the `expr` attribute's text, the type it declares)
    let cases: [(&str, &str, &str); 16] = [
        ("double-quoted string", r#"&quot;hello&quot;"#, "string"),
        ("single-quoted string", "'hello'", "string"),
        ("empty string", "''", "string"),
        // A string of digits is a string. A character test that accepted
        // `'…'` by its quotes gets this one right; one that stripped quotes
        // and re-sniffed would not.
        ("digits inside quotes", "'42'", "string"),
        // An escape makes the literal's interior look like anything at all,
        // including a quote. The parse decodes it; a scan over the raw text
        // is reading the escape as content.
        ("string with an escaped quote", r#"'it\'s'"#, "string"),
        ("string with a newline escape", r#"'a\nb'"#, "string"),
        ("integer", "40", "int"),
        ("zero", "0", "int"),
        ("negation", "-7", "int"),
        ("unary plus", "+7", "int"),
        ("hexadecimal", "0x1f", "int"),
        ("exponent denoting a whole number", "1e3", "int"),
        ("boolean", "false", "bool"),
        // Not integers: ECMAScript has one number type, but the accessor set
        // has no reader for a fractional value, so these declare no type
        // rather than an accessor that would answer `None` for ever.
        ("fraction", "1.5", "runtime"),
        ("exponent beyond i64", "1e400", "runtime"),
        // A literal too, and the one whose reader hands the value over as
        // JSON text. `a_structured_initialiser_is_typed_by_its_literal`
        // carries that case; it is repeated here so this table stays the
        // full spelling-to-type map rather than the scalar half of one.
        ("array", "[1,2,3]", "json"),
    ];

    for (label, expr, expected) in cases {
        let model = model_of(
            &doc_with_data(&format!(r#"<data id="v" expr="{expr}"/>"#)),
            label,
        );
        let actual = &model.variables[0].var_type;
        assert_eq!(
            actual,
            expected,
            "⚠ `<data expr=\"{expr}\"/>` ({label}) was classified `{actual}`, so the \
             emitted accessor set is {}. The classifier must answer from the \
             parsed initialiser, not from its punctuation.",
            if expected == "runtime" {
                "wider than the types it can honour"
            } else {
                "missing a reader a consumer needs"
            }
        );
    }
}

/// An expression whose result type ECMA-262 fixes is typed; one that would
/// need its value computed is not.
///
/// `+` is the operator the AI-loop example builds its prompts with, and it is
/// also the only one whose result type a single operand decides: ECMA-262 3rd
/// ed. §11.6.1 concatenates whenever either side is a String, whatever the
/// other side holds. That is why `'Milestone: ' + milestone` can be typed
/// without knowing what `milestone` is, while `1 + 2` is deliberately left
/// alone — folding arithmetic here would make the classifier a second
/// evaluator, and the two would disagree at the edges the first one owns.
#[test]
fn a_computed_initialiser_is_typed_only_where_the_language_settles_it() {
    let cases: [(&str, &str, &str); 9] = [
        ("string on the left", "'a: ' + other", "string"),
        ("string on the right", "other + ' :b'", "string"),
        (
            "string reached through a chain",
            "'a' + b + c + d",
            "string",
        ),
        // Both arms agree, so which one wins never has to be decided.
        ("conditional agreeing on string", "c ? 'a' : 'b'", "string"),
        ("either-or agreeing on string", "'' || 'fallback'", "string"),
        ("conditional disagreeing", "c ? 'a' : 7", "runtime"),
        // The defaulting idiom as it is actually written: `a` decides the
        // result whenever it is truthy, and nothing here says what `a` holds.
        // Typing this `string` from the visible operand would be a promise
        // about the invisible one.
        (
            "either-or over an unknown operand",
            "a || 'fallback'",
            "runtime",
        ),
        // Not settled without computing a value.
        ("integer addition", "1 + 2", "runtime"),
        ("subtraction of strings", "'a' - 'b'", "runtime"),
    ];

    for (label, expr, expected) in cases {
        let model = model_of(
            &doc_with_data(&format!(r#"<data id="v" expr="{expr}"/>"#)),
            label,
        );
        let actual = &model.variables[0].var_type;
        assert_eq!(
            actual, expected,
            "⚠ `<data expr=\"{expr}\"/>` ({label}) was classified `{actual}`, not \
             `{expected}`. A type claimed here is a promise the runtime accessor \
             has to keep, and a type withheld here is an accessor a consumer does \
             not get."
        );
    }
}

/// A structured initialiser is typed by being a literal, not by what it
/// holds.
///
/// The three scalar types are settled by the value a literal denotes. An
/// array or object literal denotes an array or an object no matter what its
/// elements evaluate to, so `[a, b]` is as settled as `[1, 2]` — the
/// constructor IS the literal. This is the line between this arm and the
/// arithmetic the classifier deliberately refuses to fold: `1 + 2` needs a
/// value computed before its type is known; `[x]` is an Array before anything
/// runs.
///
/// Both spellings answer `json` rather than `array` and `object` separately.
/// One reader serves them and every backend returns the same string from it,
/// so a split here would name a difference no host signature could express —
/// and the distinction is not lost, it is the first character of the answer.
#[test]
fn a_structured_initialiser_is_typed_by_its_literal() {
    let cases: [(&str, &str, &str); 8] = [
        ("empty array", "[]", "json"),
        ("array of scalars", "[1, 2, 3]", "json"),
        ("array of unknowns", "[a, b]", "json"),
        ("empty object", "{}", "json"),
        ("object with unquoted keys", "{ a: 1, b: 'two' }", "json"),
        ("object holding an unknown", "{ a: somewhere.else }", "json"),
        (
            "array of objects, as the example writes it",
            "[{ when: 'x', text: 'y' }]",
            "json",
        ),
        // Not a literal: what `Array(3)` constructs is settled by calling it.
        ("constructed rather than written", "new Array(3)", "runtime"),
    ];

    for (label, expr, expected) in cases {
        let model = model_of(
            &doc_with_data(&format!(r#"<data id="v" expr="{expr}"/>"#)),
            label,
        );
        let actual = &model.variables[0].var_type;
        assert_eq!(
            actual, expected,
            "⚠ `<data expr=\"{expr}\"/>` ({label}) was classified `{actual}`, not \
             `{expected}`. A structured `<data>` with no reader is a block of the \
             document a host can write and never read back, which is how the \
             AI-loop example shipped its standing-instruction table."
        );
    }
}

/// A `json` declaration whose name cannot be written into an expression gets
/// no accessor.
///
/// This is the one place the four readers differ in what they need from a
/// name. The scalar three fetch by key through the engine's variable API,
/// where any text does. `json` asks the engine to serialize with its own
/// `JSON.stringify`, which means naming the variable inside an expression —
/// and `<data id>` is an XML id, so `screen-rules` is a legal declaration
/// whose reader would evaluate a subtraction and answer with something the
/// document never held.
///
/// The refusal is in the classifier rather than in each emitter so that the
/// six backends agree. C11 reads by name straight off the `lua_State` and
/// could pronounce a hyphen perfectly well; if the refusal lived in the
/// emitters, whether an accessor existed would depend on which backend a
/// deployment generated.
#[test]
fn a_json_name_that_is_not_an_identifier_gets_no_accessor() {
    let readable_and_not = [
        ("plain", "screen_rules", true),
        ("leading underscore", "_rules", true),
        ("digits inside", "rules2", true),
        // Legal XML ids, and both are something else as an expression: a
        // subtraction and a member access.
        //
        // ⚠ A third row sat here, `("leading digit", "2rules", false)`, under
        // a comment calling all three "legal XML ids". `2rules` is not one:
        // XML's `NameStartChar` admits letters and `_` and no digit, so
        // `xs:ID` never admitted it either. The document is now refused at
        // parse — asserted below rather than dropped, because the case was
        // real and only its premise was wrong.
        ("hyphen", "screen-rules", false),
        ("dot", "screen.rules", false),
    ];

    for (label, id, expect_readable) in readable_and_not {
        let model = model_of(
            &doc_with_data(&format!(r#"<data id="{id}" expr="[1]"/>"#)),
            label,
        );
        assert_eq!(
            model.variables[0].var_type, "json",
            "the {label} case must classify `json`, or it is asserting nothing \
             about the reader that needs the name"
        );
        assert_eq!(
            readable_ids(&model).contains(&id.to_string()),
            expect_readable,
            "⚠ `<data id=\"{id}\"/>` ({label}): expected an accessor to be \
             emitted = {expect_readable}. A json reader is emitted around \
             `JSON.stringify({id})`, so a name that means something else there \
             must get no reader at all rather than one that answers wrongly."
        );
    }

    // The name this rule cannot be asked about, because the document holding
    // it no longer parses. `<data id>` is an XML Schema `ID` (W3C SCXML
    // §5.2.1) and an XML Name cannot begin with a digit, so the question
    // "does a leading-digit name get an accessor" is answered one stage
    // earlier — see `scxml_identifier` and
    // `an_identifier_is_checked_against_the_grammar_w3c_gives_it`. Asserted
    // here so this file's reader learns where the row went rather than
    // finding a rule with a hole in it.
    let leading_digit = SCXMLParser::new().parse_string(
        &doc_with_data(r#"<data id="2rules" expr="[1]"/>"#),
        "leading digit",
    );
    assert!(
        leading_digit.is_err(),
        "`<data id=\"2rules\">` parsed. It is not a valid xs:ID, so the reader \
         rule below is being asked about a document W3C does not admit."
    );

    // A name an expression cannot reach still reads through the scalar path,
    // which fetches by key. Withholding those too would be a regression
    // dressed as consistency.
    let scalar = model_of(
        &doc_with_data(r#"<data id="screen-rules" expr="'plain'"/>"#),
        "hyphen, scalar",
    );
    assert_eq!(
        readable_ids(&scalar),
        vec!["screen-rules".to_string()],
        "⚠ the identifier rule belongs to the json reader alone — the scalar \
         readers fetch by key and never write the name into an expression."
    );
}

/// The example the AI-loop axis ships is readable in the half that is meant
/// to be edited.
///
/// This asserts over the committed document rather than over a fixture,
/// because the gap was never visible in a fixture: every hand-written probe
/// in this file used the double-quoted spelling, so the classifier's blind
/// spot sat under a green suite while the document the axis exists to
/// demonstrate had eight unreadable variables — every string it declares.
///
/// `screen_rules` was the one declaration this test named as an exclusion,
/// and it was the wrong one to leave out: it is the standing-instruction
/// table, the block that decides when a person is NOT woken, and a host that
/// cannot read it cannot show anyone which decisions are standing. The `json`
/// reader closed it, and the exclusion list is empty rather than shorter —
/// an empty list is the assertion that nothing in the example is unreadable,
/// which a list of names can only approximate.
#[test]
fn the_ai_loop_examples_editable_strategy_is_readable() {
    let doc = repo_root().join("examples/ai_loop/ai_loop.scxml");
    let content = std::fs::read_to_string(&doc).expect("the AI-loop example is committed");
    let model = model_of(&content, "examples/ai_loop/ai_loop.scxml");

    let typed: BTreeSet<String> = typed_var_ids(&model).into_iter().collect();
    let declared: BTreeSet<String> = model.variables.iter().map(|v| v.id.clone()).collect();
    let untyped: Vec<&String> = declared.difference(&typed).collect();

    assert!(
        untyped.is_empty(),
        "⚠ the example's datamodel declares {} variables and {} of them carry a \
         typed accessor. {untyped:?} cannot be read back. Every one of them must \
         be answerable: the strategy block is what a supervising host edits and \
         then needs to read back, and `screen_rules` is the part of it that \
         decides when nobody is woken.",
        declared.len(),
        typed.len()
    );

    // The reconciled set is asserted too, because `typed` is a classifier
    // answer and `readable_variables` is what the backends emit from. A json
    // declaration passes the first and can still fall out of the second —
    // that is exactly what `reachable_as_an_expression` does — so a repair
    // that classified `screen_rules` without giving it an accessor would sit
    // under the assertion above.
    assert!(
        readable_ids(&model).contains(&"screen_rules".to_string()),
        "⚠ `screen_rules` classifies as typed but no accessor is emitted for it"
    );

    // The floor keeps the assertion above from passing over a document that
    // shrank: `untyped` is also a one-element vector when the datamodel holds
    // nothing but `screen_rules`.
    assert!(
        declared.len() >= 16,
        "the example declares only {} datamodel variables, so this test is no \
         longer measuring the block it names",
        declared.len()
    );
}

/// Where a `<data>` is declared does not decide whether it can be read.
///
/// §scxml-5.3's data model is one flat set of names for the whole document: a
/// `<datamodel>` under a `<state>` populates that set rather than a scope of
/// its own, and the generated initialisation has always written it into the
/// session under its bare id. So the only thing a state-scoped declaration
/// used to lack was a reader, and "it is declared deeper in the document" is
/// not a reason a consumer can act on.
///
/// Binding mode is what the reader's optional answer already covers, and it
/// needs no branch of its own: under `binding="late"` the variable does not
/// exist until its state is entered, which is the session-not-holding-it case
/// the accessor reports as "cannot answer".
#[test]
fn a_state_scoped_data_is_readable_like_any_other() {
    let doc = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
       name="probe" datamodel="ecmascript" initial="a" binding="late">
  <datamodel><data id="top" expr="1"/></datamodel>
  <state id="a">
    <datamodel>
      <data id="inner" expr="'hello'"/>
      <data id="flag" expr="true"/>
      <data id="opaque" expr="somewhere.else"/>
    </datamodel>
  </state>
</scxml>"#;
    let model = model_of(doc, "state-scoped");

    assert_eq!(
        readable_ids(&model),
        vec!["top".to_string(), "inner".to_string(), "flag".to_string()],
        "⚠ a state-scoped `<data>` with a typed initialiser must get the same \
         reader a document-level one gets. `opaque` is correctly absent — it \
         declares no type — and the order is asserted because the emitted file \
         has to be byte-stable across runs: document-level declarations in \
         source order, then each state's in source order, the states \
         themselves in the model map's key order."
    );
}

/// One name declared at both depths is one variable, and gets one accessor.
///
/// This is not a hypothetical shape: W3C tests 240 and 241 declare `Var1` at
/// the document level and again inside a state, because that pairing is the
/// point they make about binding. Emitting a reader per declaration would
/// define the same function twice, which is a compile failure in generated
/// code — loud, but far from its cause, and only in the backends whose corpus
/// happens to include those documents.
#[test]
fn a_name_declared_at_both_depths_yields_one_accessor() {
    let doc = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
       name="probe" datamodel="ecmascript" initial="a" binding="late">
  <datamodel><data id="Var1" expr="0"/></datamodel>
  <state id="a">
    <datamodel><data id="Var1" expr="0"/></datamodel>
  </state>
</scxml>"#;
    let model = model_of(doc, "both depths");

    assert_eq!(
        readable_ids(&model),
        vec!["Var1".to_string()],
        "⚠ `Var1` is declared twice and is one variable, so it must yield one \
         reader. Two would not compile."
    );
}

/// Declarations that disagree about type yield no accessor at all.
///
/// The reader's type is a claim about what the document declares, and a
/// document that declares two different things has not made one. Answering
/// from whichever declaration the walk reached first would make the accessor's
/// type depend on where in the file someone put a `<state>`.
#[test]
fn declarations_that_disagree_about_type_yield_no_accessor() {
    let doc = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
       name="probe" datamodel="ecmascript" initial="a" binding="late">
  <datamodel>
    <data id="agrees" expr="1"/>
    <data id="disagrees" expr="1"/>
  </datamodel>
  <state id="a">
    <datamodel>
      <data id="agrees" expr="2"/>
      <data id="disagrees" expr="'two'"/>
    </datamodel>
  </state>
</scxml>"#;
    let model = model_of(doc, "disagreeing");

    assert_eq!(
        readable_ids(&model),
        vec!["agrees".to_string()],
        "⚠ two declarations of one name that disagree about type leave the \
         document without a single answer, so no reader is emitted. The name \
         whose declarations agree is unaffected, which is what keeps this from \
         being a blanket refusal."
    );
}

/// The complement, so the implication above is not vacuously easy to keep: a
/// `<data>` with no initialiser is the one shape that stays untyped, and it is
/// also the only one that can appear without a script engine.
#[test]
fn a_data_without_an_initialiser_is_untyped_and_needs_no_engine() {
    let model = model_of(&doc_with_data(r#"<data id="v"/>"#), "bare");

    assert!(
        typed_var_ids(&model).is_empty(),
        "a `<data>` with nothing to evaluate carries no host type, so there is \
         nothing for a typed accessor to return: {:?}",
        model
            .variables
            .iter()
            .map(|v| &v.var_type)
            .collect::<Vec<_>>()
    );
    assert!(
        !model.needs_script_engine,
        "and it is the shape that reaches codegen without an engine at all — \
         which is what makes the implication above worth asserting"
    );
}

/// The implication again, this time over every document the repository
/// commits, so a corpus shape no hand-written probe thought of is covered too.
///
/// The scan set comes from `git ls-files` rather than from a list of
/// directories, and that is a correction rather than a preference: the first
/// version of this test named four trees, one of which (`tests/w3c/resources`)
/// does not exist. It reached 75 of the corpus's documents and would have
/// reported "no violations" over the fifth of it that it saw.
///
/// The lower bounds are the guard against exactly that. A tree that moved, a
/// filter that stopped matching, or a parser that started refusing the corpus
/// would all leave this green over a set too small to mean anything.
#[test]
fn no_committed_document_declares_a_typed_variable_without_an_engine() {
    let mut typed_seen = 0usize;
    let mut docs_parsed = 0usize;
    let mut violations: BTreeSet<String> = BTreeSet::new();
    let mut static_documents: BTreeSet<String> = BTreeSet::new();

    for entry in committed_scxml() {
        let Ok(content) = std::fs::read_to_string(&entry) else {
            continue;
        };
        let label = entry.display().to_string();
        let mut parser = SCXMLParser::new();
        // A document this sweep cannot parse is not this test's finding — the
        // parser suites own that — so it is skipped rather than counted. The
        // lower bound below is what keeps the skip honest.
        let Ok(mut model) = parser.parse_string(&content, &label) else {
            continue;
        };
        sce_build::analyzer::analyze(&mut model, "");
        docs_parsed += 1;
        let typed = typed_var_ids(&model);
        typed_seen += typed.len();
        if typed.is_empty() || model.needs_script_engine {
            continue;
        }
        // `datamodel="sce-static"` (SCE Accepted Subset §2.15) declares typed
        // variables with no engine on purpose: each is a native field of the
        // generated machine, so the accessor this implication protects is not
        // emitted for it at all. What would still break is an accessor asked
        // for anyway — one reading through an engine the machine does not
        // have — so that is what is held for these documents.
        if model.datamodel == sce_build::model::Datamodel::SceStatic {
            let readable = readable_ids(&model);
            if readable.is_empty() {
                static_documents.insert(entry.to_string_lossy().into_owned());
                continue;
            }
            violations.insert(format!("{label}: engine accessors {readable:?}"));
            continue;
        }
        violations.insert(format!("{label}: {typed:?}"));
    }
    // Named rather than counted, so the branch above cannot go unexercised: a
    // sweep that never reached a `sce-static` document would pass it having
    // judged none.
    assert!(
        static_documents
            .iter()
            .any(|d| d.ends_with("sce-build/tests/fixtures/static_datamodel/static_counter.scxml")),
        "the sweep did not reach static_counter.scxml; it reached {static_documents:?}"
    );

    // What the sweep actually reached, printed rather than only asserted: a
    // reader setting the floors below needs the current numbers, and a run
    // whose scan set shrank without crossing a floor is visible here first.
    eprintln!("datamodel sweep: {docs_parsed} document(s), {typed_seen} typed variable(s)");

    // Measured 2026-08-14: 705 committed `.scxml`, of which this sweep parses
    // 443 and finds 96 typed datamodel variables. The gap is the documents
    // `parse_string` declines without filesystem context — preprocessor
    // templates, `<data src>`, forge kinds — and it is stated rather than
    // hidden: this test speaks for the 443 it reads, and the floors below sit
    // under those numbers so a fixture can be retired without a false alarm
    // while a silently emptied sweep still cannot report success.
    assert!(
        docs_parsed >= 400,
        "the sweep parsed only {docs_parsed} committed documents, so it is not \
         measuring the corpus it claims to — check the scan set and the parser \
         before reading its verdict"
    );
    assert!(
        typed_seen >= 80,
        "the sweep found only {typed_seen} typed datamodel variables across \
         {docs_parsed} documents. A classifier change that stopped typing \
         anything would make this test pass while asserting nothing"
    );
    assert!(
        violations.is_empty(),
        "these committed documents declare a typed datamodel variable with no \
         script engine, which the accessor emission cannot express: {violations:#?}"
    );
}

/// Every `.scxml` the repository tracks, asked of git rather than of the
/// filesystem so build output and scratch trees cannot join the scan set.
fn committed_scxml() -> Vec<PathBuf> {
    common::repository::files_git_tracks(&["*.scxml"])
}

/// Every backend emits the accessor, and none of them keeps the shadow.
///
/// One document, six languages, two claims each. The pairing is the point: an
/// accessor without the removal would leave the two representations in place
/// and only add a third way to read one of them, and the removal without the
/// accessor is the gap this whole file exists to close.
///
/// C11 has no shadow half — it never lowered a `<data>` into a struct member
/// at all — and for a while that was read as meaning it could have no
/// accessor either. It does not follow: the accessor's source is the session
/// that owns the variable, not a member beside it, and C11 owns that session
/// as a `lua_State` on the machine. Its reader is inlined into the generated
/// translation unit rather than called out to a runtime library, which is the
/// contract that backend declares for every algorithm body it carries
/// (`backends/c/runtime/CMakeLists.txt`), so the string matched below is its
/// own emitted signature rather than a helper call.
#[test]
fn every_backend_reads_the_datamodel_and_none_shadows_it() {
    use sce_build::generator::Language;

    let dir = tempfile::tempdir().expect("tempdir");
    let doc = dir.path().join("probe.scxml");
    std::fs::write(
        &doc,
        doc_with_data(
            r#"
    <data id="max_turns" expr="40"/>
    <data id="label" expr="&quot;idle&quot;"/>
    <data id="screening" expr="false"/>"#,
        ),
    )
    .expect("write probe");

    // (language, the accessor's call into the shared read helper, the shadow
    // field's declaration as that backend used to spell it)
    let expectations: [(Language, &str, Option<&str>); 6] = [
        (
            Language::Rust,
            "helpers::datamodel_read::read_int",
            Some("max_turns: i64"),
        ),
        (
            Language::Cpp,
            "DataModelReadHelper::readInt",
            Some("int max_turns"),
        ),
        (Language::Go, "sce.ReadDatamodelInt", Some("maxTurns int64")),
        (
            Language::Kotlin,
            "DatamodelRead.readInt",
            Some("var maxTurns"),
        ),
        (
            Language::Python,
            "_datamodel_read.read_int",
            Some("self.max_turns"),
        ),
        // Reads out of the machine's own `lua_State`; nothing to un-shadow.
        (
            Language::C11,
            "bool probe_max_turns(const probe_t *sm, int64_t *out)",
            None,
        ),
    ];

    for (language, accessor_call, shadow) in expectations {
        let out = sce_build::compile_scxml_lang(
            doc.to_str().expect("utf-8 path"),
            &sce_build::find_template_dir_for(language),
            language,
        )
        .unwrap_or_else(|e| panic!("{language:?} codegen failed: {e}"));
        let emitted: String = out.files.iter().map(|(_, body)| body.as_str()).collect();

        if !accessor_call.is_empty() {
            assert!(
                emitted.contains(accessor_call),
                "⚠ {language:?} emitted no read accessor for a typed `<data>`. A \
                 consumer of this backend still cannot ask a machine what its own \
                 datamodel holds, which is the gap this emission closes."
            );
        }
        if let Some(shadow) = shadow {
            assert!(
                !emitted.contains(shadow),
                "⚠ {language:?} still declares `{shadow}` alongside the session's \
                 copy. One variable with two representations goes wrong at the \
                 first `<assign>`, and the accessor above would then have a \
                 wrong-but-plausible neighbour for a consumer to reach for."
            );
        }
    }
}
