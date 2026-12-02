// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// Round trips through the table of a codec's value's layout (docs/adr/0180,
// D8). `build.rs` writes one line for each codec of the catalog the table build
// lays out. For each, over the frames the corpus's byte model writes
// (`numerical_reference.json`, its committed `sources`) and the frames the
// codec's document gives:
//
// 1. a frame in the canonical form decodes without refusal and encodes again to
//    itself;
// 2. the value it decodes to, encoded and decoded, is the value;
// 3. a value read over another in place (`decode_into`, the runtime's
//    `read_in_place`) is the value read fresh, whatever the place held;
//
// and over seeded random frames, their prefixes and their one-byte changes,
// every frame decoded whose encode is admitted encodes to a frame the encode
// keeps: decoded and encoded again, the bytes are the same.
//
// Gated on `alloc` like the other round-trip tests.
#![cfg(feature = "alloc")]

mod table_forms;

use sce_forge_runtime::codec::{SceCursor, VecSink};
use table_forms::{corpus_frames, sweep, Answer};

include!(concat!(env!("OUT_DIR"), "/table_forms/trees_tables.rs"));

/// One generated test: the codec `$name`, laid out as `$table`, held over the
/// frames its corpus and `$seeds` give and the frames `$pool` draws.
macro_rules! table_round_trip {
    ($name:ident, $table:ty, $pool:expr, $seeds:expr) => {
        #[test]
        #[allow(non_snake_case)]
        fn $name() {
            let mut canonical: Vec<Vec<u8>> = $seeds;
            canonical.extend(corpus_frames(stringify!($name)));
            let mut values: Vec<$table> = Vec::new();
            for frame in &canonical {
                let value = <$table>::decode(&mut SceCursor::new(frame)).unwrap_or_else(|e| {
                    panic!("a canonical frame {frame:02x?} is refused: {e:?}")
                });
                let mut written = Vec::new();
                value
                    .encode(&mut VecSink::new(&mut written))
                    .answer()
                    .unwrap_or_else(|e| panic!("the value of frame {frame:02x?} is refused: {e:?}"));
                assert_eq!(&written, frame, "a canonical frame is not written back");
                let again = <$table>::decode(&mut SceCursor::new(&written))
                    .unwrap_or_else(|e| panic!("the frame written is refused: {e:?}"));
                assert_eq!(again, value, "the value encoded and decoded is another, frame {frame:02x?}");
                values.push(value);
            }
            for (held, frame) in values.iter().zip(&canonical) {
                for (fresh, over) in values.iter().zip(&canonical) {
                    let mut place = held.clone();
                    <$table>::decode_into(&mut SceCursor::new(over), &mut place).unwrap_or_else(|e| {
                        panic!("frame {over:02x?} read over frame {frame:02x?} is refused: {e:?}")
                    });
                    assert_eq!(
                        &place, fresh,
                        "frame {over:02x?} read over the value of frame {frame:02x?} is another value"
                    );
                }
            }
            let accepted = sweep($pool, canonical, |frame| {
                let Ok(value) = <$table>::decode(&mut SceCursor::new(frame)) else {
                    return false;
                };
                let mut written = Vec::new();
                if value.encode(&mut VecSink::new(&mut written)).answer().is_ok() {
                    let again = <$table>::decode(&mut SceCursor::new(&written)).unwrap_or_else(|e| {
                        panic!("the frame written for {frame:02x?} is refused: {e:?}")
                    });
                    let mut kept = Vec::new();
                    again
                        .encode(&mut VecSink::new(&mut kept))
                        .answer()
                        .unwrap_or_else(|e| panic!("the encode refuses its own frame, from {frame:02x?}: {e:?}"));
                    assert_eq!(kept, written, "the encode does not keep its own frame, from {frame:02x?}");
                }
                true
            });
            assert!(
                accepted > 0,
                "no frame of {} was accepted, so nothing was held",
                stringify!($name)
            );
        }
    };
}

include!(concat!(env!("OUT_DIR"), "/table_forms/round_trip.rs"));

/// The catalog holds codecs the table build lays out, so the round trips hold
/// something.
#[test]
fn the_catalog_holds_codecs_read_by_their_tables() {
    assert!(!LAID_OUT.is_empty(), "no codec of the catalog is a table");
}
