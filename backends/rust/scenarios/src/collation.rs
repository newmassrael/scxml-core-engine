// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! docs/adr/0158, D7: the order a host shows a list of texts in, held to the test of the root
//! collation CLDR publishes (`unicode/cldr/uca`, at the version `unicode/pin.toml` names). No
//! machine is run: a machine orders texts by their bytes, and a person's order is the host's.
//! `tests/collation.rs` runs the check as a test of its name, and the wasm32 module runs it by its
//! name, so a list is shown in one order on both.

use std::cmp::Ordering;

use sce_forge_runtime::message_text::Collator;

use crate::checks::Checks;

/// A file of the test: what its name ends in, its texts, and the order it is of.
struct OrderedTexts {
    settings: &'static str,
    lines: &'static str,
    collator: fn(&str) -> Option<Collator>,
    /// How many of its lines hold a text.
    texts: usize,
}

const FILES: [OrderedTexts; 2] = [
    OrderedTexts {
        settings: "NON_IGNORABLE",
        lines: include_str!(
            "../../../../unicode/cldr/uca/CollationTest_CLDR_NON_IGNORABLE_SHORT.txt"
        ),
        collator: Collator::new,
        texts: 206_268,
    },
    OrderedTexts {
        settings: "SHIFTED",
        lines: include_str!("../../../../unicode/cldr/uca/CollationTest_CLDR_SHIFTED_SHORT.txt"),
        collator: Collator::with_punctuation_last,
        texts: 227_779,
    },
];

/// The lines of each file that hold an unpaired surrogate, which no text of this runtime is.
const UNPAIRED: usize = 30;

/// Each line of the root collation's test sorts at or after the one before it, in the file of each
/// setting.
///
/// A line is the code points of one text in hexadecimal. The test holds an implementation to texts
/// that are ill-formed too, each an unpaired surrogate, which a Rust text cannot hold: those lines
/// are passed over, and counted, so a file read wrongly is no file that passes.
pub fn every_line_of_the_cldr_collation_test_sorts_after_the_one_before() {
    for file in &FILES {
        let root = (file.collator)("und").expect("the root is a language");
        let mut before: Option<(usize, String)> = None;
        let (mut texts, mut unpaired) = (0, 0);
        let mut wrong = Vec::new();
        for (at, line) in (1..).zip(file.lines.lines()) {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let code_points = line.split(' ').map(|written| {
                u32::from_str_radix(written, 16)
                    .unwrap_or_else(|error| panic!("{} line {at}: {error}", file.settings))
            });
            let Some(text) = code_points.map(char::from_u32).collect::<Option<String>>() else {
                unpaired += 1;
                continue;
            };
            texts += 1;
            if let Some((line_before, earlier)) = &before {
                if root.compare(earlier, &text) == Ordering::Greater {
                    wrong.push(format!(
                        "line {at}, {}, sorts before line {line_before}, {}",
                        text.escape_unicode(),
                        earlier.escape_unicode()
                    ));
                }
            }
            before = Some((at, text));
        }
        assert!(
            wrong.is_empty(),
            "{}: {} lines, the first {:#?}",
            file.settings,
            wrong.len(),
            &wrong[..wrong.len().min(20)]
        );
        assert_eq!(
            (texts, unpaired),
            (file.texts, UNPAIRED),
            "{}: the texts compared and the lines that are none",
            file.settings
        );
    }
}

/// The check, by its name.
pub const CHECKS: Checks = Checks::new(
    "the order a host shows texts in",
    &[(
        "every_line_of_the_cldr_collation_test_sorts_after_the_one_before",
        every_line_of_the_cldr_collation_test_sorts_after_the_one_before as fn(),
    )],
);
