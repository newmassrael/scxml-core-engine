// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0137, amendment of 2026-12-13: a codec whose document states that
//! its frames are exchanged a bounded number of times over a link's life
//! (`sce:frequency="per-link"`) has each Rust entry point that reads a whole
//! frame of it out of line and marked cold, so a caller that reads it among the
//! messages of a link holds a call and not a copy of its read. Nothing else of
//! the generated text moves: the same document without the statement prints the
//! same code but for the two attributes on each such entry point.
//!
//! The documents are fixtures of the tree, each read again with the statement
//! written on its root's line, so every line the generated text maps to its
//! source stays where it was.

use std::path::{Path, PathBuf};

use sce_build::forge::model::{CodecFrequency, ForgeDocument};
use sce_build::forge::parser::parse_forge;
use sce_build::forge::{pseudo, unpseudo};
use sce_build::generator::Language;
use sce_build::{DocumentLabel, ForgeCompileOptions};

/// The statement, as a document writes it.
const PER_LINK: &str = r#" sce:frequency="per-link""#;

/// The root's kind, after which the statement is written on the same line.
const KIND: &str = r#"sce:kind="codec""#;

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build is at the repository root")
        .to_path_buf()
}

/// A fixture of the tree: its folder, its codec's name and its text.
struct Fixture {
    dir: PathBuf,
    name: &'static str,
    text: String,
}

impl Fixture {
    fn at(folder: &str, name: &'static str) -> Self {
        let dir = repository().join(folder);
        let path = dir.join(format!("{name}.scxml"));
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("{} is readable: {e}", path.display()));
        Self { dir, name, text }
    }

    /// The text with the statement written after the root's kind.
    fn per_link(&self) -> String {
        assert_eq!(
            self.text.matches(KIND).count(),
            1,
            "{} names its kind once",
            self.name
        );
        self.text.replacen(KIND, &format!("{KIND}{PER_LINK}"), 1)
    }

    /// The Rust `text` generates, read as this fixture, every file joined.
    fn rust(&self, text: &str) -> String {
        let options = ForgeCompileOptions {
            views: true,
            ..Default::default()
        };
        sce_build::compile_forge_with_imports(
            text,
            DocumentLabel::symmetric(self.name),
            Language::Rust,
            &self.dir,
            &options,
        )
        .unwrap_or_else(|e| panic!("{} generates for Rust: {e}", self.name))
        .files
        .into_iter()
        .filter(|(file, _)| file.ends_with(".rs"))
        .map(|(_, code)| code)
        .collect::<Vec<_>>()
        .join("\n")
    }
}

/// The entry points that read a whole frame, as the generated text opens each.
const ENTRY_POINTS: [&str; 4] = [
    "pub fn decode(",
    "pub fn decode<",
    "pub fn decode_into",
    "pub fn decode_with",
];

/// The grammar codec's read of a whole text, a function of the module.
const TEXT_READ: &str = "pub fn read<'w";

/// The lines that open each entry point of `code` that reads a whole frame.
fn entry_lines(code: &str) -> Vec<usize> {
    code.lines()
        .enumerate()
        .filter(|(_, line)| {
            let line = line.trim_start();
            ENTRY_POINTS.iter().any(|entry| line.starts_with(entry)) || line.starts_with(TEXT_READ)
        })
        .map(|(at, _)| at)
        .collect()
}

/// `code` with each `#[cold]` line and the `#[inline(never)]` line after it
/// taken out.
fn without_cold(code: &str) -> String {
    let lines: Vec<&str> = code.lines().collect();
    let mut out: Vec<&str> = Vec::new();
    let mut at = 0;
    while at < lines.len() {
        if lines[at].trim() == "#[cold]"
            && lines.get(at + 1).map(|l| l.trim()) == Some("#[inline(never)]")
        {
            at += 2;
            continue;
        }
        out.push(lines[at]);
        at += 1;
    }
    out.join("\n")
}

/// For each fixture, with the number of entry points that read a whole frame
/// it prints: the positional codec's owned `decode` and `decode_into` and its
/// view's `decode`, `decode_into` and `decode_with`; the CBOR map's and the
/// content-line component's `decode` and `decode_into`; the grammar codec's
/// `read`.
fn fixtures() -> Vec<(Fixture, usize)> {
    vec![
        (
            Fixture::at("tests/forge/resources", "codec_tlv_chain_basic"),
            5,
        ),
        (Fixture::at("tests/forge/resources", "codec_cbor_map"), 2),
        (
            Fixture::at("tests/forge/resources", "codec_content_line_open"),
            2,
        ),
        (
            Fixture::at(
                "sce-build/tests/fixtures/static_datamodel",
                "codec_semver_text",
            ),
            1,
        ),
    ]
}

/// Each entry point that reads a whole frame of a per-link codec is preceded by
/// `#[cold]` and `#[inline(never)]`, no other function is, and a codec that
/// states nothing has neither anywhere.
///
/// Turns red where a template of the four Rust codec printers drops the
/// `frame_read_cold` block before an entry point, or where the context of one
/// of them leaves `frame_read_cold` out (`generator.rs`, `cbor_codec.rs`,
/// `content_line_codec.rs`, `grammar_codec.rs`).
#[test]
fn each_read_of_a_whole_frame_of_a_per_link_codec_is_cold_and_out_of_line() {
    for (fixture, expected) in fixtures() {
        let plain = fixture.rust(&fixture.text);
        assert!(
            !plain.contains("#[cold]"),
            "{} states no frequency and is printed with a cold function",
            fixture.name
        );
        let cold = fixture.rust(&fixture.per_link());
        let lines: Vec<&str> = cold.lines().collect();
        let entries = entry_lines(&cold);
        assert_eq!(
            entries.len(),
            expected,
            "{} prints {} entry points that read a whole frame:\n{cold}",
            fixture.name,
            entries.len()
        );
        for at in &entries {
            // An attribute stands between a function's doc and its line.
            let attributes: Vec<&str> = lines[..*at]
                .iter()
                .rev()
                .map(|line| line.trim())
                .take_while(|line| line.starts_with("#["))
                .collect();
            assert!(
                attributes.contains(&"#[cold]") && attributes.contains(&"#[inline(never)]"),
                "{}: `{}` is not cold and out of line",
                fixture.name,
                lines[*at].trim()
            );
        }
        assert_eq!(
            cold.matches("#[cold]").count(),
            expected,
            "{}: a function that reads no whole frame is cold:\n{cold}",
            fixture.name
        );
    }
}

/// The statement moves nothing of the generated text but the attributes: the
/// bytes a frame is read from and written to, the refusals and their texts are
/// those of the same codec that states nothing.
///
/// Turns red where a printer reads `frame_read_cold` for anything other than
/// the attributes of an entry point, or where the parser reads the statement
/// into anything that moves another line.
#[test]
fn a_per_link_codec_prints_the_code_of_the_same_codec_but_for_its_attributes() {
    for (fixture, _) in fixtures() {
        let plain = fixture.rust(&fixture.text);
        let cold = fixture.rust(&fixture.per_link());
        assert_eq!(
            without_cold(&cold),
            plain.lines().collect::<Vec<_>>().join("\n"),
            "{}: the statement moved more than the attributes",
            fixture.name
        );
    }
}

/// The parser reads the two values the schema enumerates, a third is refused by
/// name rather than read as the default, and the page writes the
/// statement and reads it back, for a codec of each wire layout the page
/// writes.
///
/// Turns red where `parse_frequency` of `parser.rs` reads `per-link` as anything
/// else, where `pseudo.rs` leaves `per-link` off a codec's
/// head, or where `states_frequency` of `unpseudo.rs` does not read it back.
#[test]
fn the_statement_is_read_refused_and_written_on_the_page() {
    let label = |name| DocumentLabel {
        identifier: name,
        diagnostic_label: name,
    };
    let mut pages = 0;
    for (fixture, _) in fixtures() {
        let parsed = |text: &str| match parse_forge(text, label(fixture.name)) {
            Ok(Some(ForgeDocument::Codec(m))) => m,
            other => panic!("{} is a codec: {other:?}", fixture.name),
        };
        assert_eq!(
            parsed(&fixture.text).frequency,
            CodecFrequency::PerMessage,
            "{} states no frequency",
            fixture.name
        );
        let per_link = parsed(&fixture.per_link());
        assert_eq!(
            per_link.frequency,
            CodecFrequency::PerLink,
            "{}",
            fixture.name
        );
        let stated = parsed(&fixture.text.replacen(
            KIND,
            &format!(r#"{KIND} sce:frequency="per-message""#),
            1,
        ));
        assert_eq!(
            stated.frequency,
            CodecFrequency::PerMessage,
            "{}",
            fixture.name
        );

        let refused = match parse_forge(
            &fixture
                .text
                .replacen(KIND, &format!(r#"{KIND} sce:frequency="per-frame""#), 1),
            label(fixture.name),
        ) {
            Err(e) => e.to_string(),
            Ok(other) => panic!(
                "{}: a frequency no value names is read: {other:?}",
                fixture.name
            ),
        };
        // The schema refuses it first, where the build validates; the parser's own
        // refusal, for a build that does not, is held by `parser.rs`.
        assert!(
            refused.contains("frequency") && refused.contains("'per-frame'"),
            "{}: the refusal does not name the statement: {refused}",
            fixture.name
        );

        // The page, where the page writes the codec at all.
        if let Ok(page) = pseudo::render(&ForgeDocument::Codec(per_link)) {
            pages += 1;
            assert!(
                page.lines()
                    .any(|line| line.starts_with("codec ") && line.contains(" per-link")),
                "{}: the page's head leaves the statement off:\n{page}",
                fixture.name
            );
            match unpseudo::parse(&page) {
                Ok(ForgeDocument::Codec(back)) => assert_eq!(
                    back.frequency,
                    CodecFrequency::PerLink,
                    "{}: the page does not read the statement back:\n{page}",
                    fixture.name
                ),
                other => panic!("{}: the page reads back as {other:?}", fixture.name),
            }
        }
    }
    assert!(
        pages > 0,
        "no fixture's page was written, so none was read back"
    );
}
