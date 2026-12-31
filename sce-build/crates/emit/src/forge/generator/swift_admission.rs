// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The Swift printing of a chain that states which entries it admits and of
//! the admission sets its document names (docs/adr/0229): static members of
//! the codec's struct for the rules of each chain, each with the reads of the
//! bodies a codec of the document reads, and for the sets; the read of a
//! participant and whether it shows an entry, static functions of the struct;
//! and methods of the value for the entries of each chain and the entry each
//! kept identity names. The walk of the chain judges each entry it reads by the
//! runtime's `cursorAdmit` (`Admission.swift`), where the read's cursor holds
//! an admission. An identity a chain knows under a build feature is known
//! unless the build sets the feature's condition off, as an arm is built
//! (docs/adr/0072, amendment of 2026-11-16).

use super::admission_plan::{chain_plans, set_plans, ChainPlan, KnownBody, SetPlan};
use super::filters;
use crate::forge::model::BitSize;
use crate::forge::model::CodecModel;

/// The PascalCase of a name a Swift identifier is spelled from.
fn pascal(name: &str) -> String {
    filters::to_pascal_case(name.to_string())
}

/// The static member of the struct that is the rules of the chain `field`:
/// `chainRules{Field}`.
pub(crate) fn rules_member(field: &str) -> String {
    format!("chainRules{}", pascal(field))
}

/// The static member of the struct that is the admission set `set`:
/// `admission{Set}`.
pub(crate) fn set_member(set: &str) -> String {
    format!("admission{}", pascal(set))
}

/// The method of the value that answers the entries of the chain `field`:
/// `chainEntries{Field}`.
pub(crate) fn entries_fn(field: &str) -> String {
    format!("chainEntries{}", pascal(field))
}

/// The static function of the struct that answers whether a participant's
/// read shows an entry of the chain `field`: `chainShows{Field}`.
pub(crate) fn shows_fn(field: &str) -> String {
    format!("chainShows{}", pascal(field))
}

/// The method of the value that answers the entry it keeps in `keep`:
/// `kept{Keep}`.
pub(crate) fn kept_fn(keep: &str) -> String {
    format!("kept{}", pascal(keep))
}

/// The read of a body by the codec `body` names, as a value of the runtime's
/// `BodyRead`: it throws the kind the codec's decode refused the body with.
fn body_read(body: &KnownBody<'_>) -> String {
    format!(
        "{{ (cursor: inout SceCursor) throws(CodecError) in _ = try {}.decode(&cursor) }}",
        body.codec.type_name
    )
}

/// The site of the chain `field` of `codec`, as a Swift value.
fn site(codec: &str, field: &str) -> String {
    format!("ChainSite(\"{codec}\", \"{field}\")")
}

/// The build feature each identity the chain `plan` knows is known under, by
/// its identity, whole.
fn known_features(plan: &ChainPlan<'_, '_>) -> Vec<(u64, String)> {
    let BitSize::TlvChain {
        admission: Some(admission),
        ..
    } = &plan.field.bit_size
    else {
        return Vec::new();
    };
    admission
        .known
        .iter()
        .filter_map(|known| {
            Some((
                plan.spans.whole(known.id, known.mandatory),
                known.feature.clone()?,
            ))
        })
        .collect()
}

/// The rules of the chain of `plan`, a static member of the struct of
/// `codec`: the known identities appended in ascending order, each one known
/// under a build feature between the `#if` that its condition is not set and
/// its `#endif`, so a build that sets the condition does not know it.
fn rules_item(codec: &str, plan: &ChainPlan<'_, '_>) -> String {
    let field = &plan.field.id;
    let features = known_features(plan);
    let known: String = plan
        .spans
        .known
        .iter()
        .map(|known| {
            let read = plan
                .bodies
                .iter()
                .find(|body| body.id == known.id)
                .map(body_read)
                .unwrap_or_else(|| "nil".to_string());
            let row = format!(
                "        known.append(KnownIdentity(id: {:#x}, refuseRepeat: {}, body: {read}))\n",
                known.id, known.refuse
            );
            match features.iter().find(|(id, _)| *id == known.id) {
                Some((_, feature)) => format!(
                    "        #if !{}\n{row}        #endif\n",
                    super::swift_codec::feature_off_condition(feature)
                ),
                None => row,
            }
        })
        .collect();
    let (reserved_mask, reserved_bits) = plan.reserved_mask_bits();
    format!(
        "    /// The rules of the chain `{field}` (docs/adr/0199): the identities it\n\
         \x20   /// knows, whole and ascending, each the read of its body where a codec of\n\
         \x20   /// the document reads it; the range of the carrier `{carrier}` an identity\n\
         \x20   /// is read off, the bit that marks an entry mandatory, the value it\n\
         \x20   /// reserves and the byte a body starts at.\n\
         \x20   public static let {name}: ChainRules = {{\n\
         \x20       var known: [KnownIdentity] = []\n\
         {known}\
         \x20       return ChainRules(\n\
         \x20           site: {site}, known: known, idShift: {id_shift}, idMask: {id_mask:#x},\n\
         \x20           mandatoryMask: {mandatory_mask:#x}, reservedMask: {reserved_mask:#x},\n\
         \x20           reservedBits: {reserved_bits:#x}, bodyAt: {body_at}{refuse_reserved})\n\
         \x20   }}()\n",
        name = rules_member(field),
        carrier = plan.spans.carrier,
        site = site(codec, field),
        id_shift = plan.spans.id_shift,
        // The default says the chain's own rule reads it.
        refuse_reserved = if plan.refuses_reserved() {
            ", refuseReserved: true"
        } else {
            ""
        },
        id_mask = plan.spans.id_mask,
        mandatory_mask = plan.mandatory_mask(),
        body_at = plan.body_at(),
    )
}

/// The admission set `set` of the document of `codec`, a static member of its
/// struct, each body it reads by a codec of its own read by that codec.
fn set_item(codec: &str, set: &SetPlan<'_, '_>) -> String {
    let bodies = if set.bodies.is_empty() {
        "[]".to_string()
    } else {
        let listed: String = set
            .bodies
            .iter()
            .map(|body| {
                format!(
                    "            SetBody(\n\
                     \x20               site: {site}, id: {id:#x}, codec: \"{document}\",\n\
                     \x20               read: {read}),\n",
                    site = site(codec, body.chain),
                    id = body.body.id,
                    document = body.body.codec.document_name,
                    read = body_read(&body.body),
                )
            })
            .collect();
        format!("[\n{listed}        ]")
    };
    let rule = |refuse: bool, refused: &'static str, otherwise: &'static str| {
        if refuse {
            refused
        } else {
            otherwise
        }
    };
    format!(
        "    /// The admission set `{name}` of the document (docs/adr/0199, D1): an\n\
         \x20   /// unknown mandatory entry {unknown}, the reserved value {reserved}, the\n\
         \x20   /// bytes a known body leaves unread {unread}.\n\
         \x20   public static let {item} = AdmissionSet(\n\
         \x20       refuseUnknownMandatory: {}, reserved: .{}, refuseUnreadBody: {},\n\
         \x20       bodies: {bodies})\n",
        set.refuse_unknown_mandatory,
        rule(set.refuse_reserved, "refuse", "read"),
        set.refuse_unread_body,
        name = set.name,
        item = set_member(set.name),
        unknown = rule(set.refuse_unknown_mandatory, "refused", "read past"),
        reserved = rule(set.refuse_reserved, "refused", "read"),
        unread = rule(set.refuse_unread_body, "refused", "read past"),
    )
}

/// The members of the Swift struct of `m` for the chains of `m` that state
/// which entries they admit and the sets its document names (docs/adr/0229),
/// after its encode; empty where it has neither. `params` are the parameters
/// the decode takes after its cursor, each with a leading `, `, and `args`
/// the same as the arguments that hand them on. A value printed from its plan
/// holds a chain in the bounded list of its type, a value of the template in
/// an array, each a collection of the entry codec's own values.
pub(super) fn items(
    m: &CodecModel,
    imports: &[super::ImportContext],
    params: &str,
    args: &str,
) -> String {
    let chains = chain_plans(m, imports);
    let sets = set_plans(m, imports, &chains);
    let mut items: Vec<String> = chains
        .iter()
        .map(|plan| rules_item(&m.name, plan))
        .collect();
    items.extend(sets.iter().map(|set| set_item(&m.name, set)));
    if !chains.is_empty() {
        let value = pascal(&m.name);
        items.push(format!(
            "    /// A participant's read of a frame (docs/adr/0173 decision 5,\n\
             \x20   /// docs/adr/0229): the decode, each chain that states which entries it\n\
             \x20   /// admits judged by `admissionSet`, the document's rules where it is\n\
             \x20   /// `nil`, a chain of a body it holds among them. An entry the set refuses\n\
             \x20   /// ends the read with `CodecError.chainEntryRefused`, and is\n\
             \x20   /// `refusedEntry`, which is `nil` where the read refused none.\n\
             \x20   public static func decodeAdmitting(_ cursor: inout SceCursor{params}, admissionSet: AdmissionSet?, refusedEntry: inout RefusedEntry?) throws(CodecError) -> {value} {{\n\
             \x20       let _admission = Admission(admissionSet)\n\
             \x20       let _held = cursor.admission\n\
             \x20       cursor.admission = _admission\n\
             \x20       defer {{\n\
             \x20           cursor.admission = _held\n\
             \x20           refusedEntry = _admission.refused\n\
             \x20       }}\n\
             \x20       return try decode(&cursor{args})\n\
             \x20   }}\n"
        ));
        for plan in &chains {
            items.push(chain_items(plan));
        }
    }
    items.join("\n")
}

/// Of one chain ([`items`]): whether a participant's read shows an entry, a
/// static function of the struct, the entries the value holds and the entry
/// each kept identity names, methods of the value.
fn chain_items(plan: &ChainPlan<'_, '_>) -> String {
    let field = &plan.field.id;
    let carrier = &plan.spans.carrier;
    let rules = rules_member(field);
    let entries = entries_fn(field);
    let entry = &plan.entry.type_name;
    let held = if plan.field.present_if.is_some() {
        format!("{field}.map {{ Array($0) }} ?? []")
    } else {
        format!("Array({field})")
    };
    let mut out = format!(
        "    /// Whether a participant's read shows `entry`, an entry of the chain\n\
         \x20   /// `{field}`: an identity this build of the chain knows (docs/adr/0199, D3).\n\
         \x20   public static func {shows}(_ entry: {entry}) -> Bool {{\n\
         \x20       chainKnows({rules}, chainIdentity({rules}, chainIdentifier(entry.{carrier})))\n\
         \x20   }}\n\
         \n\
         \x20   /// The entries of the chain `{field}` the value holds, in the order the\n\
         \x20   /// frame holds them.\n\
         \x20   public func {entries}() -> [{entry}] {{\n\
         \x20       {held}\n\
         \x20   }}\n",
        shows = shows_fn(field),
    );
    for kept in &plan.keeps {
        out.push_str(&format!(
            "\n    /// The entry the value keeps in `{keep}` (docs/adr/0180, D6): the last\n\
             \x20   /// entry of the identity {id:#x} the chain `{field}` holds, `nil` where it\n\
             \x20   /// holds none or where this build of the chain does not know the identity.\n\
             \x20   public func {name}() -> {entry}? {{\n\
             \x20       guard chainKnows(Self.{rules}, {id:#x}) else {{ return nil }}\n\
             \x20       return {entries}().last(where: {{ chainIdentity(Self.{rules}, chainIdentifier($0.{carrier})) == {id:#x} }})\n\
             \x20   }}\n",
            keep = kept.keep,
            id = kept.id,
            name = kept_fn(&kept.keep),
        ));
    }
    out
}
