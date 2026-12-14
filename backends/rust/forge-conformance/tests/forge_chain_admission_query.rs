// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// Gated on `alloc` like the other generated-codec tests of this crate.
#![cfg(feature = "alloc")]

//! A chain that reads an entry by whether the entry before it was a marker
//! (`<sce:entry-flag-bind>`) states which entries it admits, and is judged by a
//! participant's read before its hook is shown an entry (docs/adr/0173
//! decision 5): the scan that judges it hands each entry the flag it carries
//! from the entry before, so the view reads each entry as the eager decode does
//! and keeps the entries the document names a field for.
//!
//! `codec_admission_query` holds the extensions of a zenoh Query: the shared
//! memory marker 0x4 and the value 0x43, a ZBuf read inline or, after the
//! marker, in its sliced form. The frames and what a participant's read shows
//! of each are the corpus's (`tests/forge/conformance/numerical_reference.json`,
//! `codec_admission_query`), written by `binary_model.py`; each frame is read
//! here three ways and held to it: the eager decode, an observer's read, reads
//! every frame whole; a view read as a participant is shown the entries the
//! corpus says, refuses the frame where it says and keeps the last marker in
//! `shm` and the value in `value`; a view read as an observer is shown
//! every entry.

mod codecs {
    pub mod codec_zenoh_ext_unit {
        include!(concat!(env!("OUT_DIR"), "/codec_zenoh_ext_unit.rs"));
    }
    pub mod codec_zenoh_ext_zint {
        include!(concat!(env!("OUT_DIR"), "/codec_zenoh_ext_zint.rs"));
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
    pub mod codec_admission_query {
        include!(concat!(env!("OUT_DIR"), "/codec_admission_query.rs"));
    }
}

use codecs::codec_admission_query::{
    self as query, CodecAdmissionQueryOwned, CodecAdmissionQueryView,
};
use codecs::codec_zenoh_value_entry::CodecZenohValueEntryView;
use sce_forge_runtime::codec::{ChainHook, ChainSite, CodecError, EntryRefused, Heap, SceCursor};
use serde_json::Value;

/// The chain the entries belong to, by its generated name.
const EXTS: ChainSite = query::CODEC_ADMISSION_QUERY_EXTS_SITE;

/// The header of each entry it is shown, as a participant of the traffic.
#[derive(Default)]
struct Participant {
    shown: Vec<u8>,
}

impl<'f> ChainHook<'f, CodecZenohValueEntryView<'f>> for Participant {
    fn entry(
        &mut self,
        site: ChainSite,
        entry: &CodecZenohValueEntryView<'f>,
        _bytes: &'f [u8],
    ) -> Result<(), EntryRefused> {
        assert_eq!(site, EXTS);
        self.shown.push(entry.header);
        Ok(())
    }
}

/// The header of each entry it is shown, as an observer of the traffic, which
/// is shown every entry whatever the chain admits.
#[derive(Default)]
struct Observer {
    shown: Vec<u8>,
}

impl<'f> ChainHook<'f, CodecZenohValueEntryView<'f>> for Observer {
    const ADMITS: bool = false;

    fn entry(
        &mut self,
        site: ChainSite,
        entry: &CodecZenohValueEntryView<'f>,
        _bytes: &'f [u8],
    ) -> Result<(), EntryRefused> {
        assert_eq!(site, EXTS);
        self.shown.push(entry.header);
        Ok(())
    }
}

/// One case of the corpus: the frame, the header of each entry its source
/// states, the places of the entries a participant is shown and the place of
/// the entry that refuses the frame, if one does; and its note.
struct Case {
    frame: Vec<u8>,
    headers: Vec<u8>,
    shown: Vec<usize>,
    refused: Option<usize>,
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

/// The identity of an entry by its header, whole: the flag Z left out and the
/// mark M among its bits (docs/adr/0199, amendment of 2026-12-10).
fn identity(header: u8) -> u8 {
    header & 0x7f
}

/// The cases of `codec_admission_query` in the corpus. The chain's entries
/// are held to a law, so a source states them as the law's start and its
/// entries.
fn cases() -> Vec<Case> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../tests/forge/conformance/numerical_reference.json"
    );
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("read {path}: {e}"));
    let reference: Value = serde_json::from_str(&text).expect("the reference is JSON");
    let rows = reference["codecs"]["codec_admission_query"]["sources"]
        .as_array()
        .expect("the corpus holds the sources of codec_admission_query")
        .clone();
    rows.iter()
        .map(|row| {
            // What the document's own rule answers: the set a read whose hook
            // chooses none is judged by.
            let document = &row["admission"]["document"];
            Case {
                frame: row["encoded"]
                    .as_array()
                    .expect("a case has its frame")
                    .iter()
                    .map(byte)
                    .collect(),
                headers: row["source"]["exts"]["entries"]
                    .as_array()
                    .expect("a case states its entries")
                    .iter()
                    .map(|entry| byte(&entry["header"]))
                    .collect(),
                shown: document["shown"]["exts"]
                    .as_array()
                    .expect("a case says what a participant is shown")
                    .iter()
                    .map(place)
                    .collect(),
                refused: (!document["refused"].is_null())
                    .then(|| place(&document["refused"]["entry"])),
                note: row["note"].as_str().unwrap_or_default().to_string(),
            }
        })
        .collect()
}

/// Hold the entries `view` keeps to the last entry of each kept identity
/// among `headers`, the headers of the entries its read read whole.
fn assert_kept(view: &CodecAdmissionQueryView<'_>, headers: &[u8], note: &str) {
    for (kept, id) in [(&view.shm, 0x04), (&view.value, 0x43)] {
        let last = headers.iter().rev().copied().find(|&h| identity(h) == id);
        assert_eq!(
            kept.as_option().map(|entry| entry.header),
            last,
            "{note}: the view keeps another entry of the identity {id:#x}"
        );
    }
}

#[test]
fn the_corpus_holds_a_marker_before_the_value_and_every_way_the_chain_admits_an_entry() {
    let cases = cases();
    // The marker is shown, and the value after it read in its sliced form.
    assert!(cases.iter().any(|c| c.refused.is_none()
        && c.shown.len() == c.headers.len()
        && c.headers.first().is_some_and(|&h| identity(h) == 0x04)));
    assert!(cases
        .iter()
        .any(|c| c.refused.is_none() && c.shown.len() < c.headers.len()));
    assert!(cases.iter().any(|c| c.refused.is_some()));
}

#[test]
fn an_observers_eager_decode_reads_every_frame_whole() {
    for case in cases() {
        let mut cursor = SceCursor::new(&case.frame);
        let decoded = CodecAdmissionQueryOwned::<Heap>::decode(&mut cursor);
        assert!(
            decoded.is_ok(),
            "{}: the eager decode refused {:?}",
            case.note,
            decoded.err()
        );
        assert_eq!(cursor.remaining(), 0, "{}", case.note);
    }
}

#[test]
fn a_participant_is_shown_what_the_chain_admits_and_keeps_the_entries_it_names() {
    let mut kept_both = false;
    for case in cases() {
        let mut hook = Participant::default();
        let mut view = CodecAdmissionQueryView::default();
        let mut cursor = SceCursor::new(&case.frame);
        let verdict = CodecAdmissionQueryView::decode_with(&mut cursor, &mut view, &mut hook);
        let expected: Vec<u8> = case.shown.iter().map(|&at| case.headers[at]).collect();
        assert_eq!(hook.shown, expected, "{}", case.note);
        match case.refused {
            None => {
                assert_eq!(verdict, Ok(()), "{}", case.note);
                assert_eq!(view.trailer, 9, "{}", case.note);
                assert_kept(&view, &case.headers, &case.note);
                kept_both |= view.shm.is_some() && view.value.is_some();
            }
            Some(_) => {
                assert_eq!(verdict, Err(CodecError::ChainEntryRefused), "{}", case.note);
                // A refused frame leaves the cursor where it stood.
                assert_eq!(cursor.remaining(), case.frame.len(), "{}", case.note);
            }
        }
    }
    assert!(kept_both, "no case keeps both the marker and the value");
}

#[test]
fn a_read_with_no_hook_reads_as_a_participant() {
    for case in cases() {
        let mut cursor = SceCursor::new(&case.frame);
        let verdict = CodecAdmissionQueryView::decode(&mut cursor).map(|_| ());
        let expected = match case.refused {
            None => Ok(()),
            Some(_) => Err(CodecError::ChainEntryRefused),
        };
        assert_eq!(verdict, expected, "{}", case.note);
    }
}

#[test]
fn an_observer_is_shown_every_entry_and_keeps_the_last_of_each_kept_identity() {
    for case in cases() {
        let mut hook = Observer::default();
        let mut view = CodecAdmissionQueryView::default();
        let mut cursor = SceCursor::new(&case.frame);
        assert_eq!(
            CodecAdmissionQueryView::decode_with(&mut cursor, &mut view, &mut hook),
            Ok(()),
            "{}",
            case.note
        );
        assert_eq!(hook.shown, case.headers, "{}", case.note);
        assert_eq!(cursor.remaining(), 0, "{}", case.note);
        assert_kept(&view, &case.headers, &case.note);
    }
}
