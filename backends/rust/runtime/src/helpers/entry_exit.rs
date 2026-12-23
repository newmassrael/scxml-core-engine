// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

//! §scxml-3.8 / §scxml-3.9: Entry/exit action block execution with error isolation.
//!
//! 1:1 port of `sce/include/core/EntryExitHelper.h`. Provides block-based
//! execution of `<onentry>` and `<onexit>` handlers with W3C-mandated error
//! isolation: if one block fails, remaining blocks still execute.
//!
//! In the C++ code, blocks are `std::vector<std::function<void()>>` and
//! error isolation is provided by lambda scope (return stops one block only).
//! In Rust, we use `&mut [Box<dyn FnMut()>]` or closures for the same effect.
//!
//! SCE Protocol-Synthesis RFC §synth-5-J-2: the `Box<dyn FnMut()>` block
//! variants (`execute_entry_blocks` / `execute_exit_blocks`, `!no_std`-gated) require
//! `alloc` and are gated to `!no_std`. The pure-closure variants
//! ([`execute_entry_closures`] / [`execute_exit_closures`]) take
//! `&mut [&mut dyn FnMut()]` slices (no allocation) and stay available under
//! `--no-default-features`. The generated AOT code under no_std prefers the
//! closure form per the same lock-in.

//! The state a block runs for is the machine's own state, `P::State`, and a
//! record of it carries the state's `StateId` (docs/adr/0244); `None` is a
//! block of no named state.

use crate::log_seam::{log_event, Named};
use crate::policy::StatePolicy;

/// §scxml-3.8: Execute onentry action blocks with error isolation.
///
/// Each block corresponds to one `<onentry>` element. If an error occurs in
/// one block (it raises error.execution and returns), subsequent blocks still
/// execute per §scxml-3.8.
///
/// Ports C++ `EntryExitHelper<StatePolicy, Engine>::executeEntryBlocks`.
///
/// SCE Protocol-Synthesis RFC §synth-5-J-2: gated to `!no_std` because `Box<dyn FnMut()>`
/// requires `alloc`. The closure-slice variant
/// [`execute_entry_closures`] is the no_std-compatible alternative.
#[cfg(feature = "std")]
pub fn execute_entry_blocks<P: StatePolicy>(
    blocks: &mut [Box<dyn FnMut()>],
    state: Option<P::State>,
) {
    let count = crate::log_seam::count(blocks.len());

    match state {
        Some(state) => log_event!(
            ENTRY_BLOCKS_FOR_STATE,
            U32(count),
            State(Named::state::<P>(state))
        ),
        None => log_event!(ENTRY_BLOCKS, U32(count)),
    }

    for (place, block) in (1u32..).zip(blocks.iter_mut()) {
        log_event!(ENTRY_BLOCK, U32(place), U32(count));
        // §scxml-3.8: Each block runs independently; error in one
        // does not prevent execution of subsequent blocks.
        block();
    }

    if let Some(state) = state {
        log_event!(ENTRY_BLOCKS_COMPLETED, State(Named::state::<P>(state)));
    }
}

/// §scxml-3.9: Execute onexit action blocks with error isolation.
///
/// Same semantics as [`execute_entry_blocks`] but for `<onexit>` handlers.
///
/// Ports C++ `EntryExitHelper<StatePolicy, Engine>::executeExitBlocks`.
///
/// SCE Protocol-Synthesis RFC §synth-5-J-2: gated to `!no_std` because `Box<dyn FnMut()>`
/// requires `alloc`. The closure-slice variant
/// [`execute_exit_closures`] is the no_std-compatible alternative.
#[cfg(feature = "std")]
pub fn execute_exit_blocks<P: StatePolicy>(
    blocks: &mut [Box<dyn FnMut()>],
    state: Option<P::State>,
) {
    let count = crate::log_seam::count(blocks.len());

    match state {
        Some(state) => log_event!(
            EXIT_BLOCKS_FOR_STATE,
            U32(count),
            State(Named::state::<P>(state))
        ),
        None => log_event!(EXIT_BLOCKS, U32(count)),
    }

    for (place, block) in (1u32..).zip(blocks.iter_mut()) {
        log_event!(EXIT_BLOCK, U32(place), U32(count));
        block();
    }

    if let Some(state) = state {
        log_event!(EXIT_BLOCKS_COMPLETED, State(Named::state::<P>(state)));
    }
}

/// Convenience variant: execute entry blocks from closures (no allocation needed).
///
/// Accepts an iterator of closures instead of boxed trait objects.
pub fn execute_entry_closures<P: StatePolicy>(
    closures: &mut [&mut dyn FnMut()],
    state: Option<P::State>,
) {
    let count = crate::log_seam::count(closures.len());

    if let Some(state) = state {
        log_event!(
            ENTRY_CLOSURES_FOR_STATE,
            U32(count),
            State(Named::state::<P>(state))
        );
    }

    for (place, closure) in (1u32..).zip(closures.iter_mut()) {
        log_event!(ENTRY_CLOSURE, U32(place), U32(count));
        closure();
    }
}

/// Convenience variant: execute exit blocks from closures.
pub fn execute_exit_closures<P: StatePolicy>(
    closures: &mut [&mut dyn FnMut()],
    state: Option<P::State>,
) {
    let count = crate::log_seam::count(closures.len());

    if let Some(state) = state {
        log_event!(
            EXIT_CLOSURES_FOR_STATE,
            U32(count),
            State(Named::state::<P>(state))
        );
    }

    for (place, closure) in (1u32..).zip(closures.iter_mut()) {
        log_event!(EXIT_CLOSURE, U32(place), U32(count));
        closure();
    }
}
