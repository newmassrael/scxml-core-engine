// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The stop of a fact the runtime's types cannot state, found broken
//! (docs/adr/0219, D2).
//!
//! Some facts a generated program rests on are proved where it is built or
//! promised by the code that hands a value in, and no type here holds them:
//! an index the interval analysis proved below its collection's length
//! (SCE_FORGE.md §3.4.1), an append it proved within its buffer (§4.12), a
//! source that says the same thing each time it is read (docs/adr/0061 §3).
//! The runtime tests each where it uses it, since a test is all safe Rust has,
//! and a test that fails has no value to go on with and no failure its caller
//! could be handed. It stops the program here, through [`broken`].
//!
//! A build with debug assertions panics, with the message that names the
//! fact, as the overflow check of a proven `+` asserts its proof in that
//! build. A build without them reaches no panic from here: it aborts the
//! process where the standard library is linked (`std`), and otherwise halts
//! in place, which needs no library and no handler. So an image built for
//! release holds no path from a stop of the runtime to the panic machinery,
//! and a bare-metal image built with `panic = "abort"` reaches its panic
//! handler from none of them (`scripts/codec_frame_probe.sh` refuses one).

/// Stop the program where the fact `why` names was found broken: a panic
/// with `why` as its message, out of line and cold, where debug assertions
/// are on, placed where a caller that tracks its own caller was called.
#[cfg(debug_assertions)]
#[cold]
#[inline(never)]
#[track_caller]
pub(crate) fn broken(why: &'static str) -> ! {
    panic!("{why}")
}

/// Stop the program where the fact `_why` names was found broken, with no
/// panic where debug assertions are off: each stop inlines one call of
/// [`halt`], which takes no argument, and the message is left out of the
/// image.
#[cfg(not(debug_assertions))]
#[inline(always)]
pub(crate) fn broken(_why: &'static str) -> ! {
    halt()
}

/// The end of a program whose standard library is linked: the process is
/// aborted, as `panic = "abort"` ends one, and no panic is raised.
#[cfg(all(not(debug_assertions), feature = "std"))]
#[cold]
#[inline(never)]
fn halt() -> ! {
    std::process::abort()
}

/// The end of a program with no standard library: it stays here. Stable
/// `core` has no trap instruction to stop with, so the stop is the loop a C
/// compiler with no trap stops with (`SCE_UNREACHED`, docs/adr/0110 D1); a
/// watchdog reads it as a program that cannot go on.
#[cfg(all(not(debug_assertions), not(feature = "std")))]
#[cold]
#[inline(never)]
fn halt() -> ! {
    loop {
        core::hint::spin_loop();
    }
}

#[cfg(all(test, debug_assertions))]
mod tests {
    /// A build with debug assertions stops with the message that names the
    /// fact, which is how a test of a stop reads which one it reached.
    #[test]
    #[should_panic(expected = "the fact this test names was broken")]
    fn a_broken_fact_panics_with_its_message_where_debug_assertions_are_on() {
        super::broken("the fact this test names was broken");
    }
}
