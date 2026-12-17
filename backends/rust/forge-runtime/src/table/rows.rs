// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A codec's table: the layout of its value and its wire, one row per field in
//! wire order, `static` data read and written by the runtime's one decoder and
//! one encoder (docs/adr/0180, D2 and D3).
//!
//! A row says where its field is in the value (an offset and the kind of place
//! there, [`Form`]), how it is on the wire, whether it is there
//! ([`Presence`]), the number it keeps for the rows after it, and what its
//! encode derives into it ([`Derivation`]). The numbers a row reads are bit
//! ranges ([`Bits`]) of a number an earlier row kept, at one of the walker's
//! [`KEPT_NUMBERS`] slots, or of an input the codec is handed
//! ([`Source::Input`]).
//!
//! A chain ([`Form::Chain`]) is a row that names its rule, the chain scan's
//! own [`ChainScanTable`], the site its entries are shown to a hook at, what
//! it admits where its document states it, and its entry's table; a variant ([`Form::Variant`]) is a row over the value's
//! `#[repr(C, u8)]` enum, each arm the tag it is named by and the table and
//! offset of its body ([`VariantRows`], docs/adr/0180, D4).
//!
//! A table is checked when it is made ([`CodecTable::new`], in the `static`
//! that holds it), so a table that breaks a rule of the walker does not
//! compile: every number a row reads is one a row before it kept, every place
//! lies inside the value at its alignment and no two places overlap, every
//! form is one the walker reads, and every bound of the walker's frame holds.

use core::alloc::Layout;

use sce_portable_bytes::raw;

use super::layout::{FrameRun, FrameSlice};
use super::{Bits, Gate, Source, ROW_INPUTS};
use crate::chain::{ChainAdmit, ChainEnd, ChainScanTable, KeptPlaces, NO_PLACE};
use crate::records::ChainSite;

/// How many numbers the walker keeps for the rows after the ones that read
/// them: the slots a row's [`CodecRow::keep`] names. A codec that keeps more is
/// printed (docs/adr/0180, D1).
pub const KEPT_NUMBERS: usize = 16;

/// The most bytes of an entry read and not held: a list's entry past what its
/// storage holds (docs/adr/0077 §7) is read into a place of this many bytes in
/// the walker's frame and dropped there. A list whose entries are larger, and
/// whose storage holds fewer than its bound, is printed (docs/adr/0180, D1).
pub const SHOWN_ENTRY_BYTES: usize = 256;

/// The alignment of the place [`SHOWN_ENTRY_BYTES`] measures.
pub const SHOWN_ENTRY_ALIGN: usize = 16;

/// Which of a codec's value types a table states (docs/adr/0180, D2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableForm {
    /// The owned type at the storage profile `profile` names: one document's
    /// codec at two profiles is two types of two layouts, and two keys.
    Owned {
        /// The profile's name.
        profile: &'static str,
    },
    /// The view a frame is read as.
    View,
    /// The parts a sender fills (docs/adr/0180, D5), which an encode alone
    /// reads.
    Parts,
}

/// The identity of the type a table states: the digest of its document
/// (docs/adr/0174, D2), its codec's name and its form. A key, not an address,
/// names a type, since Rust promises no distinct address to two equal
/// constants (docs/adr/0180, D3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TableKey {
    /// The document's digest, its `SCE_DOCUMENT_DIGEST`.
    pub document: u64,
    /// The codec's name in its document.
    pub codec: &'static str,
    /// Which of the codec's types it is.
    pub form: TableForm,
}

/// The order of the bytes of a fixed integer on the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    /// The most significant byte first.
    Big,
    /// The least significant byte first.
    Little,
    /// The target's own order: a native field.
    Native,
}

/// A place that holds one number: what a row of a number writes its number
/// into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scalar {
    /// An integer of `bytes` bytes, 1, 2, 4 or 8, signed or unsigned: the low
    /// bytes of the number.
    Int {
        /// The integer's size.
        bytes: u8,
    },
    /// A `bool`: whether the number is not zero.
    Bool,
    /// An IEEE float of `bytes` bytes, 4 or 8, as the bits of its width.
    Float {
        /// The float's size.
        bytes: u8,
    },
    /// A declared enum, `#[repr(uN)]` of `bytes` bytes with explicit
    /// discriminants: the number is written only where `values` holds it, and
    /// otherwise the read refuses it as `UndeclaredEnumValue` (docs/adr/0099)
    /// and writes `total`, the value a total read answers. An enum of an open
    /// set is its carrier's integer, [`Scalar::Int`].
    Enum {
        /// The carrier's size.
        bytes: u8,
        /// The declared values, ascending.
        values: &'static [u64],
        /// The value a refused read writes: one of `values`.
        total: u64,
    },
}

/// Where the count of a byte string's bytes, a text's bytes, a list's entries
/// or a nested body's bytes is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Count {
    /// A number an earlier row kept, and what the count is beside it
    /// (`sce:length-arith`): the count is `of + plus`, and one the arithmetic
    /// takes below zero is refused.
    Kept {
        /// The number.
        of: Bits,
        /// What the count adds to it.
        plus: i8,
    },
    /// A ZInt held to `bits` (16, 32 or 64) right before the field, which the
    /// row reads and writes itself.
    Prefix {
        /// The width the ZInt is held to.
        bits: u8,
    },
    /// A count the document fixes.
    Fixed(u64),
    /// Every byte left in the frame; of a list, entries up to the frame's end.
    Rest,
}

/// The fewest and the most a count may be (docs/adr/0077; docs/adr/0065 §6, R7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bound {
    /// The fewest.
    pub least: u64,
    /// The most.
    pub most: u64,
}

impl Bound {
    /// The bound of `least` to `most`.
    pub const fn new(least: u64, most: u64) -> Self {
        Self { least, most }
    }

    /// The bound of none to `most`.
    pub const fn most(most: u64) -> Self {
        Self { least: 0, most }
    }
}

/// Where a list keeps what it holds, and where a byte string or a text keeps
/// the list of its bytes ([`StringHeld`]): a type whose layout this runtime or
/// `sce-portable-bytes` states (docs/adr/0180, D2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Held {
    /// Lent by the frame or by the sender: a byte string as a
    /// [`super::FrameBytes`], a text as a [`super::FrameText`], a list as a
    /// [`super::FrameSlice`] of its entries, which an encode alone reads.
    Frame,
    /// `SceBytes`, `SceString` or `BoundedList` at the `Inline` storage, of
    /// `capacity` elements (its `N`).
    Inline {
        /// The storage's `N`.
        capacity: usize,
    },
    /// `SceBytes`, `SceString` or `BoundedList` at the `Heap` storage, of at
    /// most `capacity` elements (its `N`).
    #[cfg(feature = "alloc")]
    Heap {
        /// The storage's `N`.
        capacity: usize,
    },
    /// A list a view reads ([`crate::view::ListView`], `#[repr(C)]`): the
    /// frame's bytes from its first entry to the frame's end, the count of its
    /// entries as a `u32` at [`SPAN_COUNT_AT`], and the `args` values each
    /// walk of it starts with, a byte each, at [`SPAN_ARGS_AT`]. It holds no
    /// entry: each is read where it lies, into the walker's frame
    /// ([`SHOWN_ENTRY_BYTES`]), when the list is read and when it is written.
    Span {
        /// How many values a walk starts with: the list's `K`.
        args: u8,
    },
    /// A list of one entry or more a view reads
    /// ([`crate::view::NonEmptyListView`], `#[repr(C)]`): its first entry,
    /// a value of the layout `first` read into the place, then the list of the
    /// entries after it laid out as [`Held::Span`] is, past the first entry at
    /// the list's alignment. A list a view needs a default of holds its first
    /// entry, since no list of no bytes is one entry or more.
    Headed {
        /// How many values a walk starts with: the list's `K`.
        args: u8,
        /// The layout of the first entry, the entry's table's own.
        first: Layout,
    },
}

/// Where a byte string or a text keeps its bytes: a type whose layout this
/// runtime or `sce-portable-bytes` states (docs/adr/0180, D2), laid out as the
/// list of its bytes is at the same storage. A view lends its byte strings
/// and texts from the frame, so no string is a list a view reads: a row holds
/// one in no form of [`Held::Span`], which has no spelling here.
///
/// ```compile_fail
/// use sce_forge_runtime::table::StringHeld;
/// const SPAN: StringHeld = StringHeld::Span { args: 1 };
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StringHeld {
    /// Lent by the frame or by the sender: a byte string as a
    /// [`super::FrameBytes`], a text as a [`super::FrameText`].
    Frame,
    /// `SceBytes` or `SceString` at the `Inline` storage, of `capacity`
    /// bytes (its `N`).
    Inline {
        /// The storage's `N`.
        capacity: usize,
    },
    /// `SceBytes` or `SceString` at the `Heap` storage, of at most
    /// `capacity` bytes (its `N`).
    #[cfg(feature = "alloc")]
    Heap {
        /// The storage's `N`.
        capacity: usize,
    },
}

/// Where the count of a list a view reads ([`Held::Span`]) is, past the run
/// of the frame's bytes its entries lie in.
pub const SPAN_COUNT_AT: usize = core::mem::size_of::<FrameSlice<'static, u8>>();

/// Where the values a walk of a list a view reads starts with are, past its
/// count.
pub const SPAN_ARGS_AT: usize = SPAN_COUNT_AT + core::mem::size_of::<u32>();

/// The layout of a list a view reads whose walk starts with `args` values:
/// the run, the count and the values, padded to the alignment of the run and
/// of the count, as `#[repr(C)]` lays them out.
pub(crate) const fn span_layout(args: u8) -> Layout {
    let run = core::mem::align_of::<FrameSlice<'static, u8>>();
    let count = core::mem::align_of::<u32>();
    let align = if run > count { run } else { count };
    let end = SPAN_ARGS_AT + args as usize;
    let size = (end + align - 1) & !(align - 1);
    match Layout::from_size_align(size, align) {
        Ok(layout) => layout,
        Err(_) => panic!("a list a view reads is no larger than a type can be"),
    }
}

/// Where the list after the first entry of a list of one entry or more a view
/// reads ([`Held::Headed`]) is: past its first entry, of the layout `first`,
/// at the alignment of a list a view reads whose walk starts with `args`
/// values, as `#[repr(C)]` lays them out.
pub(crate) const fn headed_rest_at(first: Layout, args: u8) -> usize {
    let align = span_layout(args).align();
    (first.size() + align - 1) & !(align - 1)
}

/// The layout of a list of one entry or more a view reads ([`Held::Headed`])
/// whose first entry is of the layout `first` and whose walk starts with
/// `args` values: the first entry, then the list after it, padded to the
/// greater alignment of the two, as `#[repr(C)]` lays them out.
pub(crate) const fn headed_layout(first: Layout, args: u8) -> Layout {
    let rest = span_layout(args);
    let align = if first.align() > rest.align() {
        first.align()
    } else {
        rest.align()
    };
    let end = headed_rest_at(first, args) + rest.size();
    let size = (end + align - 1) & !(align - 1);
    match Layout::from_size_align(size, align) {
        Ok(layout) => layout,
        Err(_) => panic!("a list a view reads is no larger than a type can be"),
    }
}

impl Held {
    /// The layout of the place that holds elements of `element`'s layout this
    /// way; `None` where none can.
    const fn layout(self, element: Layout) -> Option<Layout> {
        match self {
            Held::Frame => Some(Layout::new::<FrameSlice<'static, u8>>()),
            Held::Inline { capacity } => raw::inline_layout(element, capacity),
            #[cfg(feature = "alloc")]
            Held::Heap { .. } => Some(raw::HEAP_LAYOUT),
            Held::Span { args } => Some(span_layout(args)),
            Held::Headed { args, first } => Some(headed_layout(first, args)),
        }
    }

    /// How many elements the place holds; `u64::MAX` for a lent one and for a
    /// list a view reads, which holds none and reads every one.
    const fn capacity(self) -> u64 {
        match self {
            Held::Frame | Held::Span { .. } | Held::Headed { .. } => u64::MAX,
            Held::Inline { capacity } => capacity as u64,
            #[cfg(feature = "alloc")]
            Held::Heap { capacity } => capacity as u64,
        }
    }

    /// Whether the place owns an allocation its drop releases.
    const fn allocates(self) -> bool {
        match self {
            Held::Frame | Held::Inline { .. } | Held::Span { .. } | Held::Headed { .. } => false,
            #[cfg(feature = "alloc")]
            Held::Heap { .. } => true,
        }
    }
}

impl StringHeld {
    /// How the list of the string's bytes is held: at the same storage, of the
    /// same `N`, which is how the string is laid out.
    pub(crate) const fn list(self) -> Held {
        match self {
            StringHeld::Frame => Held::Frame,
            StringHeld::Inline { capacity } => Held::Inline { capacity },
            #[cfg(feature = "alloc")]
            StringHeld::Heap { capacity } => Held::Heap { capacity },
        }
    }
}

/// How a field is on the wire, and the kind of place it is written into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// An integer of `bytes` bytes (1, 2, 4 or 8) in `order`, sign-extended
    /// where `signed` to the number the row keeps, written into `into`, or
    /// held by no place (a flags carrier, a count, which the walker keeps in its
    /// frame of numbers alone).
    Fixed {
        /// The integer's size.
        bytes: u8,
        /// The order of its bytes.
        order: Order,
        /// Whether it is two's complement.
        signed: bool,
        /// Its place, if the value holds it.
        into: Option<Scalar>,
    },
    /// A field of a fixed layout: the bit range `of` of a number an earlier
    /// row kept, which reads no byte. Its encode is the word's: the row that
    /// writes the word derives the range from this row's place
    /// ([`DerivedFrom::Value`]).
    Bits {
        /// The range.
        of: Bits,
        /// Its place.
        into: Scalar,
    },
    /// A ZInt held to `bits`, 16, 32 or 64: a wider value is
    /// `VleWidthOverflow`.
    ZInt {
        /// The width the ZInt is held to.
        bits: u8,
        /// Its place, if the value holds it.
        into: Option<Scalar>,
    },
    /// A QUIC variable-length integer (RFC 9000 §16) held to `bits`, 8, 16, 32
    /// or 64: a wider value is `VleWidthOverflow`, and a value of a 64-bit
    /// place past sixty-two bits has no encoding (docs/adr/0198).
    QuicVarint {
        /// The width the integer is held to.
        bits: u8,
        /// Its place, if the value holds it.
        into: Option<Scalar>,
    },
    /// A byte string of `count` bytes within `bound` (`LengthOutOfRange`
    /// outside it), kept as `held` says.
    Bytes {
        /// Where the count is read.
        count: Count,
        /// The fewest and the most bytes.
        bound: Bound,
        /// Its place.
        held: StringHeld,
    },
    /// A text: [`Form::Bytes`] that are UTF-8, or `InvalidUtf8`.
    Text {
        /// Where the count of bytes is read.
        count: Count,
        /// The fewest and the most bytes.
        bound: Bound,
        /// Its place.
        held: StringHeld,
    },
    /// A byte string a sender lends as a run of slices
    /// ([`super::FrameRun`]), laid out or walked (docs/adr/0204): what a
    /// codec's parts hold a byte string as (docs/adr/0180, D5), which an
    /// encode alone reads. A text the parts hold is the same run, its pieces'
    /// UTF-8 bytes ([`super::FrameTextRun`], laid out as a `FrameRun`;
    /// docs/adr/0180, amendment of 2026-12-17), so it is this row too: no
    /// write of a text checks its bytes, which each piece's `str` holds to
    /// UTF-8. Its place holds the runtime's `FrameRun` in either
    /// form, and the row reads it through the run's own length and write. It
    /// is written as [`Form::Bytes`] is, by the same code: its count the bytes
    /// of its slices together, then each slice by one write. Its bound was
    /// checked where the run was made, so the write does not check it again. A
    /// table that holds one is read from no frame
    /// ([`CodecTable::decodable`]): a decoded frame is one span, read as
    /// [`Form::Bytes`].
    Run {
        /// Where the count is read.
        count: Count,
        /// The fewest and the most bytes.
        bound: Bound,
    },
    /// A nested codec, read by its own table into a place of its type, handed
    /// `inputs`; where `length` is stated, it is read within that many bytes.
    Nested {
        /// The nested codec's table.
        table: &'static CodecTable,
        /// The count of bytes the body occupies, where the wire says one.
        length: Option<Count>,
        /// What the body is handed, at most [`ROW_INPUTS`].
        inputs: &'static [Bits],
    },
    /// A list of `count` entries within `bound` (`TooManyElements` past the
    /// most, `NeedMoreBytes` below the fewest), each read by `entry`'s table,
    /// handed `inputs`, and kept as `held` says.
    List {
        /// The entry's table.
        entry: &'static CodecTable,
        /// Where the count of entries is read.
        count: Count,
        /// The fewest and the most entries.
        bound: Bound,
        /// Its place.
        held: Held,
        /// What each entry is handed, at most [`ROW_INPUTS`].
        inputs: &'static [Bits],
    },
    /// A chain (`<sce:tlv-chain>`, docs/adr/0136): entries of `entry`'s table
    /// read while the rule `scan` says another follows, each shown to the
    /// read's hook and kept as `held` says (docs/adr/0180, D4). Where the
    /// document states what the chain admits, a view's read judges each entry
    /// by `admit` and the set its reader carries before the hook is shown it
    /// (docs/adr/0229, D2); the eager read of an owned value reads what the peer sent, as an observer
    /// does (docs/adr/0173 decision 5). The rule's carrier is the
    /// row of `entry`'s table whose number its ranges are bits of. A chain a
    /// table states carries nothing from one entry to the next and hands its
    /// entries nothing: its rule states no carry ([`ChainScanTable::new`]).
    /// Its encode sets the flag a chain that ends on one is closed by on each
    /// entry but the last, in place of what the entry holds (docs/adr/0065 §6
    /// R7).
    Chain {
        /// The chain's rule: how it ends, its depth and its carrier.
        scan: &'static ChainScanTable,
        /// The site its entries are shown to a hook at (docs/adr/0130), no
        /// part of the rule, so chains of one rule name one table
        /// (docs/adr/0225).
        site: &'static ChainSite,
        /// What the chain admits of the entries it reads, where its document
        /// states it.
        admit: Option<&'static ChainAdmit>,
        /// The places a view keeps the entry of each known identity it names a
        /// field for in (docs/adr/0180, D6), by the rank `admit` answers for
        /// the identity; `None` where it keeps none. A fact of the view, not of
        /// what the chain admits, so the admission is numbers alone
        /// (docs/adr/0229, D8).
        kept: Option<&'static KeptPlaces>,
        /// The entry's table.
        entry: &'static CodecTable,
        /// Its place.
        held: Held,
    },
    /// A variant (`<sce:variant>`): the arm of `arms` the tag `tag` names,
    /// its discriminant written into the value's `#[repr(C, u8)]` enum at the
    /// place and its body read by its own table at its offset (docs/adr/0180,
    /// D4). The tag is a range of a number kept before the row, whose mask has
    /// a hole for each bit the tag leaves out (`tag-except`), or of an input,
    /// where the caller's tag dispatches the body.
    Variant {
        /// The tag.
        tag: Bits,
        /// The arms.
        arms: &'static VariantRows,
    },
}

impl Form {
    /// Whether the value holds a place for the field: all but a number the
    /// wire carries and the value does not hold.
    pub(crate) const fn holds_place(self) -> bool {
        !matches!(
            self,
            Form::Fixed { into: None, .. }
                | Form::ZInt { into: None, .. }
                | Form::QuicVarint { into: None, .. }
        )
    }

    /// The layout of the place the form writes into; `None` where the value
    /// holds no place for the field.
    const fn place(self) -> Option<Layout> {
        match self {
            Form::Fixed {
                into: Some(scalar), ..
            }
            | Form::ZInt {
                into: Some(scalar), ..
            }
            | Form::QuicVarint {
                into: Some(scalar), ..
            }
            | Form::Bits { into: scalar, .. } => Some(scalar_layout(scalar)),
            Form::Fixed { into: None, .. }
            | Form::ZInt { into: None, .. }
            | Form::QuicVarint { into: None, .. } => None,
            Form::Bytes { held, .. } | Form::Text { held, .. } => {
                match held.list().layout(Layout::new::<u8>()) {
                    Some(layout) => Some(layout),
                    None => panic!("a byte string's storage is no larger than a type can be"),
                }
            }
            Form::Run { .. } => Some(Layout::new::<FrameRun<'static>>()),
            Form::Nested { table, .. } => Some(table.layout),
            Form::List { entry, held, .. } | Form::Chain { entry, held, .. } => {
                match held.layout(entry.layout) {
                    Some(layout) => Some(layout),
                    None => panic!("a list's storage is no larger than a type can be"),
                }
            }
            Form::Variant { arms, .. } => Some(arms.layout),
        }
    }
}

/// The body of an arm a build holds: the enum's discriminant of the arm, the
/// offset of its body in the enum, read off the enum's private mirror
/// (`offset_of!`, docs/adr/0180, D4), its table and the numbers it is handed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuiltArm {
    /// The arm's discriminant in the `#[repr(C, u8)]` enum.
    pub discriminant: u8,
    /// The offset of the arm's body in the enum.
    pub at: usize,
    /// The body's table.
    pub table: &'static CodecTable,
    /// What the body is handed, at most [`ROW_INPUTS`].
    pub inputs: &'static [Bits],
}

/// The body of an arm of a variant: in every build a row, whose table is
/// chosen by `#[cfg]` on two `const` items (docs/adr/0180, D3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArmBody {
    /// The arm's body, which the build holds.
    Built(BuiltArm),
    /// An arm under a feature the build leaves out: its tag is refused as
    /// `VariantArmNotBuilt`.
    NotBuilt,
}

/// One known arm of a variant: the tag that names it and its body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArmRow {
    /// The tag.
    pub tag: u64,
    /// Its body.
    pub body: ArmBody,
}

/// What a tag no known arm names is read as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Otherwise {
    /// Nothing: the tag is refused as `UndeclaredEnumValue`.
    Refused,
    /// The default arm, which keeps the tag beside its body: an integer of
    /// `tag_bytes` bytes at `tag_at` in the enum.
    Kept {
        /// The offset of the tag the arm keeps.
        tag_at: usize,
        /// The size of the tag's integer.
        tag_bytes: u8,
        /// Its body.
        body: ArmBody,
    },
}

/// The arm a value holds, read off its enum's discriminant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HeldArm {
    /// A known arm, of the tag `tag`.
    Known {
        /// The arm's tag.
        tag: u64,
        /// Its body.
        body: BuiltArm,
    },
    /// The default arm, whose tag the value keeps at `tag_at`.
    Other {
        /// The offset of the tag the arm keeps.
        tag_at: usize,
        /// The size of the tag's integer.
        tag_bytes: u8,
        /// Its body.
        body: BuiltArm,
    },
}

/// The arms of a variant as rows (docs/adr/0180, D4): the layout of the
/// value's `#[repr(C, u8)]` enum, its known arms by ascending tag, what a tag
/// none of them names is read as, and the arm a refused read writes, the one
/// the value's default holds. Made by [`VariantRows::new`] only, which checks
/// it, in the constant that holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VariantRows {
    layout: Layout,
    arms: &'static [ArmRow],
    otherwise: Otherwise,
    made: HeldArm,
}

impl VariantRows {
    /// The arms of an enum of `size` bytes at `align`, checked: the known
    /// arms are ascending and distinct by tag, at most 255; every body a build
    /// holds lies inside the enum at its table's alignment, past the
    /// discriminant; a kept tag is an integer inside the enum; and `made`,
    /// the index among `arms` of the arm the value's default holds, or `None`
    /// where that is the default arm (which keeps the tag 0), names an arm the
    /// build holds. A variant that breaks one of these does not compile.
    ///
    /// Whether a frame is read into the enum is not the variant's to say: a
    /// body no frame is read into (the parts a sender fills, docs/adr/0180,
    /// D5) makes the table that holds the variant one no frame is read into
    /// ([`CodecTable::decodable`]), as a list lent by its sender does, and
    /// a read of that table does not compile.
    pub const fn new(
        size: usize,
        align: usize,
        arms: &'static [ArmRow],
        otherwise: Otherwise,
        made: Option<u8>,
    ) -> Self {
        let layout = match Layout::from_size_align(size, align) {
            Ok(layout) => layout,
            Err(_) => panic!("a variant's enum has a size and a power-of-two alignment"),
        };
        assert!(
            arms.len() < 256,
            "a variant's enum names its arms by a byte"
        );
        let mut at = 0;
        while at < arms.len() {
            assert!(
                at == 0 || arms[at - 1].tag < arms[at].tag,
                "a variant's known arms are ascending and distinct by tag"
            );
            check_arm(arms[at].body, layout);
            at += 1;
        }
        if let Otherwise::Kept {
            tag_at,
            tag_bytes,
            body,
        } = otherwise
        {
            let tag = int_layout(tag_bytes);
            assert!(
                tag_at % tag.align() == 0 && tag_at >= 1 && tag_at + tag.size() <= size,
                "a default arm keeps its tag inside the enum, past the discriminant"
            );
            check_arm(body, layout);
        }
        let made = match made {
            Some(arm) => {
                assert!(
                    (arm as usize) < arms.len(),
                    "a variant's default holds one of its arms"
                );
                match arms[arm as usize].body {
                    ArmBody::Built(body) => HeldArm::Known {
                        tag: arms[arm as usize].tag,
                        body,
                    },
                    ArmBody::NotBuilt => panic!("a variant's default holds an arm the build holds"),
                }
            }
            None => match otherwise {
                Otherwise::Kept {
                    tag_at,
                    tag_bytes,
                    body: ArmBody::Built(body),
                } => HeldArm::Other {
                    tag_at,
                    tag_bytes,
                    body,
                },
                _ => panic!("a variant's default holds an arm the build holds"),
            },
        };
        Self {
            layout,
            arms,
            otherwise,
            made,
        }
    }

    /// The known arm `tag` names, if one does.
    pub(crate) fn arm(&self, tag: u64) -> Option<ArmBody> {
        let at = self.arms.binary_search_by_key(&tag, |arm| arm.tag).ok()?;
        self.arms.get(at).map(|arm| arm.body)
    }

    /// What a tag no known arm names is read as.
    pub(crate) const fn otherwise(&self) -> Otherwise {
        self.otherwise
    }

    /// The arm the value's default holds, a body the build holds: the arm a
    /// refused read writes, the default arm keeping the tag 0.
    pub(crate) const fn made(&self) -> HeldArm {
        self.made
    }

    /// The arm the enum's discriminant `discriminant` names; `None` for one no
    /// arm the build holds has, which no value holds.
    pub(crate) fn held(&self, discriminant: u8) -> Option<HeldArm> {
        if let Otherwise::Kept {
            tag_at,
            tag_bytes,
            body: ArmBody::Built(body),
        } = self.otherwise
        {
            if body.discriminant == discriminant {
                return Some(HeldArm::Other {
                    tag_at,
                    tag_bytes,
                    body,
                });
            }
        }
        self.arms.iter().find_map(|arm| match arm.body {
            ArmBody::Built(body) if body.discriminant == discriminant => {
                Some(HeldArm::Known { tag: arm.tag, body })
            }
            _ => None,
        })
    }

    /// The bodies the build holds, the default arm's last.
    const fn body(&self, at: usize) -> Option<BuiltArm> {
        if at < self.arms.len() {
            return match self.arms[at].body {
                ArmBody::Built(body) => Some(body),
                ArmBody::NotBuilt => None,
            };
        }
        if at == self.arms.len() {
            if let Otherwise::Kept {
                body: ArmBody::Built(body),
                ..
            } = self.otherwise
            {
                return Some(body);
            }
        }
        None
    }

    /// How many bodies [`Self::body`] counts past.
    const fn bodies(&self) -> usize {
        self.arms.len() + 1
    }
}

impl HeldArm {
    /// The arm's body.
    pub(crate) const fn body(self) -> BuiltArm {
        match self {
            HeldArm::Known { body, .. } | HeldArm::Other { body, .. } => body,
        }
    }
}

/// Check the body of an arm of an enum of `value`'s layout.
const fn check_arm(body: ArmBody, value: Layout) {
    if let ArmBody::Built(arm) = body {
        let place = arm.table.layout;
        assert!(
            arm.at >= 1 && arm.at % place.align() == 0,
            "an arm's body lies past the discriminant at its alignment"
        );
        assert!(
            arm.at <= value.size() && place.size() <= value.size() - arm.at,
            "an arm's body lies inside the enum"
        );
    }
}

/// The layout of a scalar's place.
const fn scalar_layout(scalar: Scalar) -> Layout {
    match scalar {
        Scalar::Int { bytes } | Scalar::Enum { bytes, .. } => int_layout(bytes),
        Scalar::Bool => Layout::new::<bool>(),
        Scalar::Float { bytes: 4 } => Layout::new::<f32>(),
        Scalar::Float { bytes: 8 } => Layout::new::<f64>(),
        Scalar::Float { .. } => panic!("a float is 4 or 8 bytes"),
    }
}

/// The layout of an integer of `bytes` bytes.
const fn int_layout(bytes: u8) -> Layout {
    match bytes {
        1 => Layout::new::<u8>(),
        2 => Layout::new::<u16>(),
        4 => Layout::new::<u32>(),
        8 => Layout::new::<u64>(),
        _ => panic!("an integer is 1, 2, 4 or 8 bytes"),
    }
}

/// Whether a field is on the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Presence {
    /// Always.
    Always,
    /// Where `gate` is open (`sce:present-if`): a bit of a kept number, its
    /// complement or a disjunction of such bits. The field's place is a
    /// [`super::Maybe`] of the form's place, whose value is `value_at` bytes
    /// past its flag (`Maybe::<P>::VALUE_OFFSET`).
    Gated {
        /// The gate.
        gate: Gate,
        /// The offset of the `Maybe`'s value from its flag.
        value_at: usize,
    },
}

/// What the encode computes a number of a row from (docs/adr/0058), by the
/// index of the row it reads in the same table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DerivedFrom {
    /// 1 where the gated field of the row is present, 0 where it is absent.
    Present(u16),
    /// 0 where the gated field of the row is present, 1 where it is absent: the
    /// flag of a field present where the flag is clear.
    Absent(u16),
    /// The count of the byte string, the text or the list of the row, less what
    /// its count adds to the number ([`Count::Kept`]).
    Count(u16),
    /// The count of bytes the nested body of the row writes, less what its
    /// length adds to the number ([`Count::Kept`]).
    Length(u16),
    /// The number the place of the row holds: a field of a fixed layout
    /// ([`Form::Bits`]) written into its word.
    Value(u16),
    /// The tag of the arm the variant of the row holds: a known arm's own, the
    /// default arm's kept, written into the bits the variant's tag reads, the
    /// holes its mask leaves kept (docs/adr/0180, D4).
    Tag(u16),
}

/// A number the encode writes into the bits `shift` to `shift + width` of a
/// row's number, computed from `from`: refused as `LengthOutOfRange` where it
/// does not fit them, and as `InconsistentSource` where two derivations of one
/// range disagree. A count, a length or a value of a field the value does not
/// hold writes nothing, and the range keeps the bits the row's place holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Derivation {
    /// The lowest bit of the range.
    pub shift: u8,
    /// The range's width, 1 to 64.
    pub width: u8,
    /// What it is computed from.
    pub from: DerivedFrom,
}

/// One field of a codec's table: where it is in the value, how it is on the
/// wire, whether it is there, the slot of the number it keeps and what its
/// encode derives into its number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CodecRow {
    /// The offset of the field's place in the value (`core::mem::offset_of!`);
    /// zero where the form holds no place.
    pub at: usize,
    /// How it is on the wire and the kind of its place.
    pub form: Form,
    /// Whether it is on the wire.
    pub presence: Presence,
    /// The slot of the walker's frame the row's number is kept in, below
    /// [`KEPT_NUMBERS`]: of a number, the number; of a byte string, a text or
    /// a list, its count; of a nested body, zero.
    pub keep: Option<u8>,
    /// What the encode derives into the row's number.
    pub derive: &'static [Derivation],
    /// The bytes the field is preceded by on the wire where it is present: the
    /// padding to an alignment (`sce:dma-burst-align`, docs/adr/0180, D3),
    /// which the decode reads past and the encode writes as zeros.
    pub pad: u32,
}

impl CodecRow {
    /// The row of the field at `at` of the form `form`, always present,
    /// keeping nothing, deriving nothing and preceded by no padding.
    pub const fn new(at: usize, form: Form) -> Self {
        Self {
            at,
            form,
            presence: Presence::Always,
            keep: None,
            derive: &[],
            pad: 0,
        }
    }

    /// The row preceded on the wire by `pad` bytes of padding.
    pub const fn padded(mut self, pad: u32) -> Self {
        self.pad = pad;
        self
    }

    /// The row present where `gate` is open, its place a `Maybe` whose value is
    /// `value_at` bytes past its flag.
    pub const fn gated(mut self, gate: Gate, value_at: usize) -> Self {
        self.presence = Presence::Gated { gate, value_at };
        self
    }

    /// The row keeping its number in the slot `slot`.
    pub const fn keeping(mut self, slot: u8) -> Self {
        self.keep = Some(slot);
        self
    }

    /// The row whose encode derives `derive` into its number.
    pub const fn deriving(mut self, derive: &'static [Derivation]) -> Self {
        self.derive = derive;
        self
    }

    /// The layout of the row's whole place, a `Maybe` where it is gated;
    /// `None` where the value holds none.
    const fn whole_place(&self) -> Option<Layout> {
        let place = match self.form.place() {
            Some(place) => place,
            None => return None,
        };
        match self.presence {
            Presence::Always => Some(place),
            Presence::Gated { value_at, .. } => {
                // `#[repr(C)]` of a `bool` and the place: the value at the
                // place's alignment past the flag, the whole a multiple of it.
                assert!(
                    value_at == place.align(),
                    "a gated field's place is a Maybe, its value at Maybe::<P>::VALUE_OFFSET"
                );
                let end = value_at + place.size();
                let size = (end + place.align() - 1) & !(place.align() - 1);
                match Layout::from_size_align(size, place.align()) {
                    Ok(layout) => Some(layout),
                    Err(_) => panic!("a Maybe is no larger than a type can be"),
                }
            }
        }
    }
}

/// The layout of a codec's value and its wire: the type's size and
/// alignment, its key, its depth and its rows in wire order (docs/adr/0180,
/// D2). Made by [`CodecTable::new`] only, which checks it, in the `static`
/// that holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CodecTable {
    key: TableKey,
    layout: Layout,
    depth: u16,
    least: u64,
    owns: bool,
    decodable: bool,
    rows: &'static [CodecRow],
}

impl CodecTable {
    /// The table of the type `key` names, of `size` bytes at `align`, whose
    /// fields are `rows` in wire order, checked:
    ///
    /// - every number a row reads is kept by a row before it, at a slot below
    ///   [`KEPT_NUMBERS`], or is an input below [`ROW_INPUTS`], and a row
    ///   hands a body at most [`ROW_INPUTS`] numbers;
    /// - every form is one the walker reads (the widths, the bounds, the counts),
    ///   and a scalar's place holds the number its wire carries;
    /// - every place lies inside the value at its alignment, a gated one a
    ///   `Maybe` of it, and no two places overlap;
    /// - every derivation is of a row that holds what it computes from, and
    ///   fits a number;
    /// - a list read to the frame's end has entries of a byte or more, and a
    ///   list whose storage holds fewer entries than its bound has entries the
    ///   walker's frame holds ([`SHOWN_ENTRY_BYTES`]).
    ///
    /// A table that breaks one of these does not compile. Its depth, the
    /// nesting the walker recurses through, is computed here from the tables
    /// its rows name, which a cycle of tables could not be.
    pub const fn new(key: TableKey, size: usize, align: usize, rows: &'static [CodecRow]) -> Self {
        let layout = match Layout::from_size_align(size, align) {
            Ok(layout) => layout,
            Err(_) => panic!("a codec's type has a size and a power-of-two alignment"),
        };
        assert!(
            size % align == 0,
            "a codec's type's size is a multiple of its alignment"
        );
        let mut depth: u16 = 1;
        let mut least: u64 = 0;
        let mut owns = false;
        let mut decodable = true;
        let mut at = 0;
        while at < rows.len() {
            let row = &rows[at];
            check_row(rows, at, layout);
            // A list a view reads holds none of its entries but the first of
            // one that holds it apart, so it owns nothing another entry would;
            // its entries are still read through their table, as deep.
            let nested = match row.form {
                Form::Nested { table, .. } => Some((table, true)),
                Form::List {
                    entry: table, held, ..
                }
                | Form::Chain {
                    entry: table, held, ..
                } => Some((table, !matches!(held, Held::Span { .. }))),
                _ => None,
            };
            if let Some((table, holds)) = nested {
                depth = deeper(depth, table);
                owns = owns || (holds && table.owns);
                decodable = decodable && table.decodable;
            }
            if let Form::Variant { arms, .. } = row.form {
                let mut b = 0;
                while b < arms.bodies() {
                    if let Some(body) = arms.body(b) {
                        depth = deeper(depth, body.table);
                        owns = owns || body.table.owns;
                        decodable = decodable && body.table.decodable;
                    }
                    b += 1;
                }
            }
            match row.form {
                Form::Bytes { held, .. } | Form::Text { held, .. } => {
                    owns = owns || held.list().allocates();
                }
                Form::Run { .. } => decodable = false,
                Form::List { held, .. } | Form::Chain { held, .. } => {
                    owns = owns || held.allocates();
                    decodable = decodable && !matches!(held, Held::Frame);
                }
                _ => {}
            }
            if matches!(row.presence, Presence::Always) {
                least = least
                    .saturating_add(row.pad as u64)
                    .saturating_add(least_bytes(row.form));
            }
            at += 1;
        }
        check_disjoint(rows);
        Self {
            key,
            layout,
            depth,
            least,
            owns,
            decodable,
            rows,
        }
    }

    /// The key of the type the table states.
    pub const fn key(&self) -> &TableKey {
        &self.key
    }

    /// The size and alignment of the type the table states.
    pub const fn layout(&self) -> Layout {
        self.layout
    }

    /// How many tables deep a read of this one recurses, this one counted: an
    /// image's stack bound is this times the walker's frame, plus the deepest
    /// sink or hook method it calls.
    pub const fn depth(&self) -> u16 {
        self.depth
    }

    /// The fewest bytes a frame of this codec occupies.
    pub const fn least_bytes(&self) -> u64 {
        self.least
    }

    /// Whether a value of the type owns an allocation its drop releases: a
    /// byte string, a text or a list at the `Heap` storage, here or in a table
    /// it names.
    pub const fn owns(&self) -> bool {
        self.owns
    }

    /// Whether a frame is read into the type: false for a type that holds a
    /// list lent by its sender ([`Held::Frame`] of a list) or a byte string
    /// lent as a run of slices ([`Form::Run`]), which an encode alone reads,
    /// here, in a body or a list's entry it holds, or in the body of an arm of
    /// its variant.
    pub const fn decodable(&self) -> bool {
        self.decodable
    }

    /// The rows, in wire order.
    pub const fn rows(&self) -> &'static [CodecRow] {
        self.rows
    }
}

/// The depth of a table that nests `table`, at least `depth`.
const fn deeper(depth: u16, table: &CodecTable) -> u16 {
    assert!(
        table.depth < u16::MAX,
        "a codec nests fewer tables than a depth counts"
    );
    if table.depth + 1 > depth {
        table.depth + 1
    } else {
        depth
    }
}

/// The fewest bytes a field of `form` occupies on the wire.
const fn least_bytes(form: Form) -> u64 {
    match form {
        Form::Fixed { bytes, .. } => bytes as u64,
        Form::Bits { .. } => 0,
        Form::ZInt { .. } | Form::QuicVarint { .. } => 1,
        Form::Bytes { count, bound, .. }
        | Form::Text { count, bound, .. }
        | Form::Run { count, bound } => prefix_bytes(count).saturating_add(fewest(count, bound)),
        Form::Nested { table, length, .. } => match length {
            Some(Count::Fixed(n)) => n,
            Some(count) => prefix_bytes(count).saturating_add(table.least),
            None => table.least,
        },
        Form::List {
            entry,
            count,
            bound,
            ..
        } => prefix_bytes(count).saturating_add(fewest(count, bound).saturating_mul(entry.least)),
        // A chain closed by an entry flag is one entry or more
        // (docs/adr/0065 §6 R7); one that ends with its frame may be none.
        Form::Chain { scan, entry, .. } => match scan.chain().end {
            ChainEnd::Flag => entry.least,
            ChainEnd::Frame => 0,
        },
        // The fewest of the bodies the build holds: a tag of no such arm is a
        // refusal, which is no frame.
        Form::Variant { arms, .. } => {
            let mut fewest = u64::MAX;
            let mut b = 0;
            while b < arms.bodies() {
                if let Some(body) = arms.body(b) {
                    if body.table.least < fewest {
                        fewest = body.table.least;
                    }
                }
                b += 1;
            }
            if fewest == u64::MAX {
                0
            } else {
                fewest
            }
        }
    }
}

/// The byte of a ZInt prefix a count is read from, where it is one.
const fn prefix_bytes(count: Count) -> u64 {
    match count {
        Count::Prefix { .. } => 1,
        _ => 0,
    }
}

/// The fewest a count of `count` within `bound` is.
const fn fewest(count: Count, bound: Bound) -> u64 {
    match count {
        Count::Fixed(n) => n,
        Count::Rest => 0,
        Count::Kept { .. } | Count::Prefix { .. } => bound.least,
    }
}

/// Whether the number `bits` reads is kept by a row before the row at `at`, or
/// is an input the codec is handed.
const fn reads_before(bits: Bits, rows: &[CodecRow], at: usize) -> bool {
    match bits.from {
        Source::Row(slot) => {
            let mut before = 0;
            while before < at {
                if let Some(kept) = rows[before].keep {
                    if kept == slot {
                        return true;
                    }
                }
                before += 1;
            }
            false
        }
        Source::Input(input) => (input as usize) < ROW_INPUTS,
    }
}

/// Whether every number `gate` reads is kept before the row at `at`, each
/// clause of a disjunction a flag and the disjunction of one clause or more.
const fn gate_before(gate: Gate, rows: &[CodecRow], at: usize) -> bool {
    match gate {
        Gate::Always => true,
        Gate::Set(bits) | Gate::Clear(bits) => reads_before(bits, rows, at),
        Gate::Any(clauses) => {
            let mut c = 0;
            while c < clauses.len() {
                match clauses[c] {
                    Gate::Set(bits) | Gate::Clear(bits) => {
                        if !reads_before(bits, rows, at) {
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

/// Whether every number `inputs` reads is kept before the row at `at`, and
/// they are at most [`ROW_INPUTS`].
const fn inputs_before(inputs: &[Bits], rows: &[CodecRow], at: usize) -> bool {
    if inputs.len() > ROW_INPUTS {
        return false;
    }
    let mut i = 0;
    while i < inputs.len() {
        if !reads_before(inputs[i], rows, at) {
            return false;
        }
        i += 1;
    }
    true
}

/// Whether a count is one the walker reads, before the row at `at`.
const fn count_valid(count: Count, bound: Bound, rows: &[CodecRow], at: usize) -> bool {
    bound.least <= bound.most
        && match count {
            Count::Kept { of, .. } => reads_before(of, rows, at),
            Count::Prefix { bits } => matches!(bits, 16 | 32 | 64),
            Count::Fixed(n) => {
                if n < bound.least {
                    false
                } else {
                    n <= bound.most
                }
            }
            Count::Rest => true,
        }
}

/// The most a number of `bits` bits is.
const fn bits_most(bits: u32) -> u64 {
    if bits >= 64 {
        u64::MAX
    } else {
        (1u64 << bits) - 1
    }
}

/// The most an integer of `bytes` bytes holds.
const fn bytes_most(bytes: u8) -> u64 {
    bits_most(bytes as u32 * 8)
}

/// Whether an enum's declared values are ascending, each at most `most`, and
/// its total one of them.
const fn enum_valid(values: &[u64], total: u64, most: u64) -> bool {
    let mut found = false;
    let mut v = 0;
    while v < values.len() {
        if values[v] > most || (v > 0 && values[v - 1] >= values[v]) {
            return false;
        }
        if values[v] == total {
            found = true;
        }
        v += 1;
    }
    found
}

/// Whether `scalar` is a place a fixed integer of `bytes` bytes is written
/// into: an integer, an enum's carrier or a float of its width, or a `bool`.
/// A place of the wire's own width is what the encode reads back whole.
const fn fixed_place(scalar: Scalar, bytes: u8) -> bool {
    match scalar {
        Scalar::Int { bytes: held } | Scalar::Float { bytes: held } => held == bytes,
        Scalar::Enum {
            bytes: held,
            values,
            total,
        } => held == bytes && enum_valid(values, total, bytes_most(held)),
        Scalar::Bool => true,
    }
}

/// Whether `scalar` is a place every number up to `most` a ZInt or a range of
/// a word carries is written into: an integer at least as wide, an enum whose
/// declared values its carrier and the wire hold, or a `bool`.
const fn number_place(scalar: Scalar, most: u64) -> bool {
    match scalar {
        Scalar::Int { bytes } => bytes_most(bytes) >= most,
        Scalar::Enum {
            bytes,
            values,
            total,
        } => {
            let carrier = bytes_most(bytes);
            enum_valid(values, total, if carrier < most { carrier } else { most })
        }
        Scalar::Float { .. } => false,
        Scalar::Bool => true,
    }
}

/// Check the row at `at` of `rows`, of a value of `value`'s layout.
const fn check_row(rows: &[CodecRow], at: usize, value: Layout) {
    let row = &rows[at];
    if let Some(slot) = row.keep {
        assert!(
            (slot as usize) < KEPT_NUMBERS,
            "a row keeps its number at a slot below KEPT_NUMBERS"
        );
    }
    if let Presence::Gated { gate, .. } = row.presence {
        assert!(
            gate_before(gate, rows, at),
            "a row's gate reads numbers kept before it, each clause a flag"
        );
    }
    match row.form {
        Form::Fixed { bytes, into, .. } => {
            assert!(
                matches!(bytes, 1 | 2 | 4 | 8),
                "a fixed integer is 1, 2, 4 or 8 bytes"
            );
            if let Some(scalar) = into {
                assert!(
                    fixed_place(scalar, bytes),
                    "a fixed integer's place is of its width"
                );
            }
        }
        Form::Bits { of, into } => {
            assert!(
                reads_before(of, rows, at),
                "a field of a fixed layout reads a word kept before it"
            );
            assert!(
                number_place(into, of.mask),
                "a field of a fixed layout's place holds every number of its range"
            );
        }
        Form::ZInt { bits, into } => {
            assert!(
                matches!(bits, 16 | 32 | 64),
                "a ZInt is held to 16, 32 or 64 bits"
            );
            if let Some(scalar) = into {
                assert!(
                    number_place(scalar, bits_most(bits as u32)),
                    "a ZInt's place holds every number of its width"
                );
            }
        }
        Form::QuicVarint { bits, into } => {
            assert!(
                matches!(bits, 8 | 16 | 32 | 64),
                "a QUIC varint is held to 8, 16, 32 or 64 bits"
            );
            if let Some(scalar) = into {
                assert!(
                    number_place(scalar, bits_most(bits as u32)),
                    "a QUIC varint's place holds every number of its width"
                );
            }
        }
        Form::Bytes { count, bound, .. }
        | Form::Text { count, bound, .. }
        | Form::Run { count, bound } => {
            assert!(
                count_valid(count, bound, rows, at),
                "a byte string's count is read before it, within its bound"
            );
        }
        Form::Nested { length, inputs, .. } => {
            if let Some(count) = length {
                assert!(
                    count_valid(count, Bound::most(u64::MAX), rows, at),
                    "a nested body's length is read before it"
                );
            }
            assert!(
                inputs_before(inputs, rows, at),
                "a nested body is handed at most ROW_INPUTS numbers kept before it"
            );
        }
        Form::List {
            entry,
            count,
            bound,
            held,
            inputs,
        } => {
            assert!(
                count_valid(count, bound, rows, at),
                "a list's count is read before it, within its bound"
            );
            assert!(
                inputs_before(inputs, rows, at),
                "a list's entry is handed at most ROW_INPUTS numbers kept before it"
            );
            assert!(
                !matches!(count, Count::Rest) || entry.least >= 1,
                "a list read to the frame's end has entries of a byte or more"
            );
            let shown = entry.layout.size() <= SHOWN_ENTRY_BYTES
                && entry.layout.align() <= SHOWN_ENTRY_ALIGN;
            assert!(
                held.capacity() >= bound.most || shown,
                "a list held below its bound has entries the walker's frame holds"
            );
            check_view_list(entry, inputs, held, shown, bound.least);
        }
        Form::Chain {
            scan,
            admit,
            kept,
            entry,
            held,
            ..
        } => {
            check_chain(scan, entry, held);
            check_kept((admit, kept), entry, held, rows, value);
        }
        Form::Variant { tag, arms } => {
            assert!(
                reads_before(tag, rows, at),
                "a variant's tag is read before it"
            );
            let mut a = 0;
            while a < arms.arms.len() {
                assert!(
                    arms.arms[a].tag & !tag.mask == 0,
                    "a variant's known arms are tags its bits hold"
                );
                a += 1;
            }
            let mut b = 0;
            while b < arms.bodies() {
                if let Some(body) = arms.body(b) {
                    assert!(
                        inputs_before(body.inputs, rows, at),
                        "an arm's body is handed at most ROW_INPUTS numbers kept before it"
                    );
                }
                b += 1;
            }
        }
    }
    if let Some(place) = row.whole_place() {
        assert!(
            row.at % place.align() == 0,
            "a field's place is at its alignment"
        );
        assert!(
            row.at <= value.size() && place.size() <= value.size() - row.at,
            "a field's place lies inside the value"
        );
    }
    let mut d = 0;
    while d < row.derive.len() {
        check_derivation(rows, at, row.derive[d]);
        d += 1;
    }
}

/// Check a list a view reads of `entry`'s type held as `held` says, each entry
/// handed `inputs`, `shown` where an entry fits the walker's frame, a list of
/// `least` entries or more; nothing for a list of another storage. A list that
/// holds its first entry apart ([`Held::Headed`]) holds it as the entry's
/// table states it, and is one entry or more.
const fn check_view_list(entry: &CodecTable, inputs: &[Bits], held: Held, shown: bool, least: u64) {
    match held {
        Held::Span { args } => check_span(entry, inputs, args, shown),
        Held::Headed { args, first } => {
            check_span(entry, inputs, args, shown);
            assert!(
                first.size() == entry.layout.size() && first.align() == entry.layout.align(),
                "a list a view reads holds its first entry as the entry's table states it"
            );
            assert!(
                least >= 1,
                "a list a view reads holds its first entry apart where it is one entry or more"
            );
        }
        Held::Frame | Held::Inline { .. } => {}
        #[cfg(feature = "alloc")]
        Held::Heap { .. } => {}
    }
}

/// Check a list a view reads ([`Held::Span`]) of `entry`'s type, each entry
/// handed `inputs`, its walk starting with `args` values; `shown` where an
/// entry fits the walker's frame. Its count is a `u32` whatever its bound,
/// and the walker refuses a list past it as one past its bound.
const fn check_span(entry: &CodecTable, inputs: &[Bits], args: u8, shown: bool) {
    assert!(
        shown,
        "a list a view reads has entries the walker's frame holds"
    );
    assert!(
        entry.decodable,
        "a list a view reads has entries a frame is read into"
    );
    assert!(
        args as usize == inputs.len(),
        "a list a view reads starts its walk with one value for each number its entries are handed"
    );
    let mut i = 0;
    while i < inputs.len() {
        assert!(
            inputs[i].mask <= u8::MAX as u64,
            "a list a view reads hands its entries numbers of a byte"
        );
        i += 1;
    }
}

/// Check a chain of `entry`'s table read by the rule `scan`, kept as `held`
/// says: the rule's carrier is a number every entry holds, a row of the entry's
/// table always present whose place is a scalar, and its entries are read into
/// the walker's frame where the list holds fewer than the chain's depth, or
/// where a view reads the list.
const fn check_chain(scan: &ChainScanTable, entry: &CodecTable, held: Held) {
    let carrier = scan.carrier() as usize;
    assert!(
        carrier < entry.rows.len()
            && matches!(entry.rows[carrier].presence, Presence::Always)
            && matches!(
                entry.rows[carrier].form,
                Form::Fixed { into: Some(_), .. }
                    | Form::ZInt { into: Some(_), .. }
                    | Form::QuicVarint { into: Some(_), .. }
            ),
        "a chain's carrier is a number every entry holds"
    );
    let shown =
        entry.layout.size() <= SHOWN_ENTRY_BYTES && entry.layout.align() <= SHOWN_ENTRY_ALIGN;
    let most = match scan.chain().depth {
        Some(depth) => depth as u64,
        None => u64::MAX,
    };
    assert!(
        held.capacity() >= most || shown,
        "a chain held below its depth has entries the walker's frame holds"
    );
    assert!(
        matches!(scan.chain().end, ChainEnd::Flag) || entry.least >= 1,
        "a chain read to the frame's end has entries of a byte or more"
    );
    let least = match scan.chain().end {
        ChainEnd::Flag => 1,
        ChainEnd::Frame => 0,
    };
    check_view_list(entry, &[], held, shown, least);
}

/// Check the places `kept` a view keeps the entries of a chain's known
/// identities in (docs/adr/0180, D6), the chain admitting by `admit`: a chain
/// keeps entries only where it states its admission and a view reads it, by a
/// table of a slot for each identity its document states, each slot one of the
/// places and of one identity, of an entry that owns nothing, so a kept entry
/// is a copy of its bytes; and each place is a `Maybe` of the entry
/// inside the value, at the entry's alignment, past its flag, and overlaps no
/// field a row writes.
const fn check_kept(
    (admit, kept): (Option<&ChainAdmit>, Option<&KeptPlaces>),
    entry: &CodecTable,
    held: Held,
    rows: &[CodecRow],
    value: Layout,
) {
    let Some(kept) = kept else {
        return;
    };
    let Some(admit) = admit else {
        panic!("a chain keeps the entry of an identity only where it states its admission");
    };
    let slot_of = kept.slot_of;
    let kept = kept.places;
    assert!(
        slot_of.len() == admit.stated(),
        "a chain keeps its entries by the rank of each identity it states"
    );
    let mut rank = 0;
    while rank < slot_of.len() {
        let slot = slot_of[rank];
        assert!(
            slot == NO_PLACE || (slot as usize) < kept.len(),
            "a chain keeps an identity in one of its view's fields"
        );
        let mut before = 0;
        while before < rank {
            assert!(
                slot == NO_PLACE || slot_of[before] != slot,
                "a chain keeps the entries of one identity in each field"
            );
            before += 1;
        }
        rank += 1;
    }
    assert!(
        matches!(held, Held::Span { .. } | Held::Headed { .. }),
        "a chain keeps an entry only where a view reads it"
    );
    assert!(!entry.owns, "a kept entry owns nothing");
    let align = entry.layout.align();
    let mut k = 0;
    while k < kept.len() {
        let at = kept[k].at;
        let value_at = kept[k].value_at;
        assert!(
            value_at >= 1 && value_at % align == 0 && at % align == 0,
            "a kept entry is a Maybe of the entry, at its alignment past its flag"
        );
        let size = value_at + entry.layout.size();
        assert!(
            at <= value.size() && size <= value.size() - at,
            "a kept entry lies inside the value"
        );
        let mut r = 0;
        while r < rows.len() {
            if let Some(place) = rows[r].whole_place() {
                assert!(
                    place.size() == 0 || rows[r].at + place.size() <= at || at + size <= rows[r].at,
                    "a kept entry overlaps no field"
                );
            }
            r += 1;
        }
        k += 1;
    }
}

/// Check a derivation of the row at `at`.
const fn check_derivation(rows: &[CodecRow], at: usize, derivation: Derivation) {
    assert!(
        derivation.width >= 1 && derivation.shift as u32 + derivation.width as u32 <= 64,
        "a derived number is written into a range of 1 to 64 bits of a number"
    );
    let from = match derivation.from {
        DerivedFrom::Present(row)
        | DerivedFrom::Absent(row)
        | DerivedFrom::Count(row)
        | DerivedFrom::Length(row)
        | DerivedFrom::Value(row)
        | DerivedFrom::Tag(row) => row as usize,
    };
    assert!(
        from < rows.len(),
        "a derived number is computed from a row of the table"
    );
    let source = &rows[from];
    match derivation.from {
        DerivedFrom::Present(_) | DerivedFrom::Absent(_) => assert!(
            matches!(source.presence, Presence::Gated { .. }) && source.form.place().is_some(),
            "a presence is derived from a gated field the value holds"
        ),
        DerivedFrom::Count(_) => assert!(
            matches!(
                source.form,
                Form::Bytes {
                    count: Count::Kept { .. },
                    ..
                } | Form::Text {
                    count: Count::Kept { .. },
                    ..
                } | Form::Run {
                    count: Count::Kept { .. },
                    ..
                } | Form::List {
                    count: Count::Kept { .. },
                    ..
                }
            ),
            "a count is derived from a byte string, a text or a list counted by a kept number"
        ),
        DerivedFrom::Length(_) => match source.form {
            Form::Nested {
                length: Some(Count::Kept { .. }),
                inputs,
                ..
            } => assert!(
                inputs_before(inputs, rows, at),
                "a length is derived from a body handed numbers kept before the row that writes it"
            ),
            _ => panic!("a length is derived from a nested body whose length is a kept number"),
        },
        DerivedFrom::Value(_) => assert!(
            matches!(
                source.form,
                Form::Bits { .. }
                    | Form::Fixed { into: Some(_), .. }
                    | Form::ZInt { into: Some(_), .. }
                    | Form::QuicVarint { into: Some(_), .. }
            ),
            "a value is derived from a field that holds a number"
        ),
        DerivedFrom::Tag(_) => match source.form {
            Form::Variant { tag, .. } => assert!(
                derivation.shift == tag.shift
                    && (derivation.width >= 64 || tag.mask >> derivation.width == 0),
                "a tag is derived into the bits its variant's tag reads"
            ),
            _ => panic!("a tag is derived from a variant"),
        },
    }
}

/// Check that no two places of `rows` overlap.
const fn check_disjoint(rows: &[CodecRow]) {
    let mut a = 0;
    while a < rows.len() {
        if let Some(first) = rows[a].whole_place() {
            let mut b = a + 1;
            while b < rows.len() {
                if let Some(second) = rows[b].whole_place() {
                    let apart = first.size() == 0
                        || second.size() == 0
                        || rows[a].at + first.size() <= rows[b].at
                        || rows[b].at + second.size() <= rows[a].at;
                    assert!(apart, "no two fields of a value overlap");
                }
                b += 1;
            }
        }
        a += 1;
    }
}
