// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0086, section 16.3: a collection held in `Inline` storage never
//! allocates, in a build where an allocator is there and the crate's `alloc`
//! feature is on. The storage is a parameter of the type, not a feature of the
//! build, so a machine of fixed memory keeps its collections in the value
//! beside a machine that grows them, in one build.
//!
//! This binary's global allocator counts each allocation the test's own thread
//! makes while it counts, so the harness's threads are not counted.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicUsize, Ordering};

use sce_portable_bytes::{BoundedList, Inline, SceBytes, SceString};

/// The system allocator, counting the allocations of a thread that asked it
/// to.
struct Counting;

static ALLOCATED: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    static COUNTING: Cell<bool> = const { Cell::new(false) };
}

fn counted() {
    // A thread whose locals are already gone counts nothing.
    if COUNTING.try_with(Cell::get).unwrap_or(false) {
        ALLOCATED.fetch_add(1, Ordering::SeqCst);
    }
}

// SAFETY: every call is handed to the system allocator as it was made; the
// count is a side effect that touches no memory the allocator hands out.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        counted();
        System.alloc(layout)
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        counted();
        System.alloc_zeroed(layout)
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        counted();
        System.realloc(ptr, layout, new_size)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout);
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

/// How many allocations `work` made on this thread.
fn allocations_of(work: impl FnOnce()) -> usize {
    let before = ALLOCATED.load(Ordering::SeqCst);
    COUNTING.with(|counting| counting.set(true));
    work();
    COUNTING.with(|counting| counting.set(false));
    ALLOCATED.load(Ordering::SeqCst) - before
}

#[test]
fn an_inline_collection_never_allocates_in_a_build_with_an_allocator() {
    // The counter counts: a growing vector on this thread is seen.
    let seen = allocations_of(|| {
        let grown: Vec<u64> = (0..64).collect();
        assert_eq!(grown.len(), 64);
    });
    assert!(
        seen > 0,
        "the counting allocator saw no allocation of a Vec"
    );

    let made = allocations_of(|| {
        let mut list = BoundedList::<u64, 64, Inline>::new();
        for each in 0..64u64 {
            assert!(list.push(each).is_ok());
        }
        assert!(list.push(64).is_err(), "a list of 64 takes no 65th element");

        let mut text = SceString::<32, Inline>::new();
        for _ in 0..8 {
            assert!(text.try_push_str("abcd").is_ok());
        }
        assert!(
            text.try_push_str("e").is_err(),
            "a text of 32 bytes takes no 33rd"
        );

        let mut bytes = SceBytes::<48, Inline>::with_capacity(48);
        bytes.reserve(48);
        assert!(bytes.extend_from_slice(&[0xa5; 48]).is_ok());
        assert!(
            bytes.push(0).is_err(),
            "a byte string of 48 takes no 49th byte"
        );

        // Copied, widened and walked, still in the value.
        let copy = list.clone();
        let wide = BoundedList::<u64, 80, Inline>::widened(&copy);
        let mut sum = 0u64;
        for each in wide {
            sum += each;
        }
        assert_eq!(sum, (0..64u64).sum::<u64>());
        assert_eq!(SceString::<40, Inline>::widened(&text).len(), 32);
    });
    assert_eq!(
        made, 0,
        "a list, a text and a byte string held Inline and filled to their bounds allocate nothing"
    );
}
