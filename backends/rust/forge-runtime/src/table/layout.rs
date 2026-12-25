// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The places a codec's table writes, each of a layout this runtime states
//! (docs/adr/0180, D2), and the trait a type that has a table implements.
//!
//! - [`Maybe`]: a field that may be absent, its presence flag first and its
//!   value initialised exactly where the flag is set. `core`'s `Option<T>` has
//!   a layout the compiler chooses, so no table could state where its presence
//!   lies; a `#[repr(u8)]` enum has the layout RFC 2195 states, which a
//!   `Maybe` is.
//! - [`FrameSlice`], [`FrameBytes`] and [`FrameText`]: a run lent by the
//!   frame a view is read from, or by the sender that fills a codec's parts, as
//!   a pointer and a count with the lifetime of what they borrow, since a Rust
//!   slice's layout is not stable; [`FrameRun`]: a byte string a sender lends
//!   as several such slices, laid out or handed by a [`RunWalk`] it walks.
//! - [`TableType`]: a type and its table, and [`TableLayout`]: a type a frame
//!   of a lifetime is read into through it, both implemented by generated code
//!   alone.

use core::fmt;
use core::marker::PhantomData;
use core::ptr::NonNull;

#[cfg(feature = "alloc")]
use sce_portable_bytes::Heap;
use sce_portable_bytes::{BoundedList, Inline, SceString};

use super::rows::{CodecTable, Held, Scalar, StringHeld};
use crate::bounded::Bounded;
use crate::storage::{HoldsBytes, HoldsList, HoldsStr};

/// A field that may be absent: its flag first and its value initialised
/// exactly where the flag is set (docs/adr/0180, D2). The has-bit and value of
/// a table-driven runtime, read and written as an `Option` through
/// [`Self::as_option`], [`Self::into_option`], [`Self::set`] and
/// [`Self::take`], and dropped, cloned, compared and formatted as one.
///
/// It is `#[repr(transparent)]` over a `#[repr(u8)]` enum, whose layout the
/// language states (RFC 2195): a union of `#[repr(C)]` structs, each its tag
/// byte first, so the flag is the tag, `0` absent and `1` present, and the
/// value lies where a `#[repr(C)]` struct of a byte and the value holds it
/// ([`Self::VALUE_OFFSET`]). A walk writes the flag as a `bool` and the
/// value at that offset. Being an enum, it drops its value where it is present
/// and only there, with no `Drop` of its own: a `Maybe` of a value that owns
/// nothing owns nothing either (`core::mem::needs_drop` is false), so a view
/// that holds one is dropped as the borrows it holds are, and its frame may
/// end first.
#[repr(transparent)]
pub struct Maybe<T>(Flagged<T>);

/// The representation of a [`Maybe`]: its tag is the flag.
#[repr(u8)]
enum Flagged<T> {
    Absent = 0,
    Present(T) = PRESENT,
}

/// The flag of a [`Maybe`] that holds a value.
const PRESENT: u8 = 1;

/// The present arm of [`Flagged`] as RFC 2195 lays it out, a `#[repr(C)]`
/// struct of the tag and the value: what states [`Maybe::VALUE_OFFSET`].
/// Never made; only its layout is read.
#[allow(dead_code, reason = "only its layout is read, by offset_of!")]
#[repr(C)]
struct PresentLayout<T> {
    flag: u8,
    value: T,
}

impl<T> Maybe<T> {
    /// The offset of the value from the flag: what a table's gated row states
    /// as its `value_at`.
    pub const VALUE_OFFSET: usize = core::mem::offset_of!(PresentLayout<T>, value);

    /// No value.
    #[inline]
    pub const fn none() -> Self {
        Self(Flagged::Absent)
    }

    /// `value`.
    #[inline]
    pub const fn some(value: T) -> Self {
        Self(Flagged::Present(value))
    }

    /// Whether it holds a value.
    #[inline]
    pub const fn is_some(&self) -> bool {
        matches!(self.0, Flagged::Present(_))
    }

    /// Whether it holds none.
    #[inline]
    pub const fn is_none(&self) -> bool {
        !self.is_some()
    }

    /// The value, read as an `Option`.
    #[inline]
    pub fn as_option(&self) -> Option<&T> {
        match &self.0 {
            Flagged::Present(value) => Some(value),
            Flagged::Absent => None,
        }
    }

    /// The value, written as an `Option`.
    #[inline]
    pub fn as_option_mut(&mut self) -> Option<&mut T> {
        match &mut self.0 {
            Flagged::Present(value) => Some(value),
            Flagged::Absent => None,
        }
    }

    /// The value, taken as an `Option`.
    #[inline]
    pub fn into_option(self) -> Option<T> {
        match self.0 {
            Flagged::Present(value) => Some(value),
            Flagged::Absent => None,
        }
    }

    /// Hold `value`, the value held before dropped where it is held.
    ///
    /// Every write of a `Maybe` writes into its own place and drops a value
    /// where it lies, as `Option`'s does once inlined, and is inlined as
    /// `Option`'s is: a generated read fills a gated list through it, and a
    /// frame that held the value on its way in or out would hold a whole list
    /// (`scripts/codec_frame_probe.sh`). An assignment drops the value it
    /// replaces where it lies, and leaves the new one there though that drop
    /// unwinds, so nothing is dropped twice.
    ///
    /// A value that needs no drop is written where it lies and its flag after
    /// it, as a table's walk writes them (docs/adr/0180, D2, amendment of
    /// 2026-12-26). An assignment moves the whole arm of the enum, its flag and
    /// its padding too: the walk that keeps a chain's entry made that arm in
    /// its own frame and copied it from there, a second copy of the entry and
    /// a frame larger by one.
    #[inline]
    pub fn set(&mut self, value: T) {
        if core::mem::needs_drop::<T>() {
            self.0 = Flagged::Present(value);
        } else {
            let place = core::ptr::from_mut(self).cast::<u8>();
            // SAFETY: `self` is a place of this type, lent alone, whose layout
            // is that of a `#[repr(C)]` struct of the flag and the value
            // (RFC 2195), so the value lies at `VALUE_OFFSET`, aligned and
            // within it. Nothing reads the place between the two writes, and
            // after them its flag says the arm whose value is written. What
            // the place held needs no drop, so none is owed.
            unsafe {
                place.add(Self::VALUE_OFFSET).cast::<T>().write(value);
                place.write(PRESENT);
            }
        }
    }

    /// Hold `value`, the value held before dropped, and lend it, as
    /// `Option::insert` does: what a read builds a gated field in place
    /// through.
    #[inline]
    pub fn insert(&mut self, value: T) -> &mut T {
        self.set(value);
        self.present_mut()
    }

    /// The value held, or `make()` held where none is, lent, as
    /// `Option::get_or_insert_with` does: `make()` is written into the
    /// place, as [`Self::set`] writes.
    #[inline]
    pub fn get_or_insert_with(&mut self, make: impl FnOnce() -> T) -> &mut T {
        if self.is_none() {
            self.set(make());
        }
        self.present_mut()
    }

    /// The value, taken, none left.
    #[inline]
    pub fn take(&mut self) -> Option<T> {
        core::mem::take(self).into_option()
    }

    /// The value of a `Maybe` that holds one, lent.
    #[inline]
    fn present_mut(&mut self) -> &mut T {
        match &mut self.0 {
            Flagged::Present(value) => value,
            // SAFETY: every caller has just made it hold a value, as
            // `Option::insert` has.
            Flagged::Absent => unsafe { core::hint::unreachable_unchecked() },
        }
    }
}

impl<T> Default for Maybe<T> {
    fn default() -> Self {
        Self::none()
    }
}

impl<T: Clone> Clone for Maybe<T> {
    fn clone(&self) -> Self {
        match self.as_option() {
            Some(value) => Self::some(value.clone()),
            None => Self::none(),
        }
    }
}

impl<T: PartialEq> PartialEq for Maybe<T> {
    fn eq(&self, other: &Self) -> bool {
        self.as_option() == other.as_option()
    }
}

impl<T: Eq> Eq for Maybe<T> {}

impl<T: fmt::Debug> fmt::Debug for Maybe<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.as_option(), f)
    }
}

impl<T> From<Option<T>> for Maybe<T> {
    fn from(value: Option<T>) -> Self {
        match value {
            Some(value) => Self::some(value),
            None => Self::none(),
        }
    }
}

impl<T> From<Maybe<T>> for Option<T> {
    fn from(value: Maybe<T>) -> Self {
        value.into_option()
    }
}

/// A run of `T` lent for `'a`: a pointer and a count, `#[repr(C)]`
/// (docs/adr/0180, D2). A byte string a view reads is one of the frame's bytes
/// ([`FrameBytes`]); a list a sender fills a codec's parts with is one of its
/// entries' parts.
#[repr(C)]
pub struct FrameSlice<'a, T> {
    ptr: NonNull<T>,
    len: usize,
    lent: PhantomData<&'a [T]>,
}

/// The bytes of a frame, lent for `'f`.
pub type FrameBytes<'f> = FrameSlice<'f, u8>;

impl<'a, T> FrameSlice<'a, T> {
    /// The run `entries`.
    pub const fn new(entries: &'a [T]) -> Self {
        Self {
            // SAFETY: a slice's pointer is never null.
            ptr: unsafe { NonNull::new_unchecked(entries.as_ptr().cast_mut()) },
            len: entries.len(),
            lent: PhantomData,
        }
    }

    /// The empty run.
    pub const fn empty() -> Self {
        Self::new(&[])
    }

    /// The run, as the slice it was made from.
    pub fn as_slice(&self) -> &'a [T] {
        // SAFETY: the pointer and the count are a slice's, borrowed for `'a`.
        unsafe { core::slice::from_raw_parts(self.ptr.as_ptr(), self.len) }
    }

    /// How many entries the run holds.
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Whether the run holds none.
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The run's first entry, as a byte address, and its count: how the encode
    /// reads a run whose entry it knows by its table alone.
    pub(crate) fn raw_parts(&self) -> (NonNull<u8>, usize) {
        (self.ptr.cast(), self.len)
    }
}

impl<T> Clone for FrameSlice<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for FrameSlice<'_, T> {}

impl<T> Default for FrameSlice<'_, T> {
    fn default() -> Self {
        Self::empty()
    }
}

impl<T: PartialEq> PartialEq for FrameSlice<'_, T> {
    fn eq(&self, other: &Self) -> bool {
        self.as_slice() == other.as_slice()
    }
}

impl<T: Eq> Eq for FrameSlice<'_, T> {}

// A run compares with what it holds, as a slice does: code that compared the
// slice a frame lent reads the same with the run (docs/adr/0180, D2).
impl<T: PartialEq<U>, U> PartialEq<[U]> for FrameSlice<'_, T> {
    fn eq(&self, other: &[U]) -> bool {
        self.as_slice() == other
    }
}

impl<T: PartialEq<U>, U> PartialEq<&[U]> for FrameSlice<'_, T> {
    fn eq(&self, other: &&[U]) -> bool {
        self.as_slice() == *other
    }
}

impl<T: PartialEq<U>, U, const N: usize> PartialEq<[U; N]> for FrameSlice<'_, T> {
    fn eq(&self, other: &[U; N]) -> bool {
        self.as_slice() == other
    }
}

impl<T: PartialEq<U>, U, const N: usize> PartialEq<&[U; N]> for FrameSlice<'_, T> {
    fn eq(&self, other: &&[U; N]) -> bool {
        self.as_slice() == *other
    }
}

impl<T: core::hash::Hash> core::hash::Hash for FrameSlice<'_, T> {
    /// The entries' hash, as the slice's: a run equal to another hashes as it.
    fn hash<H: core::hash::Hasher>(&self, state: &mut H) {
        self.as_slice().hash(state);
    }
}

impl<T> AsRef<[T]> for FrameSlice<'_, T> {
    fn as_ref(&self) -> &[T] {
        self.as_slice()
    }
}

impl<T: fmt::Debug> fmt::Debug for FrameSlice<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_slice(), f)
    }
}

impl<'a, T> From<&'a [T]> for FrameSlice<'a, T> {
    fn from(entries: &'a [T]) -> Self {
        Self::new(entries)
    }
}

impl<T> core::ops::Deref for FrameSlice<'_, T> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        self.as_slice()
    }
}

// SAFETY: a run lends its entries shared, as `&'a [T]` does.
unsafe impl<T: Sync> Send for FrameSlice<'_, T> {}
// SAFETY: as above.
unsafe impl<T: Sync> Sync for FrameSlice<'_, T> {}

/// A text of a frame, lent for `'f`: its UTF-8 bytes, `#[repr(C)]` over
/// [`FrameBytes`].
#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct FrameText<'f> {
    bytes: FrameBytes<'f>,
}

impl<'f> FrameText<'f> {
    /// The text `text`.
    pub const fn new(text: &'f str) -> Self {
        Self {
            bytes: FrameSlice::new(text.as_bytes()),
        }
    }

    /// The text, as the `str` it was made from.
    pub fn as_str(&self) -> &'f str {
        // SAFETY: the bytes are a `str`'s, made by `new` alone.
        unsafe { core::str::from_utf8_unchecked(self.bytes.as_slice()) }
    }
}

impl fmt::Debug for FrameText<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}

impl fmt::Display for FrameText<'_> {
    /// The text, as the `str` prints.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.as_str(), f)
    }
}

impl core::ops::Deref for FrameText<'_> {
    type Target = str;

    fn deref(&self) -> &str {
        self.as_str()
    }
}

impl AsRef<str> for FrameText<'_> {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

// A text compares with what it holds, as a `str` does.
impl PartialEq<str> for FrameText<'_> {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl PartialEq<&str> for FrameText<'_> {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

impl<'f> From<&'f str> for FrameText<'f> {
    fn from(text: &'f str) -> Self {
        Self::new(text)
    }
}

/// A borrowed callback that is handed bytes: what a [`RunWalk`] hands each of
/// its slices to. Two words, the address of a function and the context it is
/// called with, and no table: a closure lent as `&mut dyn FnMut(&[u8])` puts
/// a table of its drop, its size, its alignment and its calls in the image
/// for every closure so lent, and a shim to forward each call, where this
/// puts one function for each closure, the one [`Self::call`] reaches
/// (docs/adr/0204, amendment of 2026-12-22). Nothing is boxed and no
/// allocator is reached.
///
/// It is made from the closure it lends, [`Self::new`], and handed by value,
/// so a walk calls it as often as it has slices and lends it on whole
/// ([`Self::reborrow`] lends it for a shorter while, to several walks in
/// turn):
///
/// ```
/// use sce_forge_runtime::codec::{OnBytes, RunWalk};
///
/// /// A payload in two pieces kept apart.
/// struct Split<'s>(&'s [u8], &'s [u8]);
///
/// impl RunWalk for Split<'_> {
///     fn len(&self) -> usize {
///         self.0.len() + self.1.len()
///     }
///
///     fn each(&self, mut f: OnBytes<'_>) {
///         f.call(self.0);
///         f.call(self.1);
///     }
/// }
///
/// let mut handed = 0;
/// Split(b"ab", b"cde").each(OnBytes::new(&mut |slice: &[u8]| handed += slice.len()));
/// assert_eq!(handed, 5);
/// ```
///
/// # Why it is sound
///
/// - **The function is the one for the closure.** [`Self::new`] takes
///   `&'a mut F` and keeps `hand::<F>`, instantiated for that `F` and no
///   other, beside the closure's address; neither field is ever written
///   again, and a reborrow copies both, so the function is only ever called
///   with the address of an `F`.
/// - **The closure lives while it is lent, and nothing else reaches it.** The
///   lifetime `'a` is the lifetime of the borrow `new` took, held by a
///   `PhantomData<&'a mut ()>`: the borrow checker keeps the closure alive and
///   unused by its owner while an `OnBytes<'a>` is.
/// - **One call at a time.** [`Self::call`] takes `&mut self`, and the type
///   is neither `Clone` nor `Copy`, so no two calls of one closure overlap and
///   each `&mut F` a call makes is the only one that is live; a reborrow
///   holds `&mut self` for its whole life, so its calls and the original's do
///   not interleave.
/// - **No other thread calls it.** The closure is erased, so whether it may be
///   sent or shared is not known: the context is a raw pointer, which makes the
///   type neither `Send` nor `Sync`, and a walk that is `Sync` cannot hand it
///   to another thread.
///
/// Under the stacked and the tree borrows models Miri checks, the address
/// is taken from `&'a mut F` once, as a raw pointer whose borrow outlives
/// every use of it, and each call makes a fresh `&mut F` from it that ends
/// with the call: no use of the closure's owner comes between them, which
/// `'a` forbids, so no tag a call uses has been invalidated. A closure that
/// captures nothing is a zero-sized `F` at a dangling, aligned address, which
/// a zero-sized reference may hold. The unit tests make each of these calls,
/// a zero-sized closure and a reborrow among them.
///
/// ```compile_fail,E0277
/// fn sent<T: Send>() {}
/// sent::<sce_forge_runtime::codec::OnBytes<'static>>();
/// ```
///
/// ```compile_fail,E0277
/// fn shared<T: Sync>() {}
/// shared::<sce_forge_runtime::codec::OnBytes<'static>>();
/// ```
///
/// ```compile_fail,E0499
/// use sce_forge_runtime::codec::OnBytes;
/// let mut count = 0usize;
/// let mut add = |slice: &[u8]| count += slice.len();
/// let mut on = OnBytes::new(&mut add);
/// add(&[1, 2][..]);
/// on.call(&[3][..]);
/// ```
pub struct OnBytes<'a> {
    /// `hand::<F>` for the closure `context` points at.
    call: unsafe fn(NonNull<()>, &[u8]),
    /// The closure, erased.
    context: NonNull<()>,
    /// The borrow of the closure.
    lent: PhantomData<&'a mut ()>,
}

impl<'a> OnBytes<'a> {
    /// The callback that hands each slice to `f`, which it borrows for `'a`.
    #[inline]
    pub fn new<F: FnMut(&[u8])>(f: &'a mut F) -> Self {
        Self {
            call: hand::<F>,
            context: NonNull::from(f).cast(),
            lent: PhantomData,
        }
    }

    /// Hand `bytes` to the closure.
    #[inline]
    pub fn call(&mut self, bytes: &[u8]) {
        // SAFETY: `call` is `hand::<F>` and `context` the address of the `F`
        // `new` borrowed for `'a`, which is live and reached by nothing else
        // while `self` is; `&mut self` makes this the one call of it.
        unsafe { (self.call)(self.context, bytes) }
    }

    /// The same callback, lent for as long as `self` is borrowed: what a walk
    /// hands to each of several walks it is made of, in turn.
    #[inline]
    pub fn reborrow(&mut self) -> OnBytes<'_> {
        OnBytes {
            call: self.call,
            context: self.context,
            lent: PhantomData,
        }
    }
}

impl fmt::Debug for OnBytes<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OnBytes").finish_non_exhaustive()
    }
}

/// Hand `bytes` to the `F` at `context`: the one function an [`OnBytes`]
/// calls, one for each closure type.
///
/// # Safety
///
/// `context` is the address of a live `F` that nothing else reaches for the
/// whole call.
unsafe fn hand<F: FnMut(&[u8])>(context: NonNull<()>, bytes: &[u8]) {
    // SAFETY: the caller's contract.
    let f = unsafe { &mut *context.cast::<F>().as_ptr() };
    f(bytes);
}

/// A run of bytes its sender hands slice by slice, in order, rather than as an
/// array of slices it lays out: the slices of a chain whose links the sender
/// walks (docs/adr/0204). A codec asks it for its length, which a length
/// prefix says, and for its slices, which it writes one write each; it never
/// asks for an array, so the run puts no bound on how many slices hold it.
///
/// It is lent, as `&'a dyn RunWalk` in [`FrameRun::walked`], so nothing is
/// boxed and no allocator is reached. It is `Sync`, as the bytes a
/// [`FrameRun`] lends are, so a run lends its walker wherever it lends its
/// bytes.
pub trait RunWalk: Sync {
    /// The bytes of every slice together: what the run's length prefix says.
    /// A run asks it once, where it is made ([`FrameRun::walked`]), and keeps
    /// the answer; `each` hands that many bytes, and a write that is handed
    /// another count panics, naming the run (docs/adr/0204, decision 4).
    fn len(&self) -> usize;

    /// Whether the run holds no byte.
    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Hand each slice to `f`, in order, each once. An empty slice adds no
    /// byte to the run.
    fn each(&self, f: OnBytes<'_>);
}

/// A slice is a run of one.
impl RunWalk for &[u8] {
    fn len(&self) -> usize {
        <[u8]>::len(self)
    }

    fn each(&self, mut f: OnBytes<'_>) {
        f.call(self);
    }
}

/// The bytes a frame or a sender lends are a run of one.
impl RunWalk for FrameBytes<'_> {
    fn len(&self) -> usize {
        self.as_slice().len()
    }

    fn each(&self, mut f: OnBytes<'_>) {
        f.call(self.as_slice());
    }
}

/// A text a frame or a sender lends is a run of one: its UTF-8 bytes.
impl RunWalk for FrameText<'_> {
    fn len(&self) -> usize {
        self.as_str().len()
    }

    fn each(&self, mut f: OnBytes<'_>) {
        f.call(self.as_str().as_bytes());
    }
}

/// A byte string a sender lends as a run of slices in order, in one of two
/// forms: laid out, a lent pointer and a count over [`FrameBytes`]
/// (docs/adr/0171, decision 7, which docs/adr/0180, D5 carries into the table
/// form), or walked, a [`RunWalk`] the sender lends (docs/adr/0204). A field
/// whose bytes lie in more than one place, a get's parameters and the suffix
/// kept apart from them, a payload in a chain of chunks, is written from where
/// it lies, each slice by one write, with nothing copied together first.
///
/// Its length is the bytes of its slices together, so a `Bounded` of it holds
/// the field to its bound in bytes, checked once where the run is made. A
/// decoded frame is one span and is read as [`FrameBytes`]; a run is what a
/// codec's parts hold, which an encode alone reads ([`super::Form::Run`]).
/// Each reader of a run, its length, its write and its comparison, answers
/// for both forms, so a codec holds one writer of a run whichever form a
/// sender lends. A walked run keeps the length its walker answered where it
/// was made, so a codec calls through the walker for its slices alone, and
/// in one function ([`crate::codec::ByteRun::write_to`]; docs/adr/0204,
/// decision 8).
#[derive(Clone, Copy)]
pub struct FrameRun<'a> {
    form: RunForm<'a>,
}

/// The two forms of a [`FrameRun`]: what each reader of a run dispatches on.
#[derive(Clone, Copy)]
pub(crate) enum RunForm<'a> {
    /// The slices, laid out in order where the sender holds them.
    Laid(FrameSlice<'a, FrameBytes<'a>>),
    /// A walk the sender lends, which hands the slices in order, and the
    /// length it answered where the run was made.
    Walked {
        /// The walk.
        walk: &'a dyn RunWalk,
        /// The bytes of its slices together, as it answered once.
        len: usize,
    },
}

impl<'a> FrameRun<'a> {
    /// The slices `slices`, in order, as one run.
    pub const fn new(slices: &'a [FrameBytes<'a>]) -> Self {
        Self {
            form: RunForm::Laid(FrameSlice::new(slices)),
        }
    }

    /// The run of the one slice `bytes`, lent where it lies: nothing is
    /// copied.
    pub const fn one(bytes: &'a FrameBytes<'a>) -> Self {
        Self::new(core::slice::from_ref(bytes))
    }

    /// The run of no slice.
    pub const fn empty() -> Self {
        Self::new(&[])
    }

    /// The run `walk` hands, slice by slice: no array of its slices is laid
    /// out, so it may lie in any number of them (docs/adr/0204). The walk's
    /// length is asked here, once, and kept: a bound, a length prefix, a size
    /// and the write's own count read the run, so a codec asks the walker
    /// for nothing but its slices.
    #[inline]
    pub fn walked(walk: &'a dyn RunWalk) -> Self {
        Self {
            form: RunForm::Walked {
                walk,
                len: walk.len(),
            },
        }
    }

    /// The form the run was made in: what each reader dispatches on.
    pub(crate) const fn form(&self) -> RunForm<'a> {
        self.form
    }

    /// The slices of a run laid out, in order; none for a walked run, whose
    /// slices are its walker's to hand ([`Self::each`]).
    pub fn pieces(&self) -> Option<&'a [FrameBytes<'a>]> {
        match self.form {
            RunForm::Laid(slices) => Some(slices.as_slice()),
            RunForm::Walked { .. } => None,
        }
    }

    /// The bytes of every slice together, in either form: the one length a
    /// length prefix, a bound and a size are read from. A walked run's is the
    /// answer its walker gave where the run was made, read with no call; a
    /// run laid out counts its slices by one call (`laid_len`).
    ///
    /// What is held where it is called is the match on the form and the
    /// walked run's field, no larger than a call: the count of a run laid out
    /// is a loop several times that size, and is one function for every
    /// caller (docs/adr/0219, D4, amendment of 2026-12-12).
    #[inline]
    pub fn len(&self) -> usize {
        match self.form {
            RunForm::Laid(slices) => laid_len(slices),
            RunForm::Walked { len, .. } => len,
        }
    }

    /// Whether the run holds no byte.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Hand each slice to `f`, in order, in either form.
    pub fn each(&self, mut f: OnBytes<'_>) {
        match self.form {
            RunForm::Laid(slices) => {
                for slice in slices.as_slice() {
                    f.call(slice.as_slice());
                }
            }
            RunForm::Walked { walk, .. } => walk.each(f),
        }
    }
}

/// The bytes of the slices of a run laid out, together: a count past
/// `usize::MAX`, which only slices of one memory named again and again can
/// make, is `usize::MAX`.
///
/// Out of line and generic over nothing. A fold over the slices is several
/// times the size of its call, and the inliner, which judges each call site
/// alone and counts no other copy, held it in every reader of a run's length
/// (docs/adr/0219, D4, amendment of 2026-12-12).
#[inline(never)]
fn laid_len(slices: FrameSlice<'_, FrameBytes<'_>>) -> usize {
    slices
        .as_slice()
        .iter()
        .fold(0usize, |count, slice| count.saturating_add(slice.len()))
}

/// A run is a walk of its own slices, so a run lends itself where a walker is
/// asked for: the one write out of line of a cold body ([`crate::cold::put_run`]).
impl RunWalk for FrameRun<'_> {
    fn len(&self) -> usize {
        FrameRun::len(self)
    }

    fn each(&self, f: OnBytes<'_>) {
        FrameRun::each(self, f);
    }
}

/// The run of no slice, as a laid out slice's default is.
impl Default for FrameRun<'_> {
    fn default() -> Self {
        Self::empty()
    }
}

impl fmt::Debug for FrameRun<'_> {
    /// The slices, as the list of them prints, in either form.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut list = f.debug_list();
        self.each(OnBytes::new(&mut |slice: &[u8]| {
            list.entry(&slice);
        }));
        list.finish()
    }
}

impl<'a> From<&'a [FrameBytes<'a>]> for FrameRun<'a> {
    fn from(slices: &'a [FrameBytes<'a>]) -> Self {
        Self::new(slices)
    }
}

/// A text a sender lends as several pieces in order, each a [`FrameText`]: a
/// gathered write of a text, as `writev` writes the buffers an `iovec` names.
/// A key a sender holds as a prefix and the rest of it, kept apart, is written
/// from where each piece lies, with nothing copied together first.
///
/// It is a [`FrameRun`] whose slices are each a piece's UTF-8 bytes, laid out
/// as that run (`#[repr(transparent)]`), so a codec's parts hold it in the
/// place of a run, which a table writes as [`super::Form::Run`], and the
/// printed form writes it by the one write of a run: a text of one piece or
/// of many and a byte string are written by the same code. Each piece is a
/// whole `str`, so no character is cut between two pieces and the run is
/// UTF-8. Its length is the bytes of its pieces together, so a `Bounded` of
/// it holds the field to its bound once, on the sum, where the run is made.
///
/// A text run is laid out only: a walk a sender lends hands bytes
/// ([`RunWalk`]), and nothing about them says they are UTF-8.
#[repr(transparent)]
#[derive(Clone, Copy)]
pub struct FrameTextRun<'a> {
    run: FrameRun<'a>,
}

impl<'a> FrameTextRun<'a> {
    /// The pieces `pieces`, in order, as one text.
    pub const fn new(pieces: &'a [FrameText<'a>]) -> Self {
        // SAFETY: `FrameText` is `#[repr(C)]` over one `FrameBytes` and
        // nothing else, so it has the size and alignment of the bytes it holds
        // and a slice of texts is a slice of their bytes, as many, lent for the
        // same `'a`.
        let slices = unsafe {
            core::slice::from_raw_parts(pieces.as_ptr().cast::<FrameBytes<'a>>(), pieces.len())
        };
        Self {
            run: FrameRun::new(slices),
        }
    }

    /// The text of the one piece `text`, lent where it lies: nothing is
    /// copied. It is the run of one piece, written by the code a run of many
    /// is.
    pub const fn one(text: &'a FrameText<'a>) -> Self {
        Self::new(core::slice::from_ref(text))
    }

    /// The text of no piece.
    pub const fn empty() -> Self {
        Self::new(&[])
    }

    /// The pieces, in order.
    pub fn pieces(&self) -> &'a [FrameText<'a>] {
        let Some(slices) = self.run.pieces() else {
            crate::stop::broken("a text run is laid out by `FrameTextRun::new` alone")
        };
        // SAFETY: the slices were made by `new` from texts, whose layout is
        // theirs (above), so they are those texts, lent for the same `'a`.
        unsafe {
            core::slice::from_raw_parts(slices.as_ptr().cast::<FrameText<'a>>(), slices.len())
        }
    }

    /// The UTF-8 bytes of the text as the run of slices they are: what a
    /// codec's write and its count read.
    pub const fn as_run(&self) -> FrameRun<'a> {
        self.run
    }

    /// The bytes of every piece together: what the field's length prefix
    /// says and what its bound holds.
    #[inline]
    pub fn len(&self) -> usize {
        self.run.len()
    }

    /// Whether the text holds no byte.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// A text run is a walk of its pieces' bytes, as the run it is laid out as.
impl RunWalk for FrameTextRun<'_> {
    fn len(&self) -> usize {
        FrameTextRun::len(self)
    }

    fn each(&self, f: OnBytes<'_>) {
        self.run.each(f);
    }
}

/// The text of no piece, as a run's default is.
impl Default for FrameTextRun<'_> {
    fn default() -> Self {
        Self::empty()
    }
}

impl fmt::Debug for FrameTextRun<'_> {
    /// The pieces, as the list of their texts prints.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.pieces()).finish()
    }
}

impl<'a> From<&'a [FrameText<'a>]> for FrameTextRun<'a> {
    fn from(pieces: &'a [FrameText<'a>]) -> Self {
        Self::new(pieces)
    }
}

/// A type a [`Scalar`] place states: the place of a number of its kind.
///
/// # Safety
///
/// [`Self::SCALAR`] is the scalar whose writes produce a valid value of the
/// type at its place.
pub unsafe trait StatedScalar: Copy {
    /// The scalar the type is.
    const SCALAR: Scalar;
}

macro_rules! stated_int {
    ($($t:ty),*) => {$(
        // SAFETY: an integer of its size takes every bit pattern of it.
        unsafe impl StatedScalar for $t {
            const SCALAR: Scalar = Scalar::Int { bytes: core::mem::size_of::<$t>() as u8 };
        }
    )*};
}

stated_int!(u8, u16, u32, u64, i8, i16, i32, i64);

// SAFETY: the walker writes a `bool` as one.
unsafe impl StatedScalar for bool {
    const SCALAR: Scalar = Scalar::Bool;
}

// SAFETY: a float takes every bit pattern of its width.
unsafe impl StatedScalar for f32 {
    const SCALAR: Scalar = Scalar::Float { bytes: 4 };
}

// SAFETY: as above.
unsafe impl StatedScalar for f64 {
    const SCALAR: Scalar = Scalar::Float { bytes: 8 };
}

/// A list's container whose layout this runtime or `sce-portable-bytes`
/// states, and how a table's row holds it (docs/adr/0180, D2). A profile that
/// answers for a field with a container of its own implements no such trait,
/// so a table's layout impl bounded by it does not compile at that profile,
/// whose build names the codec printed.
///
/// # Safety
///
/// [`Self::HELD`] is how the type is laid out: its storage and its `N`.
pub unsafe trait StatedContainer {
    /// How a row holds the type.
    const HELD: Held;
}

// SAFETY: an inline list is laid out as `sce_portable_bytes::raw` states,
// with `N` slots.
unsafe impl<T, const N: usize> StatedContainer for BoundedList<T, N, Inline> {
    const HELD: Held = Held::Inline { capacity: N };
}

// SAFETY: a heap list is laid out as `sce_portable_bytes::raw` states, of at
// most `N` elements.
#[cfg(feature = "alloc")]
unsafe impl<T, const N: usize> StatedContainer for BoundedList<T, N, Heap> {
    const HELD: Held = Held::Heap { capacity: N };
}

// SAFETY: a run is laid out as `FrameSlice`, `#[repr(C)]`.
unsafe impl<T> StatedContainer for FrameSlice<'_, T> {
    const HELD: Held = Held::Frame;
}

// SAFETY: a bounded list is its list, `#[repr(transparent)]`.
unsafe impl<L: StatedContainer, const MAX: usize, const MIN: usize> StatedContainer
    for Bounded<L, MAX, MIN>
{
    const HELD: Held = L::HELD;
}

/// A byte string's or a text's container whose layout this runtime or
/// `sce-portable-bytes` states, and how a table's row holds it
/// (docs/adr/0180, D2), as [`StatedContainer`] is for a list. A trait of its
/// own, so a row holds a string in no form a list alone takes
/// ([`StringHeld`]): a list's container states no string.
///
/// ```
/// use sce_forge_runtime::table::{FrameText, StatedString};
/// fn states<S: StatedString>() {}
/// states::<FrameText<'static>>();
/// ```
///
/// ```compile_fail,E0277
/// use sce_forge_runtime::table::{FrameSlice, StatedString};
/// fn states<S: StatedString>() {}
/// states::<FrameSlice<'static, u32>>();
/// ```
///
/// # Safety
///
/// [`Self::HELD`] is how the type is laid out: its storage and its `N`.
pub unsafe trait StatedString {
    /// How a row holds the type.
    const HELD: StringHeld;
}

// SAFETY: a byte string is a list of bytes laid out as
// `sce_portable_bytes::raw` states, with `N` slots.
unsafe impl<const N: usize> StatedString for BoundedList<u8, N, Inline> {
    const HELD: StringHeld = StringHeld::Inline { capacity: N };
}

// SAFETY: a text is its byte string, `#[repr(transparent)]`.
unsafe impl<const N: usize> StatedString for SceString<N, Inline> {
    const HELD: StringHeld = StringHeld::Inline { capacity: N };
}

// SAFETY: a byte string is a list of bytes laid out as
// `sce_portable_bytes::raw` states, of at most `N` bytes.
#[cfg(feature = "alloc")]
unsafe impl<const N: usize> StatedString for BoundedList<u8, N, Heap> {
    const HELD: StringHeld = StringHeld::Heap { capacity: N };
}

// SAFETY: a text is its byte string, `#[repr(transparent)]`.
#[cfg(feature = "alloc")]
unsafe impl<const N: usize> StatedString for SceString<N, Heap> {
    const HELD: StringHeld = StringHeld::Heap { capacity: N };
}

// SAFETY: a byte string of a frame is a run of bytes, `#[repr(C)]`.
unsafe impl StatedString for FrameBytes<'_> {
    const HELD: StringHeld = StringHeld::Frame;
}

// SAFETY: a text of a frame is its bytes, `#[repr(C)]`.
unsafe impl StatedString for FrameText<'_> {
    const HELD: StringHeld = StringHeld::Frame;
}

// SAFETY: a bounded byte string or text is its container,
// `#[repr(transparent)]`.
unsafe impl<S: StatedString, const MAX: usize, const MIN: usize> StatedString
    for Bounded<S, MAX, MIN>
{
    const HELD: StringHeld = S::HELD;
}

/// A storage profile whose containers a table states, and its name in a
/// table's key (docs/adr/0180, D2): one document's codec at two profiles is
/// two types of two layouts, so two keys. The runtime's profiles state
/// themselves, and a deployment's file states its own.
///
/// # Safety
///
/// [`Self::NAME`] names this profile alone among the profiles a program
/// holds, and [`Self::LENT_NAME`] names the lent profile over it alone.
pub unsafe trait StatedProfile {
    /// The profile's name.
    const NAME: &'static str;
    /// The name of the lent profile over this one, which holds its lists as
    /// this one does and lends its byte strings and texts from the frame.
    const LENT_NAME: &'static str;
}

/// A stated profile whose places lend nothing, or lend from a frame of the
/// lifetime `'f`: a profile a table reads such a frame into. A profile that
/// copies every byte string and text implements it for every `'f`, and the lent
/// profile for a frame that outlives its own lifetime alone, so a safe read
/// cannot answer a value that outlives its frame (docs/adr/0180, D3).
///
/// # Safety
///
/// A borrow of a frame of the lifetime `'f` is a valid value of every place of a
/// value at the profile that a table writes as lent ([`Held::Frame`],
/// [`StringHeld::Frame`]).
pub unsafe trait LendsFor<'f>: StatedProfile {}

/// A profile that holds the byte string `Tag` in a container whose layout is
/// stated, and how a row holds it: what a table of a codec's owned form asks
/// of a profile for each byte string. A bound on a profile's container is not
/// implied where the profile is named, and a supertrait is, so a generated
/// bound names this one trait per field.
///
/// # Safety
///
/// [`Self::BYTES`] is the [`StatedString::HELD`] of the container; the
/// blanket impl below is the only one.
pub unsafe trait StatesBytes<Tag>: HoldsBytes<Tag> {
    /// How a row holds the byte string.
    const BYTES: StringHeld;
}

// SAFETY: the held form is the container's own.
unsafe impl<Tag, S> StatesBytes<Tag> for S
where
    S: HoldsBytes<Tag>,
    <S as HoldsBytes<Tag>>::Bytes: StatedString,
{
    const BYTES: StringHeld = <<S as HoldsBytes<Tag>>::Bytes as StatedString>::HELD;
}

/// A profile that holds the text `Tag` in a container whose layout is stated,
/// and how a row holds it, as [`StatesBytes`] is for a byte string.
///
/// # Safety
///
/// [`Self::STR`] is the [`StatedString::HELD`] of the container; the
/// blanket impl below is the only one.
pub unsafe trait StatesStr<Tag>: HoldsStr<Tag> {
    /// How a row holds the text.
    const STR: StringHeld;
}

// SAFETY: the held form is the container's own.
unsafe impl<Tag, S> StatesStr<Tag> for S
where
    S: HoldsStr<Tag>,
    <S as HoldsStr<Tag>>::Str: StatedString,
{
    const STR: StringHeld = <<S as HoldsStr<Tag>>::Str as StatedString>::HELD;
}

/// A profile that holds the list `Tag` in a container whose layout is stated,
/// and how a row holds it, as [`StatesBytes`] is for a byte string. The list's
/// container is one type constructor over its entries ([`HoldsList::List`]),
/// so how a row holds it is the same for every entry type: the bound asks
/// nothing of an entry, and a value whose entries name the profile, a list of a
/// codec held at the same profile, states its list as any other.
///
/// The profile that holds a list answers for it beside its [`HoldsList`]:
/// the runtime's profiles here, and every profile a generated tree or a
/// deployment's file declares, through the one form that declares its
/// `HoldsList`. The lent profile states its lists as the profile under it.
///
/// # Safety
///
/// For every entry type `T` the list holds, [`Self::LIST`] is the
/// [`StatedContainer::HELD`] of `<Self as HoldsList<Tag>>::List<T>`.
pub unsafe trait StatesList<Tag>: HoldsList<Tag> {
    /// How a row holds the list.
    const LIST: Held;
}

/// A type whose layout a codec's table states, and that table: the owned type
/// at a profile, the view and the parts of a codec (docs/adr/0180, D3). What a
/// write and a count of a value need, whatever its borrows: [`write`],
/// [`write_total`] and [`measure`] read a value that is alive, so every borrow
/// it holds is too. A read asks [`TableLayout`] of it besides, which says the
/// frame it borrows from.
///
/// Implemented by generated code alone: the trait is `unsafe`, and its
/// supertrait is in the runtime's `__private` module, which only generated code
/// names.
///
/// # Safety
///
/// [`Self::TABLE`] states the type: its offsets are the type's own
/// (`core::mem::offset_of!`), the place at each offset has the type its row's
/// form writes, and no field of the type is outside the table. The generated
/// impl discharges the second with a call of [`place_is`] per row and the
/// third with an exhaustive destructure of `Self`; the size, the
/// alignment and the offsets are checked by [`CodecTable::new`] and
/// [`Self::LAID_OUT`].
///
/// [`write`]: super::write
/// [`write_total`]: super::write_total
/// [`measure`]: super::measure
pub unsafe trait TableType: crate::__private::Sealed + Sized {
    /// The type's table.
    const TABLE: &'static CodecTable;

    /// The table states the type's size and alignment: named by every entry
    /// point, so a type whose table does not is a build error where it is read
    /// or written.
    #[doc(hidden)]
    const LAID_OUT: () = laid_out(
        Self::TABLE,
        core::mem::size_of::<Self>(),
        core::mem::align_of::<Self>(),
    );
}

/// A type a frame of the lifetime `'f` is read into through its table
/// ([`TableType`]): every place its table writes as lent (`Held::Frame`,
/// `StringHeld::Frame`) holds a borrow of such a frame for as long as the
/// value is used. It is
/// parameterised by the frame's lifetime, and a type that borrows implements it
/// for a frame that outlives its own lifetime alone, so a safe read cannot
/// answer a view that outlives its frame. Implemented by generated code alone,
/// beside the type's [`TableType`].
///
/// # Safety
///
/// A borrow of a frame of the lifetime `'f` is a valid value of every place of
/// the type that its table writes as lent.
pub unsafe trait TableLayout<'f>: TableType {}

/// The check each row of a generated [`TableType::TABLE`] makes of its
/// field's place: `place` reads the field of a value of `V`, and it is a
/// `fn(&V) -> &P` only where the field is a `P`, the type the row's form
/// writes. It does nothing when called; the check is that the call compiles.
/// The place's type is a parameter here rather than the type of a binding, so
/// no generated binding spells a function type around it, however deep it is
/// (`clippy::type_complexity`).
#[doc(hidden)]
pub const fn place_is<V, P>(_place: fn(&V) -> &P) {}

/// Check that `table` states a type of `size` bytes at `align`.
const fn laid_out(table: &CodecTable, size: usize, align: usize) {
    assert!(
        table.layout().size() == size && table.layout().align() == align,
        "a codec's table states its type's size and alignment"
    );
}

#[cfg(test)]
mod tests {
    use super::{FrameBytes, FrameRun, Maybe, OnBytes, RunWalk};
    use core::cell::Cell;
    use core::mem::size_of;
    use core::sync::atomic::{AtomicUsize, Ordering};

    /// The slices a walk handed, as their lengths, and how many: what the
    /// tests of `OnBytes` read back after the callback is gone.
    #[derive(Default)]
    struct Handed {
        lengths: [usize; 4],
        count: usize,
    }

    impl Handed {
        /// Record `slice`.
        fn take(&mut self, slice: &[u8]) {
            self.lengths[self.count] = slice.len();
            self.count += 1;
        }
    }

    /// An `OnBytes` hands each slice to the closure it lends, in the order it
    /// is called, and the closure's state is its owner's again once the
    /// callback is gone. Turns red where `OnBytes::call` or `hand` drops a
    /// call or calls another closure than the one `new` was given.
    #[test]
    fn on_bytes_hands_each_slice_to_the_closure_it_lends_in_order() {
        let mut handed = Handed::default();
        let mut take = |slice: &[u8]| handed.take(slice);
        let mut on = OnBytes::new(&mut take);
        on.call(&[1, 2]);
        on.call(&[]);
        on.call(&[3, 4, 5]);
        assert_eq!((handed.lengths, handed.count), ([2, 0, 3, 0], 3));
    }

    /// A reborrow calls the same closure, and the callback it was taken from
    /// calls it again once the reborrow is gone. Turns red where
    /// `OnBytes::reborrow` keeps another function or context.
    #[test]
    fn a_reborrowed_on_bytes_hands_to_the_same_closure() {
        /// Hand `slices` to `f`, as a walk of them does.
        fn walk(mut f: OnBytes<'_>, slices: &[&[u8]]) {
            for slice in slices {
                f.call(slice);
            }
        }

        let mut handed = Handed::default();
        let mut take = |slice: &[u8]| handed.take(slice);
        let mut on = OnBytes::new(&mut take);
        walk(on.reborrow(), &[&[1], &[2, 3]]);
        walk(on.reborrow(), &[&[]]);
        on.call(&[4, 5, 6, 7]);
        assert_eq!((handed.lengths, handed.count), ([1, 2, 0, 4], 4));
    }

    /// Two closures of two types, each lent by a callback of the one type,
    /// are each called through the function made for its own type. Turns red
    /// where `OnBytes::new` keeps a function made for another type.
    #[test]
    fn on_bytes_of_two_closure_types_each_call_their_own() {
        let mut sum = 0u32;
        let mut last = [0u8; 2];
        let mut add = |slice: &[u8]| sum += slice.iter().map(|&byte| u32::from(byte)).sum::<u32>();
        let mut keep = |slice: &[u8]| last.copy_from_slice(slice);
        let mut both = [OnBytes::new(&mut add), OnBytes::new(&mut keep)];
        for on in &mut both {
            on.call(&[7, 9]);
        }
        assert_eq!((sum, last), (16, [7, 9]));
    }

    /// A closure that captures nothing is zero-sized, and its callback calls
    /// it all the same. Turns red where a zero-sized closure is called
    /// through another address than the one `new` took.
    #[test]
    fn on_bytes_calls_a_closure_that_captures_nothing() {
        static HANDED: AtomicUsize = AtomicUsize::new(0);
        let mut count = |slice: &[u8]| {
            HANDED.fetch_add(slice.len(), Ordering::Relaxed);
        };
        assert_eq!(core::mem::size_of_val(&count), 0);
        let mut on = OnBytes::new(&mut count);
        on.call(&[1, 2, 3]);
        on.call(&[4]);
        assert_eq!(HANDED.load(Ordering::Relaxed), 4);
    }

    /// The callback is two words, a function and its context, and its
    /// context is never null, so an absent one costs no word more. Turns red
    /// where `OnBytes` holds a table or a third word.
    #[test]
    fn on_bytes_is_two_words() {
        assert_eq!(size_of::<OnBytes<'_>>(), 2 * size_of::<usize>());
        assert_eq!(size_of::<Option<OnBytes<'_>>>(), 2 * size_of::<usize>());
    }

    /// Each walk the runtime answers hands its slices through the callback:
    /// a slice, a frame's bytes, and a run laid out or walked, through
    /// `RunWalk::each` and `FrameRun::each`. Turns red where an `each` drops
    /// or adds a slice.
    #[test]
    fn every_walk_of_the_runtime_hands_its_slices_through_on_bytes() {
        let bytes: &[u8] = &[1, 2, 3];
        let pieces = [
            FrameBytes::new(&[1]),
            FrameBytes::new(&[]),
            FrameBytes::new(&[2, 3]),
        ];
        let laid = FrameRun::new(&pieces);
        let walked = FrameRun::walked(&laid);
        let walks: [(&dyn RunWalk, [usize; 4], usize); 4] = [
            (&bytes, [3, 0, 0, 0], 1),
            (&pieces[2], [2, 0, 0, 0], 1),
            (&laid, [1, 0, 2, 0], 3),
            (&walked, [1, 0, 2, 0], 3),
        ];
        for (walk, lengths, count) in walks {
            let mut handed = Handed::default();
            walk.each(OnBytes::new(&mut |slice: &[u8]| handed.take(slice)));
            assert_eq!((handed.lengths, handed.count), (lengths, count));
        }
        let mut handed = Handed::default();
        walked.each(OnBytes::new(&mut |slice: &[u8]| handed.take(slice)));
        assert_eq!((handed.lengths, handed.count), ([1, 0, 2, 0], 3));
    }

    /// A value as long as a short list that says where it is dropped.
    struct Placed<'c> {
        dropped_at: &'c Cell<usize>,
        _entries: [u8; 64],
    }

    impl Drop for Placed<'_> {
        fn drop(&mut self) {
            self.dropped_at.set(self as *const Self as usize);
        }
    }

    /// Where `held` holds its value.
    fn place(held: &Maybe<Placed<'_>>) -> usize {
        held.as_option()
            .map_or(0, |value| value as *const Placed<'_> as usize)
    }

    /// A `Maybe` drops the value a write replaces where it holds it, and never
    /// moves it out first: a frame that took it out would hold a whole list.
    /// `get_or_insert_with` makes nothing where a value is held.
    #[test]
    fn a_maybe_drops_the_value_it_replaces_where_it_holds_it() {
        let dropped_at = Cell::new(0);
        let make = || Placed {
            dropped_at: &dropped_at,
            _entries: [0; 64],
        };
        // `held` ends with this block, dropped where it is held: `drop(held)`
        // would move it into the call first.
        let at = {
            let mut held = Maybe::some(make());
            let at = place(&held);
            held.set(make());
            assert_eq!(
                dropped_at.get(),
                at,
                "set moved the value it replaced out of its place"
            );
            let at = place(&held);
            held.insert(make());
            assert_eq!(
                dropped_at.get(),
                at,
                "insert moved the value it replaced out of its place"
            );
            let at = place(&held);
            let made = Cell::new(false);
            held.get_or_insert_with(|| {
                made.set(true);
                make()
            });
            assert!(
                !made.get(),
                "get_or_insert_with made a value where one was held"
            );
            assert_eq!(place(&held), at);
            at
        };
        assert_eq!(
            dropped_at.get(),
            at,
            "the Maybe did not drop its value where it held it"
        );
    }

    /// Counts the drops of its values.
    struct Counted<'c>(&'c Cell<usize>);

    impl Drop for Counted<'_> {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }

    /// A `Maybe` drops a value it holds once and none where it holds none,
    /// whichever way the value leaves it: dropped with it, taken, read out or
    /// replaced.
    #[test]
    fn a_maybe_drops_a_present_value_once_and_an_absent_one_never() {
        let drops = Cell::new(0);
        drop(Maybe::some(Counted(&drops)));
        assert_eq!(drops.get(), 1, "a present value was not dropped once");
        drop(Maybe::<Counted<'_>>::none());
        assert_eq!(drops.get(), 1, "an absent value was dropped");

        let mut held = Maybe::some(Counted(&drops));
        let taken = held.take();
        assert!(held.is_none());
        drop(held);
        assert_eq!(drops.get(), 1, "a taken value was dropped by the Maybe");
        drop(taken);
        assert_eq!(drops.get(), 2);

        let read_out = Maybe::some(Counted(&drops)).into_option();
        assert_eq!(drops.get(), 2, "a value read out was dropped by the Maybe");
        drop(read_out);
        assert_eq!(drops.get(), 3);

        let mut held = Maybe::some(Counted(&drops));
        held.set(Counted(&drops));
        assert_eq!(
            drops.get(),
            4,
            "set did not drop the value it replaced once"
        );
        held.insert(Counted(&drops));
        assert_eq!(
            drops.get(),
            5,
            "insert did not drop the value it replaced once"
        );
        drop(held);
        assert_eq!(drops.get(), 6);
    }

    /// docs/adr/0180, D2, amendment of 2026-12-26: a value that needs no drop is
    /// written with its flag into the place it is kept in, over none and over
    /// another value alike, by `set` and by what is made of it, and the
    /// `Maybe` is then the one `some` makes of the value.
    ///
    /// Turns red where the write puts the value at another place than the enum
    /// reads it from, or leaves the flag as it was.
    #[test]
    fn a_maybe_set_is_the_one_made_of_the_value_whatever_it_held() {
        fn holds<T: Clone + PartialEq + core::fmt::Debug>(one: T, other: T) {
            assert!(!core::mem::needs_drop::<T>());
            for held_before in [Maybe::none(), Maybe::some(other.clone())] {
                let mut held = held_before.clone();
                held.set(one.clone());
                assert_eq!(held, Maybe::some(one.clone()));
                assert_eq!(held.into_option(), Some(one.clone()));
                let mut held = held_before;
                assert_eq!(held.insert(one.clone()), &one);
                assert_eq!(held.take(), Some(one.clone()));
                assert!(held.is_none());
                assert_eq!(held.get_or_insert_with(|| other.clone()), &other);
                assert_eq!(held.as_option(), Some(&other));
            }
        }

        holds(7u8, 9);
        holds(7u16, 9);
        holds(7u64, 9);
        holds((7u8, 9u64), (1, 2));
        holds([7u8; 41], [9; 41]);
        holds("kept", "replaced");
        holds(Maybe::some(7u8), Maybe::none());
        holds((), ());
    }

    /// A `Maybe` owns what its value owns and nothing more: of a value that
    /// needs no drop it needs none, so a view holding one is dropped as the
    /// borrows it holds are, after the frame they borrow has ended.
    #[test]
    fn a_maybe_needs_a_drop_exactly_where_its_value_does() {
        use super::FrameText;
        use core::mem::needs_drop;

        assert!(!needs_drop::<Maybe<u32>>());
        assert!(!needs_drop::<Maybe<&'static [u8]>>());
        assert!(!needs_drop::<Maybe<FrameText<'static>>>());
        assert!(needs_drop::<Maybe<Counted<'static>>>());
        #[cfg(feature = "alloc")]
        {
            assert!(needs_drop::<Maybe<alloc::vec::Vec<u8>>>());
        }
    }

    /// The layout a table states of a `Maybe`, whatever its value: its flag
    /// first, `0` absent and `1` present, its value `VALUE_OFFSET` past it,
    /// and the size and alignment of a `#[repr(C)]` struct of a `bool` and
    /// the value's place, which is how the walker writes and reads it.
    #[test]
    fn a_maybe_is_laid_out_as_its_flag_then_its_value() {
        use super::FrameText;
        use core::mem::{align_of, offset_of, size_of, MaybeUninit};

        #[allow(dead_code, reason = "only its layout is read")]
        #[repr(C)]
        struct Stated<T> {
            present: bool,
            value: MaybeUninit<T>,
        }

        fn flag<T>(held: &Maybe<T>) -> u8 {
            // SAFETY: the flag is the first byte of a `Maybe`, always set.
            unsafe { (held as *const Maybe<T>).cast::<u8>().read() }
        }

        fn holds<T>(value: T) {
            assert_eq!(size_of::<Maybe<T>>(), size_of::<Stated<T>>());
            assert_eq!(align_of::<Maybe<T>>(), align_of::<Stated<T>>());
            assert_eq!(Maybe::<T>::VALUE_OFFSET, offset_of!(Stated<T>, value));
            assert_eq!(flag(&Maybe::<T>::none()), 0);
            let present = Maybe::some(value);
            assert_eq!(flag(&present), 1);
            assert_eq!(
                present.as_option().map(|value| value as *const T as usize),
                Some(&present as *const Maybe<T> as usize + Maybe::<T>::VALUE_OFFSET),
                "the value is not VALUE_OFFSET past the flag"
            );
        }

        holds(7u8);
        holds(7u16);
        holds(7u64);
        holds((1u8, 2u32));
        holds([0u8; 0]);
        holds([0u64; 0]);
        holds(FrameText::new("abc"));
    }

    /// A byte string and a text are held as the list of their bytes at their
    /// storage, of their `N`, which is how their types are laid out and how
    /// the walker writes and reads them.
    #[test]
    fn a_string_is_held_as_the_list_of_its_bytes() {
        use super::{FrameBytes, FrameText, StatedContainer, StatedString};
        use crate::bounded::Bounded;
        use core::alloc::Layout;
        use sce_portable_bytes::{raw, BoundedList, Inline, SceString};

        let inline = <BoundedList<u8, 8, Inline> as StatedContainer>::HELD;
        assert_eq!(
            <BoundedList<u8, 8, Inline> as StatedString>::HELD.list(),
            inline
        );
        assert_eq!(<SceString<8, Inline> as StatedString>::HELD.list(), inline);
        assert_eq!(
            raw::inline_layout(Layout::new::<u8>(), 8),
            Some(Layout::new::<SceString<8, Inline>>()),
            "a text at the inline storage is laid out as the list of its bytes"
        );
        let lent = <FrameBytes<'static> as StatedContainer>::HELD;
        assert_eq!(<FrameBytes<'static> as StatedString>::HELD.list(), lent);
        assert_eq!(<FrameText<'static> as StatedString>::HELD.list(), lent);
        assert_eq!(
            <Bounded<FrameText<'static>, 6, 1> as StatedString>::HELD.list(),
            lent
        );
        assert_eq!(
            Layout::new::<FrameText<'static>>(),
            Layout::new::<FrameBytes<'static>>(),
            "a text of a frame is laid out as its bytes"
        );
        #[cfg(feature = "alloc")]
        {
            use sce_portable_bytes::Heap;
            let heap = <BoundedList<u8, 8, Heap> as StatedContainer>::HELD;
            assert_eq!(
                <BoundedList<u8, 8, Heap> as StatedString>::HELD.list(),
                heap
            );
            assert_eq!(<SceString<8, Heap> as StatedString>::HELD.list(), heap);
        }
    }

    /// A text run is laid out as the run of bytes it is, its slices the
    /// pieces' own bytes where they lie, so the place of a run a codec's parts
    /// hold reads it as one (docs/adr/0180, amendment of 2026-12-17).
    #[test]
    fn a_text_run_is_laid_out_as_the_run_of_its_pieces_bytes() {
        use super::{FrameRun, FrameText, FrameTextRun};
        use crate::bounded::Bounded;
        use core::alloc::Layout;

        assert_eq!(
            Layout::new::<FrameTextRun<'static>>(),
            Layout::new::<FrameRun<'static>>()
        );
        assert_eq!(
            Layout::new::<Bounded<FrameTextRun<'static>, 6, 1>>(),
            Layout::new::<FrameRun<'static>>()
        );
        let pieces = [FrameText::new("ns/"), FrameText::new("key")];
        let run = FrameTextRun::new(&pieces);
        let slices = run.as_run().pieces().expect("a text run is laid out");
        assert_eq!(slices.len(), 2);
        assert!(core::ptr::eq(
            slices[0].as_slice().as_ptr(),
            pieces[0].as_str().as_ptr()
        ));
        assert_eq!(slices[1].as_slice(), b"key");
        assert!(core::ptr::eq(run.pieces().as_ptr(), pieces.as_ptr()));
        assert_eq!(run.len(), 6);
        assert!(FrameTextRun::empty().is_empty());
    }
}
