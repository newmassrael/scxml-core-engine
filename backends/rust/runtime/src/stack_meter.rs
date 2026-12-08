// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The stack one call takes, measured by painting (docs/adr/0111, amendment of
//! 2026-12-09, "the stack one event takes, measured").
//!
//! A deployment sizes the stack its machine runs on, and the deepest the
//! machine goes is what it takes to process one event: a step that takes a
//! posted event, or a pump's call that hands one row on to be processed under
//! the drive. [`on_a_measured_stack`] runs a body on a thread of its own, and
//! [`StackMeter::measure`] runs one call there and says how deep below the
//! place it was called from the call wrote: the stack below is painted with a
//! known word first, and after the call the deepest word that is no longer
//! that word is its high-water mark.
//!
//! What it measures is the build it runs in: the compiler, its profile and the
//! target decide the frames. A number taken here bounds a deployment built the
//! same way, and a deployment of another target measures its own build the
//! same way. A frame that reserves more than it writes is seen only as far as
//! it writes; the stack probes of a frame larger than a page write a word in
//! each page of it, so what is missed is less than a page.
//!
//! The painting writes and reads the thread's stack below the frame that is
//! running, which no value of the program owns. It is what every stack painter
//! does, an RTOS's check of a task's stack among them, and it is done here
//! with volatile accesses through addresses made of integers, so that the
//! compiler assumes nothing of them. The thread is one this module starts, of
//! a size it chooses, so the stack it paints is there. It is a tool for tests:
//! no machine calls it.
//!
//! `std` only, on Linux and macOS, whose threads' stacks are mapped whole
//! below the frame that starts them, with a guard page below that the
//! painting, which writes downward, reaches before anything else.

use std::hint::black_box;

/// The word the stack below a measured call is painted with.
const PAINT: u64 = 0x5CE5_7AC4_5CE5_7AC4;

/// The size of the word the stack is painted and read in.
const WORD: usize = core::mem::size_of::<u64>();

/// The bytes left unpainted just below the frame of the call that paints: the
/// room a frame may use below its stack pointer without moving it (the red
/// zone of the x86-64 System V ABI is 128 bytes), with room to spare.
const UNDER_THE_PAINTER: usize = 1024;

/// The stack a measuring thread has beside twice the depth it paints: the
/// thread's own start and the body's frames down to the place it measures
/// from, which are to take less than the depth and this together.
const RESERVE: usize = 256 * 1024;

/// How deep one call wrote below the place it was called from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HighWater {
    /// The bytes from the place the call was made to the deepest word it
    /// wrote, to the word. Where the call wrote no word that was painted, the
    /// bytes down to the first word painted: the call wrote no deeper.
    pub bytes: usize,
    /// Whether the call wrote the deepest word painted, so that it may have
    /// gone deeper: `bytes` is then how deep it went at least.
    pub past_the_paint: bool,
}

/// What measures calls on a thread [`on_a_measured_stack`] started.
#[derive(Debug)]
pub struct StackMeter {
    /// The bytes painted below each measured call.
    depth: usize,
}

impl StackMeter {
    /// The bytes painted below each measured call, the most a call is
    /// measured to without being past the paint.
    pub fn depth(&self) -> usize {
        self.depth
    }

    /// Run `call` and say how deep below this call it wrote. The stack below
    /// is painted before each call, so each measure is of its own call alone.
    #[inline(never)]
    pub fn measure<T>(&mut self, call: impl FnOnce() -> T) -> (T, HighWater) {
        let from = stack_address();
        let painted = paint(self.depth);
        let value = run(call);
        (value, painted.read(from))
    }
}

/// Run `body` on a thread of its own whose stack holds `depth` bytes painted
/// below any place the body measures from, with its [`StackMeter`], and answer
/// what it answers. A panic of the body is the caller's again.
pub fn on_a_measured_stack<R: Send>(
    depth: usize,
    body: impl FnOnce(&mut StackMeter) -> R + Send,
) -> R {
    let depth = depth.next_multiple_of(WORD);
    std::thread::scope(|scope| {
        let thread = std::thread::Builder::new()
            .name("sce stack meter".to_string())
            .stack_size(2 * depth + RESERVE)
            .spawn_scoped(scope, move || body(&mut StackMeter { depth }))
            .expect("the measuring thread starts");
        match thread.join() {
            Ok(answer) => answer,
            Err(panic) => std::panic::resume_unwind(panic),
        }
    })
}

/// Where the stack is now: the address of a byte of the frame of this call,
/// just below the frame of its caller.
#[inline(never)]
fn stack_address() -> usize {
    let marker = 0u8;
    black_box(&marker) as *const u8 as usize
}

/// The words painted below a frame, from `low` up to `high`.
#[derive(Debug, Clone, Copy)]
struct Painted {
    low: usize,
    high: usize,
}

impl Painted {
    /// How deep below `from` the call that ran since the painting wrote.
    fn read(self, from: usize) -> HighWater {
        let mut at = self.low;
        while at < self.high {
            // SAFETY: `at` is a word of [`paint`]'s, aligned to a word and
            // within the stack of this thread, which is mapped: the call that
            // painted it wrote it, and nothing has unmapped it since.
            let word = unsafe { core::ptr::read_volatile(at as *const u64) };
            if word != PAINT {
                break;
            }
            at += WORD;
        }
        HighWater {
            bytes: from - at,
            past_the_paint: at == self.low,
        }
    }
}

/// Paint `depth` bytes of the stack below the frame of this call, leaving
/// [`UNDER_THE_PAINTER`] bytes unpainted just below it.
#[inline(never)]
fn paint(depth: usize) -> Painted {
    let high = (stack_address() - UNDER_THE_PAINTER) & !(WORD - 1);
    let low = high - depth;
    let mut at = high;
    // Downward, so that a stack too small for the depth meets its guard page
    // before anything else.
    while at > low {
        at -= WORD;
        // SAFETY: `at` is aligned to a word and lies below the frame of this
        // call, on the stack of a thread [`on_a_measured_stack`] started with
        // room for twice the depth below the place its body measures from, so
        // it is mapped and no frame that is running holds it.
        unsafe { core::ptr::write_volatile(at as *mut u64, PAINT) };
    }
    Painted { low, high }
}

/// Make the call in a frame of its own, below the frame that measures it.
#[inline(never)]
fn run<T>(call: impl FnOnce() -> T) -> T {
    call()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bytes of the array [`writes_an_array`] writes.
    const ARRAY: usize = 64 * 1024;

    /// A call whose frame holds an array of [`ARRAY`] bytes, each written.
    #[inline(never)]
    fn writes_an_array() -> u8 {
        let mut array = [0u8; ARRAY];
        for (at, byte) in array.iter_mut().enumerate() {
            *byte = at as u8;
        }
        black_box(&array)[ARRAY - 1]
    }

    /// A call that writes an array on its stack is measured at least as deep
    /// as the array and not much deeper, and the call measured after it on
    /// the same thread is measured alone. Red if the painting or the reading
    /// misses the call's frames, or if a measure reads what the call before
    /// it wrote.
    #[test]
    #[cfg_attr(
        miri,
        ignore = "painting reads and writes the stack below the running frame"
    )]
    fn a_call_is_measured_as_deep_as_it_writes_and_alone() {
        let (deep, shallow) = on_a_measured_stack(256 * 1024, |meter| {
            let (last, deep) = meter.measure(writes_an_array);
            assert_eq!(last, (ARRAY - 1) as u8);
            let (sum, shallow) = meter.measure(|| black_box(1u32) + 1);
            assert_eq!(sum, 2);
            (deep, shallow)
        });
        assert!(!deep.past_the_paint, "{deep:?}");
        assert!(
            deep.bytes >= ARRAY && deep.bytes < ARRAY + 16 * 1024,
            "an array of {ARRAY} bytes measured at {deep:?}"
        );
        assert!(!shallow.past_the_paint, "{shallow:?}");
        assert!(
            shallow.bytes < 8 * 1024,
            "a call of a few words measured at {shallow:?}"
        );
    }

    /// A call that writes deeper than the paint is said to be past it, and is
    /// measured at least as deep as the paint. Red if a measure that ran out
    /// of paint is read as one that held within it.
    #[test]
    #[cfg_attr(
        miri,
        ignore = "painting reads and writes the stack below the running frame"
    )]
    fn a_call_deeper_than_the_paint_is_said_to_be_past_it() {
        let depth = 16 * 1024;
        let (last, high) = on_a_measured_stack(depth, |meter| meter.measure(writes_an_array));
        assert_eq!(last, (ARRAY - 1) as u8);
        assert!(high.past_the_paint, "{high:?}");
        assert!(high.bytes >= depth, "{high:?}");
    }
}
