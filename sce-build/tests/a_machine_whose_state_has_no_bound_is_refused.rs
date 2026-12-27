// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A part of a machine's state with no bound is refused (docs/adr/0169, D2
//! item 4, `obligation/state-unbounded`): where the bound of the internal
//! queue finds a loop, an internal event whose microstep raises what leads
//! back to it, the queue grows, or the macrostep runs, without end. It is
//! judged where every lane writes a machine, from the model the Rust lowering
//! leaves, so every lane refuses alike, at `validation`.
//!
//! * A `sce-static` handler of `error.execution` that counts by `+ 1` fails
//!   at the count's largest value and raises the event it takes: refused on
//!   every lane, the loop named in the message.
//! * The same handler counting by `saturatingAdd` raises nothing: generated on
//!   every lane.
//! * A chain of raised events that leads back to itself with no condition,
//!   `tests/integration/static_class/raise_unproven.scxml` with the condition
//!   of its re-entry taken away, is refused on every lane; the document as it
//!   is, whose condition can end the chain, is not judged and not refused.
//! * No statechart the repository tracks, from which each corpus of every
//!   lane's trees is generated, holds such a loop.
//!
//! The handler that fails is not bounded by failing alike each time: it runs
//! on the data it failed on, so it fails again, and the error it raises is
//! taken by the same handler while the internal queue is not empty, without
//! end.

use crate::common;

use sce_build::forge::diagnostic::{DiagnosticCode, Stage, ToDiagnostics};
use sce_build::generator::Language;
use sce_build::internal_queue_bound::{InternalQueueBound, Uncounted, Unproven};
use sce_build::parser::SCXMLParser;

/// The machine whose raised events lead back to themselves through a
/// transition with a condition, kept outside the compiled class for it.
const ANNOUNCING: &str = "tests/integration/static_class/raise_unproven.scxml";

/// The condition of its re-entry, as the document writes it.
const ANNOUNCING_CONDITION: &str = r#" cond="rounds &lt; 3""#;

/// A machine whose `idle` state counts its `tick`s, which can fail, and
/// takes `error.execution` with no target, counting by `count`.
fn counting(count: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static" name="relay">
  <datamodel>
    <data id="ticks" sce:type="uint8" expr="0"/>
    <data id="refusals" sce:type="uint8" expr="0"/>
  </datamodel>
  <state id="idle">
    <transition event="tick">
      <assign location="ticks" expr="ticks + 1"/>
    </transition>
    <transition event="error.execution">
      <assign location="refusals" expr="{count}"/>
    </transition>
  </state>
</scxml>
"#
    )
}

/// The machine `text`, written in a scratch directory, generated for
/// `language`.
fn generated(
    text: &str,
    language: Language,
) -> Result<sce_build::generator::GeneratedOutput, sce_build::CompileError> {
    let dir = tempfile::tempdir().expect("a scratch directory");
    let path = dir.path().join("relay.scxml");
    std::fs::write(&path, text).expect("write the machine");
    sce_build::compile_scxml_lang_typed(
        path.to_str().expect("a utf-8 path"),
        &sce_build::find_template_dir_for(language),
        language,
    )
}

/// Turns red if a lane writes a machine whose handler of `error.execution`
/// raises the event it takes, or refuses it under another code, stage or
/// message than the loop's.
#[test]
fn a_handler_that_raises_what_it_takes_is_refused_on_every_lane() {
    for &language in Language::ALL {
        let refusal = match generated(&counting("refusals + 1"), language) {
            Ok(_) => panic!("relay generated on {}", language.canonical_name()),
            Err(refusal) => refusal,
        };
        let record = refusal.error.to_diagnostics().remove(0);
        let why = refusal.error.to_string();
        assert!(
            matches!(record.code, DiagnosticCode::ObligationStateUnbounded),
            "{}: {:?}: {why}",
            language.canonical_name(),
            record.code
        );
        assert!(matches!(record.stage, Stage::Validation), "{why}");
        for held in [
            "machine 'relay'",
            "with no bound",
            "error.execution",
            "docs/adr/0169, D2",
        ] {
            assert!(why.contains(held), "no `{held}` in: {why}");
        }
    }
}

/// Turns red if the machine is refused once its handler counts by a sum that
/// cannot fail, on any lane.
#[test]
fn a_handler_that_counts_by_a_sum_that_cannot_fail_is_generated() {
    for &language in Language::ALL {
        if let Err(refusal) = generated(&counting("saturatingAdd(refusals, 1)"), language) {
            panic!(
                "relay is refused on {}: {}",
                language.canonical_name(),
                refusal.error
            );
        }
    }
}

/// The text of `ANNOUNCING`.
fn announcing() -> String {
    std::fs::read_to_string(common::repository::root().join(ANNOUNCING))
        .expect("read the announcing machine")
}

/// Turns red if a lane writes the announcing machine once its re-entry needs
/// no condition, which re-enters `announced` without end, or refuses it under
/// another code, stage or message than the loop's.
#[test]
fn a_raise_that_leads_back_to_itself_is_refused_on_every_lane() {
    let text = announcing();
    assert!(
        text.contains(ANNOUNCING_CONDITION),
        "{ANNOUNCING} conditions its re-entry by {ANNOUNCING_CONDITION}"
    );
    let unconditioned = text.replace(ANNOUNCING_CONDITION, "");
    for &language in Language::ALL {
        let refusal = match generated(&unconditioned, language) {
            Ok(_) => panic!(
                "the unconditioned announcer generated on {}",
                language.canonical_name()
            ),
            Err(refusal) => refusal,
        };
        let record = refusal.error.to_diagnostics().remove(0);
        let why = refusal.error.to_string();
        assert!(
            matches!(record.code, DiagnosticCode::ObligationStateUnbounded),
            "{}: {:?}: {why}",
            language.canonical_name(),
            record.code
        );
        assert!(matches!(record.stage, Stage::Validation), "{why}");
        // `generated` writes the text as relay.scxml, and a machine is
        // named by its file.
        for held in [
            "machine 'relay'",
            "with no bound",
            "announce",
            "docs/adr/0169, D2",
        ] {
            assert!(why.contains(held), "no `{held}` in: {why}");
        }
    }
}

/// Turns red if the announcing machine, whose re-entry passes a condition
/// that ends the chain, is judged a loop and refused, or is judged at all:
/// the bound reads no condition, so it is not judged, by that cause.
#[test]
fn a_raise_that_leads_back_through_a_condition_is_not_judged() {
    let path = common::repository::root().join(ANNOUNCING);
    let label = path.to_str().expect("a utf-8 path");
    let mut model = SCXMLParser::new()
        .parse_file(label)
        .expect("the announcing machine parses");
    sce_build::analyzer::analyze(&mut model, label);
    let bound = InternalQueueBound::of_document(&model).expect("the static lowering lowers it");
    assert!(
        matches!(
            bound,
            InternalQueueBound::NotProven {
                kind: Unproven::Uncounted(Uncounted::GuardedChain),
                ..
            }
        ),
        "{bound:?}"
    );
    assert!(bound.refusal(&model.name).is_none(), "{bound:?}");
}

/// Every statechart the repository tracks, read as `generate` reads it, holds
/// no loop: a handler of `error.execution` counts by a sum that cannot fail,
/// and a chain of raised events that leads back to itself passes a condition.
/// Each corpus a build script or a regeneration generates a lane's tree from
/// is among them. Turns red if a document's handler counts by `+ 1` again, as
/// `static_deployed_ledger.scxml` did, or a raised event is taken back with no
/// condition, as `raise_unproven.scxml` was, which the generation of a tree
/// then refuses.
#[test]
fn no_statechart_the_repository_tracks_holds_a_loop() {
    let mut read = 0usize;
    let mut looping = Vec::new();
    for path in common::repository::files_git_tracks(&["*.scxml"]) {
        let text = std::fs::read_to_string(&path).expect("read the document");
        if !text.contains(r#"datamodel="sce-static""#) {
            continue;
        }
        let label = path.to_str().expect("a utf-8 path");
        // A document the parser or the static lowering refuses is judged by
        // the test that reads it, and is not judged here, as generation does.
        let Ok(mut model) = SCXMLParser::new().parse_file(label) else {
            continue;
        };
        sce_build::analyzer::analyze(&mut model, label);
        let Ok(bound) = InternalQueueBound::of_document(&model) else {
            continue;
        };
        read += 1;
        if let Some(refused) = bound.refusal(&model.name) {
            looping.push(format!("{}: {refused}", path.display()));
        }
    }
    assert!(read > 150, "only {read} statecharts read");
    assert!(looping.is_empty(), "{}", looping.join("\n"));
}
