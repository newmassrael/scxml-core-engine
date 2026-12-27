// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Where a read of a positional codec ends only at the end of its frame, and
//! what may follow it (docs/adr/0102, amendment of 2026-12-22).
//!
//! A tail, a list read until the frame ends and a chain that ends where the
//! frame does read every byte left: their decode tells where they end by the
//! end of the frame alone, so no other read may follow one in the value an
//! encode writes. The document holds its own fields to it (the parser refuses
//! a field or a variant after one). A codec it holds reads to the end in some
//! of its values only, so the encode holds each value to it: an element whose
//! value reads to the end where another read follows it in the value is
//! refused ([`crate::forge::codec_totality::RefusalKind::ReadToEndNotLast`]),
//! an entry of a list or a chain but its last, the last too where a read
//! follows the list, and a body whose length the frame does not state. The
//! decode of such octets reads another value, or none.

use crate::forge::codec_totality::child_alias;
use crate::forge::model::{
    BitSize, CodecEncoding, CodecField, CodecModel, CountRef, TlvTerminateStrategy,
};

/// What the analysis asks of the codecs a codec holds.
pub trait EndImports {
    /// Whether some value of the codec imported as `alias` reads to the end of
    /// its frame ([`may_read_to_end`]); `false` where the alias names no codec.
    fn codec_may_read_to_end(&mut self, alias: &str) -> bool;
}

/// Whether `field` reads every byte left in its frame by itself: a tail, a
/// list read until the frame ends, a chain that ends where the frame does.
pub fn reads_to_end_itself(field: &CodecField) -> bool {
    matches!(
        field.bit_size,
        BitSize::Tail
            | BitSize::Repeat {
                count_ref: CountRef::UntilEof
            }
            | BitSize::TlvChain {
                terminate_on: TlvTerminateStrategy::ExhaustOrDepth,
                ..
            }
    )
}

/// How the read of an element a value holds ends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EndRead {
    /// Where its own extent, or the frame's, says.
    Never,
    /// At the end of the frame, always ([`reads_to_end_itself`]).
    Itself,
    /// Where the body it holds, a value of the codec imported as the alias,
    /// reads to the end.
    Body(String),
    /// Where its last entry, a value of the codec imported as the alias, reads
    /// to the end; never where it holds no entry.
    LastEntry(String),
}

/// How the read of `field` ends where a value holds it. An embedded body
/// whose length the frame states (`sce:length-from`) is read within that
/// length, and ends there.
pub fn end_read<I: EndImports + ?Sized>(field: &CodecField, imports: &mut I) -> EndRead {
    if reads_to_end_itself(field) {
        return EndRead::Itself;
    }
    let Some(alias) = child_alias(field) else {
        return EndRead::Never;
    };
    if field.is_embed() && field.embed_length_from.is_some() {
        return EndRead::Never;
    }
    if !imports.codec_may_read_to_end(alias) {
        return EndRead::Never;
    }
    if field.is_embed() {
        EndRead::Body(alias.to_string())
    } else {
        EndRead::LastEntry(alias.to_string())
    }
}

/// Whether some value of `m` reads to the end of its frame: its last read
/// does. A variant's arm is read after every field, so the arm's body decides;
/// otherwise the last field there, a gated one where the value holds it.
/// A codec of another encoding than the positional one tells its own end.
pub fn may_read_to_end<I: EndImports + ?Sized>(m: &CodecModel, imports: &mut I) -> bool {
    if m.encoding != CodecEncoding::Positional {
        return false;
    }
    if let Some(variant) = &m.variant {
        return variant
            .arms
            .iter()
            .chain(variant.default_arm.iter())
            .any(|arm| imports.codec_may_read_to_end(&arm.body_alias));
    }
    for field in m.fields.iter().rev() {
        if end_read(field, imports) != EndRead::Never {
            return true;
        }
        if field.present_if.is_none() {
            return false;
        }
    }
    false
}

/// One step of the test that a value of a codec reads to the end, from its
/// last read back ([`last_reads`]).
#[derive(Debug, Clone)]
pub enum EndStep<'m> {
    /// The variant's arm, always there: the value reads to the end where the
    /// body of its arm does, an arm whose codec is one of `reading`, by
    /// import alias, the codecs some value of which does.
    Variant {
        /// The import aliases of the arms' codecs that may read to the end;
        /// the encode plan names an arm that holds the one arm of its body its
        /// tag names (docs/adr/0100 §1.2) by the codec of that arm
        /// (`crate::forge::encode_plan::EncodePlan::of`).
        reading: Vec<String>,
    },
    /// The field `field`, read as `read` says where the value holds it, a
    /// read that may end at the end of the frame.
    Field {
        /// The field.
        field: &'m CodecField,
        /// How its read ends; never [`EndRead::Never`].
        read: EndRead,
    },
}

/// The steps of the test that a value of `m` reads to the end, from its last
/// read back to the first one every value holds: each that may read to the
/// end, or none where no value of it does ([`may_read_to_end`]).
///
/// The value reads to the end where one of them is there and reads to the
/// end. The read after such a step is never there: a field that reads to the
/// end by itself is the codec's last (the parser holds the document to it),
/// and the encode refuses a value whose body or list reads to the end before
/// a read it holds ([`end_checks`]). So no step that reads to no end is
/// tested, and a value with none of the steps there reads to no end.
pub fn last_reads<'m, I: EndImports + ?Sized>(
    m: &'m CodecModel,
    imports: &mut I,
) -> Vec<EndStep<'m>> {
    if !may_read_to_end(m, imports) {
        return Vec::new();
    }
    if let Some(variant) = &m.variant {
        let mut reading: Vec<String> = Vec::new();
        for arm in variant.arms.iter().chain(variant.default_arm.iter()) {
            if !reading.contains(&arm.body_alias) && imports.codec_may_read_to_end(&arm.body_alias)
            {
                reading.push(arm.body_alias.clone());
            }
        }
        return vec![EndStep::Variant { reading }];
    }
    let mut steps = Vec::new();
    for field in m.fields.iter().rev() {
        let read = end_read(field, imports);
        if read != EndRead::Never {
            steps.push(EndStep::Field { field, read });
        }
        if field.present_if.is_none() {
            break;
        }
    }
    steps
}

/// Whether a read follows an element in a value.
#[derive(Debug, Clone)]
pub enum Followed<'m> {
    /// Nothing follows it: it is the codec's last read.
    Never,
    /// A read every value holds follows it: a field no gate leaves out, or the
    /// variant's arm.
    Always,
    /// The gated fields after it follow it where the value holds one.
    When(Vec<&'m CodecField>),
}

/// What follows the field at `place` among `m`'s fields.
pub fn followed(m: &CodecModel, place: usize) -> Followed<'_> {
    if m.variant.is_some() {
        return Followed::Always;
    }
    let after = &m.fields[place + 1..];
    if after.iter().any(|field| field.present_if.is_none()) {
        return Followed::Always;
    }
    if after.is_empty() {
        Followed::Never
    } else {
        Followed::When(after.iter().collect())
    }
}

/// An element of a codec whose value may read to the end where another read
/// follows it, which the encode holds to it before it writes a byte.
#[derive(Debug, Clone)]
pub struct EndCheck<'m> {
    /// The list, the chain or the embedded body.
    pub field: &'m CodecField,
    /// The import alias of the codec of its entries or of its body.
    pub codec: String,
    /// Whether it is a list or a chain, whose every entry but the last is
    /// followed by the next.
    pub entries: bool,
    /// What follows the element itself in the codec.
    pub followed: Followed<'m>,
}

/// Each element of `m` whose value the encode holds to reading to no end
/// where another read follows it, in declaration order.
pub fn end_checks<'m, I: EndImports + ?Sized>(
    m: &'m CodecModel,
    imports: &mut I,
) -> Vec<EndCheck<'m>> {
    if m.encoding != CodecEncoding::Positional {
        return Vec::new();
    }
    let mut checks = Vec::new();
    for (place, field) in m.fields.iter().enumerate() {
        let Some(alias) = child_alias(field) else {
            continue;
        };
        if field.is_embed() && field.embed_length_from.is_some() {
            continue;
        }
        if !imports.codec_may_read_to_end(alias) {
            continue;
        }
        let entries = field.is_repeat() || field.is_tlv_chain();
        let followed = followed(m, place);
        if !entries && matches!(followed, Followed::Never) {
            continue;
        }
        checks.push(EndCheck {
            field,
            codec: alias.to_string(),
            entries,
            followed,
        });
    }
    checks
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The codecs a test codec holds, by import alias, each of which reads to
    /// the end where `0` names it.
    struct Reading(&'static [&'static str]);

    impl EndImports for Reading {
        fn codec_may_read_to_end(&mut self, alias: &str) -> bool {
            self.0.contains(&alias)
        }
    }

    /// `steps` as words: `variant:` and the aliases of the arms that may
    /// read to the end, or the field's id and how its read ends.
    fn shown(steps: &[EndStep<'_>]) -> Vec<String> {
        steps
            .iter()
            .map(|step| match step {
                EndStep::Variant { reading } => format!("variant:{}", reading.join(",")),
                EndStep::Field { field, read } => format!("{}:{read:?}", field.id),
            })
            .collect()
    }

    /// `followed` as a word: `never`, `always`, or the ids of the fields.
    fn follows(followed: &Followed<'_>) -> String {
        match followed {
            Followed::Never => "never".to_string(),
            Followed::Always => "always".to_string(),
            Followed::When(after) => after
                .iter()
                .map(|field| field.id.as_str())
                .collect::<Vec<_>>()
                .join(","),
        }
    }

    /// A positional codec of `elements` that imports the codecs `entry` and
    /// `other`.
    fn codec(elements: &str) -> CodecModel {
        let xml = format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                       sce:kind="codec" sce:default-endian="big" name="t">
                 <sce:import src="entry.scxml" kind="codec" as="entry"/>
                 <sce:import src="other.scxml" kind="codec" as="other"/>
                 <datamodel>
{elements}
                 </datamodel></scxml>"#
        );
        let label = crate::document_source::DocumentLabel {
            identifier: "t",
            diagnostic_label: ".scxml-fixture",
        };
        match crate::forge::parser::parse_forge(&xml, label) {
            Ok(Some(crate::forge::model::ForgeDocument::Codec(m))) => m,
            Ok(_) => panic!("the fixture is not a codec document"),
            Err(located) => panic!("the fixture does not parse: {:?}", located.error),
        }
    }

    const HEADER: &str = r#"<sce:flags id="hdr" sce:type="uint8" sce:byte="0" sce:bit-size="8">
                   <sce:flag name="more" bit="0"/>
                 </sce:flags>"#;

    /// A tail, a list read until the frame ends and a chain that ends where
    /// the frame does read to the end by themselves; a counted list, a chain
    /// its entries end and a body do not.
    ///
    /// Turns red where `reads_to_end_itself` drops one of its three shapes.
    #[test]
    fn a_tail_an_until_eof_list_and_an_exhausting_chain_read_to_the_end() {
        let tail = codec(
            r#"<sce:field id="rest" sce:type="bytes" sce:byte="0" sce:bit-size="tail" sce:max-size="8"/>"#,
        );
        let list = codec(
            r#"<sce:repeat id="items" type="entry" sce:byte="0" until-eof="true" max-count="4"/>"#,
        );
        let chain = codec(r#"<sce:tlv-chain id="exts" type="entry" sce:byte="0" max-depth="4"/>"#);
        for m in [&tail, &list, &chain] {
            assert!(reads_to_end_itself(&m.fields[0]), "{}", m.fields[0].id);
        }
        let counted = codec(
            r#"<sce:field id="n" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
               <sce:repeat id="items" type="entry" sce:byte="1" count="n" max-count="4"/>"#,
        );
        let body = codec(r#"<sce:embed id="body" type="entry" sce:byte="0"/>"#);
        assert!(!reads_to_end_itself(&counted.fields[1]));
        assert!(!reads_to_end_itself(&body.fields[0]));
    }

    /// A codec reads to the end where its last read may: a body or a counted
    /// list's last entry of a codec that may, a gated last field where the
    /// value holds it, and the arm of its variant. A body whose length the
    /// frame states, and a field every value holds after one that may, end
    /// where they say.
    ///
    /// Turns red where `may_read_to_end` stops at a gated field, reads a
    /// stated body as unbounded, or reads a field before the last; or where
    /// `last_reads` keeps a step that reads to no end.
    #[test]
    fn a_codec_reads_to_the_end_where_its_last_read_may() {
        let body = codec(r#"<sce:embed id="body" type="entry" sce:byte="0"/>"#);
        assert!(may_read_to_end(&body, &mut Reading(&["entry"])));
        assert!(!may_read_to_end(&body, &mut Reading(&[])));

        let counted = codec(
            r#"<sce:field id="n" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
               <sce:repeat id="items" type="entry" sce:byte="1" count="n" max-count="4"/>"#,
        );
        assert!(may_read_to_end(&counted, &mut Reading(&["entry"])));

        let stated = codec(
            r#"<sce:field id="len" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
               <sce:embed id="body" type="entry" sce:byte="1" sce:length-from="len"/>"#,
        );
        assert!(!may_read_to_end(&stated, &mut Reading(&["entry"])));

        let then_fixed = codec(
            r#"<sce:embed id="body" type="entry" sce:byte="0"/>
               <sce:field id="trailer" sce:type="uint8" sce:byte="1" sce:bit-size="8"/>"#,
        );
        assert!(!may_read_to_end(&then_fixed, &mut Reading(&["entry"])));

        let then_gated = codec(&format!(
            r#"{HEADER}
               <sce:embed id="body" type="entry" sce:byte="1"/>
               <sce:field id="extra" sce:type="uint8" sce:byte="2" sce:bit-size="8" sce:present-if="hdr.more"/>"#
        ));
        assert!(may_read_to_end(&then_gated, &mut Reading(&["entry"])));
        assert_eq!(
            shown(&last_reads(&then_gated, &mut Reading(&["entry"]))),
            ["body:Body(\"entry\")"]
        );

        let variant = codec(
            r#"<sce:field id="kind" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
               <sce:variant tag="kind">
                 <sce:arm value="0x01" type="entry"/>
                 <sce:arm value="0x02" type="other" default="true"/>
                 <sce:default type="other"/>
               </sce:variant>"#,
        );
        assert!(may_read_to_end(&variant, &mut Reading(&["other"])));
        assert!(!may_read_to_end(&variant, &mut Reading(&[])));
        assert_eq!(
            shown(&last_reads(&variant, &mut Reading(&["other"]))),
            ["variant:other"]
        );
    }

    /// The encode holds every entry but the last of a list of a codec that
    /// may read to the end, and the list or the body itself where a read
    /// follows it: always where a field every value holds or a variant does,
    /// where the value holds one where only gated fields do. A body that is
    /// the last read, and one whose length the frame states, are held to
    /// nothing.
    ///
    /// Turns red where `end_checks` leaves out a list that is the last read,
    /// keeps a body that is, or misreads what follows.
    #[test]
    fn the_encode_holds_what_a_read_follows_and_every_entry_but_the_last() {
        let reading = &mut Reading(&["entry"]);
        let until_eof = codec(
            r#"<sce:repeat id="items" type="entry" sce:byte="0" until-eof="true" max-count="4"/>"#,
        );
        let checks = end_checks(&until_eof, reading);
        assert_eq!(checks.len(), 1);
        assert!(checks[0].entries);
        assert_eq!(follows(&checks[0].followed), "never");

        let counted = codec(
            r#"<sce:field id="n" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
               <sce:repeat id="items" type="entry" sce:byte="1" count="n" max-count="4"/>
               <sce:field id="trailer" sce:type="uint8" sce:byte="2" sce:bit-size="8"/>"#,
        );
        let checks = end_checks(&counted, reading);
        assert_eq!(checks.len(), 1);
        assert!(checks[0].entries);
        assert_eq!(follows(&checks[0].followed), "always");

        let last = codec(r#"<sce:embed id="body" type="entry" sce:byte="0"/>"#);
        assert!(end_checks(&last, reading).is_empty());

        let stated = codec(
            r#"<sce:field id="len" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
               <sce:embed id="body" type="entry" sce:byte="1" sce:length-from="len"/>
               <sce:field id="trailer" sce:type="uint8" sce:byte="2" sce:bit-size="8"/>"#,
        );
        assert!(end_checks(&stated, reading).is_empty());

        let then_gated = codec(&format!(
            r#"{HEADER}
               <sce:embed id="body" type="entry" sce:byte="1"/>
               <sce:field id="extra" sce:type="uint8" sce:byte="2" sce:bit-size="8" sce:present-if="hdr.more"/>"#
        ));
        let checks = end_checks(&then_gated, reading);
        assert_eq!(checks.len(), 1);
        assert!(!checks[0].entries);
        assert_eq!(follows(&checks[0].followed), "extra");

        let before_variant = codec(
            r#"<sce:field id="kind" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
               <sce:embed id="inner" type="entry" sce:byte="1"/>
               <sce:variant tag="kind">
                 <sce:arm value="0x01" type="other" default="true"/>
                 <sce:default type="other"/>
               </sce:variant>"#,
        );
        assert_eq!(
            follows(&end_checks(&before_variant, reading)[0].followed),
            "always"
        );
    }
}
