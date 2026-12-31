// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Where the admission of a chain reads an entry (docs/adr/0173, decision 5): the
//! bits that are an entry's identity, those its writer keeps in fields of their
//! own, and the masks its entry identifier is read by.

use crate::forge::codec_constraints::flag_bits;
use crate::forge::import_context::ImportContext;
use crate::forge::model::{
    BitSize, CodecField, CodecModel, CodecVariant, SceType, TlvAdmission, TlvEntryId, TlvKnown,
    TlvRepeat,
};

/// The arm of an entry codec's variant the bits of a chain's known identity
/// select (docs/adr/0199, amendment of 2026-12-10), the chain's admission
/// being `spans`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdentityArm {
    /// The variant does not dispatch on bits of the identifier carrier that
    /// are all bits of the identity, or the entry codec has none: the identity
    /// states no encoding.
    Unstated,
    /// The bits select this tag, which no arm reads and no default arm takes.
    Unread(u64),
    /// The arm the bits select, by its tag; `None` for the default arm, which
    /// takes a tag no arm reads.
    Selected(Option<u64>),
}

/// [`IdentityArm`] of the identity `identity`, whole, of a chain whose
/// admission is `spans`, its entry codec's variant `variant` and fields
/// `fields`: the arm the variant dispatches to where it dispatches on bits of
/// the identifier carrier that are all bits of the identity. The one reading
/// of an identity's encoding a body's codec is judged against
/// (`forge::generator::body_encoding_refusal`) and a kept identity's field is written by
/// (docs/adr/0180, amendment of 2026-12-18).
pub fn identity_arm(
    spans: &AdmissionSpans,
    variant: Option<&crate::forge::model::CodecVariant>,
    fields: &[CodecField],
    identity: u64,
) -> IdentityArm {
    let Some(variant) = variant else {
        return IdentityArm::Unstated;
    };
    if variant.peek_byte.is_some()
        || !variant.tag_except.is_empty()
        || variant.tag_field.as_deref() != Some(spans.carrier.as_str())
    {
        return IdentityArm::Unstated;
    }
    let Some(carrier) = fields.iter().find(|f| f.id == spans.carrier) else {
        return IdentityArm::Unstated;
    };
    let (bit, width) = match &variant.tag_flag {
        Some(name) => match carrier.flags.iter().find(|flag| &flag.name == name) {
            Some(flag) => (flag.bit, flag.width),
            None => return IdentityArm::Unstated,
        },
        None => (0, carrier.held_bits().unwrap_or(64)),
    };
    let tag_bits = crate::forge::codec_constraints::flag_bits(bit, width);
    let whole = spans.id_mask.checked_shl(spans.id_shift).unwrap_or(0);
    if tag_bits & !whole != 0 {
        return IdentityArm::Unstated;
    }
    let tag = (identity.checked_shl(spans.id_shift).unwrap_or(0) & tag_bits)
        .checked_shr(bit)
        .unwrap_or(0);
    if variant.arms.iter().any(|arm| arm.value == tag) {
        IdentityArm::Selected(Some(tag))
    } else if variant.default_arm.is_some() {
        IdentityArm::Selected(None)
    } else {
        IdentityArm::Unread(tag)
    }
}

/// An identity a chain writes from a field of its own (`tail="list|none"`,
/// docs/adr/0180, amendment of 2026-12-18): one it keeps in every build
/// (`keep`, no `feature`) that no `<sce:entry-flag-bind>` of the chain waits
/// for, so that no entry after it is handed an input by it.
#[derive(Debug, Clone)]
pub struct KeptInField<'m> {
    /// The identity as the document knows it.
    pub known: &'m TlvKnown,
    /// The identifier carrier of its entry with no flag set but the bits of
    /// the identity, whole: what the encode writes before the body, with the
    /// flag that ends the chain set where an entry follows it.
    pub header: u64,
    /// The arm of the entry codec's variant the identity's bits select.
    pub arm: IdentityArm,
}

/// The admission of the chain `chain` whose entry codec's fields are
/// `entry_fields` and whose variant is `entry_variant`, and the identities it
/// writes from fields of their own ([`KeptInField`]), in the order the
/// document states them: the one reading of them the Rust writer prints and the
/// totality of the encode judges (docs/adr/0180, amendment of 2026-12-18).
/// `None` where the chain writes none so, or its admission does not resolve.
pub fn kept_in_fields<'m>(
    chain: &'m CodecField,
    entry_fields: &[CodecField],
    entry_variant: Option<&CodecVariant>,
) -> Option<(AdmissionSpans, Vec<KeptInField<'m>>)> {
    let BitSize::TlvChain {
        admission: Some(admission),
        entry_id: Some(identifier),
        entry_binds,
        ..
    } = &chain.bit_size
    else {
        return None;
    };
    admission.tail?;
    let spans = resolve_chain_admission(identifier, admission, entry_fields).ok()?;
    // The value the chain's `entry-id` reads off a carrier holding `header`.
    let carrier_name = identifier.carrier.as_deref().unwrap_or(&identifier.name);
    let carrier = entry_fields.iter().find(|f| f.id == carrier_name)?;
    let width = carrier.held_bits().unwrap_or(64);
    let read = match &identifier.carrier {
        Some(_) => {
            let flag = carrier.flags.iter().find(|f| f.name == identifier.name)?;
            (
                flag.bit,
                crate::forge::codec_constraints::flag_bits(0, flag.width),
            )
        }
        None if identifier.except.is_empty() => {
            (0, crate::forge::codec_constraints::flag_bits(0, width))
        }
        None => (
            0,
            crate::forge::codec_constraints::resolve_excepted(carrier, width, &identifier.except)
                .ok()?
                .mask,
        ),
    };
    let entry_id = |header: u64| header.checked_shr(read.0).unwrap_or(0) & read.1;
    let kept = admission
        .known
        .iter()
        .filter(|known| known.keep.is_some() && known.feature.is_none())
        .map(|known| {
            let whole = spans.whole(known.id, known.mandatory);
            KeptInField {
                known,
                header: whole.checked_shl(spans.id_shift).unwrap_or(0),
                arm: identity_arm(&spans, entry_variant, entry_fields, whole),
            }
        })
        .filter(|kept| {
            entry_binds
                .iter()
                .all(|bind| bind.previous_entry_id != entry_id(kept.header))
        })
        .collect();
    Some((spans, kept))
}

/// Where a chain's admission reads an entry (docs/adr/0173 decision 5), once
/// the entry codec it reads is known: the carrier its `entry-id` reads, the
/// bits of it that are an entry's identity, whole, the bits `entry-id` reads
/// and the mandatory flag among them (docs/adr/0199, amendment of
/// 2026-12-10), and that flag's bit. The one reading the validator judges the
/// admission by and the Rust generator prints the chain's `ChainAdmit` from
/// ([`resolve_chain_admission`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdmissionSpans {
    /// The entry codec's field the identity and the mark are read from.
    pub carrier: String,
    /// The lowest bit of the identity, whole, in the carrier.
    pub id_shift: u32,
    /// The identity's bits once shifted down, whole: the bits `entry-id`
    /// reads and the mandatory flag.
    pub id_mask: u64,
    /// The bit the identities a `<sce:known id>` states are read down from:
    /// the lowest bit `entry-id` reads, of which the mandatory flag is no
    /// part ([`Self::whole`]).
    pub stated_shift: u32,
    /// The bit of the carrier that marks an entry mandatory.
    pub mandatory: u32,
    /// The identities the chain knows, ascending.
    pub known: Vec<KnownSpan>,
    /// The value of a range of the carrier the chain reserves, where it reserves
    /// one (docs/adr/0199, D2).
    pub reserved: Option<ReservedSpan>,
    /// Where an entry's body starts within the bytes it occupies: the bytes of
    /// the carrier, where the carrier is the entry codec's first field and of a
    /// whole number of bytes (docs/adr/0199, D4); `None` where it is not, which
    /// a body named of a known identity is refused for.
    pub body_at: Option<u32>,
    /// Whether the identity, whole, is the value `entry-id` reads, as a gate
    /// on the chain after it compares it (`has`): the mark is one of the bits
    /// `entry-id` reads and the lowest of them is the identity's lowest, so
    /// the bit of a known identity in what a scan answers it read is that
    /// gate's answer (docs/adr/0225, D2, amendment of 2026-12-17).
    pub gates_read_identity: bool,
}

impl AdmissionSpans {
    /// The whole identity of the `<sce:known>` that states the identity
    /// `stated`, read down from [`Self::stated_shift`] with the mandatory flag
    /// clear, and the mark `mandatory` (docs/adr/0199, amendment of
    /// 2026-12-10): the bits of the carrier an entry of it holds, read down
    /// from [`Self::id_shift`], the value the runtime's `ChainAdmit::identity`
    /// reads off such an entry.
    pub fn whole(&self, stated: u64, mandatory: bool) -> u64 {
        let mark = if mandatory {
            1u64.checked_shl(self.mandatory).unwrap_or(0)
        } else {
            0
        };
        (stated.checked_shl(self.stated_shift).unwrap_or(0) | mark)
            .checked_shr(self.id_shift)
            .unwrap_or(0)
    }
}

/// One identity a chain's admission knows ([`AdmissionSpans::known`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownSpan {
    /// The identity, whole ([`AdmissionSpans::whole`]).
    pub id: u64,
    /// Whether a second entry of it refuses the frame.
    pub refuse: bool,
    /// The build feature it is known under (docs/adr/0199, D3), `None` where
    /// it is known in every build.
    pub feature: Option<String>,
    /// The import alias of the codec its body is read by (docs/adr/0199, D4).
    pub body: Option<String>,
}

/// The value a chain reserves of a range of its entries' carrier
/// ([`AdmissionSpans::reserved`], docs/adr/0199, D2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReservedSpan {
    /// The lowest bit of the range in the carrier.
    pub bit: u32,
    /// The range's width in bits.
    pub width: u32,
    /// The reserved value, read shifted down from `bit`.
    pub value: u64,
    /// Whether the chain's own rule refuses an entry of it
    /// ([`crate::forge::model::TlvReserved::refuse`]).
    pub refuse: bool,
}

/// Why a chain's admission reads no entry of its entry codec.
pub enum AdmissionRefusal {
    /// `mandatory-flag` names no one-bit flag of `carrier`, the carrier the
    /// chain's `entry-id` reads, whose one-bit flags are `candidates`.
    MandatoryFlag {
        carrier: String,
        candidates: Vec<String>,
    },
    /// The identity `id` (as written, on the row `line`) is one no entry
    /// has, for the reason `why`; `mask` is the bits an identity may set.
    KnownId {
        id: String,
        why: String,
        mask: u64,
        line: Option<u32>,
    },
    /// The attribute `attr`, written `value` on the row `line`, breaks
    /// `rule` (docs/adr/0199, D2 and D4): an attribute of the `<sce:known>`
    /// of the identity `known` (as written), or of the chain where `None`.
    Attribute {
        known: Option<String>,
        attr: &'static str,
        value: String,
        rule: String,
        line: Option<u32>,
    },
}

/// The [`AdmissionSpans`] of the chain whose identifier is `identifier` and
/// whose admission is `admission`, its entry codec's fields being
/// `entry_fields`, or why it reads no entry of them.
///
/// The identity is whole (docs/adr/0199, amendment of 2026-12-10): the bits of
/// the identifier `entry-id` names, a multi-bit flag of a flags carrier
/// (`<carrier>.<flag>`) or a whole field with the flags `entry-id-except`
/// leaves out cleared, and the mark, a one-bit flag of that same carrier,
/// read down from the lowest of them. A `<sce:known>` states the identity
/// `entry-id` reads with the mark clear, read down from its own lowest bit,
/// and the mark apart (`mandatory`), as an extension's declaration states its
/// number and whether it is mandatory; the identity it knows is the two
/// together ([`AdmissionSpans::whole`]). Read after `entry-id` is resolved
/// (`validate_cross_codec_chain_entry_id`), which refuses an identifier its
/// entry codec does not hold; one that does not resolve reads no bits here.
pub fn resolve_chain_admission(
    identifier: &TlvEntryId,
    admission: &TlvAdmission,
    entry_fields: &[CodecField],
) -> Result<AdmissionSpans, AdmissionRefusal> {
    let carrier_name = identifier.carrier.as_deref().unwrap_or(&identifier.name);
    let Some(carrier) = entry_fields.iter().find(|f| f.id == carrier_name) else {
        return Err(AdmissionRefusal::MandatoryFlag {
            carrier: carrier_name.to_string(),
            candidates: Vec::new(),
        });
    };
    let Some(mandatory) = carrier
        .flags
        .iter()
        .filter(|flag| flag.width == 1 && admission.mandatory_carrier == carrier.id)
        .find(|flag| flag.name == admission.mandatory_flag)
    else {
        return Err(AdmissionRefusal::MandatoryFlag {
            carrier: carrier.id.clone(),
            candidates: carrier
                .flags
                .iter()
                .filter(|flag| flag.width == 1)
                .map(|flag| format!("{}.{}", carrier.id, flag.name))
                .collect(),
        });
    };
    let width = carrier.held_bits().unwrap_or(64);
    let whole = crate::forge::codec_constraints::flag_bits(0, width);
    // The identity's bits in the carrier, and the bit they are read down from.
    let (shift, in_carrier) = match &identifier.carrier {
        Some(_) => carrier
            .flags
            .iter()
            .find(|flag| flag.name == identifier.name)
            .map_or((0, 0), |flag| {
                (
                    flag.bit,
                    crate::forge::codec_constraints::flag_bits(flag.bit, flag.width),
                )
            }),
        None if identifier.except.is_empty() => (0, whole),
        None => {
            crate::forge::codec_constraints::resolve_excepted(carrier, width, &identifier.except)
                .map_or((0, 0), |excepted| (0, excepted.mask))
        }
    };
    let mark = crate::forge::codec_constraints::flag_bits(mandatory.bit, 1);
    // The bits a `<sce:known id>` states, read down from `shift`: those
    // `entry-id` reads, the mark apart.
    let id_mask = (in_carrier & !mark).checked_shr(shift).unwrap_or(0);
    let mark_in_id = if in_carrier & mark != 0 {
        mark.checked_shr(shift).unwrap_or(0)
    } else {
        0
    };
    // The identity, whole: those bits and the mark, read down from the lowest.
    let whole_in_carrier = in_carrier | mark;
    let whole_shift = whole_in_carrier.trailing_zeros().min(63);
    let whole_mask = whole_in_carrier.checked_shr(whole_shift).unwrap_or(0);
    let reserved = admission
        .reserved
        .as_ref()
        .map(|reserved| chain_reserved_span(reserved, carrier, width, admission.line))
        .transpose()?;
    // The reserved value where it lies, and whether every bit of it is a bit
    // of the identity, so that a known identity can hold it: the runtime's
    // `ChainAdmit::ruled` refuses the same of the rules it is handed.
    let reserved_in_carrier = reserved.map(|span| {
        (
            crate::forge::codec_constraints::flag_bits(span.bit, span.width),
            span.value.checked_shl(span.bit).unwrap_or(0),
        )
    });
    // The body of an entry is the bytes after its carrier, where the carrier
    // is the entry's first field and of a whole number of bytes.
    let body_at = (entry_fields
        .first()
        .is_some_and(|first| first.id == carrier.id)
        && carrier.byte_offset == 0
        && carrier.bit_offset.unwrap_or(0) == 0
        && width % 8 == 0)
        .then_some(width / 8);
    let mut spans = AdmissionSpans {
        carrier: carrier.id.clone(),
        id_shift: whole_shift,
        id_mask: whole_mask,
        stated_shift: shift,
        mandatory: mandatory.bit,
        known: Vec::new(),
        reserved,
        body_at,
        gates_read_identity: in_carrier & mark != 0 && whole_shift == shift,
    };
    for entry in &admission.known {
        let identity = spans.whole(entry.id, entry.mandatory);
        let identity_in_carrier = identity.checked_shl(whole_shift).unwrap_or(0);
        let why = if entry.id & mark_in_id != 0 {
            Some(format!(
                "sets the mandatory flag '{}.{}'",
                carrier.id, mandatory.name
            ))
        } else if entry.id & !id_mask != 0 {
            Some("sets a bit outside the identity the chain's entry-id reads".to_string())
        } else {
            // The whole identity holds the reserved value where every bit of
            // the range is one of its bits, the mark among them.
            match (reserved_in_carrier, &admission.reserved) {
                (Some((range, bits)), Some(stated))
                    if range & !whole_in_carrier == 0 && identity_in_carrier & range == bits =>
                {
                    Some(format!(
                        "holds the value {} the chain reserves of '{}.{}'",
                        crate::source_literal::as_written(&stated.value_text, stated.value),
                        stated.carrier,
                        stated.flag
                    ))
                }
                _ => None,
            }
        };
        let id = || crate::source_literal::as_written(&entry.id_text, format!("{:#x}", entry.id));
        if let Some(why) = why {
            return Err(AdmissionRefusal::KnownId {
                id: id(),
                why,
                mask: id_mask,
                line: entry.line,
            });
        }
        if let (Some(body), None) = (&entry.body, body_at) {
            return Err(AdmissionRefusal::Attribute {
                known: Some(id()),
                attr: "body",
                value: body.clone(),
                rule: format!(
                    "a body is the bytes of an entry after its identifier carrier, which is \
                     then the entry codec's first field, at byte 0, of a whole number of \
                     bytes; '{}' is not",
                    carrier.id
                ),
                line: entry.line,
            });
        }
        spans.known.push(KnownSpan {
            id: identity,
            refuse: entry.repeat == TlvRepeat::Refuse,
            feature: entry.feature.clone(),
            body: entry.body.clone(),
        });
    }
    spans.known.sort_unstable_by_key(|known| known.id);
    Ok(spans)
}

/// The [`ReservedSpan`] of the value `reserved` a chain whose entries'
/// identifier carrier is `carrier`, `width` bits wide, reserves
/// (docs/adr/0199, D2), or why it holds none: `reserved-flag` names no flag of
/// that carrier, or `reserved-value` does not fit the flag. `line` is the row
/// of the chain that states it.
fn chain_reserved_span(
    reserved: &crate::forge::model::TlvReserved,
    carrier: &CodecField,
    width: u32,
    line: Option<u32>,
) -> Result<ReservedSpan, AdmissionRefusal> {
    let flag = carrier
        .flags
        .iter()
        .filter(|_| reserved.carrier == carrier.id)
        .find(|flag| flag.name == reserved.flag && flag.bit.saturating_add(flag.width) <= width);
    let Some(flag) = flag else {
        let flags: Vec<String> = carrier
            .flags
            .iter()
            .map(|flag| format!("{}.{}", carrier.id, flag.name))
            .collect();
        return Err(AdmissionRefusal::Attribute {
            known: None,
            attr: "reserved-flag",
            value: format!("{}.{}", reserved.carrier, reserved.flag),
            rule: format!(
                "a reserved value is held in a flag of the carrier '{}' the chain's entry-id \
                 reads, whose flags are {}",
                carrier.id,
                crate::forge::error::joined_or_none(&flags)
            ),
            line,
        });
    };
    if flag.width < 64 && reserved.value >> flag.width != 0 {
        return Err(AdmissionRefusal::Attribute {
            known: None,
            attr: "reserved-value",
            value: crate::source_literal::as_written(&reserved.value_text, reserved.value),
            rule: format!(
                "the flag '{}.{}' holds {} bits (0..={})",
                carrier.id,
                flag.name,
                flag.width,
                flag_bits(0, flag.width)
            ),
            line,
        });
    }
    Ok(ReservedSpan {
        bit: flag.bit,
        width: flag.width,
        value: reserved.value,
        refuse: reserved.refuse,
    })
}

/// Why `<sce:tlv-chain entry-id="…" entry-id-except="…">` was refused, and
/// which of the two attributes the author has to change.
pub enum EntryIdentifierRefusal {
    /// The refusal is about `entry-id`: what it names, or how wide it is.
    Identifier(String),
    /// The refusal is about `entry-id-except`: the flags it leaves out.
    Except(String),
}

/// An entry's identifier once the entry codec it is read from is known — the
/// single reading the validator checks the chain's predicates against and the
/// code generator lowers them from, so the two cannot disagree on which bits
/// of an entry make up its kind.
pub struct ResolvedEntryIdentifier {
    /// Width in bits of the flag or field the identifier is read from.
    pub bits: u32,
    /// The type an entry presents what the identifier is read from in: the
    /// field's own, or for a flag the narrowest unsigned integer that holds it,
    /// which is what its getter answers.
    pub presented: SceType,
    /// The bits of that value which are the identifier, when flags are left
    /// out of it (`entry-id-except`); `None` when all of them are.
    pub mask: Option<u64>,
    /// The flags left out, in the order the author listed them.
    left_out: Vec<crate::forge::codec_constraints::ExceptedFlag>,
    /// The field the flags are left out of; empty when none are.
    pub field: String,
}

impl ResolvedEntryIdentifier {
    /// Why no entry can have `value` as its identifier, or `None` when one
    /// can. A value no entry can have makes what looks for it — `who`, "a
    /// predicate" or an entry-flag-bind — never find it: the predicate is false
    /// for every message and the field it gates unreachable, the bind's input
    /// is 0 for every entry.
    pub fn why_no_entry_has(
        &self,
        value: u64,
        who: &str,
        chain: &str,
        spelled: &str,
    ) -> Option<String> {
        let bits = self.bits;
        if bits < 64 && value >> bits != 0 {
            return Some(format!(
                "{who} looks for the identifier {value} in the chain '{chain}', but \
                 '{spelled}' holds {bits} bits (0..={}), so no entry can have it",
                (1u64 << bits) - 1
            ));
        }
        let mask = self.mask?;
        if value & !mask == 0 {
            return None;
        }
        let set: Vec<String> = self
            .left_out
            .iter()
            .filter(|flag| {
                value & crate::forge::codec_constraints::flag_bits(flag.bit, flag.width) != 0
            })
            .map(|flag| format!("{}.{} (bit {})", self.field, flag.name, flag.bit))
            .collect();
        Some(format!(
            "{who} looks for the identifier {value} in the chain '{chain}', but \
             '{spelled}' leaves out {} and {value} has {} set, so no entry can have it; \
             the identifier without those bits is {}",
            self.left_out
                .iter()
                .map(|flag| format!("{}.{}", self.field, flag.name))
                .collect::<Vec<_>>()
                .join(", "),
            set.join(", "),
            value & mask
        ))
    }
}

/// Resolve what `identifier` names against the entry codec, refusing what no
/// entry can be told apart by: a name the codec does not declare, a one-bit
/// flag, a field that is not an unsigned integer or not always on the wire,
/// and flags left out of a field that is not made of flags or that leave
/// nothing behind.
pub fn resolve_chain_entry_identifier(
    identifier: &TlvEntryId,
    entry_codec: &ImportContext,
) -> Result<ResolvedEntryIdentifier, EntryIdentifierRefusal> {
    use crate::forge::chain_admission::EntryIdentifierRefusal::{Except, Identifier};

    let entry_name = &entry_codec.document_name;
    match &identifier.carrier {
        Some(carrier) => {
            let Some(carrier_field) = entry_codec.codec_fields.iter().find(|f| &f.id == carrier)
            else {
                let candidates: Vec<&str> = entry_codec
                    .codec_fields
                    .iter()
                    .filter(|f| f.is_flags_carrier())
                    .map(|f| f.id.as_str())
                    .collect();
                return Err(Identifier(format!(
                    "the entry codec '{entry_name}' declares no flags carrier \
                     '{carrier}' (flags carriers: {})",
                    candidates.join(", ")
                )));
            };
            let Some(flag) = carrier_field
                .flags
                .iter()
                .find(|f| f.name == identifier.name)
            else {
                let candidates: Vec<String> = carrier_field
                    .flags
                    .iter()
                    .map(|f| format!("{carrier}.{}", f.name))
                    .collect();
                return Err(Identifier(format!(
                    "the carrier '{carrier}' of the entry codec '{entry_name}' declares \
                     no flag '{}' (flags: {})",
                    identifier.name,
                    candidates.join(", ")
                )));
            };
            if flag.width <= 1 {
                return Err(Identifier(format!(
                    "'{carrier}.{}' is a one-bit flag, which tells two kinds of entry \
                     apart at most; an identifier is a multi-bit flag or an integer \
                     field of '{entry_name}'",
                    identifier.name
                )));
            }
            if !identifier.except.is_empty() {
                return Err(Except(format!(
                    "'{carrier}.{}' is a single flag, which has no other flags to leave out",
                    identifier.name
                )));
            }
            Ok(ResolvedEntryIdentifier {
                bits: flag.width,
                presented: crate::forge::record_view::bits_type(flag.width),
                mask: None,
                left_out: Vec::new(),
                field: String::new(),
            })
        }
        None => {
            let Some(entry_field) = entry_codec
                .codec_fields
                .iter()
                .find(|f| f.id == identifier.name)
            else {
                let candidates: Vec<&str> = entry_codec
                    .codec_fields
                    .iter()
                    .filter(|f| f.sce_type.int_bit_width().is_some())
                    .map(|f| f.id.as_str())
                    .collect();
                return Err(Identifier(format!(
                    "the entry codec '{entry_name}' declares no field '{}' \
                     (integer fields: {})",
                    identifier.name,
                    candidates.join(", ")
                )));
            };
            let Some(width) = entry_field.held_bits() else {
                return Err(Identifier(format!(
                    "the field '{}' of the entry codec '{entry_name}' is not an \
                     unsigned integer, so it cannot identify a kind of entry",
                    identifier.name
                )));
            };
            if entry_field.present_if.is_some() {
                return Err(Identifier(format!(
                    "the field '{}' of the entry codec '{entry_name}' is gated by \
                     sce:present-if, so an entry may carry no identifier at all",
                    identifier.name
                )));
            }
            if identifier.except.is_empty() {
                return Ok(ResolvedEntryIdentifier {
                    bits: width,
                    presented: entry_field.sce_type.clone(),
                    mask: None,
                    left_out: Vec::new(),
                    field: String::new(),
                });
            }
            if !entry_field.is_flags_carrier() {
                return Err(Except(format!(
                    "the field '{}' of the entry codec '{entry_name}' is not a flags \
                     carrier, so it has no flags to leave out",
                    identifier.name
                )));
            }
            // The one resolution of a list of flags left out of a carrier,
            // which a variant's `tag-except` reads as well (docs/adr/0100 §1.1).
            use crate::forge::codec_constraints::{resolve_excepted, ExceptRefusal};
            let excepted = match resolve_excepted(entry_field, width, &identifier.except) {
                Ok(excepted) => excepted,
                Err(ExceptRefusal::UnknownFlag { flag, declared }) => {
                    return Err(Except(format!(
                        "the field '{}' of the entry codec '{entry_name}' declares no flag \
                         '{flag}' (flags: {})",
                        identifier.name,
                        declared.join(", ")
                    )));
                }
                Err(ExceptRefusal::NothingLeft { width }) => {
                    return Err(Except(format!(
                        "the flags it lists cover every bit of '{}' ({width} bits), which \
                         leaves nothing to tell one kind of entry from another",
                        identifier.name
                    )));
                }
            };
            Ok(ResolvedEntryIdentifier {
                bits: width,
                presented: entry_field.sce_type.clone(),
                mask: Some(excepted.mask),
                left_out: excepted.flags,
                field: identifier.name.clone(),
            })
        }
    }
}

/// How a codec reads its chains' entries' identifiers (see
/// [`chain_identifier_masks`]): for the chains that leave flags out of it, the
/// bits of an entry's value that are the identifier; the chains whose entry
/// codec the C++ or the Go backend prints from its plan, whose elements are
/// read through accessors (docs/adr/0081 step 4); the name of each chain's
/// entry codec, which spells the symbols the entry codec declares (a C11
/// getter of one of its flags) whatever alias the import gives it; and the type
/// an entry presents its identifier in, which a backend that converts between
/// types reads it by.
#[derive(Debug, Default, Clone)]
pub struct ChainIdentifierMasks {
    pub masks: std::collections::BTreeMap<String, u64>,
    pub presented: std::collections::BTreeMap<String, SceType>,
    accessors: std::collections::BTreeSet<String>,
    pub entries: std::collections::BTreeMap<String, String>,
}

impl ChainIdentifierMasks {
    /// The name of the codec the entries of `chain` are of: the name of the
    /// document its import reads, not the alias the import gives it. `None`
    /// for a chain whose entry codec is not imported, which the chain's own
    /// body type refuses before any of its entries is read.
    pub fn entry_codec(&self, chain: &str) -> Option<&str> {
        self.entries.get(chain).map(String::as_str)
    }

    /// The bits of an entry's value that are the identifier, for a chain
    /// that leaves flags out of it.
    pub fn get(&self, chain: &str) -> Option<&u64> {
        self.masks.get(chain)
    }

    /// The type an entry of `chain` presents its identifier in, the field's or
    /// the flag's that `entry-id` names. `None` for a chain that identifies no
    /// entry, and for one whose entry codec did not parse, whose own error is
    /// the one to read.
    pub fn presented(&self, chain: &str) -> Option<&SceType> {
        self.presented.get(chain)
    }

    /// Whether the entries of `chain` present their elements through
    /// accessors, a C++ or a Go codec printed from its plan.
    pub fn reads_accessor(&self, chain: &str) -> bool {
        self.accessors.contains(chain)
    }
}

/// For each chain of `parent` that leaves flags out of its entries'
/// identifier, the bits of an entry's value that are the identifier. A chain
/// that reads its identifier whole has no entry: nothing is masked. And each
/// chain whose entry codec is read through accessors.
///
/// Read after `validate_cross_codec_chain_entry_id`, which has refused every
/// chain this cannot resolve, so a chain that leaves flags out and is missing
/// here is a defect in the generator and not in the document.
pub fn chain_identifier_masks(
    parent: &CodecModel,
    imports: &[ImportContext],
) -> ChainIdentifierMasks {
    let mut masks = ChainIdentifierMasks::default();
    for chain in parent.fields.iter().filter(|f| f.is_tlv_chain()) {
        let entry_codec = chain
            .tlv_chain_body_alias
            .as_deref()
            .and_then(|alias| imports.iter().find(|i| i.alias == alias));
        if let Some(entry) = entry_codec {
            masks
                .entries
                .insert(chain.id.clone(), entry.document_name.clone());
            if entry.printed.is_some() {
                masks.accessors.insert(chain.id.clone());
            }
        }
        let BitSize::TlvChain {
            entry_id: Some(identifier),
            ..
        } = &chain.bit_size
        else {
            continue;
        };
        let resolved = match entry_codec
            .map(|entry| resolve_chain_entry_identifier(identifier, entry))
        {
            Some(Ok(resolved)) => resolved,
            // An entry codec that did not parse: nothing of it is read, and its
            // own error is the one to read.
            _ if identifier.except.is_empty() => continue,
            Some(Err(_)) => {
                panic!("validate_cross_codec_chain_entry_id has accepted this identifier")
            }
            None => {
                panic!("a chain that leaves flags out of its identifier imports its entry codec")
            }
        };
        masks.presented.insert(chain.id.clone(), resolved.presented);
        if let Some(mask) = resolved.mask {
            masks.masks.insert(chain.id.clone(), mask);
        }
    }
    masks
}
