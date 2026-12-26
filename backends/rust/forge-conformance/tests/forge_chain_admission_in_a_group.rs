// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// Gated on `alloc` like the other generated-codec tests of this crate.
#![cfg(feature = "alloc")]

//! A chain that states which entries it admits is judged, shown and kept alike
//! wherever a value holds it (docs/adr/0229, amendment of 2026-12-26): in the
//! arms of a group its own entry decides (docs/adr/0065 section 6, R6), as the
//! entry's place among the others or whole, or beside a field in the one arm
//! of its header's flag (R4).
//!
//! The frames of `codec_admission_told_apart` and `codec_admission_beside`, and
//! what a participant's read shows and keeps of each, are the corpus's
//! (`tests/forge/conformance/numerical_reference.json`), written by
//! `binary_model.py`. Each frame is read here by a view, as a participant and as
//! an observer, with a hook that notes each entry it is shown.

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
    pub mod codec_admission_told_apart {
        include!(concat!(env!("OUT_DIR"), "/codec_admission_told_apart.rs"));
    }
    pub mod codec_admission_beside {
        include!(concat!(env!("OUT_DIR"), "/codec_admission_beside.rs"));
    }
}

use codecs::codec_admission_beside::{
    CodecAdmissionBesideView, CODEC_ADMISSION_BESIDE_EXTENSIONS_SITE,
};
use codecs::codec_admission_told_apart::{
    CodecAdmissionToldApartView, CODEC_ADMISSION_TOLD_APART_EXTENSIONS_SITE,
};
use codecs::codec_zenoh_ext_entry::CodecZenohExtEntryView;
use sce_forge_runtime::codec::{ChainHook, ChainSite, CodecError, EntryRefused, SceCursor};
use serde_json::Value;

/// The header of each entry the hook is shown, each at the chain `site`.
struct Shown {
    site: ChainSite,
    headers: Vec<u8>,
}

impl<'f> ChainHook<'f, CodecZenohExtEntryView<'f>> for Shown {
    fn entry(
        &mut self,
        site: ChainSite,
        entry: &CodecZenohExtEntryView<'f>,
        _bytes: &'f [u8],
    ) -> Result<(), EntryRefused> {
        assert_eq!(site, self.site);
        self.headers.push(entry.header);
        Ok(())
    }
}

/// What the view of a codec answers of one frame: its verdict, the header of
/// each entry its hook was shown and of the entries it keeps, and the bytes the
/// read left.
struct Read {
    verdict: Result<(), CodecError>,
    shown: Vec<u8>,
    marker: Option<u8>,
    number: Option<u8>,
    left: usize,
}

/// The read of a frame by the view `$view`, whose chain is at `$site`, as an
/// observer where `observing` says so and as a participant otherwise.
macro_rules! reader {
    ($read:ident, $view:ident, $site:expr) => {
        fn $read(frame: &[u8], observing: bool) -> Read {
            let mut hook = Shown {
                site: $site,
                headers: Vec::new(),
            };
            let mut view = $view::default();
            let mut cursor = SceCursor::new(frame);
            if observing {
                cursor = cursor.observing();
            }
            let verdict = $view::decode_with(&mut cursor, &mut view, &mut hook);
            Read {
                verdict,
                shown: hook.headers,
                marker: view.marker.as_option().map(|entry| entry.header),
                number: view.number.as_option().map(|entry| entry.header),
                left: cursor.remaining(),
            }
        }
    };
}

reader!(
    told_apart,
    CodecAdmissionToldApartView,
    CODEC_ADMISSION_TOLD_APART_EXTENSIONS_SITE
);
reader!(
    beside,
    CodecAdmissionBesideView,
    CODEC_ADMISSION_BESIDE_EXTENSIONS_SITE
);

/// One case of the corpus: the frame, the header of each entry its source
/// states, the places of the entries a participant is shown and of the entries
/// it keeps, whether an entry refuses the frame, and its note.
struct Case {
    frame: Vec<u8>,
    headers: Vec<u8>,
    shown: Vec<usize>,
    marker: Option<usize>,
    number: Option<usize>,
    refused: bool,
    note: String,
}

fn byte(v: &Value) -> u8 {
    v.as_u64()
        .and_then(|b| u8::try_from(b).ok())
        .expect("a byte")
}

fn place(v: &Value) -> usize {
    v.as_u64()
        .and_then(|p| usize::try_from(p).ok())
        .expect("a place")
}

fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().expect("a list").iter()
}

/// The header of each entry of the chain a source holds in `arm`, the member of
/// its group: none where the arm holds no chain, each entry's where it holds the
/// chain whole, and the others' with the bare entry 0x12 at its place, its flag Z
/// set but where it is the last.
fn headers(arm: &Value) -> Vec<u8> {
    let entries = |held: &Value| -> Vec<u8> { list(held).map(|e| byte(&e["header"])).collect() };
    match &arm["extensions"] {
        Value::Null => Vec::new(),
        whole @ Value::Array(_) => entries(whole),
        placed => {
            let mut all = entries(&placed["rest"]);
            let at = place(&placed["place"]);
            let more = if at < all.len() { 0x80 } else { 0 };
            all.insert(at, 0x12 | more);
            all
        }
    }
}

/// The cases of `codec` in the corpus, whose sources hold the chain in the group
/// `group`.
fn cases(codec: &str, group: &str) -> Vec<Case> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../tests/forge/conformance/numerical_reference.json"
    );
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("read {path}: {e}"));
    let reference: Value = serde_json::from_str(&text).expect("the reference is JSON");
    list(&reference["codecs"][codec]["sources"])
        .map(|row| {
            // What the document's own rule answers: the set a read whose reader
            // names none is judged by.
            let document = &row["admission"]["document"];
            let kept = |keep: &str| {
                let at = &document["kept"]["extensions"][keep];
                (!at.is_null()).then(|| place(at))
            };
            Case {
                frame: list(&row["encoded"]).map(byte).collect(),
                headers: headers(&row["source"][group]),
                shown: list(&document["shown"]["extensions"]).map(place).collect(),
                marker: kept("marker"),
                number: kept("number"),
                refused: !document["refused"].is_null(),
                note: row["note"].as_str().unwrap_or_default().to_string(),
            }
        })
        .collect()
}

/// Hold `read` to each case of `codec`: what a participant is shown and keeps,
/// or its refusal, and what an observer is.
fn held_to_the_corpus(codec: &str, group: &str, read: fn(&[u8], bool) -> Read) {
    let cases = cases(codec, group);
    assert!(cases.iter().any(|c| c.headers.is_empty()));
    assert!(cases.iter().any(|c| c.refused));
    assert!(cases
        .iter()
        .any(|c| c.marker.is_some() && c.number.is_some()));
    for case in cases {
        let note = format!("{codec}: {}", case.note);
        let at = |place: usize| case.headers[place];
        let answered = read(&case.frame, false);
        let shown: Vec<u8> = case.shown.iter().copied().map(at).collect();
        assert_eq!(answered.shown, shown, "{note}: a participant is shown");
        if case.refused {
            assert_eq!(
                answered.verdict,
                Err(CodecError::ChainEntryRefused),
                "{note}"
            );
            // A refused frame leaves the cursor where it stood.
            assert_eq!(answered.left, case.frame.len(), "{note}");
        } else {
            assert_eq!(answered.verdict, Ok(()), "{note}");
            assert_eq!(answered.left, 0, "{note}");
            assert_eq!(
                answered.marker,
                case.marker.map(at),
                "{note}: the marker kept"
            );
            assert_eq!(
                answered.number,
                case.number.map(at),
                "{note}: the number kept"
            );
        }
        // An observer is shown every entry, refuses none, and keeps the last of
        // each kept identity.
        let last = |id: u8| case.headers.iter().rev().copied().find(|h| h & 0x7f == id);
        let observed = read(&case.frame, true);
        assert_eq!(observed.verdict, Ok(()), "{note}: observed");
        assert_eq!(observed.shown, case.headers, "{note}: an observer is shown");
        assert_eq!(
            observed.marker,
            last(0x12),
            "{note}: the marker an observer keeps"
        );
        assert_eq!(
            observed.number,
            last(0x21),
            "{note}: the number an observer keeps"
        );
        assert_eq!(observed.left, 0, "{note}: observed");
    }
}

/// Turns red where the scan of a chain whose entries decide a group
/// (`rust_view.rs`, `ChainNotes`) shows its hook no entry, keeps none, or keeps
/// the first of a marker that stands twice, the one its arm holds the place of.
#[test]
fn a_chain_held_by_its_own_entrys_arms_is_shown_and_kept_as_the_corpus_says() {
    held_to_the_corpus(
        "codec_admission_told_apart",
        "extensions.has(0x12)",
        told_apart,
    );
}

/// Turns red where the read of the arm of a header's flag reads its chain by
/// another scan than the one that judges, shows and keeps its entries.
#[test]
fn a_chain_held_beside_a_field_is_shown_and_kept_as_the_corpus_says() {
    held_to_the_corpus("codec_admission_beside", "header.E", beside);
}
