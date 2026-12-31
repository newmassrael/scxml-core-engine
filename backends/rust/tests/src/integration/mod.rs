// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Hand-curated integration fixtures (non-W3C-IRP).
//!
//! See `docs/SCE_INTEGRATION_FIXTURE_LAYOUT.md` for the per-backend
//! policy governing this layer. Each sub-module is a state machine
//! generated from the canonical fixture at
//! `integration_resources/<stem>/<stem>.scxml` by the actions declared in
//! `tools/codegen/trees/rust-integration.toml`. The crate's build script
//! writes the tree into `OUT_DIR` and declares a module for each directory it
//! placed there (docs/adr/0097), so adding or dropping an integration fixture
//! is an edit of the tree manifest alone. The files under each sub-directory,
//! their `mod.rs` included, carry a generated header and `SCE-MAP:` markers;
//! only this `mod.rs` is hand-authored.
//!
//! Two entries do not come from there. `ai_loop` is generated from the
//! worked example at `examples/ai_loop/ai_loop.scxml`, so that a document
//! shipped as an example is asserted by two engines rather than one: the
//! C++ driver next to it and `tests/ai_loop.rs` here.
//! `integration_stem_registration` enumerates `integration_resources/` and
//! so does not reach it — the example is not on the seven-channel contract,
//! and its generation in the tree manifest says why.
//!
//! `parallel_region_root_external_domain` is the other, and it is outside for
//! the opposite reason: it is a document the seven-channel contract would be
//! premature for. It pins the Appendix D rule that a `<parallel>` is never a
//! transition domain, and the Go, Python and C11 engines still resolve a
//! region root's external transition to the enclosing `<parallel>`. Promoting
//! the stem would register coverage this repository does not have; it moves
//! under `integration_resources/` when those engines are repaired.
//!
//! `a_child_timer_is_a_deadline_of_its_parent` is the third, outside for a
//! reason of its own: it asks a host's question — when does this machine next
//! need a tick? — and C11 and the C++ Interpreter have no such query, so there
//! is no driver for them to carry and no harness to wait for. It lives at
//! `tests/integration/a_child_timer_is_a_deadline_of_its_parent.scxml`, beside
//! its C++ AOT driver.
//!
//! `external_chain_is_bounded` is the fourth, outside for the arity reason: it
//! holds an engine to ARCHITECTURE.md "External-Event Budget", engine by engine,
//! and a stem under `integration_resources/` is a seven-channel contract. It
//! lives at `tests/integration/external_chain_is_bounded.scxml`, beside its
//! drivers.
//!
//! `a_static_child_declares_its_data_with_a_handed_value` is the fifth: it
//! holds docs/adr/0098 for a `datamodel="sce-static"` child, whose handed
//! values are typed, which the script-engine fixture of that ADR
//! (`a_child_takes_a_handed_value_in_place_of_its_data`, a stem of every
//! channel) does not reach. It lives at `tests/integration/<stem>.scxml`.
//!
//! The sixth, the turnstile of the properties judge's fixture (docs/adr/0115, D15),
//! is generated beside the test that replays each scenario TLC gives of it
//! (`sce-rust-generator-judged`).
//! `reactive_session` is the seventh: a document of the compiled class
//! (docs/adr/0159), whose machine only the Rust backend prints as its own
//! transition body beside `Engine<P>`, so the seven-channel contract has
//! nothing to hold in the other channels. It lives with the other documents of
//! its class at `tests/integration/static_class/reactive_session.scxml`, and
//! `tests/a_compiled_machine_runs_as_its_engine_does.rs` drives the two forms.
//! `payload_scout` and `payload_scout_answered` are the eighth and ninth, for
//! the same reason: documents of the compiled class whose guards read the typed
//! payload of the event their transition takes (docs/adr/0168, stage 2), at
//! `tests/integration/static_class/<stem>.scxml`, driven in both forms by the
//! same test. `lease_keeper`, `keep_alive` and `settle_timer` are the tenth to
//! twelfth, documents of the class that keep time (docs/adr/0168, stage 2),
//! there and driven there too; `lease_unproven`, the thirteenth, is the lease
//! whose delay the build does not prove a time, held there outside the class.
//! `lease_ranged` and `lease_unranged` are the fourteenth and fifteenth: a
//! lease whose length is an input too, of the class where the input declares
//! its range and outside it where it declares none (docs/adr/0172, D1a).
//! `eventless_chain`, `raise_in_turn`, `eventless_raise`,
//! `eventless_after_raise`, `eventless_budget` and `raise_at_end` are the
//! sixteenth to twenty-first, documents of the class that complete Appendix
//! D's macrostep on eventless transitions and events they raise for themselves
//! (docs/adr/0168, stage 2), there and driven there too; `raise_unproven`,
//! the twenty-second, raises events whose queue has no proven depth, held
//! there outside the class. `done_in_order`, `done_chain`, `done_nested_data`
//! and `done_top_data` are the twenty-third to twenty-sixth, documents of the
//! class that enter a `<final>` below a state or carry `<donedata>`
//! (docs/adr/0168, stage 2, step 4), there and driven there too;
//! `done_data_fails`, the twenty-seventh, carries `<donedata>` that can fail,
//! held there outside the class. `invoke_done`, `invoke_cancel`, `invoke_talk`
//! and `invoke_order` are the twenty-eighth to thirty-first, documents of the
//! class that invoke child sessions (docs/adr/0168, stage 2, step 5), there and
//! driven there too, each directory holding the machines of the children its
//! document writes inline; `invoke_argument_fails`, the thirty-second, invokes
//! with an argument that can fail as its child starts, held there outside the
//! class. `regions_step_together`, `region_preempts_leaving`,
//! `parallel_completes`, `history_restores` and `history_in_region` are the
//! thirty-third to thirty-seventh, documents of the class with a `<parallel>`
//! or a `<history>` (docs/adr/0168, stage 3), whose printed body keeps the
//! configuration as a set of bits, there and driven there too.
//!
//! `seam_call` is the thirty-eighth: the machine of a statechart that calls a
//! seam (docs/adr/0170, the amendment of order step 6), which only the Rust
//! lane serves, so no channel contract holds it. Its document lives beside the
//! seam and the body it calls, at
//! `backends/rust/seam-conformance/documents/shop.scxml`, and its index names
//! that crate's unit of the seam as the machine's sibling;
//! `tests/a_statechart_calls_a_proved_seam_body.rs` runs it. Beside it is the
//! machine of `backends/rust/seam-conformance/documents/desk.scxml`, which
//! passes a text and a byte string to the seam `label` and takes each back
//! (docs/adr/0170, the amendment for a call that carries a byte string and a
//! text), its unit named the same way;
//! `tests/a_statechart_carries_a_text_and_a_byte_string_to_a_proved_seam_body.rs`
//! runs it. And the machine of
//! `backends/rust/seam-conformance/documents/gauge.scxml`, which takes a byte
//! string that may be absent back from the seam `meter` and hands it on
//! (docs/adr/0212, the order of work, step 6);
//! `tests/a_statechart_carries_a_byte_string_that_may_be_absent_to_a_seam_body.rs`
//! runs it.
//!
//! `due_slots`, `lease_and_beat`, `in_ladder` and `in_beside_data` are the
//! thirty-ninth to forty-second, documents of the compiled class again
//! (docs/adr/0168, the amendment of 2026-12-17): the first two arm delayed sends
//! the printed body keeps in slots of its own, the other two ask `In()`, whose
//! answer it has written in. They live with the others of their class and
//! `tests/a_compiled_machine_runs_as_its_engine_does.rs` drives both forms.
//!
//! `steward` is the forty-third: a statechart that says what another system
//! tells it as entries of an observed stream (docs/adr/0238, step 8), which only
//! the Rust lane serves. It lives with the records it says at
//! `tests/integration/observing/steward.scxml`, and
//! `tests/an_observation_is_an_entry_of_the_stream_its_machine_says.rs` runs it.
//!
//! `doorkeeper` is the forty-fourth: a statechart that says that a person stands
//! no more (docs/adr/0238, step 8), to the processor a keyed pool serves. It lives
//! with the records of what it is told at
//! `tests/integration/revoking/doorkeeper.scxml`, and
//! `tests/a_revocation_reaches_the_processor_its_host_serves.rs` runs it.
//!
//! `bench_rig` and `door_minder` are the forty-fifth and forty-sixth, documents
//! of the compiled class whose machine at rest is a small value
//! (docs/adr/0252). They live with the others of their class;
//! `tests/a_machine_at_rest_is_put_down_and_taken_up.rs` holds what the value
//! is, and `tests/a_compiled_machine_runs_as_its_engine_does.rs` drives both
//! forms, and the machine put down and taken up after every call.

// One module per directory the tree placed under src/integration, each read
// from its `mod.rs` in OUT_DIR: `#[path]` cannot take `env!("OUT_DIR")`, so
// the build script writes the declarations.
include!(concat!(env!("OUT_DIR"), "/integration.rs"));
