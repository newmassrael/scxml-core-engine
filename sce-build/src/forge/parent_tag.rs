// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The bits of a carrier a codec derives, when it encodes, from the arm of the
//! variant a codec it embeds holds (docs/adr/0100, section 1.2).

use crate::forge::codec_constraints::flag_bits;
use crate::forge::import_context::{ImportContext, InvertedArm};
use crate::forge::model::{CodecModel, PresentIfPredicate};

/// RFC §synth-5-B parent-tag carriers, docs/adr/0100 §1.2 — analyze where a
/// parent codec uses a variant whose import declares `<sce:variant-dispatch>`,
/// to discover which (carrier, flag) pairs need encode-time derivation from the
/// arm the body holds.
///
/// Each is a use of an import the roles read a parent tag of
/// ([`crate::forge::codec_roles::parent_tags`], the one walk: the embedded
/// fields, the arms of the codec's own variant and its `<sce:default>` arm), with
/// what an encode prints it from: the flag's bits, the gate of the embed and the
/// arms of the body's variant. Multiple uses OR-ing onto the same parent carrier
/// are grouped downstream by `parent_tag_derivation_block` and
/// `parent_tag_carrier_or_suffix_map` so each carrier emits exactly one local +
/// one OR injection site.
pub fn collect_parent_tag_derivations(
    m: &CodecModel,
    imports: &[ImportContext],
) -> Vec<ParentTagDerivation> {
    use crate::forge::codec_constraints::UseSite;
    // `validate_cross_codec_variant_dispatch` has already enforced carrier
    // existence, flag existence, bit-width fit, no-static-value conflict, and
    // declaration order, at every use. What the walk cannot read of an import is
    // a line of the codec's roles (`CodecRoles::unresolved`), read from the same
    // imports.
    let mut unresolved = Vec::new();
    crate::forge::codec_roles::parent_tags(
        m,
        &mut crate::forge::codec_roles::Contexts(imports),
        &mut unresolved,
    )
    .into_iter()
    .filter_map(|parent| {
        let imp = imports.iter().find(|i| i.alias == parent.alias)?;
        let present_if = match &parent.site {
            UseSite::Embed { field, .. } => m
                .fields
                .iter()
                .find(|f| &f.id == field)
                .and_then(|f| f.present_if.clone()),
            UseSite::Arm { .. } | UseSite::Default => None,
        };
        Some(ParentTagDerivation {
            site: parent.site,
            embed_alias: parent.alias,
            carrier_field_id: parent.carrier,
            carrier_flag: parent.flag.name,
            bit: parent.flag.bit,
            width: parent.flag.width.max(1),
            present_if,
            arms: imp.codec_variant_arms_for_inversion.clone()?,
            catch_all: imp.codec_variant_has_catch_all,
        })
    })
    .collect()
}

/// RFC §synth-5-B parent-tag dispatch — one (embed → carrier) derivation. A parent codec
/// produces zero or more of these; carriers with multiple derivations
/// are OR-combined into a single `_derived_<carrier>` local before the
/// carrier byte is emitted.
///
/// `embed_alias` is the lookup key into the parent's `ImportContext`
/// list — the emitted variant enum type name lives in `imp.type_name`
/// (the dispatcher codec's stem-derived PascalCase). This struct
/// deliberately does NOT cache the resolved type name; emitters look
/// up `imp.type_name` at emit time so the cross-codec naming path has
/// a single source of truth.
///
/// When `present_if` is `Some(..)`, the parent embed field is gated by
/// `sce:present-if`. Five backends (Rust/Cpp/Kotlin/Go/Python) wrap
/// the encode-side match in their native Optional/nullable handling
/// and read `present_if.is_some()` only. C11 (which encodes presence
/// via a carrier flag bit, not a wrapper) renders the predicate
/// through `present_if_test_literal_encode`. An absent embed fills none of
/// the flag; where no embed that fills the flag is there, nothing says it, and
/// the carrier keeps the bits its stored value holds there
/// (`forge::generator::parent_tag_unsaid_with`), as a decode that read the frame left them.
#[derive(Debug, Clone)]
pub struct ParentTagDerivation {
    /// Where the import is used: an embedded field, or an arm or the default
    /// arm of the codec's own variant (docs/adr/0100 §1.2).
    pub site: crate::forge::codec_constraints::UseSite,
    /// The import alias of the dispatched body's codec.
    pub embed_alias: String,
    pub carrier_field_id: String,
    /// The flag of the carrier whose bit-range the embed's active arm fills.
    pub carrier_flag: String,
    pub bit: u32,
    pub width: u32,
    pub present_if: Option<PresentIfPredicate>,
    /// Each embedded variant arm, in declaration order.
    pub arms: Vec<InvertedArm>,
    /// Whether the embedded variant has a catch-all `<sce:default>` arm. A
    /// body it holds presents the tag no arm names, and that tag, masked to
    /// the flag's width, is what the carrier holds (ADR 0058). Of a body that
    /// reads a tag of its own only, or a tag as wide as the flag: a codec that
    /// holds a body whose tag may be past the flag is refused by name before a
    /// template renders it (`forge::generator::tag_past_flag_unprinted`).
    pub catch_all: bool,
}

impl ParentTagDerivation {
    /// The embedded field the derivation is of. A template's encode is handed
    /// only the derivations at embeds (`render_codec`): a dispatch at an arm
    /// is printed from the plan, by a backend that reads the plan and not this,
    /// and refused by name before it renders by every other
    /// (`forge::generator::codec_construct_refusal`).
    pub fn embed_field(&self) -> &str {
        match &self.site {
            crate::forge::codec_constraints::UseSite::Embed { field, .. } => field,
            crate::forge::codec_constraints::UseSite::Arm { .. }
            | crate::forge::codec_constraints::UseSite::Default => unreachable!(
                "a dispatch at an arm is refused before a template backend renders the codec \
                 (codec_construct_refusal)"
            ),
        }
    }

    /// The bits of the carrier's byte the flag the embed fills holds, in place.
    pub fn filled(&self) -> u64 {
        flag_bits(self.bit, self.width) & 0xFF
    }
}
