// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The one decoder and the one encoder of every codec a table states
//! (docs/adr/0180, D3): `#[inline(never)]`, generic over nothing, one body each
//! in an image, private to the runtime. A value is addressed by the offsets its
//! table states and written only through places whose representation the
//! language, this runtime or `sce-portable-bytes` states.
//!
//! What makes each write sound, and what discharges it:
//!
//! - every offset, size and alignment is the type's: [`super::CodecTable::new`]
//!   and [`super::TableType`]'s contract;
//! - each value written is valid for its place: an integer of its width, a
//!   `bool` as 0 or 1, an enum only after its test against the declared set, a
//!   `Maybe`'s value only where its flag is set, a text only after its UTF-8
//!   test, a container only through the functions of its owner
//!   (`sce_portable_bytes::raw`);
//! - the value is initialised when [`decode`] returns: every read is total
//!   (docs/adr/0128), and every row's place is written on every path, a row past
//!   a refusal with the value a total read answers;
//! - a partly read value leaks nothing: a list's entry is read into the
//!   container's next spare slot and counted only once its read is whole, and
//!   one whose read recorded a refusal is dropped in its slot, by its table,
//!   before the count moves;
//! - no unwind leaves a place uninitialised: nothing here panics, its
//!   arithmetic checked and its slices read by `get`, which the lints below
//!   hold, and an allocator's failure is `handle_alloc_error`, which does not
//!   return;
//! - [`encode`] writes nothing through the value it is handed.

#![deny(
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::unwrap_used
)]

use core::alloc::Layout;
use core::mem::MaybeUninit;
use core::ptr::NonNull;

use sce_portable_bytes::raw;

use super::entry::{NoHook, ShownEntry, TableHook};
use super::layout::{FrameBytes, FrameRun, FrameText, RunForm};
use super::rows::{
    headed_rest_at, ArmBody, Bound, CodecRow, CodecTable, Count, DerivedFrom, Form, Held, HeldArm,
    Order, Otherwise, Presence, Scalar, StringHeld, VariantRows, KEPT_NUMBERS, SHOWN_ENTRY_ALIGN,
    SHOWN_ENTRY_BYTES, SPAN_ARGS_AT, SPAN_COUNT_AT,
};
use super::{Bits, ChainTable, Gate, Source, ROW_INPUTS};
use crate::bounded::write_walked;
use crate::chain::{ChainAdmit, ChainEnd, ChainScanTable, EntryAdmitted, KeptPlaces, RuleScan};
use crate::codec::{
    put_quic_varint, put_vle, widen_usize, ByteSink, CodecError, SinkRefused, QUIC_VARINT_MAX,
};
use crate::reader::SceReader;
use crate::records::{show_entry, ChainHook, ChainSite, EntryRefused};

/// The numbers a table's rows keep for the rows after them.
type Kept = [u64; KEPT_NUMBERS];

/// The numbers a row hands the body it reads or writes.
type Handed = [u64; ROW_INPUTS];

/// The layout of a byte: the element of a byte string and of a text.
const BYTE: Layout = Layout::new::<u8>();

/// The numbers a row reads: those kept before it, and the table's inputs.
#[derive(Clone, Copy)]
struct Numbers<'n> {
    kept: &'n Kept,
    inputs: &'n [u64],
}

impl Numbers<'_> {
    /// The number `bits` reads: zero for a slot or an input that holds none.
    fn of(self, bits: Bits) -> u64 {
        let number = match bits.from {
            Source::Row(slot) => self.kept.get(usize::from(slot)).copied().unwrap_or(0),
            Source::Input(input) => self.inputs.get(usize::from(input)).copied().unwrap_or(0),
        };
        number.checked_shr(u32::from(bits.shift)).unwrap_or(0) & bits.mask
    }

    /// Whether `gate` is open.
    fn open(self, gate: Gate) -> bool {
        match gate {
            Gate::Always => true,
            Gate::Set(bits) => self.of(bits) != 0,
            Gate::Clear(bits) => self.of(bits) == 0,
            Gate::Any(clauses) => clauses.iter().any(|clause| self.open(*clause)),
        }
    }

    /// The numbers `wanted` names, handed to a body.
    fn hand(self, wanted: &[Bits]) -> Handed {
        let mut handed = [0u64; ROW_INPUTS];
        for (slot, bits) in handed.iter_mut().zip(wanted) {
            *slot = self.of(*bits);
        }
        handed
    }
}

/// Keep `number` at the slot `row` keeps its number at, if it keeps one.
fn keep(kept: &mut Kept, row: &CodecRow, number: u64) {
    if let Some(slot) = row.keep.and_then(|slot| kept.get_mut(usize::from(slot))) {
        *slot = number;
    }
}

/// The place `by` bytes past `base`.
///
/// # Safety
///
/// The place is inside the value or the storage `base` addresses.
unsafe fn offset(base: NonNull<u8>, by: usize) -> NonNull<u8> {
    // SAFETY: the caller's contract; a place inside a value is not null.
    unsafe { NonNull::new_unchecked(base.as_ptr().add(by)) }
}

/// The entry at `index` of a run whose first entry is `first`, of entries of
/// `element`'s layout.
///
/// # Safety
///
/// `index` is below the run's count.
unsafe fn entry_at(first: NonNull<u8>, element: Layout, index: usize) -> Option<NonNull<u8>> {
    let by = element.size().checked_mul(index)?;
    // SAFETY: the caller's contract puts the entry inside the run.
    Some(unsafe { offset(first, by) })
}

/// The most a number of `width` bits holds.
fn most_of(width: u32) -> u64 {
    u64::MAX
        .checked_shr(64u32.saturating_sub(width))
        .unwrap_or(0)
}

/// `number` plus `plus`; `None` below zero or past a number.
fn add_plus(number: u64, plus: i8) -> Option<u64> {
    let by = u64::from(plus.unsigned_abs());
    if plus >= 0 {
        number.checked_add(by)
    } else {
        number.checked_sub(by)
    }
}

/// The number a count of `count` is written as where the count is the number
/// plus `plus`; `None` where that number would be below zero.
fn less_plus(count: u64, plus: i8) -> Option<u64> {
    let by = u64::from(plus.unsigned_abs());
    if plus >= 0 {
        count.checked_sub(by)
    } else {
        count.checked_add(by)
    }
}

/// What a count adds to the number it is read off.
fn plus_of(count: Count) -> i8 {
    match count {
        Count::Kept { plus, .. } => plus,
        Count::Prefix { .. } | Count::Fixed(_) | Count::Rest => 0,
    }
}

/// Whether an order is the most significant byte first.
fn big_first(order: Order) -> bool {
    match order {
        Order::Big => true,
        Order::Little => false,
        Order::Native => cfg!(target_endian = "big"),
    }
}

/// `number`'s low `bits` bits as a two's complement number, sign-extended.
fn sign_extend(number: u64, bits: u32) -> u64 {
    let unused = 64u32.saturating_sub(bits);
    (number.wrapping_shl(unused) as i64).wrapping_shr(unused) as u64
}

/// The place of a list, a byte string or a text, its storage and its
/// elements' layout: what the functions of its storage take.
#[derive(Clone, Copy)]
struct ListPlace {
    place: NonNull<u8>,
    held: Held,
    element: Layout,
}

impl ListPlace {
    /// Write the empty container at the place, whatever was there; of a list
    /// a view reads that holds its first entry apart ([`Held::Headed`]), the
    /// list after it, the first entry written by the list's read.
    ///
    /// # Safety
    ///
    /// The place is a container's, of the storage `held` says, holding
    /// nothing that needs a drop.
    unsafe fn init(self) {
        // SAFETY: the caller's contract.
        unsafe {
            match self.held {
                Held::Frame => self
                    .place
                    .cast::<FrameBytes<'static>>()
                    .as_ptr()
                    .write(FrameBytes::empty()),
                Held::Inline { .. } => raw::inline_init(self.place),
                #[cfg(feature = "alloc")]
                Held::Heap { .. } => raw::heap_init(self.place, self.element),
                Held::Span { .. } | Held::Headed { .. } => {
                    if let Some((run, args)) = self.run() {
                        write_span(run, &[], 0, &[0; ROW_INPUTS], args);
                    }
                }
            }
        }
    }

    /// The slot past the container's elements, where it holds fewer than its
    /// storage holds; `None` for a lent run, which is not written.
    ///
    /// # Safety
    ///
    /// The place is an initialised container of its storage.
    unsafe fn spare(self) -> Option<NonNull<u8>> {
        // SAFETY: the caller's contract.
        unsafe {
            match self.held {
                Held::Frame | Held::Span { .. } | Held::Headed { .. } => None,
                Held::Inline { capacity } => raw::inline_spare(self.place, self.element, capacity),
                #[cfg(feature = "alloc")]
                Held::Heap { capacity } => raw::heap_spare(self.place, self.element, capacity),
            }
        }
    }

    /// Count the slot [`Self::spare`] answered.
    ///
    /// # Safety
    ///
    /// The slot holds a valid element.
    unsafe fn commit(self) {
        // SAFETY: the caller's contract.
        unsafe {
            match self.held {
                Held::Frame | Held::Span { .. } | Held::Headed { .. } => {}
                Held::Inline { .. } => raw::inline_commit(self.place),
                #[cfg(feature = "alloc")]
                Held::Heap { .. } => raw::heap_commit(self.place),
            }
        }
    }

    /// The container's first element and how many it holds in place: none for
    /// a list a view reads, whose entries lie in its run (its count is read by
    /// [`span_count`]), but the first entry of one that holds it apart
    /// ([`Held::Headed`]); [`Self::len`] counts them all.
    ///
    /// # Safety
    ///
    /// The place is an initialised container of its storage.
    unsafe fn entries(self) -> (NonNull<u8>, usize) {
        // SAFETY: the caller's contract; a lent run of any entry is laid out as
        // a run of bytes, a pointer and a count.
        unsafe {
            match self.held {
                Held::Frame => self
                    .place
                    .cast::<FrameBytes<'static>>()
                    .as_ptr()
                    .read()
                    .raw_parts(),
                Held::Inline { .. } => (
                    raw::inline_slots(self.place, self.element),
                    raw::inline_len(self.place),
                ),
                #[cfg(feature = "alloc")]
                Held::Heap { .. } => (raw::heap_slots(self.place), raw::heap_len(self.place)),
                Held::Span { .. } => (NonNull::dangling(), 0),
                Held::Headed { .. } => (self.place, 1),
            }
        }
    }

    /// How many entries the container holds: those it holds in place and
    /// those its run holds, where a view reads it.
    ///
    /// # Safety
    ///
    /// The place is an initialised container of its storage.
    unsafe fn len(self) -> u64 {
        // SAFETY: the caller's contract.
        unsafe {
            let held = widen_usize(self.entries().1);
            match self.run() {
                Some((run, _)) => held.saturating_add(u64::from(span_count(run))),
                None => held,
            }
        }
    }

    /// The first entry of a list a view reads that holds it apart
    /// ([`Held::Headed`]): the list's place; none for another container.
    fn head(self) -> Option<NonNull<u8>> {
        match self.held {
            Held::Headed { .. } => Some(self.place),
            _ => None,
        }
    }

    /// The run of a list a view reads, laid out as [`Held::Span`] is, and the
    /// values its walk starts with: the list itself, or the list after the
    /// first entry of one that holds it apart ([`Held::Headed`]); none for
    /// another container.
    ///
    /// # Safety
    ///
    /// The place is a container's, of the storage `held` says.
    unsafe fn run(self) -> Option<(NonNull<u8>, u8)> {
        match self.held {
            Held::Span { args } => Some((self.place, args)),
            // SAFETY: the caller's contract; the list after the first entry
            // lies inside the list at `headed_rest_at`, checked where the
            // list's type states its `Held`.
            Held::Headed { args, first } => Some((
                unsafe { offset(self.place, headed_rest_at(first, args)) },
                args,
            )),
            _ => None,
        }
    }

    /// Whether a view reads the list, whose entries lie in the frame.
    fn lent(self) -> bool {
        matches!(self.held, Held::Span { .. } | Held::Headed { .. })
    }

    /// Release what the container owns, its elements already dropped.
    ///
    /// # Safety
    ///
    /// The place is an initialised container whose elements are dropped or own
    /// nothing; it is not read again.
    unsafe fn release(self) {
        // SAFETY: the caller's contract.
        unsafe {
            match self.held {
                Held::Frame | Held::Span { .. } | Held::Headed { .. } => {}
                Held::Inline { .. } => raw::inline_forget(self.place),
                #[cfg(feature = "alloc")]
                Held::Heap { .. } => raw::heap_release(self.place, self.element),
            }
        }
    }
}

/// The place an entry read and not held is read into: [`SHOWN_ENTRY_BYTES`]
/// at [`SHOWN_ENTRY_ALIGN`].
#[repr(C, align(16))]
struct Spare([MaybeUninit<u8>; SHOWN_ENTRY_BYTES]);

const _: () = assert!(
    core::mem::align_of::<Spare>() == SHOWN_ENTRY_ALIGN
        && core::mem::size_of::<Spare>() == SHOWN_ENTRY_BYTES,
    "the place of an entry read and not held is SHOWN_ENTRY_BYTES at SHOWN_ENTRY_ALIGN"
);

/// Write the list a view reads ([`Held::Span`]) at `place`: the run `span`,
/// the count `count` and the first `args` of `carried`.
///
/// # Safety
///
/// `place` is valid for writes of a list a view reads whose walk starts with
/// `args` values, at most [`ROW_INPUTS`], and may borrow for `'f`.
unsafe fn write_span<'f>(
    place: NonNull<u8>,
    span: &'f [u8],
    count: u32,
    carried: &[u8; ROW_INPUTS],
    args: u8,
) {
    // SAFETY: the caller's contract; the run is first, the count at
    // `SPAN_COUNT_AT` and the values at `SPAN_ARGS_AT`, as `ListView` is laid
    // out (`#[repr(C)]`, checked where it states its `Held`).
    unsafe {
        place
            .cast::<FrameBytes<'f>>()
            .as_ptr()
            .write(FrameBytes::new(span));
        offset(place, SPAN_COUNT_AT)
            .cast::<u32>()
            .as_ptr()
            .write(count);
        let values = offset(place, SPAN_ARGS_AT);
        for (at, value) in carried.iter().take(usize::from(args)).enumerate() {
            offset(values, at).as_ptr().write(*value);
        }
    }
}

/// The count of the list a view reads at `place`.
///
/// # Safety
///
/// `place` is an initialised list a view reads.
unsafe fn span_count(place: NonNull<u8>) -> u32 {
    // SAFETY: the caller's contract; the count is at `SPAN_COUNT_AT`.
    unsafe { offset(place, SPAN_COUNT_AT).cast::<u32>().as_ptr().read() }
}

/// The run of the list a view reads at `place` and the values its walk
/// starts with, the first `args` of them, each widened to the number an entry
/// is handed.
///
/// # Safety
///
/// `place` is an initialised list a view reads whose walk starts with
/// `args` values, at most [`ROW_INPUTS`].
unsafe fn span_parts<'p>(place: NonNull<u8>, args: u8) -> (&'p [u8], Handed) {
    let mut carried: Handed = [0; ROW_INPUTS];
    // SAFETY: the caller's contract; the run is first and the values at
    // `SPAN_ARGS_AT`, and the run's bytes outlive the list that lends them.
    unsafe {
        let span = place.cast::<FrameBytes<'p>>().as_ptr().read().as_slice();
        let values = offset(place, SPAN_ARGS_AT);
        for (at, slot) in carried.iter_mut().take(usize::from(args)).enumerate() {
            *slot = u64::from(offset(values, at).as_ptr().read());
        }
        (span, carried)
    }
}

/// Read every row of `table` from `reader` into the value at `out`, the table
/// handed `inputs` and every chain it reaches shown to `hook`: the read of
/// every codec a table states, one function for every table (docs/adr/0180,
/// D3).
///
/// Every read is total (docs/adr/0128): the first refusal recorded in `reader`
/// is the frame's verdict, no row returns early, and a row past a refusal
/// stores the value a total read answers. Every place of the value is written
/// on every path, so it is initialised when this returns.
///
/// # Safety
///
/// `table` states the type of the value at `out` (`TableType`'s contract);
/// `out` is valid for writes of that type, aligned, and holds nothing that
/// needs a drop; every place the table lends from the frame may borrow for
/// `'f`.
#[inline(never)]
pub(crate) unsafe fn decode<'f>(
    table: &'static CodecTable,
    reader: &mut SceReader<'f>,
    out: NonNull<u8>,
    inputs: &[u64],
    hook: &mut dyn TableHook<'f>,
) {
    let mut kept: Kept = [0; KEPT_NUMBERS];
    for row in table.rows() {
        // A view keeps the entry of each identity its chain names in a field
        // of its own (docs/adr/0180, D6), which holds none until the chain's
        // read keeps one: an absent chain keeps none.
        if let Form::Chain {
            kept: Some(places), ..
        } = row.form
        {
            for entry in places.places {
                // SAFETY: `CodecTable::new` holds each kept place inside the
                // value, a `Maybe` whose flag is first.
                unsafe { offset(out, entry.at).cast::<bool>().as_ptr().write(false) };
            }
        }
        // SAFETY: the table states the value at `out`, so the row's offset is
        // inside it.
        let field = unsafe { offset(out, row.at) };
        let numbers = Numbers {
            kept: &kept,
            inputs,
        };
        let place = match row.presence {
            Presence::Always => field,
            Presence::Gated { gate, value_at } => {
                let present = numbers.open(gate);
                if row.form.holds_place() {
                    // SAFETY: a gated field's place is a `Maybe`, its flag
                    // first; its value is written below where the flag is set.
                    unsafe { field.cast::<bool>().as_ptr().write(present) };
                }
                if !present {
                    keep(&mut kept, row, 0);
                    continue;
                }
                // SAFETY: the `Maybe`'s value is `value_at` past its flag.
                unsafe { offset(field, value_at) }
            }
        };
        if row.pad != 0 {
            reader.advance(usize::try_from(row.pad).unwrap_or(usize::MAX));
        }
        // SAFETY: `place` is the row's place, of the kind its form writes, in
        // the value at `out`.
        let number = unsafe { decode_row(row.form, (out, place), reader, numbers, hook) };
        keep(&mut kept, row, number);
    }
}

/// Read one row's field into `place`, the row's place in the value at
/// `value`, answering the number the row keeps.
///
/// # Safety
///
/// `place` is the row's place, of the kind `form` writes, in the value at
/// `value`, as [`decode`]'s.
unsafe fn decode_row<'f>(
    form: Form,
    (value, place): (NonNull<u8>, NonNull<u8>),
    reader: &mut SceReader<'f>,
    numbers: Numbers<'_>,
    hook: &mut dyn TableHook<'f>,
) -> u64 {
    match form {
        Form::Fixed {
            bytes,
            order,
            signed,
            into,
        } => {
            let number = read_fixed(reader, bytes, order, signed);
            if let Some(scalar) = into {
                // SAFETY: the caller's contract.
                unsafe { store_scalar(place, scalar, number, reader) };
            }
            number
        }
        Form::Bits { of, into } => {
            let number = numbers.of(of);
            // SAFETY: the caller's contract.
            unsafe { store_scalar(place, into, number, reader) };
            number
        }
        Form::ZInt { bits, into } => {
            let number = read_zint(reader, bits);
            if let Some(scalar) = into {
                // SAFETY: the caller's contract.
                unsafe { store_scalar(place, scalar, number, reader) };
            }
            number
        }
        Form::QuicVarint { bits, into } => {
            let number = read_quic_varint(reader, bits);
            if let Some(scalar) = into {
                // SAFETY: the caller's contract.
                unsafe { store_scalar(place, scalar, number, reader) };
            }
            number
        }
        Form::Bytes { count, bound, held } => {
            let bytes = take_counted(reader, count, bound, numbers);
            // SAFETY: the caller's contract; the bytes are the frame's, of `'f`.
            unsafe { store_bytes(place, held, bytes, reader) };
            widen_usize(bytes.len())
        }
        Form::Text { count, bound, held } => {
            let bytes = take_counted(reader, count, bound, numbers);
            let text = match core::str::from_utf8(bytes) {
                Ok(text) => text,
                Err(_) => {
                    reader.fail(CodecError::InvalidUtf8);
                    ""
                }
            };
            // SAFETY: the caller's contract; the text is the frame's, of `'f`.
            unsafe { store_text(place, held, text, reader) };
            widen_usize(text.len())
        }
        // A run is held by a sender's parts alone, which no frame is read into
        // (`CodecTable::decodable`): its bytes are read past, and the place
        // holds the run of none, which cannot hold them.
        Form::Run { count, bound } => {
            let bytes = take_counted(reader, count, bound, numbers);
            // SAFETY: the caller's contract: the place is a run's.
            unsafe {
                place
                    .cast::<FrameRun<'_>>()
                    .as_ptr()
                    .write(FrameRun::empty())
            };
            reader.note_capacity();
            widen_usize(bytes.len())
        }
        Form::Nested {
            table,
            length,
            inputs: wanted,
        } => {
            let handed = numbers.hand(wanted);
            match length {
                None => {
                    // SAFETY: the caller's contract: the place is of the nested
                    // table's type.
                    unsafe { decode(table, reader, place, &handed, hook) };
                }
                Some(count) => {
                    let n = match count_of(count, reader, numbers) {
                        Some(n) => n,
                        None => {
                            reader.fail(CodecError::LengthOutOfRange);
                            0
                        }
                    };
                    reader.within(n, |body| {
                        // SAFETY: as above; the body is read within its length.
                        unsafe { decode(table, body, place, &handed, hook) }
                    });
                }
            }
            0
        }
        Form::List {
            entry,
            count,
            bound,
            held,
            inputs: wanted,
        } => {
            let list = ListPlace {
                place,
                held,
                element: entry.layout(),
            };
            let handed = numbers.hand(wanted);
            let said = match count {
                Count::Rest => None,
                count => Some(match count_of(count, reader, numbers) {
                    Some(n) if n <= bound.most => n,
                    Some(_) => {
                        reader.fail(CodecError::TooManyElements);
                        0
                    }
                    None => {
                        reader.fail(CodecError::LengthOutOfRange);
                        0
                    }
                }),
            };
            if list.lent() {
                // SAFETY: the caller's contract: the place is a list a view
                // reads of `entry`'s type.
                unsafe { decode_span(entry, list, said, bound, (reader, &handed, hook)) }
            } else {
                // SAFETY: the caller's contract: the place is a list of
                // `entry`'s type in the storage `held` says.
                unsafe { decode_list(entry, list, said, bound, (reader, &handed, hook)) }
            }
        }
        Form::Chain {
            scan,
            site,
            admit,
            kept,
            entry,
            held,
        } => {
            let list = ListPlace {
                place,
                held,
                element: entry.layout(),
            };
            let link = Link {
                scan,
                site,
                admit,
                kept,
                entry,
            };
            // SAFETY: the caller's contract: the place is a list of `entry`'s
            // type in the storage `held` says, in the value at `value`.
            unsafe { decode_chain(link, list, value, reader, hook) }
        }
        Form::Variant { tag, arms } => {
            let named = numbers.of(tag);
            // SAFETY: the caller's contract: the place is the enum `arms`
            // states.
            unsafe { decode_variant(arms, named, place, (reader, numbers, hook)) };
            named
        }
    }
}

/// A chain a table reads: its rule, the site its entries are shown to a hook
/// at, what it admits where its document states it, the places its view keeps
/// the entries of known identities in, and its entry's table.
#[derive(Clone, Copy)]
struct Link {
    scan: &'static ChainScanTable,
    site: &'static ChainSite,
    admit: Option<&'static ChainAdmit>,
    kept: Option<&'static KeptPlaces>,
    entry: &'static CodecTable,
}

impl Link {
    /// The chain's rule.
    fn chain(self) -> &'static ChainTable {
        self.scan.chain()
    }

    /// The number the carrier of the entry at `value` holds, the number the
    /// rule's ranges are bits of: the place of the row the rule names, a scalar
    /// every entry holds (`CodecTable::new`).
    ///
    /// # Safety
    ///
    /// `value` is an initialised value of the entry's type.
    unsafe fn carrier(self, value: NonNull<u8>) -> u64 {
        match self.entry.rows().get(usize::from(self.scan.carrier())) {
            // SAFETY: the caller's contract; the row's offset is inside the
            // entry, its place of the kind its form writes.
            Some(row) => unsafe { own_number(row.form, offset(value, row.at)) },
            None => 0,
        }
    }

    /// What a write of the entry at `index` of `len` sets on it: the flag that
    /// says another entry follows, on the carrier's row.
    fn chained(self, index: usize, len: usize) -> SetFlag {
        SetFlag {
            row: usize::from(self.scan.carrier()),
            flag: self.chain().continues(),
            set: index.saturating_add(1) < len,
        }
    }
}

/// A table's hook as the hook of the entries a chain shows it, so the one show
/// of an entry ([`show_entry`]) is the one every chain makes.
struct Shown<'h, 'f>(&'h mut dyn TableHook<'f>);

impl<'f> ChainHook<'f, ShownEntry<'_, 'f>> for Shown<'_, 'f> {
    fn entry(
        &mut self,
        site: ChainSite,
        entry: &ShownEntry<'_, 'f>,
        bytes: &'f [u8],
    ) -> Result<(), EntryRefused> {
        self.0.entry(site, bytes, *entry)
    }
}

/// Read the entries of a chain into `list` while its rule says another
/// follows (docs/adr/0180, D4), as the chain scan's rule decides
/// ([`RuleScan`]): each read into the container's spare slot and counted once
/// its read and its show are whole, one whose read recorded a refusal dropped
/// in its slot, uncounted, and one past what the container holds read into the
/// walker's frame and dropped there, the capacity noted (docs/adr/0077 §7).
/// A list a view reads ([`Held::Span`]) holds none: each entry is read into
/// the walker's frame, and the list is written as the frame's bytes from its
/// first entry and the count of the entries read whole; one that holds its
/// first entry apart ([`Held::Headed`]) reads that entry into its place, and
/// the list after it as the frame's bytes past it. A chain that reads no
/// entry into such a list, which is one entry or more, is refused as
/// `LengthOutOfRange`, its first entry the values a total read answers.
/// Each entry is shown to
/// `hook` as [`chain_entry`] shows it, judged by the chain's admission where
/// a view reads it, and kept in the field of `value`, the view the list is a
/// field of, that the admission names for its identity. Answers the count
/// read.
///
/// # Safety
///
/// `list.place` is a list of the entry's type in the storage `list.held`
/// says, valid for writes and holding nothing that needs a drop, a field of
/// the value at `value`, whose table the chain's row is of; the frame lives
/// for `'f`.
unsafe fn decode_chain<'f>(
    link: Link,
    list: ListPlace,
    value: NonNull<u8>,
    reader: &mut SceReader<'f>,
    hook: &mut dyn TableHook<'f>,
) -> u64 {
    // The chain's admission is a participant's rule, which a view's read
    // judges; the eager read of an owned value reads what the peer sent, as
    // an observer does (docs/adr/0173 decision 5).
    let link = Link {
        admit: link.admit.filter(|_| list.lent()),
        ..link
    };
    // SAFETY: the caller's contract.
    unsafe { list.init() };
    let mut rule = RuleScan::new(link.chain());
    let mut seen: u64 = 0;
    let mut read: u64 = 0;
    let mut another = rule.next(reader);
    if let Some(head) = list.head() {
        if another {
            // SAFETY: the caller's contract: the first entry's place is
            // uninitialised and of the entry's layout; the entry is written
            // whole, if with the values a total read answers.
            let carrier = unsafe { chain_entry(link, head, value, reader, hook, &mut seen) };
            if !reader.failed() {
                read = 1;
            }
            another = rule.after(reader, carrier);
        } else {
            reader.fail(CodecError::LengthOutOfRange);
            // SAFETY: as above; the failed frame writes the values a total
            // read answers.
            unsafe { decode(link.entry, reader, head, &[], &mut NoHook) };
        }
    }
    let span = reader.rest();
    while another {
        // SAFETY: the container was written empty above and holds only entries
        // read whole.
        let carrier = match unsafe { list.spare() } {
            Some(slot) => {
                // SAFETY: the slot is uninitialised and of the entry's layout.
                let carrier = unsafe { chain_entry(link, slot, value, reader, hook, &mut seen) };
                if reader.failed() {
                    // SAFETY: the entry was written whole, if with the values a
                    // total read answers, and is dropped once, uncounted.
                    unsafe { drop_value(link.entry, slot) };
                } else {
                    // SAFETY: the slot holds the entry just read.
                    unsafe { list.commit() };
                }
                carrier
            }
            None => {
                if !list.lent() {
                    reader.note_capacity();
                }
                let mut spare = Spare([MaybeUninit::uninit(); SHOWN_ENTRY_BYTES]);
                // The bytes are the whole of `Spare`, at its alignment.
                let at = NonNull::from(&mut spare.0).cast::<u8>();
                // SAFETY: `CodecTable::new` holds the entry of a chain held
                // below its depth, or of one a view reads, within the spare
                // place; the entry is written whole, then dropped once, and the
                // place is not read again.
                unsafe {
                    let carrier = chain_entry(link, at, value, reader, hook, &mut seen);
                    drop_value(link.entry, at);
                    carrier
                }
            }
        };
        if !reader.failed() {
            read = read.saturating_add(1);
        }
        another = rule.after(reader, carrier);
    }
    rule.close(reader);
    // SAFETY: the caller's contract; the run is the frame's, of `'f`.
    if let Some((run, args)) = unsafe { list.run() } {
        let after = read.saturating_sub(u64::from(list.head().is_some()));
        // SAFETY: as above.
        unsafe {
            write_span(
                run,
                span,
                u32::try_from(after).unwrap_or(u32::MAX),
                &[0; ROW_INPUTS],
                args,
            )
        };
    }
    read
}

/// Read one entry of the chain `link` into `slot` and show it to `hook`,
/// where the chain's admission, if its document states one, admits it by the
/// set `reader` carries (docs/adr/0173 decision 5, docs/adr/0229, D2): an
/// entry the admission refuses has its refusal recorded in the reader, and one
/// it reads past is not shown, and the body of one it shows of a known
/// identity a codec reads is read by `hook` (`TableHook::read_body`) before
/// it is shown, its refusal the entry's. An entry read whole of an identity the view keeps,
/// told by the rank the admission answered as it judged it (docs/adr/0229,
/// D8), is copied into its field of `value`, the view the chain is a field of,
/// over the one kept before it (docs/adr/0180, D6). Answers the entry's
/// carrier.
///
/// # Safety
///
/// `slot` is valid for writes of a value of the entry's type and holds
/// nothing that needs a drop; the entry is written whole when this returns.
/// `value` is the value whose table holds the chain's row.
unsafe fn chain_entry<'f>(
    link: Link,
    slot: NonNull<u8>,
    value: NonNull<u8>,
    reader: &mut SceReader<'f>,
    hook: &mut dyn TableHook<'f>,
    seen: &mut u64,
) -> u64 {
    let at = reader.mark();
    // SAFETY: the caller's contract; the entry is written whole.
    let carrier = unsafe {
        decode(link.entry, reader, slot, &[], hook);
        link.carrier(slot)
    };
    // Judged by the set the reader carries, an observer's carrying none
    // (docs/adr/0229, D2), before the hook is shown it.
    let admitted = match link.admit {
        Some(admit) => admit.admit(reader, link.site, carrier, seen),
        None => EntryAdmitted {
            shown: true,
            rank: None,
        },
    };
    if admitted.shown {
        // The body of a known identity a codec reads, read once by the hook's
        // read of the chain's bodies, which knows their types, and shown to it
        // before the entry (docs/adr/0225, D7, amendment of 2026-12-20).
        // A chain whose admission reads no body asks its hook nothing, one
        // test of the admission's place.
        if let Some(admit) = link.admit.filter(|admit| admit.reads_bodies()) {
            let bytes = reader.since(at);
            admit.read_known(
                reader,
                (link.site, carrier),
                admitted.rank,
                |reader, set, (place, id)| {
                    hook.read_body(reader, (link.site, id), set, place, bytes)
                },
            );
        }
        // SAFETY: the slot holds a value of the entry's type, read from the
        // frame of `'f`, live and not written while the hook is shown it.
        let entry = unsafe { ShownEntry::at(link.entry.key(), slot) };
        show_entry(reader, &mut Shown(hook), *link.site, &entry, at);
    }
    let kept = link
        .kept
        .zip(admitted.rank)
        .and_then(|(kept, rank)| kept.of(rank));
    if let (Some(kept), false) = (kept, reader.failed()) {
        // SAFETY: `CodecTable::new` holds the kept place inside the value, a
        // `Maybe` of the entry's type whose value lies `value_at` past its
        // flag, and an entry a view keeps owns nothing, so its bytes are a
        // value of it that needs no drop, and the one they replace needed none.
        unsafe {
            let field = offset(value, kept.at);
            core::ptr::copy_nonoverlapping(
                slot.as_ptr(),
                offset(field, kept.value_at).as_ptr(),
                link.entry.layout().size(),
            );
            field.cast::<bool>().as_ptr().write(true);
        }
    }
    carrier
}

/// What a variant's body is read with: the frame, the numbers kept before the
/// variant and the hook.
type ArmRead<'r, 'n, 'f> = (
    &'r mut SceReader<'f>,
    Numbers<'n>,
    &'r mut dyn TableHook<'f>,
);

/// Read a variant into the enum at `place` (docs/adr/0180, D4): the known arm
/// `tag` names, or the default arm, which keeps the tag, where none does; its
/// discriminant written, and its body read at its offset by its own table,
/// handed what the arm hands it. A tag no arm names where there is no default
/// arm is refused as `UndeclaredEnumValue`, and the tag of an arm the build
/// leaves out as `VariantArmNotBuilt` (docs/adr/0072); either writes the arm
/// the value's default holds, its body the values a total read answers.
///
/// # Safety
///
/// `place` is valid for writes of the enum `rows` states and holds nothing
/// that needs a drop.
unsafe fn decode_variant<'f>(
    rows: &VariantRows,
    tag: u64,
    place: NonNull<u8>,
    (reader, numbers, hook): ArmRead<'_, '_, 'f>,
) {
    let chosen = match rows.arm(tag) {
        Some(ArmBody::Built(body)) => Ok(HeldArm::Known { tag, body }),
        Some(ArmBody::NotBuilt) => Err(CodecError::VariantArmNotBuilt),
        None => match rows.otherwise() {
            Otherwise::Kept {
                tag_at,
                tag_bytes,
                body: ArmBody::Built(body),
            } => Ok(HeldArm::Other {
                tag_at,
                tag_bytes,
                body,
            }),
            Otherwise::Kept {
                body: ArmBody::NotBuilt,
                ..
            } => Err(CodecError::VariantArmNotBuilt),
            Otherwise::Refused => Err(CodecError::UndeclaredEnumValue),
        },
    };
    // A refused tag writes the arm the value's default holds, the default arm
    // keeping the tag 0.
    let (arm, kept) = match chosen {
        Ok(arm) => (arm, tag),
        Err(refusal) => {
            reader.fail(refusal);
            (rows.made(), 0)
        }
    };
    let body = arm.body();
    // SAFETY: the caller's contract: the enum is `#[repr(C, u8)]`, its
    // discriminant its first byte, and each place below lies inside it
    // (`VariantRows::new`).
    unsafe {
        place.as_ptr().write(body.discriminant);
        if let HeldArm::Other {
            tag_at, tag_bytes, ..
        } = arm
        {
            write_int(offset(place, tag_at), tag_bytes, kept);
        }
        decode(
            body.table,
            reader,
            offset(place, body.at),
            &numbers.hand(body.inputs),
            hook,
        );
    }
}

/// What a list's entries are read with: the frame, the numbers each is handed
/// and the hook.
type EntryRead<'r, 'f> = (&'r mut SceReader<'f>, &'r Handed, &'r mut dyn TableHook<'f>);

/// Read the entries of a list into `list`: `said` of them, or to the frame's
/// end where it is `None`, at most `bound.most` and at least `bound.least`.
/// Each is read into the container's spare slot and counted once its read is
/// whole; one whose read recorded a refusal is dropped in its slot, uncounted;
/// one past what the container holds is read into the walker's frame and
/// dropped there, the capacity noted (docs/adr/0077 §7). Answers the count read.
///
/// # Safety
///
/// `list.place` is a list of `entry`'s type in the storage `list.held` says,
/// valid for writes and holding nothing that needs a drop.
unsafe fn decode_list<'f>(
    entry: &'static CodecTable,
    list: ListPlace,
    said: Option<u64>,
    bound: Bound,
    (reader, handed, hook): EntryRead<'_, 'f>,
) -> u64 {
    // SAFETY: the caller's contract.
    unsafe { list.init() };
    let mut read: u64 = 0;
    loop {
        if reader.failed() {
            break;
        }
        let done = match said {
            Some(n) => read >= n,
            None => reader.remaining() == 0,
        };
        if done {
            break;
        }
        if said.is_none() && read >= bound.most {
            reader.fail(CodecError::TooManyElements);
            break;
        }
        // SAFETY: the container was written empty above and holds only entries
        // read whole.
        match unsafe { list.spare() } {
            Some(slot) => {
                // SAFETY: the slot is uninitialised and of the entry's layout.
                unsafe { decode(entry, reader, slot, handed, hook) };
                if reader.failed() {
                    // SAFETY: the entry was written whole, if with the values a
                    // total read answers, and is dropped once, uncounted.
                    unsafe { drop_value(entry, slot) };
                    break;
                }
                // SAFETY: the slot holds the entry just read.
                unsafe { list.commit() };
            }
            None => {
                reader.note_capacity();
                // SAFETY: `CodecTable::new` holds an entry of a list held below
                // its bound within the spare place.
                unsafe { read_past(entry, reader, handed, hook) };
            }
        }
        read = read.saturating_add(1);
    }
    if read < bound.least {
        reader.fail(CodecError::NeedMoreBytes);
    }
    read
}

/// Read the entries of a list a view reads ([`Held::Span`]) as
/// [`decode_list`] reads them, each into the walker's frame and dropped there,
/// as a printed view's scan reads them, and write the list: the frame's bytes
/// from its first entry to the frame's end, the count of the entries read
/// whole and the values the entries were handed, which a walk of it starts
/// with. One that holds its first entry apart ([`Held::Headed`]) reads that
/// entry into its place, the values a total read answers where the count
/// says none, and the list after it as the frame's bytes past it. Answers the
/// count read. The list counts its entries in a `u32`, so a count past it is
/// refused as one past the bound.
///
/// # Safety
///
/// `list.place` is a list a view reads of `entry`'s type, valid for writes;
/// the frame lives for `'f`; `entry`'s type fits [`SHOWN_ENTRY_BYTES`] at
/// [`SHOWN_ENTRY_ALIGN`] (`CodecTable::new`).
unsafe fn decode_span<'f>(
    entry: &'static CodecTable,
    list: ListPlace,
    said: Option<u64>,
    bound: Bound,
    (reader, handed, hook): EntryRead<'_, 'f>,
) -> u64 {
    let most = bound.most.min(u64::from(u32::MAX));
    if said.is_some_and(|n| n > most) {
        reader.fail(CodecError::TooManyElements);
    }
    let mut read: u64 = 0;
    if let Some(head) = list.head() {
        if said == Some(0) {
            reader.fail(CodecError::NeedMoreBytes);
        }
        // SAFETY: the caller's contract: the first entry's place is of the
        // entry's layout; the entry is written whole, if with the values a
        // total read answers.
        unsafe { decode(entry, reader, head, handed, hook) };
        if !reader.failed() {
            read = 1;
        }
    }
    let span = reader.rest();
    loop {
        if reader.failed() {
            break;
        }
        let done = match said {
            Some(n) => read >= n,
            None => reader.remaining() == 0,
        };
        if done {
            break;
        }
        if said.is_none() && read >= most {
            reader.fail(CodecError::TooManyElements);
            break;
        }
        // SAFETY: the caller's contract.
        unsafe { read_past(entry, reader, handed, hook) };
        if reader.failed() {
            break;
        }
        read = read.saturating_add(1);
    }
    if read < bound.least {
        reader.fail(CodecError::NeedMoreBytes);
    }
    // The values an entry is handed are a byte each (`CodecTable::new`).
    let mut carried = [0u8; ROW_INPUTS];
    for (slot, number) in carried.iter_mut().zip(handed) {
        *slot = *number as u8;
    }
    // SAFETY: the caller's contract; the run is the frame's, of `'f`.
    if let Some((run, args)) = unsafe { list.run() } {
        let after = read.saturating_sub(u64::from(list.head().is_some()));
        // SAFETY: as above.
        unsafe {
            write_span(
                run,
                span,
                u32::try_from(after).unwrap_or(u32::MAX),
                &carried,
                args,
            )
        };
    }
    read
}

/// Read one entry of `entry`'s type into the walker's frame and drop it: an
/// entry past what its list holds.
///
/// # Safety
///
/// `entry`'s type fits [`SHOWN_ENTRY_BYTES`] at [`SHOWN_ENTRY_ALIGN`].
#[inline(never)]
unsafe fn read_past<'f>(
    entry: &'static CodecTable,
    reader: &mut SceReader<'f>,
    handed: &Handed,
    hook: &mut dyn TableHook<'f>,
) {
    let mut spare = Spare([MaybeUninit::uninit(); SHOWN_ENTRY_BYTES]);
    // The bytes are the whole of `Spare`, at its alignment.
    let place = NonNull::from(&mut spare.0).cast::<u8>();
    // SAFETY: the caller's contract; the entry is written whole, then dropped
    // once, and the place is not read again.
    unsafe {
        decode(entry, reader, place, handed, hook);
        drop_value(entry, place);
    }
}

/// The count `count` says; `None` where its arithmetic takes it below zero or
/// past a number.
fn count_of(count: Count, reader: &mut SceReader<'_>, numbers: Numbers<'_>) -> Option<u64> {
    match count {
        Count::Kept { of, plus } => add_plus(numbers.of(of), plus),
        Count::Prefix { bits } => Some(read_zint(reader, bits)),
        Count::Fixed(n) => Some(n),
        Count::Rest => Some(widen_usize(reader.remaining())),
    }
}

/// The bytes `count` says, within `bound`, consumed; none, and
/// `LengthOutOfRange` recorded before the bytes are asked for, outside it.
fn take_counted<'f>(
    reader: &mut SceReader<'f>,
    count: Count,
    bound: Bound,
    numbers: Numbers<'_>,
) -> &'f [u8] {
    let n = match count_of(count, reader, numbers) {
        Some(n) if (bound.least..=bound.most).contains(&n) => n,
        _ => {
            reader.fail(CodecError::LengthOutOfRange);
            0
        }
    };
    match usize::try_from(n) {
        Ok(n) => reader.take_slice(n),
        Err(_) => {
            reader.fail(CodecError::LengthOutOfRange);
            &[]
        }
    }
}

/// A fixed integer of `bytes` bytes in `order`, consumed, sign-extended where
/// `signed`; zero and `NeedMoreBytes` recorded where fewer remain.
fn read_fixed(reader: &mut SceReader<'_>, bytes: u8, order: Order, signed: bool) -> u64 {
    let raw = reader.take_slice(usize::from(bytes));
    let mut word = [0u8; 8];
    let number = if big_first(order) {
        let at = word.len().saturating_sub(raw.len());
        if let Some(low) = word.get_mut(at..) {
            for (slot, byte) in low.iter_mut().zip(raw) {
                *slot = *byte;
            }
        }
        u64::from_be_bytes(word)
    } else {
        for (slot, byte) in word.iter_mut().zip(raw) {
            *slot = *byte;
        }
        u64::from_le_bytes(word)
    };
    if signed {
        sign_extend(number, u32::from(bytes).saturating_mul(8))
    } else {
        number
    }
}

/// A ZInt held to `bits`, consumed; zero and the refusal recorded where it is
/// not one.
fn read_zint(reader: &mut SceReader<'_>, bits: u8) -> u64 {
    match bits {
        16 => u64::from(reader.read_vle_u16()),
        32 => u64::from(reader.read_vle_u32()),
        _ => reader.read_vle_u64(),
    }
}

/// A QUIC variable-length integer held to `bits`, consumed; zero and the
/// refusal recorded where it is not one (docs/adr/0198).
fn read_quic_varint(reader: &mut SceReader<'_>, bits: u8) -> u64 {
    match bits {
        8 => u64::from(reader.read_quic_varint_u8()),
        16 => u64::from(reader.read_quic_varint_u16()),
        32 => u64::from(reader.read_quic_varint_u32()),
        _ => reader.read_quic_varint_u64(),
    }
}

/// Write `number` into the scalar place `place`: an enum only where its set
/// holds the number, and otherwise its total value, `UndeclaredEnumValue`
/// recorded.
///
/// # Safety
///
/// `place` is valid for writes of the type `scalar` states.
unsafe fn store_scalar(
    place: NonNull<u8>,
    scalar: Scalar,
    number: u64,
    reader: &mut SceReader<'_>,
) {
    match scalar {
        // SAFETY: the caller's contract, for each kind.
        Scalar::Int { bytes } => unsafe { write_int(place, bytes, number) },
        Scalar::Bool => unsafe { place.cast::<bool>().as_ptr().write(number != 0) },
        Scalar::Float { bytes: 4 } => unsafe {
            place
                .cast::<f32>()
                .as_ptr()
                .write(f32::from_bits(number as u32));
        },
        Scalar::Float { .. } => unsafe {
            place.cast::<f64>().as_ptr().write(f64::from_bits(number))
        },
        Scalar::Enum {
            bytes,
            values,
            total,
        } => {
            let declared = if values.binary_search(&number).is_ok() {
                number
            } else {
                reader.fail(CodecError::UndeclaredEnumValue);
                total
            };
            // SAFETY: the caller's contract; `declared` is one of the enum's
            // discriminants.
            unsafe { write_int(place, bytes, declared) }
        }
    }
}

/// Write the low `bytes` bytes of `number` as an integer of that size.
///
/// # Safety
///
/// `place` is valid for writes of an integer of `bytes` bytes.
unsafe fn write_int(place: NonNull<u8>, bytes: u8, number: u64) {
    // SAFETY: the caller's contract.
    unsafe {
        match bytes {
            1 => place.as_ptr().write(number as u8),
            2 => place.cast::<u16>().as_ptr().write(number as u16),
            4 => place.cast::<u32>().as_ptr().write(number as u32),
            _ => place.cast::<u64>().as_ptr().write(number),
        }
    }
}

/// Write `bytes` into the byte string at `place`, kept as `held` says; past
/// what an owned one holds, empty and the capacity noted (docs/adr/0077 §7).
///
/// # Safety
///
/// `place` is a byte string's of the storage `held` says, valid for writes
/// and holding nothing that needs a drop; a lent one may borrow for `'f`.
unsafe fn store_bytes<'f>(
    place: NonNull<u8>,
    held: StringHeld,
    bytes: &'f [u8],
    reader: &mut SceReader<'_>,
) {
    let string = ListPlace {
        place,
        held: held.list(),
        element: BYTE,
    };
    // SAFETY: the caller's contract; the string is written empty before the
    // bytes are appended through its storage's own function.
    unsafe {
        match held {
            StringHeld::Frame => place
                .cast::<FrameBytes<'f>>()
                .as_ptr()
                .write(FrameBytes::new(bytes)),
            StringHeld::Inline { capacity } => {
                string.init();
                if raw::inline_append_bytes(place, bytes, capacity).is_err() {
                    reader.note_capacity();
                }
            }
            #[cfg(feature = "alloc")]
            StringHeld::Heap { capacity } => {
                string.init();
                if raw::heap_append_bytes(place, bytes, capacity).is_err() {
                    reader.note_capacity();
                }
            }
        }
    }
}

/// Write `text` into the text at `place`, as [`store_bytes`] writes bytes.
///
/// # Safety
///
/// As [`store_bytes`]'s, of a text.
unsafe fn store_text<'f>(
    place: NonNull<u8>,
    held: StringHeld,
    text: &'f str,
    reader: &mut SceReader<'_>,
) {
    // SAFETY: the caller's contract; a text is written whole, so an owned one
    // holds UTF-8.
    unsafe {
        match held {
            StringHeld::Frame => place
                .cast::<FrameText<'f>>()
                .as_ptr()
                .write(FrameText::new(text)),
            _ => store_bytes(place, held, text.as_bytes(), reader),
        }
    }
}

/// Drop the value at `value`, of the type `table` states, by its table: every
/// container it holds releases what it owns, a list's entries first, and a
/// `Maybe`'s value only where its flag is set. A type whose table owns nothing
/// has nothing to drop: every place a table states but a container is a number
/// or a lent run.
///
/// # Safety
///
/// `value` is a value of the type `table` states, initialised whole; it is
/// not read again.
unsafe fn drop_value(table: &'static CodecTable, value: NonNull<u8>) {
    if !table.owns() {
        return;
    }
    for row in table.rows() {
        // SAFETY: the caller's contract; the row's offset is inside the value.
        let field = unsafe { offset(value, row.at) };
        let place = match row.presence {
            Presence::Always => field,
            Presence::Gated { value_at, .. } => {
                // SAFETY: a gated field's place is a `Maybe`, its flag first.
                if !row.form.holds_place() || !unsafe { field.cast::<bool>().as_ptr().read() } {
                    continue;
                }
                // SAFETY: its value, set where its flag is.
                unsafe { offset(field, value_at) }
            }
        };
        match row.form {
            Form::Bytes { held, .. } | Form::Text { held, .. } => {
                let string = ListPlace {
                    place,
                    held: held.list(),
                    element: BYTE,
                };
                // SAFETY: bytes own nothing; the string is not read again.
                unsafe { string.release() };
            }
            // SAFETY: the place is a value of the nested table's type.
            Form::Nested { table: body, .. } => unsafe { drop_value(body, place) },
            // A list a view reads holds none of its entries and owns nothing;
            // one that holds its first entry apart drops it as a list held in
            // place drops its entries.
            Form::List {
                held: Held::Span { .. },
                ..
            }
            | Form::Chain {
                held: Held::Span { .. },
                ..
            } => {}
            Form::List { entry, held, .. } | Form::Chain { entry, held, .. } => {
                let list = ListPlace {
                    place,
                    held,
                    element: entry.layout(),
                };
                if entry.owns() {
                    // SAFETY: the list is initialised; each entry below its
                    // count is a value of the entry's type, dropped once.
                    unsafe {
                        let (first, count) = list.entries();
                        for index in 0..count {
                            if let Some(at) = entry_at(first, entry.layout(), index) {
                                drop_value(entry, at);
                            }
                        }
                    }
                }
                // SAFETY: its entries are dropped, or own nothing.
                unsafe { list.release() };
            }
            Form::Variant { arms, .. } => {
                // SAFETY: an initialised enum, its discriminant its first byte.
                let discriminant = unsafe { place.as_ptr().read() };
                if let Some(arm) = arms.held(discriminant) {
                    let body = arm.body();
                    // SAFETY: the body of the arm the value holds, at its
                    // offset, a value of its table's type, dropped once.
                    unsafe { drop_value(body.table, offset(place, body.at)) };
                }
            }
            Form::Fixed { .. }
            | Form::Bits { .. }
            | Form::ZInt { .. }
            | Form::QuicVarint { .. }
            | Form::Run { .. } => {}
        }
    }
}

/// A sink that counts what it is written and keeps nothing: the encode's first
/// pass, and the count of a body a length is derived from. It takes the one
/// face the encoder writes through, so what it counts is what the second pass
/// writes, each number encoded as it is there (docs/adr/0228).
struct Tally(usize);

impl ByteSink for Tally {
    fn put_bytes(&mut self, bytes: &[u8]) -> Result<(), SinkRefused> {
        self.0 = self.0.saturating_add(bytes.len());
        Ok(())
    }
}

/// What a write its sink refused answers the encoder: the sink's own error is
/// kept by its presentation (`ErasedSink`), which the entry point hands back,
/// so the refusal here only ends the encode.
fn refused(_: SinkRefused) -> CodecError {
    CodecError::BufferOverflow
}

/// Write the value at `value`, of the type `table` states, into `sink`: the
/// write of every codec a table states, one function for every table
/// (docs/adr/0180, D3). Two passes over the table, as the printed encode makes:
/// the first computes every derived number and makes every refusal the table
/// states into a sink that keeps nothing, so a refused value leaves `sink`
/// untouched (docs/adr/0065), and the second writes. Each flag of `set` is set
/// or cleared in place of what the value holds, in both passes.
///
/// # Safety
///
/// `table` states the type of the value at `value`, which is initialised and
/// valid for reads; nothing is written through it.
#[inline(never)]
pub(crate) unsafe fn encode(
    table: &'static CodecTable,
    value: NonNull<u8>,
    set: &[Option<SetFlag>],
    sink: &mut dyn ByteSink,
) -> Result<(), CodecError> {
    let mut tally = Tally(0);
    // SAFETY: the caller's contract.
    unsafe {
        emit(table, value, &[], set, &mut tally)?;
        emit(table, value, &[], set, sink)
    }
}

/// The bytes the value at `value` is written as, each flag of `set` set or
/// cleared as [`encode`] does, or the refusal its encode makes, with nothing
/// written anywhere.
///
/// # Safety
///
/// As [`encode`]'s.
pub(crate) unsafe fn measure(
    table: &'static CodecTable,
    value: NonNull<u8>,
    set: &[Option<SetFlag>],
) -> Result<usize, CodecError> {
    let mut tally = Tally(0);
    // SAFETY: the caller's contract.
    unsafe { emit(table, value, &[], set, &mut tally)? };
    Ok(tally.0)
}

/// What a chain sets on the entry it writes, in place of what the entry holds
/// (docs/adr/0065 §6 R7): on the row `row`, the bits `flag`, set where `set`
/// is, as where another entry follows, and clear where it is not, as on the
/// last. A chain a table states sets it on each entry it writes; a printed
/// parent hands it to the write of an entry whose codec is a table
/// ([`super::write_setting`]).
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SetFlag {
    /// The row whose number the flag is bits of: the entry's carrier.
    pub row: usize,
    /// The flag's bits.
    pub flag: u64,
    /// Whether the bits are set.
    pub set: bool,
}

/// One pass of [`encode`] over `table`, handed `inputs`, each flag of `set`
/// set or cleared in place of what the value holds: what a chain sets on its
/// entry, or a printed parent on a value it writes as one.
///
/// # Safety
///
/// As [`encode`]'s.
unsafe fn emit(
    table: &'static CodecTable,
    value: NonNull<u8>,
    inputs: &[u64],
    set: &[Option<SetFlag>],
    sink: &mut dyn ByteSink,
) -> Result<(), CodecError> {
    let mut kept: Kept = [0; KEPT_NUMBERS];
    for (index, row) in table.rows().iter().enumerate() {
        let numbers = Numbers {
            kept: &kept,
            inputs,
        };
        // SAFETY: the caller's contract.
        let Some(place) = (unsafe { present_place(row, value, numbers)? }) else {
            keep(&mut kept, row, 0);
            continue;
        };
        // SAFETY: `place` is the row's place, of the kind its form writes.
        let mut number = unsafe { row_number(table, row, place, value, numbers)? };
        for flag in set.iter().flatten().filter(|flag| flag.row == index) {
            number = if flag.set {
                number | flag.flag
            } else {
                number & !flag.flag
            };
        }
        keep(&mut kept, row, number);
        let numbers = Numbers {
            kept: &kept,
            inputs,
        };
        for _ in 0..row.pad {
            sink.put_bytes(&[0]).map_err(refused)?;
        }
        // SAFETY: as above.
        unsafe { emit_row(row.form, place, number, numbers, sink)? };
    }
    Ok(())
}

/// The place of the row's field where it is present, `None` where its gate
/// is closed; `PresentIfMismatch` where the value holds a field its gate says
/// is absent, or holds none where it says it is present.
///
/// # Safety
///
/// `value` is a value of the type of the table that holds `row`.
unsafe fn present_place(
    row: &CodecRow,
    value: NonNull<u8>,
    numbers: Numbers<'_>,
) -> Result<Option<NonNull<u8>>, CodecError> {
    // SAFETY: the caller's contract; the row's offset is inside the value.
    let field = unsafe { offset(value, row.at) };
    match row.presence {
        Presence::Always => Ok(Some(field)),
        Presence::Gated { gate, value_at } => {
            let open = numbers.open(gate);
            if row.form.holds_place() {
                // SAFETY: a gated field's place is a `Maybe`, its flag first.
                let held = unsafe { field.cast::<bool>().as_ptr().read() };
                if held != open {
                    return Err(CodecError::PresentIfMismatch);
                }
            }
            if !open {
                return Ok(None);
            }
            // SAFETY: the `Maybe`'s value, set where its flag is.
            Ok(Some(unsafe { offset(field, value_at) }))
        }
    }
}

/// The place of `row`'s field in `value` where it is present, read off its
/// `Maybe`'s flag; `None` where it is absent.
///
/// # Safety
///
/// As [`present_place`]'s.
unsafe fn held_place(row: &CodecRow, value: NonNull<u8>) -> Option<NonNull<u8>> {
    // SAFETY: the caller's contract; the row's offset is inside the value.
    let field = unsafe { offset(value, row.at) };
    match row.presence {
        Presence::Always => Some(field),
        Presence::Gated { value_at, .. } => {
            // SAFETY: a gated field's place is a `Maybe`, its flag first, its
            // value set where its flag is.
            unsafe {
                if field.cast::<bool>().as_ptr().read() {
                    Some(offset(field, value_at))
                } else {
                    None
                }
            }
        }
    }
}

/// The number of the row a field of `form` at `place` holds: a scalar's
/// number, a byte string's, a text's or a list's count, zero for a body.
///
/// # Safety
///
/// `place` is initialised, of the kind `form` writes.
unsafe fn own_number(form: Form, place: NonNull<u8>) -> u64 {
    // SAFETY: the caller's contract.
    unsafe {
        match form {
            Form::Fixed {
                into: Some(scalar), ..
            }
            | Form::ZInt {
                into: Some(scalar), ..
            }
            | Form::QuicVarint {
                into: Some(scalar), ..
            }
            | Form::Bits { into: scalar, .. } => load_scalar(place, scalar),
            Form::Fixed { into: None, .. }
            | Form::ZInt { into: None, .. }
            | Form::QuicVarint { into: None, .. }
            | Form::Nested { .. }
            | Form::Variant { .. } => 0,
            Form::Bytes { held, .. } | Form::Text { held, .. } => {
                let string = ListPlace {
                    place,
                    held: held.list(),
                    element: BYTE,
                };
                widen_usize(string.entries().1)
            }
            Form::Run { .. } => widen_usize(place.cast::<FrameRun<'_>>().as_ptr().read().len()),
            Form::List { entry, held, .. } | Form::Chain { entry, held, .. } => {
                let list = ListPlace {
                    place,
                    held,
                    element: entry.layout(),
                };
                list.len()
            }
        }
    }
}

/// The number the scalar place `place` holds, its bits zero-extended.
///
/// # Safety
///
/// `place` is an initialised value of the type `scalar` states.
unsafe fn load_scalar(place: NonNull<u8>, scalar: Scalar) -> u64 {
    // SAFETY: the caller's contract.
    unsafe {
        match scalar {
            Scalar::Int { bytes } | Scalar::Enum { bytes, .. } => match bytes {
                1 => u64::from(place.as_ptr().read()),
                2 => u64::from(place.cast::<u16>().as_ptr().read()),
                4 => u64::from(place.cast::<u32>().as_ptr().read()),
                _ => place.cast::<u64>().as_ptr().read(),
            },
            Scalar::Bool => u64::from(place.cast::<bool>().as_ptr().read()),
            Scalar::Float { bytes: 4 } => u64::from(place.cast::<f32>().as_ptr().read().to_bits()),
            Scalar::Float { .. } => place.cast::<f64>().as_ptr().read().to_bits(),
        }
    }
}

/// The row's number as the encode writes it: what its place holds, with each
/// derivation of the row written into its range. A derivation from content
/// the value does not hold writes nothing, and its range keeps what the place
/// holds, as a printed encode keeps the bits of a flag it derives from
/// content that may be absent.
///
/// # Safety
///
/// `place` is the row's place in `value`, a value of `table`'s type.
unsafe fn row_number(
    table: &'static CodecTable,
    row: &CodecRow,
    place: NonNull<u8>,
    value: NonNull<u8>,
    numbers: Numbers<'_>,
) -> Result<u64, CodecError> {
    // SAFETY: the caller's contract.
    let mut number = unsafe { own_number(row.form, place) };
    let mut written: u64 = 0;
    for derivation in row.derive {
        // SAFETY: the caller's contract.
        let computed = unsafe { derived(table, derivation.from, value, numbers)? };
        let Some(computed) = computed else {
            continue;
        };
        // A tag is written into the bits its variant's tag reads, the holes
        // its mask leaves kept as the place holds them.
        let room = match derivation.from {
            DerivedFrom::Tag(row) => match table.rows().get(usize::from(row)).map(|row| row.form) {
                Some(Form::Variant { tag, .. }) => tag.mask,
                _ => most_of(u32::from(derivation.width)),
            },
            _ => most_of(u32::from(derivation.width)),
        };
        if computed & !room != 0 {
            return Err(CodecError::LengthOutOfRange);
        }
        let shift = u32::from(derivation.shift);
        let range = room.checked_shl(shift).unwrap_or(0);
        let bits = computed.checked_shl(shift).unwrap_or(0);
        if (written & range) == range && (number & range) != bits {
            return Err(CodecError::InconsistentSource);
        }
        number = (number & !range) | bits;
        written |= range;
    }
    Ok(number)
}

/// The number `from` computes over `value`, a value of `table`'s type, or
/// `None` where `from` counts or measures a field `value` does not hold.
///
/// # Safety
///
/// As [`row_number`]'s.
unsafe fn derived(
    table: &'static CodecTable,
    from: DerivedFrom,
    value: NonNull<u8>,
    numbers: Numbers<'_>,
) -> Result<Option<u64>, CodecError> {
    let index = match from {
        DerivedFrom::Present(row)
        | DerivedFrom::Absent(row)
        | DerivedFrom::Count(row)
        | DerivedFrom::Length(row)
        | DerivedFrom::Value(row)
        | DerivedFrom::Tag(row) => usize::from(row),
    };
    // `CodecTable::new` holds every derivation to a row of its table.
    let Some(source) = table.rows().get(index) else {
        return Ok(None);
    };
    // SAFETY: the caller's contract.
    let place = unsafe { held_place(source, value) };
    match from {
        DerivedFrom::Present(_) => Ok(Some(u64::from(place.is_some()))),
        DerivedFrom::Absent(_) => Ok(Some(u64::from(place.is_none()))),
        DerivedFrom::Count(_) => {
            let Some(place) = place else {
                return Ok(None);
            };
            // SAFETY: the source's place, present.
            let count = unsafe { own_number(source.form, place) };
            let plus = match source.form {
                Form::Bytes { count, .. }
                | Form::Text { count, .. }
                | Form::Run { count, .. }
                | Form::List { count, .. } => plus_of(count),
                _ => 0,
            };
            less_plus(count, plus)
                .map(Some)
                .ok_or(CodecError::LengthOutOfRange)
        }
        DerivedFrom::Length(_) => match (source.form, place) {
            (
                Form::Nested {
                    table: body,
                    length: Some(length),
                    inputs: wanted,
                },
                Some(place),
            ) => {
                let mut tally = Tally(0);
                // SAFETY: the source's place, a value of the body's type.
                unsafe { emit(body, place, &numbers.hand(wanted), &[], &mut tally)? };
                less_plus(widen_usize(tally.0), plus_of(length))
                    .map(Some)
                    .ok_or(CodecError::LengthOutOfRange)
            }
            (_, None) => Ok(None),
            _ => Ok(Some(0)),
        },
        DerivedFrom::Value(_) => {
            let Some(place) = place else {
                return Ok(None);
            };
            // SAFETY: the source's place, present.
            Ok(Some(unsafe { own_number(source.form, place) }))
        }
        DerivedFrom::Tag(_) => {
            let (Form::Variant { arms, .. }, Some(place)) = (source.form, place) else {
                return Ok(None);
            };
            // SAFETY: the source's place, an initialised enum, its
            // discriminant its first byte.
            let discriminant = unsafe { place.as_ptr().read() };
            match arms.held(discriminant) {
                Some(HeldArm::Known { tag, .. }) => Ok(Some(tag)),
                // SAFETY: the tag the default arm keeps, an integer of its
                // size inside the enum (`VariantRows::new`).
                Some(HeldArm::Other {
                    tag_at, tag_bytes, ..
                }) => Ok(Some(unsafe {
                    load_scalar(offset(place, tag_at), Scalar::Int { bytes: tag_bytes })
                })),
                None => Err(CodecError::InconsistentSource),
            }
        }
    }
}

/// Whether a count of `n` is one the row's count and bound admit on the
/// encode: `past_most` above the bound, `LengthOutOfRange` below it, past a
/// prefix's width or off a fixed count.
fn admitted(n: u64, count: Count, bound: Bound, past_most: CodecError) -> Result<(), CodecError> {
    if n > bound.most {
        return Err(past_most);
    }
    let fits = n >= bound.least
        && match count {
            Count::Fixed(fixed) => n == fixed,
            Count::Prefix { bits } => n <= most_of(u32::from(bits)),
            Count::Kept { .. } | Count::Rest => true,
        };
    if fits {
        Ok(())
    } else {
        Err(CodecError::LengthOutOfRange)
    }
}

/// Write a byte string of `n` bytes that lie in `run`: its count where its
/// wire prefixes one, then each slice by one write, in order, a run laid out by
/// the loop here and a walked run by the one write of a walk's slices
/// ([`write_walked`], docs/adr/0204). The one body of a byte string, a text and
/// a run ([`Form::Run`]), so a run is written by the code a byte string of one
/// slice is, through the encoder's one face (docs/adr/0228).
fn emit_string(
    n: u64,
    count: Count,
    run: FrameRun<'_>,
    sink: &mut dyn ByteSink,
) -> Result<(), CodecError> {
    if matches!(count, Count::Prefix { .. }) {
        put_vle(sink, n).map_err(refused)?;
    }
    match run.form() {
        RunForm::Laid(slices) => {
            for slice in slices.as_slice() {
                sink.put_bytes(slice.as_slice()).map_err(refused)?;
            }
            Ok(())
        }
        RunForm::Walked { walk, len } => write_walked(walk, len, sink).map_err(refused),
    }
}

/// Write one row's field, its number `number`.
///
/// # Safety
///
/// `place` is the row's place, initialised, of the kind `form` writes.
unsafe fn emit_row(
    form: Form,
    place: NonNull<u8>,
    number: u64,
    numbers: Numbers<'_>,
    sink: &mut dyn ByteSink,
) -> Result<(), CodecError> {
    match form {
        Form::Fixed { bytes, order, .. } => {
            let all = if big_first(order) {
                number.to_be_bytes()
            } else {
                number.to_le_bytes()
            };
            let width = usize::from(bytes);
            let wire = if big_first(order) {
                all.get(all.len().saturating_sub(width)..)
            } else {
                all.get(..width)
            };
            sink.put_bytes(wire.unwrap_or(&[])).map_err(refused)
        }
        Form::Bits { .. } => Ok(()),
        Form::ZInt { bits, .. } => {
            if number > most_of(u32::from(bits)) {
                return Err(CodecError::LengthOutOfRange);
            }
            put_vle(sink, number).map_err(refused)
        }
        // A number past the integer's width is a length out of range, as a
        // ZInt's is. A number the encode derives is held to the sixty-two bits
        // the encoding carries where it is derived (`row_number`, the row's
        // derivation of that width), so one past them here is a value the
        // place holds, which has no encoding (docs/adr/0198 D5).
        Form::QuicVarint { bits, .. } => {
            if number > most_of(u32::from(bits)) {
                return Err(CodecError::LengthOutOfRange);
            }
            if number > QUIC_VARINT_MAX {
                return Err(CodecError::VleWidthOverflow);
            }
            put_quic_varint(sink, number).map_err(refused)
        }
        Form::Bytes { count, bound, held } | Form::Text { count, bound, held } => {
            let string = ListPlace {
                place,
                held: held.list(),
                element: BYTE,
            };
            // SAFETY: the caller's contract: an initialised byte string.
            let bytes = unsafe {
                let (first, len) = string.entries();
                core::slice::from_raw_parts(first.as_ptr().cast_const(), len)
            };
            let n = widen_usize(bytes.len());
            admitted(n, count, bound, CodecError::LengthOutOfRange)?;
            let lent = FrameBytes::new(bytes);
            emit_string(n, count, FrameRun::one(&lent), sink)
        }
        Form::Run { count, .. } => {
            // SAFETY: the caller's contract: an initialised run.
            let run = unsafe { place.cast::<FrameRun<'_>>().as_ptr().read() };
            let n = widen_usize(run.len());
            // Its bound was checked where the run was made (docs/adr/0180,
            // D5); its count is held to its wire as a byte string's is. Its
            // length is the run's, in either form (docs/adr/0204).
            admitted(
                n,
                count,
                Bound::most(u64::MAX),
                CodecError::LengthOutOfRange,
            )?;
            emit_string(n, count, run, sink)
        }
        Form::Nested {
            table: body,
            length,
            inputs: wanted,
        } => {
            let handed = numbers.hand(wanted);
            if let Some(length @ (Count::Prefix { .. } | Count::Fixed(_))) = length {
                let mut tally = Tally(0);
                // SAFETY: the caller's contract: a value of the body's type.
                unsafe { emit(body, place, &handed, &[], &mut tally)? };
                let n = widen_usize(tally.0);
                admitted(
                    n,
                    length,
                    Bound::most(u64::MAX),
                    CodecError::LengthOutOfRange,
                )?;
                if matches!(length, Count::Prefix { .. }) {
                    put_vle(sink, n).map_err(refused)?;
                }
            }
            // SAFETY: as above.
            unsafe { emit(body, place, &handed, &[], sink) }
        }
        Form::List {
            entry,
            count,
            bound,
            held,
            inputs: wanted,
        } => {
            let list = ListPlace {
                place,
                held,
                element: entry.layout(),
            };
            if list.lent() {
                // SAFETY: the caller's contract: an initialised list a view
                // reads of `entry`'s type.
                return unsafe {
                    emit_span(entry, list, (count, bound), &numbers.hand(wanted), sink)
                };
            }
            // SAFETY: the caller's contract: an initialised list.
            let (first, len) = unsafe { list.entries() };
            let n = widen_usize(len);
            admitted(n, count, bound, CodecError::TooManyElements)?;
            if matches!(count, Count::Prefix { .. }) {
                put_vle(sink, n).map_err(refused)?;
            }
            // SAFETY: each entry below the count is a value of the entry's
            // type.
            unsafe { emit_entries(entry, (first, len), &numbers.hand(wanted), None, sink) }
        }
        Form::Chain {
            scan,
            site,
            admit,
            kept,
            entry,
            held,
        } => {
            let list = ListPlace {
                place,
                held,
                element: entry.layout(),
            };
            let link = Link {
                scan,
                site,
                admit,
                kept,
                entry,
            };
            // SAFETY: the caller's contract: an initialised list of the
            // entry's type in the storage `held` says.
            unsafe { emit_chain(link, list, sink) }
        }
        Form::Variant { arms, .. } => {
            // SAFETY: the caller's contract: an initialised enum, its
            // discriminant its first byte.
            let discriminant = unsafe { place.as_ptr().read() };
            let Some(arm) = arms.held(discriminant) else {
                return Err(CodecError::InconsistentSource);
            };
            let body = arm.body();
            // SAFETY: the body of the arm the value holds, at its offset, a
            // value of its table's type.
            unsafe {
                emit(
                    body.table,
                    offset(place, body.at),
                    &numbers.hand(body.inputs),
                    &[],
                    sink,
                )
            }
        }
    }
}

/// Write the `len` entries of `entry`'s type of a run whose first is `first`,
/// each handed `handed` and, where they are the entries of the chain `link`,
/// told whether another follows.
///
/// # Safety
///
/// Each entry below `len` is an initialised value of `entry`'s type.
unsafe fn emit_entries(
    entry: &'static CodecTable,
    (first, len): (NonNull<u8>, usize),
    handed: &Handed,
    link: Option<Link>,
    sink: &mut dyn ByteSink,
) -> Result<(), CodecError> {
    for index in 0..len {
        // SAFETY: the caller's contract.
        unsafe {
            if let Some(at) = entry_at(first, entry.layout(), index) {
                emit(
                    entry,
                    at,
                    handed,
                    core::slice::from_ref(&link.map(|link| link.chained(index, len))),
                    sink,
                )?;
            }
        }
    }
    Ok(())
}

/// Write a chain's entries (docs/adr/0180, D4): each by its table, the flag a
/// chain that ends on one is closed by set on each entry but the last and
/// cleared on the last, in place of what the entry holds; a list a view reads,
/// each entry read again from the run where it lies, as [`emit_lent`] writes
/// it.
/// A count past the chain's depth is `TooManyElements`, and no entry of a
/// chain closed by a flag, which is one entry or more (docs/adr/0065 §6 R7),
/// `LengthOutOfRange`.
///
/// # Safety
///
/// `list.place` is an initialised list of the entry's type in the storage
/// `list.held` says.
unsafe fn emit_chain(
    link: Link,
    list: ListPlace,
    sink: &mut dyn ByteSink,
) -> Result<(), CodecError> {
    let chain = link.chain();
    // SAFETY: the caller's contract.
    let n = unsafe { list.len() };
    if chain.depth.is_some_and(|depth| n > u64::from(depth)) {
        return Err(CodecError::TooManyElements);
    }
    if n == 0 && matches!(chain.end, ChainEnd::Flag) {
        return Err(CodecError::LengthOutOfRange);
    }
    // SAFETY: the caller's contract.
    unsafe {
        if list.lent() {
            emit_lent(link.entry, list, &[0; ROW_INPUTS], Some(link), sink)
        } else {
            emit_entries(
                link.entry,
                list.entries(),
                &[0; ROW_INPUTS],
                Some(link),
                sink,
            )
        }
    }
}

/// Write the list a view reads `list`: its count, then its entries as
/// [`emit_lent`] writes them, each handed `handed`.
///
/// # Safety
///
/// `list.place` is an initialised list a view reads of `entry`'s type;
/// `entry`'s type fits [`SHOWN_ENTRY_BYTES`] at [`SHOWN_ENTRY_ALIGN`]
/// (`CodecTable::new`).
unsafe fn emit_span(
    entry: &'static CodecTable,
    list: ListPlace,
    (count, bound): (Count, Bound),
    handed: &Handed,
    sink: &mut dyn ByteSink,
) -> Result<(), CodecError> {
    // SAFETY: the caller's contract.
    let n = unsafe { list.len() };
    admitted(n, count, bound, CodecError::TooManyElements)?;
    if matches!(count, Count::Prefix { .. }) {
        put_vle(sink, n).map_err(refused)?;
    }
    // SAFETY: the caller's contract.
    unsafe { emit_lent(entry, list, handed, None, sink) }
}

/// Write the entries of the list a view reads `list`, each handed `handed`
/// and, where they are the entries of the chain `link`, told whether another
/// follows: the first entry of one that holds it apart ([`Held::Headed`]) by
/// its table from its place, then each entry of its run read again from where
/// it lies with the values the scan handed it, as [`emit_run`] writes it.
///
/// # Safety
///
/// `list.place` is an initialised list a view reads of `entry`'s type;
/// `entry`'s type fits [`SHOWN_ENTRY_BYTES`] at [`SHOWN_ENTRY_ALIGN`]
/// (`CodecTable::new`).
unsafe fn emit_lent(
    entry: &'static CodecTable,
    list: ListPlace,
    handed: &Handed,
    link: Option<Link>,
    sink: &mut dyn ByteSink,
) -> Result<(), CodecError> {
    // SAFETY: the caller's contract.
    let len = usize::try_from(unsafe { list.len() }).unwrap_or(usize::MAX);
    let mut from = 0;
    if let Some(head) = list.head() {
        // SAFETY: the caller's contract: the first entry is an initialised
        // value of the entry's type.
        unsafe {
            emit(
                entry,
                head,
                handed,
                core::slice::from_ref(&link.map(|link| link.chained(0, len))),
                sink,
            )?
        };
        from = 1;
    }
    // SAFETY: the caller's contract.
    match unsafe { list.run() } {
        Some((run, args)) => {
            // SAFETY: the caller's contract: an initialised run.
            let (span, carried) = unsafe { span_parts(run, args) };
            // SAFETY: the caller's contract.
            unsafe { emit_run(entry, span, (&carried, handed), (from..len, link), sink) }
        }
        None => Ok(()),
    }
}

/// Write the entries of `entry`'s type that lie in `span`, those at the
/// indices `indices` of the list they end, each read again from where it lies
/// with the values `carried` into the walker's frame, written there as a
/// value handed `handed` and, where they are the entries of the chain `link`,
/// told whether another follows, and dropped. An entry that does not read
/// again is a run that does not hold the count its list states, which no read
/// made: `InconsistentSource`, as a source whose walk is shorter than its
/// count.
///
/// # Safety
///
/// `entry`'s type fits [`SHOWN_ENTRY_BYTES`] at [`SHOWN_ENTRY_ALIGN`]
/// (`CodecTable::new`).
unsafe fn emit_run(
    entry: &'static CodecTable,
    span: &[u8],
    (carried, handed): (&Handed, &Handed),
    (indices, link): (core::ops::Range<usize>, Option<Link>),
    sink: &mut dyn ByteSink,
) -> Result<(), CodecError> {
    let len = indices.end;
    let mut reader = SceReader::new(span);
    for index in indices {
        let mut spare = Spare([MaybeUninit::uninit(); SHOWN_ENTRY_BYTES]);
        // The bytes are the whole of `Spare`, at its alignment.
        let at = NonNull::from(&mut spare.0).cast::<u8>();
        // SAFETY: the caller's contract; the entry is written whole, read by
        // the write and not through it, then dropped once, and the place is not
        // read again.
        let written = unsafe {
            decode(entry, &mut reader, at, carried, &mut NoHook);
            let written = if reader.failed() {
                Err(CodecError::InconsistentSource)
            } else {
                emit(
                    entry,
                    at,
                    handed,
                    core::slice::from_ref(&link.map(|link| link.chained(index, len))),
                    sink,
                )
            };
            drop_value(entry, at);
            written
        };
        written?;
    }
    Ok(())
}
