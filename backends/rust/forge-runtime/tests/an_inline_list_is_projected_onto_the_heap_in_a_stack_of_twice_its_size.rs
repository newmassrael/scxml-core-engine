// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A decoded list held in the value is projected into a list on the heap with
//! one copy of it on the stack, the one its call is handed: the projection
//! (`try_collect_list`, which `try_collect_bounded` and every generated
//! `try_into_owned_in` reach) takes the entries out of the list where it
//! stands, one at a time, through a borrow of it. A walk by value of the list
//! carries the whole of its slots instead, and a debug build holds each move of
//! that walk in a frame of its own, three or more copies of the list deep.
//!
//! The list is built in a place of its own on the heap
//! (`BoundedList::write_empty`), so the thread's stack holds no copy of it but
//! the one handed to the call. The thread's stack is twice the list's size:
//! room for that copy and for the frames that move one entry at a time, and not
//! for a second copy of the list beside it. The judgement is a debug build's:
//! an optimised build may fold the copies a walk by value makes into one. A
//! thread that overflows its stack ends the process, so this is a binary of its
//! own.

use sce_forge_runtime::codec::CodecError;
use sce_forge_runtime::portable::{BoundedList, Heap, Inline};
use sce_forge_runtime::storage::try_collect_list;

/// The bytes of one entry.
const ENTRY: usize = 4096;
/// The entries of the list.
const COUNT: usize = 64;

type Entry = [u8; ENTRY];
type Decoded = BoundedList<Entry, COUNT, Inline>;
type Owned = BoundedList<Entry, COUNT, Heap>;

/// The decoded list of `COUNT` entries, each filled with its place, built
/// where it lives on the heap: a list built by value is copied through the
/// stack of the thread that builds it.
fn decoded() -> Box<Decoded> {
    let mut place = Box::<Decoded>::new_uninit();
    // SAFETY: the box's own place, valid and aligned for the list; the empty
    // list written there is the list the box then holds.
    let mut list = unsafe {
        Decoded::write_empty(place.as_mut_ptr());
        place.assume_init()
    };
    for at in 0..COUNT {
        let byte = u8::try_from(at).expect("fewer entries than a byte counts");
        assert!(list.push([byte; ENTRY]).is_ok(), "the entries fit the list");
    }
    list
}

#[test]
fn an_inline_list_is_projected_onto_the_heap_in_a_stack_of_twice_its_size() {
    let stack = 2 * core::mem::size_of::<Decoded>();
    let whole = std::thread::Builder::new()
        .stack_size(stack)
        .spawn(|| {
            let list = decoded();
            let owned: Result<Owned, CodecError> = try_collect_list(*list, Ok);
            let owned = owned.expect("the heap list holds the bound");
            owned.len() == COUNT
                && owned
                    .iter()
                    .zip(0u8..)
                    .all(|(entry, at)| entry.iter().all(|&byte| byte == at))
        })
        .expect("a thread of the stack asked for")
        .join()
        .expect("the projection returns");
    assert!(whole, "every entry is projected, in order");
}
