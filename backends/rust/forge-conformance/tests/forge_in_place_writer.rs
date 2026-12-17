// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// Gated on `alloc` like the other generated-codec tests of this crate.
#![cfg(feature = "alloc")]

//! `sce:source="in-place"` states that no build reads the codec by its table
//! (docs/adr/0232), and moves nothing else of the Rust a build prints
//! (docs/adr/0171, amendment of 2026-12-17).
//!
//! Each codec here is compiled twice: as the catalog states it (`parts`), and
//! stating `sce:source="in-place"` on its root and nothing else
//! (`in_place`, written by build.rs). Both writers read each accessor of a
//! value where it lies. A consumer's own types implement the twin's source
//! traits. For every value, the twin writes from the consumer's types and from
//! its own parts the bytes the catalog's writer writes from the parts, and
//! counts the length they write. A consumer's types written by the catalog's
//! own writer are held to the codec's table by
//! `forge_source_against_its_table.rs`; no table writes a chain placed by
//! identity, so its frames here are held to their length and their order too.

mod parts {
    pub mod codec_zenoh_put {
        include!(concat!(env!("OUT_DIR"), "/codec_zenoh_put.rs"));
    }
    pub mod codec_zenoh_del {
        include!(concat!(env!("OUT_DIR"), "/codec_zenoh_del.rs"));
    }
    pub mod codec_zenoh_push_body {
        include!(concat!(env!("OUT_DIR"), "/codec_zenoh_push_body.rs"));
    }
    pub mod codec_chain_admit_entry {
        include!(concat!(env!("OUT_DIR"), "/codec_chain_admit_entry.rs"));
    }
    pub mod codec_chain_placed {
        include!(concat!(env!("OUT_DIR"), "/codec_chain_placed.rs"));
    }
}

mod in_place {
    pub mod codec_zenoh_put {
        include!(concat!(env!("OUT_DIR"), "/in_place/codec_zenoh_put.rs"));
    }
    pub mod codec_zenoh_del {
        include!(concat!(env!("OUT_DIR"), "/in_place/codec_zenoh_del.rs"));
    }
    pub mod codec_zenoh_push_body {
        include!(concat!(
            env!("OUT_DIR"),
            "/in_place/codec_zenoh_push_body.rs"
        ));
    }
    pub mod codec_chain_admit_entry {
        include!(concat!(
            env!("OUT_DIR"),
            "/in_place/codec_chain_admit_entry.rs"
        ));
    }
    pub mod codec_chain_placed {
        include!(concat!(env!("OUT_DIR"), "/in_place/codec_chain_placed.rs"));
    }
}

use core::convert::Infallible;
use in_place::codec_chain_admit_entry::CodecChainAdmitEntrySource;
use in_place::codec_chain_placed::{CodecChainPlacedExtensionsSource, CodecChainPlacedSource};
use in_place::codec_zenoh_del::CodecZenohDelSource;
use in_place::codec_zenoh_push_body::{
    CodecZenohPushBodyEnvelopeSource, CodecZenohPushBodySource, CodecZenohPushBodyUnknownTag,
    CodecZenohPushBodyVariantForm, CodecZenohPushBodyWire,
};
use in_place::codec_zenoh_put::CodecZenohPutSource;
use sce_forge_runtime::codec::{BoundedIter, Maybe, VecSink};

/// The bytes `write` writes into a sink that grows as it is written.
fn written(write: impl FnOnce(&mut VecSink<'_>) -> Result<(), Infallible>) -> Vec<u8> {
    let mut bytes = Vec::new();
    let Ok(()) = write(&mut VecSink::new(&mut bytes));
    bytes
}

// ── a variant: the push body over its put and del arms and its catch-all ──

/// A put body as a consumer holds it.
struct Put {
    payload: u8,
}

impl CodecZenohPutSource for Put {
    fn payload(&self) -> u8 {
        self.payload
    }
}

/// A del body as a consumer holds it: nothing.
struct Del;

impl CodecZenohDelSource for Del {}

/// The arm a consumer's push holds, the catch-all with the tag no arm names.
enum Pushed {
    Put(Put),
    Del(Del),
    Other { tag: u8, body: Put },
}

/// A push body as a consumer holds it: the three bits of the header beside
/// the arm's tag, and the arm.
struct Push {
    rest: u8,
    body: Pushed,
}

impl CodecZenohPushBodyEnvelopeSource for Push {
    fn header(&self) -> u8 {
        self.rest << 5
    }
}

impl CodecZenohPushBodySource for Push {
    fn body(
        &self,
    ) -> CodecZenohPushBodyVariantForm<
        '_,
        impl CodecZenohPutSource,
        impl CodecZenohDelSource,
        impl CodecZenohPutSource,
    > {
        match &self.body {
            Pushed::Put(body) => CodecZenohPushBodyVariantForm::CodecZenohPut(body),
            Pushed::Del(body) => CodecZenohPushBodyVariantForm::CodecZenohDel(body),
            Pushed::Other { tag, body } => CodecZenohPushBodyVariantForm::Default {
                tag: CodecZenohPushBodyUnknownTag::new(*tag).expect("a tag no arm names"),
                body,
            },
        }
    }
}

/// The catalog's parts of `push`.
fn push_parts(push: &Push) -> parts::codec_zenoh_push_body::CodecZenohPushBodyParts {
    use parts::codec_zenoh_push_body::{
        CodecZenohPushBodyPartsBody as Body, CodecZenohPushBodyUnknownTag as Tag,
    };
    use parts::codec_zenoh_put::CodecZenohPutParts;
    let body = match &push.body {
        Pushed::Put(put) => Body::CodecZenohPut(CodecZenohPutParts {
            payload: put.payload,
        }),
        Pushed::Del(Del) => Body::CodecZenohDel(parts::codec_zenoh_del::CodecZenohDelParts {}),
        Pushed::Other { tag, body } => Body::Default {
            tag: Tag::new(*tag).expect("a tag no arm names"),
            body: CodecZenohPutParts {
                payload: body.payload,
            },
        },
    };
    parts::codec_zenoh_push_body::CodecZenohPushBodyParts {
        header: push.header(),
        body,
    }
}

/// The twin's own parts of `push`, one implementation of its source among
/// others.
fn push_twin_parts(push: &Push) -> in_place::codec_zenoh_push_body::CodecZenohPushBodyParts {
    use in_place::codec_zenoh_push_body::CodecZenohPushBodyPartsBody as Body;
    use in_place::codec_zenoh_put::CodecZenohPutParts;
    let body = match &push.body {
        Pushed::Put(put) => Body::CodecZenohPut(CodecZenohPutParts {
            payload: put.payload,
        }),
        Pushed::Del(Del) => Body::CodecZenohDel(in_place::codec_zenoh_del::CodecZenohDelParts {}),
        Pushed::Other { tag, body } => Body::Default {
            tag: CodecZenohPushBodyUnknownTag::new(*tag).expect("a tag no arm names"),
            body: CodecZenohPutParts {
                payload: body.payload,
            },
        },
    };
    in_place::codec_zenoh_push_body::CodecZenohPushBodyParts {
        header: push.header(),
        body,
    }
}

/// Every push the test writes: each arm under each value of the three bits
/// beside the tag, the catch-all under the least, a middle and the greatest
/// tag no arm names.
fn pushes() -> Vec<Push> {
    let mut pushes = Vec::new();
    for rest in 0..8u8 {
        pushes.push(Push {
            rest,
            body: Pushed::Put(Put {
                payload: rest.wrapping_mul(37),
            }),
        });
        pushes.push(Push {
            rest,
            body: Pushed::Del(Del),
        });
        for tag in [0u8, 3, 31] {
            pushes.push(Push {
                rest,
                body: Pushed::Other {
                    tag,
                    body: Put {
                        payload: 0xA5 ^ tag,
                    },
                },
            });
        }
    }
    pushes
}

/// The writer of a codec with a variant read where it lies writes from a
/// consumer's value, and from its own parts, the bytes the catalog's parts
/// write, and counts their length, for every arm and the catch-all.
///
/// Turns red where `provided_write_items` of `rust_source.rs` writes the
/// value by anything but the codec's printed body, or where the source trait
/// reads the header or the arm other than the parts writer does.
#[test]
fn a_variant_read_where_it_lies_writes_the_bytes_of_its_parts() {
    for push in pushes() {
        let expected = written(|w| push_parts(&push).encode(w));
        let from_consumer = written(|w| CodecZenohPushBodyWire::encode_form(&push, w));
        let from_twin_parts = written(|w| push_twin_parts(&push).encode(w));
        assert_eq!(
            from_consumer, expected,
            "rest {} from the consumer's value",
            push.rest
        );
        assert_eq!(
            from_twin_parts, expected,
            "rest {} from the twin's parts",
            push.rest
        );
        assert_eq!(
            CodecZenohPushBodyWire::size_of(&push),
            expected.len(),
            "the count of the consumer's value"
        );
        assert_eq!(
            parts::codec_zenoh_push_body::CodecZenohPushBodyWire::size_of(&push_parts(&push)),
            expected.len(),
            "the count of the catalog's parts"
        );
    }
}

/// The entry of each arm (docs/adr/0171 D2) of a codec read where it lies is
/// handed the consumer's value beside the arm and the consumer's body of the
/// arm, and writes and counts what the entry of the catalog's parts does.
///
/// Turns red where `arm_entry` of `rust_source.rs` reads the envelope or the
/// body of a source other than the entry of the parts does, or counts other
/// than it writes.
#[test]
fn an_arm_entry_read_where_it_lies_writes_the_bytes_of_its_parts() {
    use parts::codec_zenoh_push_body::{
        CodecZenohPushBodyEnvelopeParts as Envelope, CodecZenohPushBodyUnknownTag as Tag,
        CodecZenohPushBodyWire as PartsWire,
    };
    use parts::codec_zenoh_put::CodecZenohPutParts;
    for push in pushes() {
        let envelope = Envelope {
            header: push.header(),
        };
        let (expected, counted, from_consumer, counted_in_place) = match &push.body {
            Pushed::Put(put) => {
                let body = CodecZenohPutParts {
                    payload: put.payload,
                };
                (
                    written(|w| PartsWire::encode_codec_zenoh_put(&envelope, &body, w)),
                    PartsWire::count_codec_zenoh_put(&envelope, &body),
                    written(|w| CodecZenohPushBodyWire::encode_codec_zenoh_put(&push, put, w)),
                    CodecZenohPushBodyWire::count_codec_zenoh_put(&push, put),
                )
            }
            Pushed::Del(del) => {
                let body = parts::codec_zenoh_del::CodecZenohDelParts {};
                (
                    written(|w| PartsWire::encode_codec_zenoh_del(&envelope, &body, w)),
                    PartsWire::count_codec_zenoh_del(&envelope, &body),
                    written(|w| CodecZenohPushBodyWire::encode_codec_zenoh_del(&push, del, w)),
                    CodecZenohPushBodyWire::count_codec_zenoh_del(&push, del),
                )
            }
            Pushed::Other { tag, body } => {
                let parts_tag = Tag::new(*tag).expect("a tag no arm names");
                let twin_tag = CodecZenohPushBodyUnknownTag::new(*tag).expect("a tag no arm names");
                let parts_body = CodecZenohPutParts {
                    payload: body.payload,
                };
                (
                    written(|w| PartsWire::encode_default(&envelope, parts_tag, &parts_body, w)),
                    PartsWire::count_default(&envelope, parts_tag, &parts_body),
                    written(|w| CodecZenohPushBodyWire::encode_default(&push, twin_tag, body, w)),
                    CodecZenohPushBodyWire::count_default(&push, twin_tag, body),
                )
            }
        };
        assert_eq!(from_consumer, expected, "rest {}", push.rest);
        assert_eq!(counted, expected.len(), "the count of the parts' entry");
        assert_eq!(
            counted_in_place,
            expected.len(),
            "the count of the entry read where it lies"
        );
        // The arm's entry writes what the codec's write writes for the value.
        assert_eq!(expected, written(|w| push_parts(&push).encode(w)));
    }
}

// ── a chain placed by identity ──────────────────────────────────────────

/// An entry of the chain as a consumer holds it: its identity and its value,
/// the flag that another entry follows left to the encode.
#[derive(Clone, Copy)]
struct Ext {
    id: u8,
    value: u8,
}

impl CodecChainAdmitEntrySource for Ext {
    fn header(&self) -> u8 {
        self.id
    }
    fn value(&self) -> u8 {
        self.value
    }
}

/// The chain as a consumer holds it: each entry by its identity, and the
/// entries it forwards unread.
struct Extensions {
    three: Option<Ext>,
    one: Option<Ext>,
    two: Option<Ext>,
    forwarded: Vec<Ext>,
}

impl CodecChainPlacedExtensionsSource for Extensions {
    type Entry<'s>
        = &'s Ext
    where
        Self: 's;

    fn ext_three(&self) -> Option<Self::Entry<'_>> {
        self.three.as_ref()
    }
    fn ext_one(&self) -> Option<Self::Entry<'_>> {
        self.one.as_ref()
    }
    fn ext_two(&self) -> Option<Self::Entry<'_>> {
        self.two.as_ref()
    }
    fn forwarded(&self) -> BoundedIter<impl ExactSizeIterator<Item = Self::Entry<'_>> + Clone, 1> {
        BoundedIter::new(self.forwarded.iter()).expect("the sender forwards one entry at most")
    }
}

/// A message as a consumer holds it.
struct Message {
    header: u8,
    extensions: Extensions,
    trailer: u8,
}

impl CodecChainPlacedSource for Message {
    fn header(&self) -> u8 {
        self.header
    }
    fn extensions(
        &self,
    ) -> Option<
        BoundedIter<impl ExactSizeIterator<Item = impl CodecChainAdmitEntrySource> + Clone, 4, 1>,
    > {
        CodecChainPlacedExtensionsSource::entries(&self.extensions).present::<1>()
    }
    fn trailer(&self) -> u8 {
        self.trailer
    }
}

/// Every message the test writes: each identity placed or not, with no
/// forwarded entry and with one, the header the sender gives with and
/// without its `Z`.
fn messages() -> Vec<Message> {
    let mut messages = Vec::new();
    for placed in 0..8u8 {
        for forwards in [false, true] {
            for header in [0x03u8, 0x83] {
                let at = |bit: u8, id: u8| {
                    (placed & bit != 0).then_some(Ext {
                        id,
                        value: id * 0x11,
                    })
                };
                messages.push(Message {
                    header,
                    extensions: Extensions {
                        three: at(1, 0x03),
                        one: at(2, 0x01),
                        two: at(4, 0x02),
                        forwarded: if forwards {
                            vec![Ext { id: 0x05, value: 5 }]
                        } else {
                            Vec::new()
                        },
                    },
                    trailer: 9,
                });
            }
        }
    }
    messages
}

/// The bytes the catalog's parts of `message` write, and the count of them.
fn catalog_written(message: &Message) -> (Vec<u8>, usize) {
    use parts::codec_chain_admit_entry::CodecChainAdmitEntryParts as Entry;
    use parts::codec_chain_placed::{
        CodecChainPlacedExtensionsPlaced as Placed, CodecChainPlacedParts, CodecChainPlacedWire,
    };
    let entry = |e: &Ext| Entry {
        header: e.id,
        value: e.value,
    };
    let place = |e: &Option<Ext>| {
        e.as_ref()
            .map_or_else(Maybe::none, |e| Maybe::some(entry(e)))
    };
    let forwarded: Vec<Entry> = message.extensions.forwarded.iter().map(entry).collect();
    let mut extensions = Placed {
        ext_three: place(&message.extensions.three),
        ext_one: place(&message.extensions.one),
        ext_two: place(&message.extensions.two),
        ..Default::default()
    };
    if let [only] = forwarded.as_slice() {
        extensions.forwarded = core::array::from_ref(only).into();
    }
    let parts = CodecChainPlacedParts {
        header: message.header,
        extensions,
        trailer: message.trailer,
    };
    (
        written(|w| parts.encode(w)),
        CodecChainPlacedWire::size_of(&parts),
    )
}

/// The bytes the twin's own parts of `message` write, the placed parts one
/// implementation of the chain's source.
fn twin_parts_written(message: &Message) -> Vec<u8> {
    use in_place::codec_chain_admit_entry::CodecChainAdmitEntryParts as Entry;
    use in_place::codec_chain_placed::{
        CodecChainPlacedExtensionsPlaced as Placed, CodecChainPlacedParts,
    };
    let entry = |e: &Ext| Entry {
        header: e.id,
        value: e.value,
    };
    let place = |e: &Option<Ext>| {
        e.as_ref()
            .map_or_else(Maybe::none, |e| Maybe::some(entry(e)))
    };
    let forwarded: Vec<Entry> = message.extensions.forwarded.iter().map(entry).collect();
    let mut extensions = Placed {
        ext_three: place(&message.extensions.three),
        ext_one: place(&message.extensions.one),
        ext_two: place(&message.extensions.two),
        ..Default::default()
    };
    if let [only] = forwarded.as_slice() {
        extensions.forwarded = core::array::from_ref(only).into();
    }
    let parts = CodecChainPlacedParts {
        header: message.header,
        extensions,
        trailer: message.trailer,
    };
    written(|w| parts.encode(w))
}

/// A chain placed by identity, read where it lies through its source by
/// identity, writes the bytes the catalog's placed parts write, and counts
/// their length, for every combination of the identities placed or not, with
/// an entry forwarded and without: the frame is the header, the two bytes of
/// each entry the consumer holds, and the trailer, so nothing stands in the
/// place of an identity it does not place.
///
/// Turns red where `placed_source` of `rust_source.rs` walks the places in
/// another order than the document states them, leaves the forwarded entries
/// out or puts them first, or `placed_walk` of the runtime skips a place.
#[test]
fn a_chain_by_identity_read_where_it_lies_writes_the_bytes_of_its_parts() {
    use in_place::codec_chain_placed::CodecChainPlacedWire;
    for message in messages() {
        let (expected, counted) = catalog_written(&message);
        let from_consumer = written(|w| CodecChainPlacedWire::encode_form(&message, w));
        let case = (
            message.extensions.three.is_some(),
            message.extensions.one.is_some(),
            message.extensions.two.is_some(),
            message.extensions.forwarded.len(),
            message.header,
        );
        assert_eq!(
            from_consumer, expected,
            "{case:?} from the consumer's value"
        );
        let extensions = &message.extensions;
        let entries = [&extensions.three, &extensions.one, &extensions.two]
            .into_iter()
            .flatten()
            .chain(&extensions.forwarded);
        assert_eq!(
            from_consumer.len(),
            2 + 2 * entries.clone().count(),
            "{case:?}: an entry the consumer does not hold is written"
        );
        assert!(
            from_consumer[1..from_consumer.len() - 1]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|&[header, value]| (header & 0x7F, value))
                .eq(entries.map(|entry| (entry.id, entry.value))),
            "{case:?}: the entries of {from_consumer:02x?} are not the consumer's"
        );
        assert_eq!(
            twin_parts_written(&message),
            expected,
            "{case:?} from the twin's parts"
        );
        assert_eq!(
            counted,
            expected.len(),
            "{case:?}: the count of the catalog's parts"
        );
        assert_eq!(
            CodecChainPlacedWire::size_of(&message),
            expected.len(),
            "{case:?}: the count of the consumer's value"
        );
    }
}

/// The walk the chain's source presents is the entries placed in the order
/// the document knows their identities, then the forwarded one, whatever
/// type presents them: the frame pinned by `forge_chain_placed` for every
/// identity placed and one forwarded.
///
/// Turns red where `placed_source` of `rust_source.rs` provides a walk that
/// orders the places by their identities' values.
#[test]
fn the_source_by_identity_walks_the_places_in_the_order_the_document_knows_them() {
    let message = Message {
        header: 0x03,
        extensions: Extensions {
            three: Some(Ext { id: 0x03, value: 3 }),
            one: Some(Ext { id: 0x01, value: 1 }),
            two: Some(Ext { id: 0x02, value: 2 }),
            forwarded: Vec::new(),
        },
        trailer: 9,
    };
    let walked: Vec<u8> = CodecChainPlacedExtensionsSource::entries(&message.extensions)
        .map(|e| e.id)
        .collect();
    assert_eq!(walked, [0x03, 0x01, 0x02]);
    assert_eq!(
        written(|w| in_place::codec_chain_placed::CodecChainPlacedWire::encode_form(&message, w)),
        [0x83, 0x83, 3, 0x81, 1, 0x02, 2, 0x09]
    );
}
