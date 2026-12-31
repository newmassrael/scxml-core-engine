// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The Go printing of a chain that states which entries it admits and of the
//! admission sets its document names (docs/adr/0229): values and functions of
//! the codec's package for the rules of each chain, the reads of the bodies a
//! codec reads, the sets, the read of a participant, and methods of the value
//! for the entries of each chain and the entry each kept identity names. The
//! walk of the chain judges each entry it reads by the runtime's
//! `codec.CursorAdmit` (`codec/admission.go`), where the read's cursor holds an
//! admission. A Go codec keeps every identity a chain knows under a build
//! feature in every build, as it keeps every arm (docs/adr/0072).

use super::admission_plan::{chain_plans, set_plans, ChainPlan, KnownBody, SetPlan};
use super::{
    chain_identifier_masks, codec_field_local_name, filters, go_source,
    resolve_variant_arm_decoder, ImportContext, LangCtx,
};
use crate::forge::encode_plan::EncodePlan;
use crate::forge::model::CodecModel;
use crate::generator::Language;

/// The PascalCase of a name a Go identifier is spelled from.
fn pascal(name: &str) -> String {
    filters::to_pascal_case(name.to_string())
}

/// The function that answers the rules of the chain `field`:
/// `ChainRules{Field}`.
pub(crate) fn rules_fn(field: &str) -> String {
    format!("ChainRules{}", pascal(field))
}

/// The unexported value the rules of the chain `field` are.
fn rules_var(field: &str) -> String {
    format!("chainRules{}", pascal(field))
}

/// The unexported function that reads the body of an entry of the identity
/// `id`, whole, of the chain `field` by the document's codec, and by the codec
/// of the admission set `set` where it names one.
fn body_read_fn(field: &str, id: u64, set: Option<&str>) -> String {
    let by = set
        .map(|set| format!("By{}", pascal(set)))
        .unwrap_or_default();
    format!("chainBody{}{id:x}{by}", pascal(field))
}

/// The function that answers the admission set `set`: `Admission{Set}`.
pub(crate) fn set_fn(set: &str) -> String {
    format!("Admission{}", pascal(set))
}

/// The unexported value the admission set `set` is.
fn set_var(set: &str) -> String {
    format!("admission{}", pascal(set))
}

/// The read of a participant of the codec `codec`:
/// `Decode{Codec}Admitting`.
pub(crate) fn decode_admitting_fn(codec: &str) -> String {
    format!("Decode{}Admitting", pascal(codec))
}

/// The method that answers the entries of the chain `field` a value holds:
/// `ChainEntries{Field}`.
pub(crate) fn entries_fn(field: &str) -> String {
    format!("ChainEntries{}", pascal(field))
}

/// The function that answers whether a participant's read shows an entry of
/// the chain `field`: `ChainShows{Field}`.
pub(crate) fn shows_fn(field: &str) -> String {
    format!("ChainShows{}", pascal(field))
}

/// The method that answers the entry a value keeps in `keep`: `Kept{Keep}`.
pub(crate) fn kept_fn(keep: &str) -> String {
    format!("Kept{}", pascal(keep))
}

/// The function that reads a body by the codec `body` imports, named `name`,
/// said by `what`.
fn body_read_item(name: &str, body: &KnownBody<'_>, what: &str) -> String {
    format!(
        "// {name} reads the body of an entry of the identity {id:#x} {what}, by\n\
         // {document} (docs/adr/0199, D4): the error its decode refused it with, nil\n\
         // where it read it, the cursor left where it stopped.\n\
         func {name}(cursor *codec.SceCursor) error {{\n\
         \t_, err := {decode}(cursor)\n\
         \treturn err\n\
         }}\n",
        id = body.id,
        document = body.codec.document_name,
        decode = resolve_variant_arm_decoder(body.codec, Language::Go),
    )
}

/// The site of the chain `field` of `codec`, as a Go value.
fn site(codec: &str, field: &str) -> String {
    format!("codec.ChainSite{{Codec: \"{codec}\", Field: \"{field}\"}}")
}

/// The rules of the chain of `plan`, a value of the package of `codec` and
/// the function that answers it.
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
                .map(|body| body_read_fn(field, body.id, None))
                .unwrap_or_else(|| "nil".to_string());
            format!(
                "\t\t{{ID: {:#x}, RefuseRepeat: {}, Body: {read}}},\n",
                known.id, known.refuse
            )
        })
        .collect();
    let (reserved_mask, reserved_bits) = plan.reserved_mask_bits();
    format!(
        "// {var} is the rules of the chain `{field}` (docs/adr/0199): the identities\n\
         // it knows, whole and ascending, each the read of its body where a codec of\n\
         // the document reads it; the range of the carrier `{carrier}` an identity\n\
         // is read off, the bit that marks an entry mandatory, the value it reserves\n\
         // and the byte a body starts at.\n\
         var {var} = codec.ChainRules{{\n\
         \tSite: {site},\n\
         \tKnown: []codec.KnownIdentity{{\n\
         {known}\t}},\n\
         \tIDShift: {id_shift},\n\
         \tIDMask: {id_mask:#x},\n\
         \tMandatoryMask: {mandatory_mask:#x},\n\
         \tReservedMask: {reserved_mask:#x},\n\
         \tReservedBits: {reserved_bits:#x},\n\
         {refuse_reserved}\
         \tBodyAt: {body_at},\n\
         }}\n\
         \n\
         // {name} answers the rules of the chain `{field}`.\n\
         func {name}() *codec.ChainRules {{\n\
         \treturn &{var}\n\
         }}\n",
        var = rules_var(field),
        name = rules_fn(field),
        carrier = plan.spans.carrier,
        site = site(codec, field),
        id_shift = plan.spans.id_shift,
        // The zero value of the field says the chain's own rule reads it.
        refuse_reserved = if plan.refuses_reserved() {
            "\tRefuseReserved: true,\n"
        } else {
            ""
        },
        id_mask = plan.spans.id_mask,
        mandatory_mask = plan.mandatory_mask(),
        body_at = plan.body_at(),
    )
}

/// The admission set `set` of the document of `codec`, a value of its
/// package and the function that answers it, after the read of each body it
/// reads by a codec of its own.
fn set_item(codec: &str, set: &SetPlan<'_, '_>) -> String {
    let mut reads = String::new();
    let mut bodies = String::new();
    for body in &set.bodies {
        let name = body_read_fn(body.chain, body.body.id, Some(set.name));
        reads.push_str(&body_read_item(
            &name,
            &body.body,
            &format!(
                "the chain `{}` knows, in the admission set `{}`",
                body.chain, set.name
            ),
        ));
        reads.push('\n');
        bodies.push_str(&format!(
            "\t\t{{Site: {site}, ID: {id:#x}, Codec: \"{document}\", Read: {name}}},\n",
            site = site(codec, body.chain),
            id = body.body.id,
            document = body.body.codec.document_name,
        ));
    }
    let rule = |refuse: bool, refused: &'static str, otherwise: &'static str| {
        if refuse {
            refused
        } else {
            otherwise
        }
    };
    let bodies = if bodies.is_empty() {
        "nil".to_string()
    } else {
        format!("[]codec.SetBody{{\n{bodies}\t}}")
    };
    format!(
        "{reads}// {var} is the admission set `{name}` of the document (docs/adr/0199,\n\
         // D1): an unknown mandatory entry {unknown}, the reserved value {reserved},\n\
         // the bytes a known body leaves unread {unread}.\n\
         var {var} = codec.AdmissionSet{{\n\
         \tRefuseUnknownMandatory: {},\n\
         \tReserved: {},\n\
         \tRefuseUnreadBody: {},\n\
         \tBodies: {bodies},\n\
         }}\n\
         \n\
         // {item} answers the admission set `{name}` of the document.\n\
         func {item}() *codec.AdmissionSet {{\n\
         \treturn &{var}\n\
         }}\n",
        set.refuse_unknown_mandatory,
        rule(
            set.refuse_reserved,
            "codec.ReservedRefuse",
            "codec.ReservedRead"
        ),
        set.refuse_unread_body,
        name = set.name,
        var = set_var(set.name),
        item = set_fn(set.name),
        unknown = rule(set.refuse_unknown_mandatory, "refused", "read past"),
        reserved = rule(set.refuse_reserved, "refused", "read"),
        unread = rule(set.refuse_unread_body, "refused", "read past"),
    )
}

/// What the Go package of `m` declares after its decode for the chains of `m`
/// that state which entries they admit and the sets its document names
/// (docs/adr/0229): the read of each body a codec of the document reads, the
/// rules of each chain, each set, the read of a participant, and for each such
/// chain the entries a value holds, whether a participant's read shows an
/// entry, and the entry each kept identity names. `params` are the parameters
/// the decode takes after its cursor, each with a leading `, `, and `args` the
/// same as the arguments that hand them on; `printed` is the plan of a value
/// printed from it (docs/adr/0081 step 4), which holds a chain as a list of its
/// entries' sources, behind a method or in an arm of a gate group. Empty where
/// no chain of `m` states one and its document names no set.
pub(super) fn items(
    m: &CodecModel,
    printed: Option<&EncodePlan<'_>>,
    l: &LangCtx,
    imports: &[ImportContext],
    params: &str,
    args: &str,
) -> String {
    let chains = chain_plans(m, imports);
    let sets = set_plans(m, imports, &chains);
    let mut out = Vec::new();
    for plan in &chains {
        for body in &plan.bodies {
            out.push(body_read_item(
                &body_read_fn(&plan.field.id, body.id, None),
                body,
                &format!("the chain `{}` knows", plan.field.id),
            ));
        }
        out.push(rules_item(&m.name, plan));
    }
    out.extend(sets.iter().map(|set| set_item(&m.name, set)));
    if !chains.is_empty() {
        let value = pascal(&m.name);
        out.push(format!(
            "// {name} is a participant's read of a frame (docs/adr/0173 decision 5,\n\
             // docs/adr/0229): the decode, each chain that states which entries it\n\
             // admits judged by admissionSet, the document's rules where it is nil, a\n\
             // chain of a body it holds among them. An entry the set refuses ends the\n\
             // read with codec.ErrChainEntryRefused, and is written to *refusedEntry\n\
             // where it is not nil.\n\
             func {name}(cursor *codec.SceCursor{params}, admissionSet *codec.AdmissionSet, refusedEntry *codec.RefusedEntry) (*{value}, error) {{\n\
             \t_admission := codec.NewAdmission(admissionSet)\n\
             \t_held := cursor.Admission()\n\
             \tcursor.SetAdmission(_admission)\n\
             \t_value, _err := Decode{value}(cursor{args})\n\
             \tcursor.SetAdmission(_held)\n\
             \tif _refused, _ok := _admission.Refused(); _ok && refusedEntry != nil {{\n\
             \t\t*refusedEntry = _refused\n\
             \t}}\n\
             \treturn _value, _err\n\
             }}\n",
            name = decode_admitting_fn(&m.name),
        ));
    }
    let masks = chain_identifier_masks(m, imports);
    for plan in &chains {
        let read = printed.map(|printed| {
            go_source::chain_read(printed, imports, l, &pascal(&m.name), plan.field)
        });
        out.push(chain_items(
            m,
            plan,
            read.as_deref(),
            masks.reads_accessor(&plan.field.id),
        ));
    }
    out.join("\n")
}

/// The items of one chain of `m` ([`items`]); `read` the statements that read
/// the list a value printed from its plan holds the chain in
/// ([`go_source::chain_read`]), `None` for a value of the template; and
/// `accessor` whether an entry presents its elements through methods.
fn chain_items(
    m: &CodecModel,
    plan: &ChainPlan<'_, '_>,
    read: Option<&str>,
    accessor: bool,
) -> String {
    let field = &plan.field.id;
    let value = pascal(&m.name);
    let call = if accessor { "()" } else { "" };
    let carrier = format!(
        "{}{call}",
        codec_field_local_name(&plan.spans.carrier, Language::Go)
    );
    let rules = rules_fn(field);
    let entries = entries_fn(field);
    // A value printed from its plan holds a chain as a list of its entries'
    // sources, each a pointer to the entry its decode read; a value of the
    // template holds it as a slice of the entries in a field of its own,
    // whatever decides it, whose places the entries are answered by.
    let (entry, collect) = if let Some(list) = read {
        let entry = format!("{}Source", plan.entry.member_type);
        (
            entry.clone(),
            format!(
                "{list}\
                 \t_entries := make([]{entry}, 0, _chain.Len())\n\
                 \tfor _entry := range _chain.All() {{\n\
                 \t\t_entries = append(_entries, _entry)\n\
                 \t}}\n\
                 \treturn _entries\n"
            ),
        )
    } else {
        let member = codec_field_local_name(field, Language::Go);
        let list = if plan.field.present_if.is_some() {
            format!(
                "\t_chain, _ok := s.{member}.Get()\n\
                 \tif !_ok {{\n\
                 \t\treturn nil\n\
                 \t}}\n"
            )
        } else {
            format!("\t_chain := s.{member}\n")
        };
        let entry = format!("*{}", plan.entry.member_type);
        (
            entry.clone(),
            format!(
                "{list}\
                 \t_entries := make([]{entry}, len(_chain))\n\
                 \tfor _i := range _chain {{\n\
                 \t\t_entries[_i] = &_chain[_i]\n\
                 \t}}\n\
                 \treturn _entries\n"
            ),
        )
    };
    let mut out = format!(
        "// {entries} answers the entries of the chain `{field}` the value holds, in\n\
         // the order the frame holds them.\n\
         func (s *{value}) {entries}() []{entry} {{\n\
         {collect}}}\n\
         \n\
         // {shows} answers whether a participant's read shows entry, an entry of\n\
         // the chain `{field}`: an identity the chain knows (docs/adr/0199, D3).\n\
         func {shows}(entry {entry}) bool {{\n\
         \t_rules := {rules}()\n\
         \treturn codec.ChainKnows(_rules, codec.ChainIdentity(_rules, uint64(entry.{carrier})))\n\
         }}\n",
        shows = shows_fn(field),
    );
    for kept in &plan.keeps {
        out.push_str(&format!(
            "\n// {name} answers the entry the value keeps in `{keep}` (docs/adr/0180, D6):\n\
             // the last entry of the identity {id:#x} the chain `{field}` holds, nil where\n\
             // it holds none.\n\
             func (s *{value}) {name}() {entry} {{\n\
             \tvar _kept {entry}\n\
             \tfor _, _entry := range s.{entries}() {{\n\
             \t\tif codec.ChainIdentity({rules}(), uint64(_entry.{carrier})) == {id:#x} {{\n\
             \t\t\t_kept = _entry\n\
             \t\t}}\n\
             \t}}\n\
             \treturn _kept\n\
             }}\n",
            keep = kept.keep,
            id = kept.id,
            name = kept_fn(&kept.keep),
        ));
    }
    out
}
