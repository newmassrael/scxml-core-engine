// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// Gated on `alloc` like the other generated-codec tests of this crate.
#![cfg(feature = "alloc")]

//! A chain is judged by the set its reader chooses, its known identities read
//! their bodies by codecs of their own, and the entry its admission refuses is
//! answered by the cursor with its chain, its identity and its reason
//! (docs/adr/0199; docs/adr/0229, D2).
//!
//! The catalog's `codec_admission_push` holds a chain of Zenoh extensions
//! that reserves the value 0b11 of each entry's `enc`, knows the shared
//! memory entry 0x02 only under this crate's `gated-known` feature, and reads
//! the bodies of the timestamp 0x41 and the source info 0x43 by their codecs.
//! Its document names the sets `lenient`, `strict` and `audit`, each a
//! `static` of the codec's module; `audit` reads the body of the source info
//! by a codec of its own. The catalog's `codec_admission_request` carries that
//! message after a chain of its own, whose target entry 0x24 reads its body by
//! a codec of a closed set. Every identity is whole, the mandatory mark its
//! entries bear one of its bits, as zenoh declares each extension
//! (docs/adr/0199, amendment of 2026-12-10): the shared memory entry is
//! 0x12, the request's QoS entry 0x21 and its target entry 0x34, so an entry
//! whose mandatory flag says otherwise is one the chain does not know, and
//! the identity a refusal names is the whole one.
//!
//! Each document vector below is a frame, built entry by entry, and what each
//! set does with it: the document's own set (`AdmissionSet::DOCUMENT`, the set
//! a read whose reader names none is judged by), `lenient` and `strict`. The
//! eager decode, an observer's read, reads every frame whole whatever the
//! sets say, so no byte of the wire changes. The default build knows 0x02;
//! `cargo test -p sce-forge-conformance --no-default-features --features alloc
//! --test forge_chain_admission_sets` builds the codecs without it, where its
//! entry is an unknown one.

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
    pub mod codec_zenoh_timestamp {
        include!(concat!(env!("OUT_DIR"), "/codec_zenoh_timestamp.rs"));
    }
    pub mod codec_zenoh_timestamp_ext {
        include!(concat!(env!("OUT_DIR"), "/codec_zenoh_timestamp_ext.rs"));
    }
    pub mod enum_admission_target {
        include!(concat!(env!("OUT_DIR"), "/enum_admission_target.rs"));
    }
    pub mod codec_admission_target {
        include!(concat!(env!("OUT_DIR"), "/codec_admission_target.rs"));
    }
    pub mod codec_admission_source_info {
        include!(concat!(env!("OUT_DIR"), "/codec_admission_source_info.rs"));
    }
    pub mod codec_admission_source_info_zid {
        include!(concat!(
            env!("OUT_DIR"),
            "/codec_admission_source_info_zid.rs"
        ));
    }
    pub mod codec_admission_push {
        include!(concat!(env!("OUT_DIR"), "/codec_admission_push.rs"));
    }
    pub mod codec_admission_request {
        include!(concat!(env!("OUT_DIR"), "/codec_admission_request.rs"));
    }
}

use codecs::codec_admission_push::{self as push, CodecAdmissionPush, CodecAdmissionPushView};
use codecs::codec_admission_request::{
    self as request, CodecAdmissionRequest, CodecAdmissionRequestView,
};
use codecs::codec_admission_source_info::CodecAdmissionSourceInfoView;
use codecs::codec_admission_source_info_zid::CodecAdmissionSourceInfoZidView;
use codecs::codec_admission_target::CodecAdmissionTargetView;
use codecs::codec_zenoh_ext_entry::CodecZenohExtEntryView;
use codecs::codec_zenoh_timestamp_ext::CodecZenohTimestampExtView;
use sce_forge_runtime::codec::{
    AdmissionSet, BodyHook, ChainHook, ChainSite, CodecError, EntryRefused, Refusal, RefusedEntry,
    ReservedRule, SceCursor,
};

/// The flag of an entry's header that says another entry follows it.
const MORE: u8 = 0x80;

/// The flag of an entry's header that marks it mandatory.
const MANDATORY: u8 = 0x10;

/// A timestamp entry (0x41, a ZBuf) whose body its codec reads whole: a length
/// of 3, the time 42, a one-byte id and the id 0xab.
const TIMESTAMP: &[u8] = &[0x41, 0x03, 0x2a, 0x01, 0xab];

/// A timestamp entry whose id length, 5, runs past the 3 bytes its body holds:
/// the body codec refuses it.
const TIMESTAMP_MALFORMED: &[u8] = &[0x41, 0x03, 0x2a, 0x05, 0x01];

/// A source-info entry (0x43, a ZBuf) whose body its codec reads whole: a
/// length of 2, the id 0xab and the sequence number 7.
const SOURCE_INFO: &[u8] = &[0x43, 0x02, 0xab, 0x07];

/// A source-info entry whose body holds one byte past the fields its codec
/// reads.
const SOURCE_INFO_UNREAD: &[u8] = &[0x43, 0x03, 0xab, 0x07, 0x00];

/// The shared memory entry (0x02, a Unit), marked mandatory, as its identity
/// states.
const SHM_MANDATORY: &[u8] = &[0x02 | MANDATORY];

/// A shared memory entry not marked mandatory, where its identity states it
/// is: an entry of an identity the chain does not know.
const SHM_UNMARKED: &[u8] = &[0x02];

/// An entry of the identity 0x05, which no chain knows, not marked mandatory.
const UNKNOWN: &[u8] = &[0x05];

/// An entry of the identity 0x05, marked mandatory.
const UNKNOWN_MANDATORY: &[u8] = &[0x05 | MANDATORY];

/// An entry whose `enc` holds the reserved value 0b11 (the identity 0x61).
const RESERVED: &[u8] = &[0x61];

/// A target entry (0x24, a ZInt, marked mandatory as its identity states) of
/// the target 1, a value of the set.
const TARGET: &[u8] = &[0x24 | MANDATORY, 0x01];

/// A target entry of the byte 3, which the target's closed set does not hold.
const TARGET_OUTSIDE: &[u8] = &[0x24 | MANDATORY, 0x03];

/// A target entry not marked mandatory, where its identity states it is, of
/// the byte 3: an entry of an identity the chain does not know, so its body,
/// which its codec would refuse, is not read.
const TARGET_UNMARKED: &[u8] = &[0x24, 0x03];

/// A QoS entry (0x21, a ZInt) of the value 5, not marked mandatory, as its
/// identity states.
const QOS: &[u8] = &[0x21, 0x05];

/// A QoS entry marked mandatory, where its identity states it is not: an
/// unknown mandatory entry, whose identity, whole, is 0x31.
const QOS_MANDATORY: &[u8] = &[0x21 | MANDATORY, 0x05];

/// The entries laid one after the other, the flag that another follows set on
/// each but the last.
fn chain(entries: &[&[u8]]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for (at, entry) in entries.iter().enumerate() {
        let mut entry = entry.to_vec();
        if at + 1 < entries.len() {
            entry[0] |= MORE;
        }
        bytes.extend(entry);
    }
    bytes
}

/// A frame of `codec_admission_push`: the kind 1, `entries` and the trailer 9.
fn push_frame(entries: &[&[u8]]) -> Vec<u8> {
    let mut frame = vec![0x01];
    frame.extend(chain(entries));
    frame.push(0x09);
    frame
}

/// A frame of `codec_admission_request`: the id 7, `entries`, and a message of
/// `carried`.
fn request_frame(entries: &[&[u8]], carried: &[&[u8]]) -> Vec<u8> {
    let mut frame = vec![0x07];
    frame.extend(chain(entries));
    frame.extend(push_frame(carried));
    frame
}

/// The chain of the message, by its generated name.
const PUSH: ChainSite = push::CODEC_ADMISSION_PUSH_EXTENSIONS_SITE;

/// The chain of the request, by its generated name.
const REQUEST: ChainSite = request::CODEC_ADMISSION_REQUEST_EXTENSIONS_SITE;

/// The header of each entry it is shown, by the chain it is shown at, and
/// each known body it is shown, in the order it is shown them: the entry's
/// identity at its chain, the codec the body was read by, and the source
/// info's `zid` where the body is one.
#[derive(Default)]
struct Shown {
    headers: Vec<(ChainSite, u8)>,
    shown: Vec<ShownItem>,
}

/// One thing a hook is shown, in the order a read shows it
/// ([`Shown::shown`]).
#[derive(Debug, Clone, PartialEq)]
enum ShownItem {
    /// The body of the identity at the chain, read by the codec named, with
    /// the source info's `zid` where the body is one.
    Body(ChainSite, u64, &'static str, Option<u8>),
    /// The entry whose header, the flag that another follows clear, is this.
    Entry(ChainSite, u8),
}

impl<'f> ChainHook<'f, CodecZenohExtEntryView<'f>> for Shown {
    fn entry(
        &mut self,
        site: ChainSite,
        entry: &CodecZenohExtEntryView<'f>,
        _bytes: &'f [u8],
    ) -> Result<(), EntryRefused> {
        self.headers.push((site, entry.header));
        self.shown
            .push(ShownItem::Entry(site, entry.header & !MORE));
        Ok(())
    }
}

impl<'f> BodyHook<'f, CodecZenohTimestampExtView<'f>> for Shown {
    const SHOWS: bool = true;

    fn body(
        &mut self,
        site: ChainSite,
        id: u64,
        _body: &CodecZenohTimestampExtView<'f>,
        _bytes: &'f [u8],
    ) -> Result<(), EntryRefused> {
        self.shown
            .push(ShownItem::Body(site, id, "codec_zenoh_timestamp_ext", None));
        Ok(())
    }
}

impl<'f> BodyHook<'f, CodecAdmissionSourceInfoView> for Shown {
    const SHOWS: bool = true;

    fn body(
        &mut self,
        site: ChainSite,
        id: u64,
        body: &CodecAdmissionSourceInfoView,
        _bytes: &'f [u8],
    ) -> Result<(), EntryRefused> {
        self.shown.push(ShownItem::Body(
            site,
            id,
            "codec_admission_source_info",
            Some(body.zid),
        ));
        Ok(())
    }
}

impl<'f> BodyHook<'f, CodecAdmissionSourceInfoZidView> for Shown {
    const SHOWS: bool = true;

    fn body(
        &mut self,
        site: ChainSite,
        id: u64,
        body: &CodecAdmissionSourceInfoZidView,
        _bytes: &'f [u8],
    ) -> Result<(), EntryRefused> {
        self.shown.push(ShownItem::Body(
            site,
            id,
            "codec_admission_source_info_zid",
            Some(body.zid),
        ));
        Ok(())
    }
}

impl<'f> BodyHook<'f, CodecAdmissionTargetView> for Shown {
    const SHOWS: bool = true;

    fn body(
        &mut self,
        site: ChainSite,
        id: u64,
        _body: &CodecAdmissionTargetView,
        _bytes: &'f [u8],
    ) -> Result<(), EntryRefused> {
        self.shown
            .push(ShownItem::Body(site, id, "codec_admission_target", None));
        Ok(())
    }
}

/// What a set does with a frame: read it, the headers of the entries the
/// hook is shown, the flag that another follows clear and the mandatory flag
/// as the entry holds it; or refuse it, the entry it refused.
#[derive(Debug, Clone, PartialEq)]
enum Verdict {
    Read(Vec<u8>),
    Refused(RefusedEntry),
}

/// Read `frame` as `codec_admission_push`'s view, every chain judged by `set`.
fn read_push(frame: &[u8], set: &'static AdmissionSet) -> Verdict {
    let mut hook = Shown::default();
    let mut view = CodecAdmissionPushView::default();
    let mut cursor = SceCursor::new(frame).admitting(set);
    let read = CodecAdmissionPushView::decode_with(&mut cursor, &mut view, &mut hook);
    verdict(read, &hook, &cursor, PUSH)
}

/// What `read`, `hook` and `cursor` say, the refusal held to the chain
/// `site`.
fn verdict(
    read: Result<(), CodecError>,
    hook: &Shown,
    cursor: &SceCursor<'_>,
    site: ChainSite,
) -> Verdict {
    match (read, cursor.refused()) {
        (Ok(()), None) => Verdict::Read(
            hook.headers
                .iter()
                .map(|&(_, header)| header & !MORE)
                .collect(),
        ),
        (Err(CodecError::ChainEntryRefused), Some((at, refused))) => {
            assert_eq!(at, site, "the refusal is of another chain");
            Verdict::Refused(refused)
        }
        (read, refusal) => panic!("the read says {read:?} and its cursor {refusal:?}"),
    }
}

/// The entry of `identity` refused for `why`, marked mandatory or not.
fn refused(identity: u64, mandatory: bool, why: Refusal) -> Verdict {
    Verdict::Refused(RefusedEntry {
        identity,
        mandatory,
        why,
    })
}

/// One document vector of the message: its entries, and what the document's
/// set, `lenient` and `strict` do with the frame they make.
struct Vector {
    note: &'static str,
    entries: &'static [&'static [u8]],
    document: Verdict,
    lenient: Verdict,
    strict: Verdict,
}

/// The message's document vectors whose verdict no build feature changes.
fn vectors() -> Vec<Vector> {
    let read = |headers: &[u8]| Verdict::Read(headers.to_vec());
    vec![
        Vector {
            note: "known entries whose bodies their codecs read whole",
            entries: &[TIMESTAMP, SOURCE_INFO],
            document: read(&[0x41, 0x43]),
            lenient: read(&[0x41, 0x43]),
            strict: read(&[0x41, 0x43]),
        },
        Vector {
            note: "a body that leaves a byte unread",
            entries: &[SOURCE_INFO_UNREAD],
            document: read(&[0x43]),
            lenient: read(&[0x43]),
            strict: refused(0x43, false, Refusal::UnreadBody),
        },
        Vector {
            note: "an entry of the reserved value",
            entries: &[RESERVED, TIMESTAMP],
            document: read(&[0x41]),
            lenient: read(&[0x41]),
            strict: refused(0x61, false, Refusal::Reserved),
        },
        Vector {
            note: "an unknown entry marked mandatory",
            entries: &[TIMESTAMP, UNKNOWN_MANDATORY],
            document: refused(0x15, true, Refusal::UnknownMandatory),
            lenient: read(&[0x41]),
            strict: refused(0x15, true, Refusal::UnknownMandatory),
        },
        Vector {
            note: "an unknown entry not marked mandatory",
            entries: &[UNKNOWN, SOURCE_INFO],
            document: read(&[0x43]),
            lenient: read(&[0x43]),
            strict: read(&[0x43]),
        },
        Vector {
            note: "the reserved value, then an unknown mandatory entry: the first offender",
            entries: &[RESERVED, UNKNOWN_MANDATORY],
            document: refused(0x15, true, Refusal::UnknownMandatory),
            lenient: read(&[]),
            strict: refused(0x61, false, Refusal::Reserved),
        },
        Vector {
            note: "a second entry of an identity whose repeat the chain refuses",
            entries: &[SOURCE_INFO, SOURCE_INFO],
            document: refused(0x43, false, Refusal::Repeated),
            lenient: refused(0x43, false, Refusal::Repeated),
            strict: refused(0x43, false, Refusal::Repeated),
        },
    ]
}

/// Hold each set's read of each vector to what the vector says.
fn hold(vectors: &[Vector]) {
    for vector in vectors {
        let frame = push_frame(vector.entries);
        for (set, name, expected) in [
            (&AdmissionSet::DOCUMENT, "document", &vector.document),
            (&push::ADMISSION_LENIENT, "lenient", &vector.lenient),
            (&push::ADMISSION_STRICT, "strict", &vector.strict),
        ] {
            assert_eq!(
                &read_push(&frame, set),
                expected,
                "{}: the {name} set",
                vector.note
            );
        }
    }
}

#[test]
fn each_set_is_a_static_of_the_codecs_module_and_each_site_a_constant() {
    assert_eq!(
        push::ADMISSION_LENIENT,
        AdmissionSet {
            refuse_unknown_mandatory: false,
            refuse_unknown: false,
            reserved: ReservedRule::Read,
            refuse_unread_body: false,
            bodies: &[],
        }
    );
    assert_eq!(
        push::ADMISSION_STRICT,
        AdmissionSet {
            refuse_unknown_mandatory: true,
            refuse_unknown: false,
            reserved: ReservedRule::Refuse,
            refuse_unread_body: true,
            bodies: &[],
        }
    );
    assert_eq!(
        (
            push::ADMISSION_AUDIT.refuse_unknown_mandatory,
            push::ADMISSION_AUDIT.reserved,
            push::ADMISSION_AUDIT.refuse_unread_body,
        ),
        (true, ReservedRule::Read, true)
    );
    assert_eq!(request::ADMISSION_STRICT, push::ADMISSION_STRICT);
    // Each codec generated alone says the names of its own chain, and of no
    // other's (docs/adr/0225, D7, sixteenth amendment).
    assert_ne!(PUSH, REQUEST);
    assert_eq!(
        [
            push::chain_site_name(PUSH),
            push::chain_site_name(REQUEST),
            request::chain_site_name(REQUEST),
            request::chain_site_name(PUSH),
        ],
        [
            Some(("codec_admission_push", "extensions")),
            None,
            Some(("codec_admission_request", "extensions")),
            None,
        ]
    );
}

#[test]
fn each_set_judges_each_document_vector_as_the_vector_says() {
    hold(&vectors());
}

#[test]
fn a_body_its_codec_refuses_is_the_entrys_refusal_under_every_set() {
    let frame = push_frame(&[TIMESTAMP_MALFORMED]);
    for set in [
        &AdmissionSet::DOCUMENT,
        &push::ADMISSION_LENIENT,
        &push::ADMISSION_STRICT,
    ] {
        match read_push(&frame, set) {
            Verdict::Refused(RefusedEntry {
                identity: 0x41,
                mandatory: false,
                why: Refusal::MalformedBody(_),
            }) => {}
            other => panic!("{set:?}: the malformed body is not the refusal: {other:?}"),
        }
    }
}

/// With the feature on, the chain knows 0x12, the shared memory entry marked
/// mandatory as its identity states: its entry is shown and kept under every
/// set. One not marked is an entry of an identity the chain does not know, not
/// marked mandatory: read past, shown to no hook and kept nowhere.
#[cfg(feature = "gated-known")]
#[test]
fn where_the_feature_is_on_its_identity_is_known_and_kept() {
    let read = |headers: &[u8]| Verdict::Read(headers.to_vec());
    hold(&[
        Vector {
            note: "the shared memory entry, marked mandatory",
            entries: &[SHM_MANDATORY, TIMESTAMP],
            document: read(&[0x02 | MANDATORY, 0x41]),
            lenient: read(&[0x02 | MANDATORY, 0x41]),
            strict: read(&[0x02 | MANDATORY, 0x41]),
        },
        Vector {
            note: "the shared memory entry, not marked",
            entries: &[SHM_UNMARKED, TIMESTAMP],
            document: read(&[0x41]),
            lenient: read(&[0x41]),
            strict: read(&[0x41]),
        },
    ]);
    let frame = push_frame(&[SHM_UNMARKED, TIMESTAMP]);
    let mut cursor = SceCursor::new(&frame);
    let view = CodecAdmissionPushView::decode(&mut cursor).expect("the frame is admitted");
    assert!(view.shm.as_option().is_none(), "an unknown entry is kept");
    let frame = push_frame(&[SHM_MANDATORY, TIMESTAMP]);
    let mut cursor = SceCursor::new(&frame);
    let view = CodecAdmissionPushView::decode(&mut cursor).expect("the frame is admitted");
    assert_eq!(
        view.shm.as_option().map(|e| e.header),
        Some(0x02 | MANDATORY | MORE)
    );
    assert_eq!(view.timestamp.as_option().map(|t| t.ext_size), Some(3));
}

/// With the feature off, 0x02 is an identity the chain does not know: its
/// entry marked mandatory is refused where the set refuses such an entry, and
/// read past and not kept where it does not.
#[cfg(not(feature = "gated-known"))]
#[test]
fn where_the_feature_is_off_its_identity_is_unknown() {
    let read = |headers: &[u8]| Verdict::Read(headers.to_vec());
    hold(&[Vector {
        note: "the shared memory entry, marked mandatory",
        entries: &[SHM_MANDATORY, TIMESTAMP],
        document: refused(0x12, true, Refusal::UnknownMandatory),
        lenient: read(&[0x41]),
        strict: refused(0x12, true, Refusal::UnknownMandatory),
    }]);
    let frame = push_frame(&[SHM_MANDATORY, TIMESTAMP]);
    let mut cursor = SceCursor::new(&frame).admitting(&push::ADMISSION_LENIENT);
    let view = CodecAdmissionPushView::decode(&mut cursor).expect("the frame is admitted");
    assert!(view.shm.as_option().is_none(), "an unknown entry is kept");
    assert_eq!(view.timestamp.as_option().map(|t| t.ext_size), Some(3));
}

#[test]
fn an_observers_eager_decode_reads_every_frame_whole() {
    let mut frames: Vec<Vec<u8>> = vectors().iter().map(|v| push_frame(v.entries)).collect();
    frames.push(push_frame(&[TIMESTAMP_MALFORMED]));
    frames.push(push_frame(&[SHM_MANDATORY]));
    for frame in frames {
        let mut cursor = SceCursor::new(&frame);
        CodecAdmissionPush::decode(&mut cursor)
            .unwrap_or_else(|e| panic!("{frame:02x?}: the eager decode refused {e:?}"));
        assert_eq!(cursor.remaining(), 0, "{frame:02x?}");
    }
    let frame = request_frame(&[TARGET_OUTSIDE, UNKNOWN_MANDATORY], &[RESERVED]);
    let mut cursor = SceCursor::new(&frame);
    CodecAdmissionRequest::decode(&mut cursor)
        .unwrap_or_else(|e| panic!("the eager decode refused the request: {e:?}"));
    assert_eq!(cursor.remaining(), 0);
}

/// Read `frame` as `codec_admission_request`'s view, every chain judged by
/// `set`: what the read answers and the entry its cursor says was refused.
fn refusal_of(
    frame: &[u8],
    set: &'static AdmissionSet,
) -> (Result<(), CodecError>, Option<(ChainSite, RefusedEntry)>) {
    let mut cursor = SceCursor::new(frame).admitting(set);
    let read = CodecAdmissionRequestView::decode(&mut cursor).map(|_| ());
    (read, cursor.refused())
}

/// The set a cursor carries judges every chain its read reaches, those of an
/// embedded message among them, and the entry refused is answered with the
/// chain it is of: the first of the frame in the order its chains are read
/// (docs/adr/0229, D2).
///
/// Turns red where a generated read of the embedded message starts a reader of
/// its own, or `SceReader::refuse_entry` of the runtime's `reader.rs` records
/// an entry of a frame that has failed.
#[test]
fn every_chain_of_a_frame_is_judged_by_the_set_its_cursor_carries() {
    // The message's chain holds an entry of the reserved value, and the
    // request's nothing a set refuses.
    let reserved = request_frame(&[TARGET], &[RESERVED]);
    assert_eq!(
        refusal_of(&reserved, &request::ADMISSION_STRICT),
        (
            Err(CodecError::ChainEntryRefused),
            Some((
                PUSH,
                RefusedEntry {
                    identity: 0x61,
                    mandatory: false,
                    why: Refusal::Reserved,
                }
            ))
        )
    );
    assert_eq!(
        refusal_of(&reserved, &request::ADMISSION_LENIENT),
        (Ok(()), None)
    );
    // Both chains offend: the request's is read first, and a failed frame
    // judges nothing more.
    let both = request_frame(&[UNKNOWN_MANDATORY], &[RESERVED]);
    assert_eq!(
        refusal_of(&both, &request::ADMISSION_STRICT),
        (
            Err(CodecError::ChainEntryRefused),
            Some((
                REQUEST,
                RefusedEntry {
                    identity: 0x15,
                    mandatory: true,
                    why: Refusal::UnknownMandatory,
                }
            ))
        )
    );
    assert_eq!(
        refusal_of(&both, &request::ADMISSION_LENIENT),
        (Ok(()), None)
    );
}

/// The set that says as its reader's document does leaves the reserved value to
/// each chain it judges (docs/adr/0199, D2, amendment of 2026-12-31): the
/// request's chain, whose own rule refuses it, refuses the frame, and the
/// message's, which says nothing of it, reads the entry. The document's set in
/// the type of the read answers what the one the cursor carries does.
///
/// Turns red where `chain_rules_new` of `forge_rust_table.jinja2` leaves the
/// chain's refusal out or prints it of every chain, or where
/// `ChainAdmit::refuses_reserved` of the runtime's `chain.rs` asks the set
/// alone.
#[test]
fn the_documents_rules_refuse_the_reserved_value_of_the_chain_that_refuses_it() {
    let refused = (
        Err(CodecError::ChainEntryRefused),
        Some((
            REQUEST,
            RefusedEntry {
                identity: 0x61,
                mandatory: false,
                why: Refusal::Reserved,
            },
        )),
    );
    for (frame, expected) in [
        (request_frame(&[RESERVED], &[TIMESTAMP]), &refused),
        (request_frame(&[TARGET], &[RESERVED]), &(Ok(()), None)),
    ] {
        assert_eq!(
            &refusal_of(&frame, &AdmissionSet::DOCUMENT),
            expected,
            "{frame:02x?}"
        );
        assert_eq!(
            refusal_of(&frame, &request::ADMISSION_LENIENT),
            (Ok(()), None),
            "{frame:02x?}"
        );
        assert_eq!(
            request_answers_by(&frame, ByDocument, &mut Shown::default()),
            request_answers_by(
                &frame,
                BySet(&AdmissionSet::DOCUMENT),
                &mut Shown::default()
            ),
            "{frame:02x?}"
        );
    }
}

/// A reader's own set, made of one its document names, refuses besides every
/// entry a chain does not know, one not marked mandatory among them, and says
/// why (docs/adr/0199, amendment of 2026-12-17).
///
/// Turns red where `ChainAdmit::judge` of the runtime's `chain.rs` reads an
/// unknown entry past without asking `AdmissionSet::refuse_unknown`.
#[test]
fn a_readers_set_may_refuse_every_entry_a_chain_does_not_know() {
    static CLOSED: AdmissionSet = push::ADMISSION_LENIENT.refusing_unknown();
    assert_eq!(
        read_push(&push_frame(&[SOURCE_INFO, UNKNOWN]), &CLOSED),
        refused(0x05, false, Refusal::Unknown)
    );
    assert_eq!(
        read_push(&push_frame(&[UNKNOWN_MANDATORY]), &CLOSED),
        refused(0x15, true, Refusal::UnknownMandatory)
    );
    assert_eq!(
        read_push(&push_frame(&[SOURCE_INFO, TIMESTAMP]), &CLOSED),
        Verdict::Read(vec![0x43, 0x41])
    );
}

/// A cursor that observes reads every frame whole, each entry shown and none
/// judged, whatever a set would refuse (docs/adr/0229, D2).
///
/// Turns red where a generated view's read judges an entry of a reader that
/// carries no set.
#[test]
fn an_observers_view_judges_nothing() {
    let frame = request_frame(
        &[TARGET_OUTSIDE, UNKNOWN_MANDATORY],
        &[RESERVED, SOURCE_INFO_UNREAD],
    );
    let mut hook = Shown::default();
    let mut view = CodecAdmissionRequestView::default();
    let mut cursor = SceCursor::new(&frame).observing();
    assert_eq!(
        CodecAdmissionRequestView::decode_with(&mut cursor, &mut view, &mut hook),
        Ok(())
    );
    assert_eq!((cursor.remaining(), cursor.refused()), (0, None));
    assert_eq!(
        hook.headers
            .iter()
            .map(|&(site, header)| (site, header & !MORE))
            .collect::<Vec<_>>(),
        vec![
            (REQUEST, TARGET_OUTSIDE[0]),
            (REQUEST, UNKNOWN_MANDATORY[0]),
            (PUSH, RESERVED[0]),
            (PUSH, SOURCE_INFO_UNREAD[0]),
        ]
    );
}

#[test]
fn a_target_outside_its_set_is_refused_and_one_inside_it_read() {
    for set in [&request::ADMISSION_LENIENT, &request::ADMISSION_STRICT] {
        let frame = request_frame(&[TARGET_OUTSIDE], &[TIMESTAMP]);
        match refusal_of(&frame, set) {
            (
                Err(CodecError::ChainEntryRefused),
                Some((
                    site,
                    RefusedEntry {
                        identity: 0x34,
                        mandatory: true,
                        why: Refusal::MalformedBody(_),
                    },
                )),
            ) => assert_eq!(site, REQUEST),
            other => panic!("{set:?}: the target outside its set is not the refusal: {other:?}"),
        }
        let frame = request_frame(&[TARGET], &[TIMESTAMP]);
        assert_eq!(refusal_of(&frame, set), (Ok(()), None));
    }
}

/// Read `frame` as `codec_admission_request`'s view, every chain judged by
/// `set`: what the set does with it, and the body of the target entry the
/// view keeps, as the view of its codec, if it keeps one (docs/adr/0180, D6,
/// amendment of 2026-12-22).
fn read_request_by(
    frame: &[u8],
    set: &'static AdmissionSet,
) -> (Verdict, Option<CodecAdmissionTargetView>) {
    let mut hook = Shown::default();
    let mut view = CodecAdmissionRequestView::default();
    let mut cursor = SceCursor::new(frame).admitting(set);
    let read = CodecAdmissionRequestView::decode_with(&mut cursor, &mut view, &mut hook);
    let kept = view.target.as_option().cloned();
    (verdict(read, &hook, &cursor, REQUEST), kept)
}

/// The target the body `body` holds, as the target's codec reads it.
fn target_of(body: &[u8]) -> CodecAdmissionTargetView {
    CodecAdmissionTargetView::decode(&mut SceCursor::new(body))
        .unwrap_or_else(|e| panic!("{body:02x?}: the target's codec refused {e:?}"))
}

/// One document vector of the request's chain: its entries, what the
/// document's set, `lenient` and `strict` do with the frame they make, the
/// message carrying a timestamp, and the body of the target entry the view
/// keeps where a set reads the frame.
struct MarkedVector {
    note: &'static str,
    entries: &'static [&'static [u8]],
    document: Verdict,
    lenient: Verdict,
    strict: Verdict,
    kept: Option<CodecAdmissionTargetView>,
}

/// docs/adr/0199, amendment of 2026-12-10: a known identity is whole, the
/// mandatory mark its entries bear one of its bits, so it is known only where
/// its entry bears that mark. An entry that bears the other is an entry of an
/// identity the chain does not know: refused where it is marked mandatory and
/// the set refuses such an entry, read past otherwise, shown to no hook, kept
/// in no field, and its body not read.
///
/// Turns red where `resolve_chain_admission` of `generator.rs` leaves the
/// mark out of the identity's span or `AdmissionSpans::whole` out of the
/// identity, where `ChainAdmit::identity` of the runtime's `chain.rs` clears
/// it or `ChainAdmit::admit` names a refused entry without the mark it bore,
/// or where `kept_fields` of `rust_view.rs` keeps an entry by the
/// identity as `<sce:known id>` states it rather than whole.
#[test]
fn a_known_identity_is_whole_and_known_only_where_its_entry_bears_its_mark() {
    let read = |headers: &[u8]| Verdict::Read(headers.to_vec());
    let vectors = [
        MarkedVector {
            note: "the QoS and the target entries, each marked as its identity states",
            entries: &[QOS, TARGET],
            document: read(&[0x21, 0x34, 0x41]),
            lenient: read(&[0x21, 0x34, 0x41]),
            strict: read(&[0x21, 0x34, 0x41]),
            kept: Some(target_of(&TARGET[1..])),
        },
        MarkedVector {
            note: "a target entry not marked, its body outside the set: read past unread",
            entries: &[TARGET_UNMARKED],
            document: read(&[0x41]),
            lenient: read(&[0x41]),
            strict: read(&[0x41]),
            kept: None,
        },
        MarkedVector {
            note: "a QoS entry marked mandatory: an unknown mandatory entry",
            entries: &[QOS_MANDATORY, TARGET],
            document: refused(0x31, true, Refusal::UnknownMandatory),
            lenient: read(&[0x34, 0x41]),
            strict: refused(0x31, true, Refusal::UnknownMandatory),
            kept: Some(target_of(&TARGET[1..])),
        },
        MarkedVector {
            note: "a target entry not marked before one that is: no repeat, the marked one kept",
            entries: &[TARGET_UNMARKED, TARGET],
            document: read(&[0x34, 0x41]),
            lenient: read(&[0x34, 0x41]),
            strict: read(&[0x34, 0x41]),
            kept: Some(target_of(&TARGET[1..])),
        },
    ];
    for vector in &vectors {
        let frame = request_frame(vector.entries, &[TIMESTAMP]);
        for (set, name, expected) in [
            (&AdmissionSet::DOCUMENT, "document", &vector.document),
            (&request::ADMISSION_LENIENT, "lenient", &vector.lenient),
            (&request::ADMISSION_STRICT, "strict", &vector.strict),
        ] {
            let (said, kept) = read_request_by(&frame, set);
            assert_eq!(&said, expected, "{}: the {name} set", vector.note);
            if matches!(said, Verdict::Read(_)) {
                assert_eq!(kept, vector.kept, "{}: the {name} set keeps", vector.note);
            }
        }
    }
    // An observer's eager decode reads every entry whatever its mark.
    let frame = request_frame(&[QOS_MANDATORY, TARGET_UNMARKED], &[TIMESTAMP]);
    let mut cursor = SceCursor::new(&frame);
    CodecAdmissionRequest::decode(&mut cursor)
        .unwrap_or_else(|e| panic!("the eager decode refused the request: {e:?}"));
    assert_eq!(cursor.remaining(), 0);
}

/// docs/adr/0199, amendment of 2026-12-10: the set `audit` reads the body of
/// the source info 0x43 by `codec_admission_source_info_zid`, which reads its
/// length and zid and leaves its sn unread, in place of the document's
/// `codec_admission_source_info`, which reads it whole; it reads every other
/// body by the document's codec, and judges every other entry by its rules.
///
/// Turns red where `chain_bodies_item` of `rust_view.rs` reads by the
/// document's codec before the set's, or where `admission_set_items` prints
/// the set without its bodies, names another site or identity, or numbers
/// its codec among codecs that hold none of its name.
#[test]
fn a_set_reads_a_known_identitys_body_by_the_codec_it_names() {
    assert_eq!(
        push::ADMISSION_AUDIT
            .bodies
            .iter()
            .map(|body| (body.site, body.id))
            .collect::<Vec<_>>(),
        vec![(PUSH, 0x43)]
    );
    let read = |headers: &[u8]| Verdict::Read(headers.to_vec());
    let cases: [(&[&[u8]], Verdict, Verdict); 4] = [
        (
            &[SOURCE_INFO],
            read(&[0x43]),
            refused(0x43, false, Refusal::UnreadBody),
        ),
        (&[TIMESTAMP], read(&[0x41]), read(&[0x41])),
        (
            &[TIMESTAMP, UNKNOWN_MANDATORY],
            refused(0x15, true, Refusal::UnknownMandatory),
            refused(0x15, true, Refusal::UnknownMandatory),
        ),
        (
            &[RESERVED, TIMESTAMP],
            refused(0x61, false, Refusal::Reserved),
            read(&[0x41]),
        ),
    ];
    for (entries, strict, audit) in &cases {
        let frame = push_frame(entries);
        assert_eq!(
            &read_push(&frame, &push::ADMISSION_STRICT),
            strict,
            "{entries:02x?}: the strict set"
        );
        assert_eq!(
            &read_push(&frame, &push::ADMISSION_AUDIT),
            audit,
            "{entries:02x?}: the audit set"
        );
    }
}

/// The read of a frame of `codec_admission_push` by `set` and what its hook
/// is shown, in order.
fn shown_by(frame: &[u8], set: &'static AdmissionSet) -> (Verdict, Vec<ShownItem>) {
    let mut hook = Shown::default();
    let mut view = CodecAdmissionPushView::default();
    let mut cursor = SceCursor::new(frame).admitting(set);
    let read = CodecAdmissionPushView::decode_with(&mut cursor, &mut view, &mut hook);
    (verdict(read, &hook, &cursor, PUSH), hook.shown)
}

/// docs/adr/0225, D7, amendment of 2026-12-20: each known body is read once in
/// a walk, by the codec the set the reader carries names for it or else by the
/// document's, and the hook is shown the view that read made before the entry
/// whose body it is; a body the set refuses is shown to no hook, nor is its
/// entry; an observer reads no body, and is shown every entry.
///
/// Turns red where the generated bodies of `rust_view.rs` (`chain_bodies_item`)
/// read a body by another codec, show the hook another view, or are not asked
/// by the walk before the entry is shown; or where the runtime's
/// `read_known_body` shows the hook a body it refused, or reads one for an
/// observer.
#[test]
fn the_hook_is_shown_each_known_body_as_the_view_its_codec_read() {
    let frame = push_frame(&[TIMESTAMP, SOURCE_INFO]);
    let document = vec![
        ShownItem::Body(PUSH, 0x41, "codec_zenoh_timestamp_ext", None),
        ShownItem::Entry(PUSH, 0x41),
        ShownItem::Body(PUSH, 0x43, "codec_admission_source_info", Some(0xab)),
        ShownItem::Entry(PUSH, 0x43),
    ];
    for set in [
        &AdmissionSet::DOCUMENT,
        &push::ADMISSION_LENIENT,
        &push::ADMISSION_STRICT,
    ] {
        assert_eq!(
            shown_by(&frame, set),
            (Verdict::Read(vec![0x41, 0x43]), document.clone()),
            "{set:?}"
        );
    }
    // The set `audit` reads the source info by a codec of its own, which leaves
    // a byte unread that the set refuses: the hook is shown the timestamp and
    // its entry, and nothing of the source info.
    assert_eq!(
        shown_by(&frame, &push::ADMISSION_AUDIT),
        (
            refused(0x43, false, Refusal::UnreadBody),
            document[..2].to_vec()
        )
    );
    // A body its codec reads leaving a byte unread is read where the set reads
    // past such bytes, and the view the codec read is the one shown.
    let frame = push_frame(&[SOURCE_INFO_UNREAD]);
    assert_eq!(
        shown_by(&frame, &push::ADMISSION_LENIENT),
        (
            Verdict::Read(vec![0x43]),
            vec![
                ShownItem::Body(PUSH, 0x43, "codec_admission_source_info", Some(0xab)),
                ShownItem::Entry(PUSH, 0x43),
            ]
        )
    );
    let mut hook = Shown::default();
    let mut view = CodecAdmissionPushView::default();
    let mut cursor = SceCursor::new(&frame).observing();
    assert_eq!(
        CodecAdmissionPushView::decode_with(&mut cursor, &mut view, &mut hook),
        Ok(())
    );
    assert_eq!(hook.shown, vec![ShownItem::Entry(PUSH, 0x43)]);
}

/// The body of the entry `entry` of the corpus (`source`'s `extensions`), the
/// bytes past its header as `binary_model.py` writes them: a ZBuf's length and
/// its bytes, a ZInt's one byte, a unit's none.
fn body_of(entry: &serde_json::Value) -> Vec<u8> {
    let byte = |value: &serde_json::Value| {
        value
            .as_u64()
            .and_then(|b| u8::try_from(b).ok())
            .filter(|b| *b < 0x80)
            .expect("a byte the corpus writes as one")
    };
    let body = &entry["body"]["body"];
    match entry["body"]["arm"].as_str() {
        Some("codec_zenoh_ext_zbuf") => {
            let bytes: Vec<u8> = body["value"]
                .as_array()
                .expect("a ZBuf holds its bytes")
                .iter()
                .map(byte)
                .collect();
            let mut out = vec![u8::try_from(bytes.len()).expect("a short ZBuf")];
            out.extend(bytes);
            out
        }
        Some("codec_zenoh_ext_zint") => vec![byte(&body["value"])],
        _ => Vec::new(),
    }
}

/// The set the corpus names `name`, of the codec whose sets are `sets`.
fn set_named(name: &str, sets: &[(&str, &'static AdmissionSet)]) -> &'static AdmissionSet {
    if name == "document" {
        return &AdmissionSet::DOCUMENT;
    }
    sets.iter()
        .find(|(named, _)| *named == name)
        .map(|(_, set)| *set)
        .unwrap_or_else(|| panic!("the corpus names the set {name}, which the codec does not"))
}

/// The rows of the corpus of `codec` (`tests/forge/conformance/numerical_reference.json`),
/// written by `binary_model.py`, an independent reading of the page.
fn corpus(codec: &str) -> Vec<serde_json::Value> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../tests/forge/conformance/numerical_reference.json"
    );
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("read {path}: {e}"));
    let reference: serde_json::Value = serde_json::from_str(&text).expect("the reference is JSON");
    reference["codecs"][codec]["sources"]
        .as_array()
        .unwrap_or_else(|| panic!("the corpus holds the sources of {codec}"))
        .clone()
}

/// docs/adr/0180, D6, amendment of 2026-12-22, and docs/adr/0225, D7: a field
/// that keeps the body of a known identity its document reads by a codec holds
/// that codec's view of the body of the entry every other lane's kept accessor
/// answers, the place the corpus states for each set (docs/adr/0229, D4 and
/// D6), and none where the corpus states none: the lanes differ in what the
/// field holds, the body's view or its entry, and not in the value read through
/// it. Held over every row of the corpus of the message, whose timestamp is
/// kept so, and of the request, whose target is.
///
/// Turns red where the arms `numbered_bodies_item` of `rust_view.rs` prints for
/// the codecs a view keeps a body as the view of keep a body other than the
/// last kept entry's, or keep it by another identity; where
/// `ChainNotes::kept_slots` names the place of a body by another codec or
/// identity; or where the runtime's `judge_entry_body` hands a body other than
/// the entry's past its header, or keeps one where the corpus keeps none.
#[test]
fn a_kept_body_is_the_body_of_the_entry_the_corpus_keeps_under_every_set() {
    let push_sets: [(&str, &'static AdmissionSet); 3] = [
        ("lenient", &push::ADMISSION_LENIENT),
        ("strict", &push::ADMISSION_STRICT),
        ("audit", &push::ADMISSION_AUDIT),
    ];
    let request_sets: [(&str, &'static AdmissionSet); 2] = [
        ("lenient", &request::ADMISSION_LENIENT),
        ("strict", &request::ADMISSION_STRICT),
    ];
    let mut held = (0, 0);
    for row in corpus("codec_admission_push") {
        let frame: Vec<u8> = serde_json::from_value(row["encoded"].clone()).expect("a frame");
        let entries = row["source"]["extensions"].as_array().expect("its entries");
        for (name, verdict) in row["admission"].as_object().expect("its verdicts") {
            if !verdict["refused"].is_null() {
                continue;
            }
            let set = set_named(name, &push_sets);
            let mut view = CodecAdmissionPushView::default();
            let mut cursor = SceCursor::new(&frame).admitting(set);
            CodecAdmissionPushView::decode_with(&mut cursor, &mut view, &mut Shown::default())
                .unwrap_or_else(|e| panic!("{name}: {frame:02x?} refused {e:?}"));
            let body = verdict["kept"]["extensions"]["timestamp"]
                .as_u64()
                .map(|place| body_of(&entries[usize::try_from(place).expect("a place")]));
            let expected = body.as_deref().map(|body| {
                held.0 += 1;
                CodecZenohTimestampExtView::decode(&mut SceCursor::new(body))
                    .unwrap_or_else(|e| panic!("{body:02x?}: the timestamp's codec refused {e:?}"))
            });
            assert_eq!(
                view.timestamp.as_option(),
                expected.as_ref(),
                "{name}: {frame:02x?}"
            );
        }
    }
    for row in corpus("codec_admission_request") {
        let frame: Vec<u8> = serde_json::from_value(row["encoded"].clone()).expect("a frame");
        let entries = row["source"]["extensions"].as_array().expect("its entries");
        for (name, verdict) in row["admission"].as_object().expect("its verdicts") {
            if !verdict["refused"].is_null() {
                continue;
            }
            let (said, kept) = read_request_by(&frame, set_named(name, &request_sets));
            assert!(
                matches!(said, Verdict::Read(_)),
                "{name}: {frame:02x?} {said:?}"
            );
            let expected = verdict["kept"]["extensions"]["target"]
                .as_u64()
                .map(|place| {
                    held.1 += 1;
                    target_of(&body_of(&entries[usize::try_from(place).expect("a place")]))
                });
            assert_eq!(kept, expected, "{name}: {frame:02x?}");
        }
    }
    assert!(
        held.0 > 0 && held.1 > 0,
        "the corpus keeps no body of one of the codecs: {held:?}"
    );
}

/// docs/adr/0180, D6, amendment of 2026-12-22: an observer's read judges no
/// chain and reads no body (docs/adr/0229, D2), so a field that keeps a body as
/// its view is none in it, where it kept the entry before; a participant's read
/// of the same frame keeps the body.
///
/// Turns red where the runtime's `body_step_keeping` reads a body for a reader
/// that carries no set.
#[test]
fn an_observers_read_keeps_no_body() {
    let frame = request_frame(&[TARGET], &[TIMESTAMP]);
    let mut view = CodecAdmissionRequestView::default();
    let mut cursor = SceCursor::new(&frame).observing();
    assert_eq!(
        CodecAdmissionRequestView::decode_with(&mut cursor, &mut view, &mut Shown::default()),
        Ok(())
    );
    assert!(
        view.target.as_option().is_none(),
        "an observer keeps a target"
    );
    let frame = push_frame(&[TIMESTAMP]);
    let mut view = CodecAdmissionPushView::default();
    let mut cursor = SceCursor::new(&frame).observing();
    assert_eq!(
        CodecAdmissionPushView::decode_with(&mut cursor, &mut view, &mut Shown::default()),
        Ok(())
    );
    assert!(
        view.timestamp.as_option().is_none(),
        "an observer keeps a timestamp"
    );
    let mut cursor = SceCursor::new(&frame);
    let view = CodecAdmissionPushView::decode(&mut cursor).expect("the frame is admitted");
    assert_eq!(view.timestamp.as_option().map(|t| t.ext_size), Some(3));
}

use sce_forge_runtime::codec::{Admission, ByDocument, BySet};

/// A cursor over `frame` that judges by `set`, or an observer's where it is
/// none.
fn cursor_of<'f>(frame: &'f [u8], set: Option<&'static AdmissionSet>) -> SceCursor<'f> {
    match set {
        Some(set) => SceCursor::new(frame).admitting(set),
        None => SceCursor::new(frame).observing(),
    }
}

/// What reading `frame` as the message answers by a cursor of `set`
/// ([`cursor_of`]) with `hook`: the read, the view and the refused entry,
/// as text.
fn push_answers<'f, H: push::CodecAdmissionPushHook<'f>>(
    frame: &'f [u8],
    set: Option<&'static AdmissionSet>,
    hook: &mut H,
) -> String {
    let mut view = CodecAdmissionPushView::default();
    let mut cursor = cursor_of(frame, set);
    let read = CodecAdmissionPushView::decode_with(&mut cursor, &mut view, hook);
    format!("{read:?} {view:?} {:?}", cursor.refused())
}

/// [`push_answers`] of the request.
fn request_answers<'f, H: request::CodecAdmissionRequestHook<'f>>(
    frame: &'f [u8],
    set: Option<&'static AdmissionSet>,
    hook: &mut H,
) -> String {
    let mut view = CodecAdmissionRequestView::default();
    let mut cursor = cursor_of(frame, set);
    let read = CodecAdmissionRequestView::decode_with(&mut cursor, &mut view, hook);
    format!("{read:?} {view:?} {:?}", cursor.refused())
}

/// The frames of the corpus of `codec` and their neighbours: each cut short
/// at every length, and each with every byte in turn put to each value of a
/// header or a body its chains know, refuse, reserve or mark.
fn corpus_and_neighbours(codec: &str) -> Vec<Vec<u8>> {
    const BYTES: [u8; 16] = [
        0x00, 0x02, 0x05, 0x12, 0x15, 0x21, 0x24, 0x31, 0x34, 0x41, 0x43, 0x61, 0x80, 0x92, 0xA4,
        0xFF,
    ];
    let mut frames = Vec::new();
    for row in corpus(codec) {
        let frame: Vec<u8> = serde_json::from_value(row["encoded"].clone()).expect("a frame");
        for len in 0..frame.len() {
            frames.push(frame[..len].to_vec());
        }
        for at in 0..frame.len() {
            for byte in BYTES {
                let mut near = frame.clone();
                near[at] = byte;
                frames.push(near);
            }
        }
        frames.push(frame);
    }
    frames
}

/// What reading `frame` as the message answers from a cursor of the
/// document's set, judged by `admission`, a type of the read
/// ([`SceCursor::read_frame_by`]), with `hook`: the read, the view and the
/// refused entry, as text, as [`push_answers`] answers.
fn push_answers_by<S: Admission>(frame: &[u8], admission: S, hook: &mut Shown) -> String {
    let mut view = CodecAdmissionPushView::default();
    let mut cursor = SceCursor::new(frame);
    let read = cursor.read_frame_by(admission, hook, |reader, hook| {
        CodecAdmissionPushView::read_into_with(reader, &mut view, hook)
    });
    format!("{read:?} {view:?} {:?}", cursor.refused())
}

/// [`push_answers_by`] of the request.
fn request_answers_by<S: Admission>(frame: &[u8], admission: S, hook: &mut Shown) -> String {
    let mut view = CodecAdmissionRequestView::default();
    let mut cursor = SceCursor::new(frame);
    let read = cursor.read_frame_by(admission, hook, |reader, hook| {
        CodecAdmissionRequestView::read_into_with(reader, &mut view, hook)
    });
    format!("{read:?} {view:?} {:?}", cursor.refused())
}

/// docs/adr/0225, D7, ninth amendment: a read by the document's own set, an
/// admission its caller names as a type ([`ByDocument`]), walks each chain by
/// the straight read, the walker specialized to that set, so each frame of the
/// corpus of the message and of the request, and each of their neighbours,
/// is read to the answer the walker gives a reader of the document's set: the
/// verdict, the view and the body it keeps, the refused entry, and every
/// entry and body the hook is shown. A read by a set named at run time
/// ([`BySet`]) is the walker's and answers what a cursor of that set answers,
/// under the document's set, a set of its rules by another name and each set
/// the documents name. Of two entries of one identity the last is kept where
/// the document lets it repeat, and the second refuses the frame where it
/// refuses a repeat, every way.
///
/// Turns red where the runtime's `ChainAdmit::admit_by_document` or
/// `walk_chain_by_document` answers a frame otherwise than
/// `walk_chain_with`: another rank, another refusal, a repeat judged
/// otherwise or a body read or kept otherwise; or where `read_frame_by`
/// judges by another set than its admission's or shows the hook otherwise.
#[test]
fn a_read_by_the_documents_set_answers_what_the_walker_answers_of_the_corpus_and_its_neighbours() {
    static AS_DOCUMENT: AdmissionSet = AdmissionSet {
        ..AdmissionSet::DOCUMENT
    };
    let push_sets: [&'static AdmissionSet; 5] = [
        &AdmissionSet::DOCUMENT,
        &AS_DOCUMENT,
        &push::ADMISSION_LENIENT,
        &push::ADMISSION_STRICT,
        &push::ADMISSION_AUDIT,
    ];
    let request_sets: [&'static AdmissionSet; 4] = [
        &AdmissionSet::DOCUMENT,
        &AS_DOCUMENT,
        &request::ADMISSION_LENIENT,
        &request::ADMISSION_STRICT,
    ];
    let mut tally = (0u32, 0u32, 0u32);
    let mut count = |answer: &str| {
        tally.0 += 1;
        tally.1 += u32::from(answer.starts_with("Ok"));
        tally.2 += u32::from(answer.starts_with("Err(ChainEntryRefused)"));
    };
    for frame in corpus_and_neighbours("codec_admission_push") {
        let mut walked = Shown::default();
        let by_walker = push_answers(&frame, Some(&AdmissionSet::DOCUMENT), &mut walked);
        let mut straight = Shown::default();
        let by_document = push_answers_by(&frame, ByDocument, &mut straight);
        count(&by_walker);
        assert_eq!(
            (by_document, straight.headers, straight.shown),
            (by_walker, walked.headers, walked.shown),
            "by the document: {frame:02x?}"
        );
        for set in push_sets {
            let mut walked = Shown::default();
            let by_cursor = push_answers(&frame, Some(set), &mut walked);
            let mut judged = Shown::default();
            let by_set = push_answers_by(&frame, BySet(set), &mut judged);
            assert_eq!(
                (by_set, judged.headers, judged.shown),
                (by_cursor, walked.headers, walked.shown),
                "{set:?}: {frame:02x?}"
            );
        }
    }
    for frame in corpus_and_neighbours("codec_admission_request") {
        let mut walked = Shown::default();
        let by_walker = request_answers(&frame, Some(&AdmissionSet::DOCUMENT), &mut walked);
        let mut straight = Shown::default();
        let by_document = request_answers_by(&frame, ByDocument, &mut straight);
        count(&by_walker);
        assert_eq!(
            (by_document, straight.headers, straight.shown),
            (by_walker, walked.headers, walked.shown),
            "by the document: {frame:02x?}"
        );
        for set in request_sets {
            let mut walked = Shown::default();
            let by_cursor = request_answers(&frame, Some(set), &mut walked);
            let mut judged = Shown::default();
            let by_set = request_answers_by(&frame, BySet(set), &mut judged);
            assert_eq!(
                (by_set, judged.headers, judged.shown),
                (by_cursor, walked.headers, walked.shown),
                "{set:?}: {frame:02x?}"
            );
        }
    }
    assert!(
        tally.1 > 0 && tally.2 > 0,
        "the frames read none whole or refused no entry: {tally:?}"
    );
}
