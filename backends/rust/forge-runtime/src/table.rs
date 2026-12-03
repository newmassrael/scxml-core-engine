// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A cold codec read as a table of its fields, and a cold chain read by a table
//! of its rule (docs/adr/0155).
//!
//! A codec read once per entity, session or link event, and not on a build's
//! per-message path, costs nearly nothing per read and a whole printed body per
//! codec. Such a codec is generated as a [`FieldTable`]: one [`Row`] per field in
//! wire order, each saying how the field is read and what gates it. One walker,
//! [`read_table`], out of line and generic over nothing, reads every table; what
//! differs from codec to codec is the table and the stores of its value, which
//! the value says through [`TableOut`], one method per kind of store, each a
//! `match` on the row's index.
//!
//! The walker keeps the number each row read, so a gate, a length and the inputs
//! a body is handed are bit ranges ([`Bits`]) of rows already read or of the
//! inputs the codec itself is handed. A table is checked when it is made
//! ([`FieldTable::new`], in the `static` that holds it): every row reads only
//! rows before it, so the walker's reads are total.
//!
//! A chain of a cold codec whose kinds no gate reads is a [`ChainTable`]: how it
//! ends, its depth, the bit of an entry's identifier carrier that says another
//! entry follows, and the bits it carries to the next entry. One routine,
//! [`read_chain_table`], reads every such chain; the entry is read and held by a
//! [`ChainEntries`], which [`HeldEntries`] is for every list.
//!
//! Every read goes through the frame's reader (docs/adr/0128): it is total, the
//! first refusal recorded is the frame's verdict, and no read returns early.
//!
//! A codec's table of its value's layout (docs/adr/0180) supersedes the walker
//! above, which stays until the generator prints the new tables: a
//! [`CodecTable`] states where each field is in the value and how it is on
//! the wire, one row per field, and one decoder and one encoder, generic over
//! nothing, read and write every table, reaching each field by its offset
//! through a place whose layout the runtime states ([`Maybe`],
//! [`FrameBytes`], [`FrameText`], [`FrameSlice`], the containers of
//! `sce-portable-bytes`). A type is read and written through the safe entry
//! points ([`read`], [`read_hooked`], [`read_in_place`], [`write`],
//! [`measure`]) over its [`TableType`], and a read over its [`TableLayout`]
//! too, which generated code alone implements. [`Bits`], [`Gate`] and [`Source`] are the vocabulary of both:
//! in a [`CodecTable`] a [`Source::Row`] names the slot of the walker's frame
//! a row keeps its number at ([`CodecRow::keep`]).

mod entry;
mod layout;
mod rows;
mod walker;
#[cfg(test)]
mod walker_tests;

pub use self::entry::{
    measure, measure_setting, read, read_handed, read_hooked, read_in_place, read_in_place_handed,
    write, write_setting, write_total, write_total_setting, ChainHookOf, ErasedSink, NoHook,
    ShownEntry, TableHook,
};
pub use self::layout::{
    place_is, FrameBytes, FrameRun, FrameSlice, FrameText, LendsFor, Maybe, StatedContainer,
    StatedProfile, StatedScalar, StatedString, StatesBytes, StatesList, StatesStr, TableLayout,
    TableType,
};
pub(crate) use self::rows::{headed_layout, headed_rest_at, span_layout};
pub use self::rows::{
    ArmBody, ArmRow, Bound, BuiltArm, CodecRow, CodecTable, Count, Derivation, DerivedFrom, Form,
    Held, Order, Otherwise, Presence, Scalar, StringHeld, TableForm, TableKey, VariantRows,
    KEPT_NUMBERS, SHOWN_ENTRY_ALIGN, SHOWN_ENTRY_BYTES, SPAN_ARGS_AT, SPAN_COUNT_AT,
};
pub use self::walker::SetFlag;

use crate::chain::{close_chain, take_one, ChainEnd};
use crate::codec::{push_keeping, CodecError, NoKinds, SceSink};
use crate::reader::SceReader;
use crate::storage::HeldList;

/// The most rows a [`FieldTable`] holds: the size of the frame of numbers the
/// walker keeps while it reads one.
pub const TABLE_ROWS: usize = 32;

/// The most inputs a row hands the body it reads ([`Read::Body`]; of a
/// [`CodecTable`], [`Form::Nested`] and [`Form::List`]).
pub const ROW_INPUTS: usize = 4;

/// Where the number a [`Bits`] reads is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// In a [`FieldTable`], the number the row at this index read: a row before
    /// the one that reads it, which [`FieldTable::new`] checks. In a
    /// [`CodecTable`], the number kept at this slot of the walker's frame
    /// ([`CodecRow::keep`]) by a row before the one that reads it, which
    /// [`CodecTable::new`] checks.
    Row(u8),
    /// The input at this index the codec is handed (a `<sce:flag-input>`), zero
    /// where the codec is handed fewer.
    Input(u8),
}

/// A bit range of a number: `(number >> shift) & mask`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bits {
    /// Where the number is.
    pub from: Source,
    /// The lowest bit of the range.
    pub shift: u8,
    /// The range's bits once shifted down.
    pub mask: u64,
}

impl Bits {
    /// The whole number at `from`: a length, a count.
    pub const fn whole(from: Source) -> Self {
        Self {
            from,
            shift: 0,
            mask: u64::MAX,
        }
    }

    /// The `width` bits of the number at `from` from its bit `shift`: a flag
    /// of a carrier, a tag.
    pub const fn range(from: Source, shift: u8, width: u8) -> Self {
        let mask = if width >= 64 {
            u64::MAX
        } else {
            (1u64 << width) - 1
        };
        Self { from, shift, mask }
    }

    /// Whether the range reads only a row before the row at `at`, or an input.
    const fn before(self, at: usize) -> bool {
        match self.from {
            Source::Row(row) => (row as usize) < at,
            Source::Input(_) => true,
        }
    }

    /// The range's value, `frame` holding the numbers of the rows read so far
    /// and `inputs` the codec's inputs.
    fn of(self, frame: &[u64; TABLE_ROWS], inputs: &[u64]) -> u64 {
        let number = match self.from {
            Source::Row(row) => frame.get(usize::from(row)).copied().unwrap_or(0),
            Source::Input(input) => inputs.get(usize::from(input)).copied().unwrap_or(0),
        };
        number.checked_shr(u32::from(self.shift)).unwrap_or(0) & self.mask
    }
}

/// Whether a row is read (`sce:present-if` on a flag).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gate {
    /// Always read.
    Always,
    /// Read where the range is not zero.
    Set(Bits),
    /// Read where the range is zero.
    Clear(Bits),
    /// Read where any of the clauses is open: `sce:present-if` of `a || b`,
    /// each clause a [`Gate::Set`] or a [`Gate::Clear`].
    Any(&'static [Gate]),
}

impl Gate {
    /// Whether the gate reads only rows before the row at `at`, or inputs,
    /// and a disjunction is of one clause or more, each a flag.
    const fn before(self, at: usize) -> bool {
        match self {
            Gate::Always => true,
            Gate::Set(bits) | Gate::Clear(bits) => bits.before(at),
            Gate::Any(clauses) => {
                let mut c = 0;
                while c < clauses.len() {
                    match clauses[c] {
                        Gate::Set(bits) | Gate::Clear(bits) => {
                            if !bits.before(at) {
                                return false;
                            }
                        }
                        Gate::Always | Gate::Any(_) => return false,
                    }
                    c += 1;
                }
                !clauses.is_empty()
            }
        }
    }

    /// Whether the row it gates is read.
    fn open(self, frame: &[u64; TABLE_ROWS], inputs: &[u64]) -> bool {
        match self {
            Gate::Always => true,
            Gate::Set(bits) => bits.of(frame, inputs) != 0,
            Gate::Clear(bits) => bits.of(frame, inputs) == 0,
            Gate::Any(clauses) => clauses.iter().any(|clause| clause.open(frame, inputs)),
        }
    }
}

/// How a row's field is read, and the number the row keeps for the rows after
/// it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Read {
    /// An unsigned integer of `bytes` bytes, 1 to 8, most significant first
    /// where `big`: a flags carrier, a fixed field. The row keeps the integer.
    Uint {
        /// How many bytes the integer is.
        bytes: u8,
        /// Whether its first byte is its most significant.
        big: bool,
    },
    /// A ZInt held to `bits`, 16, 32 or 64: a wider value is
    /// `VleWidthOverflow`. The row keeps the integer.
    Zint {
        /// The width the ZInt is held to.
        bits: u8,
    },
    /// The bytes whose count is the number `len` plus `plus`
    /// (`sce:length-arith`, docs/adr/0173 decision 2), at most `max`: a count
    /// past `max`, or one the arithmetic takes below zero, is
    /// `LengthOutOfRange`. The row keeps the number `len` reads.
    Bytes {
        /// The number the count is read off.
        len: Bits,
        /// What the count is beside that number: the bytes are `len + plus`.
        plus: i8,
        /// The most bytes the field holds.
        max: u64,
    },
    /// [`Read::Bytes`] that are UTF-8, or `InvalidUtf8`.
    Text {
        /// The number the count of bytes is read off.
        len: Bits,
        /// What the count is beside that number.
        plus: i8,
        /// The most bytes the field holds.
        max: u64,
    },
    /// What the value reads itself, handed `inputs` ([`TableOut::read`]): an
    /// embedded body, a variant arm by its tag, a list. The row keeps the number
    /// the read answers: of a chain, the kinds of entry it holds that a later
    /// gate asks of it, a bit for each (`<chain>.has(<id>)`); of any other
    /// body, zero.
    Body {
        /// What the read is handed, at most [`ROW_INPUTS`].
        inputs: &'static [Bits],
    },
    /// The arm of a variant (docs/adr/0173, decision 1): the tag is the range
    /// `tag` of a row before it, the arm the one of `table` the tag names, or
    /// the default, and the arm's body is read by its own table into the
    /// value's arm ([`TableOut::arm`]). The row keeps the tag.
    Variant {
        /// The tag: a bit range of a row before it, the excepted bits of a
        /// masked tag cleared by its mask (docs/adr/0100 section 1.1).
        tag: Bits,
        /// The arms and the default.
        table: &'static VariantTable,
    },
}

impl Read {
    /// Whether the read is one the walker makes, and reads only rows before
    /// the row at `at`, or inputs.
    const fn well_formed(self, at: usize) -> bool {
        match self {
            Read::Uint { bytes, .. } => matches!(bytes, 1..=8),
            Read::Zint { bits } => matches!(bits, 16 | 32 | 64),
            Read::Bytes { len, .. } | Read::Text { len, .. } => len.before(at),
            Read::Body { inputs } => {
                if inputs.len() > ROW_INPUTS {
                    return false;
                }
                let mut i = 0;
                while i < inputs.len() {
                    if !inputs[i].before(at) {
                        return false;
                    }
                    i += 1;
                }
                true
            }
            Read::Variant { tag, table } => tag.before(at) && table.before(at),
        }
    }
}

/// The most arms a [`VariantTable`] holds: a variant of more arms is printed
/// (docs/adr/0173, decision 1).
pub const VARIANT_ARMS: usize = 16;

/// One arm of a variant a table reads ([`Read::Variant`]): the tag that names
/// it, the table of its body and the numbers its body is handed, the inputs of
/// the arm's codec as ranges of rows before the variant or of the codec's own
/// inputs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VariantArm {
    /// The tag that names the arm.
    pub tag: u64,
    /// The table of the arm's body.
    pub table: &'static FieldTable,
    /// What the arm's body is handed, at most [`ROW_INPUTS`].
    pub inputs: &'static [Bits],
}

/// What a variant reads where its tag names no arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VariantDefault {
    /// No default arm: the tag is refused with `UndeclaredEnumValue`, as the
    /// printed read refuses a tag no arm takes, and no body is read.
    Refused,
    /// The default arm, whose body is read by `table`, handed `inputs`.
    Table {
        /// The table of the default arm's body.
        table: &'static FieldTable,
        /// What the default arm's body is handed, at most [`ROW_INPUTS`].
        inputs: &'static [Bits],
    },
}

/// The arms of a variant a table reads, in ascending tag order, and its
/// default (docs/adr/0173, decision 1). Made by [`VariantTable::new`] only,
/// which checks it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VariantTable {
    arms: &'static [VariantArm],
    otherwise: VariantDefault,
}

impl VariantTable {
    /// The variant of `arms` and the default `otherwise`, checked: at most
    /// [`VARIANT_ARMS`] arms in ascending tag order, each tag once, and no body
    /// handed more than [`ROW_INPUTS`] numbers. Made where the table that
    /// holds it is, so a variant that breaks one of these does not compile.
    pub const fn new(arms: &'static [VariantArm], otherwise: VariantDefault) -> Self {
        assert!(
            arms.len() <= VARIANT_ARMS,
            "a variant table holds at most VARIANT_ARMS arms"
        );
        let mut a = 0;
        while a < arms.len() {
            assert!(
                arms[a].inputs.len() <= ROW_INPUTS,
                "a variant's arm is handed at most ROW_INPUTS numbers"
            );
            assert!(
                a == 0 || arms[a - 1].tag < arms[a].tag,
                "a variant table's arms are in ascending tag order, each tag once"
            );
            a += 1;
        }
        if let VariantDefault::Table { inputs, .. } = otherwise {
            assert!(
                inputs.len() <= ROW_INPUTS,
                "a variant's arm is handed at most ROW_INPUTS numbers"
            );
        }
        Self { arms, otherwise }
    }

    /// The arms, in ascending tag order.
    pub const fn arms(&self) -> &'static [VariantArm] {
        self.arms
    }

    /// What the variant reads where its tag names no arm.
    pub const fn otherwise(&self) -> VariantDefault {
        self.otherwise
    }

    /// Whether every number an arm is handed is of a row before the row at
    /// `at`, or an input.
    const fn before(&self, at: usize) -> bool {
        let mut a = 0;
        while a < self.arms.len() {
            let inputs = self.arms[a].inputs;
            let mut i = 0;
            while i < inputs.len() {
                if !inputs[i].before(at) {
                    return false;
                }
                i += 1;
            }
            a += 1;
        }
        if let VariantDefault::Table { inputs, .. } = self.otherwise {
            let mut i = 0;
            while i < inputs.len() {
                if !inputs[i].before(at) {
                    return false;
                }
                i += 1;
            }
        }
        true
    }

    /// The place of the arm `tag` names, by a search over the arms; the count
    /// of the arms, the default's place, where it names none.
    fn place(&self, tag: u64) -> usize {
        self.arms
            .binary_search_by_key(&tag, |arm| arm.tag)
            .unwrap_or(self.arms.len())
    }

    /// The tag of the arm `at` names: its own for a known arm, and the one it
    /// holds for the default.
    fn tag_of(&self, at: ArmAt) -> u64 {
        self.arms.get(at.index).map_or(at.tag, |arm| arm.tag)
    }

    /// The table of the body of the arm at `place` and the numbers it is
    /// handed: a known arm's, or the default's at the count of the arms;
    /// `None` where there is no such arm.
    fn body(&self, place: usize) -> Option<(&'static FieldTable, &'static [Bits])> {
        match self.arms.get(place) {
            Some(arm) => Some((arm.table, arm.inputs)),
            None if place == self.arms.len() => match self.otherwise {
                VariantDefault::Table { table, inputs } => Some((table, inputs)),
                VariantDefault::Refused => None,
            },
            None => None,
        }
    }
}

/// The arm of a variant a value holds: its place among the variant's arms, the
/// default's being their count, and its tag, which a default arm holds and a
/// known arm's table states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArmAt {
    /// The arm's place.
    pub index: usize,
    /// The arm's tag.
    pub tag: u64,
}

/// The arm of the variant of a row a source says the value holds, and the
/// source of the arm's body ([`TableSource::arm`]).
pub struct ArmSource<'s, E: core::fmt::Debug> {
    /// The arm.
    pub at: ArmAt,
    /// The source of its body, read by the arm's table.
    pub rows: &'s dyn TableSource<E>,
}

/// One field of a [`FieldTable`]: how it is read and what gates it. Its place
/// in the value is its index in the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row {
    /// How the field is read.
    pub read: Read,
    /// Whether it is read.
    pub gate: Gate,
}

/// What a number the encode derives is computed from (docs/adr/0058): the
/// count of bytes a length says or the flag a gated field is announced by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Derived {
    /// 1 where the field of this row is present, 0 where it is not.
    Present(u8),
    /// The count of bytes of the field of this row ([`Read::Bytes`],
    /// [`Read::Text`]), less what the row's count adds to the number it is
    /// written as.
    Count(u8),
    /// The tag of the arm of the variant of this row ([`Read::Variant`]) the
    /// value holds (docs/adr/0173, decision 1).
    Tag(u8),
    /// The number at this place among the numbers the value says through the
    /// bodies it holds ([`TableSource::said`], docs/adr/0173 decision 2): an
    /// input an embedded body says. Where the source says none, the bits keep
    /// the number the value presents.
    Said(u8),
}

/// A number the encode writes into a row's bits rather than reading it from the
/// value: `into` (of a [`Source::Row`]) is set to what `from` computes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Derive {
    /// The bits of the row it is written into.
    pub into: Bits,
    /// What it is computed from.
    pub from: Derived,
}

impl Derive {
    /// Whether the derive writes into a row of a table of `rows` rows and is
    /// computed from rows of it.
    const fn within(self, rows: usize) -> bool {
        let into = match self.into.from {
            Source::Row(row) => (row as usize) < rows,
            Source::Input(_) => false,
        };
        let from = match self.from {
            Derived::Present(row) | Derived::Count(row) | Derived::Tag(row) => {
                (row as usize) < rows
            }
            Derived::Said(_) => true,
        };
        into && from
    }
}

/// The fields of a cold codec in wire order, read by [`read_table`] and written
/// by [`write_table`] (docs/adr/0155), and the numbers its encode derives. Made
/// by [`FieldTable::new`] or [`FieldTable::with_derived`] only, which check it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldTable {
    rows: &'static [Row],
    derived: &'static [Derive],
}

impl FieldTable {
    /// The table of `rows`, checked: at most [`TABLE_ROWS`] rows, each read one
    /// the walker makes, and every number a row reads that of a row before it.
    /// Made in the `static` that holds a codec's table, so a table that breaks
    /// one of these does not compile.
    pub const fn new(rows: &'static [Row]) -> Self {
        Self::with_derived(rows, &[])
    }

    /// [`Self::new`] of a codec whose encode derives the numbers `derived`, each
    /// checked to write into a row of the table and to be computed from rows of
    /// it.
    pub const fn with_derived(rows: &'static [Row], derived: &'static [Derive]) -> Self {
        assert!(
            rows.len() <= TABLE_ROWS,
            "a field table holds at most TABLE_ROWS rows"
        );
        let mut at = 0;
        while at < rows.len() {
            assert!(
                rows[at].gate.before(at),
                "a row's gate reads a row before it or an input, each clause a flag"
            );
            assert!(
                rows[at].read.well_formed(at),
                "a row's read is one the walker makes, over rows before it or inputs"
            );
            at += 1;
        }
        let mut d = 0;
        while d < derived.len() {
            assert!(
                derived[d].within(rows.len()),
                "a derived number is written into a row of the table from rows of it"
            );
            d += 1;
        }
        Self { rows, derived }
    }

    /// The rows, in wire order.
    pub const fn rows(&self) -> &'static [Row] {
        self.rows
    }
}

/// The stores of a value a [`FieldTable`] is read into, by the index of each
/// row: the part of a cold codec's read that is the codec's own. A generated
/// codec implements it once for each form of its value. A method of a kind of
/// store no row of the codec's table makes is left as provided, which stores
/// nothing.
pub trait TableOut<'f> {
    /// The number the row `row` read ([`Read::Uint`], [`Read::Zint`]).
    fn number(&mut self, row: usize, value: u64) {
        let _ = (row, value);
    }

    /// The bytes the row `row` read ([`Read::Bytes`]), within the row's bound:
    /// `CapacityExceeded` where the value's storage does not hold them, which
    /// the walker notes and reads on (docs/adr/0077 §7); any other refusal is
    /// recorded as the frame's.
    fn bytes(&mut self, row: usize, bytes: &'f [u8]) -> Result<(), CodecError> {
        let _ = (row, bytes);
        Ok(())
    }

    /// The text the row `row` read ([`Read::Text`]), answered as
    /// [`Self::bytes`] answers.
    fn text(&mut self, row: usize, text: &'f str) -> Result<(), CodecError> {
        let _ = (row, text);
        Ok(())
    }

    /// Read the field of the row `row` from `reader`, handed `inputs`
    /// ([`Read::Body`]): the body, the arm or the list the value holds there,
    /// each read by its own function. The answer is the number the row keeps
    /// for the gates after it: the kinds of entry a chain read holds, a bit for
    /// each kind a later gate asks of it, and zero for any other body.
    fn read(&mut self, row: usize, reader: &mut SceReader<'f>, inputs: &[u64]) -> u64 {
        let _ = (row, reader, inputs);
        0
    }

    /// The field of the row `row` is not on the wire: its gate is closed.
    fn absent(&mut self, row: usize) {
        let _ = row;
    }

    /// The value holds the arm at `arm` of the variant of the row `row`
    /// ([`Read::Variant`]), whose tag is `tag`: the default's at the count of
    /// the variant's arms, which holds the tag. The answer is the stores of the
    /// arm's body, which its table is read into, the arm installed where the
    /// value held another; `None` stores nothing of it, and the body is read
    /// past.
    fn arm(&mut self, row: usize, arm: usize, tag: u64) -> Option<&mut dyn TableOut<'f>> {
        let _ = (row, arm, tag);
        None
    }
}

/// The stores of a value that stores nothing: a body a value holds no arm
/// for, read past ([`TableOut::arm`]).
struct Discard;

impl TableOut<'_> for Discard {}

/// Read the fields of `table` from `reader` into `out`, the codec being handed
/// `inputs`: the read of every cold codec, one function for every table
/// (docs/adr/0155).
///
/// Each row is read in order where its gate is open, its value stored through
/// `out`, and its field is stored absent where it is closed. Every read is total
/// and the first refusal recorded in `reader` is the frame's verdict
/// (docs/adr/0128): a row past a refusal reads nothing and is stored as what a
/// total read answers.
#[inline(never)]
pub fn read_table<'f>(
    reader: &mut SceReader<'f>,
    table: &FieldTable,
    inputs: &[u64],
    out: &mut dyn TableOut<'f>,
) {
    let mut frame = [0u64; TABLE_ROWS];
    for (at, row) in table.rows.iter().enumerate() {
        let kept = if row.gate.open(&frame, inputs) {
            read_row(reader, row.read, at, &frame, inputs, out)
        } else {
            out.absent(at);
            0
        };
        if let Some(slot) = frame.get_mut(at) {
            *slot = kept;
        }
    }
}

/// Read one row's field and store it, answering the number the row keeps.
fn read_row<'f>(
    reader: &mut SceReader<'f>,
    read: Read,
    at: usize,
    frame: &[u64; TABLE_ROWS],
    inputs: &[u64],
    out: &mut dyn TableOut<'f>,
) -> u64 {
    match read {
        Read::Uint { bytes, big } => {
            let value = read_uint(reader, bytes, big);
            out.number(at, value);
            value
        }
        Read::Zint { bits } => {
            let value = match bits {
                16 => u64::from(reader.read_vle_u16()),
                32 => u64::from(reader.read_vle_u32()),
                _ => reader.read_vle_u64(),
            };
            out.number(at, value);
            value
        }
        Read::Bytes { len, plus, max } => {
            let number = len.of(frame, inputs);
            let bytes = take_counted(reader, number, plus, max);
            let held = out.bytes(at, bytes);
            reader.hold(held);
            number
        }
        Read::Text { len, plus, max } => {
            let number = len.of(frame, inputs);
            let bytes = take_counted(reader, number, plus, max);
            let text =
                reader.settle(core::str::from_utf8(bytes).map_err(|_| CodecError::InvalidUtf8));
            let held = out.text(at, text);
            reader.hold(held);
            number
        }
        Read::Body { inputs: wanted } => {
            let handed = body_inputs(wanted, frame, inputs);
            let count = wanted.len().min(ROW_INPUTS);
            out.read(at, reader, &handed[..count])
        }
        Read::Variant {
            tag,
            table: variant,
        } => {
            let tag = tag.of(frame, inputs);
            let place = variant.place(tag);
            match variant.body(place) {
                Some((body, wanted)) => {
                    let handed = body_inputs(wanted, frame, inputs);
                    let count = wanted.len().min(ROW_INPUTS);
                    match out.arm(at, place, tag) {
                        Some(stores) => read_table(reader, body, &handed[..count], stores),
                        None => read_table(reader, body, &handed[..count], &mut Discard),
                    }
                }
                None => reader.fail(CodecError::UndeclaredEnumValue),
            }
            tag
        }
    }
}

/// The numbers a body row hands its read or its write: each range `wanted`
/// names, over `frame` and the codec's `inputs`, the first [`ROW_INPUTS`].
fn body_inputs(wanted: &[Bits], frame: &[u64; TABLE_ROWS], inputs: &[u64]) -> [u64; ROW_INPUTS] {
    let mut handed = [0u64; ROW_INPUTS];
    for (slot, bits) in handed.iter_mut().zip(wanted) {
        *slot = bits.of(frame, inputs);
    }
    handed
}

/// An unsigned integer of `bytes` bytes, consumed; zero and `NeedMoreBytes`
/// recorded where fewer remain.
fn read_uint(reader: &mut SceReader<'_>, bytes: u8, big: bool) -> u64 {
    let raw = reader.take_slice(usize::from(bytes));
    if big {
        raw.iter().fold(0, |value, &b| (value << 8) | u64::from(b))
    } else {
        raw.iter()
            .rev()
            .fold(0, |value, &b| (value << 8) | u64::from(b))
    }
}

/// The next `number + plus` bytes, consumed, the count being at most `max`: a
/// longer count, or one the arithmetic takes below zero, is `LengthOutOfRange`,
/// recorded before the bytes are asked for, as a printed read of a
/// length-prefixed field records it.
fn take_counted<'f>(reader: &mut SceReader<'f>, number: u64, plus: i8, max: u64) -> &'f [u8] {
    let count = if plus >= 0 {
        number.checked_add(plus.unsigned_abs().into())
    } else {
        number.checked_sub(plus.unsigned_abs().into())
    };
    let count = match count {
        Some(count) if count <= max => count,
        _ => {
            reader.fail(CodecError::LengthOutOfRange);
            0
        }
    };
    let n = reader.settle(usize::try_from(count).map_err(|_| CodecError::NeedMoreBytes));
    reader.take_slice(n)
}

/// The number a count of `bytes` bytes is written as where the count is that
/// number plus `plus` ([`Read::Bytes`]).
fn count_number(bytes: u64, plus: i8) -> u64 {
    if plus >= 0 {
        bytes.saturating_sub(plus.unsigned_abs().into())
    } else {
        bytes.saturating_add(plus.unsigned_abs().into())
    }
}

/// What the count of the byte string or the text of the row `row` of `table`
/// is beside the number it is written as; zero for any other row.
fn plus_of(table: &FieldTable, row: usize) -> i8 {
    match table.rows.get(row).map(|row| row.read) {
        Some(Read::Bytes { plus, .. } | Read::Text { plus, .. }) => plus,
        _ => 0,
    }
}

/// What a value written by a [`FieldTable`] says, by the index of each row: the
/// part of a cold codec's write that is the codec's own, read off a source of
/// the value (docs/adr/0058). A generated codec implements it once over its
/// source; `E` is the error of the sink it writes to. A method of a kind of field
/// no row of the codec's table holds is left as provided.
pub trait TableSource<E: core::fmt::Debug> {
    /// The number of the row `row` ([`Read::Uint`], [`Read::Zint`]).
    fn number(&self, row: usize) -> u64 {
        let _ = row;
        0
    }

    /// Whether the field of the row `row` is present: what a
    /// [`Derived::Present`] computes. Whether a gated row is written is its
    /// gate's, as whether it is read is.
    fn present(&self, row: usize) -> bool {
        let _ = row;
        true
    }

    /// How many bytes the row `row` holds ([`Read::Bytes`]), or a text's UTF-8
    /// bytes ([`Read::Text`]): the number a length derived from it is.
    fn byte_count(&self, row: usize) -> usize {
        let _ = row;
        0
    }

    /// Write the bytes of the row `row` into `sink`: a byte string as the run
    /// of slices its source presents, one write for each slice (docs/adr/0171,
    /// decision 7), a text as its UTF-8 bytes.
    fn write_bytes(&self, row: usize, sink: &mut dyn SceSink<Error = E>) -> Result<(), E> {
        let _ = (row, sink);
        Ok(())
    }

    /// Write the field of the row `row` ([`Read::Body`]) into `sink`, handed
    /// `inputs`: the body, the arm or the list, each by its own codec's write.
    /// The inputs are the row's, read off the numbers the write derived, as
    /// [`TableOut::read`] is handed them off the numbers the read read.
    fn write(
        &self,
        row: usize,
        sink: &mut dyn SceSink<Error = E>,
        inputs: &[u64],
    ) -> Result<(), E> {
        let _ = (row, sink, inputs);
        Ok(())
    }

    /// The number at `index` among those the value says through the bodies it
    /// holds ([`Derived::Said`]): an input an embedded body says, where the
    /// value holds the body; `None` where it does not, and the bits the number
    /// derives keep what the value presents.
    fn said(&self, index: usize) -> Option<u64> {
        let _ = index;
        None
    }

    /// The arm of the variant of the row `row` ([`Read::Variant`]) the value
    /// holds, and the source of its body, which the arm's table writes;
    /// `None` says no arm, and the variant writes no body and a tag of zero.
    fn arm(&self, row: usize) -> Option<ArmSource<'_, E>> {
        let _ = row;
        None
    }
}

/// A sink a [`TableSource`] is handed, held as a sized value, so that a codec's
/// write generic over its sink writes through it: every write is the inner
/// sink's own.
pub struct DynSink<'s, E: core::fmt::Debug>(pub &'s mut dyn SceSink<Error = E>);

impl<E: core::fmt::Debug> SceSink for DynSink<'_, E> {
    type Error = E;

    fn write_bytes(&mut self, bytes: &[u8]) -> Result<(), E> {
        self.0.write_bytes(bytes)
    }

    fn position(&self) -> usize {
        self.0.position()
    }

    fn write_u8(&mut self, b: u8) -> Result<(), E> {
        self.0.write_u8(b)
    }

    fn write_u16_le(&mut self, v: u16) -> Result<(), E> {
        self.0.write_u16_le(v)
    }

    fn write_u16_be(&mut self, v: u16) -> Result<(), E> {
        self.0.write_u16_be(v)
    }

    fn write_u32_le(&mut self, v: u32) -> Result<(), E> {
        self.0.write_u32_le(v)
    }

    fn write_u32_be(&mut self, v: u32) -> Result<(), E> {
        self.0.write_u32_be(v)
    }

    fn write_u64_le(&mut self, v: u64) -> Result<(), E> {
        self.0.write_u64_le(v)
    }

    fn write_u64_be(&mut self, v: u64) -> Result<(), E> {
        self.0.write_u64_be(v)
    }

    fn write_vle_inner(&mut self, value: u64, max_bits: u32) -> Result<(), E> {
        self.0.write_vle_inner(value, max_bits)
    }

    fn write_vle_u16(&mut self, v: u16) -> Result<(), E> {
        self.0.write_vle_u16(v)
    }

    fn write_vle_u32(&mut self, v: u32) -> Result<(), E> {
        self.0.write_vle_u32(v)
    }

    fn write_vle_u64(&mut self, v: u64) -> Result<(), E> {
        self.0.write_vle_u64(v)
    }
}

/// Write the fields of `table` that `src` says into `sink`, the codec being
/// handed `inputs`: the write of every cold codec whose encode refuses no
/// value, one function for every table and sink error (docs/adr/0155 section
/// 3).
///
/// The number of each row is the value's, or the count of its bytes, with the
/// bits each of the table's derives computes written over it; then each row is
/// written in order where its gate is open over those numbers and `inputs`,
/// the one rule [`read_table`] reads it by, so a frame written is read back
/// row for row. A body row's number is zero here: a table whose gate reads the
/// kinds a chain's read answers is read by its table and written by its
/// printed encode. The only error is the sink's (docs/adr/0065): a byte string or
/// a text is held to its row's bound by its type in every codec whose encode
/// refuses no value, which is the only codec a table is written for.
#[inline(never)]
pub fn write_table<E: core::fmt::Debug>(
    sink: &mut dyn SceSink<Error = E>,
    table: &FieldTable,
    inputs: &[u64],
    src: &dyn TableSource<E>,
) -> Result<(), E> {
    let mut frame = [0u64; TABLE_ROWS];
    for ((at, row), slot) in table.rows.iter().enumerate().zip(frame.iter_mut()) {
        *slot = match row.read {
            Read::Uint { .. } | Read::Zint { .. } => src.number(at),
            Read::Bytes { .. } | Read::Text { .. } => src.byte_count(at) as u64,
            Read::Body { .. } => 0,
            Read::Variant { table: variant, .. } => {
                src.arm(at).map_or(0, |arm| variant.tag_of(arm.at))
            }
        };
    }
    for derive in table.derived {
        let value = match derive.from {
            Derived::Present(row) => u64::from(src.present(usize::from(row))),
            Derived::Count(row) => {
                let at = usize::from(row);
                count_number(src.byte_count(at) as u64, plus_of(table, at))
            }
            // The tag the variant's row holds, of the arm the value holds.
            Derived::Tag(row) => frame.get(usize::from(row)).copied().unwrap_or(0),
            // A number a body the value holds says, where it holds the body.
            Derived::Said(index) => match src.said(usize::from(index)) {
                Some(said) => said,
                None => continue,
            },
        };
        if let Source::Row(row) = derive.into.from {
            if let Some(slot) = frame.get_mut(usize::from(row)) {
                let shift = u32::from(derive.into.shift);
                let place = derive.into.mask.checked_shl(shift).unwrap_or(0);
                let bits = (value & derive.into.mask).checked_shl(shift).unwrap_or(0);
                *slot = (*slot & !place) | bits;
            }
        }
    }
    for (at, row) in table.rows.iter().enumerate() {
        if !row.gate.open(&frame, inputs) {
            continue;
        }
        let number = frame.get(at).copied().unwrap_or(0);
        match row.read {
            Read::Uint { bytes, big } => write_uint(sink, number, bytes, big)?,
            Read::Zint { bits } => sink.write_vle_inner(number, u32::from(bits))?,
            Read::Bytes { max, .. } | Read::Text { max, .. } => {
                debug_assert!(
                    src.byte_count(at) as u64 <= max,
                    "a byte string or a text written by a table is held to its row's bound"
                );
                src.write_bytes(at, sink)?;
            }
            Read::Body { inputs: wanted } => {
                let handed = body_inputs(wanted, &frame, inputs);
                let count = wanted.len().min(ROW_INPUTS);
                src.write(at, sink, &handed[..count])?;
            }
            Read::Variant { table: variant, .. } => {
                // The body of the arm the value holds, written by the arm's
                // table.
                if let Some(arm) = src.arm(at) {
                    if let Some((body, wanted)) = variant.body(arm.at.index) {
                        let handed = body_inputs(wanted, &frame, inputs);
                        let count = wanted.len().min(ROW_INPUTS);
                        write_table(sink, body, &handed[..count], arm.rows)?;
                    }
                }
            }
        }
    }
    Ok(())
}

/// Write the fields of `table` that `envelope` says into `sink`, the codec
/// being handed `inputs`, its variant holding the arm `arm`, whose body
/// `body` says (docs/adr/0173, decision 1): the write of a cold codec with a
/// variant whose value holds that arm, and the one call of the entry of an arm
/// (docs/adr/0171, decision 2).
///
/// It is [`write_table`] over a source that says the envelope's rows as
/// `envelope` says them and the arm as `arm` and `body` say it: the tag the
/// table derives is the arm's, and the arm's body is written by the arm's
/// table. The only error is the sink's, as [`write_table`]'s.
pub fn write_table_arm<E: core::fmt::Debug>(
    sink: &mut dyn SceSink<Error = E>,
    table: &FieldTable,
    inputs: &[u64],
    envelope: &dyn TableSource<E>,
    arm: ArmAt,
    body: &dyn TableSource<E>,
) -> Result<(), E> {
    write_table(
        sink,
        table,
        inputs,
        &ArmEntry {
            envelope,
            arm,
            body,
        },
    )
}

/// A source of a value whose variant holds the arm `arm`, whose body `body`
/// says, and whose every other row `envelope` says ([`write_table_arm`]).
struct ArmEntry<'s, E: core::fmt::Debug> {
    envelope: &'s dyn TableSource<E>,
    arm: ArmAt,
    body: &'s dyn TableSource<E>,
}

impl<E: core::fmt::Debug> TableSource<E> for ArmEntry<'_, E> {
    fn number(&self, row: usize) -> u64 {
        self.envelope.number(row)
    }

    fn present(&self, row: usize) -> bool {
        self.envelope.present(row)
    }

    fn byte_count(&self, row: usize) -> usize {
        self.envelope.byte_count(row)
    }

    fn write_bytes(&self, row: usize, sink: &mut dyn SceSink<Error = E>) -> Result<(), E> {
        self.envelope.write_bytes(row, sink)
    }

    fn write(
        &self,
        row: usize,
        sink: &mut dyn SceSink<Error = E>,
        inputs: &[u64],
    ) -> Result<(), E> {
        self.envelope.write(row, sink, inputs)
    }

    fn said(&self, index: usize) -> Option<u64> {
        self.envelope.said(index)
    }

    fn arm(&self, row: usize) -> Option<ArmSource<'_, E>> {
        let _ = row;
        Some(ArmSource {
            at: self.arm,
            rows: self.body,
        })
    }
}

/// An unsigned integer of `bytes` bytes, 1 to 8, in its byte order.
fn write_uint<E: core::fmt::Debug>(
    sink: &mut dyn SceSink<Error = E>,
    value: u64,
    bytes: u8,
    big: bool,
) -> Result<(), E> {
    let n = usize::from(bytes).min(8);
    if n == 1 {
        return sink.write_u8(value as u8);
    }
    if big {
        let all = value.to_be_bytes();
        sink.write_bytes(&all[8 - n..])
    } else {
        let all = value.to_le_bytes();
        sink.write_bytes(&all[..n])
    }
}

/// A bit range of an entry's identifier carrier: `(carrier >> shift) & mask`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    /// The lowest bit of the range.
    pub shift: u8,
    /// The range's bits once shifted down.
    pub mask: u64,
}

impl Span {
    /// The `width` bits of a carrier from its bit `shift`.
    pub const fn range(shift: u8, width: u8) -> Self {
        let mask = if width >= 64 {
            u64::MAX
        } else {
            (1u64 << width) - 1
        };
        Self { shift, mask }
    }

    /// The range's value in `carrier`.
    pub(crate) fn of(self, carrier: u64) -> u64 {
        carrier.checked_shr(u32::from(self.shift)).unwrap_or(0) & self.mask
    }

    /// The range's bits where they lie in a carrier: a carrier's range is not
    /// zero exactly where the carrier and these share a bit, so a flag is
    /// tested by a mask and no shift, which on a 32-bit core is a sequence of
    /// its own for a 64-bit carrier. A range past the carrier's 64 bits is
    /// none of them, as [`Self::of`] reads it as zero.
    pub(crate) const fn in_place(self) -> u64 {
        if self.shift >= 64 {
            0
        } else {
            self.mask << self.shift
        }
    }
}

/// What a chain carries from one entry to the next (`<sce:entry-flag-bind>`): the
/// input `arg` of the next entry is the range `span` of this entry's carrier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Carry {
    /// The index of the input the next entry is handed.
    pub arg: u8,
    /// The range of this entry's carrier it is.
    pub span: Span,
}

/// The rule of a chain of a cold codec whose kinds no gate reads, as data
/// (docs/adr/0155 section 5): what [`crate::chain::ChainRule`] says of a chain by
/// a type, read by [`read_chain_table`]. Made by [`ChainTable::new`] only,
/// which checks it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChainTable {
    /// How the chain ends.
    pub(crate) end: ChainEnd,
    /// The most entries the chain holds, `None` where the protocol states no
    /// depth (docs/adr/0077 §7).
    pub(crate) depth: Option<u32>,
    /// The bits of an entry's carrier, where they lie in it, that say another
    /// entry follows, read where the chain ends on a flag ([`ChainEnd::Flag`]).
    follows: u64,
    /// What the chain carries from each entry to the next.
    carry: &'static [Carry],
    /// How many inputs an entry is handed.
    pub(crate) args: u8,
}

impl ChainTable {
    /// The rule of a chain whose entries are handed `args` inputs, checked:
    /// each carry writes an input an entry is handed, and a range that fits the
    /// input's byte. Made in the `static` that holds it, so a rule that breaks
    /// one of these does not compile.
    pub const fn new(
        end: ChainEnd,
        depth: Option<u32>,
        follows: Span,
        carry: &'static [Carry],
        args: u8,
    ) -> Self {
        let mut c = 0;
        while c < carry.len() {
            assert!(
                carry[c].arg < args,
                "a chain carries into an input its entries are handed"
            );
            assert!(
                carry[c].span.mask <= u8::MAX as u64,
                "a chain carries a range an input's byte holds"
            );
            c += 1;
        }
        Self {
            end,
            depth,
            follows: follows.in_place(),
            carry,
            args,
        }
    }

    /// Whether the chain carries nothing from one entry to the next.
    pub(crate) const fn carries_nothing(&self) -> bool {
        self.carry.is_empty()
    }

    /// Whether the entry whose identifier carrier is `carrier` declares an
    /// entry after it: the chain's range that says so is not zero in it. Read
    /// where the chain ends on a flag; a chain that ends with its frame asks it
    /// of no entry.
    pub(crate) fn follows_after(&self, carrier: u64) -> bool {
        carrier & self.follows != 0
    }

    /// The bits of an entry's carrier, where they lie in it, that a chain
    /// ending on a flag sets on each entry it writes but the last, and clears
    /// on the last; none for a chain that ends with its frame.
    pub(crate) const fn continues(&self) -> u64 {
        if self.end.with_frame() {
            0
        } else {
            self.follows
        }
    }

    /// Rewrite in `args` the inputs the next entry is handed from `carrier`,
    /// the identifier carrier of the entry just read: each [`Carry`] of the
    /// chain, in the order it states them.
    pub(crate) fn carry_from(&self, carrier: u64, args: &mut [u8]) {
        for carry in self.carry {
            if let Some(arg) = args.get_mut(usize::from(carry.arg)) {
                *arg = carry.span.of(carrier) as u8;
            }
        }
    }
}

/// The entries of one chain a [`ChainTable`] reads: how one is read and held,
/// and the number its rule is read off.
pub trait ChainEntries<'f> {
    /// Read one entry from `reader`, handed `args`, and hold it in the list as
    /// [`push_keeping`] holds an entry no gate asks a kind of, `full` noted where
    /// it is read and not held; answer the entry's identifier carrier, the number
    /// the chain's table reads.
    fn read_entry(&mut self, reader: &mut SceReader<'f>, args: &[u8], full: &mut bool) -> u64;
}

/// The [`ChainEntries`] of a list `L`: each entry read by `read` and its carrier
/// read off it by `carrier`. Generic over the list and its entry's read, so each
/// list has its own small copy of the hold; the chain's loop is
/// [`read_chain_table`], one function for every chain.
pub struct HeldEntries<'l, L, R, C> {
    list: &'l mut L,
    read: R,
    carrier: C,
}

impl<'l, L, R, C> HeldEntries<'l, L, R, C> {
    /// The entries of `list`, which a list's `refill` hands over cleared.
    pub fn new<'f>(list: &'l mut L, read: R, carrier: C) -> Self
    where
        L: HeldList,
        R: FnMut(&mut SceReader<'f>, &[u8]) -> L::Entry,
        C: Fn(&L::Entry) -> u64,
    {
        Self {
            list,
            read,
            carrier,
        }
    }
}

impl<'f, L, R, C> ChainEntries<'f> for HeldEntries<'_, L, R, C>
where
    L: HeldList,
    R: FnMut(&mut SceReader<'f>, &[u8]) -> L::Entry,
    C: Fn(&L::Entry) -> u64,
{
    fn read_entry(&mut self, reader: &mut SceReader<'f>, args: &[u8], full: &mut bool) -> u64 {
        let entry = (self.read)(reader, args);
        let carrier = (self.carrier)(&entry);
        push_keeping::<L, NoKinds>(self.list, entry, full);
        carrier
    }
}

/// Read the chain whose rule is `chain` from `reader` through `entries`, its
/// first entry handed `args`, which the chain rewrites as it carries
/// (docs/adr/0155 section 5): the loop of [`crate::chain::read_chain_into`], one
/// function for every chain whose rule is data.
///
/// Each entry is read until the chain ends, the loop being left where the frame
/// has failed (docs/adr/0128); the guards after the loop are the typed routine's.
/// The answer is `CapacityExceeded` where an entry was read and not held, which
/// the list's fill answers once the chain is read whole, and `Ok` otherwise.
#[inline(never)]
pub fn read_chain_table<'f>(
    reader: &mut SceReader<'f>,
    chain: &ChainTable,
    args: &mut [u8],
    entries: &mut dyn ChainEntries<'f>,
) -> Result<(), CodecError> {
    debug_assert!(
        args.len() >= usize::from(chain.args),
        "a chain is handed every input its entries are handed"
    );
    let with_frame = chain.end.with_frame();
    let mut left = chain.depth;
    let mut full = false;
    let mut more = false;
    while take_one(&mut left) {
        if with_frame && reader.remaining() == 0 {
            break;
        }
        if reader.failed() {
            break;
        }
        let carrier = entries.read_entry(reader, args, &mut full);
        if !with_frame {
            more = chain.follows_after(carrier);
        }
        chain.carry_from(carrier, args);
        if !with_frame && !more {
            break;
        }
    }
    close_chain(reader, chain.end, chain.depth, more);
    if full {
        Err(CodecError::CapacityExceeded)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounded::{ByteRun, Entries};
    use crate::codec::SliceSink;

    /// What a test value's stores were handed, by row.
    #[derive(Debug, Default, PartialEq)]
    struct Stored<'f> {
        numbers: [Option<u64>; 8],
        text: Option<&'f str>,
        bytes: Option<&'f [u8]>,
        absent: [bool; 8],
        /// The inputs the body was handed and the byte it read.
        body: Option<([u64; 2], u8)>,
        /// What the bytes store answers.
        refuse_bytes: Option<CodecError>,
    }

    impl<'f> TableOut<'f> for Stored<'f> {
        fn number(&mut self, row: usize, value: u64) {
            self.numbers[row] = Some(value);
        }

        fn bytes(&mut self, row: usize, bytes: &'f [u8]) -> Result<(), CodecError> {
            assert_eq!(row, 5);
            self.bytes = Some(bytes);
            match self.refuse_bytes {
                Some(refused) => Err(refused),
                None => Ok(()),
            }
        }

        fn text(&mut self, row: usize, text: &'f str) -> Result<(), CodecError> {
            assert_eq!(row, 3);
            self.text = Some(text);
            Ok(())
        }

        fn read(&mut self, row: usize, reader: &mut SceReader<'f>, inputs: &[u64]) -> u64 {
            assert_eq!(row, 4);
            let byte = reader.take_array::<1>()[0];
            self.body = Some(([inputs[0], inputs[1]], byte));
            0
        }

        fn absent(&mut self, row: usize) {
            self.absent[row] = true;
        }
    }

    /// A header byte; a `vle_u16` id where its bit 7 is set; a text's length
    /// and the text where the codec's input 0 is set, at most 8 bytes; a body
    /// handed the header's bits 5 and 6 and its bit 0, read where its bit 4 is
    /// clear; and a byte string whose count is the header's low nibble, at most
    /// 4 bytes.
    const ROWS: &[Row] = &[
        Row {
            read: Read::Uint {
                bytes: 1,
                big: true,
            },
            gate: Gate::Always,
        },
        Row {
            read: Read::Zint { bits: 16 },
            gate: Gate::Set(Bits::range(Source::Row(0), 7, 1)),
        },
        Row {
            read: Read::Zint { bits: 64 },
            gate: Gate::Set(Bits::range(Source::Input(0), 0, 1)),
        },
        Row {
            read: Read::Text {
                len: Bits::whole(Source::Row(2)),
                plus: 0,
                max: 8,
            },
            gate: Gate::Set(Bits::range(Source::Input(0), 0, 1)),
        },
        Row {
            read: Read::Body {
                inputs: &[
                    Bits::range(Source::Row(0), 5, 2),
                    Bits::range(Source::Row(0), 0, 1),
                ],
            },
            gate: Gate::Clear(Bits::range(Source::Row(0), 4, 1)),
        },
        Row {
            read: Read::Bytes {
                len: Bits::range(Source::Row(0), 0, 4),
                plus: 0,
                max: 4,
            },
            gate: Gate::Always,
        },
    ];

    static TABLE: FieldTable = FieldTable::new(ROWS);

    fn read<'f>(bytes: &'f [u8], inputs: &[u64], out: &mut Stored<'f>) -> Result<(), CodecError> {
        let mut reader = SceReader::new(bytes);
        read_table(&mut reader, &TABLE, inputs, out);
        reader.verdict()
    }

    #[test]
    fn every_open_row_is_read_in_order_and_stored_by_its_index() {
        // Header 0xE1: bit 7 (the id), bits 5 and 6 (3), bit 0 (1), bit 4 clear
        // (the body), and a byte string of one byte.
        let wire = [0xE1, 0x2A, 0x02, b'o', b'k', 0x77, 0x99];
        let mut out = Stored::default();
        assert_eq!(read(&wire, &[1], &mut out), Ok(()));
        assert_eq!(out.numbers[0], Some(0xE1));
        assert_eq!(out.numbers[1], Some(0x2A));
        assert_eq!(out.numbers[2], Some(2));
        assert_eq!(out.text, Some("ok"));
        assert_eq!(out.body, Some(([3, 1], 0x77)));
        assert_eq!(out.bytes, Some(&[0x99][..]));
        assert_eq!(out.absent, [false; 8]);
    }

    #[test]
    fn a_closed_gate_stores_its_field_absent_and_reads_no_byte() {
        // Header 0x10: no id, the body's gate closed, no bytes; input 0 clear,
        // so no text either.
        let mut out = Stored::default();
        assert_eq!(read(&[0x10], &[0], &mut out), Ok(()));
        assert_eq!(out.numbers[0], Some(0x10));
        assert_eq!(
            out.absent,
            [false, true, true, true, true, false, false, false]
        );
        assert_eq!(out.body, None);
        assert_eq!(out.bytes, Some(&[0u8; 0][..]));
        // An input the codec is not handed reads as zero.
        let mut out = Stored::default();
        assert_eq!(read(&[0x10], &[], &mut out), Ok(()));
        assert!(out.absent[2] && out.absent[3]);
    }

    #[test]
    fn a_short_frame_is_need_more_bytes_and_the_rows_after_read_nothing() {
        // The id is announced and missing.
        let mut out = Stored::default();
        assert_eq!(
            read(&[0x90], &[0], &mut out),
            Err(CodecError::NeedMoreBytes)
        );
        assert_eq!(out.numbers[1], Some(0));
        // The text is two bytes and one is there.
        let mut out = Stored::default();
        assert_eq!(
            read(&[0x10, 0x02, b'o'], &[1], &mut out),
            Err(CodecError::NeedMoreBytes)
        );
        assert_eq!(out.text, Some(""));
    }

    #[test]
    fn a_count_past_its_bound_is_out_of_range_before_its_bytes_are_asked_for() {
        // The text says 9 bytes, past its 8, and the frame has none of them:
        // the first refusal is the bound's.
        let mut out = Stored::default();
        assert_eq!(
            read(&[0x10, 0x09], &[1], &mut out),
            Err(CodecError::LengthOutOfRange)
        );
        // The byte string says 5, past its 4.
        let mut out = Stored::default();
        assert_eq!(
            read(&[0x15, 1, 2, 3, 4, 5], &[0], &mut out),
            Err(CodecError::LengthOutOfRange)
        );
    }

    #[test]
    fn a_text_that_is_not_utf8_is_refused_as_such() {
        let mut out = Stored::default();
        assert_eq!(
            read(&[0x10, 0x01, 0xFF], &[1], &mut out),
            Err(CodecError::InvalidUtf8)
        );
    }

    #[test]
    fn a_zint_past_its_width_is_refused_as_such() {
        // 0xFF 0xFF 0x04 is 0x13FFF, past a vle_u16.
        let mut out = Stored::default();
        assert_eq!(
            read(&[0x90, 0xFF, 0xFF, 0x04], &[0], &mut out),
            Err(CodecError::VleWidthOverflow)
        );
    }

    #[test]
    fn a_store_past_its_capacity_is_noted_and_the_frame_is_read_on() {
        // The byte string's store holds none: the frame is read whole and its
        // verdict is the capacity's.
        let mut out = Stored {
            refuse_bytes: Some(CodecError::CapacityExceeded),
            ..Stored::default()
        };
        let mut reader = SceReader::new(&[0x01, 0x77, 0x99]);
        read_table(&mut reader, &TABLE, &[0], &mut out);
        assert_eq!(reader.remaining(), 0);
        assert!(!reader.failed());
        assert_eq!(reader.verdict(), Err(CodecError::CapacityExceeded));
        // Any other refusal of a store is the frame's.
        let mut out = Stored {
            refuse_bytes: Some(CodecError::LengthOutOfRange),
            ..Stored::default()
        };
        assert_eq!(
            read(&[0x01, 0x77, 0x99], &[0], &mut out),
            Err(CodecError::LengthOutOfRange)
        );
    }

    #[test]
    fn an_unsigned_integer_is_read_in_its_byte_order() {
        const WIDE_ROWS: &[Row] = &[
            Row {
                read: Read::Uint {
                    bytes: 2,
                    big: true,
                },
                gate: Gate::Always,
            },
            Row {
                read: Read::Uint {
                    bytes: 2,
                    big: false,
                },
                gate: Gate::Always,
            },
            Row {
                read: Read::Uint {
                    bytes: 8,
                    big: true,
                },
                gate: Gate::Always,
            },
        ];
        static WIDE: FieldTable = FieldTable::new(WIDE_ROWS);
        let wire = [0x12, 0x34, 0x12, 0x34, 1, 2, 3, 4, 5, 6, 7, 8];
        let mut out = Stored::default();
        let mut reader = SceReader::new(&wire);
        read_table(&mut reader, &WIDE, &[], &mut out);
        assert_eq!(reader.verdict(), Ok(()));
        assert_eq!(out.numbers[0], Some(0x1234));
        assert_eq!(out.numbers[1], Some(0x3412));
        assert_eq!(out.numbers[2], Some(0x0102_0304_0506_0708));
    }

    #[test]
    #[should_panic(expected = "a row's gate reads a row before it or an input")]
    fn a_table_whose_gate_reads_a_row_after_it_is_refused() {
        static FORWARD: [Row; 2] = [
            Row {
                read: Read::Uint {
                    bytes: 1,
                    big: true,
                },
                gate: Gate::Set(Bits::range(Source::Row(1), 0, 1)),
            },
            Row {
                read: Read::Uint {
                    bytes: 1,
                    big: true,
                },
                gate: Gate::Always,
            },
        ];
        let _ = FieldTable::new(&FORWARD);
    }

    #[test]
    #[should_panic(expected = "a row's read is one the walker makes")]
    fn a_table_with_a_zint_of_no_width_the_reader_has_is_refused() {
        static ODD: [Row; 1] = [Row {
            read: Read::Zint { bits: 8 },
            gate: Gate::Always,
        }];
        let _ = FieldTable::new(&ODD);
    }

    /// A carrier byte, and a 16-bit number read where its bit 0 or its bit 1
    /// is set.
    const EITHER_ROWS: &[Row] = &[
        Row {
            read: Read::Uint {
                bytes: 1,
                big: true,
            },
            gate: Gate::Always,
        },
        Row {
            read: Read::Uint {
                bytes: 2,
                big: true,
            },
            gate: Gate::Any(&[
                Gate::Set(Bits::range(Source::Row(0), 0, 1)),
                Gate::Set(Bits::range(Source::Row(0), 1, 1)),
            ]),
        },
    ];

    static EITHER: FieldTable = FieldTable::new(EITHER_ROWS);

    #[test]
    fn a_gate_of_several_clauses_reads_its_row_where_any_of_them_is_open() {
        for carrier in [0x01u8, 0x02, 0x03] {
            let wire = [carrier, 0x12, 0x34];
            let mut out = Stored::default();
            let mut reader = SceReader::new(&wire);
            read_table(&mut reader, &EITHER, &[], &mut out);
            assert_eq!(reader.verdict(), Ok(()), "carrier {carrier:#04x}");
            assert_eq!(reader.remaining(), 0, "carrier {carrier:#04x}");
            assert_eq!(out.numbers[1], Some(0x1234), "carrier {carrier:#04x}");
            assert!(!out.absent[1], "carrier {carrier:#04x}");
        }
        // Neither bit: the number is absent and no byte of it is read.
        let mut out = Stored::default();
        let mut reader = SceReader::new(&[0x04, 0x12, 0x34]);
        read_table(&mut reader, &EITHER, &[], &mut out);
        assert_eq!(reader.verdict(), Ok(()));
        assert_eq!(reader.remaining(), 2);
        assert_eq!(out.numbers[1], None);
        assert!(out.absent[1]);
    }

    #[test]
    #[should_panic(expected = "each clause a flag")]
    fn a_disjunction_with_a_clause_that_is_no_flag_is_refused() {
        static ODD: [Row; 2] = [
            Row {
                read: Read::Uint {
                    bytes: 1,
                    big: true,
                },
                gate: Gate::Always,
            },
            Row {
                read: Read::Uint {
                    bytes: 1,
                    big: true,
                },
                gate: Gate::Any(&[Gate::Set(Bits::range(Source::Row(0), 0, 1)), Gate::Always]),
            },
        ];
        let _ = FieldTable::new(&ODD);
    }

    #[test]
    #[should_panic(expected = "a row's gate reads a row before it or an input")]
    fn a_disjunction_whose_clause_reads_a_row_after_it_is_refused() {
        static FORWARD: [Row; 2] = [
            Row {
                read: Read::Uint {
                    bytes: 1,
                    big: true,
                },
                gate: Gate::Any(&[
                    Gate::Set(Bits::range(Source::Input(0), 0, 1)),
                    Gate::Clear(Bits::range(Source::Row(1), 0, 1)),
                ]),
            },
            Row {
                read: Read::Uint {
                    bytes: 1,
                    big: true,
                },
                gate: Gate::Always,
            },
        ];
        let _ = FieldTable::new(&FORWARD);
    }

    /// A body row that answers the kinds of a chain it read: bit 0 where the
    /// chain held the kind a later gate asks of it.
    struct Kinds {
        held: u64,
        numbers: [Option<u64>; 3],
    }

    impl<'f> TableOut<'f> for Kinds {
        fn number(&mut self, row: usize, value: u64) {
            self.numbers[row] = Some(value);
        }

        fn read(&mut self, row: usize, reader: &mut SceReader<'f>, inputs: &[u64]) -> u64 {
            assert_eq!((row, inputs), (1, &[][..]));
            let _ = reader.take_array::<1>();
            self.held
        }
    }

    /// A header, a chain whose read answers its kinds, and a number read where
    /// the chain held the kind at bit 0, and another where it did not.
    const KINDS_ROWS: &[Row] = &[
        Row {
            read: Read::Uint {
                bytes: 1,
                big: true,
            },
            gate: Gate::Always,
        },
        Row {
            read: Read::Body { inputs: &[] },
            gate: Gate::Always,
        },
        Row {
            read: Read::Uint {
                bytes: 1,
                big: true,
            },
            gate: Gate::Set(Bits::range(Source::Row(1), 0, 1)),
        },
    ];

    static KINDS: FieldTable = FieldTable::new(KINDS_ROWS);

    #[test]
    fn a_gate_reads_the_kinds_a_body_row_answers() {
        let wire = [0x00, 0xAA, 0x07];
        let mut out = Kinds {
            held: 0b1,
            numbers: [None; 3],
        };
        let mut reader = SceReader::new(&wire);
        read_table(&mut reader, &KINDS, &[], &mut out);
        assert_eq!(reader.verdict(), Ok(()));
        assert_eq!(out.numbers[2], Some(0x07));
        // The chain held no such kind: the number is not read.
        let mut out = Kinds {
            held: 0b10,
            numbers: [None; 3],
        };
        let mut reader = SceReader::new(&wire);
        read_table(&mut reader, &KINDS, &[], &mut out);
        assert_eq!(reader.verdict(), Ok(()));
        assert_eq!(reader.remaining(), 1);
        assert_eq!(out.numbers[2], None);
    }

    /// The value of [`WRITTEN`] a write reads, by row: the header, the id, the
    /// text, the body's one byte and the byte string, a run of slices as a
    /// source presents one (docs/adr/0171, decision 7).
    struct Said {
        header: u8,
        id: Option<u16>,
        name: Option<&'static str>,
        body: Option<u8>,
        bytes: FrameRun<'static>,
    }

    impl<E: core::fmt::Debug> TableSource<E> for Said {
        fn number(&self, row: usize) -> u64 {
            match row {
                0 => u64::from(self.header),
                1 => self.id.map_or(0, u64::from),
                _ => 0,
            }
        }

        fn present(&self, row: usize) -> bool {
            match row {
                1 => self.id.is_some(),
                2 | 3 => self.name.is_some(),
                4 => self.body.is_some(),
                _ => true,
            }
        }

        fn byte_count(&self, row: usize) -> usize {
            match row {
                3 => self.name.map_or(0, str::len),
                5 => self.bytes.entry_count(),
                _ => 0,
            }
        }

        fn write_bytes(&self, row: usize, sink: &mut dyn SceSink<Error = E>) -> Result<(), E> {
            match row {
                3 => sink.write_bytes(self.name.map(str::as_bytes).unwrap_or_default()),
                5 => self.bytes.write_to(sink),
                _ => Ok(()),
            }
        }

        fn write(
            &self,
            row: usize,
            sink: &mut dyn SceSink<Error = E>,
            inputs: &[u64],
        ) -> Result<(), E> {
            assert_eq!(row, 4);
            // The header's bits 5 and 6, which the value states, and its bit 0,
            // which the count of the byte string derives: the bits of the
            // header as written, not as the value holds it.
            assert_eq!(
                inputs,
                &[
                    u64::from(self.header >> 5) & 0x3,
                    self.bytes.entry_count() as u64 & 0x1
                ]
            );
            match self.body {
                Some(byte) => sink.write_u8(byte),
                None => Ok(()),
            }
        }
    }

    /// [`ROWS`] with the numbers its encode derives: the header's bit 7 from
    /// whether the id is present, the text's length from the text, and the
    /// header's low nibble from the byte string.
    const DERIVED: &[Derive] = &[
        Derive {
            into: Bits::range(Source::Row(0), 7, 1),
            from: Derived::Present(1),
        },
        Derive {
            into: Bits::whole(Source::Row(2)),
            from: Derived::Count(3),
        },
        Derive {
            into: Bits::range(Source::Row(0), 0, 4),
            from: Derived::Count(5),
        },
    ];

    static WRITTEN: FieldTable = FieldTable::with_derived(ROWS, DERIVED);

    /// A byte string of one byte in one slice, and one of none.
    const ONE_BYTE: &[FrameBytes<'static>] = &[FrameBytes::new(&[0x99])];
    const NO_BYTE: &[FrameBytes<'static>] = &[];

    #[test]
    fn a_table_writes_what_its_source_says_and_the_numbers_it_derives() {
        let said = Said {
            header: 0x60,
            id: Some(42),
            name: Some("ok"),
            body: Some(0x77),
            bytes: FrameRun::new(ONE_BYTE),
        };
        let mut buf = [0u8; 16];
        let mut sink = SliceSink::new(&mut buf);
        assert_eq!(write_table(&mut sink, &WRITTEN, &[1], &said), Ok(()));
        let n = sink.position();
        // The bytes the read of the same table reads back.
        assert_eq!(&buf[..n], &[0xE1, 0x2A, 0x02, b'o', b'k', 0x77, 0x99]);
        let mut out = Stored::default();
        assert_eq!(read(&buf[..n], &[1], &mut out), Ok(()));
        assert_eq!(out.numbers[1], Some(42));
        assert_eq!(out.text, Some("ok"));
        assert_eq!(out.body, Some(([3, 1], 0x77)));
    }

    #[test]
    fn a_table_writes_no_byte_of_an_absent_field_and_clears_its_flag() {
        let said = Said {
            header: 0x90,
            id: None,
            name: None,
            body: None,
            bytes: FrameRun::new(NO_BYTE),
        };
        let mut buf = [0u8; 16];
        let mut sink = SliceSink::new(&mut buf);
        assert_eq!(write_table(&mut sink, &WRITTEN, &[0], &said), Ok(()));
        let n = sink.position();
        // Bit 7 is the id's presence, whatever the value's header held.
        assert_eq!(&buf[..n], &[0x10]);
    }

    #[test]
    fn a_table_write_past_its_sinks_room_is_the_sinks_refusal() {
        let said = Said {
            header: 0x60,
            id: Some(42),
            name: Some("ok"),
            body: Some(0x77),
            bytes: FrameRun::new(ONE_BYTE),
        };
        let mut buf = [0u8; 3];
        let mut sink = SliceSink::new(&mut buf);
        assert_eq!(
            write_table(&mut sink, &WRITTEN, &[1], &said),
            Err(CodecError::BufferOverflow)
        );
    }

    /// A sink that counts the writes it is handed, over a slice sink.
    struct Writes<'a> {
        inner: SliceSink<'a>,
        writes: usize,
    }

    impl SceSink for Writes<'_> {
        type Error = CodecError;

        fn write_bytes(&mut self, bytes: &[u8]) -> Result<(), CodecError> {
            self.writes += 1;
            self.inner.write_bytes(bytes)
        }

        fn position(&self) -> usize {
            self.inner.position()
        }

        fn write_u8(&mut self, b: u8) -> Result<(), CodecError> {
            self.writes += 1;
            self.inner.write_u8(b)
        }
    }

    #[test]
    fn a_table_writes_a_byte_string_one_write_for_each_slice_and_counts_its_bytes() {
        // The header and the byte string alone: no id, no text, no body.
        let write = |pieces: &'static [FrameBytes<'static>]| -> ([u8; 16], usize, usize) {
            let said = Said {
                header: 0x10,
                id: None,
                name: None,
                body: None,
                bytes: FrameRun::new(pieces),
            };
            let mut buf = [0u8; 16];
            let (n, writes) = {
                let mut sink = Writes {
                    inner: SliceSink::new(&mut buf),
                    writes: 0,
                };
                assert_eq!(write_table(&mut sink, &WRITTEN, &[0], &said), Ok(()));
                (sink.position(), sink.writes)
            };
            (buf, n, writes)
        };
        const CUT: &[FrameBytes<'static>] = &[
            FrameBytes::new(&[1]),
            FrameBytes::new(&[]),
            FrameBytes::new(&[2, 3]),
        ];
        const WHOLE: &[FrameBytes<'static>] = &[FrameBytes::new(&[1, 2, 3])];
        let (cut, cut_len, cut_writes) = write(CUT);
        let (whole, whole_len, whole_writes) = write(WHOLE);
        // The header's low nibble is the count of the bytes, not of the slices.
        assert_eq!(&cut[..cut_len], &[0x13, 1, 2, 3]);
        assert_eq!(&cut[..cut_len], &whole[..whole_len]);
        // One write of the header, then one for each slice.
        assert_eq!(cut_writes, 1 + 3);
        assert_eq!(whole_writes, 1 + 1);
    }

    #[test]
    fn a_dyn_sink_writes_through_its_inner_sink() {
        let mut buf = [0u8; 8];
        let mut inner = SliceSink::new(&mut buf);
        let mut sink = DynSink(&mut inner);
        assert_eq!(sink.write_u8(0x42), Ok(()));
        assert_eq!(sink.write_vle_u16(300), Ok(()));
        assert_eq!(sink.position(), 3);
        let n = inner.position();
        assert_eq!(&buf[..n], &[0x42, 0xAC, 0x02]);
    }

    #[test]
    #[should_panic(expected = "a derived number is written into a row of the table")]
    fn a_derive_into_an_input_is_refused() {
        static INTO_INPUT: [Derive; 1] = [Derive {
            into: Bits {
                from: Source::Input(0),
                shift: 0,
                mask: 1,
            },
            from: Derived::Present(0),
        }];
        let _ = FieldTable::with_derived(ROWS, &INTO_INPUT);
    }

    /// The body of the arm at tag 1 of [`VARIANT`] and of its default: one
    /// byte.
    const BYTE_ROWS: &[Row] = &[Row {
        read: Read::Uint {
            bytes: 1,
            big: true,
        },
        gate: Gate::Always,
    }];

    static BYTE: FieldTable = FieldTable::new(BYTE_ROWS);

    /// The body of the arm at tag 3 of [`VARIANT`]: a `vle_u16` read where its
    /// input 0, the envelope's bit 7, is set.
    const NUMBER_ROWS: &[Row] = &[Row {
        read: Read::Zint { bits: 16 },
        gate: Gate::Set(Bits::range(Source::Input(0), 0, 1)),
    }];

    static NUMBER: FieldTable = FieldTable::new(NUMBER_ROWS);

    /// The arms at tags 1 and 3, and a default of one byte.
    static VARIANT: VariantTable = VariantTable::new(
        &[
            VariantArm {
                tag: 1,
                table: &BYTE,
                inputs: &[],
            },
            VariantArm {
                tag: 3,
                table: &NUMBER,
                inputs: &[Bits::range(Source::Row(0), 7, 1)],
            },
        ],
        VariantDefault::Table {
            table: &BYTE,
            inputs: &[],
        },
    );

    /// A header whose bits 0 to 3 are the tag, but bit 2, which the tag leaves
    /// out (docs/adr/0100 section 1.1), and the variant on it.
    const ENVELOPE_ROWS: &[Row] = &[
        Row {
            read: Read::Uint {
                bytes: 1,
                big: true,
            },
            gate: Gate::Always,
        },
        Row {
            read: Read::Variant {
                tag: Bits {
                    from: Source::Row(0),
                    shift: 0,
                    mask: 0x0B,
                },
                table: &VARIANT,
            },
            gate: Gate::Always,
        },
    ];

    /// [`ENVELOPE_ROWS`] with the tag its write derives from the arm.
    const ENVELOPE_DERIVED: &[Derive] = &[Derive {
        into: Bits {
            from: Source::Row(0),
            shift: 0,
            mask: 0x0B,
        },
        from: Derived::Tag(1),
    }];

    static ENVELOPE: FieldTable = FieldTable::with_derived(ENVELOPE_ROWS, ENVELOPE_DERIVED);

    /// The value of an arm's body: the number its one row read.
    #[derive(Debug, Default, Clone, Copy, PartialEq)]
    struct Arm {
        number: Option<u64>,
    }

    impl TableOut<'_> for Arm {
        fn number(&mut self, row: usize, value: u64) {
            assert_eq!(row, 0);
            self.number = Some(value);
        }

        fn absent(&mut self, row: usize) {
            assert_eq!(row, 0);
            self.number = None;
        }
    }

    impl<E: core::fmt::Debug> TableSource<E> for Arm {
        fn number(&self, row: usize) -> u64 {
            assert_eq!(row, 0);
            self.number.unwrap_or(0)
        }
    }

    /// The arm a test envelope holds.
    #[derive(Debug, Default, Clone, Copy, PartialEq)]
    enum Held {
        #[default]
        None,
        One(Arm),
        Three(Arm),
        Default {
            tag: u64,
            body: Arm,
        },
    }

    /// A test envelope: its header and the arm it holds, or none where it
    /// stores no arm.
    #[derive(Debug, Default, Clone, Copy, PartialEq)]
    struct Envelope {
        header: u64,
        held: Held,
        /// Whether it stores no arm, and its arm's body is read past.
        stores_none: bool,
    }

    impl<'f> TableOut<'f> for Envelope {
        fn number(&mut self, row: usize, value: u64) {
            assert_eq!(row, 0);
            self.header = value;
        }

        fn arm(&mut self, row: usize, arm: usize, tag: u64) -> Option<&mut dyn TableOut<'f>> {
            assert_eq!(row, 1);
            if self.stores_none {
                return None;
            }
            self.held = match arm {
                0 => Held::One(Arm::default()),
                1 => Held::Three(Arm::default()),
                _ => Held::Default {
                    tag,
                    body: Arm::default(),
                },
            };
            match &mut self.held {
                Held::One(body) | Held::Three(body) | Held::Default { body, .. } => Some(body),
                Held::None => None,
            }
        }
    }

    fn read_envelope(bytes: &[u8], stores_none: bool) -> (Envelope, Result<(), CodecError>, usize) {
        let mut out = Envelope {
            stores_none,
            ..Envelope::default()
        };
        let mut reader = SceReader::new(bytes);
        read_table(&mut reader, &ENVELOPE, &[], &mut out);
        let left = reader.remaining();
        (out, reader.verdict(), left)
    }

    #[test]
    fn a_variant_row_reads_the_arm_its_tag_names_by_the_arms_table() {
        let (out, verdict, left) = read_envelope(&[0x01, 0x42], false);
        assert_eq!((verdict, left), (Ok(()), 0));
        assert_eq!(out.held, Held::One(Arm { number: Some(0x42) }));
        // Tag 3, its body handed the header's bit 7: set, so its number is
        // read, and clear, so it is not.
        let (out, verdict, left) = read_envelope(&[0x83, 0xAC, 0x02], false);
        assert_eq!((verdict, left), (Ok(()), 0));
        assert_eq!(out.held, Held::Three(Arm { number: Some(300) }));
        let (out, verdict, left) = read_envelope(&[0x03, 0xAC], false);
        assert_eq!((verdict, left), (Ok(()), 1));
        assert_eq!(out.held, Held::Three(Arm { number: None }));
    }

    #[test]
    fn a_masked_tag_clears_its_excepted_bits_before_it_names_an_arm() {
        // Bit 2 is no bit of the tag: 0x07 is tag 3, and 0x05 tag 1.
        let (out, _, _) = read_envelope(&[0x07], false);
        assert_eq!(out.held, Held::Three(Arm { number: None }));
        let (out, verdict, _) = read_envelope(&[0x05, 0x09], false);
        assert_eq!(verdict, Ok(()));
        assert_eq!(out.held, Held::One(Arm { number: Some(9) }));
    }

    #[test]
    fn a_tag_no_arm_names_is_the_defaults_and_its_table_reads_the_body() {
        let (out, verdict, left) = read_envelope(&[0x08, 0x7F], false);
        assert_eq!((verdict, left), (Ok(()), 0));
        assert_eq!(
            out.held,
            Held::Default {
                tag: 8,
                body: Arm { number: Some(0x7F) },
            }
        );
    }

    #[test]
    fn a_variant_with_no_default_refuses_a_tag_no_arm_names() {
        static NO_DEFAULT: VariantTable = VariantTable::new(
            &[VariantArm {
                tag: 1,
                table: &BYTE,
                inputs: &[],
            }],
            VariantDefault::Refused,
        );
        const ROWS: &[Row] = &[
            Row {
                read: Read::Uint {
                    bytes: 1,
                    big: true,
                },
                gate: Gate::Always,
            },
            Row {
                read: Read::Variant {
                    tag: Bits::range(Source::Row(0), 0, 4),
                    table: &NO_DEFAULT,
                },
                gate: Gate::Always,
            },
        ];
        static TABLE: FieldTable = FieldTable::new(ROWS);
        let mut out = Envelope::default();
        let mut reader = SceReader::new(&[0x02, 0x55]);
        read_table(&mut reader, &TABLE, &[], &mut out);
        assert_eq!(reader.verdict(), Err(CodecError::UndeclaredEnumValue));
        assert_eq!(out.held, Held::None);
        assert_eq!(NO_DEFAULT.otherwise(), VariantDefault::Refused);
        assert_eq!(NO_DEFAULT.arms().len(), 1);
    }

    #[test]
    fn an_arm_a_value_stores_nothing_of_is_read_past() {
        let (out, verdict, left) = read_envelope(&[0x01, 0x42], true);
        assert_eq!((verdict, left), (Ok(()), 0));
        assert_eq!(out.held, Held::None);
    }

    /// The arm `held` of an envelope whose header holds `header`, written by
    /// the entry of that arm.
    fn write_arm(header: u8, held: Held) -> ([u8; 8], usize) {
        /// The envelope's rows as a source says them: its header.
        struct Header(u8);
        impl<E: core::fmt::Debug> TableSource<E> for Header {
            fn number(&self, row: usize) -> u64 {
                assert_eq!(row, 0);
                u64::from(self.0)
            }
        }
        let (at, body) = match held {
            Held::One(body) => (ArmAt { index: 0, tag: 1 }, body),
            Held::Three(body) => (ArmAt { index: 1, tag: 3 }, body),
            Held::Default { tag, body } => (ArmAt { index: 2, tag }, body),
            Held::None => panic!("an entry writes an arm"),
        };
        let mut buf = [0u8; 8];
        let mut sink = SliceSink::new(&mut buf);
        assert_eq!(
            write_table_arm(&mut sink, &ENVELOPE, &[], &Header(header), at, &body),
            Ok(())
        );
        let n = sink.position();
        (buf, n)
    }

    #[test]
    fn an_arms_entry_writes_the_arms_tag_and_its_body_and_reads_back() {
        // The header's own bits beside the tag are kept, its excepted bit 2
        // among them; the tag's bits are the arm's.
        let cases: [(u8, Held, &[u8]); 4] = [
            (
                0x84,
                Held::Three(Arm { number: Some(300) }),
                &[0x87, 0xAC, 0x02],
            ),
            (0x00, Held::Three(Arm { number: None }), &[0x03]),
            (0x0F, Held::One(Arm { number: Some(9) }), &[0x05, 0x09]),
            (
                0x00,
                Held::Default {
                    tag: 8,
                    body: Arm { number: Some(0x7F) },
                },
                &[0x08, 0x7F],
            ),
        ];
        for (header, held, wire) in cases {
            let (buf, n) = write_arm(header, held);
            let written = &buf[..n];
            assert_eq!(written, wire, "{held:?}");
            let (out, verdict, left) = read_envelope(written, false);
            assert_eq!((verdict, left), (Ok(()), 0), "{held:?}");
            assert_eq!(out.held, held, "{held:?}");
        }
    }

    #[test]
    fn a_source_that_names_no_arm_writes_no_body() {
        struct Header;
        impl<E: core::fmt::Debug> TableSource<E> for Header {
            fn number(&self, row: usize) -> u64 {
                assert_eq!(row, 0);
                0xF0
            }
        }
        let mut buf = [0u8; 4];
        let mut sink = SliceSink::new(&mut buf);
        assert_eq!(write_table(&mut sink, &ENVELOPE, &[], &Header), Ok(()));
        let n = sink.position();
        // The tag is zero, and no arm's body is written.
        assert_eq!(&buf[..n], &[0xF0]);
    }

    #[test]
    #[should_panic(expected = "in ascending tag order")]
    fn a_variant_whose_arms_are_out_of_order_is_refused() {
        static ARMS: [VariantArm; 2] = [
            VariantArm {
                tag: 3,
                table: &BYTE,
                inputs: &[],
            },
            VariantArm {
                tag: 1,
                table: &BYTE,
                inputs: &[],
            },
        ];
        let _ = VariantTable::new(&ARMS, VariantDefault::Refused);
    }

    #[test]
    #[should_panic(expected = "at most VARIANT_ARMS arms")]
    fn a_variant_of_more_arms_than_a_table_holds_is_refused() {
        static ARMS: [VariantArm; VARIANT_ARMS + 1] = {
            let mut arms = [VariantArm {
                tag: 0,
                table: &BYTE,
                inputs: &[],
            }; VARIANT_ARMS + 1];
            let mut a = 0;
            while a < arms.len() {
                arms[a].tag = a as u64;
                a += 1;
            }
            arms
        };
        let _ = VariantTable::new(&ARMS, VariantDefault::Refused);
    }

    /// A carrier whose high nibble is the count of a byte string less one
    /// (`sce:length-arith="+1"`), and the byte string, of 1 to 16 bytes.
    const LESS_ONE_ROWS: &[Row] = &[
        Row {
            read: Read::Uint {
                bytes: 1,
                big: true,
            },
            gate: Gate::Always,
        },
        Row {
            read: Read::Bytes {
                len: Bits::range(Source::Row(0), 4, 4),
                plus: 1,
                max: 16,
            },
            gate: Gate::Always,
        },
    ];

    /// [`LESS_ONE_ROWS`] with the count its write derives into the nibble.
    const LESS_ONE_DERIVED: &[Derive] = &[Derive {
        into: Bits::range(Source::Row(0), 4, 4),
        from: Derived::Count(1),
    }];

    static LESS_ONE: FieldTable = FieldTable::with_derived(LESS_ONE_ROWS, LESS_ONE_DERIVED);

    /// What a test value of [`LESS_ONE`] stores: its carrier and its bytes.
    #[derive(Debug, Default)]
    struct Counted<'f> {
        carrier: u64,
        bytes: Option<&'f [u8]>,
    }

    impl<'f> TableOut<'f> for Counted<'f> {
        fn number(&mut self, row: usize, value: u64) {
            assert_eq!(row, 0);
            self.carrier = value;
        }

        fn bytes(&mut self, row: usize, bytes: &'f [u8]) -> Result<(), CodecError> {
            assert_eq!(row, 1);
            self.bytes = Some(bytes);
            Ok(())
        }
    }

    /// The value of [`LESS_ONE`] a write reads: its carrier and its bytes.
    struct LessOne(u8, &'static [u8]);

    impl<E: core::fmt::Debug> TableSource<E> for LessOne {
        fn number(&self, row: usize) -> u64 {
            assert_eq!(row, 0);
            u64::from(self.0)
        }

        fn byte_count(&self, row: usize) -> usize {
            assert_eq!(row, 1);
            self.1.len()
        }

        fn write_bytes(&self, row: usize, sink: &mut dyn SceSink<Error = E>) -> Result<(), E> {
            assert_eq!(row, 1);
            sink.write_bytes(self.1)
        }
    }

    #[test]
    fn a_count_with_arithmetic_reads_the_number_plus_its_offset_and_writes_it_back() {
        // The nibble 2 says three bytes; the low nibble is the value's own.
        let wire = [0x25, 0xAA, 0xBB, 0xCC];
        let mut out = Counted::default();
        let mut reader = SceReader::new(&wire);
        read_table(&mut reader, &LESS_ONE, &[], &mut out);
        assert_eq!((reader.verdict(), reader.remaining()), (Ok(()), 0));
        assert_eq!(out.carrier, 0x25);
        assert_eq!(out.bytes, Some(&wire[1..]));
        // The write derives the nibble from the count less one.
        let mut buf = [0u8; 8];
        let mut sink = SliceSink::new(&mut buf);
        let value = LessOne(0x05, &[0xAA, 0xBB, 0xCC]);
        assert_eq!(write_table(&mut sink, &LESS_ONE, &[], &value), Ok(()));
        let n = sink.position();
        assert_eq!(&buf[..n], &wire);
        // The nibble 15 says sixteen bytes, the most; a frame short of them is
        // short.
        let mut out = Counted::default();
        let mut reader = SceReader::new(&[0xF0, 1, 2]);
        read_table(&mut reader, &LESS_ONE, &[], &mut out);
        assert_eq!(reader.verdict(), Err(CodecError::NeedMoreBytes));
    }

    #[test]
    fn a_count_its_arithmetic_takes_past_its_bound_or_below_zero_is_out_of_range() {
        const LESS_ROWS: &[Row] = &[
            Row {
                read: Read::Uint {
                    bytes: 1,
                    big: true,
                },
                gate: Gate::Always,
            },
            Row {
                read: Read::Text {
                    len: Bits::whole(Source::Row(0)),
                    plus: -1,
                    max: 2,
                },
                gate: Gate::Always,
            },
        ];
        static LESS: FieldTable = FieldTable::new(LESS_ROWS);
        let read = |wire: &'static [u8]| {
            let mut reader = SceReader::new(wire);
            read_table(&mut reader, &LESS, &[], &mut Discard);
            reader.verdict()
        };
        // The number 3 says two bytes; 4 says three, past the most; 0 says
        // fewer than none.
        assert_eq!(read(&[3, b'o', b'k']), Ok(()));
        assert_eq!(
            read(&[4, b'o', b'k', b'!']),
            Err(CodecError::LengthOutOfRange)
        );
        assert_eq!(read(&[0]), Err(CodecError::LengthOutOfRange));
    }

    /// A carrier whose bit 0 is the input a body the value holds says.
    const SAID_ROWS: &[Row] = &[Row {
        read: Read::Uint {
            bytes: 1,
            big: true,
        },
        gate: Gate::Always,
    }];

    const SAID_DERIVED: &[Derive] = &[Derive {
        into: Bits::range(Source::Row(0), 0, 1),
        from: Derived::Said(0),
    }];

    static SAID: FieldTable = FieldTable::with_derived(SAID_ROWS, SAID_DERIVED);

    /// A carrier and the input the body the value holds says, `None` where
    /// it holds no body.
    struct Says(u8, Option<bool>);

    impl<E: core::fmt::Debug> TableSource<E> for Says {
        fn number(&self, row: usize) -> u64 {
            assert_eq!(row, 0);
            u64::from(self.0)
        }

        fn said(&self, index: usize) -> Option<u64> {
            assert_eq!(index, 0);
            self.1.map(u64::from)
        }
    }

    #[test]
    fn a_said_number_is_written_where_the_value_says_it_and_kept_where_it_does_not() {
        let write = |says: Says| {
            let mut buf = [0u8; 2];
            let mut sink = SliceSink::new(&mut buf);
            assert_eq!(write_table(&mut sink, &SAID, &[], &says), Ok(()));
            assert_eq!(sink.position(), 1);
            buf[0]
        };
        assert_eq!(write(Says(0x02, Some(true))), 0x03);
        assert_eq!(write(Says(0x03, Some(false))), 0x02);
        // No body says it: the bit the value presents is kept.
        assert_eq!(write(Says(0x03, None)), 0x03);
        assert_eq!(write(Says(0x02, None)), 0x02);
    }

    /// An entry of one byte, and one more where its low bit is set; its high
    /// bit says another entry follows.
    #[derive(Debug, Clone, Copy, Default, PartialEq)]
    struct Entry {
        head: u8,
        extra: Option<u8>,
        /// The input the chain handed this entry.
        carried: u8,
    }

    fn read_entry(r: &mut SceReader<'_>, a: &[u8]) -> Entry {
        let head = r.take_array::<1>()[0];
        let extra = if head & 1 == 1 {
            Some(r.take_array::<1>()[0])
        } else {
            None
        };
        Entry {
            head,
            extra,
            carried: a[0],
        }
    }

    fn carrier(e: &Entry) -> u64 {
        u64::from(e.head)
    }

    const fn chain(end: ChainEnd, depth: Option<u32>) -> ChainTable {
        ChainTable::new(end, depth, Span::range(7, 1), &[], 1)
    }

    type List = crate::storage::BoundedList<Entry, 4, sce_portable_bytes::Inline>;

    /// The list a chain was read into, the reader's verdict and what the
    /// routine answered.
    type ChainRead = (List, Result<(), CodecError>, Result<(), CodecError>);

    fn read_chain(table: &ChainTable, bytes: &'static [u8]) -> ChainRead {
        let mut r = SceReader::new(bytes);
        let mut list = List::new();
        let mut args = [0u8; 1];
        let answer = read_chain_table(
            &mut r,
            table,
            &mut args,
            &mut HeldEntries::new(&mut list, read_entry, carrier),
        );
        (list, r.verdict(), answer)
    }

    fn heads(list: &List) -> heapless::Vec<u8, 4> {
        list.iter().map(|e| e.head).collect()
    }

    #[test]
    fn a_chain_table_to_the_end_of_its_frame_reads_every_entry() {
        let (list, verdict, answer) = read_chain(&chain(ChainEnd::Frame, Some(4)), &[2, 3, 9, 4]);
        assert_eq!(heads(&list), [2, 3, 4]);
        assert_eq!(list[1].extra, Some(9));
        assert_eq!((verdict, answer), (Ok(()), Ok(())));
        // Every flag is clear and each entry is read all the same.
        let (list, _, _) = read_chain(&chain(ChainEnd::Frame, None), &[0x02, 0x04, 0x06]);
        assert_eq!(heads(&list), [0x02, 0x04, 0x06]);
    }

    #[test]
    fn a_chain_table_past_its_depth_is_too_many() {
        let (list, verdict, _) = read_chain(&chain(ChainEnd::Frame, Some(2)), &[2, 4, 6]);
        assert_eq!(heads(&list), [2, 4]);
        assert_eq!(verdict, Err(CodecError::TooManyElements));
        let (list, verdict, _) = read_chain(&chain(ChainEnd::Flag, Some(2)), &[0x82, 0x84, 0x06]);
        assert_eq!(heads(&list), [0x82, 0x84]);
        assert_eq!(verdict, Err(CodecError::TooManyElements));
    }

    #[test]
    fn a_chain_table_closed_by_a_flag_ends_after_the_entry_whose_flag_is_clear() {
        let (list, verdict, _) = read_chain(&chain(ChainEnd::Flag, Some(4)), &[0x82, 0x04, 0x06]);
        assert_eq!(heads(&list), [0x82, 0x04]);
        assert_eq!(verdict, Ok(()));
        // The frame ends after an entry that says another follows.
        let (_, verdict, _) = read_chain(&chain(ChainEnd::Flag, None), &[0x82]);
        assert_eq!(verdict, Err(CodecError::NeedMoreBytes));
        // An empty frame is short: the chain is one entry or more.
        let (_, verdict, _) = read_chain(&chain(ChainEnd::Flag, Some(4)), &[]);
        assert_eq!(verdict, Err(CodecError::NeedMoreBytes));
    }

    #[test]
    fn a_chain_table_carries_a_range_of_each_entry_to_the_next() {
        const SECOND_BIT: &[Carry] = &[Carry {
            arg: 0,
            span: Span::range(1, 1),
        }];
        let carried = ChainTable::new(ChainEnd::Frame, None, Span::range(7, 1), SECOND_BIT, 1);
        let (list, verdict, _) = read_chain(&carried, &[0x02, 0x00, 0x04]);
        assert_eq!(verdict, Ok(()));
        let handed: heapless::Vec<u8, 4> = list.iter().map(|e| e.carried).collect();
        assert_eq!(handed, [0, 1, 0]);
    }

    #[test]
    fn a_chain_table_past_its_lists_capacity_reads_on_and_answers_capacity() {
        let (list, verdict, answer) = read_chain(&chain(ChainEnd::Frame, None), &[2, 4, 6, 8, 10]);
        assert_eq!(heads(&list), [2, 4, 6, 8]);
        assert_eq!(verdict, Ok(()));
        assert_eq!(answer, Err(CodecError::CapacityExceeded));
    }
    #[test]
    #[should_panic(expected = "a chain carries into an input its entries are handed")]
    fn a_chain_that_carries_into_no_input_is_refused() {
        const PAST: &[Carry] = &[Carry {
            arg: 1,
            span: Span::range(1, 1),
        }];
        let _ = ChainTable::new(ChainEnd::Frame, None, Span::range(7, 1), PAST, 1);
    }

    #[test]
    #[should_panic(expected = "a chain carries a range an input's byte holds")]
    fn a_chain_that_carries_a_range_wider_than_a_byte_is_refused() {
        const WIDE: &[Carry] = &[Carry {
            arg: 0,
            span: Span::range(0, 9),
        }];
        let _ = ChainTable::new(ChainEnd::Frame, None, Span::range(7, 1), WIDE, 1);
    }

    #[test]
    fn a_range_tested_where_it_lies_is_set_exactly_where_its_value_is_not_zero() {
        // A flag's bit, an identity's bits, a range at the top of the carrier,
        // the whole carrier, and ranges past its 64 bits, which hold nothing.
        let ranges = [
            Span::range(7, 1),
            Span::range(0, 1),
            Span::range(2, 2),
            Span::range(4, 4),
            Span::range(60, 8),
            Span::range(63, 1),
            Span::range(0, 64),
            Span::range(0, 0),
            Span::range(64, 1),
            Span::range(200, 3),
        ];
        let mut state = 0x9E37_79B9_7F4A_7C15;
        for _ in 0..256 {
            let carrier = next(&mut state);
            for span in ranges {
                assert_eq!(
                    carrier & span.in_place() != 0,
                    span.of(carrier) != 0,
                    "{span:?} of {carrier:#x}"
                );
            }
        }
        assert_eq!(Span::range(7, 1).in_place(), 0x80);
        assert_eq!(Span::range(2, 2).in_place(), 0x0C);
        assert_eq!(Span::range(64, 1).in_place(), 0);
    }

    /// The next number of a sequence that covers every `u64` (xorshift), so a
    /// test reads many values and the same ones every run.
    fn next(state: &mut u64) -> u64 {
        *state ^= *state << 13;
        *state ^= *state >> 7;
        *state ^= *state << 17;
        *state
    }

    /// Every value of [`WRITTEN`] a run draws is read back as it was written:
    /// each kind of row, gated by a carrier's bit, by an input and by a clear
    /// bit, with the numbers the encode derives. A frame is written and read by
    /// one rule, the gate over the same numbers, so what is written is read
    /// whole and row for row.
    #[test]
    fn a_value_written_by_a_table_is_read_back_by_the_same_table() {
        const NAMES: [&str; 4] = ["", "a", "ok", "12345678"];
        // Byte strings as runs of slices, an empty slice among them.
        const BYTES: [&[FrameBytes<'static>]; 4] = [
            &[],
            &[FrameBytes::new(&[0x99])],
            &[FrameBytes::new(&[1]), FrameBytes::new(&[2, 3])],
            &[
                FrameBytes::new(&[0xFF, 0]),
                FrameBytes::new(&[]),
                FrameBytes::new(&[0xFF, 0]),
            ],
        ];
        let mut state = 0x9E37_79B9_7F4A_7C15u64;
        for _ in 0..512 {
            let draw = next(&mut state);
            let id = (draw & 1 == 1).then_some((draw >> 8) as u16);
            let name = (draw & 2 == 2).then_some(NAMES[(draw >> 24) as usize % NAMES.len()]);
            let body = (draw & 4 == 4).then_some((draw >> 32) as u8);
            let bytes = FrameRun::new(BYTES[(draw >> 40) as usize % BYTES.len()]);
            // The body's gate is the header's bit 4 clear, which the value
            // states; bits 5 and 6 are the value's own.
            let header = ((draw >> 48) as u8 & 0x60) | if body.is_some() { 0 } else { 0x10 };
            let said = Said {
                header,
                id,
                name,
                body,
                bytes,
            };
            let inputs = [u64::from(name.is_some())];
            let mut buf = [0u8; 32];
            let mut sink = SliceSink::new(&mut buf);
            assert_eq!(write_table(&mut sink, &WRITTEN, &inputs, &said), Ok(()));
            let n = sink.position();
            let mut reader = SceReader::new(&buf[..n]);
            let mut out = Stored::default();
            read_table(&mut reader, &WRITTEN, &inputs, &mut out);
            assert_eq!(reader.verdict(), Ok(()), "{:x?}", &buf[..n]);
            assert_eq!(reader.remaining(), 0, "{:x?}", &buf[..n]);
            // The header as written: bit 7 the id's presence, the low nibble
            // the count of the byte string.
            let written = u64::from(header)
                | if id.is_some() { 0x80 } else { 0 }
                | bytes.entry_count() as u64;
            assert_eq!(out.numbers[0], Some(written));
            assert_eq!(out.numbers[1], id.map(u64::from));
            assert_eq!(out.absent[1], id.is_none());
            assert_eq!(out.text, name);
            assert_eq!(out.absent[3], name.is_none());
            assert_eq!(
                out.body,
                body.map(|byte| ([(written >> 5) & 3, written & 1], byte))
            );
            assert_eq!(out.absent[4], body.is_none());
            assert!(
                out.bytes.is_some_and(|read| bytes.same_bytes(&read)),
                "{:x?}",
                &buf[..n]
            );
        }
    }
}
