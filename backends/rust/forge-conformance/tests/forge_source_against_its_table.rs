// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// The printed writer, which reads a consumer's own value where it lies, held to
// the parts of the same value (docs/adr/0171, amendment of 2026-12-17). The
// parts are written by the codec's table, the one writer that reads a value
// otherwise than through its source (docs/adr/0180, D5), so the two sides of
// each comparison share no printed body.
//
// One value is a message of a consumer's: an optional timestamp whose bytes lie
// in chunks, and a chain of extensions held in the consumer's own records, of
// every arm of their variant and the catch-all. For every number of entries:
//
// 1. the bytes written from the consumer's value are the bytes its parts write;
// 2. a counting sink handed the same writer, and the codec's size, answer the
//    number of bytes written;
// 3. the frame holds as many entries as the consumer's chain, so no writer put
//    an entry in the place of one that is not there.
//
// The other is an address a consumer holds as the texts it is gathered from,
// at every cut of it, an empty piece among them (docs/adr/0180, amendment of
// 2026-12-17): its bytes are those its parts write, of the same pieces and of
// the one text, and its count is their length.
//
// The writer is the one a build of the codec alone prints (`codecs`) and the
// one a build prints its cold codecs with (`printed`).
//
// Gated on `alloc` like the other round-trip tests.
#![cfg(feature = "alloc")]

use core::convert::Infallible;
use sce_forge_runtime::codec::{
    Bounded, CountSink, FrameRun, FrameSlice, FrameText, FrameTextRun, Maybe, OnBytes, RunWalk,
    SceCursor, VecSink,
};

// The catalog's codecs, as `forge_source_round_trip` includes them, with no
// sweep: this file reads the codecs of one message.
macro_rules! sweep_codec {
    ($($sweep:tt)*) => {};
}

include!(concat!(env!("OUT_DIR"), "/source_sweeps.rs"));
include!(concat!(env!("OUT_DIR"), "/table_forms/trees_printed.rs"));
include!(concat!(env!("OUT_DIR"), "/table_forms/trees_tables.rs"));

/// The bytes `write` writes into a sink that grows as it is written.
fn written(write: impl FnOnce(&mut VecSink<'_>) -> Result<(), Infallible>) -> Vec<u8> {
    let mut bytes = Vec::new();
    let Ok(()) = write(&mut VecSink::new(&mut bytes));
    bytes
}

/// A byte string as a consumer holds it: a chain of chunks.
struct Chunks(Vec<Vec<u8>>);

impl RunWalk for Chunks {
    fn len(&self) -> usize {
        self.0.iter().map(Vec::len).sum()
    }

    fn each(&self, mut f: OnBytes<'_>) {
        for chunk in &self.0 {
            f.call(chunk);
        }
    }
}

/// A timestamp as a consumer holds it.
struct Stamp {
    time: u64,
    zid: Chunks,
}

/// The body of an extension of no content.
struct Nothing;

/// The body of an extension of one number.
struct Number(u64);

/// The body of an extension as a consumer holds it, the catch-all with the tag
/// no arm names.
enum Held {
    Nothing(Nothing),
    Number(Number),
    Bytes(Chunks),
    Unknown(Nothing),
}

/// The tag no arm of the extension names.
const UNKNOWN: u8 = 3;

/// An extension as a consumer holds it.
struct Extension {
    header: u8,
    held: Held,
}

/// A message as a consumer holds it.
struct Message {
    header: u8,
    stamp: Option<Stamp>,
    extensions: Vec<Extension>,
}

/// Every message the test writes: no extension to nine of them, of each arm in
/// turn from each place of the list, with a timestamp and without, the headers
/// as the sender gives them, with the bits the encode derives clear and set.
fn messages() -> Vec<Message> {
    let extension = |n: usize, set: bool| Extension {
        header: u8::try_from(n % 16).expect("an identity") | if set { 0xF0 } else { 0x00 },
        held: match n % 4 {
            0 => Held::Nothing(Nothing),
            1 => Held::Number(Number(1 << (7 * (n % 9)))),
            2 => Held::Bytes(Chunks(vec![vec![0xA0; n], Vec::new(), vec![0xB0, 0xB1]])),
            _ => Held::Unknown(Nothing),
        },
    };
    let mut messages = Vec::new();
    for entries in 0..=9usize {
        for from in 0..4usize {
            for set in [false, true] {
                for stamped in [false, true] {
                    messages.push(Message {
                        header: if set { 0xE2 } else { 0x02 },
                        stamp: stamped.then(|| Stamp {
                            time: 300,
                            zid: Chunks(vec![vec![1, 2, 3], vec![4]]),
                        }),
                        extensions: (from..from + entries).map(|n| extension(n, set)).collect(),
                    });
                }
            }
        }
    }
    messages
}

/// The parts of `extension`, as its table writes them.
fn extension_parts(
    extension: &Extension,
) -> tables::codec_zenoh_ext_entry::CodecZenohExtEntryParts<'_> {
    use tables::codec_zenoh_ext_entry::{
        CodecZenohExtEntryParts, CodecZenohExtEntryPartsBody as Body,
        CodecZenohExtEntryUnknownTag as Tag,
    };
    use tables::codec_zenoh_ext_unit::CodecZenohExtUnitParts;
    use tables::codec_zenoh_ext_zbuf::CodecZenohExtZbufParts;
    use tables::codec_zenoh_ext_zint::CodecZenohExtZintParts;
    CodecZenohExtEntryParts {
        header: extension.header,
        body: match &extension.held {
            Held::Nothing(Nothing) => Body::CodecZenohExtUnit(CodecZenohExtUnitParts {}),
            Held::Number(number) => {
                Body::CodecZenohExtZint(CodecZenohExtZintParts { value: number.0 })
            }
            // A consumer's value reaches a table by the parts it fills.
            Held::Bytes(chunks) => Body::CodecZenohExtZbuf(CodecZenohExtZbufParts::of(chunks)),
            Held::Unknown(Nothing) => Body::Default {
                tag: Tag::new(UNKNOWN).expect("a tag no arm names"),
                body: CodecZenohExtUnitParts {},
            },
        },
    }
}

impl tables::codec_zenoh_ext_zbuf::CodecZenohExtZbufSource for Chunks {
    fn value(&self) -> Bounded<FrameRun<'_>, 4_294_967_295> {
        Bounded::new(FrameRun::walked(self)).expect("the sender's bytes lie inside the bound")
    }
}

/// The bytes the parts of `message` write, by the codec's table.
fn written_by_the_table(message: &Message) -> Vec<u8> {
    use tables::codec_zenoh_msg_del::CodecZenohMsgDelParts;
    use tables::codec_zenoh_timestamp::CodecZenohTimestampParts;
    let extensions: Vec<_> = message.extensions.iter().map(extension_parts).collect();
    let parts = CodecZenohMsgDelParts {
        header: message.header,
        timestamp: message.stamp.as_ref().map_or_else(Maybe::none, |stamp| {
            Maybe::some(CodecZenohTimestampParts {
                time: stamp.time,
                zid: Bounded::new(FrameRun::walked(&stamp.zid)).expect("at most 16 bytes"),
            })
        }),
        extensions: Bounded::new(FrameSlice::new(&extensions)).into(),
    };
    written(|w| parts.encode(w))
}

/// An address as a consumer holds it: the texts it is gathered from, its
/// scheme, its host and its port.
struct Address<'t>([FrameText<'t>; 3]);

/// The text each address is a cut of, characters of one byte and of two.
const ADDRESS: &str = "tcp/h\u{e9}te:7447";

/// Every cut of [`ADDRESS`] into three pieces, an empty one anywhere among
/// them, each character whole in its piece.
fn addresses() -> Vec<Address<'static>> {
    let ends = || {
        ADDRESS
            .char_indices()
            .map(|(at, _)| at)
            .chain([ADDRESS.len()])
    };
    ends()
        .flat_map(|first| {
            ends()
                .filter(move |second| *second >= first)
                .map(move |second| {
                    Address([
                        FrameText::new(&ADDRESS[..first]),
                        FrameText::new(&ADDRESS[first..second]),
                        FrameText::new(&ADDRESS[second..]),
                    ])
                })
        })
        .collect()
}

/// The bytes the parts of an address of the texts `pieces` write, by the
/// codec's table.
fn address_by_the_table(pieces: &[FrameText<'_>]) -> Vec<u8> {
    use tables::codec_zenoh_locator::CodecZenohLocatorParts;
    let parts = CodecZenohLocatorParts {
        locator: Bounded::new(FrameTextRun::new(pieces)).expect("at most 255 bytes"),
    };
    written(|w| parts.encode(w))
}

/// The sources of the codecs of the module `$tree` over the consumer's types,
/// and the tests of the writers that read them.
macro_rules! written_from_its_source {
    ($tree:ident) => {
        use super::$tree::codec_zenoh_ext_entry::{
            CodecZenohExtEntryEnvelopeSource, CodecZenohExtEntrySource,
            CodecZenohExtEntryUnknownTag, CodecZenohExtEntryVariantForm, CodecZenohExtEntryWire,
        };
        use super::$tree::codec_zenoh_ext_unit::CodecZenohExtUnitSource;
        use super::$tree::codec_zenoh_ext_zbuf::CodecZenohExtZbufSource;
        use super::$tree::codec_zenoh_ext_zint::CodecZenohExtZintSource;
        use super::$tree::codec_zenoh_locator::{CodecZenohLocatorSource, CodecZenohLocatorWire};
        use super::$tree::codec_zenoh_msg_del::{
            CodecZenohMsgDelSource, CodecZenohMsgDelView, CodecZenohMsgDelWire,
        };
        use super::$tree::codec_zenoh_timestamp::CodecZenohTimestampSource;
        use super::*;
        use sce_forge_runtime::codec::{BoundedIter, ByteRun, TextRun};

        impl CodecZenohLocatorSource for Address<'_> {
            fn locator(&self) -> Bounded<impl TextRun, 255> {
                Bounded::new(FrameTextRun::new(&self.0)).expect("at most 255 bytes")
            }
        }

        impl CodecZenohTimestampSource for Stamp {
            fn time(&self) -> u64 {
                self.time
            }
            fn zid(&self) -> Bounded<impl ByteRun, 16> {
                Bounded::new(FrameRun::walked(&self.zid)).expect("at most 16 bytes")
            }
        }

        impl CodecZenohExtUnitSource for Nothing {}

        impl CodecZenohExtZintSource for Number {
            fn value(&self) -> u64 {
                self.0
            }
        }

        impl CodecZenohExtZbufSource for Chunks {
            fn value(&self) -> Bounded<impl ByteRun, 4_294_967_295> {
                Bounded::new(FrameRun::walked(self))
                    .expect("the sender's bytes lie inside the bound")
            }
        }

        impl CodecZenohExtEntryEnvelopeSource for Extension {
            fn header(&self) -> u8 {
                self.header
            }
        }

        impl CodecZenohExtEntrySource for Extension {
            fn body(
                &self,
            ) -> CodecZenohExtEntryVariantForm<
                '_,
                impl CodecZenohExtUnitSource,
                impl CodecZenohExtZintSource,
                impl CodecZenohExtZbufSource,
                impl CodecZenohExtUnitSource,
            > {
                match &self.held {
                    Held::Nothing(nothing) => {
                        CodecZenohExtEntryVariantForm::CodecZenohExtUnit(nothing)
                    }
                    Held::Number(number) => {
                        CodecZenohExtEntryVariantForm::CodecZenohExtZint(number)
                    }
                    Held::Bytes(chunks) => CodecZenohExtEntryVariantForm::CodecZenohExtZbuf(chunks),
                    Held::Unknown(nothing) => CodecZenohExtEntryVariantForm::Default {
                        tag: CodecZenohExtEntryUnknownTag::new(UNKNOWN)
                            .expect("a tag no arm names"),
                        body: nothing,
                    },
                }
            }
        }

        impl CodecZenohMsgDelSource for Message {
            fn header(&self) -> u8 {
                self.header
            }
            fn timestamp(&self) -> Option<&impl CodecZenohTimestampSource> {
                self.stamp.as_ref()
            }
            fn extensions(
                &self,
            ) -> Option<
                BoundedIter<
                    impl ExactSizeIterator<Item = impl CodecZenohExtEntrySource> + Clone,
                    { usize::MAX },
                    1,
                >,
            > {
                BoundedIter::new(self.extensions.iter())
            }
        }

        /// Turns red where `write_wire` of `rust_source.rs` writes an
        /// element another way than its table does, where `size_lines` sums
        /// other widths than the write makes, or where the chain of
        /// `streamed` writes an entry its source does not walk.
        #[test]
        fn a_consumers_value_writes_the_bytes_of_its_parts_and_counts_them() {
            for message in messages() {
                let case = format!(
                    "{} entries, header {:#04x}, stamped {}",
                    message.extensions.len(),
                    message.header,
                    message.stamp.is_some()
                );
                let expected = written_by_the_table(&message);
                let bytes = written(|w| CodecZenohMsgDelWire::encode_form(&message, w));
                assert_eq!(bytes, expected, "{case}: the bytes of its parts");
                let mut counted = CountSink::new();
                let Ok(()) = CodecZenohMsgDelWire::encode_form(&message, &mut counted);
                assert_eq!(counted.len(), bytes.len(), "{case}: a counting sink");
                assert_eq!(
                    CodecZenohMsgDelWire::size_of(&message),
                    bytes.len(),
                    "{case}: the size"
                );
                let view = CodecZenohMsgDelView::decode(&mut SceCursor::new(&bytes))
                    .unwrap_or_else(|e| panic!("{case}: the frame {bytes:02x?} is refused: {e:?}"));
                assert_eq!(
                    view.extensions
                        .as_option()
                        .map_or(0, |list| list.iter().count()),
                    message.extensions.len(),
                    "{case}: the entries of the frame {bytes:02x?}"
                );
            }
        }

        /// An address gathered from pieces is written, at every cut, as the
        /// bytes its parts write of the same pieces and of the one text, and
        /// counted as many.
        ///
        /// Turns red where `value_type` of `rust_source.rs` presents a text
        /// as one piece, or where the write or the length of a text reads one
        /// piece of its run.
        #[test]
        fn a_text_in_pieces_writes_the_bytes_of_its_parts_and_counts_them() {
            let whole = address_by_the_table(&[FrameText::new(ADDRESS)]);
            for address in addresses() {
                let case = format!("the address {:?}", address.0.map(|piece| piece.as_str()));
                let bytes = written(|w| CodecZenohLocatorWire::encode_form(&address, w));
                assert_eq!(
                    bytes,
                    address_by_the_table(&address.0),
                    "{case}: the bytes of its parts"
                );
                assert_eq!(bytes, whole, "{case}: the bytes of its one text");
                let mut counted = CountSink::new();
                let Ok(()) = CodecZenohLocatorWire::encode_form(&address, &mut counted);
                assert_eq!(counted.len(), bytes.len(), "{case}: a counting sink");
                assert_eq!(
                    CodecZenohLocatorWire::size_of(&address),
                    bytes.len(),
                    "{case}: the size"
                );
            }
        }

        /// The entry of each arm, handed the consumer's extension as the
        /// envelope and its body, writes what the whole extension writes, and
        /// counts it.
        ///
        /// Turns red where `arm_entry` of `rust_source.rs` writes another arm
        /// than its own, or `arm_size_statements` sizes one.
        #[test]
        fn an_arms_entry_writes_the_bytes_of_the_extension_that_holds_it() {
            for extension in messages().iter().flat_map(|m| &m.extensions) {
                let expected = written(|w| extension_parts(extension).encode(w));
                assert_eq!(
                    written(|w| CodecZenohExtEntryWire::encode_form(extension, w)),
                    expected,
                    "the extension {:#04x} from its source",
                    extension.header
                );
                let (bytes, counted) = match &extension.held {
                    Held::Nothing(nothing) => (
                        written(|w| {
                            CodecZenohExtEntryWire::encode_codec_zenoh_ext_unit(
                                extension, nothing, w,
                            )
                        }),
                        CodecZenohExtEntryWire::count_codec_zenoh_ext_unit(extension, nothing),
                    ),
                    Held::Number(number) => (
                        written(|w| {
                            CodecZenohExtEntryWire::encode_codec_zenoh_ext_zint(
                                extension, number, w,
                            )
                        }),
                        CodecZenohExtEntryWire::count_codec_zenoh_ext_zint(extension, number),
                    ),
                    Held::Bytes(chunks) => (
                        written(|w| {
                            CodecZenohExtEntryWire::encode_codec_zenoh_ext_zbuf(
                                extension, chunks, w,
                            )
                        }),
                        CodecZenohExtEntryWire::count_codec_zenoh_ext_zbuf(extension, chunks),
                    ),
                    Held::Unknown(nothing) => {
                        let tag =
                            CodecZenohExtEntryUnknownTag::new(UNKNOWN).expect("a tag no arm names");
                        (
                            written(|w| {
                                CodecZenohExtEntryWire::encode_default(extension, tag, nothing, w)
                            }),
                            CodecZenohExtEntryWire::count_default(extension, tag, nothing),
                        )
                    }
                };
                assert_eq!(
                    bytes, expected,
                    "the entry of the extension {:#04x}",
                    extension.header
                );
                assert_eq!(
                    counted,
                    expected.len(),
                    "the count of the extension {:#04x}",
                    extension.header
                );
            }
        }
    };
}

mod by_the_codec_printed_alone {
    written_from_its_source!(codecs);
}

mod by_the_codec_printed_cold {
    written_from_its_source!(printed);
}
