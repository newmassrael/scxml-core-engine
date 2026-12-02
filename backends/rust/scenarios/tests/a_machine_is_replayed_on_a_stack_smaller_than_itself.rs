// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// docs/adr/0175, D7: every scenario of the record-list documents replayed on a thread
// whose stack is a page smaller than the largest machine the replay builds. A machine
// generated with no deployment keeps its lists at their bounds inside itself, so a step
// that holds a copy of it on the stack, in the frame that builds it, restores it, or
// starts the child that holds it, overflows that stack. An overflow aborts the process
// it happens in, not the thread, which is why this is a test binary of its own: in the
// table's binary it would take every other row's verdict with it.
//
// The machines are compiled at the level a wasm32 module is (Cargo.toml, the test
// profile of this package): a debug build gives every local and every temporary a slot
// of its own, so a copy of a list at its bound, or of the machine, is a frame of that
// size there, where an optimised build folds it away. A wasm32 module has a stack of
// one MiB and no guard page, and a frame past it reads memory out of bounds.

use sce_rust_runtime::Engine;
use sce_rust_scenarios::integration::static_datamodel::record_list_parent_sm::RecordListParentPolicy;
use sce_rust_scenarios::integration::static_datamodel::record_list_sm::RecordListPolicy;
use sce_rust_scenarios::machines::{machine_of, run, NAMES};

/// What the stack is smaller than the machine by.
const PAGE: usize = 4096;

/// Replay every row of the table whose machine is `module`, each on a thread of its own
/// whose stack is `stack` bytes, and hold each to having returned.
fn replay_every_row_of(module: &str, stack: usize) {
    let rows: Vec<&'static str> = NAMES
        .iter()
        .copied()
        .filter(|name| machine_of(name) == Some(module))
        .collect();
    assert!(
        !rows.is_empty(),
        "the table has no row of `{module}`: a test that replayed none would pass"
    );
    for name in rows {
        let replayed = std::thread::Builder::new()
            .name(name.to_string())
            .stack_size(stack)
            .spawn(move || run(name))
            .expect("the replay's thread starts")
            .join();
        assert!(
            replayed.is_ok(),
            "`{name}` did not replay on a stack of {stack} bytes"
        );
    }
}

/// The replay below judges the build whose frames hold every temporary, or nothing:
/// at a level that folds a copy away, a frame that holds one in a wasm32 module
/// passes here.
#[test]
fn the_machines_replayed_here_are_compiled_unoptimised() {
    assert_eq!(
        env!("SCE_SCENARIOS_OPT_LEVEL"),
        "0",
        "the scenario replay is compiled at an optimisation level other than the debug \
         build's; its machines' frames are not the ones a wasm32 module runs"
    );
}

#[test]
fn every_record_list_scenario_replays_on_a_stack_smaller_than_its_machine() {
    let machine = std::mem::size_of::<Engine<RecordListPolicy>>();
    replay_every_row_of("record_list_sm", machine - PAGE);
}

/// The parent's own machine is small; the largest the replay builds is the list it
/// invokes, which it starts in the child's box and resumes there after a restore
/// (docs/adr/0175, D5). The stack is a page smaller than that.
#[test]
fn every_record_list_parent_scenario_replays_on_a_stack_smaller_than_its_child() {
    let largest = std::mem::size_of::<Engine<RecordListParentPolicy>>()
        .max(std::mem::size_of::<Engine<RecordListPolicy>>());
    replay_every_row_of("record_list_parent_sm", largest - PAGE);
}
