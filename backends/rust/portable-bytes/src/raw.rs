// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The stated layouts of the storages of a list, a byte string and a text, and
//! the operations that write them, one function per storage and generic over
//! nothing but the element's `Layout` (docs/adr/0180, D2).
//!
//! A [`crate::BoundedList`] is `#[repr(transparent)]` over its storage, and a
//! [`crate::SceString`] over the byte string of its UTF-8 bytes, so the layout
//! of a storage is the layout of the collection that holds it:
//!
//! - [`crate::Inline`]: `#[repr(C)]`, the count of elements held, a `usize`,
//!   then the `N` slots of the elements, the first at the first offset past the
//!   count that is a multiple of the element's alignment ([`inline_layout`]);
//! - `Heap`: `#[repr(C)]`, the pointer to the slots, the count of
//!   elements held and the count of slots, three words ([`HEAP_LAYOUT`]). The
//!   slots are one allocation of the global allocator, the element's size times
//!   the count of slots at the element's alignment, as a `Vec` allocates them;
//!   there is none while the count of slots is zero or the element has no size,
//!   and an element of no size counts `usize::MAX` slots, as a `Vec` does.
//!
//! A reader that knows an element only by its `Layout` (the codec runtime's
//! one decoder, docs/adr/0180 D3) writes a collection through these functions
//! alone, and the typed collections of this crate write theirs through the same
//! ones, so what a collection keeps true (no more elements than its bound, every
//! slot below the count initialised, the allocation's layout) is kept by one
//! piece of code wherever a collection is written. Dropping the elements is the
//! caller's: these functions know no element's type, so the clear of a storage
//! ([`inline_forget`], and `heap_forget` where the crate has an allocator)
//! only stops counting elements its caller has dropped or that own nothing.

use core::alloc::Layout;
use core::ptr::NonNull;

use crate::CapacityExceeded;

/// The size of the count at the head of a storage.
const WORD: usize = core::mem::size_of::<usize>();

/// The layout of a byte, the element of a byte string and of a text.
const BYTE: Layout = Layout::new::<u8>();

/// `offset` rounded up to a multiple of `align`, a power of two; `None` past
/// `usize::MAX`.
const fn round_up(offset: usize, align: usize) -> Option<usize> {
    let mask = align - 1;
    match offset.checked_add(mask) {
        Some(end) => Some(end & !mask),
        None => None,
    }
}

/// The offset, from the start of an inline storage, of its first slot, the
/// elements being aligned to `align`, a power of two: the first multiple of
/// `align` at or past the count.
pub const fn inline_slots_at(align: usize) -> usize {
    match round_up(WORD, align) {
        Some(at) => at,
        // No alignment a type can have is that large.
        None => usize::MAX,
    }
}

/// The layout of an inline storage of `capacity` slots of elements of
/// `element`'s layout, as `#[repr(C)]` lays out the count and the slots;
/// `None` where it is larger than a type can be.
pub const fn inline_layout(element: Layout, capacity: usize) -> Option<Layout> {
    let align = if element.align() > core::mem::align_of::<usize>() {
        element.align()
    } else {
        core::mem::align_of::<usize>()
    };
    let slots = match element.size().checked_mul(capacity) {
        Some(slots) => slots,
        None => return None,
    };
    let end = match inline_slots_at(element.align()).checked_add(slots) {
        Some(end) => end,
        None => return None,
    };
    let size = match round_up(end, align) {
        Some(size) => size,
        None => return None,
    };
    match Layout::from_size_align(size, align) {
        Ok(layout) => Some(layout),
        Err(_) => None,
    }
}

/// The layout of a heap storage: the pointer to its slots, the count held and
/// the count of slots, each a word.
pub const HEAP_LAYOUT: Layout = Layout::new::<[usize; 3]>();

/// The count of an inline storage.
fn inline_count(list: NonNull<u8>) -> *mut usize {
    list.cast::<usize>().as_ptr()
}

/// The slot `index` past `first`, of elements of `element`'s layout.
///
/// # Safety
///
/// The slot is inside the storage `first` is the first slot of.
unsafe fn slot_at(first: NonNull<u8>, element: Layout, index: usize) -> NonNull<u8> {
    // SAFETY: the caller's contract puts the slot inside one allocation, whose
    // address is not null.
    unsafe { NonNull::new_unchecked(first.as_ptr().add(element.size() * index)) }
}

/// Write the empty inline storage at `list`, whatever was there: no element.
///
/// # Safety
///
/// `list` addresses memory an inline storage occupies, writable and aligned to
/// a `usize`, holding nothing that needs a drop.
pub unsafe fn inline_init(list: NonNull<u8>) {
    // SAFETY: the caller's contract.
    unsafe { inline_count(list).write(0) }
}

/// How many elements the inline storage at `list` holds.
///
/// # Safety
///
/// `list` addresses an initialised inline storage.
pub unsafe fn inline_len(list: NonNull<u8>) -> usize {
    // SAFETY: the caller's contract.
    unsafe { inline_count(list).read() }
}

/// The first slot of the inline storage at `list`, of elements of
/// `element`'s layout: where its elements are, `inline_len` of them.
///
/// # Safety
///
/// `list` addresses an inline storage of elements of `element`'s layout.
pub unsafe fn inline_slots(list: NonNull<u8>, element: Layout) -> NonNull<u8> {
    // SAFETY: the caller's contract: the slots follow the count in the storage.
    unsafe { NonNull::new_unchecked(list.as_ptr().add(inline_slots_at(element.align()))) }
}

/// The slot past the elements the inline storage at `list` holds, where one of
/// its `capacity` slots is left: what the next element is written into before
/// [`inline_commit`] counts it. `None` where the storage holds `capacity`.
///
/// # Safety
///
/// `list` addresses an initialised inline storage of `capacity` slots of
/// elements of `element`'s layout.
pub unsafe fn inline_spare(
    list: NonNull<u8>,
    element: Layout,
    capacity: usize,
) -> Option<NonNull<u8>> {
    // SAFETY: the caller's contract; the slot is below `capacity`.
    unsafe {
        let len = inline_len(list);
        if len >= capacity {
            return None;
        }
        Some(slot_at(inline_slots(list, element), element, len))
    }
}

/// Count the slot [`inline_spare`] answered, once a valid element is written
/// into it.
///
/// # Safety
///
/// `list` addresses an initialised inline storage whose slot past its elements
/// holds a valid element, which the storage owns from here on.
pub unsafe fn inline_commit(list: NonNull<u8>) {
    // SAFETY: the caller's contract; the count is below the slots' count, so
    // it does not overflow.
    unsafe {
        let len = inline_count(list);
        len.write(len.read() + 1);
    }
}

/// The element at `index` of the inline storage at `list`, where it holds
/// one.
///
/// # Safety
///
/// `list` addresses an initialised inline storage of elements of
/// `element`'s layout.
pub unsafe fn inline_entry(
    list: NonNull<u8>,
    element: Layout,
    index: usize,
) -> Option<NonNull<u8>> {
    // SAFETY: the caller's contract; the slot is below the count.
    unsafe {
        if index >= inline_len(list) {
            return None;
        }
        Some(slot_at(inline_slots(list, element), element, index))
    }
}

/// Hold no element, the slots kept: the clear of an inline storage.
///
/// # Safety
///
/// `list` addresses an initialised inline storage whose elements the caller
/// has dropped, or whose elements own nothing.
pub unsafe fn inline_forget(list: NonNull<u8>) {
    // SAFETY: the caller's contract.
    unsafe { inline_count(list).write(0) }
}

/// Append `bytes` to the inline byte string at `list`, of `capacity` bytes:
/// refused whole where it would pass them, the string then as it was.
///
/// # Safety
///
/// `list` addresses an initialised inline storage of `capacity` bytes, which
/// `bytes` does not overlap.
pub unsafe fn inline_append_bytes(
    list: NonNull<u8>,
    bytes: &[u8],
    capacity: usize,
) -> Result<(), CapacityExceeded> {
    // SAFETY: the caller's contract; the bytes land below `capacity`.
    unsafe {
        let len = inline_len(list);
        let total = match len.checked_add(bytes.len()) {
            Some(total) if total <= capacity => total,
            _ => return Err(CapacityExceeded),
        };
        let end = slot_at(inline_slots(list, BYTE), BYTE, len);
        core::ptr::copy_nonoverlapping(bytes.as_ptr(), end.as_ptr(), bytes.len());
        inline_count(list).write(total);
    }
    Ok(())
}

#[cfg(feature = "alloc")]
pub use heap::{
    heap_append_bytes, heap_capacity, heap_commit, heap_entry, heap_forget, heap_grow, heap_init,
    heap_len, heap_release, heap_reserve, heap_slots, heap_spare,
};

#[cfg(feature = "alloc")]
mod heap {
    use core::alloc::Layout;
    use core::ptr::NonNull;

    use super::{slot_at, BYTE};
    use crate::CapacityExceeded;

    /// The three words of a heap storage: the pointer, the count held, the
    /// count of slots.
    fn words(list: NonNull<u8>) -> *mut usize {
        list.cast::<usize>().as_ptr()
    }

    /// The pointer word of a heap storage.
    fn pointer(list: NonNull<u8>) -> *mut *mut u8 {
        list.cast::<*mut u8>().as_ptr()
    }

    /// The layout of an allocation of `slots` slots of `element`, as a `Vec`
    /// allocates them; `None` where it is larger than an allocation can be.
    fn slots_layout(element: Layout, slots: usize) -> Option<Layout> {
        let size = element.size().checked_mul(slots)?;
        Layout::from_size_align(size, element.align()).ok()
    }

    /// Write the empty heap storage at `list`, whatever was there: no element
    /// and no allocation, its pointer the dangling one of the element's
    /// alignment.
    ///
    /// # Safety
    ///
    /// `list` addresses memory a heap storage occupies, writable and aligned to
    /// a `usize`, holding nothing that needs a drop or a release.
    pub unsafe fn heap_init(list: NonNull<u8>, element: Layout) {
        // A pointer of no provenance at the element's alignment, as
        // `NonNull::dangling` makes for a typed one: never read through.
        let dangling = core::ptr::null_mut::<u8>().wrapping_add(element.align());
        let slots = if element.size() == 0 { usize::MAX } else { 0 };
        // SAFETY: the caller's contract.
        unsafe {
            pointer(list).write(dangling);
            words(list).add(1).write(0);
            words(list).add(2).write(slots);
        }
    }

    /// How many elements the heap storage at `list` holds.
    ///
    /// # Safety
    ///
    /// `list` addresses an initialised heap storage.
    pub unsafe fn heap_len(list: NonNull<u8>) -> usize {
        // SAFETY: the caller's contract.
        unsafe { words(list).add(1).read() }
    }

    /// How many slots the heap storage at `list` has allocated.
    ///
    /// # Safety
    ///
    /// `list` addresses an initialised heap storage.
    pub unsafe fn heap_capacity(list: NonNull<u8>) -> usize {
        // SAFETY: the caller's contract.
        unsafe { words(list).add(2).read() }
    }

    /// The first slot of the heap storage at `list`: where its elements are,
    /// `heap_len` of them.
    ///
    /// # Safety
    ///
    /// `list` addresses an initialised heap storage.
    pub unsafe fn heap_slots(list: NonNull<u8>) -> NonNull<u8> {
        // SAFETY: the caller's contract; the pointer of a storage is never null.
        unsafe { NonNull::new_unchecked(pointer(list).read()) }
    }

    /// Allocate the heap storage at `list` `target` slots, where it has fewer;
    /// refused where that many are more than an allocation can be. An
    /// allocator that fails is `handle_alloc_error`, which does not return.
    ///
    /// # Safety
    ///
    /// `list` addresses an initialised heap storage of elements of `element`'s
    /// layout, holding at most `target` elements.
    unsafe fn resize(
        list: NonNull<u8>,
        element: Layout,
        target: usize,
    ) -> Result<(), CapacityExceeded> {
        // SAFETY: the caller's contract; the old allocation is the one this
        // module made, or the one a `Vec` made, of the same layout.
        unsafe {
            let slots = heap_capacity(list);
            if element.size() == 0 || target <= slots {
                return Ok(());
            }
            let wanted = slots_layout(element, target).ok_or(CapacityExceeded)?;
            let grown = if slots == 0 {
                alloc::alloc::alloc(wanted)
            } else {
                let held =
                    Layout::from_size_align_unchecked(element.size() * slots, element.align());
                alloc::alloc::realloc(pointer(list).read(), held, wanted.size())
            };
            if grown.is_null() {
                alloc::alloc::handle_alloc_error(wanted);
            }
            pointer(list).write(grown);
            words(list).add(2).write(target);
        }
        Ok(())
    }

    /// Make room in the heap storage at `list` for `additional` more elements
    /// before an append its bound has admitted, grown to twice the slots it has
    /// where that is more, and never past `bound` slots. Refused where the slots
    /// would be more than an allocation can be.
    ///
    /// # Safety
    ///
    /// `list` addresses an initialised heap storage of elements of `element`'s
    /// layout, holding at most `bound` elements.
    pub unsafe fn heap_grow(
        list: NonNull<u8>,
        element: Layout,
        additional: usize,
        bound: usize,
    ) -> Result<(), CapacityExceeded> {
        // SAFETY: the caller's contract; the target is at least the count held.
        unsafe {
            let needed = heap_len(list).saturating_add(additional).min(bound);
            let slots = heap_capacity(list);
            if needed <= slots {
                return Ok(());
            }
            resize(
                list,
                element,
                slots.saturating_mul(2).max(needed).min(bound),
            )
        }
    }

    /// Make room in the heap storage at `list` for `additional` more elements,
    /// never past `bound`, exactly: what a reservation for a known count makes.
    ///
    /// # Safety
    ///
    /// As [`heap_grow`].
    pub unsafe fn heap_reserve(
        list: NonNull<u8>,
        element: Layout,
        additional: usize,
        bound: usize,
    ) -> Result<(), CapacityExceeded> {
        // SAFETY: the caller's contract; the target is at least the count held.
        unsafe {
            let len = heap_len(list);
            let room = bound.saturating_sub(len);
            resize(list, element, len.saturating_add(additional.min(room)))
        }
    }

    /// The slot past the elements the heap storage at `list` holds, the storage
    /// grown for it, where it holds fewer than `bound`: what the next element is
    /// written into before [`heap_commit`] counts it. `None` where it holds
    /// `bound`, or where one more slot is more than an allocation can be.
    ///
    /// # Safety
    ///
    /// `list` addresses an initialised heap storage of elements of `element`'s
    /// layout.
    pub unsafe fn heap_spare(
        list: NonNull<u8>,
        element: Layout,
        bound: usize,
    ) -> Option<NonNull<u8>> {
        // SAFETY: the caller's contract; the storage has a slot past its
        // elements once it has grown for one.
        unsafe {
            let len = heap_len(list);
            if len >= bound || heap_grow(list, element, 1, bound).is_err() {
                return None;
            }
            Some(slot_at(heap_slots(list), element, len))
        }
    }

    /// Count the slot [`heap_spare`] answered, once a valid element is written
    /// into it.
    ///
    /// # Safety
    ///
    /// `list` addresses an initialised heap storage whose slot past its
    /// elements holds a valid element, which the storage owns from here on.
    pub unsafe fn heap_commit(list: NonNull<u8>) {
        // SAFETY: the caller's contract; the count is below the slots' count.
        unsafe {
            let len = words(list).add(1);
            len.write(len.read() + 1);
        }
    }

    /// The element at `index` of the heap storage at `list`, where it holds
    /// one.
    ///
    /// # Safety
    ///
    /// `list` addresses an initialised heap storage of elements of
    /// `element`'s layout.
    pub unsafe fn heap_entry(
        list: NonNull<u8>,
        element: Layout,
        index: usize,
    ) -> Option<NonNull<u8>> {
        // SAFETY: the caller's contract; the slot is below the count.
        unsafe {
            if index >= heap_len(list) {
                return None;
            }
            Some(slot_at(heap_slots(list), element, index))
        }
    }

    /// Hold no element, the allocation kept: the clear of a heap storage.
    ///
    /// # Safety
    ///
    /// `list` addresses an initialised heap storage whose elements the caller
    /// has dropped, or whose elements own nothing.
    pub unsafe fn heap_forget(list: NonNull<u8>) {
        // SAFETY: the caller's contract.
        unsafe { words(list).add(1).write(0) }
    }

    /// Give the allocation of the heap storage at `list` back to the global
    /// allocator, the storage left empty: the last step of its drop.
    ///
    /// # Safety
    ///
    /// `list` addresses an initialised heap storage of elements of
    /// `element`'s layout whose elements the caller has dropped, or whose
    /// elements own nothing.
    pub unsafe fn heap_release(list: NonNull<u8>, element: Layout) {
        // SAFETY: the caller's contract; the allocation is of the layout
        // `resize` (or a `Vec`) made it with.
        unsafe {
            let slots = heap_capacity(list);
            if element.size() != 0 && slots != 0 {
                let held =
                    Layout::from_size_align_unchecked(element.size() * slots, element.align());
                alloc::alloc::dealloc(pointer(list).read(), held);
            }
            heap_init(list, element);
        }
    }

    /// Append `bytes` to the heap byte string at `list`, of at most `bound`
    /// bytes: refused whole where it would pass them, or where they are more
    /// than an allocation can be, the string then as it was.
    ///
    /// # Safety
    ///
    /// `list` addresses an initialised heap storage of bytes, which `bytes`
    /// does not overlap.
    pub unsafe fn heap_append_bytes(
        list: NonNull<u8>,
        bytes: &[u8],
        bound: usize,
    ) -> Result<(), CapacityExceeded> {
        // SAFETY: the caller's contract; the storage has grown for the bytes.
        unsafe {
            let len = heap_len(list);
            let total = match len.checked_add(bytes.len()) {
                Some(total) if total <= bound => total,
                _ => return Err(CapacityExceeded),
            };
            heap_grow(list, BYTE, bytes.len(), bound)?;
            let end = slot_at(heap_slots(list), BYTE, len);
            core::ptr::copy_nonoverlapping(bytes.as_ptr(), end.as_ptr(), bytes.len());
            words(list).add(1).write(total);
        }
        Ok(())
    }
}
