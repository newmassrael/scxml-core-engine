// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A list held in the value moves onto the heap (`BoundedList::into_storage`,
//! the `From` between the storages) with one copy of it on the stack, the one
//! its call is handed: the elements are taken out of the list where it stands,
//! one at a time, through a borrow of it (`BoundedList::drain`). A walk by
//! value of the list carries the whole of its slots instead, and a debug build
//! holds each move of that walk in a frame of its own, three or more copies of
//! the list deep.
//!
//! The list is built in a place of its own on the heap
//! (`BoundedList::write_empty`), so the thread's stack holds no copy of it but
//! the one handed to the call. The thread's stack is twice the list's size:
//! room for that copy and for the frames that move one element at a time, and
//! not for a second copy of the list beside it. The judgement is a debug
//! build's: an optimised build may fold the copies a walk by value makes into
//! one. A thread that overflows its stack ends the process, so this is a binary
//! of its own.

use std::alloc::{alloc, handle_alloc_error, Layout};

use sce_portable_bytes::{BoundedList, Heap, Inline};

/// The bytes of one element.
const ENTRY: usize = 4096;
/// The elements of the list.
const COUNT: usize = 64;

type Entry = [u8; ENTRY];
type HeldInline = BoundedList<Entry, COUNT, Inline>;
type HeldOnTheHeap = BoundedList<Entry, COUNT, Heap>;

/// The list of `COUNT` elements, each filled with its place, built where it
/// lives on the heap: a list built by value is copied through the stack of the
/// thread that builds it.
fn built() -> Box<HeldInline> {
    let layout = Layout::new::<HeldInline>();
    // SAFETY: the layout is the list's, which is not of size zero.
    let place = unsafe { alloc(layout) }.cast::<HeldInline>();
    if place.is_null() {
        handle_alloc_error(layout);
    }
    // SAFETY: `place` is the global allocator's, of the list's layout, and
    // holds nothing; the empty list written there is the list the box then
    // holds and frees with that layout.
    let mut list = unsafe {
        HeldInline::write_empty(place);
        Box::from_raw(place)
    };
    for at in 0..COUNT {
        let byte = u8::try_from(at).expect("fewer elements than a byte counts");
        assert!(
            list.push([byte; ENTRY]).is_ok(),
            "the elements fit the list"
        );
    }
    list
}

#[test]
fn an_inline_list_moves_onto_the_heap_in_a_stack_of_twice_its_size() {
    let stack = 2 * core::mem::size_of::<HeldInline>();
    let whole = std::thread::Builder::new()
        .stack_size(stack)
        .spawn(|| {
            let list = built();
            let moved: HeldOnTheHeap = (*list).into_storage();
            moved.len() == COUNT
                && moved
                    .iter()
                    .zip(0u8..)
                    .all(|(entry, at)| entry.iter().all(|&byte| byte == at))
        })
        .expect("a thread of the stack asked for")
        .join()
        .expect("the move returns");
    assert!(whole, "every element is moved, in order");
}
