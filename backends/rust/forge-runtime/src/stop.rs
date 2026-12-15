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
//! build, and so does a build that links the standard library (`std`), which
//! a `panic = "abort"` profile ends as an abort. A build with neither reaches
//! no panic from here: it halts in place, which needs no library and no
//! handler. So a bare-metal image built for release holds no path from a stop
//! of the runtime to the panic machinery, and one built with
//! `panic = "abort"` reaches its panic handler from none of them
//! (`scripts/codec_frame_probe.sh` refuses one).
//!
//! The stop is a `const fn` (docs/adr/0231, D3), so a function that tests a
//! fact with it is one too, and a constant evaluated where its crate is built
//! runs the same test: a fact found broken there is a compile error, the panic
//! one the evaluator refuses, the halt one it refuses as an evaluation that
//! does not end (`long_running_const_eval`, denied unless the crate allows it).

/// Stop the program where the fact `why` names was found broken: a panic
/// with `why` as its message, out of line and cold, where debug assertions
/// are on or the standard library is linked, placed where a caller that
/// tracks its own caller was called. The message is the one argument of a
/// `{}`, the form of a panic a constant evaluates.
#[cfg(any(debug_assertions, feature = "std"))]
#[cold]
#[inline(never)]
#[track_caller]
#[allow(
    clippy::uninlined_format_args,
    reason = "a panic a constant evaluates takes its message as the one argument of `{}`"
)]
pub(crate) const fn broken(why: &'static str) -> ! {
    panic!("{}", why)
}

/// Stop the program where the fact `_why` names was found broken, with no
/// panic where debug assertions are off and no standard library is linked:
/// each stop inlines one call of [`halt`], which takes no argument, and the
/// message is left out of the image.
#[cfg(not(any(debug_assertions, feature = "std")))]
#[inline(always)]
pub(crate) const fn broken(_why: &'static str) -> ! {
    halt()
}

/// The end of a program with no standard library: it stays here. Stable
/// `core` has no trap instruction to stop with, so the stop is the loop a C
/// compiler with no trap stops with (`SCE_UNREACHED`, docs/adr/0110 D1); a
/// watchdog reads it as a program that cannot go on. The loop is empty: a
/// hint to the processor that it spins is no `const fn`, and the loop is
/// the stop a constant is refused by.
#[cfg(not(any(debug_assertions, feature = "std")))]
#[cold]
#[inline(never)]
#[allow(
    clippy::empty_loop,
    reason = "the stop of a build with no library is a loop that never ends (docs/adr/0110, D1)"
)]
const fn halt() -> ! {
    loop {}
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
