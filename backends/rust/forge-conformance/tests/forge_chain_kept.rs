// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// Gated on `alloc` like the other generated-codec tests of this crate.
#![cfg(feature = "alloc")]

//! A chain that writes the identities it keeps from fields of their own of the
//! codec's parts writes the frame the same chain held as its list writes
//! (docs/adr/0180, amendment of 2026-12-18, SR30).
//!
//! `fixtures/codec_chain_kept.scxml` keeps the unit 0x02 in `marker`, the integer
//! 0x21 in `count` and the byte string 0x43 in `value`, and holds the entries
//! after them as its list; `codec_chain_kept_unlisted` holds no list and
//! `codec_chain_kept_listed` is the twin that holds every entry in its list. The
//! encode writes each present field in the document's order before the list,
//! sets the flag that another entry follows on each entry a later field or the
//! list follows, and the header's `Z` where any entry is; its size is the
//! length it writes. `codec_chain_kept_query` writes the value of a query,
//! which follows no marker, and refuses one that says it does.

mod codecs {
    pub mod codec_zenoh_ext_unit {
        include!(concat!(env!("OUT_DIR"), "/codec_zenoh_ext_unit.rs"));
    }
    pub mod codec_zenoh_ext_zint {
        include!(concat!(env!("OUT_DIR"), "/codec_zenoh_ext_zint.rs"));
    }
    pub mod codec_zenoh_ext_zbuf {
        include!(concat!(env!("OUT_DIR"), "/codec_zenoh_ext_zbuf.rs"));
    }
    pub mod codec_zenoh_ext_entry {
        include!(concat!(env!("OUT_DIR"), "/codec_zenoh_ext_entry.rs"));
    }
    pub mod codec_zenoh_value_slice {
        include!(concat!(env!("OUT_DIR"), "/codec_zenoh_value_slice.rs"));
    }
    pub mod codec_zenoh_value_zbuf {
        include!(concat!(env!("OUT_DIR"), "/codec_zenoh_value_zbuf.rs"));
    }
    pub mod codec_zenoh_value_entry {
        include!(concat!(env!("OUT_DIR"), "/codec_zenoh_value_entry.rs"));
    }
    pub mod codec_chain_kept {
        include!(concat!(env!("OUT_DIR"), "/codec_chain_kept.rs"));
    }
    pub mod codec_chain_kept_listed {
        include!(concat!(env!("OUT_DIR"), "/codec_chain_kept_listed.rs"));
    }
    pub mod codec_chain_kept_unlisted {
        include!(concat!(env!("OUT_DIR"), "/codec_chain_kept_unlisted.rs"));
    }
    pub mod codec_chain_kept_query {
        include!(concat!(env!("OUT_DIR"), "/codec_chain_kept_query.rs"));
    }
}

use codecs::codec_chain_kept::{CodecChainKeptParts, CodecChainKeptWire};
use codecs::codec_chain_kept_listed::{
    CodecChainKeptListedParts, CodecChainKeptListedView, CodecChainKeptListedWire,
};
use codecs::codec_chain_kept_query::{
    CodecChainKeptQueryParts, CodecChainKeptQueryView, CodecChainKeptQueryWire,
};
use codecs::codec_chain_kept_unlisted::{CodecChainKeptUnlistedParts, CodecChainKeptUnlistedWire};
use codecs::codec_zenoh_ext_entry::{CodecZenohExtEntryParts, CodecZenohExtEntryPartsBody};
use codecs::codec_zenoh_ext_unit::CodecZenohExtUnitParts;
use codecs::codec_zenoh_ext_zbuf::CodecZenohExtZbufParts;
use codecs::codec_zenoh_ext_zint::CodecZenohExtZintParts;
use codecs::codec_zenoh_value_zbuf::{CodecZenohValueZbufAfterShm, CodecZenohValueZbufParts};
use sce_forge_runtime::codec::{
    Bounded, CodecError, FrameBytes, FrameRun, FrameSlice, Maybe, SceCursor, VecSink,
};

/// What an encode answered, as one type whichever codec gave it: a codec whose
/// encode is total answers with the sink's error, uninhabited over a
/// `VecSink`, and one that can refuse with a `CodecError` (docs/adr/0065).
trait Answer {
    fn answer(self) -> Result<(), CodecError>;
}

impl Answer for Result<(), CodecError> {
    fn answer(self) -> Result<(), CodecError> {
        self
    }
}

impl Answer for Result<(), core::convert::Infallible> {
    fn answer(self) -> Result<(), CodecError> {
        self.map_err(CodecError::from)
    }
}

/// What a size answered: a number for a codec whose encode is total, and the
/// refusal or the number for one that can refuse.
trait Counted {
    fn counted(self) -> Result<usize, CodecError>;
}

impl Counted for usize {
    fn counted(self) -> Result<usize, CodecError> {
        Ok(self)
    }
}

impl Counted for Result<usize, CodecError> {
    fn counted(self) -> Result<usize, CodecError> {
        self
    }
}

/// What a write answered and the bytes it wrote into a fresh sink, the sink
/// named `$w` in `$write`.
macro_rules! written {
    (|$w:ident| $write:expr) => {{
        let mut bytes = Vec::new();
        let verdict = {
            let $w = &mut VecSink::new(&mut bytes);
            $write
        }
        .answer();
        (verdict, bytes)
    }};
}

/// The byte 0xAA, the body of every byte string below.
static AA: FrameBytes<'static> = FrameBytes::new(&[0xAA]);

/// The bytes of `piece` as a run of the one slice, within the bound of the
/// field it is handed to.
fn run<'a, const MAX: usize, const MIN: usize>(
    piece: &'a FrameBytes<'a>,
) -> Bounded<FrameRun<'a>, MAX, MIN> {
    Bounded::new(FrameRun::one(piece)).expect("within the field's bound")
}

/// The entries `entries` as the list of a chain gated by its header, none
/// where there are none.
fn listed<'a, T, const MAX: usize>(entries: &'a [T]) -> Maybe<Bounded<FrameSlice<'a, T>, MAX, 1>> {
    match entries {
        [] => Maybe::none(),
        entries => {
            Maybe::some(Bounded::new(FrameSlice::new(entries)).expect("within the chain's bound"))
        }
    }
}

/// The entries a sender holds, by kind: the unit 0x02, the integer 0x21 of
/// `count`, the byte string 0x43 of 0xAA, and an entry of an identity no field
/// keeps, the unit 0x05, after them.
#[derive(Clone, Copy, Default)]
struct Held {
    marker: bool,
    count: Option<u64>,
    value: bool,
    other: bool,
}

/// The entries of the twin's list for `held`, in the order the fields of the
/// codec that keeps them write them.
fn entries(held: Held) -> Vec<CodecZenohExtEntryParts<'static>> {
    let mut out = Vec::new();
    if held.marker {
        out.push(CodecZenohExtEntryParts {
            header: 0x02,
            body: CodecZenohExtEntryPartsBody::CodecZenohExtUnit(CodecZenohExtUnitParts {}),
        });
    }
    if let Some(value) = held.count {
        out.push(CodecZenohExtEntryParts {
            header: 0x21,
            body: CodecZenohExtEntryPartsBody::CodecZenohExtZint(CodecZenohExtZintParts { value }),
        });
    }
    if held.value {
        out.push(CodecZenohExtEntryParts {
            header: 0x43,
            body: CodecZenohExtEntryPartsBody::CodecZenohExtZbuf(CodecZenohExtZbufParts {
                value: run(&AA),
            }),
        });
    }
    out
}

/// The entries after the kept ones for `held`.
fn tail(held: Held) -> Vec<CodecZenohExtEntryParts<'static>> {
    if held.other {
        vec![CodecZenohExtEntryParts {
            header: 0x05,
            body: CodecZenohExtEntryPartsBody::CodecZenohExtUnit(CodecZenohExtUnitParts {}),
        }]
    } else {
        Vec::new()
    }
}

/// The frame the twin writes for `held`: every entry in its list, with the
/// header 0x03, `Z` left to the encode, and the trailer 9.
fn twin(held: Held) -> Vec<u8> {
    let mut all = entries(held);
    all.extend(tail(held));
    let parts = CodecChainKeptListedParts {
        header: 0x03,
        exts: listed(&all),
        trailer: 9,
    };
    let (verdict, bytes) = written!(|w| parts.encode(w));
    assert_eq!(verdict, Ok(()), "the twin writes every value");
    assert_eq!(
        CodecChainKeptListedWire::size_of(&parts).counted(),
        Ok(bytes.len())
    );
    bytes
}

/// The parts of `codec_chain_kept` for `held`, its list `rest`.
fn kept<'a>(held: Held, rest: &'a [CodecZenohExtEntryParts<'a>]) -> CodecChainKeptParts<'a> {
    CodecChainKeptParts {
        header: 0x03,
        marker: if held.marker {
            Maybe::some(CodecZenohExtUnitParts {})
        } else {
            Maybe::none()
        },
        count: held
            .count
            .map(|value| CodecZenohExtZintParts { value })
            .into(),
        value: if held.value {
            Maybe::some(CodecZenohExtZbufParts { value: run(&AA) })
        } else {
            Maybe::none()
        },
        exts: listed(rest),
        trailer: 9,
    }
}

/// Every shape a sender may hold: each kept field there or not, with or
/// without an entry after them.
fn every_held() -> Vec<Held> {
    let mut out = Vec::new();
    for bits in 0u8..16 {
        out.push(Held {
            marker: bits & 1 != 0,
            count: (bits & 2 != 0).then_some(5),
            value: bits & 4 != 0,
            other: bits & 8 != 0,
        });
    }
    out
}

/// The kept fields and the list write the frame the twin writes from the same
/// entries in its list, byte for byte, and its size is the length written.
///
/// Turns red where `kept_entries` of `rust_source.rs` writes a field out of the
/// document's order, sets `Z` otherwise than the twin's list does, or sizes
/// otherwise than it writes.
#[test]
fn the_kept_fields_write_the_frame_their_list_twin_writes() {
    for held in every_held() {
        let rest = tail(held);
        let parts = kept(held, &rest);
        let (verdict, bytes) = written!(|w| parts.encode(w));
        assert_eq!(verdict, Ok(()));
        assert_eq!(
            bytes,
            twin(held),
            "the fields write otherwise than the list"
        );
        assert_eq!(
            CodecChainKeptWire::size_of(&parts).counted(),
            Ok(bytes.len())
        );
    }
}

/// The flag that another entry follows is set on each written entry a later
/// field or the list follows: first, middle and last, with the list and
/// without, and the header's `Z` where any entry is.
///
/// Turns red where the flag of one entry reads another field's presence, or
/// misses the list's.
#[test]
fn each_kept_entry_says_whether_another_follows() {
    let every = Held {
        marker: true,
        count: Some(5),
        value: true,
        other: false,
    };
    let rest = tail(every);
    let (_, bytes) = written!(|w| kept(every, &rest).encode(w));
    assert_eq!(bytes, [0x83, 0x82, 0xA1, 0x05, 0x43, 0x01, 0xAA, 0x09]);
    let with_list = Held {
        other: true,
        ..every
    };
    let rest = tail(with_list);
    let (_, bytes) = written!(|w| kept(with_list, &rest).encode(w));
    assert_eq!(
        bytes,
        [0x83, 0x82, 0xA1, 0x05, 0xC3, 0x01, 0xAA, 0x05, 0x09]
    );
    let middle = Held {
        count: Some(5),
        ..Held::default()
    };
    let (_, bytes) = written!(|w| kept(middle, &[]).encode(w));
    assert_eq!(bytes, [0x83, 0x21, 0x05, 0x09]);
    let list_alone = Held {
        other: true,
        ..Held::default()
    };
    let rest = tail(list_alone);
    let (_, bytes) = written!(|w| kept(list_alone, &rest).encode(w));
    assert_eq!(bytes, [0x83, 0x05, 0x09]);
    // No entry: no chain, and the header's `Z` clear whatever the sender gave.
    let none = CodecChainKeptParts {
        header: 0x83,
        ..kept(Held::default(), &[])
    };
    let (_, bytes) = written!(|w| none.encode(w));
    assert_eq!(bytes, [0x03, 0x09]);
}

/// A chain of no list holds no list in its parts, and writes its fields as the
/// chain with a list writes them where its list is empty.
///
/// Turns red where `parts_definition` holds a member for the list of a chain
/// of no tail, or `tail_read` presents one.
#[test]
fn a_chain_of_no_list_writes_its_fields_alone() {
    for held in every_held().into_iter().filter(|held| !held.other) {
        let parts = CodecChainKeptUnlistedParts {
            header: 0x03,
            marker: if held.marker {
                Maybe::some(CodecZenohExtUnitParts {})
            } else {
                Maybe::none()
            },
            count: held
                .count
                .map(|value| CodecZenohExtZintParts { value })
                .into(),
            value: if held.value {
                Maybe::some(CodecZenohExtZbufParts { value: run(&AA) })
            } else {
                Maybe::none()
            },
            trailer: 9,
        };
        let (verdict, bytes) = written!(|w| parts.encode(w));
        assert_eq!(verdict, Ok(()));
        assert_eq!(bytes, twin(held));
        assert_eq!(
            CodecChainKeptUnlistedWire::size_of(&parts).counted(),
            Ok(bytes.len())
        );
    }
}

/// The frame the kept fields write reads back: the twin's view lists every
/// entry in the order written.
#[test]
fn the_frame_the_kept_fields_write_reads_back() {
    let held = Held {
        marker: true,
        count: Some(5),
        value: true,
        other: true,
    };
    let rest = tail(held);
    let (_, frame) = written!(|w| kept(held, &rest).encode(w));
    let mut cursor = SceCursor::new(&frame);
    let view = CodecChainKeptListedView::decode(&mut cursor)
        .unwrap_or_else(|e| panic!("the frame the fields wrote is refused: {e:?}"));
    assert_eq!(cursor.remaining(), 0);
    let read: Vec<u8> = view
        .exts
        .as_option()
        .expect("the chain is there")
        .iter()
        .map(|e| e.header & 0x7f)
        .collect();
    assert_eq!(read, [0x02, 0x21, 0x43, 0x05]);
    assert_eq!(view.trailer, 9);
}

/// The value of a query is written from its field, after no marker, and reads
/// back to the value it holds; a value that says it follows the marker is
/// refused before a byte is written.
///
/// Turns red where `kept_checks` of `rust_source.rs` lets a value that says
/// `after_shm` through, or `kept_writes` hands the body another `after_shm`.
#[test]
fn the_value_of_a_query_is_written_after_no_marker() {
    let parts = CodecChainKeptQueryParts {
        header: 0x03,
        value: Maybe::some(CodecZenohValueZbufParts {
            after_shm: CodecZenohValueZbufAfterShm::NotAfterShm { value: run(&AA) },
        }),
        trailer: 9,
    };
    let (verdict, frame) = written!(|w| parts.encode(w));
    assert_eq!(verdict, Ok(()));
    assert_eq!(frame, [0x83, 0x43, 0x01, 0xAA, 0x09]);
    assert_eq!(
        CodecChainKeptQueryWire::size_of(&parts).counted(),
        Ok(frame.len())
    );
    let mut cursor = SceCursor::new(&frame);
    let view = CodecChainKeptQueryView::decode(&mut cursor)
        .unwrap_or_else(|e| panic!("the frame the value wrote is refused: {e:?}"));
    assert_eq!(cursor.remaining(), 0);
    assert!(view.value.as_option().is_some(), "the view keeps the value");
    assert!(view.shm.as_option().is_none(), "the view keeps no marker");
    let marked = CodecChainKeptQueryParts {
        value: Maybe::some(CodecZenohValueZbufParts {
            after_shm: CodecZenohValueZbufAfterShm::AfterShm {
                encoding: 0,
                slices: Bounded::new(FrameSlice::new(&[])).expect("no slice"),
                value_len: 0,
            },
        }),
        ..parts
    };
    let (verdict, frame) = written!(|w| marked.encode(w));
    assert_eq!(verdict, Err(CodecError::PresentIfMismatch));
    assert!(frame.is_empty(), "the refused value wrote {frame:02x?}");
}
