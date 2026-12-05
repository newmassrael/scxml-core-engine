// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// Appendix D as docs/adr/0191 amends it: a deep history taken below its parent
// enters none of its active ancestors and fills no active region again. Rust
// AOT path.
//
// The recommendation's computeEntrySet enters a state that is active and was
// not exited, or computes the transition's domain again after exitStates
// recorded a history; the amended one enters the ancestors of the targets that
// are not active, up to the scxml element, and what a history stands for with
// its ancestors that are not active. The fixture's header walks the step.
//
// Fixture: integration_resources/history_below_domain/history_below_domain.scxml
// (canonical, shared with the C++ / C11 / Go / Kotlin / Python / Swift channels).
//
// Regeneration: none by hand. The crate's build script (build.rs) writes the
//   `rust-integration` tree into OUT_DIR again when a fixture or template changes.

use sce_rust_tests::integration::history_below_domain::{
    HistoryBelowDomainEvent as Event, HistoryBelowDomainPolicy as Policy,
    HistoryBelowDomainState as State,
};

fn engine() -> sce_rust_runtime::Engine<Policy> {
    // The fixture counts entries with `<assign>`, so the policy takes an
    // engine.
    let script_engine: std::sync::Arc<dyn sce_rust_runtime::IScriptEngine> =
        std::sync::Arc::new(sce_rust_lua::LuaEngine::new());
    let mut e = sce_rust_runtime::Engine::new(Policy::new(script_engine));
    e.initialize()
        .expect("the machine's script session is established");
    e
}

fn send(e: &mut sce_rust_runtime::Engine<Policy>, ev: Event) {
    e.raise_external(ev, "");
    e.step();
}

#[test]
fn a_history_taken_below_its_parent_enters_no_active_ancestor() {
    let mut e = engine();

    send(&mut e, Event::F);
    send(&mut e, Event::G);
    send(&mut e, Event::E);

    // Each state once: a configuration that holds a state twice is as wrong
    // as one that misses it.
    let active = e.get_active_states();
    let expected = [
        State::P,
        State::Q,
        State::R1,
        State::A,
        State::A1,
        State::R2,
        State::B2,
    ];
    assert!(
        active.len() == expected.len() && expected.iter().all(|state| active.contains(state)),
        "after f, g, e the configuration is {active:?}, and Appendix D as docs/adr/0191 \
         amends it gives {expected:?}"
    );
    for state in [State::A2, State::B1] {
        assert!(
            !active.contains(&state),
            "{state:?} is active after f, g, e (active: {active:?})"
        );
    }

    send(&mut e, Event::Check);

    let ended = e.terminal_state();
    assert_eq!(
        ended,
        Some(State::Settled),
        "`check` did not carry the machine to `settled` (ended in: {ended:?}). The document \
         checks the count of each state's entries and lands each clause in a `<final>` of its \
         own: `failEnteredAgain` (a state was entered while it was active), `failRefilled` \
         (B1 was entered again by the fill of a region that was active), `failTarget` (A1 was \
         not entered exactly twice), `failSteps` (A2 or B2 was not entered exactly once)"
    );
}
