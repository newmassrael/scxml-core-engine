// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The Kotlin printing of a chain that states which entries it admits and of
//! the admission sets its document names (docs/adr/0229): values of the codec's
//! companion for the rules of each chain, each with the reads of the bodies a
//! codec of the document reads, and for the sets; the read of a participant
//! and whether it shows an entry, functions of the companion; and methods of
//! the value for the entries of each chain and the entry each kept identity
//! names. The walk of the chain judges each entry it reads by the runtime's
//! `cursorAdmit` (`Admission.kt`), where the read's cursor holds an
//! admission. A Kotlin codec keeps every identity a chain knows under a build
//! feature in every build, as it keeps every arm (docs/adr/0072).

use super::admission_plan::{chain_plans, set_plans, ChainPlan, KnownBody, SetPlan};
use super::{filters, kotlin_source, LangCtx};
use crate::forge::encode_plan::EncodePlan;
use crate::forge::model::CodecModel;

/// The package of the runtime a name of it is written under: the generated
/// file imports only what every codec reads, as a bounded list's class names
/// `com.sce.forge.runtime.Counted`.
const RUNTIME: &str = "com.sce.forge.runtime";

/// The PascalCase of a name a Kotlin identifier is spelled from.
fn pascal(name: &str) -> String {
    filters::to_pascal_case(name.to_string())
}

/// The value of the companion that is the rules of the chain `field`:
/// `chainRules{Field}`.
pub(crate) fn rules_val(field: &str) -> String {
    format!("chainRules{}", pascal(field))
}

/// The value of the companion that is the admission set `set`:
/// `admission{Set}`.
pub(crate) fn set_val(set: &str) -> String {
    format!("admission{}", pascal(set))
}

/// The method of the value that answers the entries of the chain `field`:
/// `chainEntries{Field}`.
pub(crate) fn entries_fn(field: &str) -> String {
    format!("chainEntries{}", pascal(field))
}

/// The function of the companion that answers whether a participant's read
/// shows an entry of the chain `field`: `chainShows{Field}`.
pub(crate) fn shows_fn(field: &str) -> String {
    format!("chainShows{}", pascal(field))
}

/// The method of the value that answers the entry it keeps in `keep`:
/// `kept{Keep}`.
pub(crate) fn kept_fn(keep: &str) -> String {
    format!("kept{}", pascal(keep))
}

/// The read of a body by the codec `body` names, as a value of the runtime's
/// `BodyRead`: the kind its decode refused with, `null` where it read it.
fn body_read(body: &KnownBody<'_>) -> String {
    format!(
        "{RUNTIME}.BodyRead {{ cursor -> {}.decode(cursor).errorOrNull() }}",
        body.codec.member_type
    )
}

/// The site of the chain `field` of `codec`, as a Kotlin value.
fn site(codec: &str, field: &str) -> String {
    format!("{RUNTIME}.ChainSite(\"{codec}\", \"{field}\")")
}

/// The rules of the chain of `plan`, a value of the companion of `codec`.
fn rules_item(codec: &str, plan: &ChainPlan<'_, '_>) -> String {
    let field = &plan.field.id;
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
                .unwrap_or_else(|| "null".to_string());
            format!(
                "                {RUNTIME}.KnownIdentity({:#x}uL, {}, {read}),\n",
                known.id, known.refuse
            )
        })
        .collect();
    let (reserved_mask, reserved_bits) = plan.reserved_mask_bits();
    format!(
        "        /// The rules of the chain `{field}` (docs/adr/0199): the identities it\n\
         \x20       /// knows, whole and ascending, each the read of its body where a codec of\n\
         \x20       /// the document reads it; the range of the carrier `{carrier}` an identity\n\
         \x20       /// is read off, the bit that marks an entry mandatory, the value it\n\
         \x20       /// reserves and the byte a body starts at.\n\
         \x20       val {name}: {RUNTIME}.ChainRules = {RUNTIME}.ChainRules(\n\
         \x20           site = {site},\n\
         \x20           known = listOf(\n\
         {known}\
         \x20           ),\n\
         \x20           idShift = {id_shift},\n\
         \x20           idMask = {id_mask:#x}uL,\n\
         \x20           mandatoryMask = {mandatory_mask:#x}uL,\n\
         \x20           reservedMask = {reserved_mask:#x}uL,\n\
         \x20           reservedBits = {reserved_bits:#x}uL,\n\
         \x20           bodyAt = {body_at},\n\
         {refuse_reserved}\
         \x20       )\n",
        name = rules_val(field),
        carrier = plan.spans.carrier,
        site = site(codec, field),
        id_shift = plan.spans.id_shift,
        // The default says the chain's own rule reads it.
        refuse_reserved = if plan.refuses_reserved() {
            "            refuseReserved = true,\n"
        } else {
            ""
        },
        id_mask = plan.spans.id_mask,
        mandatory_mask = plan.mandatory_mask(),
        body_at = plan.body_at(),
    )
}

/// The admission set `set` of the document of `codec`, a value of its
/// companion, each body it reads by a codec of its own read by that codec.
fn set_item(codec: &str, set: &SetPlan<'_, '_>) -> String {
    let bodies = if set.bodies.is_empty() {
        "emptyList()".to_string()
    } else {
        let listed: String = set
            .bodies
            .iter()
            .map(|body| {
                format!(
                    "                {RUNTIME}.SetBody({site}, {id:#x}uL, \"{document}\", {read}),\n",
                    site = site(codec, body.chain),
                    id = body.body.id,
                    document = body.body.codec.document_name,
                    read = body_read(&body.body),
                )
            })
            .collect();
        format!("listOf(\n{listed}            )")
    };
    let rule = |refuse: bool, refused: &'static str, otherwise: &'static str| {
        if refuse {
            refused
        } else {
            otherwise
        }
    };
    format!(
        "        /// The admission set `{name}` of the document (docs/adr/0199, D1): an\n\
         \x20       /// unknown mandatory entry {unknown}, the reserved value {reserved}, the\n\
         \x20       /// bytes a known body leaves unread {unread}.\n\
         \x20       val {item}: {RUNTIME}.AdmissionSet = {RUNTIME}.AdmissionSet(\n\
         \x20           refuseUnknownMandatory = {},\n\
         \x20           reserved = {RUNTIME}.ReservedRule.{},\n\
         \x20           refuseUnreadBody = {},\n\
         \x20           bodies = {bodies},\n\
         \x20       )\n",
        set.refuse_unknown_mandatory,
        rule(set.refuse_reserved, "Refuse", "Read"),
        set.refuse_unread_body,
        name = set.name,
        item = set_val(set.name),
        unknown = rule(set.refuse_unknown_mandatory, "refused", "read past"),
        reserved = rule(set.refuse_reserved, "refused", "read"),
        unread = rule(set.refuse_unread_body, "refused", "read past"),
    )
}

/// What a Kotlin codec whose chains state which entries they admit, or whose
/// document names a set, holds for them (docs/adr/0229).
#[derive(Default)]
pub(super) struct KotlinAdmission {
    /// The methods of the value, after its encode: for each such chain the
    /// entries it holds and the entry each kept identity names.
    pub(super) members: String,
    /// The members of the companion, after the decode: the rules of each such
    /// chain, each set, the read of a participant and whether it shows an
    /// entry of each chain.
    pub(super) companion: String,
}

/// [`KotlinAdmission`] of `m`, empty where no chain of `m` states which
/// entries it admits and its document names no set. `params` are the
/// parameters the decode takes after its cursor, each with a leading `, `, and
/// `args` the same as the arguments that hand them on; `printed` is the plan
/// `m` is printed from where it is (docs/adr/0081 step 4), whose value holds a
/// chain in the class of its bound, its entries sources of their codec, and
/// `l` spells its properties.
pub(super) fn items(
    m: &CodecModel,
    imports: &[super::ImportContext],
    l: &LangCtx,
    params: &str,
    args: &str,
    printed: Option<&EncodePlan<'_>>,
) -> KotlinAdmission {
    let chains = chain_plans(m, imports);
    let sets = set_plans(m, imports, &chains);
    let mut companion: Vec<String> = chains
        .iter()
        .map(|plan| rules_item(&m.name, plan))
        .collect();
    companion.extend(sets.iter().map(|set| set_item(&m.name, set)));
    let mut members = Vec::new();
    if !chains.is_empty() {
        let value = pascal(&m.name);
        companion.push(format!(
            "        /// A participant's read of a frame (docs/adr/0173 decision 5,\n\
             \x20       /// docs/adr/0229): the decode, each chain that states which entries it\n\
             \x20       /// admits judged by `admissionSet`, the document's rules where it is\n\
             \x20       /// `null`, a chain of a body it holds among them. An entry the set refuses\n\
             \x20       /// ends the read with `CodecError.ChainEntryRefused`, and is the answer's\n\
             \x20       /// `refused`.\n\
             \x20       fun decodeAdmitting(cursor: SceCursor{params}, admissionSet: {RUNTIME}.AdmissionSet?): {RUNTIME}.Admitted<{value}> {{\n\
             \x20           val _admission = {RUNTIME}.Admission(admissionSet)\n\
             \x20           val _held = cursor.admission\n\
             \x20           cursor.admission = _admission\n\
             \x20           val _decoded = decode(cursor{args})\n\
             \x20           cursor.admission = _held\n\
             \x20           return {RUNTIME}.Admitted(_decoded, _admission.refused)\n\
             \x20       }}\n"
        ));
        for plan in &chains {
            let (shows, kept) = chain_items(plan, l, printed);
            companion.push(shows);
            members.push(kept);
        }
    }
    KotlinAdmission {
        members: members.join("\n"),
        companion: companion.join("\n"),
    }
}

/// Of one chain ([`items`]): whether a participant's read shows an entry, a
/// function of the companion; and the entries the value holds and the entry
/// each kept identity names, methods of the value.
fn chain_items(
    plan: &ChainPlan<'_, '_>,
    l: &LangCtx,
    printed: Option<&EncodePlan<'_>>,
) -> (String, String) {
    let field = &plan.field.id;
    let carrier = l.codec_field_id(&plan.spans.carrier);
    let rules = rules_val(field);
    let entries = entries_fn(field);
    // A value printed from its plan holds a chain in the class of its bound,
    // its entries sources of their codec; a value of the template holds the
    // list its decode read.
    let (entry, held) = match printed {
        Some(printed) => (
            format!("{}Source", plan.entry.member_type),
            kotlin_source::chain_entries(printed, l, field, "this"),
        ),
        None => {
            let content = format!("this.{}", l.codec_field_id(field));
            let held = if plan.field.present_if.is_some() {
                format!("({content} ?: emptyList())")
            } else {
                content
            };
            (plan.entry.member_type.clone(), held)
        }
    };
    let shows = format!(
        "        /// Whether a participant's read shows `entry`, an entry of the chain\n\
         \x20       /// `{field}`: an identity the chain knows (docs/adr/0199, D3).\n\
         \x20       fun {name}(entry: {entry}): Boolean =\n\
         \x20           {RUNTIME}.chainKnows({rules}, {RUNTIME}.chainIdentity({rules}, entry.{carrier}.toULong()))\n",
        name = shows_fn(field),
    );
    let mut members = format!(
        "    /// The entries of the chain `{field}` the value holds, in the order the\n\
         \x20   /// frame holds them.\n\
         \x20   fun {entries}(): List<{entry}> = {held}\n"
    );
    for kept in &plan.keeps {
        members.push_str(&format!(
            "\n    /// The entry the value keeps in `{keep}` (docs/adr/0180, D6): the last\n\
             \x20   /// entry of the identity {id:#x} the chain `{field}` holds, `null` where it\n\
             \x20   /// holds none.\n\
             \x20   fun {name}(): {entry}? =\n\
             \x20       {entries}().lastOrNull {{ {RUNTIME}.chainIdentity({rules}, it.{carrier}.toULong()) == {id:#x}uL }}\n",
            keep = kept.keep,
            id = kept.id,
            name = kept_fn(&kept.keep),
        ));
    }
    (shows, members)
}
