// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The list of a generated codec view (ADR 0049).
//!
//! A decoded `{Codec}<'a>` holds a bounded list as a `BoundedList<E, N, Inline>`:
//! a length and an uninitialised array of `N` entries, so the record is as large
//! as its list can be whatever the wire held, and moving it copies all of it.
//! A [`ListView`] holds the same list as the bytes its entries occupy, how many
//! there are, and what a walk needs to read them again, so its size depends on
//! neither `N` nor the entry. The generated scan that builds one decodes every
//! entry once and refuses what the eager decode refuses (`TooManyElements`, a
//! chain cut short or too long), so a walk afterwards cannot fail.
//!
//! The walk is the work `decode` did once, done again per walk, and `get` walks
//! from the start: that is the price of a record that does not hold its entries.
//! A walk reads each entry with the same total read the scan made
//! (docs/adr/0128): the scan verified the entries, so the walk tests no refusal
//! field by field; it ends where its reader has failed, which a span the scan
//! read never does, and never panics.

use core::fmt;
use core::marker::PhantomData;

use crate::reader::SceReader;
use crate::table::{
    headed_layout, headed_rest_at, FrameBytes, Held, StatedContainer, ROW_INPUTS, SPAN_ARGS_AT,
    SPAN_COUNT_AT,
};

/// How the entries of one list are read: what a walk decodes each entry with, and
/// how it updates the values it carries from one entry to the next.
///
/// Generated, one marker type for each list of each codec, so that a list names
/// them by type and holds no function. The first form held them as function
/// pointers over the lifetime of the bytes (`fn(&mut SceCursor<'a>, ..)`), which
/// made the list invariant in that lifetime: a view decoded from a buffer that
/// lives long could not be lent where a shorter lifetime is asked for, the
/// one thing a borrowed view exists to allow. An entry is [`Self::Entry`]
/// of whatever lifetime the reader it is read from has, which is what a
/// generic associated type says and a function pointer's return type cannot.
///
/// `K` is the number of flag inputs an entry's decode takes, each a `u8`.
pub trait ListWalk<const K: usize> {
    /// An entry, borrowing from the bytes of the reader it was read from.
    type Entry<'b>;

    /// Read one entry from `reader` given the current values `args`: what the
    /// parent threads to every entry, and what a chain carried from the entry
    /// before. The read is total (docs/adr/0128): a refusal is recorded in
    /// `reader`, and the entry read with it is not one the walk yields. Every
    /// chain entry the entry holds is admitted: how a walk of a list reads an
    /// entry the scan has shown already, so a walk shows none again.
    fn read<'b>(reader: &mut SceReader<'b>, args: &[u8; K]) -> Self::Entry<'b>;

    /// Update the carried values from the entry just read, so that a walk
    /// rebuilds the values the scan saw.
    fn advance(entry: &Self::Entry<'_>, args: &mut [u8; K]);
}

/// How the entries of one list are read with a hook of the type `H`, from a
/// frame of the lifetime `'f` (docs/adr/0171): [`ListWalk::read`] with each
/// chain the entry holds shown to the hook as its entries are read
/// (docs/adr/0130). The scan of a chain reads its entries here, with the hook
/// of the view it reads (`crate::chain::walk_chain`, docs/adr/0136;
/// `crate::records::ChainHook::walk`, docs/adr/0225, D7).
///
/// The entry is read into the place the scan names and is answered nowhere
/// else: a scan looks at one entry at a time, so it owns one place, reads each
/// entry there and lends it from there, where an entry answered as a value was
/// copied out of the place its read had filled and again where it was handed on
/// (docs/adr/0227, amendment of 2026-12-26). The place holds a default before
/// it is read into, as the place of every view does, so an entry read with a
/// hook has one, which a walk of this trait says for whoever reads by it.
///
/// Generated for every hook that is a hook of each entry type the entry's read
/// reaches, so a hook of other entry types is refused where the walk is named.
pub trait ListWalkWith<'f, H, const K: usize>: ListWalk<K, Entry<'f>: Default> {
    /// Read one entry from `reader` into `out` as [`ListWalk::read`] reads
    /// one, each chain entry it holds shown to `hook`. Where the read is
    /// refused, `out` holds what the reads made of the entry and is not to be
    /// read.
    fn read_into_with(
        reader: &mut SceReader<'f>,
        out: &mut Self::Entry<'f>,
        args: &[u8; K],
        hook: &mut H,
    );

    /// [`Self::read_into_with`] where the site that asks for the entry stands:
    /// the read of the one entry a site reads in place
    /// (`crate::codec::SoleLast`, docs/adr/0225, D7, fifteenth amendment).
    /// The walk of an entry whose codec is on its build's hot path reads it here
    /// by that codec's form held in place (docs/adr/0140), so one walk serves
    /// both roads of such a site; any other reads it as every scan does. It
    /// answers what [`Self::read_into_with`] answers of every frame.
    #[inline(always)]
    fn read_into_in_place(
        reader: &mut SceReader<'f>,
        out: &mut Self::Entry<'f>,
        args: &[u8; K],
        hook: &mut H,
    ) {
        Self::read_into_with(reader, out, args, hook);
    }
}

/// A bounded list as the bytes its entries occupy.
///
/// `span` runs from the first entry to the end of the frame the list was read
/// from, not to the end of its last entry, so that each entry is read from a
/// reader that holds what the scan's reader held at that entry: a read that
/// looks at how many bytes remain sees the same number in a walk as in the
/// scan. `count` says where the list stops.
///
/// `args` are the values the walk starts with: what the parent threads to every
/// entry, and the initial value of what a chain carries from one entry to the
/// next. `W` says how an entry is read ([`ListWalk`]); it is a type and not a
/// value, so a list is a span, a count and the carried values, and is covariant
/// in `'a`.
///
/// It is `#[repr(C)]`, the span held as [`FrameBytes`], so a codec's table
/// states the place a view holds it in ([`Held::Span`], docs/adr/0180, D2):
/// the span first, the count at [`SPAN_COUNT_AT`] and the carried values at
/// [`SPAN_ARGS_AT`].
#[repr(C)]
pub struct ListView<'a, W: ListWalk<K>, const K: usize> {
    span: FrameBytes<'a>,
    count: u32,
    args: [u8; K],
    walk: PhantomData<fn() -> W>,
}

// SAFETY: a list a view reads is laid out as `Held::Span` of its `K` says,
// which the build checks here for each `K` a table states, and below for the
// offsets of its fields.
unsafe impl<W: ListWalk<K>, const K: usize> StatedContainer for ListView<'_, W, K> {
    const HELD: Held = {
        assert!(
            K <= ROW_INPUTS,
            "a list a view reads carries at most ROW_INPUTS values"
        );
        let layout = crate::table::span_layout(K as u8);
        assert!(
            layout.size() == core::mem::size_of::<Self>()
                && layout.align() == core::mem::align_of::<Self>(),
            "a list a view reads is laid out as its table states"
        );
        Held::Span { args: K as u8 }
    };
}

/// A walk of entries of nothing: the type the offsets of a list's fields are
/// read off, which no list of a codec names.
struct NoWalk;

impl<const K: usize> ListWalk<K> for NoWalk {
    type Entry<'b> = ();

    fn read(_reader: &mut SceReader<'_>, _args: &[u8; K]) {}

    fn advance(_entry: &(), _args: &mut [u8; K]) {}
}

/// The offsets of a list's fields are those its table writes ([`Held::Span`]):
/// the span first, then the count, then the carried values.
const _: () = {
    assert!(core::mem::offset_of!(ListView<'static, NoWalk, ROW_INPUTS>, span) == 0);
    assert!(core::mem::offset_of!(ListView<'static, NoWalk, ROW_INPUTS>, count) == SPAN_COUNT_AT);
    assert!(core::mem::offset_of!(ListView<'static, NoWalk, ROW_INPUTS>, args) == SPAN_ARGS_AT);
    assert!(core::mem::offset_of!(ListView<'static, NoWalk, 0>, count) == SPAN_COUNT_AT);
};

impl<'a, W: ListWalk<K>, const K: usize> ListView<'a, W, K> {
    /// A list of `count` entries read from `span`. The generated scan is the
    /// only caller: it has just decoded exactly these entries.
    pub const fn new(span: &'a [u8], count: u32, args: [u8; K]) -> Self {
        Self {
            span: FrameBytes::new(span),
            count,
            args,
            walk: PhantomData,
        }
    }

    /// How many entries the list holds.
    pub const fn len(&self) -> usize {
        self.count as usize
    }

    /// Whether the list holds no entry.
    pub const fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// The entries in order, each decoded as it is reached.
    pub fn iter(&self) -> ListIter<'a, W, K> {
        ListIter {
            reader: SceReader::new(self.span.as_slice()),
            left: self.count,
            args: self.args,
            walk: PhantomData,
        }
    }

    /// The entry at `index`, found by walking from the start.
    pub fn get(&self, index: usize) -> Option<W::Entry<'a>> {
        self.iter().nth(index)
    }
}

impl<'a, W: ListWalk<K>, const K: usize> Default for ListView<'a, W, K> {
    /// The empty list.
    fn default() -> Self {
        Self::new(&[], 0, [0; K])
    }
}

impl<'a, W: ListWalk<K>, const K: usize> Clone for ListView<'a, W, K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<'a, W: ListWalk<K>, const K: usize> Copy for ListView<'a, W, K> {}

impl<'a, W: ListWalk<K>, const K: usize> fmt::Debug for ListView<'a, W, K>
where
    W::Entry<'a>: fmt::Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

/// Two lists are equal when they hold equal entries in the same order,
/// whatever bytes each was read from.
impl<'a, W: ListWalk<K>, const K: usize> PartialEq for ListView<'a, W, K>
where
    W::Entry<'a>: PartialEq,
{
    fn eq(&self, other: &Self) -> bool {
        self.count == other.count && self.iter().zip(other.iter()).all(|(a, b)| a == b)
    }
}

impl<'a, W: ListWalk<K>, const K: usize> IntoIterator for &ListView<'a, W, K> {
    type Item = W::Entry<'a>;
    type IntoIter = ListIter<'a, W, K>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// A list of one entry or more as its first entry and the list after it: the
/// list of a chain closed by an entry flag, whose every entry but the last has
/// the flag set (docs/adr/0065 §6 R7), held by a view whose default holds it:
/// always present, or in the arm a gate group starts in.
///
/// A [`ListView`] cannot be one entry or more by default, since a default view
/// has no bytes to read an entry from; a view's default is the destination its
/// decode fills, and a view of a codec with such a list needs one. This one's
/// default is one default entry and nothing after it, the fewest the list holds,
/// as the builder's list of one entry or more defaults to one default entry. Any
/// other gated chain needs no default list (its absence is the `Option`'s or the
/// group's), so it stays a [`ListView`] and its view holds no entry.
///
/// It is `#[repr(C)]`, the first entry first and the list after it laid out as
/// a [`ListView`] is, so a codec's table states the place a view holds it in
/// ([`Held::Headed`], docs/adr/0180, D4).
#[repr(C)]
pub struct NonEmptyListView<'a, W: ListWalk<K>, const K: usize> {
    first: W::Entry<'a>,
    rest: ListView<'a, W, K>,
}

// SAFETY: a list of one entry or more a view reads is laid out as
// `Held::Headed` of its `K` and its entry's layout says: its first entry,
// then the list after it, at the offset the walker writes it at, which the
// build checks here for each list a table states.
unsafe impl<'a, W: ListWalk<K>, const K: usize> StatedContainer for NonEmptyListView<'a, W, K> {
    const HELD: Held = {
        let Held::Span { args } = <ListView<'a, W, K> as StatedContainer>::HELD else {
            panic!("the list after the first entry is a list a view reads")
        };
        let first = core::alloc::Layout::new::<W::Entry<'a>>();
        let layout = headed_layout(first, args);
        assert!(
            core::mem::offset_of!(Self, first) == 0
                && core::mem::offset_of!(Self, rest) == headed_rest_at(first, args)
                && layout.size() == core::mem::size_of::<Self>()
                && layout.align() == core::mem::align_of::<Self>(),
            "a list of one entry or more a view reads is laid out as its table states"
        );
        Held::Headed { args, first }
    };
}

impl<'a, W: ListWalk<K>, const K: usize> NonEmptyListView<'a, W, K> {
    /// The list `list` a view's scan counted as its first entry and the list
    /// after it, the values the chain carries advanced past the first: `first`
    /// is the first entry the scan read and kept, and `first_end` where it ends
    /// among the list's bytes, which the scan's keep notes
    /// ([`Kept::first_end`](crate::chain::Kept::first_end)), so no entry is
    /// read again (docs/adr/0180, D6). `None` where the scan counted none or kept
    /// none, or where the first entry would end past the list's bytes. The
    /// generated scan is the only caller.
    pub fn scanned(
        list: ListView<'a, W, K>,
        first: Option<W::Entry<'a>>,
        first_end: usize,
    ) -> Option<Self> {
        let first = first?;
        if list.count == 0 {
            return None;
        }
        let rest = list.span.as_slice().get(first_end..)?;
        let mut args = list.args;
        W::advance(&first, &mut args);
        Some(Self {
            first,
            rest: ListView::new(rest, list.count - 1, args),
        })
    }

    /// The first entry.
    pub fn first(&self) -> &W::Entry<'a> {
        &self.first
    }

    /// How many entries the list holds, one or more.
    pub const fn len(&self) -> usize {
        1 + self.rest.len()
    }

    /// Whether the list holds no entry, which it never does.
    pub const fn is_empty(&self) -> bool {
        false
    }

    /// The entry at `index`, found by walking from the start.
    pub fn get(&self, index: usize) -> Option<W::Entry<'a>>
    where
        W::Entry<'a>: Clone,
    {
        match index {
            0 => Some(self.first.clone()),
            _ => self.rest.get(index - 1),
        }
    }
}

impl<'a, W: ListWalk<K>, const K: usize> Default for NonEmptyListView<'a, W, K>
where
    W::Entry<'a>: Default,
{
    /// One default entry and nothing after it.
    fn default() -> Self {
        Self {
            first: Default::default(),
            rest: ListView::default(),
        }
    }
}

impl<'a, W: ListWalk<K>, const K: usize> Clone for NonEmptyListView<'a, W, K>
where
    W::Entry<'a>: Clone,
{
    fn clone(&self) -> Self {
        Self {
            first: self.first.clone(),
            rest: self.rest,
        }
    }
}

impl<'a, W: ListWalk<K>, const K: usize> fmt::Debug for NonEmptyListView<'a, W, K>
where
    W::Entry<'a>: fmt::Debug + Clone,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list()
            .entry(&self.first)
            .entries(self.rest.iter())
            .finish()
    }
}

/// Two lists are equal when they hold equal entries in the same order.
impl<'a, W: ListWalk<K>, const K: usize> PartialEq for NonEmptyListView<'a, W, K>
where
    W::Entry<'a>: PartialEq,
{
    fn eq(&self, other: &Self) -> bool {
        self.first == other.first && self.rest == other.rest
    }
}

impl<'a, W: ListWalk<K>, const K: usize> crate::bounded::Entries for NonEmptyListView<'a, W, K>
where
    W::Entry<'a>: Clone,
{
    /// The first entry and the walk of the rest, held to the count the scan
    /// found as the walk of a [`ListView`] is.
    type Iter<'s>
        = crate::bounded::CountedEntries<
        core::iter::Chain<core::iter::Once<W::Entry<'a>>, ListIter<'a, W, K>>,
    >
    where
        Self: 's;

    fn entry_count(&self) -> usize {
        self.len()
    }

    fn entries(&self) -> Self::Iter<'_> {
        crate::bounded::CountedEntries::of(
            core::iter::once(self.first.clone()).chain(self.rest.iter()),
            self.len(),
        )
    }
}

/// The walk of a [`ListView`].
pub struct ListIter<'a, W: ListWalk<K>, const K: usize> {
    reader: SceReader<'a>,
    left: u32,
    args: [u8; K],
    walk: PhantomData<fn() -> W>,
}

/// A walk can be started again from where this one stands, which is how a
/// source reads a list twice (once to count it, once to write it).
impl<'a, W: ListWalk<K>, const K: usize> Clone for ListIter<'a, W, K> {
    fn clone(&self) -> Self {
        Self {
            reader: self.reader.clone(),
            left: self.left,
            args: self.args,
            walk: PhantomData,
        }
    }
}

impl<'a, W: ListWalk<K>, const K: usize> Iterator for ListIter<'a, W, K> {
    type Item = W::Entry<'a>;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        if self.left == 0 {
            return None;
        }
        self.left -= 1;
        // The scan read this entry from these bytes with these values, so it
        // reads again with no refusal; the test is there because the type
        // cannot say so (a span a caller built by hand need not be one a scan
        // read), and it ends the walk rather than yielding the entry a refused
        // read made, once per entry and not once per field.
        let entry = W::read(&mut self.reader, &self.args);
        if self.reader.failed() {
            self.left = 0;
            return None;
        }
        W::advance(&entry, &mut self.args);
        Some(entry)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (0, Some(self.left as usize))
    }
}

/// Where the one read of the views a set reads alike takes an input of a body
/// it reads (docs/adr/0225, D4, amendment of 2026-12-28), as the view that
/// calls it says it: some bits of a field of flags the read has read, or the
/// same value in every frame. The two are one computation over that field, so
/// the read asks nowhere which of them it was handed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HandedInput {
    /// The lowest bit of the field the input is.
    shift: u8,
    /// The input's bits once shifted down; none of a constant.
    mask: u8,
    /// The constant; zero of the bits of a field.
    fixed: u8,
}

impl HandedInput {
    /// The `width` bits of the field from its bit `bit`: at most the eight an
    /// input holds.
    pub const fn flag(bit: u8, width: u8) -> Self {
        let mask = if width >= 8 {
            u8::MAX
        } else {
            (1u8 << width) - 1
        };
        Self {
            shift: bit,
            mask,
            fixed: 0,
        }
    }

    /// `value` in every frame, whatever the field holds.
    pub const fn constant(value: u8) -> Self {
        Self {
            shift: 0,
            mask: 0,
            fixed: value,
        }
    }

    /// The input, where the field, one of 32 bits or fewer, holds `carrier`.
    pub fn of(self, carrier: u32) -> u8 {
        (carrier.wrapping_shr(u32::from(self.shift)) as u8 & self.mask) | self.fixed
    }

    /// [`Self::of`] of a field of 64 bits, which a 32-bit core shifts by a
    /// sequence of its own.
    pub fn of_wide(self, carrier: u64) -> u8 {
        (carrier.wrapping_shr(u32::from(self.shift)) as u8 & self.mask) | self.fixed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // An entry is one byte, plus one more when the byte is odd; the previous
    // entry's evenness is the one value a walk carries.
    #[derive(Debug, Clone, PartialEq)]
    struct Entry {
        head: u8,
        extra: Option<u8>,
        after_odd: u8,
    }

    struct Walk;

    impl ListWalk<1> for Walk {
        type Entry<'b> = Entry;

        fn read<'b>(r: &mut SceReader<'b>, a: &[u8; 1]) -> Entry {
            let head = r.take_array::<1>()[0];
            let extra = if head & 1 == 1 {
                Some(r.take_array::<1>()[0])
            } else {
                None
            };
            Entry {
                head,
                extra,
                after_odd: a[0],
            }
        }

        fn advance(e: &Entry, a: &mut [u8; 1]) {
            a[0] = u8::from(e.head & 1 == 1);
        }
    }

    static BYTES: [u8; 5] = [1, 9, 2, 3, 7];

    fn list() -> ListView<'static, Walk, 1> {
        ListView::new(&BYTES, 3, [0])
    }

    // An entry that holds a slice of the bytes it was read from, as a view of a
    // codec with a bytes field does: the lifetime of the entry is the cursor's.
    struct BorrowedWalk;

    impl ListWalk<0> for BorrowedWalk {
        type Entry<'b> = &'b [u8];

        fn read<'b>(r: &mut SceReader<'b>, _: &[u8; 0]) -> &'b [u8] {
            r.take_slice(1)
        }

        fn advance(_: &&[u8], _: &mut [u8; 0]) {}
    }

    #[test]
    fn a_walk_reads_the_entries_in_order_with_the_carried_value() {
        let entries: [Option<Entry>; 4] = {
            let mut it = list().iter();
            [it.next(), it.next(), it.next(), it.next()]
        };
        assert_eq!(
            entries[0],
            Some(Entry {
                head: 1,
                extra: Some(9),
                after_odd: 0
            })
        );
        assert_eq!(
            entries[1],
            Some(Entry {
                head: 2,
                extra: None,
                after_odd: 1
            })
        );
        assert_eq!(
            entries[2],
            Some(Entry {
                head: 3,
                extra: Some(7),
                after_odd: 0
            })
        );
        assert_eq!(entries[3], None);
    }

    #[test]
    fn a_list_knows_its_length_and_walks_again_from_the_start() {
        let l = list();
        assert_eq!(l.len(), 3);
        assert!(!l.is_empty());
        assert_eq!(l.iter().count(), 3);
        assert_eq!(l.iter().count(), 3);
        assert_eq!(
            l.get(2),
            Some(Entry {
                head: 3,
                extra: Some(7),
                after_odd: 0
            })
        );
        assert_eq!(l.get(3), None);
    }

    // A walk that counts the entries it decodes, to show what stopping early costs.
    static DECODED: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);

    struct CountingWalk;

    impl ListWalk<0> for CountingWalk {
        type Entry<'b> = u8;

        fn read<'b>(r: &mut SceReader<'b>, _: &[u8; 0]) -> u8 {
            DECODED.fetch_add(1, core::sync::atomic::Ordering::SeqCst);
            r.take_array::<1>()[0]
        }

        fn advance(_: &u8, _: &mut [u8; 0]) {}
    }

    // docs/adr/0061 §5: the iterator is the single-pass fold with early exit. A
    // fold that stops decodes the entries it visited and not the next one.
    #[test]
    fn a_fold_that_stops_decodes_no_entry_past_the_one_it_stopped_at() {
        use core::ops::ControlFlow;
        use core::sync::atomic::Ordering;

        let l: ListView<'static, CountingWalk, 0> = ListView::new(&[10, 20, 30, 40], 4, []);
        DECODED.store(0, Ordering::SeqCst);
        let stopped = l.iter().try_fold(0u32, |sum, e| {
            if e == 30 {
                ControlFlow::Break(sum)
            } else {
                ControlFlow::Continue(sum + u32::from(e))
            }
        });
        assert_eq!(stopped, ControlFlow::Break(30));
        assert_eq!(
            DECODED.load(Ordering::SeqCst),
            3,
            "the entry after the one stopped at was decoded"
        );

        DECODED.store(0, Ordering::SeqCst);
        assert_eq!(l.iter().count(), 4);
        assert_eq!(
            DECODED.load(Ordering::SeqCst),
            4,
            "a full walk decodes each entry once"
        );
    }

    #[test]
    fn a_list_of_one_entry_or_more_is_its_first_entry_and_the_walk_after_it() {
        let whole = list();
        // The first entry is two bytes: its head is odd.
        let split = NonEmptyListView::scanned(whole, whole.get(0), 2).expect("three entries");
        assert_eq!(split.len(), 3);
        assert_eq!(split.first(), &whole.get(0).expect("a first entry"));
        // The entry after the first is read with the value the first carried.
        assert_eq!(split.get(1), whole.get(1));
        assert_eq!(split.get(2), whole.get(2));
        assert_eq!(split.get(3), None);
        let none = ListView::<'static, Walk, 1>::default();
        assert!(NonEmptyListView::scanned(none, None, 0).is_none());
        // The count is the scan's: an entry kept of a list it counted none of
        // makes no list, and nor does one kept of none.
        assert!(NonEmptyListView::scanned(none, whole.get(0), 2).is_none());
        assert!(NonEmptyListView::scanned(whole, None, 2).is_none());
        // A first entry that would end past the list's bytes makes none.
        assert!(NonEmptyListView::scanned(whole, whole.get(0), 6).is_none());
    }

    // A span no scan read: its second entry is cut short. The walk yields the
    // entry it read whole and ends at the one it could not, with no panic and
    // no entry made of the zeros a refused read returns.
    #[test]
    fn a_walk_ends_where_its_reader_fails() {
        static CUT: [u8; 2] = [2, 3];
        let l: ListView<'static, Walk, 1> = ListView::new(&CUT, 3, [0]);
        let mut it = l.iter();
        assert_eq!(
            it.next(),
            Some(Entry {
                head: 2,
                extra: None,
                after_odd: 0
            })
        );
        assert_eq!(it.next(), None, "the odd entry's second byte is missing");
        assert_eq!(it.next(), None, "a walk that ended stays ended");
        assert_eq!(l.iter().count(), 1);
    }

    #[test]
    fn the_default_list_is_empty() {
        let l: ListView<'static, Walk, 1> = ListView::default();
        assert!(l.is_empty());
        assert_eq!(l.iter().count(), 0);
        assert_eq!(l.get(0), None);
    }

    #[test]
    fn lists_are_equal_by_their_entries() {
        let other: ListView<'static, Walk, 1> = ListView::new(&BYTES, 3, [0]);
        assert_eq!(list(), other);
        let shorter: ListView<'static, Walk, 1> = ListView::new(&BYTES, 2, [0]);
        assert_ne!(list(), shorter);
    }

    #[test]
    fn a_copy_walks_as_the_original_does() {
        let l = list();
        let c = l;
        assert_eq!(l.iter().count(), c.iter().count());
    }

    // An entry of a different size, to show that no entry is held.
    struct WideWalk;

    impl ListWalk<1> for WideWalk {
        type Entry<'b> = [u8; 512];

        fn read<'b>(_: &mut SceReader<'b>, _: &[u8; 1]) -> [u8; 512] {
            [0; 512]
        }

        fn advance(_: &[u8; 512], _: &mut [u8; 1]) {}
    }

    #[test]
    fn the_size_of_a_list_does_not_depend_on_what_it_holds() {
        // The whole point: a span, a count and the carried values. No entry
        // storage, whatever the entry type, and no function pointer: how an entry
        // is read is a type.
        assert_eq!(
            core::mem::size_of::<ListView<'static, WideWalk, 1>>(),
            core::mem::size_of::<ListView<'static, Walk, 1>>()
        );
        assert!(
            core::mem::size_of::<ListView<'static, Walk, 1>>()
                <= core::mem::size_of::<&[u8]>() + 2 * core::mem::size_of::<u32>()
        );
    }

    /// A list is lent for less than it lives: the regression of the defect the
    /// function pointers had, which made `ListView` invariant in `'a` and this
    /// function not compile. It is a compile-time test; calling it is not the point.
    fn lend<'long: 'short, 'short>(
        list: ListView<'long, BorrowedWalk, 0>,
    ) -> ListView<'short, BorrowedWalk, 0> {
        list
    }

    #[test]
    fn a_list_read_from_a_long_lived_buffer_is_lent_for_a_shorter_time() {
        static LONG: [u8; 3] = [10, 20, 30];
        let long: ListView<'static, BorrowedWalk, 0> = ListView::new(&LONG, 3, []);
        // A shorter lifetime than the buffer's, as a caller that keeps the view
        // in a struct of its own, or hands two views of different lifetimes to
        // one function, asks for.
        let local = [1u8, 2, 3];
        let short: ListView<'_, BorrowedWalk, 0> = ListView::new(&local, 3, []);
        fn same_lifetime<'x>(
            a: ListView<'x, BorrowedWalk, 0>,
            b: ListView<'x, BorrowedWalk, 0>,
        ) -> usize {
            a.iter().count() + b.iter().count()
        }
        assert_eq!(same_lifetime(lend(long), short), 6);
        // The entries it yields borrow from the buffer the list was read from.
        assert_eq!(long.get(1), Some(&LONG[1..2]));
    }

    /// An input a view hands the one read of its shape is the bits it names of
    /// the field, whatever the field holds besides them, and a constant is the
    /// same in every frame (docs/adr/0225, D4, amendment of 2026-12-28).
    ///
    /// Turns red where `flag` masks before it shifts or by another width, or
    /// where a constant keeps a bit of the field.
    #[test]
    fn a_handed_input_is_the_bits_its_view_names_or_its_constant() {
        const M: HandedInput = HandedInput::flag(6, 1);
        const WHOLE: HandedInput = HandedInput::flag(0, 8);
        const THREE_HIGH: HandedInput = HandedInput::flag(13, 3);
        const ONE: HandedInput = HandedInput::constant(1);
        for header in 0..=u8::MAX {
            let carrier = u32::from(header);
            assert_eq!(M.of(carrier), (header >> 6) & 1, "{header:#04x}");
            assert_eq!(WHOLE.of(carrier), header, "{header:#04x}");
            assert_eq!(ONE.of(carrier), 1, "{header:#04x}");
        }
        assert_eq!(THREE_HIGH.of(0xBFFF), 0b101);
        assert_eq!(THREE_HIGH.of_wide(0xBFFF), 0b101);
        assert_eq!(HandedInput::flag(63, 1).of_wide(1 << 63), 1);
        assert_eq!(HandedInput::flag(60, 2).of_wide(0b1101 << 60), 0b01);
        assert_eq!(ONE.of_wide(u64::MAX), 1);
    }
}
