// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a codec's declarations constrain, as sets (docs/adr/0100 §7).
//!
//! This module is the one place that turns the declarations a decode is judged
//! by into sets and masks, beside [`crate::forge::bit_layout`], and is read as
//! it is: the parser and the validators refuse by it, and the roles, the
//! totality, the encode plan and every printer read it. A reader that computes
//! one of these masks from the model again is a defect.
//!
//! It states, so far:
//!
//! - the flags a list such as `entry-id-except` leaves out of a carrier's
//!   value, and the bits that remain ([`resolve_excepted`]);
//! - the tag partition of a variant on a whole own field: the discriminant's
//!   mask and domain, the named arms, the tags the default arm is admitted
//!   with, and the bits a dispatched use inside the tag takes
//!   ([`TagPartition`]);
//! - every use of an imported codec as a body, an embed, an arm or the default
//!   arm, with the flag a `<sce:variant-dispatch>` on its import names there
//!   ([`body_uses`]), and how an arm's use comes by those bits
//!   ([`DispatchBits`]);
//! - each element the document fixes, a whole field or a flag of a carrier,
//!   with the one value every frame holds in it ([`fixed_values`]), and the
//!   bits of a carrier its fixed flags hold together ([`fixed_flag_bits`]);
//! - each field whose values the document narrows, an integer to a range or a
//!   byte string to one that holds a byte that is not zero
//!   ([`value_constraints`]).

use crate::forge::model::{CodecField, CodecModel, FlagDef, ValueRange, VariantArm};

/// The bits `width` wide that start at `bit`, as a mask over the carrier's
/// integer value: the numbering the flag getters and setters use.
pub fn flag_bits(bit: u32, width: u32) -> u64 {
    let ones = if width >= 64 {
        u64::MAX
    } else {
        (1u64 << width) - 1
    };
    ones.checked_shl(bit).unwrap_or(0)
}

/// Why a whitespace-separated list of `<field>.<flag>` was refused before any
/// flag was resolved ([`read_except_list`]). The caller words each, as it
/// knows which attribute names the field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExceptListRefusal {
    /// A token is not `<identifier>.<identifier>`.
    Malformed,
    /// A token names a flag of another field than the one the list narrows.
    OtherField {
        /// The token as written.
        token: String,
    },
    /// A token is listed twice.
    Repeated {
        /// The token as written.
        token: String,
    },
    /// The list names no flag.
    Empty,
}

/// The flag names of `raw`, a whitespace-separated list of `<field>.<flag>`
/// each naming a flag of `field`, in the order written: the grammar of
/// `entry-id-except` on a chain and of `tag-except` on a variant
/// (SCE_FORGE.md §4.6.2), read by this one function.
pub fn read_except_list(raw: &str, field: &str) -> Result<Vec<String>, ExceptListRefusal> {
    let is_ident = crate::scxml_identifier::is_code_identifier;
    let mut except: Vec<String> = Vec::new();
    for token in raw.split_whitespace() {
        let spelled_flag = token
            .split_once('.')
            .filter(|(carrier, flag)| is_ident(carrier) && is_ident(flag));
        let Some((carrier, flag)) = spelled_flag else {
            return Err(ExceptListRefusal::Malformed);
        };
        if carrier != field {
            return Err(ExceptListRefusal::OtherField {
                token: token.to_string(),
            });
        }
        if except.iter().any(|seen| seen == flag) {
            return Err(ExceptListRefusal::Repeated {
                token: token.to_string(),
            });
        }
        except.push(flag.to_string());
    }
    if except.is_empty() {
        return Err(ExceptListRefusal::Empty);
    }
    Ok(except)
}

/// One flag left out of a carrier's value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExceptedFlag {
    /// The flag's name in the carrier.
    pub name: String,
    /// Its first bit.
    pub bit: u32,
    /// How many bits it has.
    pub width: u32,
}

/// The flags a list leaves out of a carrier's value, and the bits of the value
/// that remain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Excepted {
    /// The flags left out, in the order the author listed them.
    pub flags: Vec<ExceptedFlag>,
    /// The bits of the carrier's value no listed flag occupies: never zero.
    pub mask: u64,
}

impl Excepted {
    /// The bits the listed flags occupy, their union.
    pub fn bits(&self) -> u64 {
        self.flags
            .iter()
            .fold(0, |taken, flag| taken | flag_bits(flag.bit, flag.width))
    }
}

/// Why the flags a list names could not be left out of a carrier
/// ([`resolve_excepted`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExceptRefusal {
    /// The carrier declares no flag of that name.
    UnknownFlag {
        /// The name listed.
        flag: String,
        /// The carrier's flags, each spelled `<field>.<flag>`.
        declared: Vec<String>,
    },
    /// The listed flags cover every bit of the carrier's `width` bits.
    NothingLeft {
        /// The carrier's width in bits.
        width: u32,
    },
}

/// Resolve `names`, flags of the flags carrier `carrier` of `width` bits,
/// to the bits they occupy and the bits that remain: the one resolution of
/// `entry-id-except` and of `tag-except` (docs/adr/0100 §1.1), so that a
/// chain's identifier and a variant's tag cannot read one list two ways.
pub fn resolve_excepted(
    carrier: &CodecField,
    width: u32,
    names: &[String],
) -> Result<Excepted, ExceptRefusal> {
    let mut flags: Vec<ExceptedFlag> = Vec::new();
    let mut taken = 0u64;
    for name in names {
        let Some(flag) = carrier.flags.iter().find(|f| &f.name == name) else {
            return Err(ExceptRefusal::UnknownFlag {
                flag: name.clone(),
                declared: carrier
                    .flags
                    .iter()
                    .map(|f| format!("{}.{}", carrier.id, f.name))
                    .collect(),
            });
        };
        taken |= flag_bits(flag.bit, flag.width);
        flags.push(ExceptedFlag {
            name: flag.name.clone(),
            bit: flag.bit,
            width: flag.width,
        });
    }
    let mask = flag_bits(0, width) & !taken;
    if mask == 0 {
        return Err(ExceptRefusal::NothingLeft { width });
    }
    Ok(Excepted { flags, mask })
}

/// The tag of a variant on a whole own field (`<sce:variant tag="header">`),
/// with the flags `tag-except` names cleared (docs/adr/0100 §1.1), and how the
/// arms partition it: the discriminant is `header & mask`, its domain the
/// values of the carrier's width with no excepted bit set, the named arms one
/// tag each, and the default arm every tag of the domain no arm names.
///
/// A variant on a flag of a carrier, on a peek byte, or on its caller's tag has
/// no partition here: its tag is not a carrier of its own codec read whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagPartition {
    /// The carrier field the tag is read from.
    pub field: String,
    /// The carrier's width in bits.
    pub width: u32,
    /// The flags `tag-except` leaves out, in the order listed; empty for a
    /// variant that dispatches on its whole field.
    pub excepted: Vec<ExceptedFlag>,
    /// The bits of the carrier that are the discriminant.
    pub mask: u64,
    /// The tag each named arm is chosen by, in declaration order.
    pub named: Vec<u64>,
    /// Whether the variant has a `<sce:default>` arm.
    pub catch_all: bool,
}

impl TagPartition {
    /// The partition of `model`'s variant, where it dispatches on a whole own
    /// field; `None` for a codec with no such variant, or whose `tag-except`
    /// does not resolve (the parser refuses that document first).
    pub fn of(model: &CodecModel) -> Option<Self> {
        let variant = model.variant.as_ref()?;
        if variant.tag_flag.is_some() || variant.peek_byte.is_some() {
            return None;
        }
        let field_id = variant.tag_field.as_ref()?;
        let carrier = model.fields.iter().find(|f| &f.id == field_id)?;
        Self::resolve(
            carrier,
            &variant.tag_except,
            &variant.arms,
            variant.default_arm.is_some(),
        )
        .ok()
    }

    /// The partition of a variant whose tag is the whole field `carrier`,
    /// less the flags `tag_except` names, with the arms `arms` and, where
    /// `catch_all`, a default arm: the excepted flags resolved by
    /// [`resolve_excepted`], as `entry-id-except` resolves them.
    pub fn resolve(
        carrier: &CodecField,
        tag_except: &[String],
        arms: &[VariantArm],
        catch_all: bool,
    ) -> Result<Self, ExceptRefusal> {
        let width = carrier.sce_type.int_bit_width().unwrap_or(64);
        let (excepted, mask) = if tag_except.is_empty() {
            (Vec::new(), flag_bits(0, width))
        } else {
            let resolved = resolve_excepted(carrier, width, tag_except)?;
            (resolved.flags, resolved.mask)
        };
        Ok(Self {
            field: carrier.id.clone(),
            width,
            excepted,
            mask,
            named: arms.iter().map(|arm| arm.value).collect(),
            catch_all,
        })
    }

    /// Whether the tag leaves flags out (`tag-except`).
    pub fn is_masked(&self) -> bool {
        !self.excepted.is_empty()
    }

    /// The bits of the excepted flags, which no tag of the domain has set.
    pub fn excepted_bits(&self) -> u64 {
        flag_bits(0, self.width) & !self.mask
    }

    /// The excepted flags `value` sets, as `<field>.<flag>`.
    pub fn excepted_in(&self, value: u64) -> Vec<String> {
        self.excepted
            .iter()
            .filter(|flag| value & flag_bits(flag.bit, flag.width) != 0)
            .map(|flag| format!("{}.{}", self.field, flag.name))
            .collect()
    }

    /// How many bits the discriminant has: the carrier's width less the
    /// excepted ones.
    pub fn domain_bits(&self) -> u32 {
        self.mask.count_ones()
    }

    /// How many tags the domain holds, `2^(w - |E|)`; `None` past what a
    /// `u64` counts.
    pub fn domain_size(&self) -> Option<u64> {
        1u64.checked_shl(self.domain_bits())
    }

    /// Whether `tag` is a tag of the domain: no bit outside the discriminant.
    pub fn in_domain(&self, tag: u64) -> bool {
        tag & !self.mask == 0
    }

    /// Whether the default arm is admitted with `tag`: a tag of the domain no
    /// arm names, where the variant has a default arm.
    pub fn default_admits(&self, tag: u64) -> bool {
        self.catch_all && self.in_domain(tag) && !self.named.contains(&tag)
    }

    /// Whether the flag `flag` of the carrier lies inside the tag: every bit
    /// of it is a bit of the discriminant. Such a flag is covered: its bits
    /// are the arm's, and no value presents them.
    pub fn covers(&self, flag: &FlagDef) -> bool {
        let bits = flag_bits(flag.bit, flag.width);
        bits != 0 && bits & self.mask == bits
    }

    /// The covered flags of `carrier`, the tag's own field, in declaration
    /// order; empty for any other field.
    pub fn covered<'c>(&self, carrier: &'c CodecField) -> Vec<&'c FlagDef> {
        if carrier.id != self.field {
            return Vec::new();
        }
        carrier
            .flags
            .iter()
            .filter(|flag| self.covers(flag))
            .collect()
    }

    /// The value the flag `flag`, covered by the tag, has in the tag `tag`:
    /// what a dispatched use inside the tag hands its body (docs/adr/0100
    /// §1.2).
    pub fn bits_of(&self, tag: u64, flag: &FlagDef) -> u64 {
        (tag & flag_bits(flag.bit, flag.width)) >> flag.bit
    }

    /// Whether some tag the default arm is admitted with gives the covered flag
    /// `flag` the value `value`.
    pub fn default_hands(&self, flag: &FlagDef, value: u64) -> bool {
        let fits = flag.width >= 64 || value >> flag.width == 0;
        if !self.catch_all || !self.covers(flag) || !fits {
            return false;
        }
        // The tags of the domain whose flag holds `value`: every other bit of
        // the discriminant is free.
        let free = self.domain_bits() - flag.width;
        let named = self
            .named
            .iter()
            .filter(|&&tag| self.in_domain(tag) && self.bits_of(tag, flag) == value)
            .collect::<std::collections::BTreeSet<_>>()
            .len() as u64;
        match 1u64.checked_shl(free) {
            Some(tags) => tags > named,
            None => true,
        }
    }

    /// The least value the covered flag `flag` takes in a tag the default arm
    /// is admitted with that `names` does not hold, the tags of a body's arms;
    /// `None` where the body names every value the default can hand it.
    pub fn default_unmatched(
        &self,
        flag: &FlagDef,
        names: &std::collections::BTreeSet<u64>,
    ) -> Option<u64> {
        if !self.catch_all || !self.covers(flag) {
            return None;
        }
        // A value no named arm gives the flag is handed by some tag of the
        // domain, so the candidates are those the named arms give it and the
        // least value outside both sets.
        let given: std::collections::BTreeSet<u64> = self
            .named
            .iter()
            .filter(|&&tag| self.in_domain(tag))
            .map(|&tag| self.bits_of(tag, flag))
            .collect();
        let least_free = (0u64..)
            .take_while(|&v| flag.width >= 64 || v >> flag.width == 0)
            .find(|v| !given.contains(v) && !names.contains(v));
        given
            .iter()
            .copied()
            .filter(|v| !names.contains(v) && self.default_hands(flag, *v))
            .chain(least_free)
            .min()
    }
}

/// Where a codec uses a codec it imports as a body (docs/adr/0100 §1.2): an
/// embedded field, an arm of its own variant, or its `<sce:default>` arm. A
/// `<sce:variant-dispatch>` on the import applies at every one of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UseSite {
    /// The embedded field `field`, at `index` among the codec's fields.
    Embed {
        /// The field's id.
        field: String,
        /// Its place in declaration order.
        index: usize,
    },
    /// The arm of the codec's own variant chosen by `tag`.
    Arm {
        /// The arm's tag.
        tag: u64,
    },
    /// The codec's `<sce:default>` arm.
    Default,
}

impl UseSite {
    /// The arm's tag at an arm, `None` at the default arm and at an embed.
    pub fn arm_tag(&self) -> Option<u64> {
        match self {
            UseSite::Arm { tag } => Some(*tag),
            UseSite::Embed { .. } | UseSite::Default => None,
        }
    }

    /// Whether the use is an arm or the default arm of the codec's variant.
    pub fn is_arm(&self) -> bool {
        !matches!(self, UseSite::Embed { .. })
    }

    /// The use as a table of roles names it: the embedded field's id,
    /// `<arm 0x..>` or `<default>`.
    pub fn label(&self) -> String {
        match self {
            UseSite::Embed { field, .. } => field.clone(),
            UseSite::Arm { tag } => format!("<arm {tag:#x}>"),
            UseSite::Default => "<default>".to_string(),
        }
    }
}

/// One use of an imported codec as a body, and the flag its import's
/// `<sce:variant-dispatch flag="carrier.flag">` names, if any.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BodyUse {
    /// Where the body is used.
    pub site: UseSite,
    /// The import alias of the body's codec.
    pub alias: String,
    /// The dispatch the import declares, as `(carrier, flag)`.
    pub dispatch: Option<(String, String)>,
    /// The row of the element that uses the body: the embed's field, or the
    /// arm.
    pub line: Option<u32>,
}

/// Every use of an imported codec as a body in `model`, in order: its
/// embedded fields, then its variant's arms and its `<sce:default>` arm.
/// `dispatch_of` answers, for an import alias, the dotted flag its
/// `<sce:variant-dispatch>` names. The one walk the validator, the roles and
/// the plan read, so a dispatch holds wherever its import is used.
pub fn body_uses(model: &CodecModel, dispatch_of: &dyn Fn(&str) -> Option<String>) -> Vec<BodyUse> {
    let dispatch = |alias: &str| {
        dispatch_of(alias).and_then(|source| {
            source
                .split_once('.')
                .map(|(carrier, flag)| (carrier.trim().to_string(), flag.trim().to_string()))
        })
    };
    let mut uses: Vec<BodyUse> = model
        .fields
        .iter()
        .enumerate()
        .filter(|(_, field)| field.is_embed())
        .filter_map(|(index, field)| {
            let alias = field.embed_body_alias.as_deref()?;
            Some(BodyUse {
                site: UseSite::Embed {
                    field: field.id.clone(),
                    index,
                },
                alias: alias.to_string(),
                dispatch: dispatch(alias),
                line: field.line,
            })
        })
        .collect();
    if let Some(variant) = &model.variant {
        for arm in &variant.arms {
            uses.push(BodyUse {
                site: UseSite::Arm { tag: arm.value },
                alias: arm.body_alias.clone(),
                dispatch: dispatch(&arm.body_alias),
                line: arm.line,
            });
        }
        if let Some(default_arm) = &variant.default_arm {
            uses.push(BodyUse {
                site: UseSite::Default,
                alias: default_arm.body_alias.clone(),
                dispatch: dispatch(&default_arm.body_alias),
                line: default_arm.line,
            });
        }
    }
    uses
}

/// How the bits a dispatch at an arm or at the default arm names are come by
/// on encode (docs/adr/0100 §1.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DispatchBits {
    /// The flag lies outside the variant's tag: it is derived from the arm the
    /// body holds, as an embed's is.
    Derived,
    /// The flag lies inside the tag of a known arm: its value is `value`, the
    /// tag's bits, so the body's arm is the one chosen by it, known at build.
    Known {
        /// The flag's value in the arm's tag.
        value: u64,
    },
    /// The flag lies inside the tag at the default arm: the arm's value is the
    /// pair of its tag and its body, the body's arm held to the one the tag's
    /// bits name.
    Held,
}

impl TagPartition {
    /// How a use at an arm or the default arm of this variant comes by the
    /// bits of the dispatched flag `flag` of the carrier `carrier`; `None`
    /// at an embed, which derives them as it always has.
    pub fn dispatch_bits(
        &self,
        site: &UseSite,
        carrier: &str,
        flag: &FlagDef,
    ) -> Option<DispatchBits> {
        if !site.is_arm() {
            return None;
        }
        if carrier != self.field || !self.covers(flag) {
            return Some(DispatchBits::Derived);
        }
        Some(match site {
            UseSite::Arm { tag } => DispatchBits::Known {
                value: self.bits_of(*tag, flag),
            },
            UseSite::Default | UseSite::Embed { .. } => DispatchBits::Held,
        })
    }
}

/// An element the document fixes (docs/adr/0100 §3): a whole field
/// (`sce:fixed`) or a flag of a carrier (`fixed`), and the one value every
/// frame holds in it. The encode writes the value, the decode refuses a frame
/// that holds another, and no form of the value holds a member of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixedValue {
    /// The fixed field, or the carrier of the fixed flag.
    pub field: String,
    /// The fixed flag of the carrier; `None` where the field is fixed whole.
    pub flag: Option<String>,
    /// The one value every frame holds in the element.
    pub value: u64,
}

impl FixedValue {
    /// The element as a refusal names it: `the field 'start'`, or
    /// `the flag 'header.mid'`.
    pub fn label(&self) -> String {
        match &self.flag {
            Some(flag) => format!("the flag '{}.{flag}'", self.field),
            None => format!("the field '{}'", self.field),
        }
    }

    /// The attribute that fixes the element, as its author wrote it:
    /// `sce:fixed` on a field, `fixed` on a flag.
    pub fn attribute(&self) -> &'static str {
        match self.flag {
            Some(_) => "fixed",
            None => "sce:fixed",
        }
    }
}

/// Every element of `model` the document fixes, in wire order: a field fixed
/// whole, and each fixed flag of a carrier in the order the carrier declares
/// them. The one reading of `sce:fixed` and `fixed` (docs/adr/0100 §3, §7):
/// the roles derive each of these, a backend that prints none refuses the
/// first by name, and a decode holds a frame to each.
pub fn fixed_values(model: &CodecModel) -> Vec<FixedValue> {
    let mut fixed = Vec::new();
    for field in &model.fields {
        if let Some(value) = field.fixed {
            fixed.push(FixedValue {
                field: field.id.clone(),
                flag: None,
                value,
            });
        }
        for flag in &field.flags {
            if let Some(value) = flag.fixed {
                fixed.push(FixedValue {
                    field: field.id.clone(),
                    flag: Some(flag.name.clone()),
                    value,
                });
            }
        }
    }
    fixed
}

/// What the document narrows the values of a field to (docs/adr/0100 §6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueRule {
    /// The values an integer field, a carrier included, may hold
    /// (`sce:range`): a value outside is refused as `ValueOutOfRange`.
    Range(ValueRange),
    /// A byte string has a byte that is not zero (`sce:nonzero="true"`): an
    /// all-zero or an empty value is refused as `BytesAllZero`.
    NonZero,
}

/// A field whose values the document narrows (docs/adr/0100 §6), and the rule
/// it narrows them by. A decode refuses a frame whose field breaks the rule
/// when it reads the field, and an encode refuses a value that breaks it
/// before it writes a byte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueConstraint {
    /// The field.
    pub field: String,
    /// The rule.
    pub rule: ValueRule,
}

impl ValueConstraint {
    /// The field as a refusal names it: `the field 'port'`.
    pub fn label(&self) -> String {
        format!("the field '{}'", self.field)
    }

    /// The attribute that states the rule, written as the document writes
    /// it, `spelled` the range as its author spelled it where they did.
    pub fn attribute(&self, spelled: &str) -> String {
        match self.rule {
            ValueRule::Range(range) => format!(
                "sce:range=\"{}\"",
                crate::source_literal::as_written(spelled, range)
            ),
            ValueRule::NonZero => "sce:nonzero=\"true\"".to_string(),
        }
    }
}

/// Every field of `model` whose values the document narrows, in wire order:
/// a field's range, then whether it holds a byte that is not zero. The one
/// reading of `sce:range` and `sce:nonzero` (docs/adr/0100 §6, §7): the
/// roles refuse one on an element the encode derives, the totality counts each
/// as a refusal of the encode, a backend that prints none refuses the first by
/// name, and a decode and an encode hold a value to each.
pub fn value_constraints(model: &CodecModel) -> Vec<ValueConstraint> {
    let mut constraints = Vec::new();
    for field in &model.fields {
        if let Some(range) = field.range {
            constraints.push(ValueConstraint {
                field: field.id.clone(),
                rule: ValueRule::Range(range),
            });
        }
        if field.nonzero {
            constraints.push(ValueConstraint {
                field: field.id.clone(),
                rule: ValueRule::NonZero,
            });
        }
    }
    constraints
}

/// The bits of a carrier its fixed flags hold, and what every frame holds in
/// them (docs/adr/0100 §3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixedFlagBits {
    /// The bits the fixed flags occupy, their union: never zero.
    pub mask: u64,
    /// The value of those bits in the carrier's integer value, each flag's
    /// fixed value at its place; no bit outside `mask` is set.
    pub value: u64,
}

/// The bits of `carrier` its fixed flags hold together, or `None` where it
/// fixes no flag: a decode holds a frame to `carrier & mask == value` in one
/// comparison, and an encode writes `value` into `mask` whatever the value
/// presents there.
pub fn fixed_flag_bits(carrier: &CodecField) -> Option<FixedFlagBits> {
    let mut bits = FixedFlagBits { mask: 0, value: 0 };
    for flag in &carrier.flags {
        if let Some(fixed) = flag.fixed {
            let range = flag_bits(flag.bit, flag.width);
            bits.mask |= range;
            bits.value |= fixed.checked_shl(flag.bit).unwrap_or(0) & range;
        }
    }
    (bits.mask != 0).then_some(bits)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::model::ForgeDocument;

    /// A codec document, parsed as the generator parses it.
    pub(super) fn codec(xml: &str) -> CodecModel {
        let label = crate::DocumentLabel {
            identifier: "codec_constraints_unit",
            diagnostic_label: ".scxml-fixture",
        };
        match crate::forge::parser::parse_forge(xml, label) {
            Ok(Some(ForgeDocument::Codec(m))) => m,
            _ => panic!("the document is a codec document"),
        }
    }

    /// An extension entry's header: `ext_id` 0..3, `M` 4, `enc` 5..6, `Z` 7.
    fn header() -> CodecField {
        codec(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                     sce:kind="codec" sce:default-endian="little" name="entry">
              <datamodel>
                <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
                  <sce:flag name="ext_id" bit="0" width="4"/>
                  <sce:flag name="M" bit="4"/>
                  <sce:flag name="enc" bit="5" width="2"/>
                  <sce:flag name="Z" bit="7"/>
                </sce:flags>
              </datamodel>
            </scxml>"#,
        )
        .fields
        .remove(0)
    }

    #[test]
    fn a_flag_occupies_its_width_from_its_bit() {
        assert_eq!(flag_bits(5, 2), 0x60);
        assert_eq!(flag_bits(7, 1), 0x80);
        assert_eq!(flag_bits(0, 64), u64::MAX);
        assert_eq!(flag_bits(64, 1), 0);
    }

    #[test]
    fn a_list_names_flags_of_its_own_field_once_each() {
        assert_eq!(
            read_except_list("header.Z header.M", "header"),
            Ok(vec!["Z".to_string(), "M".to_string()])
        );
        assert_eq!(
            read_except_list("header", "header"),
            Err(ExceptListRefusal::Malformed)
        );
        assert_eq!(
            read_except_list("other.Z", "header"),
            Err(ExceptListRefusal::OtherField {
                token: "other.Z".to_string()
            })
        );
        assert_eq!(
            read_except_list("header.Z header.Z", "header"),
            Err(ExceptListRefusal::Repeated {
                token: "header.Z".to_string()
            })
        );
        assert_eq!(
            read_except_list("  ", "header"),
            Err(ExceptListRefusal::Empty)
        );
    }

    #[test]
    fn the_flags_left_out_leave_the_rest_of_the_carrier() {
        let excepted = resolve_excepted(&header(), 8, &["Z".to_string()]).expect("Z is a flag");
        assert_eq!(excepted.mask, 0x7f);
        assert_eq!(excepted.bits(), 0x80);
        assert_eq!(
            excepted.flags,
            vec![ExceptedFlag {
                name: "Z".to_string(),
                bit: 7,
                width: 1
            }]
        );
    }

    #[test]
    fn a_flag_the_carrier_lacks_or_a_list_that_leaves_nothing_is_refused() {
        assert_eq!(
            resolve_excepted(&header(), 8, &["Q".to_string()]),
            Err(ExceptRefusal::UnknownFlag {
                flag: "Q".to_string(),
                declared: vec![
                    "header.ext_id".to_string(),
                    "header.M".to_string(),
                    "header.enc".to_string(),
                    "header.Z".to_string(),
                ],
            })
        );
        let all: Vec<String> = ["ext_id", "M", "enc", "Z"].map(String::from).to_vec();
        assert_eq!(
            resolve_excepted(&header(), 8, &all),
            Err(ExceptRefusal::NothingLeft { width: 8 })
        );
    }
    /// The extension entry of docs/adr/0100 §1.5, without its refusals: a tag
    /// on the whole header with `Z` left out, three arms and a default arm.
    pub(super) const ENTRY: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
             sce:kind="codec" sce:default-endian="little" name="entry">
      <sce:import src="qos.scxml" kind="codec" as="qos"/>
      <sce:import src="timestamp.scxml" kind="codec" as="timestamp"/>
      <sce:import src="node_id.scxml" kind="codec" as="node_id"/>
      <sce:import src="unknown_body.scxml" kind="codec" as="unknown_body"/>
      <datamodel>
        <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
          <sce:flag name="ext_id" bit="0" width="4"/>
          <sce:flag name="M" bit="4"/>
          <sce:flag name="enc" bit="5" width="2"/>
          <sce:flag name="Z" bit="7"/>
        </sce:flags>
        <sce:variant tag="header" tag-except="header.Z">
          <sce:arm value="0x21" type="qos" default="true"/>
          <sce:arm value="0x42" type="timestamp"/>
          <sce:arm value="0x33" type="node_id"/>
          <sce:default type="unknown_body"/>
        </sce:variant>
      </datamodel>
    </scxml>"#;

    fn entry() -> (TagPartition, CodecField) {
        let model = codec(ENTRY);
        let partition = TagPartition::of(&model).expect("the entry's tag is its whole header");
        (partition, model.fields[0].clone())
    }

    fn flag<'c>(carrier: &'c CodecField, name: &str) -> &'c FlagDef {
        carrier
            .flags
            .iter()
            .find(|f| f.name == name)
            .expect("the header declares the flag")
    }

    #[test]
    fn the_discriminant_is_the_carrier_with_the_excepted_bits_cleared() {
        let (partition, _) = entry();
        assert!(partition.is_masked());
        assert_eq!(partition.mask, 0x7f);
        assert_eq!(partition.excepted_bits(), 0x80);
        assert_eq!(partition.domain_bits(), 7);
        assert_eq!(partition.domain_size(), Some(128));
        assert!(partition.in_domain(0x7f));
        assert!(!partition.in_domain(0xa1));
        assert_eq!(partition.excepted_in(0xa1), vec!["header.Z".to_string()]);
    }

    #[test]
    fn the_default_arm_is_admitted_with_every_tag_of_the_domain_no_arm_names() {
        let (partition, _) = entry();
        assert_eq!(partition.named, vec![0x21, 0x42, 0x33]);
        assert!(partition.default_admits(0x22));
        assert!(!partition.default_admits(0x21));
        assert!(!partition.default_admits(0x80));
    }

    #[test]
    fn the_covered_flags_are_those_inside_the_tag() {
        let (partition, header) = entry();
        let covered: Vec<&str> = partition
            .covered(&header)
            .iter()
            .map(|f| f.name.as_str())
            .collect();
        assert_eq!(covered, vec!["ext_id", "M", "enc"]);
        assert!(!partition.covers(flag(&header, "Z")));
    }

    #[test]
    fn a_dispatched_flag_inside_the_tag_takes_its_bits_from_the_tag() {
        let (partition, header) = entry();
        let enc = flag(&header, "enc");
        assert_eq!(partition.bits_of(0x21, enc), 1);
        assert_eq!(partition.bits_of(0x42, enc), 2);
        assert_eq!(partition.bits_of(0x33, enc), 1);
        // Every encoding is handed to the default arm by some unnamed tag.
        for value in 0..4 {
            assert!(partition.default_hands(enc, value), "encoding {value}");
        }
        assert!(!partition.default_hands(enc, 4));
    }

    #[test]
    fn a_body_that_names_every_encoding_the_default_hands_it_is_matched() {
        let (partition, header) = entry();
        let enc = flag(&header, "enc");
        let all: std::collections::BTreeSet<u64> = (0..4).collect();
        assert_eq!(partition.default_unmatched(enc, &all), None);
        let no_reserved: std::collections::BTreeSet<u64> = (0..3).collect();
        assert_eq!(partition.default_unmatched(enc, &no_reserved), Some(3));
        let only_zbuf: std::collections::BTreeSet<u64> = [2].into_iter().collect();
        assert_eq!(partition.default_unmatched(enc, &only_zbuf), Some(0));
    }

    #[test]
    fn a_variant_on_a_flag_or_on_its_caller_has_no_partition() {
        let model = codec(
            &ENTRY
                .replace(
                    r#"tag="header" tag-except="header.Z""#,
                    r#"tag="header.enc""#,
                )
                .replace(r#"value="0x21""#, r#"value="0x1""#)
                .replace(r#"value="0x42""#, r#"value="0x2""#)
                .replace(r#"value="0x33""#, r#"value="0x3""#),
        );
        assert_eq!(TagPartition::of(&model), None);
    }
    #[test]
    fn a_dispatch_on_an_import_is_read_at_every_use_of_it() {
        let model = codec(ENTRY);
        let uses = body_uses(&model, &|alias| {
            (alias == "unknown_body").then(|| "header.enc".to_string())
        });
        let sites: Vec<(UseSite, &str)> = uses
            .iter()
            .map(|u| (u.site.clone(), u.alias.as_str()))
            .collect();
        assert_eq!(
            sites,
            vec![
                (UseSite::Arm { tag: 0x21 }, "qos"),
                (UseSite::Arm { tag: 0x42 }, "timestamp"),
                (UseSite::Arm { tag: 0x33 }, "node_id"),
                (UseSite::Default, "unknown_body"),
            ]
        );
        assert_eq!(
            uses[3].dispatch,
            Some(("header".to_string(), "enc".to_string()))
        );
        assert!(uses[..3].iter().all(|u| u.dispatch.is_none()));
    }

    #[test]
    fn a_dispatched_flag_inside_the_tag_is_known_at_an_arm_and_held_at_the_default() {
        let (partition, header) = entry();
        let enc = flag(&header, "enc");
        assert_eq!(
            partition.dispatch_bits(&UseSite::Arm { tag: 0x42 }, "header", enc),
            Some(DispatchBits::Known { value: 2 })
        );
        assert_eq!(
            partition.dispatch_bits(&UseSite::Default, "header", enc),
            Some(DispatchBits::Held)
        );
        // Z is left out of the tag: a dispatch on it is derived from the body.
        assert_eq!(
            partition.dispatch_bits(&UseSite::Default, "header", flag(&header, "Z")),
            Some(DispatchBits::Derived)
        );
        let embed = UseSite::Embed {
            field: "body".to_string(),
            index: 1,
        };
        assert_eq!(partition.dispatch_bits(&embed, "header", enc), None);
    }

    /// A header that fixes its message id and a reserved bit, a start byte
    /// fixed whole, and one field the value states.
    fn fixed_frame() -> CodecModel {
        codec(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                     sce:kind="codec" sce:default-endian="big" name="fixed_frame">
              <datamodel>
                <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
                  <sce:flag name="mid" bit="0" width="5" fixed="0x1D"/>
                  <sce:flag name="ack" bit="5"/>
                  <sce:flag name="reserved" bit="7" fixed="0"/>
                </sce:flags>
                <sce:field id="start" sce:type="uint8" sce:byte="1" sce:bit-size="8" sce:fixed="0x7E"/>
                <sce:field id="payload" sce:type="uint8" sce:byte="2" sce:bit-size="8"/>
              </datamodel>
            </scxml>"#,
        )
    }

    #[test]
    fn the_fixed_values_are_each_flag_and_each_field_the_document_fixes() {
        let fixed = fixed_values(&fixed_frame());
        let element = |field: &str, flag: Option<&str>, value: u64| FixedValue {
            field: field.to_string(),
            flag: flag.map(str::to_string),
            value,
        };
        assert_eq!(
            fixed,
            vec![
                element("header", Some("mid"), 0x1D),
                element("header", Some("reserved"), 0),
                element("start", None, 0x7E),
            ]
        );
        assert_eq!(fixed[0].label(), "the flag 'header.mid'");
        assert_eq!(fixed[0].attribute(), "fixed");
        assert_eq!(fixed[2].label(), "the field 'start'");
        assert_eq!(fixed[2].attribute(), "sce:fixed");
        // A document that fixes nothing has none.
        let plain = CodecModel {
            fields: vec![header()],
            ..fixed_frame()
        };
        assert!(fixed_values(&plain).is_empty());
    }

    #[test]
    fn a_carrier_holds_its_fixed_flags_in_one_mask_and_one_value() {
        let model = fixed_frame();
        let field = |id: &str| {
            model
                .fields
                .iter()
                .find(|f| f.id == id)
                .expect("the frame has the field")
        };
        // `mid` is bits 0..5 and `reserved` bit 7; `ack` is the value's.
        assert_eq!(
            fixed_flag_bits(field("header")),
            Some(FixedFlagBits {
                mask: 0x9f,
                value: 0x1d
            })
        );
        // A field fixed whole fixes no flag, and neither does a carrier whose
        // flags the value states.
        assert_eq!(fixed_flag_bits(field("start")), None);
        assert_eq!(fixed_flag_bits(&header()), None);
    }
}
