// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The stack the generator works on, whose size the generator states.
//!
//! How deep the generator goes is its own affair: its frames, which a build
//! that optimises nothing makes large, and the nesting of the document it is
//! given. How much stack there is is the affair of whoever started the thread:
//! the first thread of a program has 8 MiB on Linux and macOS and 1 MiB on
//! Windows, and the first thread of a build script is the first thread of a
//! program. So the generator does not work on the stack it is found on. The
//! work is run on a thread of [`BYTES`], the same on every system:
//!
//! - every command of `sce-codegen`, and of a build script that serves as the
//!   generator of its own runs;
//! - what the library does for a build script in the script's own process
//!   (`compile_scxml` and its kind, and the trees of
//!   `action::build_script::materialize_trees`), which goes through [`run`]
//!   by itself;
//! - what a build script does with the rest of the library, which it hands to
//!   [`run`] as a whole;
//! - the threads the generator starts to work beside its first
//!   ([`spawn_scoped`]).
//!
//! The library called from any other place works on the stack of its caller: the
//! C interface, which a host calls on a thread of its own, and the WASM build,
//! which has one thread.

use std::cell::Cell;
use std::thread::{self, Scope, ScopedJoinHandle};

/// The bytes of stack the generator works on, 256 MiB.
///
/// What it rests on, measured on 2026-12-27 of a generator that nothing
/// optimised, which is how a plain build and every build script have it
/// (docs/adr/0245, the amendment of that day):
///
/// - The command line alone takes 2,662,335 bytes, in every command and before
///   a document is opened. No generation of the trees of this repository that
///   was read, and no check of a document, went deeper than that.
/// - Each level a document nests takes more: 122,416 bytes for an `<sce:if>`
///   within another, 51,712 for a `<state>`, and about 45,600 for a
///   parenthesis.
/// - An expression 256 parentheses deep within 256 such blocks therefore needs
///   about 46 MB, and this is more than five times that.
///
/// It is address space and not memory: a system gives a thread's stack a page
/// when the page is first written. One that counts what is promised rather than
/// what is used (Linux with `vm.overcommit_memory=2`) counts all of it, for each
/// thread there is.
///
/// The test `the_generator_works_within_half_of_its_stack` measures such a
/// document again.
pub const BYTES: usize = 256 * 1024 * 1024;

/// What the generator's threads are named, which a panic and an overflow say.
const NAME: &str = "sce-codegen";

thread_local! {
    /// Whether this thread was started here, with [`BYTES`] of stack.
    static STARTED_HERE: Cell<bool> = const { Cell::new(false) };
}

/// Do `work` on a thread that has [`BYTES`] of stack, and answer what it
/// answers. On such a thread already, it is done there. A panic of the work is
/// the caller's.
///
/// The work is done under the numbers this thread was given
/// ([`crate::limits::scope`]), and what it read of them is read here
/// afterwards ([`crate::limits::unused`]), as if it had been done here. What
/// else a thread keeps for its own later use, a compiled schema among it, is
/// kept by the thread that does the work and ends with it: a build script
/// hands over all it does at once.
///
/// ```ignore
/// // build.rs
/// fn main() {
///     sce_build::stack::run(|| {
///         // Every call of the library.
///     });
/// }
/// ```
pub fn run<T: Send>(work: impl FnOnce() -> T + Send) -> T {
    // The WASM build has no threads, and the stack of its one is the page's
    // to give: the linker of the module states it.
    if STARTED_HERE.get() || cfg!(target_family = "wasm") {
        return work();
    }
    let given = crate::limits::handed_over();
    let ended = thread::scope(|scope| {
        spawn_scoped(scope, move || {
            crate::limits::take_over(given);
            let answer = work();
            (answer, crate::limits::handed_over())
        })
        .join()
    });
    match ended {
        Ok((answer, read)) => {
            crate::limits::take_over(read);
            answer
        }
        Err(panic) => std::panic::resume_unwind(panic),
    }
}

/// Start a thread of `scope` that has [`BYTES`] of stack: what the generator
/// does on more than one thread at once, it does on these.
pub fn spawn_scoped<'scope, T: Send + 'scope>(
    scope: &'scope Scope<'scope, '_>,
    work: impl FnOnce() -> T + Send + 'scope,
) -> ScopedJoinHandle<'scope, T> {
    thread::Builder::new()
        .name(NAME.to_string())
        .stack_size(BYTES)
        .spawn_scoped(scope, move || {
            STARTED_HERE.set(true);
            work()
        })
        .unwrap_or_else(|refused| {
            panic!("the system starts no thread with {BYTES} bytes of stack: {refused}")
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::limits::{self, Limits};

    /// Goes `left` calls deep, each with a frame of 64 KiB that is written.
    #[inline(never)]
    fn deep(left: usize) -> usize {
        let mut frame = [0u8; 64 * 1024];
        frame[left % frame.len()] = 1;
        let below = if left == 0 { 0 } else { deep(left - 1) };
        below + usize::from(std::hint::black_box(&frame)[left % frame.len()])
    }

    /// Work is done on as much stack as is stated, whatever the thread that
    /// asks for it has: 12 MiB of it are used here, more than any system gives
    /// a thread where nothing is stated, from a thread that has 256 KiB, and by
    /// a thread the work starts. Red, by an overflow of the thread, if either
    /// has the stack it is given where nothing is stated.
    #[test]
    fn work_has_the_stack_that_is_stated_whatever_the_caller_has() {
        let calls = 12 * 1024 * 1024 / (64 * 1024);
        let went = thread::Builder::new()
            .stack_size(256 * 1024)
            .spawn(move || {
                run(|| {
                    let beside = thread::scope(|scope| {
                        spawn_scoped(scope, || deep(calls)).join().expect("it ends")
                    });
                    (deep(calls), beside)
                })
            })
            .expect("a thread with a small stack")
            .join()
            .expect("the work ends");
        assert_eq!(went, (calls + 1, calls + 1));
    }

    /// Work asked for on the generator's own thread, and on one it started, is
    /// done there: what the thread keeps is still its own. Red if [`run`]
    /// starts a thread in either.
    #[test]
    fn work_within_work_stays_on_its_thread() {
        let (outer, inner, beside) = run(|| {
            let beside = thread::scope(|scope| {
                spawn_scoped(scope, || {
                    (thread::current().id(), run(|| thread::current().id()))
                })
                .join()
                .expect("it ends")
            });
            (
                thread::current().id(),
                run(|| thread::current().id()),
                beside,
            )
        });
        assert_ne!(outer, thread::current().id());
        assert_eq!(outer, inner);
        assert_eq!(beside.0, beside.1);
    }

    /// The numbers a caller was given are the work's, and which of them the
    /// work read is the caller's to ask. Red if the work is done without them,
    /// or if the record stays on the thread that ended.
    #[test]
    fn the_work_has_the_callers_limits_and_leaves_it_what_was_read() {
        let limits = Limits::parse(["room=9", "hall=4"]).expect("two limits");
        let _scope = limits::scope(&limits);
        assert_eq!(run(|| limits::resolve("room", 1)), 9);
        assert_eq!(limits::applied(), [("room".to_string(), 9)]);
        assert_eq!(limits::unused(), ["hall"]);
    }

    /// A panic of the work is the caller's, with what it was raised with, and
    /// the caller still has the limits it had. Red if the panic is swallowed or
    /// said in other words.
    #[test]
    fn a_panic_of_the_work_is_the_callers() {
        let limits = Limits::parse(["room=9"]).expect("a limit");
        let _scope = limits::scope(&limits);
        let panic = std::panic::catch_unwind(|| run::<()>(|| panic!("no such document")))
            .expect_err("the work panicked");
        assert_eq!(panic.downcast_ref::<&str>(), Some(&"no such document"));
        assert_eq!(limits::current(), limits);
    }
}
