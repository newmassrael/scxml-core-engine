// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// Which timers of a chart keep its document in the compiled class, and why the others
// do not (docs/adr/0168, the amendment of 2026-12-17). Each shape below is a timer as a
// chart writes one: a `<send delayexpr>` over words its host holds, armed as its state
// is entered and armed again by a transition on its own event. The judge is the one the
// generator asks (`sce_build::effect_plan`), over the model the Rust backend lowers, so
// a refusal is the generator's and is named by the state or the transition it is of.

use sce_build::document_tables::DocumentTables;
use sce_build::effect_plan::{DelayedSends, EffectPlan, KeptScheduler, OutsideClass, Plan};
use sce_build::forge::static_lowering::lower_rust;
use sce_build::generator::rust_numbered_events;
use sce_build::parser::SCXMLParser;

/// The largest delay in whole milliseconds: 2^63 - 1 microseconds.
const MOST_MS: u64 = 9_223_372_036_854_775;

/// An input of the instant a peer was last heard, which any `uint64` is.
const HEARD: &str = r#"<data id="heard_ms" sce:type="uint64" sce:direction="in"/>"#;

/// An input `id` whose host holds it from 1 to `most`.
fn ranged(id: &str, most: u64) -> String {
    format!(
        r#"<data id="{id}" sce:type="uint64" sce:direction="in" sce:range-min="1" sce:range-max="{most}"/>"#
    )
}

/// The document of `data` and `states`, whose first state is `open`.
fn document(data: &str, states: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" name="timers" initial="open" datamodel="sce-static">
  <datamodel>{data}</datamodel>
  {states}
  <final id="closed"/>
</scxml>"#
    )
}

/// A state `open` whose one timer is armed for `first` as it is entered, armed again
/// for `again` where `held` holds as it comes due, and ends the run where it does not.
fn one_timer(first: &str, held: &str, again: &str) -> String {
    format!(
        r#"<state id="open">
    <onentry><send event="check" id="lease" delayexpr="{first} + 'ms'"/></onentry>
    <onexit><cancel sendid="lease"/></onexit>
    <transition event="check" cond="{held}" type="internal">
      <send event="check" id="lease" delayexpr="{again} + 'ms'"/>
    </transition>
    <transition event="check" target="closed"/>
  </state>"#
    )
}

/// What the judge answers for `text`: its plan, or why it is outside the class.
fn judged(text: &str) -> Result<EffectPlan, OutsideClass> {
    planned(text).map(|plan| match plan {
        Plan::Rows(plan) => plan,
        Plan::Configured(_) => panic!("the document has a <parallel> or a <history>:\n{text}"),
    })
}

/// The plan of `text`, whose configuration may be a set of states.
fn planned(text: &str) -> Result<Plan, OutsideClass> {
    let mut model = SCXMLParser::new()
        .parse_string(text, "timers")
        .unwrap_or_else(|refusal| panic!("parses: {refusal}\n{text}"));
    sce_build::analyzer::analyze(&mut model, "");
    let tables = DocumentTables::of(&model).expect("the document has tables");
    let mut lowered = model.clone();
    lower_rust(&mut lowered, "Timers").unwrap_or_else(|refusal| panic!("lowers: {refusal}"));
    let names: Vec<String> = rust_numbered_events(&model)
        .iter()
        .map(|event| sce_build::filters::event_wire_name((*event).to_string()))
        .collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let selection = tables.selection(&model, &names).expect("selection");
    let null_event = u16::try_from(names.len()).expect("a u16");
    Plan::of(&lowered, &tables, &selection, null_event)
}

/// How the machine of `text`, of the compiled class, keeps its delayed sends.
fn sends_of(text: &str) -> DelayedSends {
    judged(text)
        .unwrap_or_else(|refusal| panic!("outside the class: {refusal}\n{text}"))
        .delayed_sends
}

/// `text` is of the compiled class, and keeps time.
fn is_compiled(shape: &str, text: &str) {
    match judged(text) {
        Ok(plan) => assert!(plan.keeps_time, "{shape}: it arms a timer"),
        Err(refusal) => panic!("{shape}: outside the class: {refusal}"),
    }
}

/// `text` is outside the class for content of `state` that can fail: a delay that is
/// not proven a time, or an operation that is not proven to stay in its type.
fn can_fail_in(shape: &str, state: &str, text: &str) {
    assert_eq!(
        judged(text).err(),
        Some(OutsideClass::Content {
            state: state.to_string()
        }),
        "{shape}"
    );
}

/// The time left of a lease, and whether it has any: the shape the inputs of
/// docs/adr/0172 are for.
const LEFT: &str = "saturatingSub(lease_ms, saturatingSub(_x.now_ms, heard_ms))";
const HELD: &str = "saturatingSub(_x.now_ms, heard_ms) &lt; lease_ms";

/// The same lease, expiring only where strictly more than it has passed.
const LEFT_PAST: &str = "(saturatingSub(lease_ms, saturatingSub(_x.now_ms, heard_ms)) + 1)";
const HELD_PAST: &str = "saturatingSub(_x.now_ms, heard_ms) &lt;= lease_ms";

#[test]
fn a_lease_over_inputs_is_of_the_class_where_its_length_is_a_time() {
    let lease = |most: u64| {
        document(
            &format!("{HEARD}{}", ranged("lease_ms", most)),
            &one_timer(LEFT, HELD, LEFT),
        )
    };
    is_compiled("the time left of a ranged lease", &lease(MOST_MS));
    can_fail_in(
        "a lease past the largest delay",
        "open",
        &lease(MOST_MS + 1),
    );
    can_fail_in(
        "a lease of no declared range",
        "open",
        &document(
            &format!(r#"{HEARD}<data id="lease_ms" sce:type="uint64" sce:direction="in"/>"#),
            &one_timer(LEFT, HELD, LEFT),
        ),
    );
}

/// One millisecond more is one less of the range the input may declare.
#[test]
fn a_lease_that_expires_strictly_after_it_is_of_the_class_one_millisecond_sooner() {
    let lease = |most: u64| {
        document(
            &format!("{HEARD}{}", ranged("lease_ms", most)),
            &one_timer(LEFT_PAST, HELD_PAST, LEFT_PAST),
        )
    };
    is_compiled("the time left and one more", &lease(MOST_MS - 1));
    can_fail_in(
        "the time left and one more, past the largest delay",
        "open",
        &lease(MOST_MS),
    );
}

#[test]
fn two_timers_of_one_state_are_of_the_class() {
    let states = r#"<state id="open">
    <onentry>
      <send event="check" id="lease" delayexpr="(saturatingSub(lease_ms, saturatingSub(_x.now_ms, heard_ms)) + 1) + 'ms'"/>
      <send event="beat" id="beat" delayexpr="saturatingSub(beat_ms, saturatingSub(_x.now_ms, sent_ms)) + 'ms'"/>
    </onentry>
    <onexit><cancel sendid="lease"/><cancel sendid="beat"/></onexit>
    <transition event="check" cond="saturatingSub(_x.now_ms, heard_ms) &lt;= lease_ms" type="internal">
      <send event="check" id="lease" delayexpr="(saturatingSub(lease_ms, saturatingSub(_x.now_ms, heard_ms)) + 1) + 'ms'"/>
    </transition>
    <transition event="check" target="closed"/>
    <transition event="beat" cond="saturatingSub(_x.now_ms, sent_ms) &lt; beat_ms" type="internal">
      <send event="beat" id="beat" delayexpr="saturatingSub(beat_ms, saturatingSub(_x.now_ms, sent_ms)) + 'ms'"/>
    </transition>
    <transition event="beat" type="internal">
      <sce:action name="keep_alive" effect="duty"/>
      <send event="beat" id="beat" delayexpr="beat_ms + 'ms'"/>
    </transition>
  </state>"#;
    is_compiled(
        "a lease and a keep-alive of one state",
        &document(
            &format!(
                r#"{HEARD}<data id="sent_ms" sce:type="uint64" sce:direction="in"/>{}{}"#,
                ranged("lease_ms", 3_600_000),
                ranged("beat_ms", 3_600_000)
            ),
            states,
        ),
    );
}

/// The re-arm is the compound parent's and the expiry each child's, whose guard is the
/// opposite of the parent's: the child's is asked first, as Appendix D asks them.
#[test]
fn a_timer_armed_by_a_parent_and_ended_by_each_child_is_of_the_class() {
    let states = r#"<state id="open" initial="quiet">
    <onentry><send event="check" id="lease" delayexpr="(saturatingSub(lease_ms, saturatingSub(_x.now_ms, heard_ms)) + 1) + 'ms'"/></onentry>
    <onexit><cancel sendid="lease"/></onexit>
    <transition event="check" cond="saturatingSub(_x.now_ms, heard_ms) &lt;= lease_ms" type="internal">
      <send event="check" id="lease" delayexpr="(saturatingSub(lease_ms, saturatingSub(_x.now_ms, heard_ms)) + 1) + 'ms'"/>
    </transition>
    <state id="quiet">
      <transition event="check" cond="saturatingSub(_x.now_ms, heard_ms) &gt; lease_ms" target="closed"/>
      <transition event="talk" target="busy"/>
    </state>
    <state id="busy">
      <transition event="check" cond="saturatingSub(_x.now_ms, heard_ms) &gt; lease_ms" target="lost"/>
      <transition event="rest" target="quiet"/>
    </state>
  </state>
  <state id="lost"><transition event="close" target="closed"/></state>"#;
    is_compiled(
        "a parent's timer ended by each child",
        &document(&format!("{HEARD}{}", ranged("lease_ms", 3_600_000)), states),
    );
}

/// A bound the machine or its host holds as a whole `uint64` is no time at its top,
/// and one held as a `uint32`, or as an input of a declared range, is one.
#[test]
fn a_bound_is_a_time_where_its_type_or_its_range_says_so() {
    let bound = |data: &str| document(data, &one_timer("step_ms", "false", "step_ms"));
    can_fail_in(
        "a uint64 variable",
        "open",
        &bound(r#"<data id="step_ms" sce:type="uint64" expr="1000"/>"#),
    );
    is_compiled(
        "a uint32 variable",
        &bound(r#"<data id="step_ms" sce:type="uint32" expr="1000"/>"#),
    );
    is_compiled(
        "an input of a declared range",
        &bound(&ranged("step_ms", 60_000)),
    );
}

/// The difference of two `uint64` words is not proven to stay in its type, whatever a
/// guard says of them: the build proves a statement by the types its expression reads
/// and the conditions of that expression alone (docs/adr/0133, D1 and "Alternatives
/// not taken"), and it relates no two words. Saturated, it cannot fail and can still be
/// no time.
#[test]
fn a_difference_of_two_words_is_not_proven_a_time() {
    let words = r#"<data id="heard_ms" sce:type="uint64" expr="0"/><data id="armed_ms" sce:type="uint64" expr="0"/>"#;
    for (shape, held, again) in [
        (
            "behind an inequality",
            "heard_ms !== armed_ms",
            "(heard_ms - armed_ms)",
        ),
        (
            "behind an order",
            "heard_ms &gt; armed_ms",
            "(heard_ms - armed_ms)",
        ),
        (
            "behind its own condition",
            "heard_ms &gt; armed_ms",
            "(heard_ms &gt; armed_ms ? heard_ms - armed_ms : 0)",
        ),
        (
            "saturated",
            "heard_ms &gt; armed_ms",
            "saturatingSub(heard_ms, armed_ms)",
        ),
    ] {
        can_fail_in(
            shape,
            "open",
            &document(words, &one_timer("100", held, again)),
        );
    }
}

/// A call of the host keeps its document in the class where it hands the host no
/// argument: what it would hand is a value the host reads by name in its own words.
#[test]
fn a_call_of_the_host_is_of_the_class_where_it_hands_no_argument() {
    let expiry = |call: &str| {
        document(
            &format!("{HEARD}{}", ranged("lease_ms", 3_600_000)),
            &format!(
                r#"<state id="open">
    <onentry><send event="check" id="lease" delayexpr="{LEFT} + 'ms'"/></onentry>
    <onexit><cancel sendid="lease"/></onexit>
    <transition event="check" target="closed">{call}</transition>
  </state>"#
            ),
        )
    };
    is_compiled(
        "a call with no argument",
        &expiry(r#"<sce:action name="drop_link" effect="duty"/>"#),
    );
    can_fail_in(
        "a call with an argument",
        "open",
        &expiry(
            r#"<sce:action name="drop_link" effect="duty"><sce:arg name="lease" expr="lease_ms"/></sce:action>"#,
        ),
    );
}

/// A lease and one more, read at the whole range of its type, can pass its type.
#[test]
fn a_bound_and_one_more_is_a_time_where_its_range_leaves_room() {
    let bound = |data: &str| {
        document(
            data,
            &one_timer("(lease_ms + 1)", "false", "(lease_ms + 1)"),
        )
    };
    can_fail_in(
        "a uint64 variable and one more",
        "open",
        &bound(r#"<data id="lease_ms" sce:type="uint64" expr="1000"/>"#),
    );
    is_compiled(
        "an input of a declared range and one more",
        &bound(&ranged("lease_ms", MOST_MS - 1)),
    );
}

/// A timer armed again on its own event is one instant where its `<cancel>` stands
/// before the re-arm. Without it the machine keeps the scheduler: a host may tell the
/// machine the event its timer sends while the timer waits, and the engine then keeps
/// two entries and fires both.
#[test]
fn a_timer_is_kept_in_a_slot_where_a_cancel_stands_before_its_re_arm() {
    let lease = |cancel: &str| {
        document(
            &format!("{HEARD}{}", ranged("lease_ms", 3_600_000)),
            &format!(
                r#"<state id="open">
    <onentry><send event="check" id="lease" delayexpr="{LEFT} + 'ms'"/></onentry>
    <onexit><cancel sendid="lease"/></onexit>
    <transition event="check" cond="{HELD}" type="internal">
      {cancel}<send event="check" id="lease" delayexpr="{LEFT} + 'ms'"/>
    </transition>
    <transition event="check" target="closed"/>
  </state>"#
            ),
        )
    };
    match sends_of(&lease(r#"<cancel sendid="lease"/>"#)) {
        DelayedSends::Slots(slots) => assert_eq!(slots.count, 1),
        kept => panic!("a re-arm behind its cancel keeps {kept:?}"),
    }
    assert_eq!(
        sends_of(&lease("")),
        DelayedSends::Scheduler(KeptScheduler::ArmedTwice {
            id: "lease".to_string(),
            event: "check".to_string(),
        })
    );
}

/// `In()` is answered from the atomic state, so it keeps no document of one path out of
/// the class; with a <parallel> no one state says which others are active.
#[test]
fn in_is_of_the_class_in_a_document_of_one_path_and_refused_by_name_beside_a_parallel() {
    let asking = r#"<state id="open" initial="first">
    <transition event="go" cond="In('first')" target="closed"/>
    <state id="first"><transition event="on" target="second"/></state>
    <state id="second"/>
  </state>"#;
    assert!(planned(&document("", asking)).is_ok());
    let beside =
        format!(r#"{asking}<parallel id="both"><state id="one"/><state id="two"/></parallel>"#);
    assert_eq!(
        planned(&document("", &beside)).err(),
        Some(OutsideClass::InPredicate)
    );
}
