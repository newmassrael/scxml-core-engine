// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// The forms of a codec (docs/adr/0058, docs/adr/0180 D5): `{Codec}Wire::encode_form`
// writes the codec's own value, its view, its owned form, its parts and a
// consumer's own type that implements `{Codec}Source` by the one body the build
// prints for the codec, each read where it lies (docs/adr/0171, amendment of
// 2026-12-17). A codec's `encode` is that function, applied to itself.
//
// What is asserted is what the encode owes, for every value a decode produces:
//
// 1. A refusal is made before the first byte: the sink an encode refused is
//    empty.
// 2. The bytes it writes are a frame: they decode, and the value they decode to
//    encodes to the same bytes (a decoded frame that said a number or a flag
//    the content does not is written as what the content says).
// 3. Every form of the value says the same: the builder, its view and its owned
//    form write the same bytes or answer the same refusal.
// 4. A frame the document gives (a test vector, or the wire it describes) is
//    reproduced byte for byte: what the encode derives from the content is what
//    a conforming sender writes.
//
// The frames are not hand-picked and neither is the list of codecs. `build.rs`
// generates one sweep for each codec of the catalog, from the frames its document
// holds as test vectors, the frame its default value encodes to, and seeded random
// frames; for each frame the eager decode accepts, every prefix of it and every
// one-byte change of it, so the values a damaged frame still decodes to are
// checked too.
//
// Gated on `alloc` like the other round-trip tests.
#![cfg(feature = "alloc")]

use sce_forge_runtime::codec::{CodecError, Measured, SceCursor, SourceWrite, VecSink};

/// What an encode answered, as one type whichever codec gave it, so that one
/// sweep holds every codec to the same laws: a codec whose encode is total
/// answers with no error of its own (over a `VecSink` the error type is
/// uninhabited, and its `measure` returns the witness itself), and one that can
/// refuse answers with a `CodecError` (docs/adr/0065).
trait Answer<T> {
    fn answer(self) -> Result<T, CodecError>;
}

impl<T> Answer<T> for Result<T, CodecError> {
    fn answer(self) -> Result<T, CodecError> {
        self
    }
}

impl<T> Answer<T> for Result<T, core::convert::Infallible> {
    fn answer(self) -> Result<T, CodecError> {
        self.map_err(CodecError::from)
    }
}

impl<'s, C: SourceWrite<S>, S: ?Sized> Answer<Measured<'s, C, S>> for Measured<'s, C, S> {
    fn answer(self) -> Result<Measured<'s, C, S>, CodecError> {
        Ok(self)
    }
}

/// A deterministic byte source: the same frames on every run and every host.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

/// Decode `frame` and, when it decodes, hold its encode to the laws above.
/// Returns whether the frame decoded. `$canonical` is whether the frame is one a
/// document gives, which the encode must reproduce.
///
/// `$wire` is the type the codec's wire is written through, `{Codec}Wire`.
/// `[$view]` and `[$owned]` are the codec's view and owned form when it has
/// them: a form is another representation of the value, so the frame decodes to
/// it exactly when it decodes to the builder, and the encode of it is the
/// builder's.
/// Read `$frame` as the view `$view`, as the party `$party` reads it: a
/// `participant` for a codec none of whose chains states which entries it
/// admits, and an `observer`, whose cursor judges nothing (docs/adr/0229, D2),
/// where one does. The eager decode reads what the peer sent, as an observer
/// does, and the participant's refusals of such a chain are
/// `forge_chain_admission.rs`'s.
macro_rules! read_view {
    ($view:ty, participant, $frame:expr) => {
        <$view>::decode(&mut SceCursor::new($frame))
    };
    ($view:ty, observer, $frame:expr) => {
        <$view>::decode(&mut SceCursor::new($frame).observing())
    };
}

macro_rules! agree {
    ($ty:ty, $wire:ty, $frame:expr, $canonical:expr, [$($view:ty, $party:ident)?], [$($owned:ty)?]) => {{
        let frame: &[u8] = $frame;
        match <$ty>::decode(&mut SceCursor::new(frame)) {
            Ok(value) => {
                let mut by_source = Vec::new();
                let verdict =
                    <$wire>::encode_form(&value, &mut VecSink::new(&mut by_source)).answer();
                // The method is the function, applied to the value.
                let mut by_method = Vec::new();
                assert_eq!(
                    value.encode(&mut VecSink::new(&mut by_method)).answer(),
                    verdict,
                    "encode answers another verdict than encode_form, frame {frame:02x?}"
                );
                assert_eq!(by_method, by_source, "encode writes other bytes, frame {frame:02x?}");
                // The length found with nothing written is the length the encode
                // writes, the window holds the bytes the encode writes, and a
                // value the encode refuses has no length (docs/adr/0061). The
                // window is filled twice with different bytes, so a byte left
                // unwritten cannot pass for one that matched.
                match <$wire>::measure(&value).answer() {
                    Ok(measured) => {
                        assert!(verdict.is_ok(), "measure admits a value encode refuses, frame {frame:02x?}");
                        assert_eq!(measured.len(), by_source.len(), "measure counts other bytes, frame {frame:02x?}");
                        for fill in [0x00u8, 0xFF] {
                            let mut window = vec![fill; by_source.len()];
                            <$wire>::measure(&value).answer().unwrap().write_into(&mut window);
                            assert_eq!(window, by_source, "the window holds other bytes, frame {frame:02x?}");
                        }
                    }
                    Err(refusal) => assert_eq!(
                        Err(refusal),
                        verdict,
                        "measure answers another refusal than encode, frame {frame:02x?}"
                    ),
                }
                // The one-pass window (docs/adr/0061): the bytes the encode
                // writes and their count in a window that is large enough, the
                // refusal the encode gives, and an overflow in a window a byte
                // short. It leaves a prefix on an error, so nothing is claimed
                // of what it holds then.
                let mut roomy = vec![0xA5u8; by_source.len() + 8];
                let windowed = <$wire>::write_window(&value, &mut roomy);
                assert_eq!(
                    windowed.map(|_| ()),
                    verdict,
                    "write_window answers another verdict, frame {frame:02x?}"
                );
                if verdict.is_ok() {
                    assert_eq!(windowed, Ok(by_source.len()), "write_window counts other bytes, frame {frame:02x?}");
                    assert_eq!(&roomy[..by_source.len()], &by_source[..], "write_window holds other bytes, frame {frame:02x?}");
                    if !by_source.is_empty() {
                        let mut tight = vec![0u8; by_source.len() - 1];
                        assert_eq!(
                            <$wire>::write_window(&value, &mut tight),
                            Err(::sce_forge_runtime::codec::CodecError::BufferOverflow),
                            "write_window fits a window a byte short, frame {frame:02x?}"
                        );
                    }
                }
                if verdict.is_ok() {
                    // The bytes are a frame, and a fixed point of the encode.
                    let again = <$ty>::decode(&mut SceCursor::new(&by_source)).unwrap_or_else(|e| {
                        panic!("the encode writes undecodable bytes for frame {frame:02x?}: {e:?}")
                    });
                    let mut by_again = Vec::new();
                    <$wire>::encode_form(&again, &mut VecSink::new(&mut by_again))
                        .answer()
                        .unwrap_or_else(|e| {
                            panic!("the encode refuses its own frame, from frame {frame:02x?}: {e:?}")
                        });
                    assert_eq!(
                        by_again, by_source,
                        "the encode does not keep its own frame, from frame {frame:02x?}"
                    );
                    if $canonical {
                        assert_eq!(
                            by_source, frame,
                            "the encode does not reproduce a frame its document gives"
                        );
                    }
                } else {
                    assert!(
                        by_source.is_empty(),
                        "a refused encode wrote {by_source:02x?} for frame {frame:02x?}"
                    );
                }
                $(
                    // The view is read as the eager decode reads ([`read_view`]).
                    let viewed: $view = read_view!($view, $party, frame).unwrap_or_else(|e| {
                        panic!("the view refuses frame {frame:02x?} that decode accepts: {e:?}")
                    });
                    let mut by_view = Vec::new();
                    let from_view =
                        <$wire>::encode_form(&viewed, &mut VecSink::new(&mut by_view)).answer();
                    assert_eq!(
                        from_view, verdict,
                        "a view answers another verdict for frame {frame:02x?}"
                    );
                    assert_eq!(
                        by_view, by_source,
                        "a view writes other bytes for frame {frame:02x?}"
                    );
                    assert_eq!(
                        <$wire>::measure(&viewed).answer().map(|m| m.len()),
                        <$wire>::measure(&value).answer().map(|m| m.len()),
                        "a view is another length for frame {frame:02x?}"
                    );
                )?
                $(
                    let owned: $owned = value.clone().try_into_owned().unwrap_or_else(|e| {
                        panic!("the owned form refuses frame {frame:02x?}: {e:?}")
                    });
                    let mut by_owned = Vec::new();
                    let from_owned =
                        <$wire>::encode_form(&owned, &mut VecSink::new(&mut by_owned)).answer();
                    assert_eq!(
                        from_owned, verdict,
                        "an owned form answers another verdict for frame {frame:02x?}"
                    );
                    assert_eq!(
                        by_owned, by_source,
                        "an owned form writes other bytes for frame {frame:02x?}"
                    );
                )?
                true
            }
            Err(_) => {
                $(
                    assert!(
                        <$view>::decode(&mut SceCursor::new(frame)).is_err(),
                        "the view accepts frame {frame:02x?} that decode refuses"
                    );
                )?
                false
            }
        }
    }};
}

/// The sweep of one codec: `seeds`, the frame its default value encodes to, and
/// seeded random frames drawn from `pool`; for each the decode accepts, its
/// prefixes and its one-byte changes. Returns how many frames were accepted.
macro_rules! sweep {
    ($ty:ty, $wire:ty, $pool:expr, $seeds:expr, [$($view:ty, $party:ident)?], [$($owned:ty)?]) => {{
        let pool: &[u8] = $pool;
        let mut seeds: Vec<Vec<u8>> = $seeds;
        // The frames the document gives are frames of it: each one decodes, and
        // is the frame the encode writes for what it says.
        let given = seeds.len();
        let mut by_default = Vec::new();
        if <$ty>::default()
            .encode(&mut VecSink::new(&mut by_default))
            .answer()
            .is_ok()
        {
            seeds.push(by_default);
        }
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
        // Short frames reach the small codecs; longer ones hold a list of
        // several entries.
        let random = (0..500).map(|n| {
            let len = if n < 300 {
                rng.below(17)
            } else {
                rng.below(41)
            };
            (0..len)
                .map(|_| pool[rng.below(pool.len())])
                .collect::<Vec<u8>>()
        });
        let frames: Vec<Vec<u8>> = seeds.into_iter().chain(random).collect();
        let mut accepted = 0usize;
        for (index, frame) in frames.iter().enumerate() {
            let decoded = agree!($ty, $wire, frame, index < given, [$($view, $party)?], [$($owned)?]);
            assert!(
                decoded || index >= given,
                "a seed frame is not a frame of the codec: {frame:02x?}"
            );
            if decoded {
                accepted += 1;
                for cut in 0..frame.len() {
                    agree!($ty, $wire, &frame[..cut], false, [$($view, $party)?], [$($owned)?]);
                }
                for at in 0..frame.len() {
                    for &b in pool {
                        let mut changed = frame.clone();
                        changed[at] = b;
                        agree!($ty, $wire, &changed, false, [$($view, $party)?], [$($owned)?]);
                    }
                }
            }
        }
        accepted
    }};
}

/// One generated test: the codec `$name` as the module `build.rs` included it.
macro_rules! sweep_codec {
    ($name:ident, $ty:ty, $wire:ty, $pool:expr, $seeds:expr, [$($view:ty, $party:ident)?], [$($owned:ty)?]) => {
        #[test]
        #[allow(non_snake_case)]
        fn $name() {
            let accepted = sweep!($ty, $wire, $pool, $seeds, [$($view, $party)?], [$($owned)?]);
            assert!(
                accepted > 0,
                "no frame of {} was accepted, so nothing was compared",
                stringify!($name)
            );
        }
    };
}

include!(concat!(env!("OUT_DIR"), "/source_sweeps.rs"));

// A value that is not the codec's builder says what it holds through the
// codec's source trait, and is written where it lies (docs/adr/0171, amendment
// of 2026-12-17). This is the point of the interface: the sender keeps its
// entries in its own type, and neither a builder nor the parts are filled to
// send them.
mod foreign {
    use super::codecs::codec_repeat_basic::{CodecRepeatBasicSource, CodecRepeatBasicWire};
    use super::codecs::codec_repeat_elem::CodecRepeatElemSource;
    use sce_forge_runtime::codec::{BoundedIter, CountSink, VecSink};

    /// An entry as the sender keeps it: the number, beside what is its own.
    #[derive(Clone)]
    struct Fragment {
        seq: u16,
        _sent_at: u64,
    }

    impl CodecRepeatElemSource for Fragment {
        fn seq(&self) -> u16 {
            self.seq
        }
    }

    /// The sender's own list, at most the codec's bound of 32 entries.
    struct Fragments(Vec<Fragment>);

    impl CodecRepeatBasicSource for Fragments {
        fn frags(
            &self,
        ) -> BoundedIter<impl ExactSizeIterator<Item = impl CodecRepeatElemSource> + Clone, 32>
        {
            BoundedIter::new(self.0.iter()).expect("the sender holds at most 32")
        }
    }

    /// Turns red where the list of `streamed` in `rust_source.rs` writes
    /// another number of entries than the source walks, or `size_of` sums
    /// other widths than the write makes.
    #[test]
    fn a_foreign_source_is_encoded_with_its_count_derived() {
        for held in 0..=32u16 {
            let frags = Fragments(
                (0..held)
                    .map(|seq| Fragment {
                        seq,
                        _sent_at: u64::from(seq),
                    })
                    .collect(),
            );
            let mut bytes = Vec::new();
            CodecRepeatBasicWire::encode_form(&frags, &mut VecSink::new(&mut bytes)).unwrap();
            let mut expected = vec![u8::try_from(held).expect("at most 32")];
            expected.extend((0..held).flat_map(u16::to_be_bytes));
            assert_eq!(bytes, expected, "{held} entries");
            let mut counted = CountSink::new();
            CodecRepeatBasicWire::encode_form(&frags, &mut counted).unwrap();
            assert_eq!(
                counted.len(),
                bytes.len(),
                "{held} entries by a counting sink"
            );
            assert_eq!(
                CodecRepeatBasicWire::size_of(&frags),
                bytes.len(),
                "{held} entries by the size"
            );
        }
    }

    // The list past the bound has no source at all, so the encode, which used to
    // refuse it, has nothing to refuse (docs/adr/0065 §6 R2).
    #[test]
    fn a_list_past_its_bound_has_no_source() {
        let entries = [0u16; 33];
        assert!(BoundedIter::<core::slice::Iter<'_, u16>, 32>::new(entries[..32].iter()).is_some());
        assert!(BoundedIter::<core::slice::Iter<'_, u16>, 32>::new(entries.iter()).is_none());
    }
}

// The parts (ADR 0058 §4, docs/adr/0180 D5): `{Codec}Parts` holds what a value
// says in the types a caller already has, lists as slices of their entries'
// parts and bodies in place, and is encoded by the codec's one write of its
// forms.
mod parts {
    use super::codecs::codec_embed_basic::{CodecEmbedBasic, CodecEmbedBasicParts};
    use super::codecs::codec_repeat_basic::{CodecRepeatBasicParts, CodecRepeatBasicWire};
    use super::codecs::codec_repeat_elem::CodecRepeatElemParts;
    use super::codecs::codec_variant_dispatch::{
        CodecVariantDispatch, CodecVariantDispatchParts, CodecVariantDispatchPartsBody,
        CodecVariantDispatchUnknownTag, CodecVariantDispatchWire,
    };
    use super::codecs::codec_variant_session_close::CodecVariantSessionCloseParts;
    use super::codecs::codec_variant_session_open::CodecVariantSessionOpenParts;
    use super::codecs::codec_zenoh_locator::CodecZenohLocatorParts;
    use sce_forge_runtime::codec::{Bounded, FrameSlice, SceCursor, VecSink};

    #[test]
    fn a_list_held_as_a_slice_is_written_with_its_count_derived() {
        let entries = [
            CodecRepeatElemParts { seq: 1 },
            CodecRepeatElemParts { seq: 2 },
            CodecRepeatElemParts { seq: 3 },
        ];
        let mut bytes = Vec::new();
        CodecRepeatBasicParts {
            frags: (&entries).into(),
        }
        .encode(&mut VecSink::new(&mut bytes))
        .unwrap();
        assert_eq!(bytes, [3, 0, 1, 0, 2, 0, 3]);
    }

    // A slice past the bound is not a list the parts can hold; an array within it
    // converts with no check, and a slice is checked once (docs/adr/0065 §6 R2).
    #[test]
    fn a_slice_past_the_bound_is_no_list_of_the_parts() {
        let entries: [CodecRepeatElemParts; 33] =
            core::array::from_fn(|_| CodecRepeatElemParts { seq: 0 });
        assert!(
            Bounded::<FrameSlice<'_, CodecRepeatElemParts>, 32>::new(FrameSlice::new(
                &entries[..32]
            ))
            .is_some()
        );
        assert!(
            Bounded::<FrameSlice<'_, CodecRepeatElemParts>, 32>::new(FrameSlice::new(&entries[..]))
                .is_none()
        );
    }

    // The window encoder (docs/adr/0061) on the types a caller already has and no
    // heap: count, reserve exactly that, write.
    #[test]
    fn a_slice_is_counted_then_written_into_a_window_of_exactly_that_size() {
        let entries = [
            CodecRepeatElemParts { seq: 1 },
            CodecRepeatElemParts { seq: 2 },
            CodecRepeatElemParts { seq: 3 },
        ];
        let source = CodecRepeatBasicParts {
            frags: (&entries).into(),
        };
        let measured = CodecRepeatBasicWire::measure(&source);
        assert_eq!(measured.len(), 7);
        let mut slot = [0xEEu8; 9];
        measured.write_into(&mut slot[1..8]);
        assert_eq!(slot, [0xEE, 3, 0, 1, 0, 2, 0, 3, 0xEE]);
    }

    fn open() -> CodecVariantSessionOpenParts {
        CodecVariantSessionOpenParts { version: 7 }
    }

    fn close() -> CodecVariantSessionCloseParts {
        CodecVariantSessionCloseParts { reason: 4 }
    }

    #[test]
    fn a_variant_arm_is_written_with_its_tag_derived() {
        let write = |body| {
            let mut bytes = Vec::new();
            CodecVariantDispatchParts { body }
                .encode(&mut VecSink::new(&mut bytes))
                .unwrap();
            bytes
        };
        assert_eq!(
            write(CodecVariantDispatchPartsBody::CodecVariantSessionOpen(
                open()
            )),
            [1, 0, 7]
        );
        assert_eq!(
            write(CodecVariantDispatchPartsBody::CodecVariantSessionClose(
                close()
            )),
            [2, 4]
        );
        // The default arm keeps the tag the grammar could not name.
        assert_eq!(
            write(CodecVariantDispatchPartsBody::Default {
                tag: CodecVariantDispatchUnknownTag::new(9).expect("no arm names 9"),
                body: close()
            }),
            [9, 4]
        );
        // It holds no tag an arm names, which a decode would read back as that
        // arm (docs/adr/0065 §6 R3).
        assert_eq!(CodecVariantDispatchUnknownTag::new(1), None);
        assert_eq!(CodecVariantDispatchUnknownTag::new(2), None);
    }

    // A value's tag is read from the arm it holds, through the interface, so each
    // form answers from the table the encode writes from, and a decoded frame
    // gives back the tag it was read with.
    #[test]
    fn a_value_says_the_tag_of_the_arm_it_holds() {
        let tag_of = |body| CodecVariantDispatchWire::tag_of(&CodecVariantDispatchParts { body });
        assert_eq!(
            tag_of(CodecVariantDispatchPartsBody::CodecVariantSessionOpen(
                open()
            )),
            1
        );
        assert_eq!(
            tag_of(CodecVariantDispatchPartsBody::CodecVariantSessionClose(
                close()
            )),
            2
        );
        assert_eq!(
            tag_of(CodecVariantDispatchPartsBody::Default {
                tag: CodecVariantDispatchUnknownTag::new(9).expect("no arm names 9"),
                body: close()
            }),
            9
        );
        for frame in [[1u8, 0, 7].as_slice(), &[2, 4], &[9, 4]] {
            let decoded =
                CodecVariantDispatch::decode(&mut SceCursor::new(frame)).expect("a frame");
            assert_eq!(CodecVariantDispatchWire::tag_of(&decoded), frame[0]);
        }
    }

    #[test]
    fn an_embedded_body_is_written_and_read_back() {
        // A text the parts hold is the run of the texts it is gathered from,
        // here one, held to the bound of their sum (docs/adr/0180, amendment
        // of 2026-12-17).
        let piece = sce_forge_runtime::codec::FrameText::new("tcp/a:1");
        let locator = CodecZenohLocatorParts {
            locator: Bounded::try_from(sce_forge_runtime::codec::FrameTextRun::one(&piece))
                .expect("within the locator's bound"),
        };
        let source = CodecEmbedBasicParts { tag: 5, locator };
        let mut bytes = Vec::new();
        source.encode(&mut VecSink::new(&mut bytes)).unwrap();
        let decoded = CodecEmbedBasic::decode(&mut SceCursor::new(&bytes)).unwrap();
        assert_eq!(decoded.tag, 5);
        let mut again = Vec::new();
        decoded.encode(&mut VecSink::new(&mut again)).unwrap();
        assert_eq!(again, bytes);
    }
}

// A default arm's tag as a value of its tag space (docs/adr/0065 §6 R3): the set
// `new` admits is the set the runtime is told, and two codecs whose arms name the
// same tags under the same bits convert their tags with nothing to check.
// A flag input the value says (docs/adr/0065 §6 R4a): the codec reads it off the
// value, a parent derives the flag it binds to the input from the body, and the
// refusal stays only where a value handed from elsewhere can disagree.
mod said_inputs {
    use super::codecs::codec_chain_prev_carrier::{
        CodecChainPrevCarrierEntriesLaw, CodecChainPrevCarrierParts,
    };
    use super::codecs::codec_chain_prev_entry::{
        CodecChainPrevEntryAfterMarker, CodecChainPrevEntryParts,
    };
    use super::codecs::codec_zenoh_decl_token::{
        CodecZenohDeclTokenParts, CodecZenohDeclTokenWire,
    };
    use super::codecs::codec_zenoh_interest_body::CodecZenohInterestBodyParts;
    use super::codecs::codec_zenoh_open_body::{CodecZenohOpenBodyParts, CodecZenohOpenBodyWire};
    use super::codecs::codec_zenoh_wireexpr::{CodecZenohWireexprParts, CodecZenohWireexprWire};
    use sce_forge_runtime::codec::{
        Bounded, FrameBytes, FrameRun, FrameSlice, FrameText, FrameTextRun, Lawful, Maybe, VecSink,
    };

    /// The suffix `a` of a key expression, as a text the parts are lent.
    static SUFFIX_A: FrameText<'static> = FrameText::new("a");

    fn wireexpr<'a>(suffix: Option<&'a FrameText<'a>>) -> CodecZenohWireexprParts<'a> {
        CodecZenohWireexprParts {
            id: 7,
            suffix: suffix
                .map(|s| Bounded::new(FrameTextRun::one(s)).expect("within the suffix's bound"))
                .into(),
        }
    }

    #[test]
    fn an_input_is_set_exactly_when_the_one_field_it_gates_is_there() {
        assert!(CodecZenohWireexprWire::input_n(&wireexpr(Some(&SUFFIX_A))));
        assert!(!CodecZenohWireexprWire::input_n(&wireexpr(None)));
        // `open_body` gates its cookie on `!A`: the input is set where it is absent.
        let open = |cookie: Option<_>| CodecZenohOpenBodyParts {
            lease: 1,
            initial_sn: 2,
            cookie: cookie.into(),
        };
        assert!(CodecZenohOpenBodyWire::input_a(&open(None)));
        let piece = FrameBytes::new(&[1u8]);
        assert!(!CodecZenohOpenBodyWire::input_a(&open(Some(
            Bounded::new(FrameRun::one(&piece)).expect("within the cookie's bound")
        ))));
    }

    #[test]
    fn an_input_handed_on_to_a_body_is_the_input_the_body_says() {
        for suffix in [Some(&SUFFIX_A), None] {
            assert_eq!(
                CodecZenohDeclTokenWire::input_n(&CodecZenohDeclTokenParts {
                    id: 1,
                    wireexpr: wireexpr(suffix),
                }),
                suffix.is_some()
            );
        }
    }

    #[test]
    fn a_flag_bound_to_a_body_is_written_as_the_body_says_it() {
        let encode = |parts: &CodecZenohInterestBodyParts<'_>| {
            let mut bytes = Vec::new();
            let Ok(()) = parts.encode(&mut VecSink::new(&mut bytes));
            bytes
        };
        // The value presents `N` clear; the body has a suffix, so the frame sets it.
        assert_eq!(
            encode(&CodecZenohInterestBodyParts {
                header: 0x00,
                keyexpr: Maybe::some(wireexpr(Some(&SUFFIX_A))),
            }),
            [0x30, 0x07, 0x01, b'a']
        );
        // The value presents `N` set; the body has none, so the frame clears it.
        assert_eq!(
            encode(&CodecZenohInterestBodyParts {
                header: 0x20,
                keyexpr: Maybe::some(wireexpr(None)),
            }),
            [0x10, 0x07]
        );
        // No body says it: the frame keeps the bit the value presents.
        assert_eq!(
            encode(&CodecZenohInterestBodyParts {
                header: 0x20,
                keyexpr: Maybe::none(),
            }),
            [0x20]
        );
    }

    // The chain hands every entry the flag `T` as its start and the input
    // `after_marker` from the entry before, so an entry that says either
    // otherwise has no chain to be in (docs/adr/0065 §6 R8): the refusal is the
    // list's constructor's, the frame's `T` is the start, whatever the carrier
    // the value presents holds, and the encode refuses nothing.
    #[test]
    fn an_entry_that_says_its_input_otherwise_than_its_chain_has_no_chain() {
        let entry = |after_marker| CodecChainPrevEntryParts {
            header: 0x01,
            after_marker,
            tag: Maybe::some(9),
        };
        let first = [entry(CodecChainPrevEntryAfterMarker::NotAfterMarker {
            short_value: 5,
        })];
        // The start is the flag `T` and nothing for the entry before.
        let list = |start: bool| Lawful::new((start, ()), (&first).into());
        assert!(
            list(false).is_none(),
            "an entry that says T set has no chain whose start is clear"
        );
        let after_nothing = [entry(CodecChainPrevEntryAfterMarker::AfterMarker {
            long_value: 0x1234,
        })];
        let after_nothing: Bounded<FrameSlice<'_, CodecChainPrevEntryParts>, 4, 1> =
            (&after_nothing).into();
        assert!(
            Lawful::<_, CodecChainPrevCarrierEntriesLaw>::new((true, ()), after_nothing).is_none(),
            "a first entry that says it follows a marker has no chain"
        );
        let carrier = CodecChainPrevCarrierParts {
            head: 0x00,
            entries: list(true).expect("the entry says the start"),
        };
        let mut bytes = Vec::new();
        let Ok(()) = carrier.encode(&mut VecSink::new(&mut bytes));
        assert_eq!(bytes, [0x01, 0x01, 5, 9]);
    }
}

// A flag input every arm of a variant says (docs/adr/0065 §6 R4d), and the tag of
// the arm a body holds (`<sce:variant-dispatch>`): a parent writes both flags from
// the arm whatever its value states of them. The catalog's byte cases hold every
// frame, refusal and input of these codecs; a case states a value as its decode
// presents it, so none states a header that says otherwise than the arm, which is
// what this holds.
mod every_arm_says {
    use super::codecs::codec_every_arm_says::{CodecEveryArmSaysParts, CodecEveryArmSaysPartsBody};
    use super::codecs::codec_every_arm_says_far::CodecEveryArmSaysFarParts;
    use super::codecs::codec_every_arm_says_near::CodecEveryArmSaysNearParts;
    use super::codecs::codec_every_arm_says_parent::CodecEveryArmSaysParentParts;
    use sce_forge_runtime::codec::{Bounded, FrameBytes, FrameRun, VecSink};

    fn near<'a>(suffix: Option<&'a FrameBytes<'a>>) -> CodecEveryArmSaysNearParts<'a> {
        CodecEveryArmSaysNearParts {
            id: 7,
            suffix: suffix
                .map(|s| Bounded::new(FrameRun::one(s)).expect("within the suffix's bound"))
                .into(),
        }
    }

    fn far(route: Option<u16>) -> CodecEveryArmSaysFarParts {
        CodecEveryArmSaysFarParts {
            route: route.into(),
        }
    }

    fn written(value: CodecEveryArmSaysParts<'_>) -> Vec<u8> {
        let parent = CodecEveryArmSaysParentParts {
            header: 0,
            body: value,
        };
        let mut bytes = Vec::new();
        let Ok(()) = parent.encode(&mut VecSink::new(&mut bytes));
        bytes
    }

    #[test]
    fn a_parent_writes_the_flag_it_binds_as_the_arm_says_it() {
        // `N` is bit 5, as the arm says it, and `M` bit 6, the arm's tag; the
        // value states both clear.
        let suffix = FrameBytes::new(b"a");
        let value = CodecEveryArmSaysParts {
            body: CodecEveryArmSaysPartsBody::CodecEveryArmSaysNear(near(Some(&suffix))),
        };
        assert_eq!(written(value), [0x60, 7, 1, b'a']);

        let value = CodecEveryArmSaysParts {
            body: CodecEveryArmSaysPartsBody::CodecEveryArmSaysNear(near(None)),
        };
        assert_eq!(written(value), [0x40, 7]);

        let value = CodecEveryArmSaysParts {
            body: CodecEveryArmSaysPartsBody::CodecEveryArmSaysFar(far(Some(0x0102))),
        };
        assert_eq!(written(value), [0x00, 1, 2]);

        let value = CodecEveryArmSaysParts {
            body: CodecEveryArmSaysPartsBody::CodecEveryArmSaysFar(far(None)),
        };
        assert_eq!(written(value), [0x20]);
    }
}

// The fields one gate decides, held together (docs/adr/0065 §6 R4b): a value
// holds a side or none, the gate is derived from which, and a length stated
// while its content is absent is held on the side where it is.
mod groups {
    use super::codecs::codec_chain_flag_entry::{
        CodecChainFlagEntryParts, CodecChainFlagEntryWide, CodecChainFlagEntryWire,
    };
    use super::codecs::codec_init_syn_body::{
        CodecInitSynBody, CodecInitSynBodyParts, CodecInitSynBodyS, CodecInitSynBodyWire,
    };
    use super::codecs::codec_present_if_length_ref::{
        CodecPresentIfLengthRefFlagsHasPayload as HasPayload, CodecPresentIfLengthRefParts,
    };
    use super::codecs::codec_zenoh_value_slice::CodecZenohValueSliceParts;
    use super::codecs::codec_zenoh_value_zbuf::{
        CodecZenohValueZbufAfterShm as AfterShm, CodecZenohValueZbufParts, CodecZenohValueZbufWire,
    };
    use sce_forge_runtime::codec::{Bounded, FrameBytes, FrameRun, FrameSlice, SceCursor, VecSink};

    /// The bytes of `piece` as a run of the one slice, as the parts hold a
    /// byte string, within the bound of the field it is handed to.
    fn run<'a, const MAX: usize, const MIN: usize>(
        piece: &'a FrameBytes<'a>,
    ) -> Bounded<FrameRun<'a>, MAX, MIN> {
        Bounded::new(FrameRun::one(piece)).expect("within the field's bound")
    }

    #[test]
    fn a_group_of_one_side_is_held_whole_or_not_at_all() {
        let syn = |s| CodecInitSynBodyParts { version: 1, s };
        let with = syn(Some(CodecInitSynBodyS {
            sn_res: 0x33,
            batch_size: 0xCAFE,
        }));
        assert!(CodecInitSynBodyWire::input_s(&with));
        assert!(!CodecInitSynBodyWire::input_s(&syn(None)));
        let mut bytes = Vec::new();
        let Ok(()) = with.encode(&mut VecSink::new(&mut bytes));
        assert_eq!(bytes, [1, 0x33, 0xCA, 0xFE]);
        let decoded = CodecInitSynBody::decode(&mut SceCursor::new(&bytes), 1).expect("a frame");
        assert_eq!(decoded.s, with.s);
        let decoded = CodecInitSynBody::decode(&mut SceCursor::new(&[1]), 0).expect("a frame");
        assert_eq!(decoded.s, None);
    }

    #[test]
    fn an_input_two_sides_decide_is_the_side_the_value_holds() {
        let entry = |wide| CodecChainFlagEntryParts { header: 0x01, wide };
        assert!(CodecChainFlagEntryWire::input_wide(&entry(
            CodecChainFlagEntryWide::Wide { long_value: 0x1234 }
        )));
        assert!(!CodecChainFlagEntryWire::input_wide(&entry(
            CodecChainFlagEntryWide::NotWide { short_value: 0x12 }
        )));
    }

    #[test]
    fn a_stated_length_is_held_on_the_side_without_its_content() {
        let encode = |after_shm| {
            let mut bytes = Vec::new();
            let Ok(()) =
                CodecZenohValueZbufParts { after_shm }.encode(&mut VecSink::new(&mut bytes));
            bytes
        };
        // The protocol bounds the slices by nothing (docs/adr/0077 §7).
        let none: Bounded<FrameSlice<'_, CodecZenohValueSliceParts<'_>>, { usize::MAX }> =
            Bounded::new(FrameSlice::new(&[][..])).expect("no entries");
        // The sliced side states a length its bytes do not measure.
        let sliced = AfterShm::AfterShm {
            encoding: 0,
            slices: none,
            value_len: 1026,
        };
        assert!(CodecZenohValueZbufWire::input_after_shm(
            &CodecZenohValueZbufParts { after_shm: sliced }
        ));
        assert_eq!(encode(sliced), [0x82, 0x08, 0x00, 0x00]);
        // The plain side's length is its value's.
        let piece = FrameBytes::new(&[1u8, 2, 3]);
        let plain = AfterShm::NotAfterShm { value: run(&piece) };
        assert!(!CodecZenohValueZbufWire::input_after_shm(
            &CodecZenohValueZbufParts { after_shm: plain }
        ));
        assert_eq!(encode(plain), [0x03, 1, 2, 3]);
    }

    // An input one arm of a variant reads (docs/adr/0065 §6 R4e): that arm says it,
    // and a value in another arm has no bit the input could change, so it says
    // nothing and the encode is handed nothing.
    #[test]
    fn an_input_one_arm_reads_is_said_by_that_arm_alone() {
        use super::codecs::codec_zenoh_ext_unit::CodecZenohExtUnitParts;
        use super::codecs::codec_zenoh_value_entry::{
            CodecZenohValueEntryParts, CodecZenohValueEntryPartsBody as Body,
            CodecZenohValueEntryWire,
        };
        let entry = |body| CodecZenohValueEntryParts { header: 0x00, body };

        assert_eq!(
            CodecZenohValueEntryWire::input_after_shm(&entry(Body::CodecZenohExtUnit(
                CodecZenohExtUnitParts {}
            ))),
            None
        );

        let piece = FrameBytes::new(&[1u8]);
        let plain = CodecZenohValueZbufParts {
            after_shm: AfterShm::NotAfterShm { value: run(&piece) },
        };
        assert_eq!(
            CodecZenohValueEntryWire::input_after_shm(&entry(Body::CodecZenohValueZbuf(
                plain.clone()
            ))),
            Some(false)
        );

        let none: Bounded<FrameSlice<'_, CodecZenohValueSliceParts<'_>>, { usize::MAX }> =
            Bounded::new(FrameSlice::new(&[][..])).expect("no entries");
        let sliced = CodecZenohValueZbufParts {
            after_shm: AfterShm::AfterShm {
                encoding: 0,
                slices: none,
                value_len: 0,
            },
        };
        assert_eq!(
            CodecZenohValueEntryWire::input_after_shm(&entry(Body::CodecZenohValueZbuf(sliced))),
            Some(true)
        );

        // The encode takes no input: the arm's own layout decides the bytes.
        let mut bytes = Vec::new();
        let Ok(()) = entry(Body::CodecZenohValueZbuf(plain)).encode(&mut VecSink::new(&mut bytes));
        assert_eq!(bytes, [0x40, 0x01, 1]);
    }

    // A disjunction holds its fields in an arm for each assignment of its flags
    // that satisfies it, and none under the one that does not; the flags are
    // derived from the arm (docs/adr/0065 §6 R4c).
    #[test]
    fn a_disjunction_is_held_as_the_assignment_of_its_flags() {
        use super::codecs::codec_present_if_disjunction::{
            CodecPresentIfDisjunction, CodecPresentIfDisjunctionFlagsWantsAOrWantsB as Wants,
            CodecPresentIfDisjunctionParts,
        };
        let encode = |held| {
            let mut bytes = Vec::new();
            let Ok(()) = CodecPresentIfDisjunctionParts {
                flags: 0x00,
                flags_wants_a_or_wants_b: held,
            }
            .encode(&mut VecSink::new(&mut bytes));
            bytes
        };
        let cases = [
            (Some(Wants::WantsA { seq: 0x0102 }), vec![0x01, 0x01, 0x02]),
            (Some(Wants::WantsB { seq: 0x0102 }), vec![0x02, 0x01, 0x02]),
            (
                Some(Wants::WantsAWantsB { seq: 0x0102 }),
                vec![0x03, 0x01, 0x02],
            ),
            (None, vec![0x00]),
        ];
        for (held, frame) in cases {
            assert_eq!(encode(held), frame);
            let decoded =
                CodecPresentIfDisjunction::decode(&mut SceCursor::new(&frame)).expect("a frame");
            assert_eq!(decoded.flags_wants_a_or_wants_b, held);
        }
    }

    #[test]
    fn a_flag_of_the_codec_is_derived_from_the_side_the_value_holds() {
        let encode = |flags_has_payload| {
            let mut bytes = Vec::new();
            CodecPresentIfLengthRefParts {
                flags: 0x00,
                flags_has_payload,
            }
            .encode(&mut VecSink::new(&mut bytes))
            .expect("a payload within its length's bits");
            bytes
        };
        let piece = FrameBytes::new(&[9u8, 8]);
        assert_eq!(
            encode(HasPayload::HasPayload {
                payload: run(&piece)
            }),
            [0x01, 0x02, 9, 8]
        );
        assert_eq!(
            encode(HasPayload::NotHasPayload { payload_size: 5 }),
            [0x00, 0x05]
        );
    }
}

// The length an embedded body is read from (`sce:length-from`) is the length of
// the body's frame, which the encode derives as it derives the length of bytes
// (docs/adr/0058 §1): no value states it beside the body, and where a gate
// leaves the body out the value states the number the wire carries.
mod encoded_lengths {
    use super::codecs::codec_present_if_length_from::{
        CodecPresentIfLengthFrom, CodecPresentIfLengthFromFlagsHasTs as HasTs,
        CodecPresentIfLengthFromParts,
    };
    use super::codecs::codec_zenoh_timestamp::CodecZenohTimestampParts;
    use super::codecs::codec_zenoh_timestamp_ext::CodecZenohTimestampExt;
    use sce_forge_runtime::codec::{Bounded, FrameBytes, FrameRun, SceCursor, VecSink};

    // A builder keeps the number a decode read beside the body; its encode
    // writes the length of the body's frame whatever the builder holds there.
    #[test]
    fn the_length_of_a_body_is_its_frames_whatever_the_value_holds() {
        // Time 42 and a zid of four bytes: a body of six bytes.
        let frame = [0x06u8, 0x2A, 0x04, 0x01, 0x02, 0x03, 0x04];
        let mut value =
            CodecZenohTimestampExt::decode(&mut SceCursor::new(&frame)).expect("a frame");
        assert_eq!(value.ext_size, 6);
        for held in [0u64, 5, 7, 0x7F] {
            value.ext_size = held;
            assert_eq!(value.encode_to_vec(), frame);
        }
    }

    fn encode(value: &CodecPresentIfLengthFromParts<'_>) -> Vec<u8> {
        let mut bytes = Vec::new();
        value
            .encode(&mut VecSink::new(&mut bytes))
            .expect("a body whose length a 64-bit field holds");
        bytes
    }

    #[test]
    fn the_length_of_a_gated_body_is_its_frames_and_the_values_where_it_is_absent() {
        let zid = FrameBytes::new(&[1u8, 2, 3, 4]);
        let ts = CodecZenohTimestampParts {
            time: 42,
            zid: Bounded::new(FrameRun::one(&zid)).expect("four bytes lie inside the zid's bound"),
        };
        // The body is there: `has_ts` and the length are the body's.
        let with = CodecPresentIfLengthFromParts {
            flags: 0x00,
            flags_has_ts: HasTs::HasTs { ts },
        };
        assert_eq!(encode(&with), [0x01, 0x06, 0x2A, 0x04, 1, 2, 3, 4]);
        // The body is not: the length is the one the value states.
        let without = CodecPresentIfLengthFromParts {
            flags: 0x00,
            flags_has_ts: HasTs::NotHasTs { ext_size: 9 },
        };
        assert_eq!(encode(&without), [0x00, 0x09]);
        // A decoded frame is written back as it came, the number it carries
        // beside an absent body included.
        for frame in [
            [0x01u8, 0x06, 0x2A, 0x04, 1, 2, 3, 4].as_slice(),
            &[0x00, 0x09],
        ] {
            let decoded =
                CodecPresentIfLengthFrom::decode(&mut SceCursor::new(frame)).expect("a frame");
            assert_eq!(decoded.encode_to_vec(), frame);
        }
    }
}

// What a document fixes is no member of a value (docs/adr/0100 §3). A carrier
// is held whole, so a builder can hold other bits where a flag of it is fixed:
// the encode writes the fixed value there whatever the builder holds, and the
// frame it writes is one the decode accepts. A codec whose every element is
// fixed writes its frame from the document alone. The frames a decode refuses
// for a fixed value are the catalog's reject vectors.
mod fixed_values {
    use super::codecs::codec_fixed::CodecFixed;
    use super::codecs::codec_fixed_other::CodecFixedOther;
    use super::codecs::codec_fixed_sync::CodecFixedSync;
    use super::codecs::codec_fixed_tagged::CodecFixedTagged;
    use sce_forge_runtime::codec::{CodecError, SceCursor};

    #[test]
    fn a_fixed_flag_is_written_whatever_its_carrier_holds() {
        // kind (bit 0) is fixed to 0 and magic (bits 1 to 4) to 0xA; ack
        // (bit 5) is the value's own.
        for held in [0x00u8, 0x01, 0x0B, 0x1F, 0x20, 0x3F] {
            let value = CodecFixed {
                header: held,
                ..Default::default()
            };
            let header = (held & 0x20) | 0x14;
            let frame = value.encode_to_vec();
            assert_eq!(frame, [header, 0xAC, 0x02, 0x00], "a header of {held:#04x}");
            let decoded = CodecFixed::decode(&mut SceCursor::new(&frame)).expect("a frame");
            assert_eq!(decoded.header, header, "a header of {held:#04x}");
        }
        // kind (bit 0) is fixed to 1; urgent (bit 1) is the value's own.
        for held in [0x00u8, 0x01, 0x02, 0x03] {
            let value = CodecFixedOther {
                header: held,
                ..Default::default()
            };
            let header = (held & 0x02) | 0x01;
            let frame = value.encode_to_vec();
            assert_eq!(frame, [header, 0xCA, 0xFE, 0x00], "a header of {held:#04x}");
            let decoded = CodecFixedOther::decode(&mut SceCursor::new(&frame)).expect("a frame");
            assert_eq!(decoded.header, header, "a header of {held:#04x}");
        }
    }

    #[test]
    fn a_codec_of_fixed_elements_alone_writes_the_frame_its_document_states() {
        let frame = CodecFixedSync::default().encode_to_vec();
        assert_eq!(frame, [0xA5, 0x5A, 0x02]);
        assert!(CodecFixedSync::decode(&mut SceCursor::new(&frame)).is_ok());
        // Another variant of the enum, and a number no variant declares: each
        // is another value than the fixed one.
        for mode in [0x03u8, 0x10] {
            assert_eq!(
                CodecFixedSync::decode(&mut SceCursor::new(&[0xA5, 0x5A, mode])).err(),
                Some(CodecError::FixedValueMismatch),
                "a mode of {mode:#04x}"
            );
        }
    }

    #[test]
    fn a_fixed_field_ahead_of_a_variant_is_written_before_the_arms_tag() {
        // The default value holds the close arm, whose reason is 0.
        let frame = CodecFixedTagged::default().encode_to_vec();
        assert_eq!(frame, [0xAC, 0x02, 0x02, 0x00]);
        assert!(CodecFixedTagged::decode(&mut SceCursor::new(&frame)).is_ok());
        assert_eq!(
            CodecFixedTagged::decode(&mut SceCursor::new(&[0xAD, 0x02, 0x02, 0x00])).err(),
            Some(CodecError::FixedValueMismatch)
        );
    }
}

mod unknown_tags {
    use super::codecs::codec_init_syn_envelope::CodecInitSynEnvelopeUnknownTag;
    use super::codecs::codec_origin_choice::CodecOriginChoiceUnknownTag;
    use super::codecs::codec_transport_envelope::CodecTransportEnvelopeUnknownTag;
    use super::codecs::codec_variant_dispatch::CodecVariantDispatchUnknownTag;
    use super::codecs::codec_zenoh_declaration::CodecZenohDeclarationUnknownTag;
    use super::codecs::codec_zenoh_ext_entry::CodecZenohExtEntryUnknownTag;
    use super::codecs::codec_zenoh_network_envelope::CodecZenohNetworkEnvelopeUnknownTag;
    use super::codecs::codec_zenoh_oam::CodecZenohOamUnknownTag;
    use super::codecs::codec_zenoh_push::CodecZenohPushUnknownTag;
    use super::codecs::codec_zenoh_push_body::CodecZenohPushBodyUnknownTag;
    use super::codecs::codec_zenoh_request::CodecZenohRequestUnknownTag;
    use super::codecs::codec_zenoh_response::CodecZenohResponseUnknownTag;
    use super::codecs::codec_zenoh_value_entry::CodecZenohValueEntryUnknownTag;
    use sce_forge_runtime::codec::UnknownTag;

    macro_rules! assert_space_is_what_new_admits {
        ($($tag:ty),+ $(,)?) => {$(
            for t in 0..=u8::MAX {
                assert_eq!(
                    <$tag>::new(t).is_some(),
                    <$tag as UnknownTag>::SPACE.admits(u64::from(t)),
                    "{} at {t}",
                    stringify!($tag)
                );
            }
        )+};
    }

    #[test]
    fn the_space_each_codec_states_is_the_set_its_constructor_admits() {
        assert_space_is_what_new_admits!(
            CodecInitSynEnvelopeUnknownTag,
            CodecOriginChoiceUnknownTag,
            CodecTransportEnvelopeUnknownTag,
            CodecVariantDispatchUnknownTag,
            CodecZenohDeclarationUnknownTag,
            CodecZenohExtEntryUnknownTag,
            CodecZenohNetworkEnvelopeUnknownTag,
            CodecZenohOamUnknownTag,
            CodecZenohPushUnknownTag,
            CodecZenohPushBodyUnknownTag,
            CodecZenohRequestUnknownTag,
            CodecZenohResponseUnknownTag,
            CodecZenohValueEntryUnknownTag,
        );
    }

    #[test]
    fn codecs_whose_arms_name_the_same_tags_convert_their_unknown_tag_both_ways() {
        // An extension entry and a value entry dispatch on the same two bits and
        // name arms 0, 1 and 2; their arms hold different bodies. Each holds 3 alone.
        let ext = CodecZenohExtEntryUnknownTag::new(3).expect("no arm names 3");
        let value = CodecZenohValueEntryUnknownTag::from_unknown(ext);
        assert_eq!(value.get(), 3);
        assert_eq!(CodecZenohExtEntryUnknownTag::from_unknown(value), ext);
        assert_eq!(CodecZenohOamUnknownTag::from_unknown(ext).get(), 3);
    }
}

// A gate on a chain's content whose named entry holds nothing but its
// identifier is a group of the chain (docs/adr/0065 §6 R6a): where the gate
// holds, the value holds the other entries and the named entry's place among
// them, and writes the named entry there; where it does not, the chain holds no
// entry of the kind. The fields the gate decides cannot disagree with the chain.
mod memberships {
    use super::codecs::codec_chain_has_marker::{
        CodecChainHasMarker, CodecChainHasMarkerExtensionsHas0x12 as Has0x12,
        CodecChainHasMarkerWire,
    };
    use sce_forge_runtime::codec::{SceCursor, VecSink};

    fn encode(value: &CodecChainHasMarker<'_>) -> Vec<u8> {
        let mut bytes = Vec::new();
        let Ok(()) = CodecChainHasMarkerWire::encode_form(value, &mut VecSink::new(&mut bytes));
        bytes
    }

    #[test]
    fn the_named_entry_is_held_at_its_place_and_written_back_there() {
        // E set; extension 1 with a successor, the marker with a successor,
        // extension 3, the last; no slices.
        let frame = [0x80, 0x81, 0x92, 0x03, 0x00];
        let value = CodecChainHasMarker::decode(&mut SceCursor::new(&frame)).expect("a frame");
        match &value.extensions_has_0x12 {
            Has0x12::Has0x12 { extensions, .. } => {
                assert_eq!(extensions.place(), 1);
                assert_eq!(extensions.rest().len(), 2);
            }
            Has0x12::NotHas0x12 { .. } => panic!("the chain holds the marker"),
        }
        assert_eq!(encode(&value), frame);
    }

    #[test]
    fn a_chain_without_the_named_entry_is_held_as_one_with_none_of_its_kind() {
        // E clear: no chain, so no marker, and the payload follows.
        let frame = [0x00, 0x01, 0xAA];
        let value = CodecChainHasMarker::decode(&mut SceCursor::new(&frame)).expect("a frame");
        match &value.extensions_has_0x12 {
            Has0x12::NotHas0x12 {
                extensions,
                payload,
            } => {
                assert!(extensions.is_none());
                assert_eq!(*payload, &[0xAA][..]);
            }
            Has0x12::Has0x12 { .. } => panic!("the chain is absent"),
        }
        assert_eq!(encode(&value), frame);
    }

    use super::codecs::codec_chain_has_tagged::{
        CodecChainHasTagged, CodecChainHasTaggedEntriesHas0x7Has0x9HeaderWide as Tagged,
        CodecChainHasTaggedWire,
    };

    fn encode_tagged(value: &CodecChainHasTagged) -> Vec<u8> {
        let mut bytes = Vec::new();
        let Ok(()) = CodecChainHasTaggedWire::encode_form(value, &mut VecSink::new(&mut bytes));
        bytes
    }

    #[test]
    fn the_gates_on_a_chains_entries_and_a_flag_hold_the_arm_their_values_select() {
        // Not wide; an entry of kind 9 with a successor, then one of kind 7:
        // `priority` follows for the 7, and no `checksum` for the 9. The arm
        // says `wide` is clear, so the header is written back with it clear.
        let frame = [0x00, 0x09, 0x01, 0xAA, 0x07, 0x00, 0xBB, 0x42];
        let value = CodecChainHasTagged::decode(&mut SceCursor::new(&frame)).expect("a frame");
        match &value.entries_has_0x7_has_0x9_header_wide {
            Tagged::Has0x7Has0x9 { entries, priority } => {
                assert_eq!(entries.len(), 2);
                assert_eq!(*priority, 0x42);
            }
            other => panic!("kinds 7 and 9, not wide: {other:?}"),
        }
        assert_eq!(encode_tagged(&value), frame);
    }

    #[test]
    fn a_flag_joined_with_a_chains_gate_is_the_arms_to_say() {
        // Wide, and an entry of kind 1 alone: `priority` follows for `wide`,
        // and `checksum` for the missing 9.
        let frame = [0x01, 0x01, 0x00, 0xCC, 0x05, 0x12, 0x34];
        let value = CodecChainHasTagged::decode(&mut SceCursor::new(&frame)).expect("a frame");
        match &value.entries_has_0x7_has_0x9_header_wide {
            Tagged::Wide {
                priority, checksum, ..
            } => assert_eq!((*priority, *checksum), (0x05, 0x1234)),
            other => panic!("neither kind, wide: {other:?}"),
        }
        assert_eq!(encode_tagged(&value), frame);
    }

    #[test]
    fn the_default_value_holds_the_chains_default_in_the_arm_it_selects() {
        // The chain's default is one default entry, of kind 0, so neither gate
        // holds and `wide` starts clear.
        let value = CodecChainHasTagged::default();
        assert!(matches!(
            value.entries_has_0x7_has_0x9_header_wide,
            Tagged::Neither { .. }
        ));
        let bytes = encode_tagged(&value);
        let decoded = CodecChainHasTagged::decode(&mut SceCursor::new(&bytes)).expect("a frame");
        assert_eq!(decoded, value);
    }
}

// Two lists that share one count: the gate decides the second whole, and the
// value holds the two as one value of one count, so the number written cannot
// disagree with either (docs/adr/0065 §6 R5).
mod shared_counts {
    use super::codecs::codec_repeat_elem::CodecRepeatElemParts;
    use super::codecs::codec_repeat_unconditional_count::{
        CodecRepeatUnconditionalCount, CodecRepeatUnconditionalCountOptionsH as Lists,
        CodecRepeatUnconditionalCountParts, CodecRepeatUnconditionalCountWire,
    };
    use sce_forge_runtime::codec::{Aligned, Bounded, FrameSlice, SceCursor, VecSink};

    fn encode(value: &CodecRepeatUnconditionalCount) -> Vec<u8> {
        let mut bytes = Vec::new();
        let Ok(()) =
            CodecRepeatUnconditionalCountWire::encode_form(value, &mut VecSink::new(&mut bytes));
        bytes
    }

    #[test]
    fn two_lists_of_one_count_are_held_as_one_value_and_written_as_two_runs() {
        let frame = [0x01, 0x02, 0xCA, 0xFE, 0xBE, 0xEF, 0x11, 0x11, 0x22, 0x22];
        let value =
            CodecRepeatUnconditionalCount::decode(&mut SceCursor::new(&frame)).expect("a frame");
        match &value.options_h {
            Lists::H { links_weights } => {
                assert_eq!(links_weights.len(), 2);
                assert_eq!(links_weights.second()[1].seq, 0x2222);
            }
            Lists::NotH { .. } => panic!("the flag is set"),
        }
        assert_eq!(encode(&value), frame);
    }

    #[test]
    fn the_flag_and_the_count_are_the_arms_to_say() {
        let frame = [0x00, 0x01, 0xCA, 0xFE];
        let value =
            CodecRepeatUnconditionalCount::decode(&mut SceCursor::new(&frame)).expect("a frame");
        assert!(matches!(value.options_h, Lists::NotH { .. }));
        assert_eq!(encode(&value), frame);
        let default = CodecRepeatUnconditionalCount::default();
        assert_eq!(encode(&default), [0x00, 0x00]);
    }

    #[test]
    fn a_source_presents_two_lists_of_one_count_or_none() {
        let links = [
            CodecRepeatElemParts { seq: 1 },
            CodecRepeatElemParts { seq: 2 },
        ];
        let weights = [CodecRepeatElemParts { seq: 3 }];
        let of = |list| {
            Bounded::<FrameSlice<'_, CodecRepeatElemParts>, 64>::new(FrameSlice::new(list))
                .expect("within it")
        };
        // Two lists of different counts are no value a source can present.
        assert!(Aligned::new(of(&links), of(&weights)).is_none());
        let aligned = Aligned::new(of(&links), of(&links)).expect("one count");
        let parts = CodecRepeatUnconditionalCountParts {
            options: 0,
            options_h: Lists::H {
                links_weights: aligned,
            },
        };
        let mut bytes = Vec::new();
        let Ok(()) = parts.encode(&mut VecSink::new(&mut bytes));
        assert_eq!(bytes, [0x01, 0x02, 0, 1, 0, 2, 0, 1, 0, 2]);
    }
}

// A chain closed by an entry flag is one entry or more: every entry but the
// last has the flag set, so the grammar has no word for none. A frame that ends
// before the chain's first entry is short, gated or not (docs/adr/0065 §6 R7).
mod chain_ends {
    use super::codecs::codec_chain_depth_entry::CodecChainDepthEntryParts;
    use super::codecs::codec_chain_depth_plain::{CodecChainDepthPlain, CodecChainDepthPlainWire};
    use super::codecs::codec_chain_has_marker::{CodecChainHasMarker, CodecChainHasMarkerView};
    use sce_forge_runtime::codec::{Bounded, CodecError, FrameSlice, SceCursor, VecSink};

    // The list of the chain is one entry or more where the value is made, so no
    // source presents it empty, and the default value holds one default entry:
    // it encodes to a frame its decode reads back.
    #[test]
    fn a_chain_closed_by_an_entry_flag_is_presented_with_an_entry() {
        let none: &[CodecChainDepthEntryParts] = &[];
        assert!(Bounded::<_, 8, 1>::new(FrameSlice::new(none)).is_none());
        let value = CodecChainDepthPlain::default();
        assert_eq!(value.extensions.len(), 1);
        let mut bytes = Vec::new();
        let Ok(()) = CodecChainDepthPlainWire::encode_form(&value, &mut VecSink::new(&mut bytes));
        // The header, and one entry: id 0, the last.
        assert_eq!(bytes, [0x00, 0x00]);
        let decoded = CodecChainDepthPlain::decode(&mut SceCursor::new(&bytes)).expect("a frame");
        assert_eq!(decoded.extensions.len(), 1);
    }

    #[test]
    fn a_frame_that_ends_before_a_chains_first_entry_is_short() {
        // The header and no entry of the chain that always follows it.
        assert_eq!(
            CodecChainDepthPlain::decode(&mut SceCursor::new(&[0x00])).err(),
            Some(CodecError::NeedMoreBytes)
        );
        // `E` set, and nothing after the header.
        assert_eq!(
            CodecChainHasMarker::decode(&mut SceCursor::new(&[0x80])).err(),
            Some(CodecError::NeedMoreBytes)
        );
    }

    // A frame cut inside the chain, after an entry that says another follows:
    // the view's scan counts the entries it read whole, so the marker it looks
    // for among them is looked for in a list that holds as many entries as its
    // count says, and the view refuses the frame as the codec does.
    #[test]
    fn a_frame_cut_inside_a_chain_is_refused_by_the_codec_and_its_view_alike() {
        // E set; extension 1 with a successor, the marker with a successor,
        // extension 3, the last; no slices.
        let frame = [0x80, 0x81, 0x92, 0x03, 0x00];
        assert!(CodecChainHasMarkerView::decode(&mut SceCursor::new(&frame)).is_ok());
        for cut in 1..frame.len() {
            let eager = CodecChainHasMarker::decode(&mut SceCursor::new(&frame[..cut])).err();
            assert_eq!(eager, Some(CodecError::NeedMoreBytes), "a cut at {cut}");
            assert_eq!(
                CodecChainHasMarkerView::decode(&mut SceCursor::new(&frame[..cut])).err(),
                eager,
                "the view answers otherwise for a cut at {cut}"
            );
        }
    }
}

// A length the frame says outside its bound is refused, and the decode reads
// on through its reader (docs/adr/0128): what it makes of the refused length is
// total, so the frame is refused with the bound's error and nothing panics.
mod refused_lengths {
    use super::codecs::codec_declared_bounds::CodecDeclaredBounds;
    use sce_forge_runtime::codec::{CodecError, SceCursor};

    #[test]
    fn a_length_below_its_offset_is_refused_and_not_wrapped() {
        // No key; a tag length of 0, which says a tag of -1 bytes; no items.
        let frame = [0x00, 0x00, 0x00];
        assert_eq!(
            CodecDeclaredBounds::decode(&mut SceCursor::new(&frame)).err(),
            Some(CodecError::LengthOutOfRange)
        );
        // The same frame with a tag length of 1 is a frame: an empty tag.
        let frame = [0x00, 0x01, 0x00];
        assert!(CodecDeclaredBounds::decode(&mut SceCursor::new(&frame)).is_ok());
    }
}

// A batch of network messages is read one record at a time (docs/adr/0130):
// `next` peeks a record's tag and hands out a handle of its arm, the arm's view
// is read when the handle is, and each chain entry is shown to the hook the
// record is read with, in that one read.
mod records {
    use super::codecs::codec_zenoh_ext_entry::CodecZenohExtEntryView;
    use super::codecs::codec_zenoh_network_envelope::{
        CodecZenohNetworkEnvelopeRecord as Record, CodecZenohNetworkEnvelopeRecords as Records,
    };
    use super::codecs::codec_zenoh_oam::CodecZenohOamView;
    use sce_forge_runtime::codec::{ChainHook, ChainSite, CodecError, EntryRefused, SceCursor};

    const OAM_EXTENSIONS: ChainSite = ChainSite {
        codec: "codec_zenoh_oam",
        field: "extensions",
    };

    /// Each entry shown, by its site, as the bytes it occupies; the header of
    /// each entry as the walk decoded it; the entry whose first byte is
    /// `refuse` is refused.
    struct Seen {
        entries: Vec<(ChainSite, Vec<u8>)>,
        headers: Vec<u8>,
        refuse: Option<u8>,
    }

    impl Seen {
        fn admitting() -> Self {
            Self {
                entries: Vec::new(),
                headers: Vec::new(),
                refuse: None,
            }
        }

        fn refusing(first: u8) -> Self {
            Self {
                entries: Vec::new(),
                headers: Vec::new(),
                refuse: Some(first),
            }
        }
    }

    // The hook of the one entry type a network message's read reaches
    // (docs/adr/0171).
    impl<'f> ChainHook<'f, CodecZenohExtEntryView<'f>> for Seen {
        fn entry(
            &mut self,
            site: ChainSite,
            entry: &CodecZenohExtEntryView<'f>,
            bytes: &'f [u8],
        ) -> Result<(), EntryRefused> {
            self.entries.push((site, bytes.to_vec()));
            self.headers.push(entry.header);
            match (self.refuse, bytes.first()) {
                (Some(refused), Some(&first)) if refused == first => Err(EntryRefused),
                _ => Ok(()),
            }
        }
    }

    /// The ids of the OAM records of `bytes` read whole, each read with
    /// `hook`, the sequence's verdict and the bytes it read whole.
    fn oam_ids(bytes: &[u8], hook: &mut Seen) -> (Vec<u16>, Result<(), CodecError>, usize) {
        let mut records = Records::new(bytes);
        let mut ids = Vec::new();
        while let Some(record) = records.next() {
            let id = match record {
                Record::CodecZenohOam(oam) => oam.read_with(hook).id,
                _ => panic!("only OAM frames were written"),
            };
            if records.verdict().is_ok() {
                ids.push(id);
            }
        }
        (ids, records.verdict(), records.consumed())
    }

    #[test]
    fn records_are_read_one_after_the_other_to_the_end_of_the_bytes() {
        // Two OAM frames: the header (MID 0x1f, no extension) and the id.
        let mut hook = Seen::admitting();
        assert_eq!(
            oam_ids(&[0x1f, 0x05, 0x1f, 0x07], &mut hook),
            (vec![5, 7], Ok(()), 4)
        );
        assert!(hook.entries.is_empty());
    }

    #[test]
    fn each_chain_entry_is_shown_to_the_hook_as_it_is_read() {
        // `Z` set, id 5, and two unit extensions: 1 with `Z` (another
        // follows), then 2.
        let mut hook = Seen::admitting();
        assert_eq!(
            oam_ids(&[0x9f, 0x05, 0x81, 0x02], &mut hook),
            (vec![5], Ok(()), 4)
        );
        assert_eq!(
            hook.entries,
            vec![(OAM_EXTENSIONS, vec![0x81]), (OAM_EXTENSIONS, vec![0x02])]
        );
        // Each entry is shown as the walk decoded it, beside its bytes.
        assert_eq!(hook.headers, vec![0x81, 0x02]);
    }

    #[test]
    fn a_tag_no_arm_names_ends_the_sequence_before_it() {
        // An OAM frame and then a byte whose MID (1) no network message has:
        // the next thing in the batch, which the sequence leaves unread.
        let mut hook = Seen::admitting();
        assert_eq!(
            oam_ids(&[0x1f, 0x05, 0x01, 0x00], &mut hook),
            (vec![5], Ok(()), 2)
        );
    }

    #[test]
    fn a_short_record_is_the_verdict_and_nothing_is_read_whole() {
        let mut hook = Seen::admitting();
        assert_eq!(
            oam_ids(&[0x1f], &mut hook),
            (vec![], Err(CodecError::NeedMoreBytes), 0)
        );
    }

    #[test]
    fn a_record_handed_out_and_not_read_is_skipped() {
        let bytes = [0x1f, 0x05, 0x1f, 0x07];
        let mut records = Records::new(&bytes);
        assert!(matches!(records.next(), Some(Record::CodecZenohOam(_))));
        let Some(Record::CodecZenohOam(second)) = records.next() else {
            panic!("the second frame is an OAM record");
        };
        assert_eq!(second.read().id, 7);
        assert!(records.next().is_none());
        assert_eq!((records.verdict(), records.consumed()), (Ok(()), 4));
    }

    #[test]
    fn what_the_hook_refuses_is_the_sequences_verdict() {
        // The first record's second extension is refused; the record after it
        // is not read.
        let mut hook = Seen::refusing(0x02);
        assert_eq!(
            oam_ids(&[0x9f, 0x05, 0x81, 0x02, 0x1f, 0x07], &mut hook),
            (vec![], Err(CodecError::ChainEntryRefused), 0)
        );
        assert_eq!(hook.entries.len(), 2);
    }

    #[test]
    fn a_record_read_spanned_holds_its_own_bytes_beside_its_view() {
        // An OAM frame with two unit extensions, and one with none.
        let bytes = [0x9f, 0x05, 0x81, 0x02, 0x1f, 0x07];
        let mut records = Records::new(&bytes);
        let mut hook = Seen::admitting();
        let Some(Record::CodecZenohOam(first)) = records.next() else {
            panic!("the first frame is an OAM record");
        };
        let (view, span) = first
            .read_spanned_with(&mut hook)
            .expect("the first frame is whole");
        assert_eq!((view.id, span), (5, &bytes[..4]));
        assert_eq!(hook.entries.len(), 2);
        let Some(Record::CodecZenohOam(second)) = records.next() else {
            panic!("the second frame is an OAM record");
        };
        let (view, span) = second.read_spanned().expect("the second frame is whole");
        assert_eq!((view.id, span), (7, &bytes[4..]));
        assert!(records.next().is_none());
        assert_eq!((records.verdict(), records.consumed()), (Ok(()), 6));

        // The hook refuses the first frame's second extension: the read
        // answers that refusal, and the sequence reads nothing whole.
        let mut refusing = Seen::refusing(0x02);
        let mut records = Records::new(&bytes);
        let Some(Record::CodecZenohOam(first)) = records.next() else {
            panic!("the first frame is an OAM record");
        };
        assert_eq!(
            first
                .read_spanned_with(&mut refusing)
                .map(|(view, span)| (view.id, span)),
            Err(CodecError::ChainEntryRefused)
        );
        assert!(records.next().is_none());
        assert_eq!(records.consumed(), 0);
    }

    #[test]
    fn a_record_is_a_handle_and_its_arm() {
        let size = core::mem::size_of::<Record<'_, '_>>();
        assert!(size <= 2 * core::mem::size_of::<usize>(), "{size} bytes");
    }

    #[test]
    fn a_view_decoded_with_a_hook_shows_it_each_entry_and_answers_its_refusal() {
        let bytes = [0x9f, 0x05, 0x81, 0x02];
        let mut hook = Seen::admitting();
        let mut cursor = SceCursor::new(&bytes);
        let mut view = CodecZenohOamView::new();
        assert_eq!(
            CodecZenohOamView::decode_with(&mut cursor, &mut view, &mut hook),
            Ok(())
        );
        assert_eq!((view.id, cursor.remaining()), (5, 0));
        assert_eq!(hook.entries.len(), 2);

        // Refused at the first entry: the frame is refused there, the hook is
        // shown nothing after it, and the cursor does not move.
        let mut refusing = Seen::refusing(0x81);
        let mut cursor = SceCursor::new(&bytes);
        assert_eq!(
            CodecZenohOamView::decode_with(&mut cursor, &mut view, &mut refusing),
            Err(CodecError::ChainEntryRefused)
        );
        assert_eq!(cursor.remaining(), 4);
        assert_eq!(refusing.entries, vec![(OAM_EXTENSIONS, vec![0x81])]);
    }
}

/// A network message read as its dispatch (docs/adr/0202): the arm its MID
/// names is read as that arm's view and handed to the visitor's method of it,
/// the view of no other arm made, and a MID no arm names is handed to `other`
/// with the catch-all's view. A frame an arm's read refuses is handed to no
/// method and leaves the cursor where the frame starts.
mod dispatch {
    use super::codecs::codec_zenoh_declare::CodecZenohDeclareView;
    use super::codecs::codec_zenoh_interest::CodecZenohInterestView;
    use super::codecs::codec_zenoh_network_envelope::{
        CodecZenohNetworkEnvelopeUnknownTag as UnknownTag,
        CodecZenohNetworkEnvelopeView as Envelope, CodecZenohNetworkEnvelopeVisitor as Visitor,
    };
    use super::codecs::codec_zenoh_oam::CodecZenohOamView;
    use super::codecs::codec_zenoh_push::CodecZenohPushView;
    use super::codecs::codec_zenoh_request::CodecZenohRequestView;
    use super::codecs::codec_zenoh_response::CodecZenohResponseView;
    use super::codecs::codec_zenoh_response_final::CodecZenohResponseFinalView;
    use sce_forge_runtime::codec::{
        AdmissionSet, ByDocument, BySet, ChainHook, ChainSite, CodecError, EntryRefused, SceCursor,
    };

    /// What the visitor was handed: an OAM frame's id, the tag and id of a
    /// frame no arm names, or the arm of any other frame.
    #[derive(Debug, PartialEq)]
    enum Handed {
        Oam(u16),
        Other { tag: u8, id: u16 },
        Arm(&'static str),
    }

    /// A visitor that names what it was handed and counts the frames it was
    /// handed.
    #[derive(Default)]
    struct Named {
        handed: usize,
    }

    impl Named {
        fn arm(&mut self, arm: &'static str) -> Handed {
            self.handed += 1;
            Handed::Arm(arm)
        }
    }

    impl<'f, H> Visitor<'f, H> for Named {
        type Out = Handed;

        fn visit_codec_zenoh_interest(
            &mut self,
            _view: CodecZenohInterestView<'f>,
            _hook: &mut H,
        ) -> Handed {
            self.arm("interest")
        }

        fn visit_codec_zenoh_response_final(
            &mut self,
            _view: CodecZenohResponseFinalView<'f>,
            _hook: &mut H,
        ) -> Handed {
            self.arm("response final")
        }

        fn visit_codec_zenoh_response(
            &mut self,
            _view: CodecZenohResponseView<'f>,
            _hook: &mut H,
        ) -> Handed {
            self.arm("response")
        }

        fn visit_codec_zenoh_request(
            &mut self,
            _view: CodecZenohRequestView<'f>,
            _hook: &mut H,
        ) -> Handed {
            self.arm("request")
        }

        fn visit_codec_zenoh_push(&mut self, _view: CodecZenohPushView, _hook: &mut H) -> Handed {
            self.arm("push")
        }

        fn visit_codec_zenoh_declare(
            &mut self,
            _view: CodecZenohDeclareView<'f>,
            _hook: &mut H,
        ) -> Handed {
            self.arm("declare")
        }

        fn visit_codec_zenoh_oam(&mut self, view: CodecZenohOamView<'f>, _hook: &mut H) -> Handed {
            self.handed += 1;
            Handed::Oam(view.id)
        }

        fn other(&mut self, tag: UnknownTag, view: CodecZenohOamView<'f>, _hook: &mut H) -> Handed {
            self.handed += 1;
            Handed::Other {
                tag: tag.get(),
                id: view.id,
            }
        }
    }

    /// A hook shown every entry of every chain a network message's read
    /// reaches, which counts them and refuses the entry whose first byte is
    /// `refuse`.
    struct Counted {
        shown: usize,
        refuse: Option<u8>,
    }

    impl<'f, E: ?Sized> ChainHook<'f, E> for Counted {
        fn entry(
            &mut self,
            _site: ChainSite,
            _entry: &E,
            bytes: &'f [u8],
        ) -> Result<(), EntryRefused> {
            self.shown += 1;
            match (self.refuse, bytes.first()) {
                (Some(refused), Some(&first)) if refused == first => Err(EntryRefused),
                _ => Ok(()),
            }
        }
    }

    #[test]
    fn each_frame_is_handed_to_the_method_of_the_arm_its_mid_names() {
        // Two OAM frames: the header (MID 0x1f, no extension) and the id.
        let bytes = [0x1f, 0x05, 0x1f, 0x07];
        let mut cursor = SceCursor::new(&bytes);
        let mut visitor = Named::default();
        assert_eq!(
            Envelope::dispatch(&mut cursor, &mut visitor),
            Ok(Handed::Oam(5))
        );
        assert_eq!(cursor.remaining(), 2);
        assert_eq!(
            Envelope::dispatch(&mut cursor, &mut visitor),
            Ok(Handed::Oam(7))
        );
        assert_eq!((cursor.remaining(), visitor.handed), (0, 2));
    }

    #[test]
    fn a_mid_no_arm_names_is_handed_to_other_with_the_catch_alls_view() {
        // MID 1 is no network message's: the catch-all reads the frame as an
        // OAM body, id 5, and is handed the MID it was read for.
        let bytes = [0x01, 0x05];
        let mut cursor = SceCursor::new(&bytes);
        assert_eq!(
            Envelope::dispatch(&mut cursor, &mut Named::default()),
            Ok(Handed::Other { tag: 0x01, id: 5 })
        );
        assert_eq!(cursor.remaining(), 0);
    }

    #[test]
    fn a_refused_frame_is_handed_to_no_method_and_the_cursor_does_not_move() {
        let mut visitor = Named::default();
        let mut cursor = SceCursor::new(&[0x1f]);
        assert_eq!(
            Envelope::dispatch(&mut cursor, &mut visitor),
            Err(CodecError::NeedMoreBytes)
        );
        assert_eq!(cursor.remaining(), 1);
        let mut empty = SceCursor::new(&[]);
        assert_eq!(
            Envelope::dispatch(&mut empty, &mut visitor),
            Err(CodecError::NeedMoreBytes)
        );
        assert_eq!(visitor.handed, 0);
    }

    #[test]
    fn each_chain_entry_of_the_arm_is_shown_to_the_hook_it_is_read_with() {
        // `Z` set, id 5, and two unit extensions: 1 with `Z` (another
        // follows), then 2.
        let bytes = [0x9f, 0x05, 0x81, 0x02];
        let mut hook = Counted {
            shown: 0,
            refuse: None,
        };
        let mut cursor = SceCursor::new(&bytes);
        assert_eq!(
            Envelope::dispatch_with(&mut cursor, &mut hook, &mut Named::default()),
            Ok(Handed::Oam(5))
        );
        assert_eq!((hook.shown, cursor.remaining()), (2, 0));

        // Refused at the first entry: the frame is refused there, no method is
        // handed it, and the cursor does not move.
        let mut refusing = Counted {
            shown: 0,
            refuse: Some(0x81),
        };
        let mut visitor = Named::default();
        let mut cursor = SceCursor::new(&bytes);
        assert_eq!(
            Envelope::dispatch_with(&mut cursor, &mut refusing, &mut visitor),
            Err(CodecError::ChainEntryRefused)
        );
        assert_eq!(
            (refusing.shown, cursor.remaining(), visitor.handed),
            (1, 4, 0)
        );
    }

    /// What a dispatch of one frame tells: its answer, what the cursor leaves,
    /// how many entries the hook was shown and how many frames the visitor was
    /// handed.
    type Told = (Result<Handed, CodecError>, usize, usize, usize);

    /// `bytes` dispatched by `dispatch` with a hook that refuses the entry
    /// whose first byte is `refuse`.
    fn told<'f>(
        bytes: &'f [u8],
        refuse: Option<u8>,
        dispatch: impl FnOnce(
            &mut SceCursor<'f>,
            &mut Counted,
            &mut Named,
        ) -> Result<Handed, CodecError>,
    ) -> Told {
        let mut cursor = SceCursor::new(bytes);
        let mut hook = Counted { shown: 0, refuse };
        let mut visitor = Named::default();
        let answer = dispatch(&mut cursor, &mut hook, &mut visitor);
        (answer, cursor.remaining(), hook.shown, visitor.handed)
    }

    /// docs/adr/0202, amendment of 2026-12-25. Turns red where `dispatch_by`
    /// hands a frame to another method than `dispatch_with`, or shows the hook
    /// its entries otherwise.
    #[test]
    fn a_frame_dispatched_by_an_admission_is_visited_as_one_dispatched_with_the_hook() {
        // An OAM frame of two entries, cut short at each byte and whole; the
        // same frame under a MID no arm names; and a response final, its MID
        // and a request id.
        let frames: [&[u8]; 7] = [
            &[],
            &[0x9f],
            &[0x9f, 0x05],
            &[0x9f, 0x05, 0x81],
            &[0x9f, 0x05, 0x81, 0x02],
            &[0x81, 0x05, 0x81, 0x02],
            &[0x1a, 0x05],
        ];
        for bytes in frames {
            for refuse in [None, Some(0x81), Some(0x02)] {
                let with = told(bytes, refuse, |cursor, hook, visitor| {
                    Envelope::dispatch_with(cursor, hook, visitor)
                });
                let document = told(bytes, refuse, |cursor, hook, visitor| {
                    Envelope::dispatch_by(ByDocument, cursor, hook, visitor)
                });
                let set = told(bytes, refuse, |cursor, hook, visitor| {
                    Envelope::dispatch_by(BySet(&AdmissionSet::DOCUMENT), cursor, hook, visitor)
                });
                assert_eq!(document, with, "{bytes:02x?}, refusing {refuse:02x?}");
                assert_eq!(set, with, "{bytes:02x?}, refusing {refuse:02x?}");
            }
        }
        // The two frames of entries are told apart by their answers.
        let answer = |bytes| {
            told(bytes, None, |cursor, hook, visitor| {
                Envelope::dispatch_by(ByDocument, cursor, hook, visitor)
            })
        };
        assert_eq!(answer(frames[4]), (Ok(Handed::Oam(5)), 0, 2, 1));
        assert_eq!(
            answer(frames[5]),
            (Ok(Handed::Other { tag: 0x01, id: 5 }), 0, 2, 1)
        );
    }
}
