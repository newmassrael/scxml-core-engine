// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// W3C SCXML C.1: a target that names a session by its id reaches the sender,
// its parent or a running child, written or computed alike, and any other is
// error.communication (docs/adr/0214, the amendment of 2026-12-09) — Rust AOT path.
//
// Fixture: integration_resources/a_session_is_reached_by_its_id_written_or_computed/a_session_is_reached_by_its_id_written_or_computed.scxml
// (canonical, shared with every other channel).
//
// Regeneration: none by hand. The crate's build script (build.rs) writes the
//   `rust-integration` tree into OUT_DIR again when a fixture or template changes.

use std::time::Duration;

use sce_rust_tests::integration::a_session_is_reached_by_its_id_written_or_computed::{
    ASessionIsReachedByItsIdWrittenOrComputedPolicy as Policy,
    ASessionIsReachedByItsIdWrittenOrComputedState as State,
};

#[test]
fn a_session_is_reached_by_its_id_written_or_computed() {
    let script_engine: std::sync::Arc<dyn sce_rust_runtime::IScriptEngine> =
        std::sync::Arc::new(sce_rust_lua::LuaEngine::new());
    let mut e = sce_rust_runtime::Engine::new(Policy::new(script_engine));
    e.initialize()
        .expect("the machine's script session is established");
    let completed = e.run_until_completion(Duration::from_secs(3), Duration::from_millis(5));

    assert!(
        completed,
        "the machine never completed (parked in {:?})",
        e.get_current_state()
    );
    assert_eq!(
        e.terminal_state(),
        Some(State::Done),
        "the run must end in `done`"
    );
    let p = e.policy();
    let observed = [
        ("selfBare", p.self_bare(), 1),
        ("selfNamed", p.self_named(), 1),
        ("selfLocated", p.self_located(), 1),
        ("parentNamed", p.parent_named(), 1),
        ("parentLocated", p.parent_located(), 1),
        ("childLocated", p.child_located(), 1),
        ("siblingRefused", p.sibling_refused(), 1),
        ("siblingReached", p.sibling_reached(), 0),
        ("commErrors", p.comm_errors(), 6),
        ("afterMissing", p.after_missing(), 0),
        ("afterMissingLocated", p.after_missing_located(), 0),
        ("afterNonAscii", p.after_non_ascii(), 0),
        ("afterNotText", p.after_not_text(), 0),
        ("afterBarePrefix", p.after_bare_prefix(), 0),
        ("afterInvokeName", p.after_invoke_name(), 0),
    ];
    let wrong: Vec<_> = observed
        .iter()
        .filter(|(_, got, want)| *got != Some(*want))
        .collect();
    assert!(wrong.is_empty(), "observed (name, got, want): {wrong:?}");
}
