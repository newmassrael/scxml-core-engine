// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// Gated on `alloc` like the other generated-codec tests of this crate.
#![cfg(feature = "alloc")]

//! A chain whose document states which entries it admits is judged by a
//! participant's read before its hook is shown an entry, and read whole by an
//! observer's (docs/adr/0173 decision 5).
//!
//! `codec_chain_admit` knows the identities 0x1 and 0x2 of its entries, the
//! second refused where it repeats, and marks an entry mandatory by the flag M
//! of its header. The frames and what a participant's read shows of each are
//! the corpus's (`tests/forge/conformance/numerical_reference.json`,
//! `codec_chain_admit`), written by `binary_model.py`, an independent reading
//! of the page; each frame is read here four ways and held to it:
//!
//! - the eager decode, an observer's read, reads every frame whole;
//! - a view read with a hook that reads as a participant (`ADMITS` true) is
//!   shown the entries the corpus says, and refuses the frame where it says;
//! - a view read with no hook reads as a participant too;
//! - a view read with a hook that reads as an observer (`ADMITS` false) is
//!   shown every entry and reads every frame whole.
//!
//! The view keeps the last entry of 0x1 in `ext_one` and the entry of 0x2 in
//! `ext_two` (`<sce:known keep>`, docs/adr/0180, D6), from the one scan of
//! the chain each read makes.

mod codecs {
    pub mod codec_chain_admit_entry {
        include!(concat!(env!("OUT_DIR"), "/codec_chain_admit_entry.rs"));
    }
    pub mod codec_chain_admit {
        include!(concat!(env!("OUT_DIR"), "/codec_chain_admit.rs"));
    }
}

use codecs::codec_chain_admit::{CodecChainAdmit, CodecChainAdmitView};
use codecs::codec_chain_admit_entry::CodecChainAdmitEntryView;
use sce_forge_runtime::codec::{ChainHook, ChainSite, CodecError, EntryRefused, SceCursor};
use serde_json::Value;

/// The chain the entries belong to, by the codec that declares it and its field.
const EXTENSIONS: ChainSite = ChainSite {
    codec: "codec_chain_admit",
    field: "extensions",
};

/// The header of each entry it is shown, at the chain it is shown at, as a
/// participant of the traffic.
#[derive(Default)]
struct Participant {
    shown: Vec<u8>,
}

impl<'f> ChainHook<'f, CodecChainAdmitEntryView> for Participant {
    fn entry(
        &mut self,
        site: ChainSite,
        entry: &CodecChainAdmitEntryView,
        _bytes: &'f [u8],
    ) -> Result<(), EntryRefused> {
        assert_eq!(site, EXTENSIONS);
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

impl<'f> ChainHook<'f, CodecChainAdmitEntryView> for Observer {
    const ADMITS: bool = false;

    fn entry(
        &mut self,
        site: ChainSite,
        entry: &CodecChainAdmitEntryView,
        _bytes: &'f [u8],
    ) -> Result<(), EntryRefused> {
        assert_eq!(site, EXTENSIONS);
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
/// mark M among its bits, as the chain's admission reads it (docs/adr/0199,
/// amendment of 2026-12-10).
fn identity(header: u8) -> u8 {
    header & 0x7f
}

/// Hold the entries `view` keeps to the last entry of each kept identity
/// among `headers`, the headers of the entries its read read whole.
fn assert_kept(view: &CodecChainAdmitView<'_>, headers: &[u8], note: &str) {
    for (kept, id) in [(&view.ext_one, 1), (&view.ext_two, 2)] {
        let last = headers.iter().rev().copied().find(|&h| identity(h) == id);
        assert_eq!(
            kept.as_option().map(|entry| entry.header),
            last,
            "{note}: the view keeps another entry of the identity {id}"
        );
    }
}

/// The cases of `codec_chain_admit` in the corpus.
fn cases() -> Vec<Case> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../tests/forge/conformance/numerical_reference.json"
    );
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("read {path}: {e}"));
    let reference: Value = serde_json::from_str(&text).expect("the reference is JSON");
    let rows = reference["codecs"]["codec_chain_admit"]["sources"]
        .as_array()
        .expect("the corpus holds the sources of codec_chain_admit")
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
                headers: row["source"]["extensions"]
                    .as_array()
                    .expect("a case states its entries")
                    .iter()
                    .map(|entry| byte(&entry["header"]))
                    .collect(),
                shown: document["shown"]["extensions"]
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

#[test]
fn the_corpus_holds_every_way_a_chain_admits_an_entry() {
    let cases = cases();
    assert!(cases
        .iter()
        .any(|c| c.refused.is_none() && c.shown.len() < c.headers.len()));
    assert!(cases.iter().any(|c| c.refused.is_some()));
    assert!(cases
        .iter()
        .any(|c| c.refused.is_none() && c.shown.len() == c.headers.len()));
}

#[test]
fn an_observers_eager_decode_reads_every_frame_whole() {
    for case in cases() {
        let mut cursor = SceCursor::new(&case.frame);
        let decoded = CodecChainAdmit::decode(&mut cursor)
            .unwrap_or_else(|e| panic!("{}: the eager decode refused {e:?}", case.note));
        assert_eq!(
            decoded.extensions.len(),
            case.headers.len(),
            "{}",
            case.note
        );
        assert_eq!(cursor.remaining(), 0, "{}", case.note);
    }
}

#[test]
fn a_participant_is_shown_what_the_chain_admits_and_refuses_what_it_does_not() {
    for case in cases() {
        let mut hook = Participant::default();
        let mut view = CodecChainAdmitView::default();
        let mut cursor = SceCursor::new(&case.frame);
        let verdict = CodecChainAdmitView::decode_with(&mut cursor, &mut view, &mut hook);
        let expected: Vec<u8> = case.shown.iter().map(|&at| case.headers[at]).collect();
        assert_eq!(hook.shown, expected, "{}", case.note);
        match case.refused {
            None => {
                assert_eq!(verdict, Ok(()), "{}", case.note);
                // The list holds every entry of the frame, those read past
                // unshown among them, as the scan counted them.
                assert_eq!(
                    view.extensions.iter().count(),
                    case.headers.len(),
                    "{}",
                    case.note
                );
                assert_eq!(view.trailer, 9, "{}", case.note);
            }
            Some(_) => {
                assert_eq!(verdict, Err(CodecError::ChainEntryRefused), "{}", case.note);
                // A refused frame leaves the cursor where it stood.
                assert_eq!(cursor.remaining(), case.frame.len(), "{}", case.note);
            }
        }
    }
}

#[test]
fn a_participants_read_keeps_the_last_entry_of_each_kept_identity() {
    let mut kept_both = false;
    for case in cases().into_iter().filter(|case| case.refused.is_none()) {
        let mut hook = Participant::default();
        let mut view = CodecChainAdmitView::default();
        let mut cursor = SceCursor::new(&case.frame);
        assert_eq!(
            CodecChainAdmitView::decode_with(&mut cursor, &mut view, &mut hook),
            Ok(()),
            "{}",
            case.note
        );
        assert_kept(&view, &case.headers, &case.note);
        kept_both |= view.ext_one.is_some() && view.ext_two.is_some();
        // A read with no hook keeps the same entries.
        let mut cursor = SceCursor::new(&case.frame);
        let bare = CodecChainAdmitView::decode(&mut cursor)
            .unwrap_or_else(|e| panic!("{}: the read refused {e:?}", case.note));
        assert_kept(&bare, &case.headers, &case.note);
    }
    assert!(kept_both, "no case keeps an entry of both identities");
}

#[test]
fn an_observers_read_keeps_the_last_entry_of_each_kept_identity_of_every_frame() {
    for case in cases() {
        let mut hook = Observer::default();
        let mut view = CodecChainAdmitView::default();
        let mut cursor = SceCursor::new(&case.frame);
        assert_eq!(
            CodecChainAdmitView::decode_with(&mut cursor, &mut view, &mut hook),
            Ok(()),
            "{}",
            case.note
        );
        assert_kept(&view, &case.headers, &case.note);
    }
}

#[test]
fn a_read_with_no_hook_reads_as_a_participant() {
    for case in cases() {
        let mut cursor = SceCursor::new(&case.frame);
        let verdict = CodecChainAdmitView::decode(&mut cursor).map(|_| ());
        let expected = match case.refused {
            None => Ok(()),
            Some(_) => Err(CodecError::ChainEntryRefused),
        };
        assert_eq!(verdict, expected, "{}", case.note);
    }
}

#[test]
fn an_observer_is_shown_every_entry_and_reads_every_frame_whole() {
    for case in cases() {
        let mut hook = Observer::default();
        let mut view = CodecChainAdmitView::default();
        let mut cursor = SceCursor::new(&case.frame);
        assert_eq!(
            CodecChainAdmitView::decode_with(&mut cursor, &mut view, &mut hook),
            Ok(()),
            "{}",
            case.note
        );
        assert_eq!(hook.shown, case.headers, "{}", case.note);
        assert_eq!(cursor.remaining(), 0, "{}", case.note);
    }
}
