// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The one decoder and the one encoder over tables and `#[repr(C)]` types
//! written by hand (docs/adr/0180, D8): each row form read into its place and
//! written back to the bytes it was read from, each refusal held to the kind
//! the record names and to the value a total read answers, a list's entry
//! refused mid-read dropped in its slot, and a refused encode leaving its sink
//! untouched. Nothing here calls outside Rust, so the module runs under Miri:
//! `cargo miri test -p sce-forge-runtime --lib table::`, and with
//! `--features alloc` for the heap storage.

use core::mem::{align_of, offset_of, size_of};

use super::*;
use crate::__private::Sealed;
use crate::codec::{CodecError, SceSink, SliceSink};
use crate::reader::SceReader;
use crate::records::{ChainHook, ChainSite, EntryRefused};
use sce_portable_bytes::{BoundedList, Inline, SceBytes, SceString};

/// The digest the test tables' keys carry.
const DOCUMENT: u64 = 0x5ce0_0180;

/// The key of the owned type of `codec`.
const fn owned(codec: &'static str) -> TableKey {
    TableKey {
        document: DOCUMENT,
        codec,
        form: TableForm::Owned { profile: "inline" },
    }
}

/// A type and its table, as generated code states them.
macro_rules! laid_out {
    ($t:ty, $table:expr) => {
        impl Sealed for $t {}
        // SAFETY: the table is written from the type's own offsets, size and
        // alignment, each row's place of the type its form writes, every field
        // a row.
        unsafe impl TableType for $t {
            const TABLE: &'static CodecTable = &$table;
        }
        // SAFETY: the type lends nothing.
        unsafe impl<'f> TableLayout<'f> for $t {}
    };
}

/// A number of `bytes` bytes in `order` held by a place of the scalar `into`.
const fn fixed(bytes: u8, order: Order, into: Scalar) -> Form {
    Form::Fixed {
        bytes,
        order,
        signed: false,
        into: Some(into),
    }
}

/// A number of `bytes` bytes the value does not hold: a count, a flags
/// carrier.
const fn carried(bytes: u8) -> Form {
    Form::Fixed {
        bytes,
        order: Order::Big,
        signed: false,
        into: None,
    }
}

/// The count the number kept at `slot` says.
const fn kept(slot: u8) -> Count {
    Count::Kept {
        of: Bits::whole(Source::Row(slot)),
        plus: 0,
    }
}

/// `value` written into a window of `room`, and the bytes it took.
fn encoded<T: TableType>(value: &T, room: &mut [u8]) -> Result<usize, CodecError> {
    let mut sink = SliceSink::new(room);
    write(value, &mut sink)?;
    Ok(sink.position())
}

/// The refusal `value`'s encode makes, held to have written nothing.
fn refused<T: TableType>(value: &T) -> CodecError {
    let mut room = [0xEE_u8; 32];
    let refusal = encoded(value, &mut room).expect_err("the encode refuses the value");
    assert!(
        room.iter().all(|byte| *byte == 0xEE),
        "a refused value leaves the sink untouched"
    );
    assert_eq!(
        measure(value),
        Err(refusal),
        "the count refuses as the write does"
    );
    refusal
}

/// `value` written back, held to be `frame`, and counted as its length.
fn round_trips<T: TableType>(value: &T, frame: &[u8]) {
    let mut room = [0u8; 64];
    let written = encoded(value, &mut room).expect("the value is written");
    assert_eq!(
        room.get(..written),
        Some(frame),
        "the value is written as it was read"
    );
    assert_eq!(
        measure(value),
        Ok(frame.len()),
        "the count is the bytes written"
    );
}

// ── fixed integers ──────────────────────────────────────────────────────────

#[repr(C)]
#[derive(Debug, PartialEq)]
struct Fixed {
    a: u8,
    b: u16,
    c: u32,
    d: u64,
    e: i16,
    f: bool,
    g: u32,
}

const FIXED_ROWS: [CodecRow; 7] = [
    CodecRow::new(offset_of!(Fixed, a), fixed(1, Order::Big, u8::SCALAR)),
    CodecRow::new(offset_of!(Fixed, b), fixed(2, Order::Big, u16::SCALAR)),
    CodecRow::new(offset_of!(Fixed, c), fixed(4, Order::Little, u32::SCALAR)),
    CodecRow::new(offset_of!(Fixed, d), fixed(8, Order::Big, u64::SCALAR)),
    CodecRow::new(
        offset_of!(Fixed, e),
        Form::Fixed {
            bytes: 2,
            order: Order::Little,
            signed: true,
            into: Some(i16::SCALAR),
        },
    ),
    CodecRow::new(offset_of!(Fixed, f), fixed(1, Order::Big, bool::SCALAR)),
    CodecRow::new(offset_of!(Fixed, g), fixed(4, Order::Native, u32::SCALAR)),
];
const FIXED: CodecTable = CodecTable::new(
    owned("Fixed"),
    size_of::<Fixed>(),
    align_of::<Fixed>(),
    &FIXED_ROWS,
);
laid_out!(Fixed, FIXED);

/// A frame of every fixed form: big, little, signed little, a `bool` and the
/// target's own order.
fn fixed_frame() -> [u8; 22] {
    let native = 0x0102_0304_u32.to_ne_bytes();
    [
        0x7f, 0x12, 0x34, 0x78, 0x56, 0x34, 0x12, 1, 2, 3, 4, 5, 6, 7, 8, 0xfe, 0xff, 0x01,
        native[0], native[1], native[2], native[3],
    ]
}

#[test]
fn fixed_integers_are_read_in_each_order_and_written_back() {
    let frame = fixed_frame();
    let mut reader = SceReader::new(&frame);
    let value: Fixed = read(&mut reader);
    assert_eq!(reader.verdict(), Ok(()));
    assert_eq!(reader.remaining(), 0);
    assert_eq!(
        value,
        Fixed {
            a: 0x7f,
            b: 0x1234,
            c: 0x1234_5678,
            d: 0x0102_0304_0506_0708,
            e: -2,
            f: true,
            g: 0x0102_0304,
        }
    );
    round_trips(&value, &frame);
}

// A frame cut inside a field is refused as short, and every field from there
// holds the zero a total read answers.
#[test]
fn a_fixed_field_cut_short_is_refused_and_the_rest_read_as_zero() {
    let frame = fixed_frame();
    let mut reader = SceReader::new(frame.get(..10).expect("ten bytes"));
    let value: Fixed = read(&mut reader);
    assert_eq!(reader.verdict(), Err(CodecError::NeedMoreBytes));
    assert_eq!(
        value,
        Fixed {
            a: 0x7f,
            b: 0x1234,
            c: 0x1234_5678,
            d: 0,
            e: 0,
            f: false,
            g: 0,
        }
    );
}

// ── a declared enum ─────────────────────────────────────────────────────────

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq)]
enum Mode {
    Idle = 0,
    Run = 3,
}

#[repr(C)]
#[derive(Debug, PartialEq)]
struct Moded {
    mode: Mode,
    level: u8,
}

const MODED_ROWS: [CodecRow; 2] = [
    CodecRow::new(
        offset_of!(Moded, mode),
        fixed(
            1,
            Order::Big,
            Scalar::Enum {
                bytes: 1,
                values: &[0, 3],
                total: 0,
            },
        ),
    ),
    CodecRow::new(offset_of!(Moded, level), fixed(1, Order::Big, u8::SCALAR)),
];
const MODED: CodecTable = CodecTable::new(
    owned("Moded"),
    size_of::<Moded>(),
    align_of::<Moded>(),
    &MODED_ROWS,
);
laid_out!(Moded, MODED);

// An enum's carrier is written only where the declared set holds it; a value
// outside it is refused and the enum holds its total value.
#[test]
fn an_enum_outside_its_declared_set_is_refused_and_holds_its_total_value() {
    let mut reader = SceReader::new(&[3, 9]);
    let value: Moded = read(&mut reader);
    assert_eq!(reader.verdict(), Ok(()));
    assert_eq!(
        value,
        Moded {
            mode: Mode::Run,
            level: 9,
        }
    );
    round_trips(&value, &[3, 9]);

    let mut reader = SceReader::new(&[2, 9]);
    let value: Moded = read(&mut reader);
    assert_eq!(reader.verdict(), Err(CodecError::UndeclaredEnumValue));
    assert_eq!(
        value,
        Moded {
            mode: Mode::Idle,
            level: 0,
        }
    );
}

// ── ZInts ───────────────────────────────────────────────────────────────────

#[repr(C)]
#[derive(Debug, PartialEq)]
struct Zints {
    a: u16,
    b: u32,
    c: u64,
}

const ZINTS_ROWS: [CodecRow; 3] = [
    CodecRow::new(
        offset_of!(Zints, a),
        Form::ZInt {
            bits: 16,
            into: Some(u16::SCALAR),
        },
    ),
    CodecRow::new(
        offset_of!(Zints, b),
        Form::ZInt {
            bits: 32,
            into: Some(u32::SCALAR),
        },
    ),
    CodecRow::new(
        offset_of!(Zints, c),
        Form::ZInt {
            bits: 64,
            into: Some(u64::SCALAR),
        },
    ),
];
const ZINTS: CodecTable = CodecTable::new(
    owned("Zints"),
    size_of::<Zints>(),
    align_of::<Zints>(),
    &ZINTS_ROWS,
);
laid_out!(Zints, ZINTS);

// A ZInt of each width is read and written in its shortest form.
#[test]
fn a_zint_of_each_width_is_read_and_written_shortest() {
    let frame = [0xAC, 0x02, 0x7F, 0x80, 0x80, 0x80, 0x80, 0x80, 0x01];
    let mut reader = SceReader::new(&frame);
    let value: Zints = read(&mut reader);
    assert_eq!(reader.verdict(), Ok(()));
    assert_eq!(
        value,
        Zints {
            a: 300,
            b: 127,
            c: 1 << 35,
        }
    );
    round_trips(&value, &frame);
}

// A ZInt past the width it is held to is refused, and the rest reads as zero.
#[test]
fn a_zint_past_its_width_is_refused() {
    // 70 000, three bytes, past a u16.
    let mut reader = SceReader::new(&[0xF0, 0xA2, 0x04, 0x01, 0x01]);
    let value: Zints = read(&mut reader);
    assert_eq!(reader.verdict(), Err(CodecError::VleWidthOverflow));
    assert_eq!(value, Zints { a: 0, b: 0, c: 0 });
}

// ── byte strings and texts ──────────────────────────────────────────────────

#[repr(C)]
#[derive(Debug, PartialEq)]
struct Named {
    data: SceBytes<8, Inline>,
    name: SceString<6, Inline>,
}

const DATA_COUNT: [Derivation; 1] = [Derivation {
    shift: 0,
    width: 8,
    from: DerivedFrom::Count(1),
}];
const NAMED_ROWS: [CodecRow; 3] = [
    CodecRow::new(0, carried(1))
        .keeping(0)
        .deriving(&DATA_COUNT),
    CodecRow::new(
        offset_of!(Named, data),
        Form::Bytes {
            count: kept(0),
            bound: Bound::most(8),
            held: <SceBytes<8, Inline> as StatedString>::HELD,
        },
    ),
    CodecRow::new(
        offset_of!(Named, name),
        Form::Text {
            count: Count::Prefix { bits: 16 },
            bound: Bound::new(1, 6),
            held: <SceString<6, Inline> as StatedString>::HELD,
        },
    ),
];
const NAMED: CodecTable = CodecTable::new(
    owned("Named"),
    size_of::<Named>(),
    align_of::<Named>(),
    &NAMED_ROWS,
);
laid_out!(Named, NAMED);

/// A byte string counted by an earlier field and a text counted by a prefix.
const NAMED_FRAME: [u8; 7] = [3, 0xAA, 0xBB, 0xCC, 2, b'h', b'i'];

#[test]
fn bytes_and_a_text_are_read_by_their_counts_and_written_back() {
    let mut reader = SceReader::new(&NAMED_FRAME);
    let value: Named = read(&mut reader);
    assert_eq!(reader.verdict(), Ok(()));
    assert_eq!(
        value,
        Named {
            data: SceBytes::from_slice(&[0xAA, 0xBB, 0xCC]).expect("three fit eight"),
            name: SceString::from_text("hi").expect("two fit six"),
        }
    );
    round_trips(&value, &NAMED_FRAME);
}

// A count past its bound, a text below its fewest and bytes that are not
// UTF-8 are refused, and the fields hold what a total read answers.
#[test]
fn a_count_outside_its_bound_and_a_text_not_utf8_are_refused() {
    let mut reader = SceReader::new(&[9, 1, 2]);
    let value: Named = read(&mut reader);
    assert_eq!(reader.verdict(), Err(CodecError::LengthOutOfRange));
    assert_eq!(
        value,
        Named {
            data: SceBytes::new(),
            name: SceString::new(),
        }
    );

    let mut reader = SceReader::new(&[0, 0]);
    let _: Named = read(&mut reader);
    assert_eq!(reader.verdict(), Err(CodecError::LengthOutOfRange));

    let mut reader = SceReader::new(&[1, 0xAA, 1, 0xFF]);
    let value: Named = read(&mut reader);
    assert_eq!(reader.verdict(), Err(CodecError::InvalidUtf8));
    assert_eq!(value.name, SceString::<6, Inline>::new());

    let empty = Named {
        data: SceBytes::from_slice(&[1]).expect("one fits eight"),
        name: SceString::new(),
    };
    assert_eq!(refused(&empty), CodecError::LengthOutOfRange);
}

#[repr(C)]
#[derive(Debug, PartialEq)]
struct Small {
    data: SceBytes<2, Inline>,
    tail: u8,
}

const SMALL_ROWS: [CodecRow; 3] = [
    CodecRow::new(0, carried(1)).keeping(0),
    CodecRow::new(
        offset_of!(Small, data),
        Form::Bytes {
            count: kept(0),
            bound: Bound::most(8),
            held: <SceBytes<2, Inline> as StatedString>::HELD,
        },
    ),
    CodecRow::new(offset_of!(Small, tail), fixed(1, Order::Big, u8::SCALAR)),
];
const SMALL: CodecTable = CodecTable::new(
    owned("Small"),
    size_of::<Small>(),
    align_of::<Small>(),
    &SMALL_ROWS,
);
laid_out!(Small, SMALL);

// Bytes inside their bound and past what the storage holds are read past and
// not held, the capacity noted, and the read goes on (docs/adr/0077 §7).
#[test]
fn bytes_past_the_storage_are_read_past_and_the_capacity_noted() {
    let mut reader = SceReader::new(&[3, 1, 2, 3, 9]);
    let value: Small = read(&mut reader);
    assert_eq!(reader.verdict(), Err(CodecError::CapacityExceeded));
    assert_eq!(reader.remaining(), 0);
    assert_eq!(
        value,
        Small {
            data: SceBytes::new(),
            tail: 9,
        }
    );
}

#[repr(C)]
#[derive(Debug, PartialEq)]
struct NamedView<'f> {
    data: FrameBytes<'f>,
    name: FrameText<'f>,
}

const NAMED_VIEW_ROWS: [CodecRow; 3] = [
    CodecRow::new(0, carried(1))
        .keeping(0)
        .deriving(&DATA_COUNT),
    CodecRow::new(
        offset_of!(NamedView<'static>, data),
        Form::Bytes {
            count: kept(0),
            bound: Bound::most(8),
            held: <FrameBytes<'static> as StatedString>::HELD,
        },
    ),
    CodecRow::new(
        offset_of!(NamedView<'static>, name),
        Form::Text {
            count: Count::Prefix { bits: 16 },
            bound: Bound::new(1, 6),
            held: <FrameText<'static> as StatedString>::HELD,
        },
    ),
];
const NAMED_VIEW: CodecTable = CodecTable::new(
    TableKey {
        document: DOCUMENT,
        codec: "Named",
        form: TableForm::View,
    },
    size_of::<NamedView<'static>>(),
    align_of::<NamedView<'static>>(),
    &NAMED_VIEW_ROWS,
);
impl Sealed for NamedView<'_> {}
// SAFETY: as `laid_out!`'s.
unsafe impl TableType for NamedView<'_> {
    const TABLE: &'static CodecTable = &NAMED_VIEW;
}
// SAFETY: the view's runs borrow the frame of `'f`.
unsafe impl<'f> TableLayout<'f> for NamedView<'f> {}

// A view's bytes and text are the frame's, lent, and are written back.
#[test]
fn a_view_lends_its_bytes_and_text_from_the_frame() {
    let frame = NAMED_FRAME;
    let mut reader = SceReader::new(&frame);
    let view: NamedView<'_> = read(&mut reader);
    assert_eq!(reader.verdict(), Ok(()));
    let data = frame.get(1..4).expect("three bytes");
    assert_eq!(
        view,
        NamedView {
            data: FrameBytes::new(data),
            name: FrameText::new("hi"),
        }
    );
    assert!(core::ptr::eq(view.data.as_slice().as_ptr(), data.as_ptr()));
    round_trips(&view, &NAMED_FRAME);
}

// ── nested codecs ───────────────────────────────────────────────────────────

#[repr(C)]
#[derive(Debug, PartialEq)]
struct Inner {
    x: u16,
    z: Maybe<u8>,
}

const INNER_ROWS: [CodecRow; 2] = [
    CodecRow::new(offset_of!(Inner, x), fixed(2, Order::Big, u16::SCALAR)),
    CodecRow::new(offset_of!(Inner, z), fixed(1, Order::Big, u8::SCALAR)).gated(
        Gate::Set(Bits::range(Source::Input(0), 0, 1)),
        Maybe::<u8>::VALUE_OFFSET,
    ),
];
const INNER: CodecTable = CodecTable::new(
    owned("Inner"),
    size_of::<Inner>(),
    align_of::<Inner>(),
    &INNER_ROWS,
);
laid_out!(Inner, INNER);

#[repr(C)]
#[derive(Debug, PartialEq)]
struct Outer {
    head: u8,
    inner: Inner,
    tail: u16,
}

const HEAD_TOP: [Bits; 1] = [Bits::range(Source::Row(0), 7, 1)];
const OUTER_ROWS: [CodecRow; 3] = [
    CodecRow::new(offset_of!(Outer, head), fixed(1, Order::Big, u8::SCALAR)).keeping(0),
    CodecRow::new(
        offset_of!(Outer, inner),
        Form::Nested {
            table: &INNER,
            length: None,
            inputs: &HEAD_TOP,
        },
    ),
    CodecRow::new(
        offset_of!(Outer, tail),
        fixed(2, Order::Little, u16::SCALAR),
    ),
];
const OUTER: CodecTable = CodecTable::new(
    owned("Outer"),
    size_of::<Outer>(),
    align_of::<Outer>(),
    &OUTER_ROWS,
);
laid_out!(Outer, OUTER);

// A nested codec is read by its own table into its place, handed the inputs
// its row names; its gated field follows them.
#[test]
fn a_nested_codec_is_read_by_its_table_handed_its_inputs() {
    let frame = [0x80, 0x12, 0x34, 0x56, 0x02, 0x01];
    let mut reader = SceReader::new(&frame);
    let value: Outer = read(&mut reader);
    assert_eq!(reader.verdict(), Ok(()));
    assert_eq!(
        value,
        Outer {
            head: 0x80,
            inner: Inner {
                x: 0x1234,
                z: Maybe::some(0x56),
            },
            tail: 0x0102,
        }
    );
    round_trips(&value, &frame);

    let frame = [0x01, 0x12, 0x34, 0x02, 0x01];
    let mut reader = SceReader::new(&frame);
    let value: Outer = read(&mut reader);
    assert_eq!(reader.verdict(), Ok(()));
    assert_eq!(value.inner.z, Maybe::none());
    assert_eq!(value.tail, 0x0102);
    round_trips(&value, &frame);

    // The value holds the field its input says is absent.
    let wrong = Outer {
        head: 0x01,
        inner: Inner {
            x: 0,
            z: Maybe::some(5),
        },
        tail: 0,
    };
    assert_eq!(refused(&wrong), CodecError::PresentIfMismatch);
}

#[repr(C)]
#[derive(Debug, PartialEq)]
struct Wrapped {
    inner: Inner,
    after: u8,
}

const WRAPPED_ROWS: [CodecRow; 2] = [
    CodecRow::new(
        offset_of!(Wrapped, inner),
        Form::Nested {
            table: &INNER,
            length: Some(Count::Prefix { bits: 16 }),
            inputs: &[],
        },
    ),
    CodecRow::new(offset_of!(Wrapped, after), fixed(1, Order::Big, u8::SCALAR)),
];
const WRAPPED: CodecTable = CodecTable::new(
    owned("Wrapped"),
    size_of::<Wrapped>(),
    align_of::<Wrapped>(),
    &WRAPPED_ROWS,
);
laid_out!(Wrapped, WRAPPED);

#[repr(C)]
#[derive(Debug, PartialEq)]
struct Lengthed {
    inner: Inner,
}

const INNER_LENGTH: [Derivation; 1] = [Derivation {
    shift: 0,
    width: 8,
    from: DerivedFrom::Length(1),
}];
const LENGTHED_ROWS: [CodecRow; 2] = [
    CodecRow::new(0, carried(1))
        .keeping(0)
        .deriving(&INNER_LENGTH),
    CodecRow::new(
        offset_of!(Lengthed, inner),
        Form::Nested {
            table: &INNER,
            length: Some(kept(0)),
            inputs: &[],
        },
    ),
];
const LENGTHED: CodecTable = CodecTable::new(
    owned("Lengthed"),
    size_of::<Lengthed>(),
    align_of::<Lengthed>(),
    &LENGTHED_ROWS,
);
laid_out!(Lengthed, LENGTHED);

// A body read within its length skips what it does not read; its length is
// written as the bytes the body writes, by a prefix or by an earlier field the
// encode derives it into; a length past the frame is refused.
#[test]
fn a_nested_body_is_read_within_its_length_and_its_length_derived() {
    let mut reader = SceReader::new(&[3, 0x12, 0x34, 0xEE, 0x07]);
    let value: Wrapped = read(&mut reader);
    assert_eq!(reader.verdict(), Ok(()));
    assert_eq!(
        value,
        Wrapped {
            inner: Inner {
                x: 0x1234,
                z: Maybe::none(),
            },
            after: 7,
        }
    );
    round_trips(&value, &[2, 0x12, 0x34, 0x07]);

    let mut reader = SceReader::new(&[9, 0x12]);
    let value: Wrapped = read(&mut reader);
    assert_eq!(reader.verdict(), Err(CodecError::NeedMoreBytes));
    assert_eq!(value.inner.x, 0);

    let frame = [2, 0x12, 0x34];
    let mut reader = SceReader::new(&frame);
    let value: Lengthed = read(&mut reader);
    assert_eq!(reader.verdict(), Ok(()));
    assert_eq!(
        value,
        Lengthed {
            inner: Inner {
                x: 0x1234,
                z: Maybe::none(),
            },
        }
    );
    round_trips(&value, &frame);
}

// ── lists ───────────────────────────────────────────────────────────────────

#[repr(C)]
#[derive(Debug, Clone, PartialEq)]
struct Pair {
    k: u8,
    v: u16,
}

const PAIR_ROWS: [CodecRow; 2] = [
    CodecRow::new(offset_of!(Pair, k), fixed(1, Order::Big, u8::SCALAR)),
    CodecRow::new(offset_of!(Pair, v), fixed(2, Order::Big, u16::SCALAR)),
];
const PAIR: CodecTable = CodecTable::new(
    owned("Pair"),
    size_of::<Pair>(),
    align_of::<Pair>(),
    &PAIR_ROWS,
);
laid_out!(Pair, PAIR);

#[repr(C)]
#[derive(Debug, PartialEq)]
struct Batch {
    items: BoundedList<Pair, 4, Inline>,
}

const ITEM_COUNT: [Derivation; 1] = [Derivation {
    shift: 0,
    width: 8,
    from: DerivedFrom::Count(1),
}];
const BATCH_ROWS: [CodecRow; 2] = [
    CodecRow::new(0, carried(1))
        .keeping(0)
        .deriving(&ITEM_COUNT),
    CodecRow::new(
        offset_of!(Batch, items),
        Form::List {
            entry: &PAIR,
            count: kept(0),
            bound: Bound::new(1, 3),
            held: <BoundedList<Pair, 4, Inline> as StatedContainer>::HELD,
            inputs: &[],
        },
    ),
];
const BATCH: CodecTable = CodecTable::new(
    owned("Batch"),
    size_of::<Batch>(),
    align_of::<Batch>(),
    &BATCH_ROWS,
);
laid_out!(Batch, BATCH);

/// The list of `pairs`.
fn batch(pairs: &[Pair]) -> Batch {
    Batch {
        items: BoundedList::from_slice(pairs).expect("at most four"),
    }
}

/// A list of two pairs counted by an earlier field.
const BATCH_FRAME: [u8; 7] = [2, 1, 0x00, 0x10, 2, 0x00, 0x20];

#[test]
fn a_list_is_read_by_its_count_into_its_storage_and_written_back() {
    let mut reader = SceReader::new(&BATCH_FRAME);
    let value: Batch = read(&mut reader);
    assert_eq!(reader.verdict(), Ok(()));
    assert_eq!(
        value,
        batch(&[Pair { k: 1, v: 0x10 }, Pair { k: 2, v: 0x20 }])
    );
    round_trips(&value, &BATCH_FRAME);
}

// A count past the bound and one below it are refused; an entry refused
// mid-read is dropped in its slot and not counted, the entries before it
// kept.
#[test]
fn a_list_outside_its_bound_or_cut_mid_entry_is_refused() {
    let mut reader = SceReader::new(&[4, 1, 0, 1, 2, 0, 2, 3, 0, 3, 4, 0, 4]);
    let value: Batch = read(&mut reader);
    assert_eq!(reader.verdict(), Err(CodecError::TooManyElements));
    assert_eq!(value, batch(&[]));

    let mut reader = SceReader::new(&[0]);
    let value: Batch = read(&mut reader);
    assert_eq!(reader.verdict(), Err(CodecError::NeedMoreBytes));
    assert_eq!(value, batch(&[]));

    let cut = BATCH_FRAME.get(..6).expect("six bytes");
    let mut reader = SceReader::new(cut);
    let value: Batch = read(&mut reader);
    assert_eq!(reader.verdict(), Err(CodecError::NeedMoreBytes));
    assert_eq!(value, batch(&[Pair { k: 1, v: 0x10 }]));
}

// The encode refuses a list its bound does not admit, before any byte.
#[test]
fn a_list_outside_its_bound_is_not_written() {
    let four = [
        Pair { k: 1, v: 1 },
        Pair { k: 2, v: 2 },
        Pair { k: 3, v: 3 },
        Pair { k: 4, v: 4 },
    ];
    assert_eq!(refused(&batch(&four)), CodecError::TooManyElements);
    assert_eq!(refused(&batch(&[])), CodecError::LengthOutOfRange);
}

#[repr(C)]
#[derive(Debug, PartialEq)]
struct Short {
    items: BoundedList<Pair, 2, Inline>,
}

const SHORT_ROWS: [CodecRow; 2] = [
    CodecRow::new(0, carried(1))
        .keeping(0)
        .deriving(&ITEM_COUNT),
    CodecRow::new(
        offset_of!(Short, items),
        Form::List {
            entry: &PAIR,
            count: kept(0),
            bound: Bound::new(1, 3),
            held: <BoundedList<Pair, 2, Inline> as StatedContainer>::HELD,
            inputs: &[],
        },
    ),
];
const SHORT: CodecTable = CodecTable::new(
    owned("Short"),
    size_of::<Short>(),
    align_of::<Short>(),
    &SHORT_ROWS,
);
laid_out!(Short, SHORT);

// An entry past what the storage holds is read in the walker's frame and
// dropped, the capacity noted and the frame read to its end.
#[test]
fn an_entry_past_the_storage_is_read_past_and_the_capacity_noted() {
    let mut reader = SceReader::new(&[3, 1, 0, 1, 2, 0, 2, 3, 0, 3]);
    let value: Short = read(&mut reader);
    assert_eq!(reader.verdict(), Err(CodecError::CapacityExceeded));
    assert_eq!(reader.remaining(), 0);
    assert_eq!(
        value,
        Short {
            items: BoundedList::from_slice(&[Pair { k: 1, v: 1 }, Pair { k: 2, v: 2 }])
                .expect("two fit two"),
        }
    );
}

#[repr(C)]
#[derive(Debug, Clone, PartialEq)]
struct Octet {
    b: u8,
}

const OCTET_ROWS: [CodecRow; 1] = [CodecRow::new(
    offset_of!(Octet, b),
    fixed(1, Order::Big, u8::SCALAR),
)];
const OCTET: CodecTable = CodecTable::new(
    owned("Octet"),
    size_of::<Octet>(),
    align_of::<Octet>(),
    &OCTET_ROWS,
);
laid_out!(Octet, OCTET);

#[repr(C)]
#[derive(Debug, PartialEq)]
struct Runs {
    first: BoundedList<Octet, 4, Inline>,
    rest: BoundedList<Octet, 8, Inline>,
}

const RUNS_ROWS: [CodecRow; 2] = [
    CodecRow::new(
        offset_of!(Runs, first),
        Form::List {
            entry: &OCTET,
            count: Count::Prefix { bits: 16 },
            bound: Bound::most(4),
            held: <BoundedList<Octet, 4, Inline> as StatedContainer>::HELD,
            inputs: &[],
        },
    ),
    CodecRow::new(
        offset_of!(Runs, rest),
        Form::List {
            entry: &OCTET,
            count: Count::Rest,
            bound: Bound::most(8),
            held: <BoundedList<Octet, 8, Inline> as StatedContainer>::HELD,
            inputs: &[],
        },
    ),
];
const RUNS: CodecTable = CodecTable::new(
    owned("Runs"),
    size_of::<Runs>(),
    align_of::<Runs>(),
    &RUNS_ROWS,
);
laid_out!(Runs, RUNS);

/// The octets of `bytes`.
fn octets<const N: usize>(bytes: &[u8]) -> BoundedList<Octet, N, Inline> {
    BoundedList::try_from_iter(bytes.iter().map(|b| Octet { b: *b })).expect("within the bound")
}

// A list counted by a ZInt prefix and one read to the frame's end; past its
// bound, the second is refused.
#[test]
fn a_list_is_counted_by_a_prefix_or_read_to_the_frames_end() {
    let frame = [2, 7, 8, 9, 10, 11];
    let mut reader = SceReader::new(&frame);
    let value: Runs = read(&mut reader);
    assert_eq!(reader.verdict(), Ok(()));
    assert_eq!(
        value,
        Runs {
            first: octets(&[7, 8]),
            rest: octets(&[9, 10, 11]),
        }
    );
    round_trips(&value, &frame);

    let mut reader = SceReader::new(&[0, 1, 2, 3, 4, 5, 6, 7, 8, 9]);
    let value: Runs = read(&mut reader);
    assert_eq!(reader.verdict(), Err(CodecError::TooManyElements));
    assert_eq!(value.rest.len(), 8);
}

#[repr(C)]
struct BatchParts<'a> {
    items: FrameSlice<'a, Pair>,
}

const BATCH_PARTS_ROWS: [CodecRow; 2] = [
    CodecRow::new(0, carried(1))
        .keeping(0)
        .deriving(&ITEM_COUNT),
    CodecRow::new(
        offset_of!(BatchParts<'static>, items),
        Form::List {
            entry: &PAIR,
            count: kept(0),
            bound: Bound::new(1, 3),
            held: <FrameSlice<'static, Pair> as StatedContainer>::HELD,
            inputs: &[],
        },
    ),
];
const BATCH_PARTS: CodecTable = CodecTable::new(
    TableKey {
        document: DOCUMENT,
        codec: "Batch",
        form: TableForm::Parts,
    },
    size_of::<BatchParts<'static>>(),
    align_of::<BatchParts<'static>>(),
    &BATCH_PARTS_ROWS,
);
impl Sealed for BatchParts<'_> {}
// SAFETY: as `laid_out!`'s.
unsafe impl TableType for BatchParts<'_> {
    const TABLE: &'static CodecTable = &BATCH_PARTS;
}
// SAFETY: the run of entries is lent for `'a`.
unsafe impl<'a> TableLayout<'a> for BatchParts<'a> {}

// A sender's parts lend a list as a run of its entries, which the encode
// writes as the owned list's; a frame is not read into them.
#[test]
fn a_list_lent_by_its_sender_is_written_as_the_owned_one() {
    let pairs = [Pair { k: 1, v: 0x10 }, Pair { k: 2, v: 0x20 }];
    let parts = BatchParts {
        items: FrameSlice::new(&pairs),
    };
    assert_eq!(parts.items.len(), 2);
    round_trips(&parts, &BATCH_FRAME);
    assert!(!BATCH_PARTS.decodable());
    assert!(BATCH.decodable());
}

// ── presence by a flag bit ──────────────────────────────────────────────────

#[repr(C)]
#[derive(Debug, PartialEq)]
struct Flagged {
    a: Maybe<u16>,
    b: Maybe<u8>,
    c: u8,
}

const FLAGS: [Derivation; 2] = [
    Derivation {
        shift: 0,
        width: 1,
        from: DerivedFrom::Present(1),
    },
    Derivation {
        shift: 1,
        width: 1,
        from: DerivedFrom::Absent(2),
    },
];
const FLAGGED_ROWS: [CodecRow; 4] = [
    CodecRow::new(0, carried(1)).keeping(0).deriving(&FLAGS),
    CodecRow::new(offset_of!(Flagged, a), fixed(2, Order::Big, u16::SCALAR)).gated(
        Gate::Set(Bits::range(Source::Row(0), 0, 1)),
        Maybe::<u16>::VALUE_OFFSET,
    ),
    CodecRow::new(offset_of!(Flagged, b), fixed(1, Order::Big, u8::SCALAR)).gated(
        Gate::Clear(Bits::range(Source::Row(0), 1, 1)),
        Maybe::<u8>::VALUE_OFFSET,
    ),
    CodecRow::new(offset_of!(Flagged, c), fixed(1, Order::Big, u8::SCALAR)),
];
const FLAGGED: CodecTable = CodecTable::new(
    owned("Flagged"),
    size_of::<Flagged>(),
    align_of::<Flagged>(),
    &FLAGGED_ROWS,
);
laid_out!(Flagged, FLAGGED);

// A field present where its flag is set, one present where its flag is
// clear, and the flags the encode derives from what the value holds.
#[test]
fn a_field_is_present_by_its_flag_bit_and_the_flags_are_derived() {
    let frame = [0b01, 0x12, 0x34, 0x56, 0x07];
    let mut reader = SceReader::new(&frame);
    let value: Flagged = read(&mut reader);
    assert_eq!(reader.verdict(), Ok(()));
    assert_eq!(
        value,
        Flagged {
            a: Maybe::some(0x1234),
            b: Maybe::some(0x56),
            c: 7,
        }
    );
    round_trips(&value, &frame);

    let frame = [0b10, 0x07];
    let mut reader = SceReader::new(&frame);
    let value: Flagged = read(&mut reader);
    assert_eq!(reader.verdict(), Ok(()));
    assert_eq!(
        value,
        Flagged {
            a: Maybe::none(),
            b: Maybe::none(),
            c: 7,
        }
    );
    round_trips(&value, &frame);
}

#[repr(C)]
#[derive(Debug, PartialEq)]
struct Either {
    flags: u8,
    d: Maybe<u8>,
}

const EITHER_BIT: [Gate; 2] = [
    Gate::Set(Bits::range(Source::Row(0), 2, 1)),
    Gate::Set(Bits::range(Source::Row(0), 3, 1)),
];
const EITHER_ROWS: [CodecRow; 2] = [
    CodecRow::new(offset_of!(Either, flags), fixed(1, Order::Big, u8::SCALAR)).keeping(0),
    CodecRow::new(offset_of!(Either, d), fixed(1, Order::Big, u8::SCALAR))
        .gated(Gate::Any(&EITHER_BIT), Maybe::<u8>::VALUE_OFFSET),
];
const EITHER: CodecTable = CodecTable::new(
    owned("Either"),
    size_of::<Either>(),
    align_of::<Either>(),
    &EITHER_ROWS,
);
laid_out!(Either, EITHER);

// A field present where either of two bits is set; a value whose field
// disagrees with the flags it holds is refused before any byte.
#[test]
fn a_field_present_by_a_disjunction_of_bits_is_held_to_its_flags() {
    for flags in [0b1000, 0b0100, 0b1100] {
        let frame = [flags, 9];
        let mut reader = SceReader::new(&frame);
        let value: Either = read(&mut reader);
        assert_eq!(reader.verdict(), Ok(()));
        assert_eq!(
            value,
            Either {
                flags,
                d: Maybe::some(9),
            }
        );
    }
    let mut reader = SceReader::new(&[0, 9]);
    let value: Either = read(&mut reader);
    assert_eq!(reader.verdict(), Ok(()));
    assert_eq!(reader.remaining(), 1);
    assert_eq!(value.d, Maybe::none());

    let present = Either {
        flags: 0,
        d: Maybe::some(1),
    };
    assert_eq!(refused(&present), CodecError::PresentIfMismatch);
    let absent = Either {
        flags: 0b100,
        d: Maybe::none(),
    };
    assert_eq!(refused(&absent), CodecError::PresentIfMismatch);
}

// ── a count of content that may be absent ───────────────────────────────────

#[repr(C)]
#[derive(Debug, PartialEq)]
struct Scout {
    cbyte: u8,
    zid: Maybe<SceBytes<16, Inline>>,
}

const SCOUT_FLAGS: [Derivation; 2] = [
    Derivation {
        shift: 3,
        width: 1,
        from: DerivedFrom::Present(1),
    },
    Derivation {
        shift: 4,
        width: 4,
        from: DerivedFrom::Count(1),
    },
];
const SCOUT_ROWS: [CodecRow; 2] = [
    CodecRow::new(offset_of!(Scout, cbyte), fixed(1, Order::Big, u8::SCALAR))
        .keeping(0)
        .deriving(&SCOUT_FLAGS),
    CodecRow::new(
        offset_of!(Scout, zid),
        Form::Bytes {
            count: Count::Kept {
                of: Bits::range(Source::Row(0), 4, 4),
                plus: 1,
            },
            bound: Bound::new(1, 16),
            held: <SceBytes<16, Inline> as StatedString>::HELD,
        },
    )
    .gated(
        Gate::Set(Bits::range(Source::Row(0), 3, 1)),
        Maybe::<SceBytes<16, Inline>>::VALUE_OFFSET,
    ),
];
const SCOUT: CodecTable = CodecTable::new(
    owned("Scout"),
    size_of::<Scout>(),
    align_of::<Scout>(),
    &SCOUT_ROWS,
);
laid_out!(Scout, SCOUT);

// A count one past the number that states it, written into the flags that
// gate its bytes: where the bytes are absent the encode derives no count, and
// the flags keep the bits the value holds, as the printed encode keeps them.
#[test]
fn a_count_of_absent_content_leaves_its_bits_as_the_value_holds_them() {
    for cbyte in [0x05, 0x75] {
        let frame = [cbyte];
        let mut reader = SceReader::new(&frame);
        let value: Scout = read(&mut reader);
        assert_eq!(reader.verdict(), Ok(()));
        assert_eq!(
            value,
            Scout {
                cbyte,
                zid: Maybe::none(),
            }
        );
        round_trips(&value, &frame);
    }

    let frame = [0x2D, 1, 2, 3];
    let mut reader = SceReader::new(&frame);
    let value: Scout = read(&mut reader);
    assert_eq!(reader.verdict(), Ok(()));
    assert_eq!(
        value,
        Scout {
            cbyte: 0x2D,
            zid: Maybe::some(SceBytes::from_slice(&[1, 2, 3]).expect("three fit sixteen")),
        }
    );
    round_trips(&value, &frame);

    let stated = Scout {
        cbyte: 0x08,
        zid: Maybe::some(SceBytes::from_slice(&[1, 2, 3]).expect("three fit sixteen")),
    };
    round_trips(&stated, &[0x28, 1, 2, 3]);
}

// ── a field of a fixed layout ───────────────────────────────────────────────

#[repr(C)]
#[derive(Debug, PartialEq)]
struct Header {
    version: u8,
    kind: u8,
}

const HEADER_WORD: [Derivation; 2] = [
    Derivation {
        shift: 4,
        width: 4,
        from: DerivedFrom::Value(1),
    },
    Derivation {
        shift: 0,
        width: 4,
        from: DerivedFrom::Value(2),
    },
];
const HEADER_ROWS: [CodecRow; 3] = [
    CodecRow::new(0, carried(1))
        .keeping(0)
        .deriving(&HEADER_WORD),
    CodecRow::new(
        offset_of!(Header, version),
        Form::Bits {
            of: Bits::range(Source::Row(0), 4, 4),
            into: u8::SCALAR,
        },
    ),
    CodecRow::new(
        offset_of!(Header, kind),
        Form::Bits {
            of: Bits::range(Source::Row(0), 0, 4),
            into: u8::SCALAR,
        },
    ),
];
const HEADER: CodecTable = CodecTable::new(
    owned("Header"),
    size_of::<Header>(),
    align_of::<Header>(),
    &HEADER_ROWS,
);
laid_out!(Header, HEADER);

// The fields of a word are its bit ranges, and the word is written from them;
// a field past its range is refused.
#[test]
fn the_fields_of_a_word_are_its_bit_ranges() {
    let mut reader = SceReader::new(&[0x52]);
    let value: Header = read(&mut reader);
    assert_eq!(reader.verdict(), Ok(()));
    assert_eq!(
        value,
        Header {
            version: 5,
            kind: 2
        }
    );
    round_trips(&value, &[0x52]);
    assert_eq!(
        refused(&Header {
            version: 5,
            kind: 0x1F,
        }),
        CodecError::LengthOutOfRange
    );
}

// ── reading over a value ────────────────────────────────────────────────────

// A value read over in place holds the second frame's fields alone.
#[test]
fn a_value_read_over_in_place_holds_the_new_frame() {
    let mut reader = SceReader::new(&BATCH_FRAME);
    let mut value: Batch = read(&mut reader);
    let mut again = SceReader::new(&[1, 9, 0x00, 0x09]);
    read_in_place(&mut again, &mut value);
    assert_eq!(again.verdict(), Ok(()));
    assert_eq!(value, batch(&[Pair { k: 9, v: 9 }]));
}

// ── the table, the hook and the sink ────────────────────────────────────────

// A table states its depth, the fewest bytes of its frame and whether its value
// owns an allocation.
#[test]
fn a_table_states_its_depth_and_its_fewest_bytes() {
    assert_eq!(INNER.depth(), 1);
    assert_eq!(OUTER.depth(), 2);
    assert_eq!(BATCH.depth(), 2);
    assert_eq!(FIXED.least_bytes(), 22);
    assert_eq!(OUTER.least_bytes(), 1 + 2 + 2);
    assert_eq!(NAMED.least_bytes(), 1 + 1 + 1);
    assert_eq!(BATCH.least_bytes(), 1 + 3);
    assert!(!BATCH.owns());
    assert_eq!(<Batch as TableType>::TABLE.key(), BATCH.key());
    assert_eq!(Maybe::<u64>::VALUE_OFFSET, align_of::<u64>());
}

// A shown entry is read as a type only where the type's key is the entry's.
#[test]
fn a_shown_entry_is_read_as_its_own_type_alone() {
    let pair = Pair { k: 1, v: 2 };
    let shown = ShownEntry::of(&pair);
    assert_eq!(shown.as_view::<Pair>(), Some(&pair));
    assert!(shown.as_view::<Octet>().is_none());
    assert_eq!(shown.key(), PAIR.key());
}

/// A typed hook that refuses a pair whose key is nine, and counts what it is
/// shown.
struct RefuseNine {
    shown: u8,
}

impl<'f> ChainHook<'f, Pair> for RefuseNine {
    fn entry(
        &mut self,
        _site: ChainSite,
        entry: &Pair,
        _bytes: &'f [u8],
    ) -> Result<(), EntryRefused> {
        self.shown += 1;
        if entry.k == 9 {
            Err(EntryRefused)
        } else {
            Ok(())
        }
    }
}

// A typed hook is shown the entries of its type through the adapter, and an
// entry of another type is admitted without it.
#[test]
fn a_typed_hook_is_shown_the_entries_of_its_type() {
    const SITE: ChainSite = ChainSite {
        codec: "Batch",
        field: "items",
    };
    let mut typed = RefuseNine { shown: 0 };
    let mut hook = ChainHookOf::<_, Pair>::new(&mut typed);
    assert!(hook.admits());
    let admitted = Pair { k: 1, v: 0 };
    let refused_pair = Pair { k: 9, v: 0 };
    let other = Octet { b: 9 };
    assert_eq!(hook.entry(SITE, &[], ShownEntry::of(&admitted)), Ok(()));
    assert_eq!(
        hook.entry(SITE, &[], ShownEntry::of(&refused_pair)),
        Err(EntryRefused)
    );
    assert_eq!(hook.entry(SITE, &[], ShownEntry::of(&other)), Ok(()));
    assert_eq!(typed.shown, 2);
}

/// A sink of its own error, refusing past `room` bytes.
struct Refusing {
    written: usize,
    room: usize,
}

/// The error of [`Refusing`].
#[derive(Debug, PartialEq)]
struct Full;

impl From<Full> for CodecError {
    fn from(_: Full) -> Self {
        CodecError::ChainEntryRefused
    }
}

impl SceSink for Refusing {
    type Error = Full;

    fn write_bytes(&mut self, bytes: &[u8]) -> Result<(), Full> {
        if self.written + bytes.len() > self.room {
            return Err(Full);
        }
        self.written += bytes.len();
        Ok(())
    }

    fn position(&self) -> usize {
        self.written
    }

    fn write_u8(&mut self, b: u8) -> Result<(), Full> {
        self.write_bytes(&[b])
    }
}

// A sink's own refusal is kept aside while the encoder is ended, and handed
// back to the caller as the error it converts to.
#[test]
fn a_sinks_own_refusal_is_handed_back() {
    let mut reader = SceReader::new(&BATCH_FRAME);
    let value: Batch = read(&mut reader);
    let mut sink = Refusing {
        written: 0,
        room: 4,
    };
    assert_eq!(write(&value, &mut sink), Err(CodecError::ChainEntryRefused));

    let mut sink = Refusing {
        written: 0,
        room: 1,
    };
    let mut erased = ErasedSink::new(&mut sink);
    assert_eq!(erased.write_bytes(&[1, 2]), Err(CodecError::BufferOverflow));
    assert_eq!(erased.into_kept(), Some(Full));
}

// A `Maybe` reads and writes as an `Option`.
#[test]
fn a_maybe_reads_and_writes_as_an_option() {
    let mut held = Maybe::some(3u16);
    assert!(held.is_some());
    assert_eq!(held.as_option(), Some(&3));
    held.set(4);
    assert_eq!(held.take(), Some(4));
    assert!(held.is_none());
    assert_eq!(Option::from(held.clone()), None::<u16>);
    assert_eq!(Maybe::from(Some(7u8)).into_option(), Some(7));
    if let Some(value) = held.as_option_mut() {
        *value = 1;
    }
    assert_eq!(held, Maybe::default());
}

// ── a list a view reads ─────────────────────────────────────────────────────

/// An entry of a list a view reads: a byte, and a second one where the flag
/// the list hands its entries is set.
#[repr(C)]
#[derive(Debug, Clone, PartialEq)]
struct FlaggedPair {
    a: u8,
    b: Maybe<u8>,
}

const FLAGGED_PAIR_ROWS: [CodecRow; 2] = [
    CodecRow::new(offset_of!(FlaggedPair, a), fixed(1, Order::Big, u8::SCALAR)),
    CodecRow::new(offset_of!(FlaggedPair, b), fixed(1, Order::Big, u8::SCALAR)).gated(
        Gate::Set(Bits::range(Source::Input(0), 0, 1)),
        Maybe::<u8>::VALUE_OFFSET,
    ),
];
const FLAGGED_PAIR: CodecTable = CodecTable::new(
    TableKey {
        document: DOCUMENT,
        codec: "FlaggedPair",
        form: TableForm::View,
    },
    size_of::<FlaggedPair>(),
    align_of::<FlaggedPair>(),
    &FLAGGED_PAIR_ROWS,
);
laid_out!(FlaggedPair, FLAGGED_PAIR);

/// The walk of a list of [`FlaggedPair`]s, as a generated view's walk reads them.
struct FlaggedPairWalk;

impl crate::view::ListWalk<1> for FlaggedPairWalk {
    type Entry<'b> = FlaggedPair;

    fn read<'b>(reader: &mut SceReader<'b>, args: &[u8; 1]) -> FlaggedPair {
        let a = reader.take_slice(1).first().copied().unwrap_or(0);
        let b = if args[0] & 1 == 1 {
            Maybe::some(reader.take_slice(1).first().copied().unwrap_or(0))
        } else {
            Maybe::none()
        };
        FlaggedPair { a, b }
    }

    fn advance(_entry: &FlaggedPair, _args: &mut [u8; 1]) {}
}

type Pairs<'f> = crate::view::ListView<'f, FlaggedPairWalk, 1>;

/// A view of a head whose high nibble counts the pairs and whose low bit says
/// each pair holds its second byte, the pairs and a tail.
#[repr(C)]
#[derive(Debug, PartialEq)]
struct Listed<'f> {
    head: u8,
    pairs: Pairs<'f>,
    tail: u8,
}

const PAIRS_COUNT: [Derivation; 1] = [Derivation {
    shift: 4,
    width: 4,
    from: DerivedFrom::Count(1),
}];
const HEAD_FLAG: [Bits; 1] = [Bits::range(Source::Row(0), 0, 1)];
const LISTED_ROWS: [CodecRow; 3] = [
    CodecRow::new(
        offset_of!(Listed<'static>, head),
        fixed(1, Order::Big, u8::SCALAR),
    )
    .keeping(0)
    .deriving(&PAIRS_COUNT),
    CodecRow::new(
        offset_of!(Listed<'static>, pairs),
        Form::List {
            entry: &FLAGGED_PAIR,
            count: Count::Kept {
                of: Bits::range(Source::Row(0), 4, 4),
                plus: 0,
            },
            bound: Bound::most(3),
            held: <Pairs<'static> as StatedContainer>::HELD,
            inputs: &HEAD_FLAG,
        },
    ),
    CodecRow::new(
        offset_of!(Listed<'static>, tail),
        fixed(1, Order::Big, u8::SCALAR),
    ),
];
const LISTED: CodecTable = CodecTable::new(
    TableKey {
        document: DOCUMENT,
        codec: "Listed",
        form: TableForm::View,
    },
    size_of::<Listed<'static>>(),
    align_of::<Listed<'static>>(),
    &LISTED_ROWS,
);
impl Sealed for Listed<'_> {}
// SAFETY: as `laid_out!`'s.
unsafe impl TableType for Listed<'_> {
    const TABLE: &'static CodecTable = &LISTED;
}
// SAFETY: the list's run borrows the frame of `'f`.
unsafe impl<'f> TableLayout<'f> for Listed<'f> {}

/// Two pairs, each with its second byte, and a tail.
const LISTED_FRAME: [u8; 6] = [0x21, 5, 6, 7, 8, 9];

// A list a view reads is the frame's bytes from its first entry, its count and
// the flag its entries were handed: it walks the entries the scan read, and is
// written back as the bytes it was read from.
#[test]
fn a_list_a_view_reads_walks_the_entries_its_scan_read_and_is_written_back() {
    assert_eq!(
        <Pairs<'static> as StatedContainer>::HELD,
        Held::Span { args: 1 }
    );
    assert!(LISTED.decodable(), "a view's list is read from a frame");
    assert!(!LISTED.owns(), "a view's list owns nothing");
    let frame = LISTED_FRAME;
    let mut reader = SceReader::new(&frame);
    let view: Listed<'_> = read(&mut reader);
    assert_eq!(reader.verdict(), Ok(()));
    assert_eq!(view.head, 0x21);
    assert_eq!(view.tail, 9);
    assert_eq!(view.pairs.len(), 2);
    let walked: [Option<FlaggedPair>; 3] = {
        let mut walk = view.pairs.iter();
        [walk.next(), walk.next(), walk.next()]
    };
    assert_eq!(
        walked,
        [
            Some(FlaggedPair {
                a: 5,
                b: Maybe::some(6)
            }),
            Some(FlaggedPair {
                a: 7,
                b: Maybe::some(8)
            }),
            None,
        ]
    );
    round_trips(&view, &LISTED_FRAME);
    // The flag the entries were handed is the one the list carries: clear, each
    // pair is one byte.
    let mut reader = SceReader::new(&[0x20, 5, 7, 9]);
    let view: Listed<'_> = read(&mut reader);
    assert_eq!(reader.verdict(), Ok(()));
    assert_eq!(
        view.pairs.get(1),
        Some(FlaggedPair {
            a: 7,
            b: Maybe::none()
        })
    );
    round_trips(&view, &[0x20, 5, 7, 9]);
}

// A list a view reads past its bound, or cut inside an entry, is refused, and
// counts only the entries read whole.
#[test]
fn a_list_a_view_reads_past_its_bound_or_cut_short_is_refused() {
    let mut reader = SceReader::new(&[0x41, 1, 1, 2, 2, 3, 3, 4, 4, 9]);
    let view: Listed<'_> = read(&mut reader);
    assert_eq!(reader.verdict(), Err(CodecError::TooManyElements));
    assert!(view.pairs.is_empty());

    let mut reader = SceReader::new(&[0x21, 5, 6, 7]);
    let view: Listed<'_> = read(&mut reader);
    assert_eq!(reader.verdict(), Err(CodecError::NeedMoreBytes));
    assert_eq!(view.pairs.len(), 1);
}

// A list whose run holds fewer entries than its count, which no scan made, is
// refused by its write before a byte is written.
#[test]
fn a_list_a_view_reads_whose_run_lacks_its_count_is_refused() {
    let value = Listed {
        head: 0x21,
        pairs: Pairs::new(&[5, 6], 2, [1]),
        tail: 9,
    };
    assert_eq!(refused(&value), CodecError::InconsistentSource);
}

/// An entry of one byte of a list a view reads.
#[repr(C)]
#[derive(Debug, Clone, PartialEq)]
struct Tick {
    v: u8,
}

const TICK_ROWS: [CodecRow; 1] = [CodecRow::new(
    offset_of!(Tick, v),
    fixed(1, Order::Big, u8::SCALAR),
)];
const TICK: CodecTable = CodecTable::new(
    TableKey {
        document: DOCUMENT,
        codec: "Tick",
        form: TableForm::View,
    },
    size_of::<Tick>(),
    align_of::<Tick>(),
    &TICK_ROWS,
);
laid_out!(Tick, TICK);

/// The walk of a list of [`Tick`]s.
struct TickWalk;

impl crate::view::ListWalk<0> for TickWalk {
    type Entry<'b> = Tick;

    fn read<'b>(reader: &mut SceReader<'b>, _args: &[u8; 0]) -> Tick {
        Tick {
            v: reader.take_slice(1).first().copied().unwrap_or(0),
        }
    }

    fn advance(_entry: &Tick, _args: &mut [u8; 0]) {}
}

type Ticks<'f> = crate::view::ListView<'f, TickWalk, 0>;

/// A view of a ZInt that counts the ticks after it, a list that states no
/// bound.
#[repr(C)]
#[derive(Debug, PartialEq)]
struct Tally<'f> {
    count: u64,
    ticks: Ticks<'f>,
}

const TICKS_COUNT: [Derivation; 1] = [Derivation {
    shift: 0,
    width: 64,
    from: DerivedFrom::Count(1),
}];
const TALLY_ROWS: [CodecRow; 2] = [
    CodecRow::new(
        offset_of!(Tally<'static>, count),
        Form::ZInt {
            bits: 64,
            into: Some(u64::SCALAR),
        },
    )
    .keeping(0)
    .deriving(&TICKS_COUNT),
    CodecRow::new(
        offset_of!(Tally<'static>, ticks),
        Form::List {
            entry: &TICK,
            count: kept(0),
            bound: Bound::new(0, u64::MAX),
            held: <Ticks<'static> as StatedContainer>::HELD,
            inputs: &[],
        },
    ),
];
const TALLY: CodecTable = CodecTable::new(
    TableKey {
        document: DOCUMENT,
        codec: "Tally",
        form: TableForm::View,
    },
    size_of::<Tally<'static>>(),
    align_of::<Tally<'static>>(),
    &TALLY_ROWS,
);
impl Sealed for Tally<'_> {}
// SAFETY: as `laid_out!`'s.
unsafe impl TableType for Tally<'_> {
    const TABLE: &'static CodecTable = &TALLY;
}
// SAFETY: the list's run borrows the frame of `'f`.
unsafe impl<'f> TableLayout<'f> for Tally<'f> {}

// A list a view reads counts its entries in a `u32` whatever its bound: a
// count past it is refused as a list past its bound, before an entry is read.
#[test]
fn a_list_a_view_reads_past_a_u32_of_entries_is_refused() {
    // 2^32 as a ZInt, then one entry.
    let mut reader = SceReader::new(&[0x80, 0x80, 0x80, 0x80, 0x10, 7]);
    let view: Tally<'_> = read(&mut reader);
    assert_eq!(reader.verdict(), Err(CodecError::TooManyElements));
    assert!(view.ticks.is_empty());

    let mut reader = SceReader::new(&[1, 7]);
    let view: Tally<'_> = read(&mut reader);
    assert_eq!(reader.verdict(), Ok(()));
    assert_eq!(view.ticks.get(0), Some(Tick { v: 7 }));
    round_trips(&view, &[1, 7]);
}

// ── the heap storage ────────────────────────────────────────────────────────

#[cfg(feature = "alloc")]
mod heap {
    use super::*;
    use sce_portable_bytes::Heap;

    /// The key of the owned type of `codec` at the heap profile.
    const fn grown(codec: &'static str) -> TableKey {
        TableKey {
            document: DOCUMENT,
            codec,
            form: TableForm::Owned { profile: "heap" },
        }
    }

    #[repr(C)]
    #[derive(Debug, Clone, PartialEq)]
    struct Word {
        a: SceString<4, Heap>,
        b: SceString<4, Heap>,
    }

    const fn text(at: usize) -> CodecRow {
        CodecRow::new(
            at,
            Form::Text {
                count: Count::Prefix { bits: 16 },
                bound: Bound::most(4),
                held: <SceString<4, Heap> as StatedString>::HELD,
            },
        )
    }

    const WORD_ROWS: [CodecRow; 2] = [text(offset_of!(Word, a)), text(offset_of!(Word, b))];
    const WORD: CodecTable = CodecTable::new(
        grown("Word"),
        size_of::<Word>(),
        align_of::<Word>(),
        &WORD_ROWS,
    );
    laid_out!(Word, WORD);

    /// The word of `a` and `b`.
    fn word(a: &str, b: &str) -> Word {
        Word {
            a: SceString::from_text(a).expect("fits four"),
            b: SceString::from_text(b).expect("fits four"),
        }
    }

    #[repr(C)]
    #[derive(Debug, PartialEq)]
    struct Words {
        words: BoundedList<Word, 3, Heap>,
    }

    const WORDS_ROWS: [CodecRow; 1] = [CodecRow::new(
        offset_of!(Words, words),
        Form::List {
            entry: &WORD,
            count: Count::Prefix { bits: 16 },
            bound: Bound::most(3),
            held: <BoundedList<Word, 3, Heap> as StatedContainer>::HELD,
            inputs: &[],
        },
    )];
    const WORDS: CodecTable = CodecTable::new(
        grown("Words"),
        size_of::<Words>(),
        align_of::<Words>(),
        &WORDS_ROWS,
    );
    laid_out!(Words, WORDS);

    /// Two words, the second's second text empty.
    const WORDS_FRAME: [u8; 10] = [2, 1, b'a', 2, b'b', b'c', 2, b'd', b'e', 0];

    #[test]
    fn a_list_of_owned_texts_is_read_into_the_heap_and_written_back() {
        assert!(WORDS.owns());
        let mut reader = SceReader::new(&WORDS_FRAME);
        let value: Words = read(&mut reader);
        assert_eq!(reader.verdict(), Ok(()));
        assert_eq!(
            value,
            Words {
                words: BoundedList::from_slice(&[word("a", "bc"), word("de", "")])
                    .expect("two fit three"),
            }
        );
        round_trips(&value, &WORDS_FRAME);
    }

    // The second entry's first text is allocated before its second is cut
    // short: the entry is dropped in its slot, its allocation released, and
    // the list holds the first entry alone.
    #[test]
    fn an_entry_refused_after_it_allocated_is_dropped_in_its_slot() {
        let cut = [2, 1, b'a', 2, b'b', b'c', 2, b'd', b'e', 3, b'f'];
        let mut reader = SceReader::new(&cut);
        let value: Words = read(&mut reader);
        assert_eq!(reader.verdict(), Err(CodecError::NeedMoreBytes));
        assert_eq!(
            value,
            Words {
                words: BoundedList::from_slice(&[word("a", "bc")]).expect("one fits three"),
            }
        );
    }

    // A value that owns heap storage read over in place releases what it held.
    #[test]
    fn a_value_that_owns_the_heap_is_read_over_in_place() {
        let mut reader = SceReader::new(&WORDS_FRAME);
        let mut value: Words = read(&mut reader);
        let mut again = SceReader::new(&[1, 1, b'z', 0]);
        read_in_place(&mut again, &mut value);
        assert_eq!(again.verdict(), Ok(()));
        assert_eq!(
            value,
            Words {
                words: BoundedList::from_slice(&[word("z", "")]).expect("one fits three"),
            }
        );
    }

    #[repr(C)]
    #[derive(Debug, PartialEq)]
    struct Few {
        words: BoundedList<Word, 1, Heap>,
    }

    const FEW_ROWS: [CodecRow; 1] = [CodecRow::new(
        offset_of!(Few, words),
        Form::List {
            entry: &WORD,
            count: Count::Prefix { bits: 16 },
            bound: Bound::most(2),
            held: <BoundedList<Word, 1, Heap> as StatedContainer>::HELD,
            inputs: &[],
        },
    )];
    const FEW: CodecTable =
        CodecTable::new(grown("Few"), size_of::<Few>(), align_of::<Few>(), &FEW_ROWS);
    laid_out!(Few, FEW);

    // An entry that allocates, past what the storage holds, is read in the
    // walker's frame and dropped there, its allocation released.
    #[test]
    fn an_owning_entry_past_the_storage_is_released() {
        let mut reader = SceReader::new(&[2, 1, b'a', 0, 2, b'x', b'y', 1, b'z']);
        let value: Few = read(&mut reader);
        assert_eq!(reader.verdict(), Err(CodecError::CapacityExceeded));
        assert_eq!(
            value,
            Few {
                words: BoundedList::from_slice(&[word("a", "")]).expect("one fits one"),
            }
        );
    }
}
