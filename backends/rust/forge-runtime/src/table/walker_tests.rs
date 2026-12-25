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

use core::mem::{align_of, offset_of, size_of, ManuallyDrop};

use super::*;
use crate::__private::Sealed;
use crate::chain::{
    judge_known_body, read_known_body, show_body, ChainAdmit, ChainBodies, ChainBodiesShown,
    ChainEnd, ChainScanTable, KeptEntry, KeptPlaceOf, KeptPlaces, RefusedFor, Repeat, NO_PLACE,
};
use crate::codec::{ByteSink, CodecError, SceSink, SinkRefused, SliceSink};
use crate::reader::SceReader;
use crate::records::{
    AdmissionSet, BodyHook, ChainHook, ChainSite, EntryRefused, Refusal, RefusedEntry,
};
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

#[repr(C)]
#[derive(Debug, PartialEq)]
struct QuicVarints {
    a: u8,
    b: u16,
    c: u32,
    d: u64,
}

const QUIC_VARINTS_ROWS: [CodecRow; 4] = [
    CodecRow::new(
        offset_of!(QuicVarints, a),
        Form::QuicVarint {
            bits: 8,
            into: Some(u8::SCALAR),
        },
    ),
    CodecRow::new(
        offset_of!(QuicVarints, b),
        Form::QuicVarint {
            bits: 16,
            into: Some(u16::SCALAR),
        },
    ),
    CodecRow::new(
        offset_of!(QuicVarints, c),
        Form::QuicVarint {
            bits: 32,
            into: Some(u32::SCALAR),
        },
    ),
    CodecRow::new(
        offset_of!(QuicVarints, d),
        Form::QuicVarint {
            bits: 64,
            into: Some(u64::SCALAR),
        },
    ),
];
const QUIC_VARINTS: CodecTable = CodecTable::new(
    owned("QuicVarints"),
    size_of::<QuicVarints>(),
    align_of::<QuicVarints>(),
    &QUIC_VARINTS_ROWS,
);
laid_out!(QuicVarints, QUIC_VARINTS);

// A QUIC variable-length integer of each width is read and written in its
// shortest form: the vectors of RFC 9000 Appendix A.1 (docs/adr/0198).
#[test]
fn a_quic_varint_of_each_width_is_read_and_written_shortest() {
    let frame = [
        0x25, 0x7B, 0xBD, 0x9D, 0x7F, 0x3E, 0x7D, 0xC2, 0x19, 0x7C, 0x5E, 0xFF, 0x14, 0xE8, 0x8C,
    ];
    let mut reader = SceReader::new(&frame);
    let value: QuicVarints = read(&mut reader);
    assert_eq!(reader.verdict(), Ok(()));
    assert_eq!(
        value,
        QuicVarints {
            a: 37,
            b: 15_293,
            c: 494_878_333,
            d: 151_288_809_941_952_652,
        }
    );
    round_trips(&value, &frame);
}

// A QUIC variable-length integer past the width it is held to is refused, and
// the rest reads as zero; a padded encoding of a value the width holds is read.
#[test]
fn a_quic_varint_past_its_width_is_refused() {
    // 256, two bytes, past a u8.
    let mut reader = SceReader::new(&[0x41, 0x00, 0x01, 0x01, 0x01]);
    let value: QuicVarints = read(&mut reader);
    assert_eq!(reader.verdict(), Err(CodecError::VleWidthOverflow));
    assert_eq!(
        value,
        QuicVarints {
            a: 0,
            b: 0,
            c: 0,
            d: 0
        }
    );
    // 37 in two bytes, then three of the one byte.
    let mut reader = SceReader::new(&[0x40, 0x25, 0x01, 0x02, 0x03]);
    let value: QuicVarints = read(&mut reader);
    assert_eq!(reader.verdict(), Ok(()));
    assert_eq!(
        value,
        QuicVarints {
            a: 37,
            b: 1,
            c: 2,
            d: 3
        }
    );
}

// A value of a 64-bit place past sixty-two bits has no encoding: refused before
// the sink is written.
#[test]
fn a_quic_varint_past_62_bits_is_refused_by_the_encode() {
    let value = QuicVarints {
        a: 0,
        b: 0,
        c: 0,
        d: 1 << 62,
    };
    assert_eq!(refused(&value), CodecError::VleWidthOverflow);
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

/// The parts a sender fills of `Named`: its byte string as a run of the
/// slices it lies in (docs/adr/0180, D5).
#[repr(C)]
struct NamedParts<'a> {
    data: crate::bounded::Bounded<FrameRun<'a>, 8>,
    name: FrameText<'a>,
}

const NAMED_PARTS_ROWS: [CodecRow; 3] = [
    CodecRow::new(0, carried(1))
        .keeping(0)
        .deriving(&DATA_COUNT),
    CodecRow::new(
        offset_of!(NamedParts<'static>, data),
        Form::Run {
            count: kept(0),
            bound: Bound::most(8),
        },
    ),
    CodecRow::new(
        offset_of!(NamedParts<'static>, name),
        Form::Text {
            count: Count::Prefix { bits: 16 },
            bound: Bound::new(1, 6),
            held: <FrameText<'static> as StatedString>::HELD,
        },
    ),
];
const NAMED_PARTS: CodecTable = CodecTable::new(
    TableKey {
        document: DOCUMENT,
        codec: "Named",
        form: TableForm::Parts,
    },
    size_of::<NamedParts<'static>>(),
    align_of::<NamedParts<'static>>(),
    &NAMED_PARTS_ROWS,
);
impl Sealed for NamedParts<'_> {}
// SAFETY: as `laid_out!`'s.
unsafe impl TableType for NamedParts<'_> {
    const TABLE: &'static CodecTable = &NAMED_PARTS;
}

/// The parts of `Named` whose byte string lies in `data`.
fn named_parts<'a>(data: &'a [FrameBytes<'a>]) -> NamedParts<'a> {
    NamedParts {
        data: crate::bounded::Bounded::new(FrameRun::new(data)).expect("at most eight bytes"),
        name: FrameText::new("hi"),
    }
}

// A byte string a sender lends as several slices is written as one slice of
// the same bytes is, its count the bytes of its slices together, and the
// parts that hold it are read from no frame.
#[test]
fn a_run_of_several_slices_and_a_run_of_one_write_the_same_frame() {
    let cut = [
        FrameBytes::new(&[0xAA]),
        FrameBytes::new(&[]),
        FrameBytes::new(&[0xBB, 0xCC]),
    ];
    round_trips(&named_parts(&cut), &NAMED_FRAME);
    let whole = [FrameBytes::new(&[0xAA, 0xBB, 0xCC])];
    round_trips(&named_parts(&whole), &NAMED_FRAME);
    let one = FrameBytes::new(&[0xAA, 0xBB, 0xCC]);
    let lent = NamedParts {
        data: crate::bounded::Bounded::new(FrameRun::one(&one)).expect("three bytes"),
        name: FrameText::new("hi"),
    };
    round_trips(&lent, &NAMED_FRAME);
    assert!(!NAMED_PARTS.decodable());
    assert!(NAMED_VIEW.decodable());
}

/// The parts a sender fills of `Named` that gather its text from pieces: the
/// text a run of its pieces' UTF-8 bytes, which is the row of a run
/// (docs/adr/0180, amendment of 2026-12-17).
#[repr(C)]
struct NamedTextParts<'a> {
    data: crate::bounded::Bounded<FrameRun<'a>, 8>,
    name: crate::bounded::Bounded<crate::table::FrameTextRun<'a>, 6, 1>,
}

const NAMED_TEXT_PARTS_ROWS: [CodecRow; 3] = [
    CodecRow::new(0, carried(1))
        .keeping(0)
        .deriving(&DATA_COUNT),
    CodecRow::new(
        offset_of!(NamedTextParts<'static>, data),
        Form::Run {
            count: kept(0),
            bound: Bound::most(8),
        },
    ),
    CodecRow::new(
        offset_of!(NamedTextParts<'static>, name),
        Form::Run {
            count: Count::Prefix { bits: 16 },
            bound: Bound::new(1, 6),
        },
    ),
];
const NAMED_TEXT_PARTS: CodecTable = CodecTable::new(
    TableKey {
        document: DOCUMENT,
        codec: "NamedText",
        form: TableForm::Parts,
    },
    size_of::<NamedTextParts<'static>>(),
    align_of::<NamedTextParts<'static>>(),
    &NAMED_TEXT_PARTS_ROWS,
);
impl Sealed for NamedTextParts<'_> {}
// SAFETY: as `laid_out!`'s.
unsafe impl TableType for NamedTextParts<'_> {
    const TABLE: &'static CodecTable = &NAMED_TEXT_PARTS;
}

/// The parts of `Named` whose byte string lies in `data` and whose text is
/// gathered from `name`.
fn named_text_parts<'a>(
    data: &'a [FrameBytes<'a>],
    name: &'a [FrameText<'a>],
) -> NamedTextParts<'a> {
    NamedTextParts {
        data: crate::bounded::Bounded::new(FrameRun::new(data)).expect("at most eight bytes"),
        name: crate::bounded::Bounded::new(crate::table::FrameTextRun::new(name))
            .expect("one to six bytes"),
    }
}

// A text a sender gathers from pieces is written as the one text of the same
// bytes is: its length the bytes of its pieces together, its pieces in order.
#[test]
fn a_text_in_pieces_writes_the_frame_its_one_text_writes() {
    let data = [FrameBytes::new(&[0xAA, 0xBB, 0xCC])];
    let cut = [FrameText::new("h"), FrameText::new(""), FrameText::new("i")];
    round_trips(&named_text_parts(&data, &cut), &NAMED_FRAME);
    let whole = [FrameText::new("hi")];
    round_trips(&named_text_parts(&data, &whole), &NAMED_FRAME);
    // The pieces in the other order are the other text.
    let swapped = [FrameText::new("i"), FrameText::new("h")];
    let mut room = [0u8; 16];
    let written =
        encoded(&named_text_parts(&data, &swapped), &mut room).expect("the parts are written");
    assert_eq!(
        room.get(..written),
        Some(&[3u8, 0xAA, 0xBB, 0xCC, 2, b'i', b'h'][..])
    );
    assert!(!NAMED_TEXT_PARTS.decodable());
}

/// A run a sender lends by walking its slices (docs/adr/0204).
struct Chunks<'s>(&'s [&'s [u8]]);

impl RunWalk for Chunks<'_> {
    fn len(&self) -> usize {
        self.0.iter().map(|s| s.len()).sum()
    }

    fn each(&self, mut f: OnBytes<'_>) {
        for slice in self.0 {
            f.call(slice);
        }
    }
}

// A run whose slices its sender walks is a place of the same row as a run
// laid out (docs/adr/0180, D5, amended 2026-12-07): the table writes and
// counts it as it writes and counts the run laid out of the same slices.
#[test]
fn a_walked_run_writes_the_frame_a_run_laid_out_writes() {
    let cut: [&[u8]; 3] = [&[0xAA], &[], &[0xBB, 0xCC]];
    let walk = Chunks(&cut);
    let walked = NamedParts {
        data: crate::bounded::Bounded::new(FrameRun::walked(&walk)).expect("three bytes"),
        name: FrameText::new("hi"),
    };
    round_trips(&walked, &NAMED_FRAME);
    let no_slice: [&[u8]; 0] = [];
    let none = Chunks(&no_slice);
    let empty = NamedParts {
        data: crate::bounded::Bounded::new(FrameRun::walked(&none)).expect("no byte"),
        name: FrameText::new("hi"),
    };
    let laid = NamedParts {
        data: crate::bounded::Bounded::new(FrameRun::empty()).expect("no byte"),
        name: FrameText::new("hi"),
    };
    let (mut by_walk, mut by_laid) = ([0u8; 16], [0u8; 16]);
    let walked_len = encoded(&empty, &mut by_walk).expect("the walked parts are written");
    let laid_len = encoded(&laid, &mut by_laid).expect("the laid out parts are written");
    assert_eq!(by_walk.get(..walked_len), by_laid.get(..laid_len));
    assert_eq!(measure(&empty), Ok(laid_len));
}

// A row's flag a caller sets is set or cleared in place of what the value
// holds, in the count and the write alike: what a printed parent sets on an
// entry of a chain whose codec is a table.
#[test]
fn a_flag_a_caller_sets_is_written_in_place_of_the_values() {
    let whole = [FrameBytes::new(&[0xAA, 0xBB, 0xCC])];
    let parts = named_parts(&whole);
    // The frame written with `flags`, and its length, held to the count.
    let written_with = |flags: &[Option<SetFlag>]| -> ([u8; 16], usize) {
        let mut room = [0u8; 16];
        let mut sink = SliceSink::new(&mut room);
        write_setting(&parts, &mut sink, flags).expect("the parts are written");
        let written = sink.position();
        assert_eq!(measure_setting(&parts, flags), Ok(written));
        (room, written)
    };
    let header = |flags: &[Option<SetFlag>]| -> u8 {
        let (room, written) = written_with(flags);
        assert_eq!(written, NAMED_FRAME.len());
        assert_eq!(room.get(1..written), NAMED_FRAME.get(1..));
        room[0]
    };
    let flag = |flag: u64, set: bool| [Some(SetFlag { row: 0, flag, set })];
    assert_eq!(header(&flag(0x80, true)), 0x83);
    assert_eq!(header(&flag(0x80, false)), 0x03);
    assert_eq!(header(&flag(0x01, false)), 0x02);
    // No flag, or one on a row the table has not, writes what the value holds.
    assert_eq!(header(&[]), 0x03);
    assert_eq!(
        header(&[
            None,
            Some(SetFlag {
                row: 9,
                flag: 0x80,
                set: true
            })
        ]),
        0x03
    );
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

/// A sender's parts of a list of `Named`, each entry the parts of its own
/// table, as a parts table holds a list (docs/adr/0180, D5).
#[repr(C)]
struct ShelfParts<'a> {
    items: FrameSlice<'a, NamedParts<'a>>,
}

const SHELF_PARTS_ROWS: [CodecRow; 2] = [
    CodecRow::new(0, carried(1))
        .keeping(0)
        .deriving(&ITEM_COUNT),
    CodecRow::new(
        offset_of!(ShelfParts<'static>, items),
        Form::List {
            entry: &NAMED_PARTS,
            count: kept(0),
            bound: Bound::most(4),
            held: <FrameSlice<'static, NamedParts<'static>> as StatedContainer>::HELD,
            inputs: &[],
        },
    ),
];
const SHELF_PARTS: CodecTable = CodecTable::new(
    TableKey {
        document: DOCUMENT,
        codec: "Shelf",
        form: TableForm::Parts,
    },
    size_of::<ShelfParts<'static>>(),
    align_of::<ShelfParts<'static>>(),
    &SHELF_PARTS_ROWS,
);
impl Sealed for ShelfParts<'_> {}
// SAFETY: as `laid_out!`'s.
unsafe impl TableType for ShelfParts<'_> {
    const TABLE: &'static CodecTable = &SHELF_PARTS;
}

/// The parts of a `Named` whose byte string is `data` and whose text is
/// `name`.
fn shelf_entry<'a>(data: &'a [FrameBytes<'a>], name: &'a str) -> NamedParts<'a> {
    NamedParts {
        data: crate::bounded::Bounded::new(FrameRun::new(data)).expect("at most eight bytes"),
        name: FrameText::new(name),
    }
}

// An entry deep in a list whose encode refuses it (its text below the fewest
// its bound admits) is refused before the list's count or any entry before it
// reaches the sink: the sink holds what it held before the call, the bytes a
// caller wrote into it first included, and the count refuses as the write
// does (docs/adr/0065). The same list with that entry's text admitted is
// written whole.
#[test]
fn an_entry_refused_deep_in_a_list_leaves_the_sink_as_it_was() {
    let data = [FrameBytes::new(&[0xAA])];
    let refusing = [
        shelf_entry(&data, "hi"),
        shelf_entry(&data, "hi"),
        shelf_entry(&data, ""),
    ];
    let refused_parts = ShelfParts {
        items: FrameSlice::new(&refusing),
    };
    let mut room = [0xEE_u8; 32];
    let mut sink = SliceSink::new(&mut room);
    sink.write_u8(0x5A).expect("room for the caller's byte");
    sink.write_u8(0xA5).expect("room for the caller's byte");
    assert_eq!(
        write(&refused_parts, &mut sink),
        Err(CodecError::LengthOutOfRange)
    );
    assert_eq!(
        sink.position(),
        2,
        "a refused value moves the sink past the caller's bytes"
    );
    assert_eq!(room[..2], [0x5A, 0xA5], "the caller's bytes are kept");
    assert!(
        room[2..].iter().all(|byte| *byte == 0xEE),
        "a refused value writes into the sink: {room:02x?}"
    );
    assert_eq!(
        measure(&refused_parts),
        Err(CodecError::LengthOutOfRange),
        "the count refuses as the write does"
    );
    #[cfg(feature = "alloc")]
    {
        let mut held = alloc::vec![0x5A_u8, 0xA5];
        let refusal = write(&refused_parts, &mut crate::codec::VecSink::new(&mut held));
        assert_eq!(refusal, Err(CodecError::LengthOutOfRange));
        assert_eq!(held, [0x5A, 0xA5], "a refused value grows the vector");
    }

    let admitted = [
        shelf_entry(&data, "hi"),
        shelf_entry(&data, "hi"),
        shelf_entry(&data, "h"),
    ];
    let parts = ShelfParts {
        items: FrameSlice::new(&admitted),
    };
    round_trips(
        &parts,
        &[
            3, 1, 0xAA, 2, b'h', b'i', 1, 0xAA, 2, b'h', b'i', 1, 0xAA, 1, b'h',
        ],
    );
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
    assert_eq!(erased.put_bytes(&[1, 2]), Err(SinkRefused));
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

// ── chains ──────────────────────────────────────────────────────────────────

/// An entry of a chain: a header whose high bit says another entry follows,
/// whose bit 6 marks the entry mandatory and whose low six bits are its
/// identity, and a value.
#[repr(C)]
#[derive(Debug, Clone, PartialEq)]
struct Ext {
    header: u8,
    value: u8,
}

const EXT_ROWS: [CodecRow; 2] = [
    CodecRow::new(offset_of!(Ext, header), fixed(1, Order::Big, u8::SCALAR)),
    CodecRow::new(offset_of!(Ext, value), fixed(1, Order::Big, u8::SCALAR)),
];
const EXT: CodecTable =
    CodecTable::new(owned("Ext"), size_of::<Ext>(), align_of::<Ext>(), &EXT_ROWS);
laid_out!(Ext, EXT);

const EXTS_SITE: ChainSite = ChainSite {
    codec: "Exts",
    field: "exts",
};

/// A chain closed by its entries' high bit, three entries deep, whose carrier
/// is the entry's header.
const EXTS_SCAN: ChainScanTable = ChainScanTable::new(
    ChainTable::new(ChainEnd::Flag, Some(3), Span::range(7, 1), &[], 0),
    0,
);

/// What the chain admits: the identity 1 once, the identity 2 as often as it
/// comes, neither marked mandatory, and no other identity marked mandatory.
/// An identity is the low seven bits of the header, the mark, bit 6, among
/// them (docs/adr/0199, amendment of 2026-12-10).
const EXTS_ADMIT: ChainAdmit = ChainAdmit::new(
    &[(1, Repeat::Refuse), (2, Repeat::Last)],
    Span::range(0, 7),
    Span::range(6, 1),
);

/// A chain held in fewer entries than its depth, and a byte after it.
#[repr(C)]
#[derive(Debug, PartialEq)]
struct Exts {
    exts: BoundedList<Ext, 2, Inline>,
    tail: u8,
}

const EXTS_ROWS: [CodecRow; 2] = [
    CodecRow::new(
        offset_of!(Exts, exts),
        Form::Chain {
            scan: &EXTS_SCAN,
            site: &EXTS_SITE,
            admit: None,
            kept: None,
            entry: &EXT,
            held: <BoundedList<Ext, 2, Inline> as StatedContainer>::HELD,
        },
    ),
    CodecRow::new(offset_of!(Exts, tail), fixed(1, Order::Big, u8::SCALAR)),
];
const EXTS: CodecTable = CodecTable::new(
    owned("Exts"),
    size_of::<Exts>(),
    align_of::<Exts>(),
    &EXTS_ROWS,
);
laid_out!(Exts, EXTS);

/// The chain of `entries` and the byte `tail`.
fn exts(entries: &[Ext], tail: u8) -> Exts {
    Exts {
        exts: BoundedList::from_slice(entries).expect("at most two"),
        tail,
    }
}

/// The entry of `header` and `value`.
const fn ext(header: u8, value: u8) -> Ext {
    Ext { header, value }
}

/// Two entries, the first saying another follows, and the byte after them.
const EXTS_FRAME: [u8; 5] = [0x81, 0x10, 0x02, 0x20, 0xAA];

// A chain is read while its entries' flag says another follows, the field
// after it read where the last entry ends, and written back as it was read.
#[test]
fn a_chain_is_read_while_its_flag_says_another_follows_and_written_back() {
    let mut reader = SceReader::new(&EXTS_FRAME);
    let value: Exts = read(&mut reader);
    assert_eq!(reader.verdict(), Ok(()));
    assert_eq!(value, exts(&[ext(0x81, 0x10), ext(0x02, 0x20)], 0xAA));
    round_trips(&value, &EXTS_FRAME);
    assert_eq!(EXTS.least_bytes(), 2 + 1, "a chain is one entry or more");
    assert_eq!(EXTS.depth(), 2);
}

// The encode sets the flag on each entry but the last and clears it on the
// last, whatever the entries hold.
#[test]
fn a_chains_encode_sets_its_flag_on_each_entry_but_the_last() {
    round_trips(
        &exts(&[ext(0x01, 0x10), ext(0x82, 0x20)], 0xAA),
        &EXTS_FRAME,
    );
    round_trips(&exts(&[ext(0x82, 0x20)], 0xAA), &[0x02, 0x20, 0xAA]);
}

// A chain past its depth is refused, one past what its storage holds read in
// the walker's frame with the capacity noted, and one cut inside an entry
// refused with the entries before it kept.
#[test]
fn a_chain_past_its_depth_its_storage_or_its_frame_is_refused() {
    let mut reader = SceReader::new(&[0x81, 1, 0x81, 2, 0x81, 3, 0x01, 4, 0xAA]);
    let value: Exts = read(&mut reader);
    assert_eq!(reader.verdict(), Err(CodecError::TooManyElements));
    assert_eq!(value.exts.len(), 2);

    let mut reader = SceReader::new(&[0x81, 1, 0x81, 2, 0x01, 3, 0xAA]);
    let value: Exts = read(&mut reader);
    assert_eq!(reader.verdict(), Err(CodecError::CapacityExceeded));
    assert_eq!(reader.remaining(), 0);
    assert_eq!(value, exts(&[ext(0x81, 1), ext(0x81, 2)], 0xAA));

    let mut reader = SceReader::new(&[0x81, 0x10]);
    let value: Exts = read(&mut reader);
    assert_eq!(reader.verdict(), Err(CodecError::NeedMoreBytes));
    assert_eq!(value.exts.as_slice(), &[ext(0x81, 0x10)]);
}

// A chain closed by an entry flag is one entry or more: an empty one is not
// written.
#[test]
fn an_empty_chain_closed_by_a_flag_is_not_written() {
    assert_eq!(refused(&exts(&[], 0xAA)), CodecError::LengthOutOfRange);
}

/// A chain one entry deep.
const ONE_SCAN: ChainScanTable = ChainScanTable::new(
    ChainTable::new(ChainEnd::Flag, Some(1), Span::range(7, 1), &[], 0),
    0,
);

#[repr(C)]
#[derive(Debug, PartialEq)]
struct Single {
    exts: BoundedList<Ext, 2, Inline>,
}

const SINGLE_ROWS: [CodecRow; 1] = [CodecRow::new(
    offset_of!(Single, exts),
    Form::Chain {
        scan: &ONE_SCAN,
        site: &EXTS_SITE,
        admit: None,
        kept: None,
        entry: &EXT,
        held: <BoundedList<Ext, 2, Inline> as StatedContainer>::HELD,
    },
)];
const SINGLE: CodecTable = CodecTable::new(
    owned("Single"),
    size_of::<Single>(),
    align_of::<Single>(),
    &SINGLE_ROWS,
);
laid_out!(Single, SINGLE);

// The encode refuses a chain past its depth, before any byte; the read
// refuses an entry that says another follows past it.
#[test]
fn a_chain_past_its_depth_is_not_written() {
    let two = Single {
        exts: BoundedList::from_slice(&[ext(1, 1), ext(2, 2)]).expect("two fit two"),
    };
    assert_eq!(refused(&two), CodecError::TooManyElements);

    let mut reader = SceReader::new(&[0x81, 1, 0x01, 2]);
    let value: Single = read(&mut reader);
    assert_eq!(reader.verdict(), Err(CodecError::TooManyElements));
    assert_eq!(value.exts.as_slice(), &[ext(0x81, 1)]);
}

/// A typed hook that refuses an entry whose value is nine, and counts what it
/// is shown.
struct RefuseValueNine {
    shown: u8,
}

impl<'f> ChainHook<'f, Ext> for RefuseValueNine {
    fn entry(&mut self, site: ChainSite, entry: &Ext, bytes: &'f [u8]) -> Result<(), EntryRefused> {
        assert_eq!(site, EXTS_SITE);
        assert_eq!(bytes, &[entry.header, entry.value]);
        self.shown += 1;
        if entry.value == 9 {
            Err(EntryRefused)
        } else {
            Ok(())
        }
    }
}

// Each entry of a chain is shown to the read's hook with the bytes it was read
// from; an entry the hook refuses refuses the frame, and is not kept.
#[test]
fn a_chains_entries_are_shown_to_the_hook_which_may_refuse_one() {
    let mut typed = RefuseValueNine { shown: 0 };
    let mut hook = ChainHookOf::<_, Ext>::new(&mut typed);
    let mut reader = SceReader::new(&EXTS_FRAME);
    let value: Exts = read_hooked(&mut reader, &mut hook);
    assert_eq!(reader.verdict(), Ok(()));
    assert_eq!(value.exts.len(), 2);
    assert_eq!(typed.shown, 2);

    let mut typed = RefuseValueNine { shown: 0 };
    let mut hook = ChainHookOf::<_, Ext>::new(&mut typed);
    let mut reader = SceReader::new(&[0x81, 1, 0x02, 9, 0xAA]);
    let value: Exts = read_hooked(&mut reader, &mut hook);
    assert_eq!(reader.verdict(), Err(CodecError::ChainEntryRefused));
    assert_eq!(value.exts.as_slice(), &[ext(0x81, 1)]);
    assert_eq!(typed.shown, 2);
}

/// The chain of [`Exts`] stating what it admits.
#[repr(C)]
#[derive(Debug, PartialEq)]
struct Judged {
    exts: BoundedList<Ext, 2, Inline>,
    tail: u8,
}

const JUDGED_ROWS: [CodecRow; 2] = [
    CodecRow::new(
        offset_of!(Judged, exts),
        Form::Chain {
            scan: &EXTS_SCAN,
            site: &EXTS_SITE,
            admit: Some(&EXTS_ADMIT),
            kept: None,
            entry: &EXT,
            held: <BoundedList<Ext, 2, Inline> as StatedContainer>::HELD,
        },
    ),
    CodecRow::new(offset_of!(Judged, tail), fixed(1, Order::Big, u8::SCALAR)),
];
const JUDGED: CodecTable = CodecTable::new(
    owned("Judged"),
    size_of::<Judged>(),
    align_of::<Judged>(),
    &JUDGED_ROWS,
);
laid_out!(Judged, JUDGED);

// The eager read of an owned value reads what the peer sent, as an observer
// does: what its chain admits is judged by a view's read alone.
#[test]
fn an_owned_chain_is_read_whatever_it_admits() {
    // An identity the chain does not know, marked mandatory.
    let frame = [0x81, 0x10, 0x45, 0x20, 0xAA];
    let mut reader = SceReader::new(&frame);
    let value: Judged = read(&mut reader);
    assert_eq!(reader.verdict(), Ok(()));
    assert_eq!(value.exts.as_slice(), &[ext(0x81, 0x10), ext(0x45, 0x20)]);
    round_trips(&value, &frame);
}

/// An entry of a chain a view reads, as [`Ext`].
#[repr(C)]
#[derive(Debug, Clone, PartialEq)]
struct Hop {
    header: u8,
    value: u8,
}

const HOP_ROWS: [CodecRow; 2] = [
    CodecRow::new(offset_of!(Hop, header), fixed(1, Order::Big, u8::SCALAR)),
    CodecRow::new(offset_of!(Hop, value), fixed(1, Order::Big, u8::SCALAR)),
];
const HOP: CodecTable = CodecTable::new(
    TableKey {
        document: DOCUMENT,
        codec: "Hop",
        form: TableForm::View,
    },
    size_of::<Hop>(),
    align_of::<Hop>(),
    &HOP_ROWS,
);
laid_out!(Hop, HOP);

/// The walk of a chain of [`Hop`]s, as a generated view's walk reads them.
struct HopWalk;

impl crate::view::ListWalk<0> for HopWalk {
    type Entry<'b> = Hop;

    fn read<'b>(reader: &mut SceReader<'b>, _args: &[u8; 0]) -> Hop {
        let header = reader.take_slice(1).first().copied().unwrap_or(0);
        let value = reader.take_slice(1).first().copied().unwrap_or(0);
        Hop { header, value }
    }

    fn advance(_entry: &Hop, _args: &mut [u8; 0]) {}
}

type HopChain<'f> = crate::view::ListView<'f, HopWalk, 0>;

/// A view of a chain that states what it admits, and a byte after it.
#[repr(C)]
#[derive(Debug, PartialEq)]
struct Hops<'f> {
    hops: HopChain<'f>,
    tail: u8,
}

const HOPS_ROWS: [CodecRow; 2] = [
    CodecRow::new(
        offset_of!(Hops<'static>, hops),
        Form::Chain {
            scan: &EXTS_SCAN,
            site: &EXTS_SITE,
            admit: Some(&EXTS_READING),
            kept: None,
            entry: &HOP,
            held: <HopChain<'static> as StatedContainer>::HELD,
        },
    ),
    CodecRow::new(
        offset_of!(Hops<'static>, tail),
        fixed(1, Order::Big, u8::SCALAR),
    ),
];
const HOPS: CodecTable = CodecTable::new(
    TableKey {
        document: DOCUMENT,
        codec: "Hops",
        form: TableForm::View,
    },
    size_of::<Hops<'static>>(),
    align_of::<Hops<'static>>(),
    &HOPS_ROWS,
);
impl Sealed for Hops<'_> {}
// SAFETY: as `laid_out!`'s.
unsafe impl TableType for Hops<'_> {
    const TABLE: &'static CodecTable = &HOPS;
}
// SAFETY: the chain's run borrows the frame of `'f`.
unsafe impl<'f> TableLayout<'f> for Hops<'f> {}

/// A typed hook of a view's chain that counts what it is shown.
struct CountHops {
    shown: u8,
}

impl<'f> ChainHook<'f, Hop> for CountHops {
    fn entry(
        &mut self,
        _site: ChainSite,
        _entry: &Hop,
        _bytes: &'f [u8],
    ) -> Result<(), EntryRefused> {
        self.shown += 1;
        Ok(())
    }
}

/// The view `V` read through `reader` with a hook that counts what it is
/// shown, its verdict and the count.
fn hops_through<'f, V: TableLayout<'f>>(
    reader: &mut SceReader<'f>,
) -> (V, Result<(), CodecError>, u8) {
    let mut typed = CountHops { shown: 0 };
    let mut hook = ChainHookOf::<_, Hop>::new(&mut typed);
    let view: V = read_hooked(reader, &mut hook);
    (view, reader.verdict(), typed.shown)
}

/// [`hops_through`] of `frame`, a participant's read by the set every document
/// states.
fn hops_read<'f, V: TableLayout<'f>>(frame: &'f [u8]) -> (V, Result<(), CodecError>, u8) {
    hops_through(&mut SceReader::new(frame))
}

/// [`hops_read`] for an observer, which judges nothing.
fn hops_observed<'f, V: TableLayout<'f>>(frame: &'f [u8]) -> (V, Result<(), CodecError>, u8) {
    hops_through(&mut SceReader::new(frame).observing())
}

// A view's read judges each entry of a chain by what the chain admits before its
// hook is shown it: an identity it does not know is read past and counted,
// unshown; one marked mandatory, or a second of an identity it refuses twice,
// refuses the frame. The hook of an observer's read is shown every entry.
#[test]
fn a_view_judges_its_chains_entries_by_what_the_chain_admits() {
    assert!(HOPS.decodable(), "a view's chain is read from a frame");
    assert!(!HOPS.owns(), "a view's chain owns nothing");

    let frame = [0x81, 0x10, 0x85, 0x20, 0x02, 0x30, 0xAA];
    let (view, verdict, shown) = hops_read::<Hops<'_>>(&frame);
    assert_eq!(verdict, Ok(()));
    assert_eq!(shown, 2, "the identity 5 is read past, unshown");
    assert_eq!(view.hops.len(), 3);
    assert_eq!(
        view.hops.get(1),
        Some(Hop {
            header: 0x85,
            value: 0x20
        })
    );
    assert_eq!(view.tail, 0xAA);
    round_trips(&view, &frame);

    let mandatory = [0x81, 0x10, 0x45, 0x20, 0xAA];
    let (view, verdict, shown) = hops_read::<Hops<'_>>(&mandatory);
    assert_eq!(verdict, Err(CodecError::ChainEntryRefused));
    assert_eq!((view.hops.len(), shown), (1, 1));

    let twice = [0x81, 0x10, 0x01, 0x20, 0xAA];
    let (_, verdict, _) = hops_read::<Hops<'_>>(&twice);
    assert_eq!(verdict, Err(CodecError::ChainEntryRefused));

    let (view, verdict, shown) = hops_observed::<Hops<'_>>(&mandatory);
    assert_eq!(verdict, Ok(()));
    assert_eq!((view.hops.len(), shown), (2, 2));
}

/// The set that reads past an unknown mandatory entry (docs/adr/0199, D1).
static READ_PAST: AdmissionSet = AdmissionSet {
    refuse_unknown_mandatory: false,
    ..AdmissionSet::DOCUMENT
};

// A view's table judges a chain by the set its reader carries, and records the
// entry the set refuses there with the chain it is of (docs/adr/0229, D2), as a
// printed scan does. Turns red where the walker judges by another set than the
// reader's or drops the entry refused.
#[test]
fn a_views_table_judges_by_the_set_its_reader_carries_and_records_the_refusal_there() {
    let mandatory = [0x81, 0x10, 0x45, 0x20, 0xAA];

    let mut reader = SceReader::new(&mandatory);
    let (view, verdict, _) = hops_through::<Hops<'_>>(&mut reader);
    assert_eq!(verdict, Err(CodecError::ChainEntryRefused));
    assert_eq!(view.hops.len(), 1);
    assert_eq!(
        reader.refused(),
        Some((
            EXTS_SITE,
            RefusedEntry {
                identity: 0x45,
                mandatory: true,
                why: Refusal::UnknownMandatory,
            }
        ))
    );

    let mut reader = SceReader::new(&mandatory).admitting(&READ_PAST);
    let (view, verdict, shown) = hops_through::<Hops<'_>>(&mut reader);
    assert_eq!(verdict, Ok(()));
    assert_eq!(
        view.hops.len(),
        2,
        "the identity 5 is read past and counted"
    );
    assert_eq!(shown, 1, "and not shown");
    assert_eq!(reader.refused(), None);
}

/// The reads of a body by [`HopValueWalk`], which one test alone reads by.
static HOP_BODY_READS: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);

/// The walk of the body of a [`Hop`] of identity 1, its value byte, each read
/// counted in [`HOP_BODY_READS`]: a value of 0x7F is refused.
struct HopValueWalk;

impl crate::view::ListWalk<0> for HopValueWalk {
    type Entry<'b> = u8;

    fn read<'b>(reader: &mut SceReader<'b>, _args: &[u8; 0]) -> u8 {
        HOP_BODY_READS.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
        let value = reader.take_slice(1).first().copied().unwrap_or(0);
        if value == 0x7F {
            reader.fail(CodecError::UndeclaredEnumValue);
        }
        value
    }

    fn advance(_entry: &u8, _args: &mut [u8; 0]) {}
}

/// The bodies of the chains over [`Hop`], past each entry's header, as the
/// generated bodies of an entry codec read them: [`HopValueWalk`] at the
/// number 0, which the chain of [`Hops`] reads identity 1, of rank 0, by,
/// and identity 2 by none: its table holds those numbers from 0
/// ([`EXTS_READING`]).
enum HopBodies {}

impl ChainBodies for HopBodies {
    const CODECS: &'static [&'static str] = &["hop_value"];
    const NUMBERS: &'static [u8] = &[0, NO_PLACE];

    type Keeps<'n, 'f: 'n> = ();

    fn judge<'n, 'f: 'n>(
        number: u8,
        reader: &mut SceReader<'f>,
        _place: Option<&mut KeptPlaceOf<'n, 'f, Self>>,
    ) -> bool {
        match number {
            0 => judge_known_body::<HopValueWalk>(reader),
            _ => false,
        }
    }
}

impl<'f, H: ?Sized + BodyHook<'f, u8>> ChainBodiesShown<'f, H> for HopBodies {
    const SHOWN: bool = H::SHOWS;

    fn read<'n>(
        reader: &mut SceReader<'f>,
        hook: &mut H,
        entry_of: (&'static ChainSite, u64),
        number: u8,
        body: &'f [u8],
        refuse_unread: bool,
        _place: Option<&mut KeptPlaceOf<'n, 'f, Self>>,
    ) -> Result<(), RefusedFor>
    where
        'f: 'n,
    {
        match number {
            0 => read_known_body::<HopValueWalk>(body, refuse_unread)
                .map(|view| show_body(reader, hook, entry_of, &view, body)),
            _ => Ok(()),
        }
    }
}

/// What the chain of [`Hops`] admits ([`EXTS_ADMIT`]), the body of each rank
/// read at the number [`HopBodies`]'s table holds for it from 0, each body
/// one byte past its entry's header.
const EXTS_READING: ChainAdmit = EXTS_ADMIT.reading(0, 1);

/// A typed hook of a view's chain that keeps what it is shown, in order: each
/// body's identity and view, and each entry's header.
#[derive(Default)]
struct HopShows {
    shown: heapless::Vec<(u8, u8), 8>,
}

impl<'f> ChainHook<'f, Hop> for HopShows {
    fn entry(
        &mut self,
        _site: ChainSite,
        entry: &Hop,
        _bytes: &'f [u8],
    ) -> Result<(), EntryRefused> {
        let _ = self.shown.push((b'e', entry.header));
        Ok(())
    }
}

impl<'f> BodyHook<'f, u8> for HopShows {
    const SHOWS: bool = true;

    fn body(
        &mut self,
        site: ChainSite,
        id: u64,
        body: &u8,
        bytes: &'f [u8],
    ) -> Result<(), EntryRefused> {
        assert_eq!((site, bytes), (EXTS_SITE, core::slice::from_ref(body)));
        let _ = self.shown.push((b'b', u8::try_from(id).unwrap_or(u8::MAX)));
        let _ = self.shown.push((b'v', *body));
        Ok(())
    }
}

/// A typed hook of a view's chain that keeps the header of each entry it is
/// shown and looks at no body: its bodies are judged without it.
#[derive(Default)]
struct HopHeaders {
    shown: heapless::Vec<u8, 8>,
}

impl<'f> ChainHook<'f, Hop> for HopHeaders {
    fn entry(
        &mut self,
        _site: ChainSite,
        entry: &Hop,
        _bytes: &'f [u8],
    ) -> Result<(), EntryRefused> {
        let _ = self.shown.push(entry.header);
        Ok(())
    }
}

impl<'f> BodyHook<'f, u8> for HopHeaders {
    const SHOWS: bool = false;
}

/// The view [`Hops`] read by `reader` with the typed hook `typed`, its chain's
/// bodies read by [`HopBodies`]: the verdict, the entry refused, the hook and
/// how many bodies were read.
fn hops_with_bodies_to<T>(
    reader: &mut SceReader<'_>,
    mut typed: T,
) -> (Result<(), CodecError>, Option<Refusal>, T, u32)
where
    T: for<'f> ChainHook<'f, Hop> + for<'f> BodyHook<'f, u8>,
{
    use core::sync::atomic::Ordering;
    HOP_BODY_READS.store(0, Ordering::Relaxed);
    let mut hook = ChainHookOf::<_, Hop>::new(&mut typed).reading::<HopBodies>();
    let _view: Hops<'_> = read_hooked(reader, &mut hook);
    let refused = reader.refused().map(|(_, refused)| refused.why);
    (
        reader.verdict(),
        refused,
        typed,
        HOP_BODY_READS.load(Ordering::Relaxed),
    )
}

/// [`hops_with_bodies_to`] a [`HopShows`], which looks at each body.
fn hops_with_bodies(
    reader: &mut SceReader<'_>,
) -> (Result<(), CodecError>, Option<Refusal>, HopShows, u32) {
    hops_with_bodies_to(reader, HopShows::default())
}

// docs/adr/0225, D7, amendment of 2026-12-20: a view's table reads the body of
// each entry of a known identity a codec reads once, by its hook's read of the
// chain's bodies, which judges it, and shows that read's view to the hook
// before the entry; a body its codec refuses is the entry's refusal; an
// observer's read reads none. Turns red where the walker of a table's chain
// leaves the body unread, reads it twice, or shows the hook another view than
// the one it judged.
#[test]
fn a_views_table_reads_each_known_body_once_and_shows_its_view_to_the_hook() {
    let frame = [0x81, 0x10, 0x02, 0x30, 0xAA];
    let (verdict, refused, typed, reads) = hops_with_bodies(&mut SceReader::new(&frame));
    assert_eq!((verdict, refused, reads), (Ok(()), None, 1));
    assert_eq!(
        typed.shown.as_slice(),
        &[(b'b', 1), (b'v', 0x10), (b'e', 0x81), (b'e', 0x02)][..]
    );

    let malformed = [0x81, 0x7F, 0x02, 0x30, 0xAA];
    let (verdict, refused, typed, reads) = hops_with_bodies(&mut SceReader::new(&malformed));
    assert_eq!(
        (verdict, refused, reads),
        (
            Err(CodecError::ChainEntryRefused),
            Some(Refusal::MalformedBody(CodecError::UndeclaredEnumValue)),
            1
        )
    );
    assert!(typed.shown.is_empty());

    let (verdict, refused, typed, reads) =
        hops_with_bodies(&mut SceReader::new(&malformed).observing());
    assert_eq!((verdict, refused, reads), (Ok(()), None, 0));
    assert_eq!(typed.shown.as_slice(), &[(b'e', 0x81), (b'e', 0x02)][..]);

    // docs/adr/0225, D7, fifth amendment: a hook that looks at no body has
    // each body judged once all the same, and refused alike, without it.
    // Turns red where the table's body step reads no body for such a hook, or
    // drops the refusal of its judgement.
    let (verdict, refused, headers, reads) =
        hops_with_bodies_to(&mut SceReader::new(&frame), HopHeaders::default());
    assert_eq!((verdict, refused, reads), (Ok(()), None, 1));
    assert_eq!(headers.shown.as_slice(), &[0x81, 0x02][..]);
    let (verdict, refused, headers, reads) =
        hops_with_bodies_to(&mut SceReader::new(&malformed), HopHeaders::default());
    assert_eq!(
        (verdict, refused, reads),
        (
            Err(CodecError::ChainEntryRefused),
            Some(Refusal::MalformedBody(CodecError::UndeclaredEnumValue)),
            1
        )
    );
    assert!(headers.shown.is_empty());
}

/// A view of the chain of [`Hops`] that keeps the entry of each identity it
/// knows in a field of its own (docs/adr/0180, D6).
#[repr(C)]
#[derive(Debug, PartialEq)]
struct KeptHops<'f> {
    hops: HopChain<'f>,
    tail: u8,
    one: Maybe<Hop>,
    two: Maybe<Hop>,
}

/// The fields [`KeptHops`] keeps entries in.
const KEPT_HOPS_FIELDS: &[KeptEntry] = &[
    KeptEntry {
        at: offset_of!(KeptHops<'static>, one),
        value_at: Maybe::<Hop>::VALUE_OFFSET,
    },
    KeptEntry {
        at: offset_of!(KeptHops<'static>, two),
        value_at: Maybe::<Hop>::VALUE_OFFSET,
    },
];

/// Where [`KeptHops`] keeps the last entry of each identity its chain knows.
const KEPT_HOPS_PLACES: &KeptPlaces = &KeptPlaces {
    slot_of: &const { EXTS_ADMIT.kept_by_rank::<2>(&[(1, 0), (2, 1)]) },
    places: KEPT_HOPS_FIELDS,
};

const KEPT_HOPS_ROWS: [CodecRow; 2] = [
    CodecRow::new(
        offset_of!(KeptHops<'static>, hops),
        Form::Chain {
            scan: &EXTS_SCAN,
            site: &EXTS_SITE,
            admit: Some(&EXTS_ADMIT),
            kept: Some(KEPT_HOPS_PLACES),
            entry: &HOP,
            held: <HopChain<'static> as StatedContainer>::HELD,
        },
    ),
    CodecRow::new(
        offset_of!(KeptHops<'static>, tail),
        fixed(1, Order::Big, u8::SCALAR),
    ),
];
const KEPT_HOPS: CodecTable = CodecTable::new(
    TableKey {
        document: DOCUMENT,
        codec: "KeptHops",
        form: TableForm::View,
    },
    size_of::<KeptHops<'static>>(),
    align_of::<KeptHops<'static>>(),
    &KEPT_HOPS_ROWS,
);
impl Sealed for KeptHops<'_> {}
// SAFETY: as `laid_out!`'s; the kept fields are no row's, each a `Maybe` of
// the entry the admission places at its offset.
unsafe impl TableType for KeptHops<'_> {
    const TABLE: &'static CodecTable = &KEPT_HOPS;
}
// SAFETY: the chain's run borrows the frame of `'f`.
unsafe impl<'f> TableLayout<'f> for KeptHops<'f> {}

/// The rows of [`KeptHops`] but for the chain's admission `admit` and the
/// places `kept` its view keeps entries in.
macro_rules! kept_hops_rows {
    ($admit:expr, $kept:expr) => {
        [
            CodecRow::new(
                offset_of!(KeptHops<'static>, hops),
                Form::Chain {
                    scan: &EXTS_SCAN,
                    site: &EXTS_SITE,
                    admit: $admit,
                    kept: $kept,
                    entry: &HOP,
                    held: <HopChain<'static> as StatedContainer>::HELD,
                },
            ),
            CodecRow::new(
                offset_of!(KeptHops<'static>, tail),
                fixed(1, Order::Big, u8::SCALAR),
            ),
        ]
    };
}

/// The table of [`KeptHops`] of the rows `rows`.
fn kept_hops_table(rows: &'static [CodecRow]) -> CodecTable {
    CodecTable::new(
        TableKey {
            document: DOCUMENT,
            codec: "KeptHops",
            form: TableForm::View,
        },
        size_of::<KeptHops<'static>>(),
        align_of::<KeptHops<'static>>(),
        rows,
    )
}

// docs/adr/0180, D6: a view keeps the entry of an identity by the rank its
// chain's admission answers, so a table whose chain's row holds a slot for
// another count of identities does not compile. The places are the row's and
// no part of the admission (docs/adr/0229, D8), which the table checks them
// against.
#[test]
#[should_panic(expected = "a chain keeps its entries by the rank of each identity it states")]
fn a_view_that_keeps_by_another_count_of_identities_than_its_chain_states_is_refused() {
    const ONE_RANK: &KeptPlaces = &KeptPlaces {
        slot_of: &[0],
        places: KEPT_HOPS_FIELDS,
    };
    const ROWS: [CodecRow; 2] = kept_hops_rows!(Some(&EXTS_ADMIT), Some(ONE_RANK));
    let _ = kept_hops_table(&ROWS);
}

// A slot names one of the view's fields, or none.
#[test]
#[should_panic(expected = "a chain keeps an identity in one of its view's fields")]
fn a_view_that_keeps_an_identity_past_its_fields_is_refused() {
    const PAST: &KeptPlaces = &KeptPlaces {
        slot_of: &[0, 2],
        places: KEPT_HOPS_FIELDS,
    };
    const ROWS: [CodecRow; 2] = kept_hops_rows!(Some(&EXTS_ADMIT), Some(PAST));
    let _ = kept_hops_table(&ROWS);
}

// A chain keeps entries by identity only where it states its admission, whose
// identities they are.
#[test]
#[should_panic(
    expected = "a chain keeps the entry of an identity only where it states its admission"
)]
fn a_view_that_keeps_an_entry_of_a_chain_that_states_no_admission_is_refused() {
    const ROWS: [CodecRow; 2] = kept_hops_rows!(None, Some(KEPT_HOPS_PLACES));
    let _ = kept_hops_table(&ROWS);
}

// Each field keeps the entries of one identity.
#[test]
#[should_panic(expected = "a chain keeps the entries of one identity in each field")]
fn a_view_that_keeps_two_identities_in_one_field_is_refused() {
    const SHARED: &KeptPlaces = &KeptPlaces {
        slot_of: &[0, 0],
        places: KEPT_HOPS_FIELDS,
    };
    const ROWS: [CodecRow; 2] = kept_hops_rows!(Some(&EXTS_ADMIT), Some(SHARED));
    let _ = kept_hops_table(&ROWS);
}

/// The entry of `header` and `value` a view keeps.
const fn hop(header: u8, value: u8) -> Hop {
    Hop { header, value }
}

// A view keeps the last entry of each identity its chain names read whole,
// whichever hook reads it: none where the chain holds none, and nothing of a
// frame that refuses a second entry of an identity read once. The write of the
// view writes the chain, not what it keeps.
#[test]
fn a_view_keeps_the_last_entry_of_each_identity_its_chain_names() {
    let frame = [0x82, 0x10, 0x81, 0x20, 0x02, 0x30, 0xAA];
    let (view, verdict, shown) = hops_read::<KeptHops<'_>>(&frame);
    assert_eq!(verdict, Ok(()));
    assert_eq!(shown, 3);
    assert_eq!(view.one.as_option(), Some(&hop(0x81, 0x20)));
    assert_eq!(view.two.as_option(), Some(&hop(0x02, 0x30)));
    assert_eq!(view.tail, 0xAA);
    round_trips(&view, &frame);

    // An identity the chain does not hold is kept as none; one it reads past,
    // unknown, is kept nowhere.
    let frame = [0x85, 0x10, 0x02, 0x20, 0xAA];
    let (view, verdict, _) = hops_read::<KeptHops<'_>>(&frame);
    assert_eq!(verdict, Ok(()));
    assert_eq!(view.one.as_option(), None);
    assert_eq!(view.two.as_option(), Some(&hop(0x02, 0x20)));

    // An observer reads the second entry of the identity refused twice, and
    // keeps the last.
    let twice = [0x81, 0x10, 0x01, 0x20, 0xAA];
    let (view, verdict, _) = hops_observed::<KeptHops<'_>>(&twice);
    assert_eq!(verdict, Ok(()));
    assert_eq!(view.one.as_option(), Some(&hop(0x01, 0x20)));
    assert_eq!(view.two.as_option(), None);
    let (_, verdict, _) = hops_read::<KeptHops<'_>>(&twice);
    assert_eq!(verdict, Err(CodecError::ChainEntryRefused));
}

/// [`EXTS_ADMIT`] in a build without the feature its identity 2 is stated
/// under (docs/adr/0199, D3).
const EXTS_LACKING: ChainAdmit = EXTS_ADMIT.lacking(&[2]);

/// [`KeptHops`] in that build: the same fields, the places of both stated in
/// every build.
#[repr(transparent)]
#[derive(Debug, PartialEq)]
struct KeptHopsLacking<'f>(KeptHops<'f>);

/// Where it keeps entries: as [`KEPT_HOPS_PLACES`] states, by the admission
/// the build makes.
const LACKING_PLACES: &KeptPlaces = &KeptPlaces {
    slot_of: &const { EXTS_LACKING.kept_by_rank::<2>(&[(1, 0), (2, 1)]) },
    places: KEPT_HOPS_FIELDS,
};
const LACKING_ROWS: [CodecRow; 2] = kept_hops_rows!(Some(&EXTS_LACKING), Some(LACKING_PLACES));
const LACKING_HOPS: CodecTable = CodecTable::new(
    TableKey {
        document: DOCUMENT,
        codec: "KeptHopsLacking",
        form: TableForm::View,
    },
    size_of::<KeptHopsLacking<'static>>(),
    align_of::<KeptHopsLacking<'static>>(),
    &LACKING_ROWS,
);
impl Sealed for KeptHopsLacking<'_> {}
// SAFETY: as [`KeptHops`]'s, whose layout this transparent type has.
unsafe impl TableType for KeptHopsLacking<'_> {
    const TABLE: &'static CodecTable = &LACKING_HOPS;
}
// SAFETY: the chain's run borrows the frame of `'f`.
unsafe impl<'f> TableLayout<'f> for KeptHopsLacking<'f> {}

// A build that leaves an identity out keeps its field none whatever the frame
// holds, the field written as every other, and the others kept as before
// (docs/adr/0229, D8, amendment of 2026-12-17). It turns red where the walker
// keeps by the identity rather than by the slot of its rank, or where
// `decode` clears no field of an identity the build leaves out.
#[test]
fn a_view_keeps_no_entry_of_an_identity_its_build_leaves_out() {
    let frame = [0x82, 0x10, 0x01, 0x20, 0xAA];
    let (view, verdict, shown) = hops_read::<KeptHopsLacking<'_>>(&frame);
    assert_eq!((verdict, shown), (Ok(()), 1));
    assert_eq!(view.0.one.as_option(), Some(&hop(0x01, 0x20)));
    assert_eq!(view.0.two.as_option(), None);
    let (view, verdict, shown) = hops_observed::<KeptHopsLacking<'_>>(&frame);
    assert_eq!((verdict, shown), (Ok(()), 2));
    assert_eq!(view.0.one.as_option(), Some(&hop(0x01, 0x20)));
    assert_eq!(view.0.two.as_option(), None);
}

/// A list of one tick or more a view reads, its first held apart.
type TickRun<'f> = crate::view::NonEmptyListView<'f, TickWalk, 0>;

/// A view of a count, one tick to three, and a tail.
#[repr(C)]
#[derive(Debug, PartialEq)]
struct Ticked<'f> {
    count: u8,
    ticks: TickRun<'f>,
    tail: u8,
}

const TICKED_COUNT: [Derivation; 1] = [Derivation {
    shift: 0,
    width: 8,
    from: DerivedFrom::Count(1),
}];
const TICKED_ROWS: [CodecRow; 3] = [
    CodecRow::new(
        offset_of!(Ticked<'static>, count),
        fixed(1, Order::Big, u8::SCALAR),
    )
    .keeping(0)
    .deriving(&TICKED_COUNT),
    CodecRow::new(
        offset_of!(Ticked<'static>, ticks),
        Form::List {
            entry: &TICK,
            count: kept(0),
            bound: Bound::new(1, 3),
            held: <TickRun<'static> as StatedContainer>::HELD,
            inputs: &[],
        },
    ),
    CodecRow::new(
        offset_of!(Ticked<'static>, tail),
        fixed(1, Order::Big, u8::SCALAR),
    ),
];
const TICKED: CodecTable = CodecTable::new(
    TableKey {
        document: DOCUMENT,
        codec: "Ticked",
        form: TableForm::View,
    },
    size_of::<Ticked<'static>>(),
    align_of::<Ticked<'static>>(),
    &TICKED_ROWS,
);
impl Sealed for Ticked<'_> {}
// SAFETY: as `laid_out!`'s.
unsafe impl TableType for Ticked<'_> {
    const TABLE: &'static CodecTable = &TICKED;
}
// SAFETY: the list's run borrows the frame of `'f`.
unsafe impl<'f> TableLayout<'f> for Ticked<'f> {}

// A list of one entry or more a view reads holds its first entry in place and
// the list after it as the frame's bytes past it, and is written back as the
// bytes it was read from; a count of none, or past its bound, is refused.
#[test]
fn a_list_of_one_entry_or_more_a_view_reads_holds_its_first_apart() {
    assert_eq!(
        <TickRun<'static> as StatedContainer>::HELD,
        Held::Headed {
            args: 0,
            first: core::alloc::Layout::new::<Tick>(),
        }
    );
    assert!(TICKED.decodable(), "a view's list is read from a frame");
    let frame = [2, 5, 6, 9];
    let mut reader = SceReader::new(&frame);
    let view: Ticked<'_> = read(&mut reader);
    assert_eq!(reader.verdict(), Ok(()));
    assert_eq!(view.ticks.len(), 2);
    assert_eq!(view.ticks.first(), &Tick { v: 5 });
    assert_eq!(view.ticks.get(1), Some(Tick { v: 6 }));
    assert_eq!(view.tail, 9);
    round_trips(&view, &frame);

    let mut reader = SceReader::new(&[1, 5, 9]);
    let view: Ticked<'_> = read(&mut reader);
    assert_eq!(reader.verdict(), Ok(()));
    assert_eq!(view.ticks.len(), 1);
    round_trips(&view, &[1, 5, 9]);

    let mut reader = SceReader::new(&[0, 9]);
    let view: Ticked<'_> = read(&mut reader);
    assert_eq!(reader.verdict(), Err(CodecError::NeedMoreBytes));
    assert_eq!(view.ticks.first(), &Tick { v: 0 });

    let mut reader = SceReader::new(&[2, 5]);
    let view: Ticked<'_> = read(&mut reader);
    assert_eq!(reader.verdict(), Err(CodecError::NeedMoreBytes));
    assert_eq!(view.ticks.len(), 1);

    let mut reader = SceReader::new(&[4, 1, 2, 3, 4, 9]);
    let _: Ticked<'_> = read(&mut reader);
    assert_eq!(reader.verdict(), Err(CodecError::TooManyElements));

    // A list after the first entry whose run lacks its count, which no scan
    // made, is refused by the write.
    let value = Ticked {
        count: 2,
        ticks: TickRun::scanned(Ticks::new(&[5], 2, []), Some(Tick { v: 5 }), 1)
            .expect("the first entry is kept"),
        tail: 9,
    };
    assert_eq!(refused(&value), CodecError::InconsistentSource);
}

/// A chain of one entry or more a view reads, its first held apart.
type HopRun<'f> = crate::view::NonEmptyListView<'f, HopWalk, 0>;

/// A view of a number, a chain of one entry or more that states what it
/// admits, and a byte after it.
#[repr(C)]
#[derive(Debug, PartialEq)]
struct Hopped<'f> {
    lead: u16,
    hops: HopRun<'f>,
    tail: u8,
}

const HOPPED_ROWS: [CodecRow; 3] = [
    CodecRow::new(
        offset_of!(Hopped<'static>, lead),
        fixed(2, Order::Big, u16::SCALAR),
    ),
    CodecRow::new(
        offset_of!(Hopped<'static>, hops),
        Form::Chain {
            scan: &EXTS_SCAN,
            site: &EXTS_SITE,
            admit: Some(&EXTS_ADMIT),
            kept: None,
            entry: &HOP,
            held: <HopRun<'static> as StatedContainer>::HELD,
        },
    ),
    CodecRow::new(
        offset_of!(Hopped<'static>, tail),
        fixed(1, Order::Big, u8::SCALAR),
    ),
];
const HOPPED: CodecTable = CodecTable::new(
    TableKey {
        document: DOCUMENT,
        codec: "Hopped",
        form: TableForm::View,
    },
    size_of::<Hopped<'static>>(),
    align_of::<Hopped<'static>>(),
    &HOPPED_ROWS,
);
impl Sealed for Hopped<'_> {}
// SAFETY: as `laid_out!`'s.
unsafe impl TableType for Hopped<'_> {
    const TABLE: &'static CodecTable = &HOPPED;
}
// SAFETY: the chain's run borrows the frame of `'f`.
unsafe impl<'f> TableLayout<'f> for Hopped<'f> {}

// A chain closed by a flag a view reads holds its first entry in place, judged
// by what the chain admits as each entry after it is, and is written back as
// the bytes it was read from, the flag set on each entry but the last. A frame
// refused before the chain reads no entry, its first the values a total read
// answers.
#[test]
fn a_chain_of_one_entry_or_more_a_view_reads_holds_its_first_apart() {
    let frame = [0, 7, 0x81, 0x10, 0x85, 0x20, 0x02, 0x30, 0xAA];
    let (view, verdict, shown) = hops_read::<Hopped<'_>>(&frame);
    assert_eq!(verdict, Ok(()));
    assert_eq!(shown, 2, "the identity 5 is read past, unshown");
    assert_eq!(view.hops.len(), 3);
    assert_eq!(
        view.hops.first(),
        &Hop {
            header: 0x81,
            value: 0x10
        }
    );
    assert_eq!(
        view.hops.get(2),
        Some(Hop {
            header: 0x02,
            value: 0x30
        })
    );
    assert_eq!(view.tail, 0xAA);
    round_trips(&view, &frame);

    let single = [0, 7, 0x01, 0x10, 0xAA];
    let (view, verdict, _) = hops_read::<Hopped<'_>>(&single);
    assert_eq!(verdict, Ok(()));
    assert_eq!(view.hops.len(), 1);
    round_trips(&view, &single);

    // The first entry, of an identity the chain does not know and marked
    // mandatory, is refused as any entry is.
    let (_, verdict, shown) = hops_read::<Hopped<'_>>(&[0, 7, 0x45, 0x20, 0xAA]);
    assert_eq!((verdict, shown), (Err(CodecError::ChainEntryRefused), 0));

    let (view, verdict, shown) = hops_read::<Hopped<'_>>(&[0]);
    assert_eq!(verdict, Err(CodecError::NeedMoreBytes));
    assert_eq!(shown, 0);
    assert_eq!(view.hops.len(), 1);
    assert_eq!(
        view.hops.first(),
        &Hop {
            header: 0,
            value: 0
        }
    );
}

// ── variants ────────────────────────────────────────────────────────────────

/// A body of two bytes.
#[repr(C)]
#[derive(Debug, Clone, PartialEq)]
struct Num {
    n: u16,
}

const NUM_ROWS: [CodecRow; 1] = [CodecRow::new(
    offset_of!(Num, n),
    fixed(2, Order::Big, u16::SCALAR),
)];
const NUM: CodecTable =
    CodecTable::new(owned("Num"), size_of::<Num>(), align_of::<Num>(), &NUM_ROWS);
laid_out!(Num, NUM);

/// A body of a byte, and a second one where the flag it is handed is set.
#[repr(C)]
#[derive(Debug, Clone, PartialEq)]
struct Pick {
    a: u8,
    b: Maybe<u8>,
}

const PICK_ROWS: [CodecRow; 2] = [
    CodecRow::new(offset_of!(Pick, a), fixed(1, Order::Big, u8::SCALAR)),
    CodecRow::new(offset_of!(Pick, b), fixed(1, Order::Big, u8::SCALAR)).gated(
        Gate::Set(Bits::range(Source::Input(0), 0, 1)),
        Maybe::<u8>::VALUE_OFFSET,
    ),
];
const PICK: CodecTable = CodecTable::new(
    owned("Pick"),
    size_of::<Pick>(),
    align_of::<Pick>(),
    &PICK_ROWS,
);
laid_out!(Pick, PICK);

/// A variant as generated code states it: an arm of each known tag, the arm
/// of the tag 3 left out of the build, and a default arm that keeps the tag.
#[repr(C, u8)]
#[derive(Debug, Clone, PartialEq)]
enum Choice {
    Num(Num) = 0,
    Pick(Pick) = 1,
    Other { tag: u8, body: Num } = 2,
}

/// The layout of [`Choice`] as `#[repr(C, u8)]` states it: its discriminant,
/// then a `#[repr(C)]` union of a `#[repr(C)]` struct of each arm's fields.
#[repr(C)]
#[allow(dead_code)]
struct ChoiceMirror {
    discriminant: u8,
    arms: ChoiceArms,
}

#[repr(C)]
#[allow(dead_code)]
union ChoiceArms {
    num: ManuallyDrop<Num>,
    pick: ManuallyDrop<Pick>,
    other: ManuallyDrop<ChoiceOther>,
}

#[repr(C)]
#[allow(dead_code)]
struct ChoiceOther {
    tag: u8,
    body: Num,
}

const ARMS_AT: usize = offset_of!(ChoiceMirror, arms);
const NUM_ARM: BuiltArm = BuiltArm {
    discriminant: 0,
    at: ARMS_AT,
    table: &NUM,
    inputs: &[],
};
/// The high bit of the number the tag is read from, the flag a [`Pick`] is
/// handed.
const PICK_FLAG: [Bits; 1] = [Bits::range(Source::Row(0), 7, 1)];
const PICK_ARM: BuiltArm = BuiltArm {
    discriminant: 1,
    at: ARMS_AT,
    table: &PICK,
    inputs: &PICK_FLAG,
};
const CHOICE_ARM_ROWS: [ArmRow; 3] = [
    ArmRow {
        tag: 1,
        body: ArmBody::Built(NUM_ARM),
    },
    ArmRow {
        tag: 2,
        body: ArmBody::Built(PICK_ARM),
    },
    ArmRow {
        tag: 3,
        body: ArmBody::NotBuilt,
    },
];
const CHOICE_ARMS: VariantRows = VariantRows::new(
    size_of::<Choice>(),
    align_of::<Choice>(),
    &CHOICE_ARM_ROWS,
    Otherwise::Kept {
        tag_at: ARMS_AT + offset_of!(ChoiceOther, tag),
        tag_bytes: 1,
        body: ArmBody::Built(BuiltArm {
            discriminant: 2,
            at: ARMS_AT + offset_of!(ChoiceOther, body),
            table: &NUM,
            inputs: &[],
        }),
    },
    Some(0),
);

/// A head whose bits 0 to 3 and 5 are the variant's tag, its bit 4 a hole the
/// tag leaves out and its bit 7 the flag the arm of the tag 2 is handed, and
/// the variant.
#[repr(C)]
#[derive(Debug, Clone, PartialEq)]
struct Chosen {
    head: u8,
    choice: Choice,
}

const CHOICE_TAG: [Derivation; 1] = [Derivation {
    shift: 0,
    width: 8,
    from: DerivedFrom::Tag(1),
}];
const CHOSEN_ROWS: [CodecRow; 2] = [
    CodecRow::new(offset_of!(Chosen, head), fixed(1, Order::Big, u8::SCALAR))
        .keeping(0)
        .deriving(&CHOICE_TAG),
    CodecRow::new(
        offset_of!(Chosen, choice),
        Form::Variant {
            tag: Bits {
                from: Source::Row(0),
                shift: 0,
                mask: 0x2F,
            },
            arms: &CHOICE_ARMS,
        },
    ),
];
const CHOSEN: CodecTable = CodecTable::new(
    owned("Chosen"),
    size_of::<Chosen>(),
    align_of::<Chosen>(),
    &CHOSEN_ROWS,
);
laid_out!(Chosen, CHOSEN);

/// The value `frame` reads as, held to be read whole.
fn chosen(frame: &[u8]) -> Chosen {
    let mut reader = SceReader::new(frame);
    let value: Chosen = read(&mut reader);
    assert_eq!(reader.verdict(), Ok(()));
    assert_eq!(reader.remaining(), 0);
    value
}

/// The parts a sender fills of a variant whose one arm is the parts of
/// `Named`, as a parts table states a variant (docs/adr/0180, D5).
#[repr(C, u8)]
#[allow(dead_code)]
enum NamedChoiceParts<'a> {
    Named(NamedParts<'a>) = 0,
}

#[repr(C)]
#[allow(dead_code)]
struct NamedChoiceMirror<'a> {
    discriminant: u8,
    arms: NamedChoiceArms<'a>,
}

#[repr(C)]
#[allow(dead_code)]
union NamedChoiceArms<'a> {
    named: ManuallyDrop<NamedParts<'a>>,
}

const NAMED_CHOICE_ARM_ROWS: [ArmRow; 1] = [ArmRow {
    tag: 1,
    body: ArmBody::Built(BuiltArm {
        discriminant: 0,
        at: offset_of!(NamedChoiceMirror<'static>, arms),
        table: &NAMED_PARTS,
        inputs: &[],
    }),
}];
const NAMED_CHOICE_ARMS: VariantRows = VariantRows::new(
    size_of::<NamedChoiceParts<'static>>(),
    align_of::<NamedChoiceParts<'static>>(),
    &NAMED_CHOICE_ARM_ROWS,
    Otherwise::Refused,
    Some(0),
);

/// A head the tag is derived into, and the variant of parts.
#[repr(C)]
#[allow(dead_code)]
struct ChosenParts<'a> {
    head: u8,
    choice: NamedChoiceParts<'a>,
}

const CHOSEN_PARTS_ROWS: [CodecRow; 2] = [
    CodecRow::new(
        offset_of!(ChosenParts<'static>, head),
        fixed(1, Order::Big, u8::SCALAR),
    )
    .keeping(0)
    .deriving(&CHOICE_TAG),
    CodecRow::new(
        offset_of!(ChosenParts<'static>, choice),
        Form::Variant {
            tag: Bits {
                from: Source::Row(0),
                shift: 0,
                mask: 0xFF,
            },
            arms: &NAMED_CHOICE_ARMS,
        },
    ),
];
const CHOSEN_PARTS: CodecTable = CodecTable::new(
    TableKey {
        document: DOCUMENT,
        codec: "Chosen",
        form: TableForm::Parts,
    },
    size_of::<ChosenParts<'static>>(),
    align_of::<ChosenParts<'static>>(),
    &CHOSEN_PARTS_ROWS,
);
impl Sealed for ChosenParts<'_> {}
// SAFETY: as `laid_out!`'s.
unsafe impl TableType for ChosenParts<'_> {
    const TABLE: &'static CodecTable = &CHOSEN_PARTS;
}

// A variant whose arm's body is parts no frame is read into is a row of the
// parts' table: the table that holds it is read from no frame, and writes the
// tag of the arm the value holds and the arm's body by the body's table.
#[test]
fn a_variant_of_parts_is_written_and_read_from_no_frame() {
    let whole = [FrameBytes::new(&[0xAA, 0xBB, 0xCC])];
    let parts = ChosenParts {
        head: 0,
        choice: NamedChoiceParts::Named(named_parts(&whole)),
    };
    round_trips(&parts, &[0x01, 3, 0xAA, 0xBB, 0xCC, 2, b'h', b'i']);
    assert!(!CHOSEN_PARTS.decodable());
    assert!(CHOSEN.decodable());
}

// The mirror the offsets are read off is the enum's layout.
#[test]
fn a_variants_mirror_is_its_enums_layout() {
    assert_eq!(size_of::<ChoiceMirror>(), size_of::<Choice>());
    assert_eq!(align_of::<ChoiceMirror>(), align_of::<Choice>());
    assert_eq!(CHOSEN.least_bytes(), 1 + 1, "the fewest bytes of an arm");
    assert_eq!(CHOSEN.depth(), 2);
}

// A known arm is read by its own table at its offset and written back, its tag
// derived into the bits the variant reads and the hole in its mask kept.
#[test]
fn a_known_arm_is_read_by_its_table_and_its_tag_derived() {
    let value = chosen(&[0x01, 0x12, 0x34]);
    assert_eq!(value.choice, Choice::Num(Num { n: 0x1234 }));
    round_trips(&value, &[0x01, 0x12, 0x34]);

    let value = chosen(&[0x11, 0x12, 0x34]);
    assert_eq!(value.choice, Choice::Num(Num { n: 0x1234 }));
    round_trips(&value, &[0x11, 0x12, 0x34]);

    let mut written = value.clone();
    written.head = 0x10;
    round_trips(&written, &[0x11, 0x12, 0x34]);
}

// An arm's body is handed the numbers its arm says, read before the variant.
#[test]
fn an_arm_is_handed_what_its_arm_says() {
    let value = chosen(&[0x82, 7, 8]);
    assert_eq!(
        value.choice,
        Choice::Pick(Pick {
            a: 7,
            b: Maybe::some(8)
        })
    );
    round_trips(&value, &[0x82, 7, 8]);

    let value = chosen(&[0x02, 7]);
    assert_eq!(
        value.choice,
        Choice::Pick(Pick {
            a: 7,
            b: Maybe::none()
        })
    );
    round_trips(&value, &[0x02, 7]);
}

// A tag no known arm names is read as the default arm, which keeps it and
// writes it back.
#[test]
fn a_default_arm_keeps_the_tag_no_arm_names() {
    let value = chosen(&[0x24, 0x00, 0x05]);
    assert_eq!(
        value.choice,
        Choice::Other {
            tag: 0x24,
            body: Num { n: 5 }
        }
    );
    round_trips(&value, &[0x24, 0x00, 0x05]);

    let hole = Chosen {
        head: 0,
        choice: Choice::Other {
            tag: 0x10,
            body: Num { n: 5 },
        },
    };
    assert_eq!(refused(&hole), CodecError::LengthOutOfRange);
}

// The tag of an arm the build leaves out is refused, the value holding the arm
// its default holds.
#[test]
fn the_tag_of_an_arm_the_build_leaves_out_is_refused() {
    let mut reader = SceReader::new(&[0x03, 0x12, 0x34]);
    let value: Chosen = read(&mut reader);
    assert_eq!(reader.verdict(), Err(CodecError::VariantArmNotBuilt));
    assert_eq!(value.choice, Choice::Num(Num { n: 0 }));
}

const NUM_ONLY: [ArmRow; 1] = [ArmRow {
    tag: 1,
    body: ArmBody::Built(NUM_ARM),
}];
/// The arms of [`Choice`] its caller's tag dispatches: the tag 1 alone, and
/// no default arm.
const HANDED_ARMS: VariantRows = VariantRows::new(
    size_of::<Choice>(),
    align_of::<Choice>(),
    &NUM_ONLY,
    Otherwise::Refused,
    Some(0),
);

/// A body its caller's tag dispatches: a variant whose tag is its input.
#[repr(C)]
#[derive(Debug, Clone, PartialEq)]
struct Handed {
    choice: Choice,
}

const HANDED_ROWS: [CodecRow; 1] = [CodecRow::new(
    offset_of!(Handed, choice),
    Form::Variant {
        tag: Bits::range(Source::Input(0), 0, 8),
        arms: &HANDED_ARMS,
    },
)];
const HANDED: CodecTable = CodecTable::new(
    owned("Handed"),
    size_of::<Handed>(),
    align_of::<Handed>(),
    &HANDED_ROWS,
);
laid_out!(Handed, HANDED);

// A body its caller's tag dispatches is read handed the tag; a tag no arm
// names, where there is no default arm, is refused, the value holding the arm
// its default holds.
#[test]
fn a_body_is_dispatched_by_the_tag_its_caller_hands_it() {
    let frame = [0x12, 0x34];
    let mut reader = SceReader::new(&frame);
    let value: Handed = read_handed(&mut reader, &[1], &mut NoHook);
    assert_eq!(reader.verdict(), Ok(()));
    assert_eq!(value.choice, Choice::Num(Num { n: 0x1234 }));
    round_trips(&value, &frame);

    let mut reader = SceReader::new(&frame);
    let value: Handed = read_handed(&mut reader, &[9], &mut NoHook);
    assert_eq!(reader.verdict(), Err(CodecError::UndeclaredEnumValue));
    assert_eq!(value.choice, Choice::Num(Num { n: 0 }));

    let mut reader = SceReader::new(&frame);
    let mut over = value;
    read_in_place_handed(&mut reader, &mut over, &[1]);
    assert_eq!(reader.verdict(), Ok(()));
    assert_eq!(over.choice, Choice::Num(Num { n: 0x1234 }));
}

// ── padding ─────────────────────────────────────────────────────────────────

#[repr(C)]
#[derive(Debug, PartialEq)]
struct Padded {
    a: u8,
    b: u16,
}

const PADDED_ROWS: [CodecRow; 2] = [
    CodecRow::new(offset_of!(Padded, a), fixed(1, Order::Big, u8::SCALAR)),
    CodecRow::new(offset_of!(Padded, b), fixed(2, Order::Big, u16::SCALAR)).padded(1),
];
const PADDED: CodecTable = CodecTable::new(
    owned("Padded"),
    size_of::<Padded>(),
    align_of::<Padded>(),
    &PADDED_ROWS,
);
laid_out!(Padded, PADDED);

// The bytes that pad a field to its alignment are read past whatever they
// hold and written as zeros; a frame that ends inside them is refused.
#[test]
fn a_fields_padding_is_read_past_and_written_as_zeros() {
    assert_eq!(PADDED.least_bytes(), 1 + 1 + 2);
    let mut reader = SceReader::new(&[1, 0xFF, 0x12, 0x34]);
    let value: Padded = read(&mut reader);
    assert_eq!(reader.verdict(), Ok(()));
    assert_eq!(value, Padded { a: 1, b: 0x1234 });
    round_trips(&value, &[1, 0, 0x12, 0x34]);

    let mut reader = SceReader::new(&[1]);
    let value: Padded = read(&mut reader);
    assert_eq!(reader.verdict(), Err(CodecError::NeedMoreBytes));
    assert_eq!(value, Padded { a: 1, b: 0 });
}

// ── a table that breaks a rule ──────────────────────────────────────────────
//
// A table is checked where it is made, in the constant that holds it, so a
// generated table that breaks a rule does not compile; made at run time, as
// here, the same check panics with the rule it breaks.

// A gate reads only numbers kept by the rows before it.
#[test]
#[should_panic(expected = "a row's gate reads numbers kept before it")]
fn a_table_whose_gate_reads_a_number_kept_after_it_is_refused() {
    const ROWS: [CodecRow; 2] = [
        CodecRow::new(offset_of!(Either, d), fixed(1, Order::Big, u8::SCALAR)).gated(
            Gate::Set(Bits::range(Source::Row(0), 2, 1)),
            Maybe::<u8>::VALUE_OFFSET,
        ),
        CodecRow::new(offset_of!(Either, flags), fixed(1, Order::Big, u8::SCALAR)).keeping(0),
    ];
    let _ = CodecTable::new(
        owned("Either"),
        size_of::<Either>(),
        align_of::<Either>(),
        &ROWS,
    );
}

// Each clause of a disjunction is a flag.
#[test]
#[should_panic(expected = "each clause a flag")]
fn a_disjunction_with_a_clause_that_is_no_flag_is_refused() {
    const NO_FLAG: [Gate; 1] = [Gate::Always];
    const ROWS: [CodecRow; 2] = [
        CodecRow::new(offset_of!(Either, flags), fixed(1, Order::Big, u8::SCALAR)).keeping(0),
        CodecRow::new(offset_of!(Either, d), fixed(1, Order::Big, u8::SCALAR))
            .gated(Gate::Any(&NO_FLAG), Maybe::<u8>::VALUE_OFFSET),
    ];
    let _ = CodecTable::new(
        owned("Either"),
        size_of::<Either>(),
        align_of::<Either>(),
        &ROWS,
    );
}

// A ZInt is held to a width the reader reads.
#[test]
#[should_panic(expected = "a ZInt is held to 16, 32 or 64 bits")]
fn a_zint_of_no_width_the_reader_reads_is_refused() {
    const ROWS: [CodecRow; 1] = [CodecRow::new(
        0,
        Form::ZInt {
            bits: 24,
            into: None,
        },
    )];
    let _ = CodecTable::new(
        owned("Either"),
        size_of::<Either>(),
        align_of::<Either>(),
        &ROWS,
    );
}

// A number the encode derives is computed from a row of the table.
#[test]
#[should_panic(expected = "a derived number is computed from a row of the table")]
fn a_derivation_from_no_row_of_the_table_is_refused() {
    const PAST: [Derivation; 1] = [Derivation {
        shift: 0,
        width: 1,
        from: DerivedFrom::Present(5),
    }];
    const ROWS: [CodecRow; 2] = [
        CodecRow::new(offset_of!(Either, flags), fixed(1, Order::Big, u8::SCALAR))
            .keeping(0)
            .deriving(&PAST),
        CodecRow::new(offset_of!(Either, d), fixed(1, Order::Big, u8::SCALAR)).gated(
            Gate::Set(Bits::range(Source::Row(0), 2, 1)),
            Maybe::<u8>::VALUE_OFFSET,
        ),
    ];
    let _ = CodecTable::new(
        owned("Either"),
        size_of::<Either>(),
        align_of::<Either>(),
        &ROWS,
    );
}

// A variant's known arms are in ascending tag order, each tag once.
#[test]
#[should_panic(expected = "a variant's known arms are ascending and distinct by tag")]
fn a_variant_whose_arms_are_out_of_order_is_refused() {
    const ARMS: [ArmRow; 2] = [
        ArmRow {
            tag: 2,
            body: ArmBody::NotBuilt,
        },
        ArmRow {
            tag: 1,
            body: ArmBody::NotBuilt,
        },
    ];
    let _ = VariantRows::new(2, 1, &ARMS, Otherwise::Refused, None);
}

// A variant's enum names its arms by a byte.
#[test]
#[should_panic(expected = "a variant's enum names its arms by a byte")]
fn a_variant_of_more_arms_than_a_byte_names_is_refused() {
    const ARMS: [ArmRow; 256] = [ArmRow {
        tag: 0,
        body: ArmBody::NotBuilt,
    }; 256];
    let _ = VariantRows::new(2, 1, &ARMS, Otherwise::Refused, None);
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

    /// A variant whose one arm owns the heap.
    #[repr(C, u8)]
    #[derive(Debug, PartialEq)]
    enum Said {
        Word(Word) = 0,
    }

    #[repr(C)]
    #[allow(dead_code)]
    struct SaidMirror {
        discriminant: u8,
        arms: SaidArms,
    }

    #[repr(C)]
    #[allow(dead_code)]
    union SaidArms {
        word: ManuallyDrop<Word>,
    }

    const SAID_ARMS_ROWS: [ArmRow; 1] = [ArmRow {
        tag: 1,
        body: ArmBody::Built(BuiltArm {
            discriminant: 0,
            at: offset_of!(SaidMirror, arms),
            table: &WORD,
            inputs: &[],
        }),
    }];
    const SAID_ARMS: VariantRows = VariantRows::new(
        size_of::<Said>(),
        align_of::<Said>(),
        &SAID_ARMS_ROWS,
        Otherwise::Refused,
        Some(0),
    );

    #[repr(C)]
    #[derive(Debug, PartialEq)]
    struct Saying {
        tag: u8,
        said: Said,
    }

    const SAYING_ROWS: [CodecRow; 2] = [
        CodecRow::new(offset_of!(Saying, tag), fixed(1, Order::Big, u8::SCALAR)).keeping(0),
        CodecRow::new(
            offset_of!(Saying, said),
            Form::Variant {
                tag: Bits::whole(Source::Row(0)),
                arms: &SAID_ARMS,
            },
        ),
    ];
    const SAYING: CodecTable = CodecTable::new(
        grown("Saying"),
        size_of::<Saying>(),
        align_of::<Saying>(),
        &SAYING_ROWS,
    );
    laid_out!(Saying, SAYING);

    // A variant whose arm owns the heap owns it, and read over in place
    // releases what the arm it held held.
    #[test]
    fn a_variant_whose_arm_owns_the_heap_is_read_over_in_place() {
        assert!(SAYING.owns());
        let mut reader = SceReader::new(&[1, 1, b'a', 0]);
        let mut value: Saying = read(&mut reader);
        assert_eq!(reader.verdict(), Ok(()));
        assert_eq!(value.said, Said::Word(word("a", "")));
        let mut again = SceReader::new(&[1, 1, b'z', 2, b'x', b'y']);
        read_in_place(&mut again, &mut value);
        assert_eq!(again.verdict(), Ok(()));
        assert_eq!(value.said, Said::Word(word("z", "xy")));
    }
}
