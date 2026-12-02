// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// The table form held to the printed form (docs/adr/0180, D8). `build.rs`
// generates every codec of the catalog twice from one plan, printed and as a
// table of its value's layout read and written by the runtime's one
// interpreter, and writes one line for each codec the table build lays out. For
// each, every frame the corpus and the codec's document give, the frame its
// default value encodes to, seeded random frames, and every prefix and
// one-byte change of each frame accepted, is read by both forms, which must
// agree on:
//
// 1. the decoded value (by its `Debug` text, the two forms being two types of
//    one text), or the kind of the refusal;
// 2. the verdict of the encode of that value and the bytes it writes, none
//    where it refuses;
// 3. the bytes the encode is counted to write, by the printed `measure` and by
//    the table's.
//
// Gated on `alloc` like the other round-trip tests.
#![cfg(feature = "alloc")]

mod table_forms;

use sce_forge_runtime::codec::{SceCursor, VecSink};
use table_forms::{corpus_frames, sweep, Answer};

include!(concat!(env!("OUT_DIR"), "/table_forms/trees_printed.rs"));
include!(concat!(env!("OUT_DIR"), "/table_forms/trees_tables.rs"));

/// Read `$frame` by the printed form `$printed`, whose wire is `$wire`, and by
/// the table form `$table`, and hold the two to one answer. Evaluates to whether
/// the frame decoded.
macro_rules! agree_forms {
    ($printed:ty, $wire:ty, $table:ty, $frame:expr) => {{
        let frame: &[u8] = $frame;
        let printed = <$printed>::decode(&mut SceCursor::new(frame));
        let table = <$table>::decode(&mut SceCursor::new(frame));
        match (printed, table) {
            (Ok(printed), Ok(table)) => {
                assert_eq!(
                    format!("{table:?}"),
                    format!("{printed:?}"),
                    "the table decodes another value from frame {frame:02x?}"
                );
                let mut by_printed = Vec::new();
                let printed_verdict = printed.encode(&mut VecSink::new(&mut by_printed)).answer();
                let mut by_table = Vec::new();
                let table_verdict = table.encode(&mut VecSink::new(&mut by_table)).answer();
                assert_eq!(
                    table_verdict, printed_verdict,
                    "the table's encode answers another verdict, frame {frame:02x?}"
                );
                assert_eq!(
                    by_table, by_printed,
                    "the table's encode writes other bytes, frame {frame:02x?}"
                );
                if table_verdict.is_err() {
                    assert!(
                        by_table.is_empty(),
                        "the table's refused encode wrote {by_table:02x?}, frame {frame:02x?}"
                    );
                }
                assert_eq!(
                    ::sce_forge_runtime::table::measure(&table),
                    <$wire>::measure(&printed).answer().map(|m| m.len()),
                    "the table counts other bytes, frame {frame:02x?}"
                );
                true
            }
            (Err(printed), Err(table)) => {
                assert_eq!(
                    table, printed,
                    "the table refuses frame {frame:02x?} as another kind"
                );
                false
            }
            (printed, table) => panic!(
                "the forms disagree on frame {frame:02x?}: printed {:?}, table {:?}",
                printed.map(|_| ()),
                table.map(|_| ())
            ),
        }
    }};
}

/// One generated test, `$test`: a form of the codec `$name` (its value, or
/// its view), printed as `$printed` with its wire `$wire` and laid out as
/// `$table`, swept from `$seeds` and `$pool` and the frames the corpus holds
/// for the codec.
macro_rules! table_differential {
    ($test:ident, $name:ident, $printed:ty, $wire:ty, $table:ty, $pool:expr, $seeds:expr) => {
        #[test]
        #[allow(non_snake_case)]
        fn $test() {
            let mut given: Vec<Vec<u8>> = $seeds;
            given.extend(corpus_frames(stringify!($name)));
            let mut by_default = Vec::new();
            if <$printed>::default()
                .encode(&mut VecSink::new(&mut by_default))
                .answer()
                .is_ok()
            {
                given.push(by_default);
            }
            let accepted = sweep($pool, given, |frame| {
                agree_forms!($printed, $wire, $table, frame)
            });
            assert!(
                accepted > 0,
                "no frame of {} was accepted, so nothing was compared",
                stringify!($test)
            );
        }
    };
}

include!(concat!(env!("OUT_DIR"), "/table_forms/differential.rs"));

/// The catalog holds codecs the table build lays out, so the forms are
/// compared at all.
#[test]
fn the_catalog_holds_codecs_read_by_their_tables() {
    assert!(!LAID_OUT.is_empty(), "no codec of the catalog is a table");
}

/// The catalog holds codecs whose own view the table build lays out, so a
/// view read and written by its table is compared at all (docs/adr/0180, D2).
#[test]
fn the_catalog_holds_views_read_by_their_tables() {
    assert!(
        !VIEWS_LAID_OUT.is_empty(),
        "no view of the catalog is a table"
    );
}
