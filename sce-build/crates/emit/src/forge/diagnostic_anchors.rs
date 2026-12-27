// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Whether what the pipeline raises of a statechart carries the anchor of the node
//! it is about (SCE_ERROR_CONTRACT.md §2.1.2): the documents that raise each code,
//! run through every stage, held to what
//! [`crate::forge::diagnostic::anchor_carriage`] says of the code.

use crate::forge::diagnostic::{
    anchor_carriage, AnchorCarriage, Diagnostic, NoAnchor, Pipeline, ToDiagnostics,
    ALL_DIAGNOSTIC_CODES,
};

/// The contract, asserted over **documents** instead of codes.
///
/// > For any document that produced an anchor index, every
/// > diagnostic whose location lies inside an anchored region
/// > reaches the wire with a non-empty `spec_provenance`.
///
/// # Why this exists next to the per-code roster
///
/// The roster answers "has this code been shown to carry", and
/// that question has a blind spot it cannot close: it only sees
/// the codes it lists, and it is fed by `run_scenario`, which is a
/// HAND-MAINTAINED list of pipeline stages. A seventh stage added
/// next year, raising on an anchored node and forgetting to
/// resolve, breaks the contract while every roster entry stays
/// exactly as true as it was. That is the Item 6 shape one level
/// up — a promise nothing asks about.
///
/// This test asks about the promise itself. It takes no view on
/// which code appeared or which stage produced it: whatever came
/// out, if it points inside a region the document anchored, it
/// must carry that anchor.
///
/// # Why parse failures are outside it, structurally
///
/// The index is built at the END of a successful parse
/// (`parser.rs`, right after the model is otherwise complete), so
/// a document that fails to parse produces none — there is no
/// "anchored region" for the premise to be true of. The four
/// mid-parse sites that thread by hand are therefore not an
/// exemption carved out here; they sit outside the quantifier
/// because the thing it quantifies over does not exist yet. RFC
/// §4.1 states the same split from the other side.
///
/// # Why `enclosing` is a fair oracle here
///
/// It is the same lookup the resolvers use, so this is not a check
/// that `enclosing` is *correct* — it is a check that the pipeline
/// CALLED it. That is the failure being guarded: a stage that
/// knows the node and never asks. A wrong `enclosing` would be a
/// different defect, and `anchor_index`'s own tests are where it
/// is measured.
#[test]
fn every_diagnostic_inside_an_anchored_region_carries_it() {
    let label = "anchor_contract";
    let mut examined = 0usize;

    for (_, scxml) in carrying_scenarios() {
        let Ok(model) = crate::parser::SCXMLParser::new().parse_string(scxml, label) else {
            // No parse, no index — outside the quantifier.
            continue;
        };
        assert!(
            !model.anchor_index.is_empty(),
            "a fixture declared no anchored region, so every record \
             it produces is vacuously fine and measures nothing",
        );
        // Resolution is deliberately refused when the recorded and
        // authored coordinate spaces differ, so a preprocessed
        // document would fail this for a reason the contract
        // endorses. These fixtures run no preprocessor; asserted
        // rather than assumed, because a later fixture might.
        assert!(
            model.authored_positions.is_none(),
            "this fixture was preprocessed, so `enclosing` is being \
             asked about rows in a different space than the index's",
        );

        for diagnostic in run_scenario(scxml) {
            let Some(location) = diagnostic.location.as_ref() else {
                continue;
            };
            let at = crate::forge::error::SourceLocation {
                file: location.file.clone(),
                line: location.line,
                col: location.col,
            };
            if model.anchor_index.enclosing(&at).is_empty() {
                continue;
            }
            examined += 1;
            assert!(
                !diagnostic.spec_provenance.is_empty(),
                "`{}` was raised at {}:{:?}, which lies inside a \
                 region this document anchored, and reached the wire \
                 with an empty `spec_provenance`. Per §2.1.2 empty \
                 means 'no enclosing node carried an anchor', and \
                 one did — so the stage that raised this knew the \
                 node and never asked for its anchor. Wire that \
                 stage's exit through `SCXMLModel::with_enclosing_anchor` \
                 (or `enclosing_anchors`, if its records never \
                 become a `Located`).",
                diagnostic.code.as_str(),
                location.file,
                location.line,
            );
        }
    }

    // An empty sweep prints the same green as a clean one. The
    // floor is what makes the assertions above evidence: it is set
    // under today's count so ordinary fixture growth does not move
    // it, and far above zero so a corpus that stopped producing
    // located records cannot pass silently.
    assert!(
        examined >= 15,
        "the invariant examined {examined} anchored records, which \
         is too few to mean anything — the corpus stopped producing \
         located diagnostics inside anchored regions",
    );
}

/// A record's anchors must be the ones its OWN coordinate names.
///
/// The sibling above asks whether the stage asked at all, and
/// non-emptiness is the right predicate for that question. It
/// cannot see a different failure: a record whose LOCATION and
/// whose ANCHORS disagree. A stage that resolves from one position
/// and publishes another sends the reader to a paragraph its own
/// coordinate does not reach — and every anchored record it emits
/// is non-empty while it does so, so the sibling stays green.
///
/// # Why equality is the predicate
///
/// An anchored node IS a region, so for any position inside it the
/// innermost enclosing region's anchors and that node's own
/// anchors are the same list. The hand-threading regime therefore
/// needs no exemption here: where it runs on a document that
/// parsed, it threads the anchors of the node it located on, which
/// is what the lookup answers. Anything other than equality is a
/// record citing a paragraph its coordinate does not reach.
///
/// ⚠ What this CANNOT see is a record located too COARSELY —
/// pointing at the ancestor when the fault is in the child. There
/// its coordinate and its anchors agree, so equality is silent.
/// Catching that needs to know where the complaint SHOULD point,
/// which is fixture knowledge rather than a corpus property, and
/// [`a_diagnostic_carries_the_innermost_anchor_not_its_ancestors`]
/// is where it is stated.
#[test]
fn a_records_anchors_are_the_ones_its_own_location_names() {
    let label = "anchor_contract";
    let mut examined = 0usize;
    let mut examined_where_it_could_differ = 0usize;

    for (code, scxml) in carrying_scenarios() {
        let Ok(model) = crate::parser::SCXMLParser::new().parse_string(scxml, label) else {
            // No parse, no index — outside the quantifier, for the
            // reason the sibling states.
            continue;
        };
        // A document with one anchored region answers the same
        // list for every position inside it, so a record there
        // cannot make the two sides of this comparison disagree.
        // Counted so the floor below can refuse a corpus that has
        // quietly lost the only documents this gate can measure.
        let could_differ = model.anchor_index.len() >= 2;
        for diagnostic in run_scenario(scxml) {
            let Some(location) = diagnostic.location.as_ref() else {
                continue;
            };
            let at = crate::forge::error::SourceLocation {
                file: location.file.clone(),
                line: location.line,
                col: location.col,
            };
            let named = model.anchor_index.enclosing(&at);
            if named.is_empty() {
                continue;
            }
            examined += 1;
            if could_differ {
                examined_where_it_could_differ += 1;
            }
            assert_eq!(
                diagnostic.spec_provenance.as_slice(),
                named,
                "`{}` (scenario `{code}`) publishes the location \
                 {}:{:?} and the anchors {:?}, but the innermost \
                 anchored region enclosing that position declares \
                 {:?}. The two disagree, so a reader who opens the \
                 cited paragraph is reading about somewhere else. \
                 Resolve from the coordinate the record publishes, \
                 or publish the coordinate it resolved from.",
                diagnostic.code.as_str(),
                location.file,
                location.line,
                diagnostic.spec_provenance,
                named,
            );
        }
    }

    // The same floor as the sibling and for the same reason: an
    // empty sweep prints the green of a clean one.
    assert!(
        examined >= 15,
        "the correspondence examined {examined} anchored records, \
         which is too few to mean anything",
    );
    // ⭐ The floor that makes the assertion above evidence rather
    // than arithmetic. Measured 2026-09-15, BEFORE `NESTED_ANCHORS`
    // joined the corpus: all 23 scenario documents declared
    // exactly one anchor, so every comparison this gate made was
    // between the only answer available and itself. It would have
    // passed against a resolver that ignored position entirely.
    assert!(
        examined_where_it_could_differ >= 1,
        "every record examined came from a document with a single \
         anchored region, where the innermost enclosing anchor and \
         every other candidate are the same list. The comparison \
         above cannot fail under that corpus, so it measured \
         nothing — restore a scenario that NESTS anchors (see \
         `NESTED_ANCHORS`) rather than relaxing this floor",
    );
}

/// ⭐ The word §3 chose is **innermost**, and until this landed the
/// corpus could not tell it from *any*.
///
/// Measured 2026-09-15, before [`NESTED_ANCHORS`] existed: all 23
/// documents in [`carrying_scenarios`] declared exactly ONE
/// anchor. For a single-anchor document the innermost enclosing
/// region, the outermost, and "whichever one was found first" are
/// the same list — so every end-to-end gate on this axis was being
/// satisfied by an answer that never had to choose.
/// `anchor_index`'s `the_innermost_of_two_nested_anchors_wins`
/// pins that the LOOKUP picks the innermost; nothing pinned that
/// what reaches the wire is what the lookup would have answered.
/// Two halves, each measured, with no gate joining them.
///
/// This is the case RFC §3 argues from, one level deeper than the
/// golden Atomic 4 asked for: the ancestor is anchored AND so is
/// the child the complaint is about. The honest answer is the
/// child's paragraph. An implementation that resolved from the
/// node it happened to be holding, or that located the complaint
/// on the enclosing `<state>`, would carry the ancestor's anchor,
/// be non-empty, agree with its own published coordinate, and pass
/// every other gate in this module.
#[test]
fn a_diagnostic_carries_the_innermost_anchor_not_its_ancestors() {
    let model = crate::parser::SCXMLParser::new()
        .parse_string(NESTED_ANCHORS, "anchor_contract")
        .expect("the nested fixture parses");
    assert_eq!(
        model.anchor_index.len(),
        2,
        "the fixture must anchor two NESTED regions — with one, \
         the innermost answer cannot be told from any other, which \
         is the blind spot this test exists to close",
    );

    let diagnostics = run_scenario(NESTED_ANCHORS);
    let guard: Vec<&Diagnostic> = diagnostics
        .iter()
        .filter(|d| d.code.as_str() == "scxml/always-false-guard")
        .collect();
    assert!(
        !guard.is_empty(),
        "the fixture stopped raising the code it is built on, so it \
         measures nothing; it produced {:?}",
        diagnostics
            .iter()
            .map(|d| d.code.as_str())
            .collect::<Vec<_>>(),
    );

    for diagnostic in guard {
        let carried: Vec<&str> = diagnostic
            .spec_provenance
            .iter()
            .map(|p| p.doc_id.as_str())
            .collect();
        assert_eq!(
            carried,
            vec![INNER],
            "the always-false guard is on a `<transition>` anchored \
             at {INNER}, sitting inside a `<state>` anchored at \
             {OUTER}. It reached the wire carrying {carried:?}. \
             Carrying {OUTER} is the failure §3 names: the reader is \
             sent to the ancestor's paragraph for a fault the \
             document anchored to its own.",
        );
    }
}

/// The ancestor's document — the answer that would be wrong.
const OUTER: &str = "OEM-DIAG-SPEC";

/// The `<transition>`'s own document — the honest answer.
const INNER: &str = "OEM-TIMING-REQ";

/// The `scxml/always-false-guard` scenario with ONE attribute
/// added: the transition the lint is about carries its own anchor,
/// inside a `<state>` that carries a different one.
///
/// It is a `const` rather than an inline literal because two
/// things need the same document and they must not drift apart.
/// [`a_diagnostic_carries_the_innermost_anchor_not_its_ancestors`]
/// names which anchor must win; [`carrying_scenarios`] puts the
/// document into the corpus walk, and that half is not decoration.
/// Without a document whose innermost and outermost answers
/// DIFFER, [`a_records_anchors_are_the_ones_its_own_location_names`]
/// compares two things that cannot disagree — every anchored
/// record in a single-anchor document carries the only anchor
/// there is — so it would be a gate whose subject is absent from
/// its own corpus.
const NESTED_ANCHORS: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                         xmlns:sce="http://sce.dev/ext"
                         version="1.0" initial="live">
                     <state id="live" initial="a"
                            sce:provenance="OEM-DIAG-SPEC@D#3.4.2:112">
                       <state id="a">
                         <transition event="go" cond="false" target="a"
                                     sce:provenance="OEM-TIMING-REQ@B#7.1"/>
                       </state>
                     </state>
                   </scxml>"#;

/// The roster knows only what a scenario exercises, and that bound
/// is named here rather than left to be inferred.
///
/// ⚠ The bucket read `AwaitingResolver` until this measurement
/// renamed it — *"the resolver exists and is wired, so this names
/// remaining work rather than a missing mechanism"*.
/// For the members a scenario exercises that is true. For the rest
/// it asserts a cause nobody measured: the roster learns a code
/// carries by EXECUTING it, so a code no scenario raises is not
/// awaiting a resolver — nothing is known about it at all, and the
/// missing piece is a scenario.
///
/// ⚠⚠ THE COUNT HAS A CEILING, and it is not the number of codes.
/// `run_scenario` drives six stages — the parser,
/// `check_strict_unresolved`, `can_generate_static`,
/// `lint_statechart`, `ecmascript_acceptance::refusals` and
/// `validate_no_std_compatibility`. A code raised anywhere else
/// cannot be reached by ANY scenario, so it can never leave the
/// bucket by being run. Measured 2026-09-14: the mesh family is
/// exactly that case — `compile_scxml_with_imports` validates
/// deploy links during a statechart compile, so those codes are
/// reachable in the real pipeline and unreachable from here.
///
/// So `NotYetMeasured` still mixes two populations: codes nobody
/// has looked at, and codes this harness cannot look at. Do not
/// read the number below as work a scenario author can finish.
/// Splitting it needs a derivation of which stage raises each
/// code, which the tree does not have — every attempt to count it
/// from producer names measured the grep instead of the tree.
///
/// This does not move the classification, because it cannot:
/// [`anchor_carriage`] is a compile-time match and the corpus is
/// test-only, and coupling the two would make production code
/// depend on a test fixture. What it does instead is make the
/// bound VISIBLE and stop it shrinking silently — the failure this
/// whole item exists to refuse is not a wrong answer, it is no
/// answer given quietly.
#[test]
fn the_roster_knows_only_what_a_scenario_exercises() {
    let exercised: std::collections::BTreeSet<&'static str> = carrying_scenarios()
        .into_iter()
        .map(|(code, _)| code)
        .collect();

    let mut debt_with_scenario = 0usize;
    let mut debt_unmeasured: Vec<&'static str> = Vec::new();
    for &code in ALL_DIAGNOSTIC_CODES {
        if matches!(
            anchor_carriage(code, Pipeline::Statechart),
            AnchorCarriage::Registered(NoAnchor::NotYetMeasured)
        ) {
            if exercised.contains(code.as_str()) {
                debt_with_scenario += 1;
            } else {
                debt_unmeasured.push(code.as_str());
            }
        }
    }

    println!(
        "anchor roster: {} code(s) total, {} exercised by a scenario; \
         of the `NotYetMeasured` bucket, {debt_with_scenario} were \
         executed and did not carry, {} are UNMEASURED — no scenario \
         raises them, so nothing is known about them (and some of \
         them no scenario CAN raise: this harness drives six stages, \
         and a code raised outside them is out of its reach)",
        ALL_DIAGNOSTIC_CODES.len(),
        exercised.len(),
        debt_unmeasured.len(),
    );

    // A floor on the corpus, not on the debt. The debt is meant to
    // fall; what must not fall is how much of it anyone has looked
    // at, and a corpus that shrank would make the roster quieter
    // rather than truer.
    assert!(
        exercised.len() >= 21,
        "the scenario corpus has shrunk to {} — the roster learns only \
         by executing, so a smaller corpus means less is known while \
         the registration text goes on claiming a resolver is the \
         missing piece",
        exercised.len(),
    );

    // Non-vacuity in the other direction: if this ever reaches zero
    // the unmeasured majority is gone and this test should be
    // retired with the residue it tracks, not left passing.
    assert!(
        !debt_unmeasured.is_empty(),
        "no registered code is unmeasured any more — every code a \
         scenario does not raise has left the debt bucket. Retire \
         this test along with the residue it was written to name.",
    );
}

/// Every code either carries the enclosing anchor or is registered
/// with the reason it cannot. Nothing is unclassified.
///
/// The exhaustive match in [`anchor_carriage`] is what makes this
/// true at compile time; this test is what makes the classification
/// mean something at run time. Three directions, the shape
/// `hook_ci_parity`'s `CI_ONLY` established:
///
///   1. every code is classified — by construction, no `_` arm;
///   2. a code that claims to carry must be DEMONSTRATED carrying,
///      by a record the pipeline actually produced;
///   3. a registration must not be stale — a code observed
///      carrying while registered as not-carrying is red.
#[test]
fn every_code_carries_the_enclosing_anchor_or_is_registered() {
    // (0) The Forge axis is answered, for every code, by the one
    //     rule the anchorless-kind proof backs. Asserted rather
    //     than assumed so that a later edit cannot quietly turn it
    //     into a per-code judgement — which is the guessing the
    //     axis split exists to remove.
    for &code in ALL_DIAGNOSTIC_CODES {
        assert_eq!(
            anchor_carriage(code, Pipeline::ForgeKind),
            AnchorCarriage::SatisfiedByAnchorlessKind,
            "`{}` is classified per-code on the Forge axis. That \
             axis has one answer for every code, held by \
             `a_forge_document_has_no_anchor_for_a_diagnostic_to_carry`; \
             deciding it per code means deciding which pipeline \
             raises the code, which no census answered.",
            code.as_str(),
        );
    }

    // (1) Classification is total on the statechart axis. The match
    //     cannot be reached with an unclassified code, but a roster
    //     that reached nothing would satisfy (2) and (3) vacuously,
    //     so count it.
    let mut carries: Vec<&'static str> = Vec::new();
    let mut registered: Vec<(&'static str, NoAnchor)> = Vec::new();
    for &code in ALL_DIAGNOSTIC_CODES {
        match anchor_carriage(code, Pipeline::Statechart) {
            AnchorCarriage::Carries => carries.push(code.as_str()),
            AnchorCarriage::SatisfiedByAnchorlessKind => panic!(
                "`{}` claims the anchorless-kind case on the \
                 STATECHART axis. A statechart carries \
                 `sce:provenance`, so that case cannot apply to it \
                 — the record either resolves or is registered.",
                code.as_str(),
            ),
            AnchorCarriage::Registered(why) => registered.push((code.as_str(), why)),
        }
    }
    assert_eq!(
        carries.len() + registered.len(),
        ALL_DIAGNOSTIC_CODES.len(),
        "the roster reached {} of {} codes",
        carries.len() + registered.len(),
        ALL_DIAGNOSTIC_CODES.len(),
    );
    assert!(
        !carries.is_empty(),
        "no code carries the enclosing anchor. The contract would be \
         vacuous and every later atomic would have nothing to shrink.",
    );

    // (2) A claim to carry is demonstrated, not asserted. Each
    //     code below is raised through the REAL pipeline on a
    //     document whose node is anchored, and the resulting
    //     record must arrive with a non-empty `spec_provenance`.
    //     A golden would not do: goldens are hand-built, so one
    //     could carry anchors a producer never attaches.
    let demonstrated = codes_demonstrated_carrying();
    for code in &carries {
        assert!(
            demonstrated.contains(code),
            "`{code}` is classified as carrying the enclosing anchor, \
             but no scenario in `carrying_scenarios` demonstrates it. \
             A classification nothing executes is the same promise \
             `spec_provenance` made in Item 6 and kept empty for four \
             months: add the scenario, or register the code.",
        );
    }

    // (3) A registration must not describe a code that already
    //     carries. Observed from the same executed scenarios, so
    //     moving a producer without moving the roster entry is red
    //     rather than silent.
    for (code, _) in &registered {
        assert!(
            !demonstrated.contains(code),
            "`{code}` is registered as not carrying an enclosing \
             anchor, but a scenario demonstrates it carrying one. The \
             registration is stale — move it to `Carries`. An \
             exemption that describes nothing reads as coverage of a \
             decision already reversed.",
        );
    }

    // Every registration carries a reason a reader can weigh.
    // `hook_ci_parity::CI_ONLY` uses 60 characters as the floor for
    // "not a label"; these explain a contract rather than a skipped
    // command, so they are held to more.
    for (code, why) in &registered {
        assert!(
            why.why().len() > 200,
            "the registration for `{code}` needs a reason a reader can \
             act on, not a label; got {} chars",
            why.why().len(),
        );
    }
}

/// Documents that raise one code each on an anchored node, run
/// through the production parser.
///
/// The population is deliberately the codes that CLAIM to carry —
/// this is the evidence behind that claim, not a sample of the
/// whole enum. It grows as the roster shrinks, and the growth is
/// what each later atomic delivers.
fn carrying_scenarios() -> Vec<(&'static str, &'static str)> {
    vec![
        // ⚠ `validation/dynamic-features` is NOT a scenario, and
        // the reason is worth more than the entry would have been:
        // NO DOCUMENT CAN RAISE IT. Its one production site is
        // `analyzer.rs`'s `if model.initial.is_empty()`, and the
        // parser never leaves `initial` empty — a document that
        // omits the attribute is given the default the spec
        // prescribes for it, in `parser.rs`, which is where that
        // clause is cited and bound. Tried
        // 2026-09-14 with exactly that document: the guard
        // answered "produced no diagnostic at all". The only other
        // reference is a unit test that builds the model by hand,
        // bypassing the parser, which is why the site looks live.
        //
        // So its registration is honest but for a reason the enum
        // does not yet name — not awaiting a resolver, not lacking
        // an authored artefact, but unreachable from the only
        // input a scenario has. Left unfiled: this is one
        // instance, and the roster's rule is that a reason is
        // earned by measurement rather than by argument.
        //
        // `validation/duplicate-id` — two `<invoke>` with one id.
        //
        // Added to TEST A PREDICTION rather than to demonstrate
        // carriage: it is raised mid-parse, and `AnchorIndex` is
        // built from the roxmltree root only after the model is
        // otherwise complete, so a parse that REJECTS never
        // reaches the line that builds it. The prediction is that
        // this code executes and does not carry. If it carries,
        // the model of parse-time raises is wrong and the roster
        // says so — which is the only reason to write a scenario
        // whose answer one thinks one already knows.
        //
        // ⭐ MEASURED, and the prediction held: it executes and
        // does not carry. The sharp part is WHY, because it is not
        // the reason the other measured non-carrier has. This
        // record HAS a position — the raise computes one with
        // `text_pos_at` — so positionlessness is not the cause.
        // The cause is that a parse error returns straight out of
        // `parse_string`, and every stage that resolves an anchor
        // runs after it. Two measured non-carriers, two different
        // reasons, neither of them "awaiting a resolver".
        (
            "validation/duplicate-id",
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                         xmlns:sce="http://sce.dev/ext"
                         version="1.0" initial="s0" datamodel="ecmascript"
                         sce:provenance="OEM-DIAG-SPEC@D#3.4.2:112">
                     <state id="s0">
                       <invoke id="inv" type="scxml" src="child.scxml"/>
                       <invoke id="inv" type="scxml" src="child.scxml"/>
                     </state>
                   </scxml>"#,
        ),
        // `expression/parse-mismatch` — an unclosed group. Raised
        // by the parser's `expect`, which is the only thing that
        // reports "wanted this token, got that one"; `ecmascript/`
        // is its home, so a statechart reaches it.
        (
            "expression/parse-mismatch",
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                         xmlns:sce="http://sce.dev/ext"
                         version="1.0" initial="s0" datamodel="ecmascript"
                         sce:provenance="OEM-DIAG-SPEC@D#3.4.2:112">
                     <datamodel><data id="v" expr="0"/></datamodel>
                     <state id="s0">
                       <onentry>
                         <assign location="v" expr="(1"/>
                       </onentry>
                     </state>
                   </scxml>"#,
        ),
        // `expression/literal-not-callable` — a call on a literal.
        // Chosen by derivation rather than one code at a time: of
        // the fifteen `ExprError` variants the acceptance walk can
        // report, only those with a producer under `ecmascript/`
        // are reachable from a statechart at all, and three of the
        // five undemonstrated ones live solely in `forge/expr.rs`.
        // The predicate is where the PRODUCER lives, not whether
        // the error type lists the variant.
        (
            "expression/literal-not-callable",
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                         xmlns:sce="http://sce.dev/ext"
                         version="1.0" initial="s0" datamodel="ecmascript"
                         sce:provenance="OEM-DIAG-SPEC@D#3.4.2:112">
                     <datamodel><data id="v" expr="0"/></datamodel>
                     <state id="s0">
                       <onentry>
                         <assign location="v" expr="1()"/>
                       </onentry>
                     </state>
                   </scxml>"#,
        ),
        // ⚠ `expression/empty` was tried here on 2026-09-14 and
        // is NOT a scenario: an `<assign expr="">` renders no site
        // for the acceptance walk to judge, so the document falls
        // through to the no_std gate and answers with that code
        // instead — the guard said so. `ExprError::Empty` has two
        // producers, `ecmascript/parser.rs` and `forge/expr.rs`,
        // and an empty attribute reaches neither from a statechart:
        // the value is gone before a site exists. Recorded rather
        // than retried, because the next author's instinct is the
        // same document.
        //
        // `expression/invalid-lvalue` — an `<assign location>` that
        // is not an assignable target. Chosen because the
        // ECMAScript acceptance walk resolves its own anchors
        // (Atomic 5), so unlike the script case below this one can
        // answer "carries" rather than only earning a
        // registration.
        (
            "expression/invalid-lvalue",
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                         xmlns:sce="http://sce.dev/ext"
                         version="1.0" initial="s0" datamodel="ecmascript"
                         sce:provenance="OEM-DIAG-SPEC@D#3.4.2:112">
                     <state id="s0">
                       <onentry>
                         <assign location="'not an lvalue'" expr="1"/>
                       </onentry>
                     </state>
                   </scxml>"#,
        ),
        // `scxml/top-level-script-unloaded` — §scxml-5.8. The
        // anchor is on `<scxml>` and the complaint is about a
        // `<script>` inside it, so this is the enclosing case the
        // clause exists for rather than an exact-node match.
        //
        // Added 2026-09-14 as the first payment on the residue the
        // roster made visible: 317 of 360 codes were raised by no
        // scenario at all, so the roster knew nothing about them.
        // A scenario is the only thing that can change that — the
        // roster learns a code carries by EXECUTING it, never by
        // asserting it.
        //
        // ⚠ The empty `<script/>` and not a `src` that fails to
        // load, though both reject per §scxml-5.8. The src arm
        // reads the file only `if let Some(dir) = base_dir`, and a
        // scenario parses from a string with no base dir — so a
        // missing `src` is never read, never fails, and the
        // document sails on to the no_std gate, which refuses
        // every script-bearing document and answers with its own
        // code instead. The guard said so in as many words.
        //
        // ⚠ Measured, and it does NOT carry — the first member of
        // the debt bucket whose registration is earned rather than
        // assumed. The reason is a third one, distinct from both
        // the enum names: the record reaches the wire through
        // `Located::new(err, label, None, None)` — a file with no
        // line. `SCE_ERROR_CONTRACT.md` §2.1.2 keys the anchor
        // index by POSITION, so a coordinate with no line is
        // inside no span and no anchor can enclose it. That is not
        // a resolver's to fix and not a coordinate anyone dropped:
        // 9 production sites construct a positionless `Located`
        // (a grep finds 11; two are test fixtures), `ForgeError`
        // carries no position of its own for a wrapper to discard,
        // and §2.2 sanctions the shape outright — the complaint
        // belongs to the document, not to a node in it.
        //
        // Left in `NotYetMeasured` deliberately. One measured
        // instance is not a category, and this roster's whole
        // discipline is that a reason is earned by execution; the
        // next scenarios say whether a third variant is owed.
        (
            "scxml/top-level-script-unloaded",
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                         xmlns:sce="http://sce.dev/ext"
                         version="1.0" initial="s0" datamodel="ecmascript"
                         sce:provenance="OEM-DIAG-SPEC@D#3.4.2:112">
                     <script/>
                     <state id="s0"/>
                   </scxml>"#,
        ),
        // `validation/duplicate-requirement-id` — raised inside
        // `collect_sce_req`, which runs after the anchors are read
        // precisely so this record can name them.
        (
            "validation/duplicate-requirement-id",
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                         xmlns:sce="http://sce.dev/ext"
                         version="1.0" initial="s0">
                     <state id="s0" sce:req="REQ_A REQ_A"
                            sce:provenance="OEM-DIAG-SPEC@D#3.4.2:112"/>
                   </scxml>"#,
        ),
        // `validation/unresolved-placeholder` — raised by
        // `check_strict_unresolved`, which walks the finished model
        // and therefore has the node in hand.
        (
            "validation/unresolved-placeholder",
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                         xmlns:sce="http://sce.dev/ext"
                         version="1.0" initial="s0">
                     <state id="s0" sce:unresolved="tbd_threshold"
                            sce:provenance="OEM-DIAG-SPEC@D#3.4.2:112"/>
                   </scxml>"#,
        ),
        // `validation/invalid-reference` — the case this whole
        // item exists for, and the one the RFC measured returning
        // `null` (§1). The anchor is on the enclosing `<state>`;
        // the complaint is about the `<transition>` inside it,
        // which declares no anchor of its own. Nothing threads
        // anything here: `scxml_references::validate` never sees
        // an anchor, and the record arrives carrying one because
        // the gate it leaves through resolved it from the
        // location.
        //
        // Keeping this scenario honest in the direction that
        // matters: the anchor must NOT be on the transition. An
        // anchor there would be answered by exact match, and the
        // enclosing rule — the substantive half of §2.1.2 — would
        // go untested while the test still passed.
        (
            "validation/invalid-reference",
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                         xmlns:sce="http://sce.dev/ext"
                         version="1.0" initial="s0">
                     <state id="s0" sce:provenance="OEM-DIAG-SPEC@D#3.4.2:112">
                       <transition event="go" target="no_such_state"/>
                     </state>
                   </scxml>"#,
        ),
        // ── The three design-time lints (Item 8 Atomic 3) ──
        //
        // Every one of the seven is anchored the same way and for
        // the reason the `validation/invalid-reference` scenario
        // above states: the anchor sits on an enclosing `<state>`
        // that is NOT the subject of the complaint and NOT its
        // parent's only path to it, so an exact-match resolver
        // would answer nothing and the test would still pass. The
        // enclosing rule is the substantive half of §2.1.2 and
        // this is the only place it is measured.
        //
        // They also have to reach the lint stage, which means
        // passing `can_generate_static` first — so each document
        // is a valid statechart that a W3C Interpreter would run.
        // That is the point of the lints: they reject legal SCXML.

        // `scxml/dead-transition` — an orphan that carries an
        // edge. The record is located on the `<transition>`, so
        // the lookup climbs out of an unanchored `<state>` to
        // reach `live`.
        (
            "scxml/dead-transition",
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                         xmlns:sce="http://sce.dev/ext"
                         version="1.0" initial="live">
                     <state id="live" initial="a"
                            sce:provenance="OEM-DIAG-SPEC@D#3.4.2:112">
                       <state id="a"/>
                       <state id="orphan">
                         <transition event="go" target="a"/>
                       </state>
                     </state>
                   </scxml>"#,
        ),
        // `scxml/unreachable-state` — the same orphan with no
        // edge, which is what decides between the two codes.
        (
            "scxml/unreachable-state",
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                         xmlns:sce="http://sce.dev/ext"
                         version="1.0" initial="live">
                     <state id="live" initial="a"
                            sce:provenance="OEM-DIAG-SPEC@D#3.4.2:112">
                       <state id="a"/>
                       <state id="orphan"/>
                     </state>
                   </scxml>"#,
        ),
        // `scxml/non-exhaustive-event-handling` — `a` handles
        // `tick`, its sibling `b` does not, and `go` gives the two
        // the common ground the report requires. The subject is
        // the compound `dispatch`, one level below the anchor.
        (
            "scxml/non-exhaustive-event-handling",
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                         xmlns:sce="http://sce.dev/ext"
                         version="1.0" initial="live">
                     <state id="live" initial="dispatch"
                            sce:provenance="OEM-DIAG-SPEC@D#3.4.2:112">
                       <state id="dispatch" initial="a">
                         <state id="a">
                           <transition event="go" target="b"/>
                           <transition event="tick" target="a"/>
                         </state>
                         <state id="b">
                           <transition event="go" target="a"/>
                         </state>
                       </state>
                     </state>
                   </scxml>"#,
        ),
        // `scxml/contradictory-unhandled-declaration` — `a`
        // declares `tick` unhandled and handles it.
        (
            "scxml/contradictory-unhandled-declaration",
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                         xmlns:sce="http://sce.dev/ext"
                         version="1.0" initial="live">
                     <state id="live" initial="dispatch"
                            sce:provenance="OEM-DIAG-SPEC@D#3.4.2:112">
                       <state id="dispatch" initial="a">
                         <state id="a" sce:unhandled="tick">
                           <transition event="go" target="b"/>
                           <transition event="tick" target="a"/>
                         </state>
                         <state id="b">
                           <transition event="go" target="a"/>
                         </state>
                       </state>
                     </state>
                   </scxml>"#,
        ),
        // `scxml/stale-unhandled-declaration` — the same document
        // with a declaration that names an event `a` is not a
        // non-handler for, so it is untrue rather than
        // self-contradictory.
        (
            "scxml/stale-unhandled-declaration",
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                         xmlns:sce="http://sce.dev/ext"
                         version="1.0" initial="live">
                     <state id="live" initial="dispatch"
                            sce:provenance="OEM-DIAG-SPEC@D#3.4.2:112">
                       <state id="dispatch" initial="a">
                         <state id="a" sce:unhandled="reset">
                           <transition event="go" target="b"/>
                           <transition event="tick" target="a"/>
                         </state>
                         <state id="b">
                           <transition event="go" target="a"/>
                         </state>
                       </state>
                     </state>
                   </scxml>"#,
        ),
        // `scxml/always-false-guard` — one child, so the
        // exhaustiveness walk has nothing to say and the guard
        // pass is reached.
        (
            "scxml/always-false-guard",
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                         xmlns:sce="http://sce.dev/ext"
                         version="1.0" initial="live">
                     <state id="live" initial="a"
                            sce:provenance="OEM-DIAG-SPEC@D#3.4.2:112">
                       <state id="a">
                         <transition event="go" cond="false" target="a"/>
                       </state>
                     </state>
                   </scxml>"#,
        ),
        // The same code again, on the one document in this corpus
        // that NESTS anchors. It is here for the corpus walks
        // rather than for the roster — the roster already counts
        // this code from the entry above — and it is what stops
        // `a_records_anchors_are_the_ones_its_own_location_names`
        // from comparing two answers that cannot differ. See
        // [`NESTED_ANCHORS`].
        ("scxml/always-false-guard", NESTED_ANCHORS),
        // `scxml/shadowed-transition` — the second `go` is dead
        // because the first is unconditional, and the second is
        // what the record points at.
        (
            "scxml/shadowed-transition",
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                         xmlns:sce="http://sce.dev/ext"
                         version="1.0" initial="live">
                     <state id="live" initial="a"
                            sce:provenance="OEM-DIAG-SPEC@D#3.4.2:112">
                       <state id="a">
                         <transition event="go" target="a"/>
                         <transition event="go" target="a"/>
                       </state>
                     </state>
                   </scxml>"#,
        ),
        // `scxml/recording-intercepted` — `live` records `n` on
        // `tick`, and `a`'s own `tick` transition is taken instead;
        // the record points at `a`'s transition, inside the anchor.
        (
            "scxml/recording-intercepted",
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                         xmlns:sce="http://sce.dev/ext"
                         version="1.0" initial="live" datamodel="ecmascript">
                     <datamodel><data id="n" expr="0"/></datamodel>
                     <state id="live" initial="a"
                            sce:provenance="OEM-DIAG-SPEC@D#3.4.2:112">
                       <transition event="tick"><assign location="n" expr="n + 1"/></transition>
                       <state id="a">
                         <transition event="tick" target="a"/>
                       </state>
                     </state>
                   </scxml>"#,
        ),
        // `scxml/self-send-discarded` — the anchored state sends
        // `announce` to itself and nothing takes it; the record points
        // at that `<send>`, inside the anchor.
        (
            "scxml/self-send-discarded",
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                         xmlns:sce="http://sce.dev/ext"
                         version="1.0" initial="live">
                     <state id="live" sce:provenance="OEM-DIAG-SPEC@D#3.4.2:112">
                       <onentry><send event="announce"/></onentry>
                       <transition event="stop" target="live"/>
                     </state>
                   </scxml>"#,
        ),
        // `scxml/send-delay-invalid` — the anchored state arms a wait
        // with a number and no unit; the record points at that `<send>`,
        // inside the anchor.
        (
            "scxml/send-delay-invalid",
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                         xmlns:sce="http://sce.dev/ext"
                         version="1.0" initial="live">
                     <state id="live" sce:provenance="OEM-DIAG-SPEC@D#3.4.2:112">
                       <onentry><send event="later" delay="10000"/></onentry>
                       <transition event="later" target="live"/>
                     </state>
                   </scxml>"#,
        ),
        // `scxml/parent-send-without-parent` — a one-member set: the
        // `<send>` inside the anchored state is what the record points
        // at, and nothing in the set can be this machine's parent.
        (
            "scxml/parent-send-without-parent",
            r##"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                          xmlns:sce="http://sce.dev/ext"
                          version="1.0" initial="live">
                     <state id="live" sce:provenance="OEM-DIAG-SPEC@D#3.4.2:112">
                       <onentry><send target="#_parent" event="ready"/></onentry>
                       <transition event="go" target="live"/>
                     </state>
                   </scxml>"##,
        ),
        // The four no_std axes — Item 8 Atomic 4. Each document is
        // one a W3C Interpreter runs and every earlier stage
        // accepts; what refuses it is the `--no-std` target, so
        // these are the first scenarios that reach the fifth
        // regime in `run_scenario`.
        //
        // The axes are checked in a fixed order (fs → invoke →
        // script → http), so each document carries its own
        // construct and none of the later ones — otherwise a
        // scenario would demonstrate an axis it is not named for.
        //
        // In all four the anchor is on the enclosing `<state>` and
        // never on the rejected element. That is the case Item 8
        // exists for: exact match answers `null` here, and the
        // record carries an anchor only because the gate resolved
        // it down the containment chain.
        (
            "codegen/no-std-fs-load-not-supported",
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                         xmlns:sce="http://sce.dev/ext"
                         version="1.0" initial="s0">
                     <state id="s0"
                            sce:provenance="OEM-DIAG-SPEC@D#3.4.2:112">
                       <datamodel>
                         <data id="cfg" src="file:cfg.json"/>
                       </datamodel>
                     </state>
                   </scxml>"#,
        ),
        (
            "codegen/no-std-invoke-not-supported",
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                         xmlns:sce="http://sce.dev/ext"
                         version="1.0" initial="parent">
                     <state id="parent"
                            sce:provenance="OEM-DIAG-SPEC@D#3.4.2:112">
                       <invoke id="child" type="http://www.w3.org/TR/scxml/"
                               src="child.scxml"/>
                       <transition event="done.invoke.child" target="done"/>
                     </state>
                     <final id="done"/>
                   </scxml>"#,
        ),
        (
            "codegen/no-std-script-not-supported",
            // The `<data expr>` lives inside the anchored state
            // rather than at document scope, and that placement is
            // load-bearing rather than tidy. This axis locates on
            // the FIRST script-engine cause the analyzer recorded,
            // and a `<data expr>` is one — at document scope it is
            // the first, nothing encloses it, and the record
            // correctly carries no anchor. The scenario would then
            // fail while the wiring was right, which is the
            // fixture testing its own layout instead of the
            // contract.
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                         xmlns:sce="http://sce.dev/ext"
                         version="1.0" initial="s0" datamodel="ecmascript">
                     <state id="s0"
                            sce:provenance="OEM-DIAG-SPEC@D#3.4.2:112">
                       <datamodel><data id="x" expr="0"/></datamodel>
                       <onentry>
                         <script>x = x + 1;</script>
                       </onentry>
                     </state>
                   </scxml>"#,
        ),
        (
            "codegen/no-std-http-not-supported",
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                         xmlns:sce="http://sce.dev/ext"
                         version="1.0" initial="s0">
                     <state id="s0"
                            sce:provenance="OEM-DIAG-SPEC@D#3.4.2:112">
                       <onentry>
                         <send type="http://www.w3.org/TR/scxml/#BasicHTTPEventProcessor"
                               target="http://localhost:8000/event"
                               event="ping"/>
                       </onentry>
                     </state>
                   </scxml>"#,
        ),
        // The ECMAScript acceptance walk — Item 8 Atomic 5. These
        // are `both`-pipeline codes: `forge/expr.rs` raises the
        // same `ExprError` variants on Forge documents, where the
        // empty field is already the true answer because such a
        // document has nowhere to write `sce:provenance`. What was
        // missing was the statechart half, and `refusals` is its
        // only producer — the generator does NOT raise these, it
        // lowers a refused expression to Lua that raises at run
        // time (`filters::lua_that_raises`), so there is no second
        // statechart site to satisfy.
        (
            "expression/unknown-identifier",
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                         xmlns:sce="http://sce.dev/ext"
                         version="1.0" initial="s0" datamodel="ecmascript">
                     <state id="s0"
                            sce:provenance="OEM-DIAG-SPEC@D#3.4.2:112">
                       <datamodel><data id="x" expr="0"/></datamodel>
                       <onentry>
                         <assign location="x" expr="ghost + 1"/>
                       </onentry>
                     </state>
                   </scxml>"#,
        ),
        (
            // A reserved word used as a value — the shape W3C test
            // 344 writes as `cond="return"`. Chosen over a loose
            // `==`, which measured as ACCEPTED here: that is
            // refused only on a guard the event schema has typed,
            // so a scenario built on it demonstrated nothing and
            // fell through to a later stage.
            "expression/unsupported-construct",
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                         xmlns:sce="http://sce.dev/ext"
                         version="1.0" initial="s0" datamodel="ecmascript">
                     <state id="s0"
                            sce:provenance="OEM-DIAG-SPEC@D#3.4.2:112">
                       <datamodel><data id="x" expr="0"/></datamodel>
                       <onentry>
                         <assign location="x" expr="return"/>
                       </onentry>
                     </state>
                   </scxml>"#,
        ),
        // The rest of the `expression/*` family, one document each.
        // They differ only in the refused expression, so they are
        // built from one shape by `expression_scenario` rather than
        // repeated ten times — the anchor placement is the part
        // that must not drift, and one copy of it cannot.
        expression_scenario("expression/property-not-callable", r#"Math.PI()"#),
        expression_scenario("expression/unsupported-builtin", r#"Math.nope(1)"#),
        expression_scenario("expression/namespace-not-callable", r#"Math()"#),
        expression_scenario("expression/namespace-not-a-value", r#"Math"#),
        expression_scenario("expression/unexpected-token", r#"1 +"#),
        // Generation — Item 8 Atomic 7. A `cpp:` guard is a legal
        // document that the Rust backend cannot lower, so it is
        // refused where the target is chosen rather than where the
        // document is read. The anchor is on the enclosing
        // `<state>`; the refusal is about the `<transition>`.
        (
            "generate/unsupported-feature",
            // `<sce:context>` is required, not decoration: a `cpp:`
            // guard names an object the document must declare, and
            // without it the run stops at
            // `validation/missing-context` long before any backend
            // is chosen — measured, after the first version of this
            // fixture did exactly that.
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                         xmlns:sce="http://sce.dev/ext"
                         version="1.0" initial="s0">
                     <!-- No `type=`: the parser reads a C++ type only
                          as `cpp:type` in `urn:sce:cpp`, so an
                          unqualified one was read by nobody. It rode
                          here on the lax wildcard until the grammar
                          declared `<sce:context>`, which is what the
                          declaration is for. -->
                     <sce:context id="hw"/>
                     <state id="s0"
                            sce:provenance="OEM-DIAG-SPEC@D#3.4.2:112">
                       <transition event="go" cond="cpp:hw.ready()"
                                   target="s0"/>
                     </state>
                   </scxml>"#,
        ),
    ]
}

/// One `expression/*` scenario: `expr` refused inside a state that
/// declares an anchor, with nothing else in the document that any
/// earlier stage rejects.
///
/// The anchor sits on the enclosing `<state>` and never on the
/// `<assign>`, which is the whole point of Item 8 — exact match
/// answers `null` here, and the record carries an anchor only
/// because the walk resolved it down the containment chain.
fn expression_scenario(code: &'static str, expr: &str) -> (&'static str, &'static str) {
    // Leaked deliberately: `carrying_scenarios` hands back
    // `&'static str` for every other entry, and one owned `String`
    // among them would widen the signature of the whole roster to
    // carry a lifetime that exists only inside this test binary.
    // A handful of small leaks in a test process is the cheaper
    // half of that trade.
    let doc: &'static str = Box::leak(
        format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
                         xmlns:sce="http://sce.dev/ext"
                         version="1.0" initial="s0" datamodel="ecmascript">
                     <state id="s0"
                            sce:provenance="OEM-DIAG-SPEC@D#3.4.2:112">
                       <datamodel><data id="x" expr="0"/></datamodel>
                       <onentry>
                         <assign location="x" expr="{expr}"/>
                       </onentry>
                     </state>
                   </scxml>"#
        )
        .into_boxed_str(),
    );
    (code, doc)
}

/// Codes a scenario actually produced with a non-empty
/// `spec_provenance`, this run.
fn codes_demonstrated_carrying() -> std::collections::BTreeSet<&'static str> {
    let mut out = std::collections::BTreeSet::new();
    for (code, scxml) in carrying_scenarios() {
        let diagnostics = run_scenario(scxml);
        assert!(
            !diagnostics.is_empty(),
            "the scenario for `{code}` produced no diagnostic at all — \
             it stopped exercising the code it is named for, which \
             would let the claim below pass by testing nothing",
        );
        let matching: Vec<&Diagnostic> = diagnostics
            .iter()
            .filter(|d| d.code.as_str() == code)
            .collect();
        assert!(
            !matching.is_empty(),
            "the scenario for `{code}` raised {:?} instead — re-aim the \
             document at the code it is named for",
            diagnostics
                .iter()
                .map(|d| d.code.as_str())
                .collect::<Vec<_>>(),
        );
        if matching.iter().all(|d| !d.spec_provenance.is_empty()) {
            out.insert(code);
        }
    }
    out
}

/// Parse `scxml` and run the post-parse stages over the model in
/// pipeline order. Returns whatever diagnostics came out.
///
/// Every stage is here because it is a REGIME the contract spans,
/// not because it happened to be convenient: a rejection raised
/// while the model is being built, one raised by a validator that
/// walks the finished model, one raised by the gate both pipelines
/// share, and one raised by a lint that runs only on documents
/// that gate accepted.
fn run_scenario(scxml: &str) -> Vec<Diagnostic> {
    let label = "anchor_contract";
    let model = match crate::parser::SCXMLParser::new().parse_string(scxml, label) {
        Err(e) => return e.to_diagnostics(),
        Ok(model) => model,
    };
    if let Err(e) = crate::unresolved_check::check_strict_unresolved(&model) {
        return e.to_diagnostics();
    }
    // The third regime, added with Item 8 Atomic 2: a rejection
    // raised by a stage that holds the finished model and resolves
    // its own anchors. `can_generate_static` is the gate both
    // pipelines share, and `scxml_references::validate` is reached
    // only through it, so one call covers both.
    if let Err(e) = crate::analyzer::can_generate_static(&model, label) {
        return e.to_diagnostics();
    }
    // The design-time lints, added with Item 8 Atomic 3. A fourth
    // regime rather than more of the third: these run on documents
    // the gate above ACCEPTS — they reject legal SCXML, asserting
    // design intent — so a scenario reaches them only by being a
    // statechart a W3C Interpreter would run. Last, because that is
    // where they are in the pipeline, and the three scenarios above
    // must keep raising the codes they are named for.
    if let Err(e) = crate::lint_statechart(&model, label) {
        return e.to_diagnostics();
    }
    // The document-set judgment, a sixth regime: it holds several
    // finished models and judges them together. A lone document is a
    // one-member set — nothing in it can be its parent — so the
    // scenario reaches the set compile's own call with one member.
    if let Err(e) = crate::parent_send_analyzer::refuse_orphans(&[(label, &model)]) {
        return e.to_diagnostics();
    }
    // The ECMAScript acceptance walk, added with Item 8 Atomic 5.
    // A fifth regime, and the only one whose records never become a
    // `Located`: they reach the wire through `RefusedExpression`'s
    // own `SingleDiagnostic` impl, so nothing downstream still
    // knows which document they came from and the anchor has to be
    // resolved inside the walk itself.
    //
    // ⚠ Ordered BEFORE the no_std gate although the CLI runs that
    // one first. The no_std gate is target-conditional — only
    // `-l rust --no-std` reaches it — and it refuses every
    // script-bearing document, which is most documents that have
    // an expression to refuse. Running it first here would
    // pre-empt this regime with a stage an ordinary build does not
    // run, and the roster would then be unable to demonstrate a
    // code that production raises perfectly well.
    let refused = crate::ecmascript_acceptance::refusals(&model, label);
    if !refused.is_empty() {
        return refused.iter().flat_map(|r| r.to_diagnostics()).collect();
    }
    // The no_std gate, added with Item 8 Atomic 4. A sixth regime
    // rather than more of the fourth: it rejects on a TARGET
    // PROPERTY rather than on the document — the same SCXML is
    // accepted for every other backend and refused only for
    // `-l rust --no-std`, because the runtime cannot link an
    // allocator. A scenario reaches it only by being a document
    // the lints above also accept.
    //
    // Called unconditionally here while production calls it under
    // `--no-std`: this is the stage list the contract spans, not a
    // reproduction of one CLI invocation, and the four stages above
    // return before it on any document that rejects earlier.
    if let Err(e) = crate::validate_no_std_compatibility(&model, std::path::Path::new(label)) {
        return e.to_diagnostics();
    }
    // Generation — Item 8 Atomic 7, and the last stage that holds
    // the model. Driven through `compile_from_string_typed` rather
    // than by calling `generator::generate_*` directly, because the
    // resolver boundary for this stage is `locate_codegen_error`,
    // which lives on the library entry point and not inside the
    // backend. Calling the backend would return a bare
    // `GenerateError` and demonstrate nothing about the anchor.
    //
    // Real templates, not an empty slice: with the real ones a
    // document that no backend refuses actually generates and
    // returns `Ok`, so this stage stays silent for every scenario
    // that is not about it. An empty slice would have made every
    // clean document fail template loading instead, which is a
    // fixture failing in a way that looks like a finding.
    let templates =
        crate::template_registry::embedded_templates_for(crate::generator::Language::Rust);
    if let Err(e) = crate::compile_from_string_typed(scxml, label, &templates) {
        return e.to_diagnostics();
    }
    Vec::new()
}
