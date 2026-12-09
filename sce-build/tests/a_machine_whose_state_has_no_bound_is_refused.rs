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

use sce_build::forge::diagnostic::{DiagnosticCode, Stage, ToDiagnostics};
use sce_build::generator::Language;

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
