// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A value written where it is going to live (docs/adr/0175).
//!
//! A machine generated with no deployment holds each collection at its bound
//! inside itself (docs/adr/0086, section 16.3), so it is as large as its
//! bounds. A debug build gives every local and every temporary of a function a
//! slot of its own, so a function that builds such a value from its fields holds
//! every field at once, and one that returns it holds it again in the slot it is
//! returned from: each move of a machine is a copy of the whole machine on the
//! stack.
//!
//! [`put`] writes one field of a value being built through the field's own
//! address, and [`assign`] one field of a value that stands, each in a call of
//! its own: what the field's maker returns is in that call's frame, which ends
//! before the next field's begins, so the most a construction holds on the stack
//! is its largest field. Both are out of line in a build with debug assertions,
//! the build that keeps a slot for each temporary; in an optimized build they
//! inline to the write they make.
//!
//! [`try_init`] and [`write_then`] hand a slot to the code that writes it and
//! take back what it wrote; [`by_value`] builds a value in a slot of its own
//! for a caller that wants it by value, and `try_boxed` in a heap slot, with
//! the `std` profile, where alone it exists.

use core::mem::MaybeUninit;

/// Write what `make` returns to `dst`, out of line, so that the value is held
/// in this call's frame and nowhere else before it reaches `dst`.
///
/// What `dst` held is overwritten without being dropped: `dst` is a field of a
/// value being built, which holds nothing yet.
///
/// # Safety
///
/// `dst` is valid for writes of a `T` and aligned for one: the address of a
/// field of a slot the caller is building a value in, taken with
/// [`core::ptr::addr_of_mut!`] so that no reference to memory not yet written is
/// formed.
#[cfg_attr(debug_assertions, inline(never))]
pub unsafe fn put<T>(dst: *mut T, make: impl FnOnce() -> T) {
    let value = make();
    // SAFETY: the caller's contract: `dst` is valid for writes of a `T` and
    // aligned for one.
    unsafe { dst.write(value) }
}

/// Write what `make` returns over `*dst`, out of line, for the reason [`put`]
/// is: a field written after the value that holds it stands (a restore writing
/// each saved variable, a parent seeding its child). What `*dst` held is dropped.
#[cfg_attr(debug_assertions, inline(never))]
pub fn assign<T>(dst: &mut T, make: impl FnOnce() -> T) {
    *dst = make();
}

/// [`assign`] for a maker that may refuse: `*dst` is written only when `make`
/// returns a value, and a refusal is handed back with `*dst` as it was.
#[cfg_attr(debug_assertions, inline(never))]
pub fn try_assign<T, E>(dst: &mut T, make: impl FnOnce() -> Result<T, E>) -> Result<(), E> {
    *dst = make()?;
    Ok(())
}

/// [`assign`] for a value made from the one it replaces: `make` reads `*dst`
/// as it stands, and what it returns is written over it.
#[cfg_attr(debug_assertions, inline(never))]
pub fn assign_with<T>(dst: &mut T, make: impl FnOnce(&T) -> T) {
    let value = make(dst);
    *dst = value;
}

/// Hand `slot` to `init`, which writes a value into it and returns a reference
/// to what it wrote; the slot's value, initialised, or what `init` refused.
///
/// A refusal leaves the slot to be treated as unwritten: what `init` wrote
/// before it refused, and did not drop itself, is never dropped.
///
/// # Panics
///
/// When the reference `init` returns is not to the value in `slot`: what it
/// wrote must be what the slot holds.
pub fn try_init<T, E>(
    slot: &mut MaybeUninit<T>,
    init: impl FnOnce(&mut MaybeUninit<T>) -> Result<&mut T, E>,
) -> Result<&mut T, E> {
    let at: *const T = slot.as_ptr();
    let written: *const T = init(slot)?;
    assert!(
        core::ptr::eq(at, written),
        "an initializer returns the value it wrote into the slot it was handed"
    );
    // SAFETY: `init` returned a reference to a `T` at the slot's own address,
    // and safe code forms a reference only to a written value, so the slot holds
    // one.
    let value = unsafe { slot.assume_init_mut() };
    Ok(value)
}

/// Write `slot` with `init` and then hand the value to `then`; when `then`
/// refuses, the value is dropped where it stands and the refusal is handed back,
/// the slot holding nothing. A refusal of `init` is handed back as
/// [`try_init`] hands it.
///
/// # Panics
///
/// As [`try_init`].
pub fn write_then<T, E>(
    slot: &mut MaybeUninit<T>,
    init: impl FnOnce(&mut MaybeUninit<T>) -> Result<&mut T, E>,
    then: impl FnOnce(&mut T) -> Result<(), E>,
) -> Result<&mut T, E> {
    let value = try_init(slot, init)?;
    match then(value) {
        Ok(()) => Ok(value),
        Err(refusal) => {
            // SAFETY: `value` is the slot's value, which `init` wrote and which
            // nothing else refers to; dropped here, the slot holds nothing, which
            // is what a refusal hands back.
            unsafe { core::ptr::drop_in_place(value) };
            Err(refusal)
        }
    }
}

/// The value `init` writes into a slot, handed back by value: the form for a
/// caller that keeps the value in a place of its own, at the cost of the move.
///
/// # Panics
///
/// As [`try_init`].
pub fn by_value<T>(init: impl FnOnce(&mut MaybeUninit<T>) -> &mut T) -> T {
    match try_by_value(|slot| Ok::<_, core::convert::Infallible>(init(slot))) {
        Ok(value) => value,
        Err(never) => match never {},
    }
}

/// [`by_value`] for an initializer that may refuse.
///
/// # Panics
///
/// As [`try_init`].
pub fn try_by_value<T, E>(
    init: impl FnOnce(&mut MaybeUninit<T>) -> Result<&mut T, E>,
) -> Result<T, E> {
    let mut slot = MaybeUninit::<T>::uninit();
    try_init(&mut slot, init)?;
    // SAFETY: `try_init` returned the slot's value, so `init` wrote it.
    let value = unsafe { slot.assume_init() };
    Ok(value)
}

/// The value `init` writes into a heap slot, boxed: no copy of it is made on
/// any stack. A refusal frees the slot and drops nothing.
///
/// # Panics
///
/// As [`try_init`].
#[cfg(feature = "std")]
pub fn try_boxed<T, E>(
    init: impl FnOnce(&mut MaybeUninit<T>) -> Result<&mut T, E>,
) -> Result<Box<T>, E> {
    let mut slot = uninit_box::<T>();
    try_init(slot.as_mut(), init)?;
    let written = Box::into_raw(slot).cast::<T>();
    // SAFETY: `written` is the allocation of a box of a `MaybeUninit<T>`, whose
    // layout is a `T`'s, and `try_init` returned its value, so it holds one.
    let boxed = unsafe { Box::from_raw(written) };
    Ok(boxed)
}

/// A box of a `T` not yet written, allocated where it is going to live.
/// `Box::new(MaybeUninit::uninit())` would hold the slot on the stack first in a
/// debug build, which is the copy this module exists to avoid; the toolchain
/// the crate supports has no `Box::new_uninit`.
///
/// No path of this function names a `MaybeUninit<T>` by value, the one for a
/// value of no size included: a debug build gives the frame a slot for every
/// value a path names, taken or not, so a `Box::new(MaybeUninit::uninit())`
/// on the path a machine never takes would still hold a machine on the stack.
#[cfg(feature = "std")]
fn uninit_box<T>() -> Box<MaybeUninit<T>> {
    let layout = std::alloc::Layout::new::<MaybeUninit<T>>();
    if layout.size() == 0 {
        let dangling = core::ptr::NonNull::<MaybeUninit<T>>::dangling();
        // SAFETY: a value of no size takes no allocation: its box holds an
        // aligned address that is not null, which a dangling pointer is, and
        // dropping the box frees nothing.
        return unsafe { Box::from_raw(dangling.as_ptr()) };
    }
    // SAFETY: the layout's size is not zero.
    let raw = unsafe { std::alloc::alloc(layout) };
    if raw.is_null() {
        std::alloc::handle_alloc_error(layout);
    }
    // SAFETY: `raw` was allocated by the global allocator with the layout of a
    // `MaybeUninit<T>`, which `Box` frees it with, and a `MaybeUninit<T>` is
    // valid unwritten, so it is a box of one.
    unsafe { Box::from_raw(raw.cast::<MaybeUninit<T>>()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A value whose drops are counted, so a test can say how many were made
    /// and let go.
    struct Counted<'c>(&'c core::cell::Cell<u32>);

    impl Drop for Counted<'_> {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }

    #[test]
    fn put_writes_the_value_its_maker_returns() {
        let mut slot = MaybeUninit::<(u32, u64)>::uninit();
        let at = slot.as_mut_ptr();
        // SAFETY: `at` is the slot's address, and each field is written once
        // through its own.
        unsafe {
            put(core::ptr::addr_of_mut!((*at).0), || 7);
            put(core::ptr::addr_of_mut!((*at).1), || 11);
        }
        // SAFETY: both fields were written above.
        let pair = unsafe { slot.assume_init() };
        assert_eq!(pair, (7, 11));
    }

    #[test]
    fn assign_drops_what_it_replaces() {
        let dropped = core::cell::Cell::new(0);
        let mut held = Counted(&dropped);
        assign(&mut held, || Counted(&dropped));
        assert_eq!(dropped.get(), 1, "the value written over was dropped once");
    }

    #[test]
    fn try_assign_leaves_the_value_when_the_maker_refuses() {
        let mut held = 3u32;
        assert_eq!(
            try_assign(&mut held, || Err::<u32, _>("refused")),
            Err("refused")
        );
        assert_eq!(held, 3);
        assert_eq!(try_assign(&mut held, || Ok::<_, ()>(5)), Ok(()));
        assert_eq!(held, 5);
    }

    #[test]
    fn assign_with_reads_the_value_it_replaces() {
        let mut held = 4u32;
        assign_with(&mut held, |old| old * 10);
        assert_eq!(held, 40);
    }

    #[test]
    fn by_value_returns_what_the_initializer_wrote() {
        assert_eq!(by_value(|slot| slot.write(9u8)), 9);
        assert_eq!(try_by_value(|slot| Ok::<_, ()>(slot.write(2u8))), Ok(2));
        assert_eq!(try_by_value::<u8, _>(|_| Err("refused")), Err("refused"));
    }

    #[cfg(feature = "std")]
    #[test]
    #[should_panic(expected = "returns the value it wrote into the slot it was handed")]
    fn an_initializer_that_returns_another_value_is_refused() {
        let other: &'static mut u8 = Box::leak(Box::new(1u8));
        let _ = by_value(|_| other);
    }

    #[test]
    fn write_then_drops_the_value_then_refuses() {
        let dropped = core::cell::Cell::new(0);
        let mut slot = MaybeUninit::uninit();
        let refused = write_then(
            &mut slot,
            |slot| Ok(slot.write(Counted(&dropped))),
            |_| Err("refused"),
        );
        assert!(refused.is_err());
        assert_eq!(
            dropped.get(),
            1,
            "the value written was dropped when `then` refused"
        );
        let kept = write_then(
            &mut slot,
            |slot| Ok(slot.write(Counted(&dropped))),
            |_| Ok::<_, ()>(()),
        );
        assert!(kept.is_ok());
        assert_eq!(
            dropped.get(),
            1,
            "a value `then` kept is the slot's, not dropped"
        );
        // SAFETY: the last `write_then` returned the slot's value.
        unsafe { slot.assume_init_drop() };
        assert_eq!(dropped.get(), 2);
    }

    #[cfg(feature = "std")]
    #[test]
    fn try_boxed_builds_in_the_box_and_frees_it_on_a_refusal() {
        let boxed = try_boxed(|slot| Ok::<_, ()>(slot.write([3u64; 64]))).expect("written");
        assert_eq!(*boxed, [3u64; 64]);
        let dropped = core::cell::Cell::new(0);
        let refused: Result<Box<Counted<'_>>, &str> = try_boxed(|slot| {
            let _ = slot.write(Counted(&dropped));
            Err("refused")
        });
        assert!(refused.is_err());
        assert_eq!(
            dropped.get(),
            0,
            "a refusal drops nothing the initializer wrote"
        );
        let _zero_sized: Box<()> = try_boxed(|slot| Ok::<_, ()>(slot.write(()))).expect("written");
    }
}
