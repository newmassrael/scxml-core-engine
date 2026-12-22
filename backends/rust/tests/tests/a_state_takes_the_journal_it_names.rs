// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// docs/adr/0243, D5: a follower's configuration takes the entries of a journal
// while it holds a state whose `sce:takes` names the journal, and every entry
// of a journal no state of the document names. The policy is generated with
// the table of the states each journal is taken in (`StatePolicy::TAKES`), and
// the engine answers from it and its configuration (`EngineState::takes`),
// which the pool asks before it hands a session an entry.
//
// Fixture: tests/integration/a_state_takes_the_journal_it_names.scxml. It is
// outside `integration_resources/` for the reason
// `tools/codegen/trees/rust-integration.toml` states.
//
// Regeneration: none by hand. The crate's build script (build.rs) writes the
//   `rust-integration` tree into OUT_DIR again when a fixture or template changes.

use sce_rust_runtime::{Engine, SceClock, StatePolicy};
use sce_rust_tests::integration::a_state_takes_the_journal_it_names::{
    AStateTakesTheJournalItNamesPolicy as Policy, AStateTakesTheJournalItNamesState as State,
};

/// Red if the generated table leaves out a state that names a journal, lists
/// one that names none, or the engine answers from anything but the states
/// its configuration holds.
#[test]
fn a_configuration_takes_a_journal_while_it_holds_a_state_that_names_it() {
    assert_eq!(
        <Policy as StatePolicy>::TAKES,
        &[
            ("tellers", &[State::Taking, State::Left][..]),
            ("watchers", &[State::Left][..]),
        ][..],
        "each journal with the states that name it, in document order"
    );

    let event = |name: &str| {
        <Policy as StatePolicy>::get_event_from_name(name).expect("the machine numbers the event")
    };
    let mut engine = Engine::new(Policy::new());
    engine.set_clock(SceClock::Manual(0));
    let Ok(()) = engine.initialize();
    for (told, state, tellers, watchers) in [
        (None, State::Taking, true, false),
        (Some("told"), State::Away, false, false),
        (Some("back"), State::Left, true, true),
        (Some("leave"), State::Taking, true, false),
    ] {
        if let Some(told) = told {
            engine.process_event(event(told));
        }
        assert!(
            engine.is_active(state),
            "after {told:?}: {:?}",
            engine.get_active_states()
        );
        assert_eq!(engine.takes("tellers"), tellers, "tellers after {told:?}");
        assert_eq!(
            engine.takes("watchers"),
            watchers,
            "watchers after {told:?}"
        );
        assert!(
            engine.takes("others"),
            "a journal no state names is taken after {told:?}"
        );
    }
}
