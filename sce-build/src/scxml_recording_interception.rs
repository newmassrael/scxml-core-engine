// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A recording an inner transition intercepts —
//! `scxml/recording-intercepted`, a design-time lint.
//!
//! # The case, measured
//!
//! A door lock kept the vehicle speed by recording it on the outer state:
//! `<state id="released"><transition event="speed.update"><assign
//! location="speed" …/>`. Inside it, `unlocked` locked itself on a fast
//! `speed.update`. Driven through the generated code (2026-09-28): a slow
//! update recorded 10, a fast one (20) locked the door — and left `speed`
//! at 10, so the next unlock request passed its "below 15" guard and
//! unlocked the door at 20 km/h. The same machine with the recording in a
//! `<parallel>` region of its own stayed locked.
//!
//! §scxml-3.13 (transition selection, Appendix D `selectTransitions`): for
//! each atomic state the first enabled transition is taken walking OUT from
//! it, so while `unlocked` is active its own `speed.update` transition is
//! the one taken and `released`'s is never considered. The document is
//! valid and every structural check passes; the value is simply not
//! recorded. Nothing but running it showed it — hence this lint.
//!
//! # What is flagged
//!
//! An outer state's transition on event `E` whose executable content
//! assigns a location `L`, and a proper descendant with a transition whose
//! descriptors overlap `E`'s, whose guard can be true where the outer
//! transition's is, and which does not itself assign `L` — reached from the
//! outer state through `<state>`s only. A descendant's transition whose guard
//! is proved disjoint from the outer one's
//! ([`crate::scxml_guard_analysis::guards_may_both_hold`]: `PciType(frame) ===
//! 3` beside `PciType(frame) === 0`) is never enabled where the recording
//! would run: on every occasion the outer guard holds, the descendant's does
//! not, selection walks past it and takes the outer transition. A guard the
//! analysis cannot decide is read as one that can hold. A `<parallel>` on the way,
//! or as the outer state, is the other design the measurement vindicated:
//! each region selects its own transition, so the recording region is not
//! pre-empted by a sibling's, and the cross-region case depends on conflict
//! resolution this walk does not model — it is not flagged rather than
//! guessed. The descendant's transition is reported, located on its
//! `<transition>`, once per outer transition: that is where the author
//! either records `L` too or decides the skip is intended.

use crate::event_descriptor::descriptors;
use crate::forge::error::{ForgeError, Located};
use crate::model::{Action, SCXMLModel, State};
use crate::scxml_guard_analysis::guards_may_both_hold;
use crate::scxml_semantic::ScxmlSemanticError;

/// Every interception, outer state by outer state in document order, then
/// its transitions in order, then the intercepting descendants in document
/// order.
pub fn findings(model: &SCXMLModel, source: &str) -> Vec<Located<ForgeError>> {
    let mut states: Vec<&State> = model.states.values().collect();
    states.sort_by_key(|s| s.document_order);

    let mut out = Vec::new();
    for outer in &states {
        if outer.is_parallel {
            continue;
        }
        for recording in &outer.transitions {
            if recording.event.trim().is_empty() {
                continue;
            }
            let recorded = assigned_locations(&recording.actions);
            if recorded.is_empty() {
                continue;
            }
            for inner in states
                .iter()
                .filter(|s| reached_through_states(model, s, &outer.id))
            {
                // The first of the descendant's transitions that can be
                // taken where the recording would run and does not record
                // it: on the same event, under a guard that can hold where
                // the recording's does.
                let Some((intercepting, skipped)) = inner
                    .transitions
                    .iter()
                    .filter(|t| {
                        descriptors(&t.event)
                            .any(|d| descriptors(&recording.event).any(|r| r.overlaps(&d)))
                            && guards_may_both_hold(recording, t)
                    })
                    .find_map(|t| {
                        let also = assigned_locations(&t.actions);
                        let skipped: Vec<&str> = recorded
                            .iter()
                            .copied()
                            .filter(|l| !also.contains(l))
                            .collect();
                        (!skipped.is_empty()).then_some((t, skipped))
                    })
                else {
                    continue;
                };
                out.push(
                    model.locate(
                        ScxmlSemanticError::RecordingIntercepted {
                            outer: outer.id.clone(),
                            event: recording.event.trim().to_string(),
                            locations: skipped.join(", "),
                            inner: inner.id.clone(),
                        }
                        .into(),
                        intercepting.source_location.as_ref(),
                        source,
                    ),
                );
            }
        }
    }
    out
}

/// The locations `actions` assign, nested blocks included, in document
/// order and each once.
fn assigned_locations(actions: &[Action]) -> Vec<&str> {
    let mut out: Vec<&str> = Vec::new();
    for action in actions {
        action.walk(&mut |a| {
            if a.action_type == "assign" && !a.location.is_empty() && !out.contains(&&*a.location) {
                out.push(&a.location);
            }
        });
    }
    out
}

/// Whether `inner` is a proper descendant of `outer` whose ancestors up to
/// `outer` are all `<state>`s — no `<parallel>` between them.
fn reached_through_states(model: &SCXMLModel, inner: &State, outer: &str) -> bool {
    let mut at = inner.parent.as_deref();
    while let Some(id) = at {
        if id == outer {
            return true;
        }
        match model.states.get(id) {
            Some(s) if !s.is_parallel => at = s.parent.as_deref(),
            _ => return false,
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::SCXMLParser;

    fn found(body: &str) -> Vec<String> {
        let m = SCXMLParser::new()
            .parse_string(body, "interception")
            .expect("parses");
        findings(&m, body)
            .into_iter()
            .map(|e| e.error.to_string())
            .collect()
    }

    /// The measured door lock: the fast update is taken by `unlocked`, and
    /// `speed` is not recorded.
    const LOCK: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
        initial="released" datamodel="ecmascript">
  <datamodel><data id="speed" expr="0"/></datamodel>
  <state id="released" initial="unlocked">
    <transition event="speed.update"><assign location="speed" expr="_event.data.v"/></transition>
    <state id="unlocked">
      <transition event="speed.update" cond="_event.data.v &gt;= 15" target="locked"/>
    </state>
    <state id="locked"/>
  </state>
</scxml>"#;

    #[test]
    fn an_inner_transition_on_the_recorded_event_is_flagged() {
        let f = found(LOCK);
        assert_eq!(f.len(), 1, "{f:?}");
        assert!(
            f[0].contains("'released'") && f[0].contains("'unlocked'"),
            "{f:?}"
        );
        assert!(f[0].contains("speed"), "{f:?}");
    }

    /// A descriptor that covers the event intercepts it too: `speed`
    /// matches `speed.update`.
    #[test]
    fn a_prefix_descriptor_intercepts() {
        let body = LOCK.replace(
            r#"<transition event="speed.update" cond"#,
            r#"<transition event="speed" cond"#,
        );
        assert_eq!(found(&body).len(), 1);
        let body = LOCK.replace(
            r#"<transition event="speed.update" cond"#,
            r#"<transition event="speedo" cond"#,
        );
        assert!(
            found(&body).is_empty(),
            "a different token is a different event"
        );
    }

    /// Recording it again on the inner transition is the repair.
    #[test]
    fn an_inner_transition_that_records_it_too_is_not_flagged() {
        let body = LOCK.replace(
            r#"target="locked"/>"#,
            r#"target="locked"><assign location="speed" expr="_event.data.v"/></transition>"#,
        );
        assert!(found(&body).is_empty(), "{:?}", found(&body));
    }

    /// The design the measurement vindicated: the recording in a region of
    /// its own, beside the region that locks.
    #[test]
    fn a_parallel_between_them_is_not_flagged() {
        let body = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
        initial="run" datamodel="ecmascript">
  <datamodel><data id="speed" expr="0"/></datamodel>
  <state id="run" initial="p">
    <transition event="speed.update"><assign location="speed" expr="_event.data.v"/></transition>
    <parallel id="p">
      <state id="lock" initial="unlocked">
        <state id="unlocked"><transition event="speed.update" target="locked"/></state>
        <state id="locked"/>
      </state>
      <state id="meter"/>
    </parallel>
  </state>
</scxml>"#;
        assert!(found(body).is_empty(), "{:?}", found(body));
    }

    /// A transport layer's shape: the outer state records on a frame of one
    /// type, and the descendant takes frames of another, so the two guards
    /// are never true together and the outer transition is the one taken.
    const FRAMES: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
        initial="occupied" datamodel="ecmascript">
  <datamodel><data id="req" expr="0"/></datamodel>
  <state id="occupied" initial="wait_fc">
    <transition event="frame.in" cond="PciType(_event.data) === 0"><assign location="req" expr="_event.data"/></transition>
    <state id="wait_fc">
      <transition event="frame.in" cond="PciType(_event.data) === 3" target="sending"/>
    </state>
    <state id="sending"/>
  </state>
</scxml>"#;

    #[test]
    fn a_descendant_whose_guard_is_disjoint_from_the_recordings_is_not_flagged() {
        assert!(found(FRAMES).is_empty(), "{:?}", found(FRAMES));
        // Every guard of the descendant disjoint, the written order either way.
        let body = FRAMES.replace(
            r#"<transition event="frame.in" cond="PciType(_event.data) === 3" target="sending"/>"#,
            r#"<transition event="frame.in" cond="3 === PciType(_event.data) &amp;&amp; _event.data.len &gt; 1" target="sending"/>
      <transition event="frame.in" cond="PciType(_event.data) !== 0" target="sending"/>"#,
        );
        assert!(found(&body).is_empty(), "{:?}", found(&body));
    }

    /// Guards that can both hold, over the same expression, still intercept.
    #[test]
    fn a_descendant_whose_guard_can_hold_with_the_recordings_is_flagged() {
        let body = FRAMES.replace("PciType(_event.data) === 3", "PciType(_event.data) &lt; 3");
        let f = found(&body);
        assert_eq!(f.len(), 1, "{f:?}");
        assert!(
            f[0].contains("'occupied'") && f[0].contains("'wait_fc'"),
            "{f:?}"
        );
        // A guard over another expression proves nothing of the recording's.
        let body = FRAMES.replace("PciType(_event.data) === 3", "Kind(_event.data) === 3");
        assert_eq!(found(&body).len(), 1, "{:?}", found(&body));
    }

    /// A descendant's transition with no guard is enabled wherever the
    /// recording's is, and so is one under a recording that has none.
    #[test]
    fn an_unguarded_transition_on_either_side_is_flagged() {
        let body = FRAMES.replace(r#" cond="PciType(_event.data) === 3""#, "");
        assert_eq!(found(&body).len(), 1, "{:?}", found(&body));
        let body = FRAMES.replace(r#" cond="PciType(_event.data) === 0""#, "");
        assert_eq!(found(&body).len(), 1, "{:?}", found(&body));
    }

    /// A disjoint transition that records nothing is passed over, and the
    /// next one that can hold and skips the record is the one reported.
    #[test]
    fn the_first_transition_that_can_hold_and_skips_the_record_is_reported() {
        let body = FRAMES.replace(
            r#"<transition event="frame.in" cond="PciType(_event.data) === 3" target="sending"/>"#,
            r#"<transition event="frame.in" cond="PciType(_event.data) === 3" target="sending"/>
      <transition event="frame.in" target="sending"/>"#,
        );
        let f = found(&body);
        assert_eq!(f.len(), 1, "{f:?}");
        let m = SCXMLParser::new()
            .parse_string(&body, "interception")
            .expect("parses");
        let located = findings(&m, &body);
        let second = &m.states["wait_fc"].transitions[1];
        assert_eq!(
            located[0].location.line,
            second.source_location.as_ref().and_then(|l| l.line),
            "the unguarded transition is the one that intercepts"
        );
        assert!(located[0].location.line.is_some());
    }

    /// No assignment, nothing to lose: an outer transition that only moves
    /// is not a recording.
    #[test]
    fn an_outer_transition_that_records_nothing_is_not_flagged() {
        let body = LOCK.replace(
            r#"<transition event="speed.update"><assign location="speed" expr="_event.data.v"/></transition>"#,
            r#"<transition event="speed.update" target="locked"/>"#,
        );
        assert!(found(&body).is_empty());
    }
}
