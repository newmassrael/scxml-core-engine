// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The round trip: a rendering reads back as the document it came from.
//!
//! This is the law `rfc-pseudocode-review-surface.md` §4 states, and it
//! is what turns the renderer's totality from a claim into evidence.
//! Until it runs, "every field reaches the output" is something the
//! whole-output tests assert about the cases somebody thought to write;
//! here the corpus decides.
//!
//! # The comparison
//!
//! Models, not bytes, and the WHOLE model — `crate::forge::unpseudo::
//! ir_for_comparison` serialises the document and strips exactly one
//! key, `source_location`, wherever it occurs. One key by name, not a
//! list of paths: a hand-kept exclusion list is how a real difference
//! gets filed as an expected one.
//!
//! # ⚠ Two layers, and why the statechart gets the weaker one
//!
//! For the seventeen forge kinds the model IS the authored document, so
//! comparing models proves both halves at once: the renderer wrote
//! everything and the reader recovered it.
//!
//! The statechart model is not the document. Of the 376 property names
//! its schema declares, 43 are written by the analyzer — measured, and
//! printed, by `the_analyzer_declares_which_fields_it_writes`; it was
//! 39 until that gate stopped sweeping three directories — and more are
//! computed while parsing, and the
//! renderer deliberately writes only the authored core — so a model
//! read back from a rendering is missing everything derived, and a
//! model comparison would fail on every document for a reason that is
//! not a defect. Excluding those fields by name would be the hand-kept
//! list this file exists to avoid.
//!
//! So the statechart is compared as TEXT:
//! `render(parse(render(m))) == render(m)`. That proves the reader
//! recovers everything the renderer wrote, and nothing about what the
//! renderer left out. The other half is carried by two gates that
//! already stand: `an_action_uses_only_the_fields_its_tag_declares`
//! pins which fields each action tag may use, and
//! `the_analyzer_declares_which_fields_it_writes` pins which fields are
//! SCE's arithmetic rather than the author's. Neither is a substitute
//! for the model comparison; together they are what makes the weaker
//! layer honest rather than convenient.
//!
//! # ⚠ What a failure means, and what it does not
//!
//! A difference is a defect in the PAIR, not a reason to widen the
//! exclusion. Either the renderer dropped something the reader then
//! could not restore, or the reader misread something the renderer
//! wrote correctly. Both are answers about the two halves; neither is
//! answered by comparing less.

use crate::common;

use std::path::PathBuf;

use sce_build::forge::unpseudo;
use sce_build::DocumentLabel;

/// Every `.scxml` in the checkout.
///
/// ⚠ The whole checkout, not a list of fixture roots — the same scope
/// `a_declared_attribute_must_reach_the_ir` had to widen to, and for the
/// same reason: **a hand-listed scope reports about the directories it
/// was pointed at and says nothing about the rest, in a voice that
/// sounds like it covered everything.**
///
/// This list used to read `tests/forge/resources`,
/// `integration_resources` and `examples`, and explained the omission by
/// saying the W3C corpus "is a build artefact of another tree, which a
/// test may not reach into". Measured 2026-09-20: `resources/` holds
/// **253 tracked `.scxml` documents**, committed by
/// `6322123e69 feat: Add TXML to SCXML conversion script and commit
/// converted files`. They are source, not output, and they are where the
/// statecharts live in bulk — so the law was proven over 233 documents
/// while the largest body of machines in the tree went unasked.
///
/// The checkout is what git says the repository holds — see
/// [`common::repository::files_with_extension`] — not whatever lies
/// under the root.
///
/// The W3C variants `403a`, `403b` and `403c` are documents of
/// `resources/403/` (`w3c_registry::fixture_document`), and git lists each
/// once there. The tree keeps no directory of their own and no link to one,
/// so there is nothing a sweep could fail to follow.
fn fixture_files() -> Vec<PathBuf> {
    common::repository::files_with_extension("scxml")
}

#[test]
fn every_covered_kind_survives_the_round_trip() {
    let files = fixture_files();
    assert!(!files.is_empty(), "no fixture found — the sweep is vacuous");

    let mut checked = 0usize;
    let mut kinds_seen: std::collections::BTreeSet<&'static str> = Default::default();
    let mut broken: Vec<String> = Vec::new();

    for path in &files {
        let Ok(text) = std::fs::read_to_string(path) else {
            continue;
        };
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("fixture");
        let Ok(expanded) = sce_build::parser::expand_preprocessors(&text, stem, path.parent(), &[])
        else {
            continue;
        };
        let label = DocumentLabel {
            identifier: stem,
            diagnostic_label: stem,
        };
        // ⚠ BOTH pipelines. The forge entry point answers `Ok(None)`
        // for a statechart, so routing through it alone skips exactly
        // the kind with the largest grammar. The same omission was made
        // once already, in the action-table gate.
        let document = match sce_build::forge::parser::parse_forge_with_imports(&expanded.0, label)
        {
            Ok(Some(p)) => p.document,
            Ok(None) => match sce_build::parser::SCXMLParser::new().parse_string(&expanded.0, stem)
            {
                Ok(model) => sce_build::forge::model::ForgeDocument::Statechart(Box::new(model)),
                Err(_) => continue,
            },
            Err(_) => continue,
        };
        if !unpseudo::covers(&document) {
            continue;
        }
        let is_statechart = matches!(
            document,
            sce_build::forge::model::ForgeDocument::Statechart(_)
        );

        let rendered = match sce_build::forge::pseudo::render(&document) {
            Ok(r) => r,
            Err(e) => {
                broken.push(format!("{stem}: the renderer refused it — {e}"));
                continue;
            }
        };
        let read_back = match unpseudo::parse(&rendered) {
            Ok(d) => d,
            Err(e) => {
                broken.push(format!("{stem}: the reader could not read it — {e}"));
                continue;
            }
        };

        // The statechart is compared as text; see the note at the top
        // of this file for why its model cannot be.
        let (before, after) = if is_statechart {
            let again = match sce_build::forge::pseudo::render(&read_back) {
                Ok(r) => r,
                Err(e) => {
                    broken.push(format!("{stem}: the re-render refused it — {e}"));
                    continue;
                }
            };
            (
                serde_json::Value::String(rendered.clone()),
                serde_json::Value::String(again),
            )
        } else {
            (
                unpseudo::ir_for_comparison(&document).expect("a model serialises"),
                unpseudo::ir_for_comparison(&read_back).expect("a model serialises"),
            )
        };
        checked += 1;
        // The reader's own namer, not a copy of it here: two spellings
        // of "which kind is this" would let this gate report a kind the
        // reader does not take.
        kinds_seen.extend(unpseudo::covered_kind(&document));
        if before != after {
            broken.push(format!(
                "{stem}: the IR moved across the round trip\n  before: {before}\n  after : {after}"
            ));
        }
    }

    println!("documents round-tripped: {checked}");
    println!("kinds covered          : {kinds_seen:?}");
    println!("kinds the reader claims: {:?}", unpseudo::COVERED_KINDS);

    // Two floors, because one is not enough. The first catches a sweep
    // that found no document; the second catches a reader that claims a
    // kind no fixture exercises, which would let that arm rot while the
    // count still looked healthy.
    assert!(
        checked > 0,
        "no document was round-tripped — the sweep is vacuous, not clean"
    );
    let unexercised: Vec<&&str> = unpseudo::COVERED_KINDS
        .iter()
        .filter(|k| !kinds_seen.contains(**k))
        .collect();
    assert!(
        unexercised.is_empty(),
        "the reader claims these kinds and no fixture exercises them, so \
         the claim rests on nothing: {unexercised:?}"
    );

    assert!(
        broken.is_empty(),
        "the rendering and the reader disagree about these documents:\n{}",
        broken.join("\n")
    );
}

/// Every field clause the model can carry survives the round trip —
/// including the values a corpus does not happen to contain.
///
/// # Why the sweep above does not cover this
///
/// The sweep judges the documents that exist. The reader covered
/// `max-size` and `quantity` and silently refused `retain` and
/// `default-covers`, and the sweep said nothing, because no document in
/// the tree used them; the day two documents did, the gate went red for
/// a gap that had been there all along. A corpus answers what authors
/// have written so far, which is not the question of what the model can
/// hold.
///
/// # How this stays honest as the model grows
///
/// `ForgeField` is built here as a struct literal naming EVERY field.
/// Adding one to the model does not silently skip this test — it stops
/// compiling until somebody fills the new field in, and the assertion
/// then makes the renderer and the reader agree about it. That is the
/// difference between a guard and a list: a list of clauses would go
/// stale exactly the way the reader did.
///
/// # The spaces are the point
///
/// Each free-text clause value carries an interior space. A `string`
/// field's `sce:initial` may hold one — `forge::retention::check`
/// refuses nothing a string can hold — and a clause value is not the
/// last thing on its line, so without the escape `pseudo::word` writes,
/// the line reads back as a different field or as none.
#[test]
fn every_field_clause_survives_the_round_trip() {
    use sce_build::forge::model::{Direction, ForgeDocument, ForgeField, SceType, TransformModel};
    use sce_build::forge::quantity::{Quantity, Rational, UnitTag};

    let loaded = ForgeField {
        id: "every_clause".to_string(),
        sce_type: SceType::String,
        direction: Direction::In,
        expr: Some("a + b  /* two spaces stay */".to_string()),
        expr_spelling: None,
        expr_splices: None,
        quantity: Some(Quantity {
            scale: Rational::new(1, 10).expect("a legal rational"),
            offset: Rational::new(-5, 1).expect("a legal rational"),
            unit: UnitTag::intern("degrees per second"),
        }),
        max_size: Some(64),
        limit: None,
        // ⚠ Invented, and deliberately so. A `default-covers` list in
        // the wild names the variants of somebody's enum, and copying a
        // real one in would put that vocabulary in this tree. Two
        // members is what the clause needs to prove it is read as a
        // list rather than a single word; what they spell is nothing.
        default_covers: vec!["FIRST_VARIANT".to_string(), "SECOND_VARIANT".to_string()],
        retain: Some("battery backed store".to_string()),
        initial: Some("hello world".to_string()),
        initial_spelling: None,
        since: Some(2),
        optional_since: Some(3),
        // A spaced default, and one that holds ` = `, which a reader taking
        // everything after the first ` = ` as the expression would split.
        default: Some("left = right".to_string()),
        default_spelling: None,
        sensitivity: None,
        valid_time: false,
        link: None,
        lent: false,
        line: None,
    };

    let document = ForgeDocument::Transform(TransformModel {
        name: "EveryClause".to_string(),
        inputs: vec![loaded],
        outputs: Vec::new(),
        source_location: None,
    });

    let rendered =
        sce_build::forge::pseudo::render(&document).expect("the renderer covers a transform");
    let read_back = unpseudo::parse(&rendered).unwrap_or_else(|e| {
        panic!("the reader refused a rendering of its own renderer:\n{rendered}\n{e:?}")
    });

    assert_eq!(
        unpseudo::ir_for_comparison(&document).expect("a model serialises"),
        unpseudo::ir_for_comparison(&read_back).expect("a model serialises"),
        "a clause was lost between the renderer and the reader:\n{rendered}"
    );
}

/// A local reads back with exactly the initializer its type allows: none
/// for a bytes buffer, which starts empty, and one for every other type —
/// the split the parser enforces on the document.
///
/// The model used to spell "no initializer" as an empty string, so the
/// buffer rendered as `var out: bytes cap 4 = ` and read back as the same
/// empty string: the round trip held while the page showed a reviewer a
/// dangling `=`. The rendered line is therefore asserted whole, and each
/// half of the split is refused when it is written the other way.
#[test]
fn a_local_reads_back_with_exactly_the_initializer_its_type_allows() {
    use sce_build::forge::model::{
        AlgorithmModel, AlgorithmParam, AlgorithmSignature, AlgorithmStmt, AlgorithmValueType,
        ForgeDocument, SceType,
    };
    use sce_build::forge::value_type::Bound;

    let document = ForgeDocument::Algorithm(AlgorithmModel {
        name: "pack".to_string(),
        signature: AlgorithmSignature {
            params: vec![AlgorithmParam {
                name: "b".to_string(),
                sce_type: AlgorithmValueType::Scalar(SceType::Uint8),
                type_spelling: None,
                inout: false,
                inout_spelling: None,
                bound: None,
            }],
            return_type: Some(AlgorithmValueType::Bytes {
                max: Some(Bound::of(4)),
            }),
            may_fail: false,
            evaluated_at_build: false,
            ensures: Vec::new(),
            budget: None,
            exemptions: Vec::new(),
        },
        consts: Vec::new(),
        body: vec![
            AlgorithmStmt::Var {
                name: "out".to_string(),
                name_spelling: None,
                sce_type: AlgorithmValueType::Bytes {
                    max: Some(Bound::of(4)),
                },
                init: None,
                type_spelling: None,
                init_spelling: None,
                capacity_spelling: None,
            },
            AlgorithmStmt::Var {
                name: "n".to_string(),
                name_spelling: None,
                sce_type: AlgorithmValueType::Scalar(SceType::Uint8),
                init: Some("b".to_string()),
                type_spelling: None,
                init_spelling: None,
                capacity_spelling: None,
            },
            AlgorithmStmt::Append {
                target: "out".to_string(),
                target_spelling: None,
                expr: "n".to_string(),
                expr_spelling: None,
            },
            AlgorithmStmt::Return {
                expr: Some("out".to_string()),
                expr_spelling: None,
            },
        ],
        test_vectors: Vec::new(),
        source_location: None,
    });

    let rendered =
        sce_build::forge::pseudo::render(&document).expect("the renderer covers an algorithm");
    assert!(
        rendered
            .lines()
            .any(|line| line.trim_end() == "  var out: bytes cap 4"),
        "a bytes buffer must render without an initializer:\n{rendered}"
    );
    let read_back = unpseudo::parse(&rendered).unwrap_or_else(|e| {
        panic!("the reader refused a rendering of its own renderer:\n{rendered}\n{e:?}")
    });
    assert_eq!(
        unpseudo::ir_for_comparison(&document).expect("a model serialises"),
        unpseudo::ir_for_comparison(&read_back).expect("a model serialises"),
        "a local's initializer was lost between the renderer and the reader:\n{rendered}"
    );

    let buffer_with_init = rendered.replace("var out: bytes cap 4\n", "var out: bytes cap 4 = b\n");
    assert_ne!(
        buffer_with_init, rendered,
        "the buffer line must be rewritten"
    );
    let refusal = unpseudo::parse(&buffer_with_init)
        .expect_err("a bytes buffer written with an initializer must be refused");
    assert!(refusal.why.contains("bytes"), "{refusal:?}");

    let scalar_without_init = rendered.replace("var n: uint8 = b\n", "var n: uint8\n");
    assert_ne!(
        scalar_without_init, rendered,
        "the scalar line must be rewritten"
    );
    let refusal = unpseudo::parse(&scalar_without_init)
        .expect_err("a scalar local written without an initializer must be refused");
    assert!(refusal.why.contains("= <expr>"), "{refusal:?}");
}

/// A budget written as a term of named limits reads back as that term, its
/// value with it, from the line the page writes for it (docs/adr/0169, D2 item
/// 5), and a page whose budget states no positive number nor a term of named
/// limits is refused rather than read as the default.
#[test]
fn a_budget_written_as_a_term_reads_back_as_the_term() {
    use sce_build::forge::model::ForgeDocument;

    let text = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="framed" version="1.0">
  <sce:signature>
    <sce:param name="data" type="bytes[frame_max=64]"/>
    <sce:return type="uint8"/>
    <sce:budget ticks="5 * frame_max=64 + 6"/>
  </sce:signature>
  <sce:body>
    <sce:var name="s" type="uint8" init="0"/>
    <sce:foreach item="b" in="data">
      <sce:assign target="s" expr="s ^ b"/>
    </sce:foreach>
    <sce:return expr="s"/>
  </sce:body>
</scxml>
"#;
    let document = sce_build::forge::parser::parse_forge_with_imports(
        text,
        DocumentLabel::symmetric("framed"),
    )
    .unwrap_or_else(|e| panic!("the document is read: {e:?}"))
    .expect("a forge document")
    .document;
    let ForgeDocument::Algorithm(m) = &document else {
        panic!("an algorithm");
    };
    let budget = m.signature.budget.as_ref().expect("a budget");
    assert_eq!(budget.ticks, 5 * 64 + 6);

    let rendered =
        sce_build::forge::pseudo::render(&document).expect("the renderer covers an algorithm");
    assert!(
        rendered
            .lines()
            .any(|line| line.trim() == "budget 5 * frame_max=64 + 6"),
        "the budget is written as its term:\n{rendered}"
    );
    let read_back = unpseudo::parse(&rendered).unwrap_or_else(|e| {
        panic!("the reader refused a rendering of its own renderer:\n{rendered}\n{e:?}")
    });
    assert_eq!(
        unpseudo::ir_for_comparison(&document).expect("a model serialises"),
        unpseudo::ir_for_comparison(&read_back).expect("a model serialises"),
        "the budget was lost between the renderer and the reader:\n{rendered}"
    );

    let no_budget = rendered.replace("budget 5 * frame_max=64 + 6", "budget 5 * frame_max");
    assert_ne!(no_budget, rendered, "the budget line must be rewritten");
    let refusal = unpseudo::parse(&no_budget).expect_err("a budget that is none is refused");
    assert!(refusal.why.contains("budget"), "{refusal:?}");
}

/// A machine's budget written as a term of named limits is written in its head
/// as that term and reads back as it, and a head whose budget is none is
/// refused, as an algorithm's is.
#[test]
fn a_machines_budget_written_as_a_term_reads_back_as_the_term() {
    let text = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="a" datamodel="null" name="relay">
  <sce:budget ticks="8 * (room=4 + 2)"/>
  <state id="a">
    <transition event="go" target="b"/>
  </state>
  <state id="b"/>
</scxml>
"#;
    let model = sce_build::parser::SCXMLParser::new()
        .parse_string(text, "relay")
        .unwrap_or_else(|e| panic!("relay is read: {e:?}"));
    let budget = model.budget.clone().expect("a budget");
    assert_eq!(budget.ticks, 8 * (4 + 2));
    assert_eq!(budget.term.as_deref(), Some("8 * (room=4 + 2)"));
    let document = sce_build::forge::model::ForgeDocument::Statechart(Box::new(model));

    let rendered =
        sce_build::forge::pseudo::render(&document).expect("the renderer covers a statechart");
    assert!(
        rendered.contains("budget: 8 * (room=4 + 2)"),
        "the budget is written as its term:\n{rendered}"
    );
    let read_back = unpseudo::parse(&rendered).unwrap_or_else(|e| {
        panic!("the reader refused a rendering of its own renderer:\n{rendered}\n{e:?}")
    });
    let again =
        sce_build::forge::pseudo::render(&read_back).expect("the renderer covers a statechart");
    assert_eq!(again, rendered);

    let no_budget = rendered.replace("budget: 8 * (room=4 + 2)", "budget: 8 * room");
    assert_ne!(no_budget, rendered, "the budget clause must be rewritten");
    let refusal = unpseudo::parse(&no_budget).expect_err("a budget that is none is refused");
    assert!(refusal.why.contains("budget"), "{refusal:?}");
}

/// An exemption reads back as written, its reason and what answers it nested
/// under its line (docs/adr/0169, D4), on an algorithm's page and on a
/// machine's, and a page whose exemption states no reason is refused.
#[test]
fn an_exemption_reads_back_with_its_reason() {
    use sce_build::forge::model::ForgeDocument;

    let text = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="framed" version="1.0">
  <sce:signature>
    <sce:param name="data" type="bytes[64]"/>
    <sce:return type="uint8"/>
    <sce:budget ticks="16"/>
    <sce:exempt obligation="cost" reason="one walk, read: by a host, once" answers="docs/adr/0169"/>
  </sce:signature>
  <sce:body>
    <sce:var name="s" type="uint8" init="0"/>
    <sce:foreach item="b" in="data">
      <sce:assign target="s" expr="s ^ b"/>
    </sce:foreach>
    <sce:return expr="s"/>
  </sce:body>
</scxml>
"#;
    let document = sce_build::forge::parser::parse_forge_with_imports(
        text,
        DocumentLabel::symmetric("framed"),
    )
    .unwrap_or_else(|e| panic!("the document is read: {e:?}"))
    .expect("a forge document")
    .document;
    let ForgeDocument::Algorithm(m) = &document else {
        panic!("an algorithm");
    };
    assert_eq!(m.signature.exemptions.len(), 1);

    let rendered =
        sce_build::forge::pseudo::render(&document).expect("the renderer covers an algorithm");
    for line in [
        "exempt cost",
        "reason one walk, read: by a host, once",
        "answers docs/adr/0169",
    ] {
        assert!(
            rendered.lines().any(|written| written.trim() == line),
            "no line {line:?}:\n{rendered}"
        );
    }
    let read_back = unpseudo::parse(&rendered).unwrap_or_else(|e| {
        panic!("the reader refused a rendering of its own renderer:\n{rendered}\n{e:?}")
    });
    assert_eq!(
        unpseudo::ir_for_comparison(&document).expect("a model serialises"),
        unpseudo::ir_for_comparison(&read_back).expect("a model serialises"),
        "the exemption was lost between the renderer and the reader:\n{rendered}"
    );
    let no_reason: String = rendered
        .lines()
        .filter(|line| !line.trim().starts_with("reason "))
        .map(|line| format!("{line}\n"))
        .collect();
    assert_ne!(no_reason, rendered, "the reason line must be removed");
    let refusal = unpseudo::parse(&no_reason).expect_err("an exemption with no reason is refused");
    assert!(refusal.why.contains("reason"), "{refusal:?}");

    let machine = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="a" datamodel="null" name="relay">
  <sce:exempt obligation="cost" reason="a machine's reason"/>
  <state id="a">
    <transition event="go" target="b"/>
  </state>
  <state id="b"/>
</scxml>
"#;
    let model = sce_build::parser::SCXMLParser::new()
        .parse_string(machine, "relay")
        .unwrap_or_else(|e| panic!("relay is read: {e:?}"));
    assert_eq!(model.exemptions.len(), 1);
    let document = ForgeDocument::Statechart(Box::new(model));
    let rendered =
        sce_build::forge::pseudo::render(&document).expect("the renderer covers a statechart");
    assert!(
        rendered
            .lines()
            .any(|line| line.trim() == "reason a machine's reason"),
        "the machine's exemption is written:\n{rendered}"
    );
    let read_back = unpseudo::parse(&rendered).unwrap_or_else(|e| {
        panic!("the reader refused a rendering of its own renderer:\n{rendered}\n{e:?}")
    });
    let again =
        sce_build::forge::pseudo::render(&read_back).expect("the renderer covers a statechart");
    assert_eq!(again, rendered);
}
