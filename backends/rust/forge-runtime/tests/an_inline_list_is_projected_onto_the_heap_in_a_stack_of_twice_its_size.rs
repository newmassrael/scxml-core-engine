// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A decoded list held in the value is projected into a list on the heap with
//! one copy of what holds it on the stack, the one its call is handed, by each
//! call a generated `try_into_owned_in` makes: `try_collect_bounded` for a
//! list held to its bound, `try_collect_optional` for one a gate decides,
//! `try_collect_held` for a chain and a chain with a named entry, and
//! `try_collect_aligned` for two lists of one count; `try_project_list` is the
//! same projection of a bare list. Each takes the entries out of the list where
//! it stands, one at a time, through a borrow of what holds it. A walk by value
//! of the list carries the whole of its slots instead, and reading the list out
//! of what holds it first (`into_option`, `into_inner`, `into_parts`) is one
//! more copy of it; a debug build holds each such move in a frame of its own.
//!
//! The value is built in a place of its own on the heap, so the thread's stack
//! holds no copy of it but the one handed to the call: a list where it lives
//! (`BoundedList::write_empty`), and a value of a holder no such write reaches
//! on a thread of a stack large enough to build it by value, and handed over
//! in its box. The projecting thread's stack is twice the value's size: room
//! for that copy and for the frames that move one entry at a time, and not for
//! a second copy beside it. The judgement is a debug build's: an optimised
//! build may fold the copies into one. A thread that overflows its stack ends
//! the process, so this is a binary of its own.

use sce_forge_runtime::codec::{
    try_collect_aligned, try_collect_bounded, try_collect_held, try_collect_optional, Aligned,
    Bounded, CodecError, Key, Maybe, Placed,
};
use sce_forge_runtime::portable::{BoundedList, Heap, Inline};
use sce_forge_runtime::storage::{try_project_list, SceList};

/// The bytes of one entry.
const ENTRY: usize = 4096;
/// The entries of the list.
const COUNT: usize = 64;

/// One entry: its bytes, each the entry's place in the list.
struct Block([u8; ENTRY]);

impl Block {
    /// The entry at `at`.
    fn at(at: usize) -> Self {
        Self([u8::try_from(at).expect("fewer entries than a byte counts"); ENTRY])
    }
}

/// The entry a list held to its bound is refilled from (`Bounded::refill`).
impl Default for Block {
    fn default() -> Self {
        Self([0; ENTRY])
    }
}

type Decoded = BoundedList<Block, COUNT, Inline>;
type Owned = BoundedList<Block, COUNT, Heap>;

/// A decoded list held to its bound.
type Held = Bounded<Decoded, COUNT>;

/// Run `project` on a thread whose stack is twice the size of `V`, the value
/// it projects.
fn on_a_stack_of_twice<V, R: Send + 'static>(project: impl FnOnce() -> R + Send + 'static) -> R {
    std::thread::Builder::new()
        .stack_size(2 * core::mem::size_of::<V>())
        .spawn(project)
        .expect("a thread of the stack asked for")
        .join()
        .expect("the projection returns")
}

/// Run `project` on a thread whose stack is twice the decoded list's size.
fn on_a_stack_of_twice_the_list(project: impl FnOnce() -> Owned + Send + 'static) -> Owned {
    on_a_stack_of_twice::<Decoded, Owned>(project)
}

/// `build` run on a thread whose stack holds the value it builds by value
/// several times over, and the box it puts the value in: a holder whose layout
/// no write in place reaches is built where it is made, and only its box
/// reaches the thread that projects it.
fn built_on_a_large_stack<V: Send + 'static>(
    build: impl FnOnce() -> Box<V> + Send + 'static,
) -> Box<V> {
    std::thread::Builder::new()
        .stack_size(16 * core::mem::size_of::<V>())
        .spawn(build)
        .expect("a thread of the stack asked for")
        .join()
        .expect("the value is built")
}

/// Whether `owned` holds every entry, in order.
fn whole(owned: &Owned) -> bool {
    owned.len() == COUNT
        && owned
            .iter()
            .zip(0u8..)
            .all(|(entry, at)| entry.0.iter().all(|&byte| byte == at))
}

/// The decoded list of `COUNT` entries, built where it lives on the heap: a
/// list built by value is copied through the stack of the thread that builds
/// it.
fn decoded() -> Box<Decoded> {
    let mut place = Box::<Decoded>::new_uninit();
    // SAFETY: the box's own place, valid and aligned for the list; the empty
    // list written there is the list the box then holds.
    let mut list = unsafe {
        Decoded::write_empty(place.as_mut_ptr());
        place.assume_init()
    };
    for at in 0..COUNT {
        assert!(list.push(Block::at(at)).is_ok(), "the entries fit the list");
    }
    list
}

/// Fill `list` with the `COUNT` entries, as a decode's fill does.
fn fill(list: &mut Decoded) -> Result<(), CodecError> {
    for at in 0..COUNT {
        SceList::try_push(list, Block::at(at))?;
    }
    Ok(())
}

/// The empty list held to its bound, built by value: what a box of a holder
/// built on a large stack holds before its fill.
fn empty_held() -> Held {
    Bounded::new(Decoded::new()).expect("an empty list is inside the bounds")
}

/// The decoded list of `COUNT` entries held to its bound, built where it lives
/// on the heap and filled there (`Bounded::refill`), as a decode fills it.
fn decoded_bounded() -> Box<Bounded<Decoded, COUNT>> {
    let mut place = Box::<Bounded<Decoded, COUNT>>::new_uninit();
    // SAFETY: `Bounded` is `#[repr(transparent)]` over its list, so the box's
    // place is the list's, valid and aligned for it. The empty list written
    // there holds no entry, which the bounds `0..=COUNT` admit, so it is the
    // bounded list the box then holds.
    let mut held = unsafe {
        Decoded::write_empty(place.as_mut_ptr().cast::<Decoded>());
        place.assume_init()
    };
    held.refill::<Block>(fill)
        .expect("the entries fit the bounds");
    held
}

/// A decoded list a gate decides, held, with `COUNT` entries: the place
/// built on a large stack, and the list filled where the place holds it, as a
/// decode fills it.
fn decoded_optional() -> Box<Maybe<Held>> {
    let mut maybe = built_on_a_large_stack(|| Box::new(Maybe::some(empty_held())));
    maybe
        .as_option_mut()
        .expect("the place holds a list")
        .refill::<Block>(fill)
        .expect("the entries fit the bounds");
    maybe
}

/// Two decoded lists of one count, `COUNT` entries each: the pair built on a
/// large stack, and each list filled where the pair holds it, as a decode
/// fills them.
fn decoded_aligned() -> Box<Aligned<Held, Held>> {
    let mut pair = built_on_a_large_stack(|| {
        Box::new(Aligned::new(empty_held(), empty_held()).expect("two empty lists of one count"))
    });
    pair.refill_first(fill).expect("the entries fit the bounds");
    pair.refill_second(fill)
        .expect("the entries fit the bounds");
    pair
}

/// The kind no entry of the list is of: what a chain with a named entry names,
/// its named entry held apart from the list.
struct Named;

impl Key<Block> for Named {
    fn matches(_: &Block) -> bool {
        false
    }
}

/// A chain of at most one more entry than the list holds, its named entry
/// placed after the others.
type Chained = Placed<Decoded, Named, { COUNT + 1 }>;

/// A decoded chain with a named entry, its others the `COUNT` entries: built
/// on a large stack, since nothing writes one where it lives.
fn decoded_placed() -> Box<Chained> {
    built_on_a_large_stack(|| {
        Box::new(
            Placed::from_list(*decoded(), COUNT).expect("no entry of the kind before the place"),
        )
    })
}

#[test]
fn a_list_a_chain_refines_is_projected_onto_the_heap_in_a_stack_of_twice_its_size() {
    let owned = on_a_stack_of_twice_the_list(|| {
        let list = decoded();
        let owned: Result<Owned, CodecError> = try_project_list(*list, Ok);
        owned.expect("the heap list holds the bound")
    });
    assert!(whole(&owned), "every entry is projected, in order");
}

#[test]
fn a_list_held_to_its_bound_is_projected_onto_the_heap_in_a_stack_of_twice_its_size() {
    let owned = on_a_stack_of_twice_the_list(|| {
        let held = decoded_bounded();
        let owned: Result<Bounded<Owned, COUNT>, CodecError> = try_collect_bounded(*held, Ok);
        owned.expect("the heap list holds the bound").into_inner()
    });
    assert!(whole(&owned), "every entry is projected, in order");
}

#[test]
fn a_list_a_gate_decides_is_projected_onto_the_heap_in_a_stack_of_twice_its_place() {
    let held = decoded_optional();
    let owned = on_a_stack_of_twice::<Maybe<Held>, Owned>(move || {
        let owned: Result<Maybe<Bounded<Owned, COUNT>>, CodecError> =
            try_collect_optional(*held, Ok);
        owned
            .expect("the heap list holds the bound")
            .into_option()
            .expect("held as the place held it")
            .into_inner()
    });
    assert!(whole(&owned), "every entry is projected, in order");
}

#[test]
fn two_lists_of_one_count_are_projected_onto_the_heap_in_a_stack_of_twice_their_pair() {
    let pair = decoded_aligned();
    let (first, second) = on_a_stack_of_twice::<Aligned<Held, Held>, (Owned, Owned)>(move || {
        let owned: Result<Aligned<Bounded<Owned, COUNT>, Bounded<Owned, COUNT>>, CodecError> =
            try_collect_aligned(*pair, Ok, Ok);
        let (first, second) = owned.expect("the heap lists hold the bound").into_parts();
        (first.into_inner(), second.into_inner())
    });
    assert!(
        whole(&first),
        "every entry of the first list is projected, in order"
    );
    assert!(
        whole(&second),
        "every entry of the second list is projected, in order"
    );
}

#[test]
fn a_chain_with_a_named_entry_is_projected_onto_the_heap_in_a_stack_of_twice_its_size() {
    let chain = decoded_placed();
    let owned = on_a_stack_of_twice::<Chained, Owned>(move || {
        let owned: Result<Placed<Owned, Named, { COUNT + 1 }>, CodecError> =
            try_collect_held(*chain, Ok);
        let (rest, place) = owned.expect("the heap list holds the bound").into_parts();
        assert_eq!(place, COUNT, "the named entry keeps its place");
        rest
    });
    assert!(whole(&owned), "every entry is projected, in order");
}
