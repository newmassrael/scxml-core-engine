// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The safe face of the interpreter (docs/adr/0180, D3): the entry points a
//! type that has a table is read and written through, the sink adapter that
//! hands the one encoder any sink, and the hook a read shows a chain's entries
//! to.
//!
//! Each entry point is generic over the type and `#[inline(always)]`, a few
//! instructions around one call of the walker, which is generic over nothing;
//! a generated method of a table codec is one call of an entry point, so no
//! symbol of a table codec's own is left in an image.

use core::marker::PhantomData;
use core::mem::MaybeUninit;
use core::ptr::NonNull;

use super::layout::{TableLayout, TableType};
use super::rows::TableKey;
use super::walker::{self, SetFlag};
use crate::chain::ChainBodies;
use crate::codec::{ByteSink, CodecError, SceSink, SinkRefused};
use crate::reader::SceReader;
use crate::records::{AdmissionSet, ChainHook, ChainSite, EntryRefused, Refusal};

/// What a read shows each entry of a chain to, object safe so the one decoder
/// takes any (docs/adr/0180, D3): the chain's site, the bytes the entry
/// occupies in the frame and the entry as the read decoded it, whose typed
/// reading [`ShownEntry::as_view`] checks. An `Err` refuses the frame there,
/// its verdict `ChainEntryRefused`.
///
/// It reads besides the bodies of the known identities of the chains the read
/// judges ([`Self::read_body`]): the code that knows each body's type is the
/// hook's, the generated `{Codec}TableHook` of a view whose chains read one,
/// so the walker, generic over nothing, reads none itself (docs/adr/0225, D7,
/// amendment of 2026-12-20).
pub trait TableHook<'f> {
    /// Admit or refuse one entry of the chain `site`.
    fn entry(
        &mut self,
        site: ChainSite,
        bytes: &'f [u8],
        entry: ShownEntry<'_, 'f>,
    ) -> Result<(), EntryRefused>;

    /// Read the body of the entry of the identity `id`, whole, of the chain at
    /// `site` (`entry_of`), which occupies `entry`, whose identity has the rank
    /// `rank` among those the chain's document states and which its admission
    /// showed, as `set` judges it, and show its view to the hook:
    /// [`ChainBodies::read_ranked`] of the bodies of the chain's entry codec, at
    /// the chain's numbers. The walker asks it once of each such entry, before
    /// the entry is shown ([`Self::entry`]); `Err` is the entry's refusal.
    ///
    /// A hook of a table none of whose chains reads a body by a codec reads
    /// none, as the hook of an owned read and of the read of a list's entries
    /// again to write them, whose frame was judged when it was read
    /// ([`NoHook`]); the generated hook of a codec one of whose chains does
    /// answers by that chain's bodies.
    fn read_body(
        &mut self,
        _reader: &mut SceReader<'f>,
        _entry_of: (&'static ChainSite, u64),
        _set: &AdmissionSet,
        _rank: u32,
        _entry: &'f [u8],
    ) -> Result<(), Refusal> {
        Ok(())
    }
}

/// The hook of a read with none: every entry admitted. It reads no body: it
/// is the hook of an owned read, whose chains no admission judges, and of the
/// read of a list's entries again to write them, whose frame was judged when
/// it was read.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NoHook;

impl<'f> TableHook<'f> for NoHook {
    fn entry(
        &mut self,
        _site: ChainSite,
        _bytes: &'f [u8],
        _entry: ShownEntry<'_, 'f>,
    ) -> Result<(), EntryRefused> {
        Ok(())
    }
}

/// A marker that holds `'f` invariant: an entry's borrows of the frame are
/// neither lengthened nor shortened by a coercion of the entry that lends them.
type FrameInvariant<'f> = fn(&'f ()) -> &'f ();

/// An entry a hook is shown: a value of the type whose table's key it carries,
/// borrowed for `'e`, whose borrows of the frame live for `'f`.
#[derive(Clone, Copy)]
pub struct ShownEntry<'e, 'f> {
    key: &'static TableKey,
    value: NonNull<u8>,
    lent: PhantomData<(&'e (), FrameInvariant<'f>)>,
}

impl<'e, 'f> ShownEntry<'e, 'f> {
    /// The entry `entry`, shown as its table's key says it is.
    pub fn of<E: TableLayout<'f>>(entry: &'e E) -> Self {
        Self {
            key: E::TABLE.key(),
            value: NonNull::from(entry).cast(),
            lent: PhantomData,
        }
    }

    /// The entry at `value`, of the type whose table's key is `key`: what the
    /// walker shows a hook of an entry of a chain it has read (docs/adr/0180,
    /// D4).
    ///
    /// # Safety
    ///
    /// `value` is an initialised value of the type `key` names, live and not
    /// written for `'e`, whose borrows of the frame live for `'f`.
    pub(crate) unsafe fn at(key: &'static TableKey, value: NonNull<u8>) -> Self {
        Self {
            key,
            value,
            lent: PhantomData,
        }
    }

    /// The key of the entry's type.
    pub fn key(&self) -> &'static TableKey {
        self.key
    }

    /// The entry as an `E`, where `E`'s table's key is the entry's: the cast a
    /// hook makes is checked against the key, not trusted. `None` for an entry
    /// of another type. Borrowed for as long as the entry is shown; what a hook
    /// keeps past the call is the entry's bytes, lent for `'f`.
    pub fn as_view<E: TableLayout<'f>>(&self) -> Option<&E> {
        if E::TABLE.key() != self.key {
            return None;
        }
        // SAFETY: a key names one type, the one the generator stated it for
        // (its document's digest, its codec's name and its form), and the
        // entry is a value of the type whose key it carries, borrowed for
        // `'e`, which outlives this borrow of the entry, and whose frame lives
        // for `'f`.
        Some(unsafe { self.value.cast::<E>().as_ref() })
    }
}

/// A [`TableHook`] that shows a typed [`ChainHook`] each entry of type `E`:
/// the hook a read takes from a consumer's typed one, one instance per hook
/// type and entry type, as a printed read asks one impl of a hook per entry
/// type it shows. An entry of another type is admitted, as `()` admits it.
/// The bodies of the known identities of the chains it is shown are read by
/// `B` ([`ChainBodies`]) at the numbers it holds by rank, and their views shown
/// to the typed hook: `()`, of [`Self::new`], reads none, as a chain none of
/// whose bodies a codec reads asks; [`Self::reading`] names the bodies of the
/// entry codec of a chain that reads them, and the chain's numbers.
pub struct ChainHookOf<'h, H, E, B = ()> {
    hook: &'h mut H,
    /// The number of the codec `B` reads the body of each rank by.
    numbers: &'static [u8],
    entry: PhantomData<fn(&E) -> B>,
}

impl<'h, H, E> ChainHookOf<'h, H, E> {
    /// The table hook of `hook`, which reads no body.
    pub fn new(hook: &'h mut H) -> Self {
        Self {
            hook,
            numbers: &[],
            entry: PhantomData,
        }
    }
}

impl<'h, H, E, B> ChainHookOf<'h, H, E, B> {
    /// This table hook, the bodies of the chains it is shown read by `C`, the
    /// body of each rank at the number `numbers` holds for it
    /// ([`crate::codec::AdmitsReading::new`]).
    pub fn reading<C>(self, numbers: &'static [u8]) -> ChainHookOf<'h, H, E, C> {
        ChainHookOf {
            hook: self.hook,
            numbers,
            entry: PhantomData,
        }
    }
}

impl<'f, H, E, B> TableHook<'f> for ChainHookOf<'_, H, E, B>
where
    H: ChainHook<'f, E>,
    E: TableLayout<'f>,
    B: ChainBodies<'f, H>,
{
    fn entry(
        &mut self,
        site: ChainSite,
        bytes: &'f [u8],
        entry: ShownEntry<'_, 'f>,
    ) -> Result<(), EntryRefused> {
        match entry.as_view::<E>() {
            Some(typed) => self.hook.entry(site, typed, bytes),
            None => Ok(()),
        }
    }

    fn read_body(
        &mut self,
        reader: &mut SceReader<'f>,
        entry_of: (&'static ChainSite, u64),
        set: &AdmissionSet,
        rank: u32,
        entry: &'f [u8],
    ) -> Result<(), Refusal> {
        B::read_ranked(
            reader,
            self.hook,
            set,
            entry_of,
            (self.numbers, rank),
            entry,
        )
    }
}

/// Any sink `K`, presented as the one face a body made once for every sink
/// writes through, a `ByteSink` (docs/adr/0228): the one encoder of every
/// table (docs/adr/0180, D3) and the write of a run's slices. Where `K`
/// refuses a write with an error of its own, the error is kept aside and the
/// body is answered a refusal of no type of its own (`SinkRefused`), which ends
/// it, and the entry point hands the error kept back to its caller.
///
/// The refusal is sticky: the error kept is the first `K` refused with, and
/// every write after it is refused here without being handed to `K`. So
/// whatever a body does once it is refused, `K` is handed no write after the
/// one it refused, and what the entry point answers is that write's error, as
/// a write of `K` in place answers it, which returns at its first refusal.
/// One instance per sink type an image writes into; each body is one, and its
/// one slot is the one write of `K` the image links for it.
pub(crate) struct ErasedSink<'k, K: SceSink + ?Sized> {
    sink: &'k mut K,
    kept: Option<K::Error>,
}

impl<'k, K: SceSink + ?Sized> ErasedSink<'k, K> {
    /// The sink `sink`, presented to the body.
    pub(crate) fn new(sink: &'k mut K) -> Self {
        Self { sink, kept: None }
    }

    /// The error `K` refused a write with, where it refused one.
    pub(crate) fn into_kept(self) -> Option<K::Error> {
        self.kept
    }

    /// What the writes made through this sink answer the caller of `K`: the
    /// error `K` refused the first of them with, or that `K` took them all.
    /// Read once the body has returned; what the body itself answered only
    /// ended it.
    pub(crate) fn into_result(self) -> Result<(), K::Error> {
        match self.kept {
            Some(refused) => Err(refused),
            None => Ok(()),
        }
    }

    /// Whether `write`, a write of `K`, is refused: by `K`, whose error is
    /// kept, or by an error kept before it, in which case `K` is not handed
    /// the write.
    #[inline(always)]
    fn refuses(&mut self, write: impl FnOnce(&mut K) -> Result<(), K::Error>) -> bool {
        if self.kept.is_some() {
            return true;
        }
        match write(&mut *self.sink) {
            Ok(()) => false,
            Err(refused) => {
                self.kept = Some(refused);
                true
            }
        }
    }
}

/// The face a body made once for every sink takes `K` by (docs/adr/0228):
/// the one slot of its table, the write of bytes.
impl<K: SceSink + ?Sized> ByteSink for ErasedSink<'_, K> {
    fn put_bytes(&mut self, bytes: &[u8]) -> Result<(), SinkRefused> {
        if self.refuses(|sink| sink.write_bytes(bytes)) {
            Err(SinkRefused)
        } else {
            Ok(())
        }
    }
}

/// Read a `T` from `reader`, made where the call puts it: every read total, the
/// first refusal recorded in the reader the frame's verdict (docs/adr/0128).
#[inline(always)]
pub fn read<'f, T: TableLayout<'f>>(reader: &mut SceReader<'f>) -> T {
    read_hooked(reader, &mut NoHook)
}

/// [`read`], every chain the read reaches shown to `hook`.
#[inline(always)]
pub fn read_hooked<'f, T: TableLayout<'f>>(
    reader: &mut SceReader<'f>,
    hook: &mut dyn TableHook<'f>,
) -> T {
    read_handed(reader, &[], hook)
}

/// [`read_hooked`] of a codec its caller hands `inputs`, in the order the
/// codec declares them: a body whose caller's tag dispatches it, handed the
/// tag (docs/adr/0180, D3).
#[inline(always)]
pub fn read_handed<'f, T: TableLayout<'f>>(
    reader: &mut SceReader<'f>,
    inputs: &[u64],
    hook: &mut dyn TableHook<'f>,
) -> T {
    let () = T::LAID_OUT;
    const {
        assert!(
            T::TABLE.decodable(),
            "a type a frame is read into holds no lent list"
        )
    };
    let mut value = MaybeUninit::<T>::uninit();
    // SAFETY: `T::TABLE` states `T` (`TableType`'s contract, its size and
    // alignment checked by `LAID_OUT`), and the place is a `T`'s, uninitialised;
    // the decoder writes every field of it on every path, so it is a `T` once
    // the decoder returns, and the borrows it writes are of `reader`'s `'f`.
    unsafe {
        walker::decode(
            T::TABLE,
            reader,
            NonNull::from(&mut value).cast(),
            inputs,
            hook,
        );
        value.assume_init()
    }
}

/// Read `value` over from `reader` (docs/adr/0175): the value held before is
/// dropped in place first, and the read writes every field again. Where an
/// unwind leaves the walker, the process aborts rather than leave the caller a
/// value it has dropped; the walker holds no operation that unwinds, so this
/// is the drop of a field, which no stated place has.
#[inline(always)]
pub fn read_in_place<'f, T: TableLayout<'f>>(reader: &mut SceReader<'f>, value: &mut T) {
    read_in_place_handed(reader, value, &[]);
}

/// [`read_in_place`] of a codec its caller hands `inputs`, as
/// [`read_handed`] reads one.
#[inline(always)]
pub fn read_in_place_handed<'f, T: TableLayout<'f>>(
    reader: &mut SceReader<'f>,
    value: &mut T,
    inputs: &[u64],
) {
    let () = T::LAID_OUT;
    const {
        assert!(
            T::TABLE.decodable(),
            "a type a frame is read into holds no lent list"
        )
    };
    let place = NonNull::from(value);
    let guard = AbortOnUnwind;
    // SAFETY: `place` is a live `T`, borrowed uniquely, dropped once here; the
    // decoder then writes every field of it on every path, so it is a `T` again
    // when this returns, and nothing reads it between.
    unsafe {
        core::ptr::drop_in_place(place.as_ptr());
        walker::decode(T::TABLE, reader, place.cast(), inputs, &mut NoHook);
    }
    core::mem::forget(guard);
}

/// What [`read_in_place`] holds while the value it reads over is dropped: its
/// drop runs only on an unwind, and panics there, which an unwind turns into an
/// abort.
struct AbortOnUnwind;

impl Drop for AbortOnUnwind {
    #[allow(
        clippy::panic,
        reason = "a panic in a drop during an unwind aborts, which a value read over in place must"
    )]
    fn drop(&mut self) {
        panic!("a value read over in place was left dropped by an unwind; aborting");
    }
}

/// Write `value` into `sink`: every refusal the encode states is made before
/// the first byte, so a refused value leaves the sink untouched (docs/adr/0065);
/// a refusal of the sink's own is handed back as the `CodecError` it converts
/// to.
#[inline(always)]
pub fn write<T, K>(value: &T, sink: &mut K) -> Result<(), CodecError>
where
    T: TableType,
    K: SceSink,
    CodecError: From<K::Error>,
{
    write_setting(value, sink, &[])
}

/// [`write`] with each flag of `set` set or cleared in place of what `value`
/// holds: the write of a table codec's value a printed parent writes as an
/// entry of a chain, which sets the flag that says another entry follows
/// (docs/adr/0065 §6 R7) as a chain a table states does.
#[doc(hidden)]
#[inline(always)]
pub fn write_setting<T, K>(
    value: &T,
    sink: &mut K,
    set: &[Option<SetFlag>],
) -> Result<(), CodecError>
where
    T: TableType,
    K: SceSink,
    CodecError: From<K::Error>,
{
    let () = T::LAID_OUT;
    let mut erased = ErasedSink::new(sink);
    // SAFETY: `T::TABLE` states `T`, and `value` is a `T`, which the encoder
    // reads and does not write.
    let written =
        unsafe { walker::encode(T::TABLE, NonNull::from(value).cast(), set, &mut erased) };
    match (written, erased.into_kept()) {
        (Err(_), Some(refused)) => Err(CodecError::from(refused)),
        (written, _) => written,
    }
}

/// Write `value`, of a codec whose encode refuses no value, into `sink`: as
/// [`write()`], every value of such a codec having a frame (docs/adr/0065), so
/// the one error is the sink's own, handed back as `K` raised it. What a
/// generated `encode` of such a codec is one call of, its signature the
/// printed one's.
///
/// # Panics
///
/// Where the encode refuses the value, which the generator calls this for no
/// codec whose plan states a refusal: a refusal here is a table that
/// disagrees with its codec's plan, not a value the caller could have made
/// otherwise.
#[inline(always)]
pub fn write_total<T, K>(value: &T, sink: &mut K) -> Result<(), K::Error>
where
    T: TableType,
    K: SceSink,
{
    write_total_setting(value, sink, &[])
}

/// [`write_total`] with each flag of `set` set or cleared in place of what
/// `value` holds, as [`write_setting`] is [`write`] with them.
///
/// # Panics
///
/// As [`write_total`]'s.
#[doc(hidden)]
#[inline(always)]
pub fn write_total_setting<T, K>(
    value: &T,
    sink: &mut K,
    set: &[Option<SetFlag>],
) -> Result<(), K::Error>
where
    T: TableType,
    K: SceSink,
{
    let () = T::LAID_OUT;
    let mut erased = ErasedSink::new(sink);
    // SAFETY: as `write_setting`'s.
    let written =
        unsafe { walker::encode(T::TABLE, NonNull::from(value).cast(), set, &mut erased) };
    match (written, erased.into_kept()) {
        (Ok(()), _) => Ok(()),
        (Err(_), Some(refused)) => Err(refused),
        (Err(refusal), None) => refused_total(refusal),
    }
}

/// The end of [`write_total`] where a total encode refused a value.
#[cold]
#[inline(never)]
#[allow(
    clippy::panic,
    reason = "a total codec's table that refuses a value disagrees with its plan, which no caller can answer"
)]
fn refused_total(refusal: CodecError) -> ! {
    panic!("the table of a codec whose encode refuses no value refused one: {refusal:?}");
}

/// The bytes `value` is written as, or the refusal its encode makes, with
/// nothing written anywhere.
#[inline(always)]
pub fn measure<T: TableType>(value: &T) -> Result<usize, CodecError> {
    measure_setting(value, &[])
}

/// [`measure`] with each flag of `set` set or cleared in place of what
/// `value` holds, as [`write_setting`] writes it.
#[doc(hidden)]
#[inline(always)]
pub fn measure_setting<T: TableType>(
    value: &T,
    set: &[Option<SetFlag>],
) -> Result<usize, CodecError> {
    let () = T::LAID_OUT;
    // SAFETY: as `write_setting`'s.
    unsafe { walker::measure(T::TABLE, NonNull::from(value).cast(), set) }
}
