// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// Appendix D as docs/adr/0191 amends it: a parallel state of one region is
// entered with its region when its own deep history is taken from inside it.
// Rust AOT path.
//
// The recommendation's computeEntrySet enters a state that is active and was
// not exited, or computes the transition's domain again after exitStates
// recorded a history; the amended one enters the ancestors of the targets that
// are not active, up to the scxml element, and what a history stands for with
// its ancestors that are not active. The fixture's header walks the step.
//
// Fixture: integration_resources/single_region_deep_history/single_region_deep_history.scxml
// (canonical, shared with the C++ / C11 / Go / Kotlin / Python / Swift channels).
//
// Regeneration: none by hand. The crate's build script (build.rs) writes the
//   `rust-integration` tree into OUT_DIR again when a fixture or template changes.

use sce_rust_tests::integration::single_region_deep_history::{
    SingleRegionDeepHistoryEvent as Event, SingleRegionDeepHistoryPolicy as Policy,
    SingleRegionDeepHistoryState as State,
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
fn a_deep_history_of_a_parallel_state_of_one_region_enters_the_parallel_state() {
    let mut e = engine();

    send(&mut e, Event::E);

    // Each state once: a configuration that holds a state twice is as wrong
    // as one that misses it.
    let active = e.get_active_states();
    let expected = [State::P, State::A, State::A1];
    assert!(
        active.len() == expected.len() && expected.iter().all(|state| active.contains(state)),
        "after e the configuration is {active:?}, and Appendix D as docs/adr/0191 \
         amends it gives {expected:?}"
    );
    assert!(
        !active.contains(&State::A2),
        "a2 is active after e (active: {active:?})"
    );

    send(&mut e, Event::Check);

    let ended = e.terminal_state();
    assert_eq!(
        ended,
        Some(State::Settled),
        "`check` did not carry the machine to `settled` (ended in: {ended:?}). The document \
         checks the count of each state's entries and lands each clause in a `<final>` of its \
         own: `failParent` (p was not entered again: the recommendation's second domain, \
         computed after h recorded a1, is a, so the region was entered below a parallel state \
         left inactive), `failRegion` (a or a1 was not entered exactly once more)"
    );
}
