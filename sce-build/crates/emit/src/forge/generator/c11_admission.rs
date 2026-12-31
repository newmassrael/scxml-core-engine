// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The C11 printing of a chain that states which entries it admits and of the
//! admission sets its document names (docs/adr/0229): the site of each chain, a
//! constant (docs/adr/0225, D7, sixteenth amendment), the rules of each chain
//! and the reads of the bodies a codec reads, each a function of the codec's
//! header, the sets, the read of a participant, and the entry each kept
//! identity's member names. The walk of the chain judges each entry it reads by
//! the runtime's `sce_forge_cursor_admit` (`sce/c/forge/codec.h`), where the
//! read's cursor holds an admission.

use super::admission_plan::{
    chain_plans, set_plans, under_c_feature, ChainPlan, KnownBody, SetPlan,
};
use super::c11_source::{held_entries, HeldEntries};
use super::{
    c11_codec_prefix, c_feature_macro, codec_field_local_name, filters, ImportContext, LangCtx,
};
use crate::forge::chain_site;
use crate::forge::encode_plan::EncodePlan;
use crate::forge::model::CodecModel;
use crate::generator::Language;

/// The snake case of a name a C11 symbol is spelled from.
fn snake(name: &str) -> String {
    filters::to_snake_case(name.to_string())
}

/// The function that answers the rules of the chain `field` of the codec
/// `codec`: `{codec}_{field}_rules`.
pub(crate) fn rules_fn(codec: &str, field: &str) -> String {
    format!("{}_{}_rules", c11_codec_prefix(codec), snake(field))
}

/// The constant the header of the codec `codec` names the site of its chain
/// `field` by (docs/adr/0225, D7, sixteenth amendment):
/// `{CODEC}_{FIELD}_SITE`.
pub(crate) fn site_macro(codec: &str, field: &str) -> String {
    format!("{}_{}_SITE", c11_codec_prefix(codec), snake(field)).to_uppercase()
}

/// The function that answers the names the site of a chain of `codec` stands
/// for: `{codec}_chain_site_name`.
pub(crate) fn site_name_fn(codec: &str) -> String {
    format!("{}_chain_site_name", c11_codec_prefix(codec))
}

/// The function that reads the body of an entry of the identity `id`, whole,
/// of the chain `field` of `codec` by the document's codec, and by the codec
/// of the admission set `set` where it names one.
fn body_read_fn(codec: &str, field: &str, id: u64, set: Option<&str>) -> String {
    let by = set
        .map(|set| format!("_by_{}", snake(set)))
        .unwrap_or_default();
    format!(
        "{}_{}_body_{id:x}{by}",
        c11_codec_prefix(codec),
        snake(field)
    )
}

/// The function that answers the admission set `set` of the document of
/// `codec`: `{codec}_admission_{set}`.
pub(crate) fn set_fn(codec: &str, set: &str) -> String {
    format!("{}_admission_{}", c11_codec_prefix(codec), snake(set))
}

/// The read of a participant of `codec`: `{codec}_decode_admitting`.
pub(crate) fn decode_admitting_fn(codec: &str) -> String {
    format!("{}_decode_admitting", c11_codec_prefix(codec))
}

/// The type of an entry of the chain `field` of `codec`:
/// `{codec}_{field}_entry_t`.
pub(crate) fn entry_type(codec: &str, field: &str) -> String {
    format!("{}_{}_entry_t", c11_codec_prefix(codec), snake(field))
}

/// The function that answers how many entries of the chain `field` a value of
/// `codec` holds: `{codec}_{field}_entry_count`.
pub(crate) fn entry_count_fn(codec: &str, field: &str) -> String {
    format!("{}_{}_entry_count", c11_codec_prefix(codec), snake(field))
}

/// The function that answers the entry of the chain `field` a value of `codec`
/// holds at a place: `{codec}_{field}_entry_at`.
pub(crate) fn entry_at_fn(codec: &str, field: &str) -> String {
    format!("{}_{}_entry_at", c11_codec_prefix(codec), snake(field))
}

/// The function that answers whether a participant's read shows an entry of
/// the chain `field` of `codec`: `{codec}_{field}_shows`.
pub(crate) fn shows_fn(codec: &str, field: &str) -> String {
    format!("{}_{}_shows", c11_codec_prefix(codec), snake(field))
}

/// The function that answers the entry a value of `codec` keeps in `keep`:
/// `{codec}_kept_{keep}`.
pub(crate) fn kept_fn(codec: &str, keep: &str) -> String {
    format!("{}_kept_{}", c11_codec_prefix(codec), snake(keep))
}

/// The function that reads a body by the codec `body` imports, named `name`,
/// said by `what`.
fn body_read_item(name: &str, body: &KnownBody<'_>, what: &str) -> String {
    let prefix = c11_codec_prefix(&body.codec.document_name);
    format!(
        "/* The read of the body of an entry of the identity {id:#x} {what}, by\n \
          * `{document}` (docs/adr/0199, D4): the status its decode answers, the\n \
          * cursor left where it stopped. */\n\
         static inline sce_forge_codec_status_t {name}(sce_forge_cursor_t *cursor) {{\n    \
             {ty} _body;\n    \
             return {prefix}_decode(cursor, &_body);\n\
         }}\n",
        id = body.id,
        document = body.codec.document_name,
        ty = body.codec.member_type,
    )
}

/// The constant of the site of the chain of `plan`, a chain of `codec`: its
/// number, cast to the runtime's type, which a `switch` takes as a label.
fn site_item(codec: &str, plan: &ChainPlan<'_, '_>) -> String {
    let field = &plan.field.id;
    format!(
        "/* The site of the chain `{field}`, a number of its set, by which a caller\n \
          * names the chain of a refused entry (docs/adr/0199, D6; docs/adr/0225, D7,\n \
          * sixteenth amendment). */\n\
         #define {name} ((sce_forge_chain_site_t){number}u)\n",
        name = site_macro(codec, field),
        number = chain_site::literal(chain_site::number(codec, field)),
    )
}

/// The function of the header of `codec` that answers the names the site of
/// each of its `chains` stands for. A comparison for each: a header holds the
/// few chains of one codec, and an image that calls it nowhere holds no name.
fn site_name_item(codec: &str, chains: &[ChainPlan<'_, '_>]) -> String {
    let answers: String = chains
        .iter()
        .map(|plan| {
            let field = &plan.field.id;
            format!(
                "    if (site == {site}) {{\n        \
                     name->codec = \"{codec}\";\n        \
                     name->field = \"{field}\";\n        \
                     return true;\n    \
                 }}\n",
                site = site_macro(codec, field),
            )
        })
        .collect();
    format!(
        "/* The names the chain `site` stands for, written to `*name` where it is a\n \
          * chain of this codec; whether it is (docs/adr/0225, D7, sixteenth\n \
          * amendment). */\n\
         static inline bool {name}(sce_forge_chain_site_t site, sce_forge_chain_site_name_t *name) {{\n\
         {answers}    \
             return false;\n\
         }}\n",
        name = site_name_fn(codec),
    )
}

/// The rules of the chain of `plan`, a function of the header of `codec`.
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
                .map(|body| body_read_fn(codec, field, body.id, None))
                .unwrap_or_else(|| "NULL".to_string());
            under_c_feature(
                known.feature.as_deref(),
                &format!(
                    "        {{{:#x}u, {}, {read}}},\n",
                    known.id,
                    if known.refuse { "true" } else { "false" }
                ),
            )
        })
        .collect();
    let (reserved_mask, reserved_bits) = plan.reserved_mask_bits();
    format!(
        "/* The rules of the chain `{field}` (docs/adr/0199): the identities it\n \
          * knows, whole and ascending, each the read of its body where a codec of\n \
          * the document reads it, ended by an entry of no identity; the range of\n \
          * the carrier `{carrier}` an identity is read off, the bit that marks an\n \
          * entry mandatory, the value it reserves, whether its own document refuses\n \
          * that value, and the byte a body starts at. */\n\
         static inline const sce_forge_chain_rules_t *{name}(void) {{\n    \
             static const sce_forge_known_t known[] = {{\n\
         {known}        {{UINT64_MAX, false, NULL}},\n    \
             }};\n    \
             static const sce_forge_chain_rules_t rules = {{\n        \
                 {site},\n        \
                 {id_shift}u,\n        \
                 {refuse_reserved},\n        \
                 known,\n        \
                 (sizeof known / sizeof known[0]) - 1u,\n        \
                 {id_mask:#x}u,\n        \
                 {mandatory_mask:#x}u,\n        \
                 {reserved_mask:#x}u,\n        \
                 {reserved_bits:#x}u,\n        \
                 {body_at}u,\n    \
             }};\n    \
             return &rules;\n\
         }}\n",
        carrier = plan.spans.carrier,
        name = rules_fn(codec, field),
        site = site_macro(codec, field),
        id_shift = plan.spans.id_shift,
        refuse_reserved = plan.refuses_reserved(),
        id_mask = plan.spans.id_mask,
        mandatory_mask = plan.mandatory_mask(),
        body_at = plan.body_at(),
    )
}

/// The admission set `set` of the document of `codec`, a function of its
/// header, after the read of each body it reads by a codec of its own.
fn set_item(codec: &str, set: &SetPlan<'_, '_>) -> String {
    let mut reads = String::new();
    let mut bodies = String::new();
    for body in &set.bodies {
        let name = body_read_fn(codec, body.chain, body.body.id, Some(set.name));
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
            "        {{{site}, {id:#x}u, \"{document}\", {name}}},\n",
            site = site_macro(codec, body.chain),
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
    let (table, list, len) = if bodies.is_empty() {
        (String::new(), "NULL".to_string(), "0u".to_string())
    } else {
        (
            format!("    static const sce_forge_set_body_t bodies[] = {{\n{bodies}    }};\n"),
            "bodies".to_string(),
            "sizeof bodies / sizeof bodies[0]".to_string(),
        )
    };
    format!(
        "{reads}/* The admission set `{name}` of the document (docs/adr/0199, D1): an\n \
          * unknown mandatory entry {unknown}, the reserved value {reserved}, the\n \
          * bytes a known body leaves unread {unread}. */\n\
         static inline const sce_forge_admission_set_t *{item}(void) {{\n\
         {table}    \
             static const sce_forge_admission_set_t set = {{{}, {}, {}, {list}, {len}}};\n    \
             return &set;\n\
         }}\n",
        set.refuse_unknown_mandatory,
        rule(
            set.refuse_reserved,
            "SCE_FORGE_RESERVED_REFUSE",
            "SCE_FORGE_RESERVED_READ"
        ),
        set.refuse_unread_body,
        name = set.name,
        item = set_fn(codec, set.name),
        unknown = rule(set.refuse_unknown_mandatory, "refused", "read past"),
        reserved = rule(set.refuse_reserved, "refused", "read"),
        unread = rule(set.refuse_unread_body, "refused", "read past"),
    )
}

/// What a C11 header of `m` declares before its decode for the chains of
/// `m` that state which entries they admit and the sets its document names
/// (docs/adr/0229): the site of each chain, the function that answers the names
/// the sites stand for, the read of each body a codec of the document reads,
/// the rules of each chain and each set. Empty where it states none.
pub(super) fn items(m: &CodecModel, imports: &[ImportContext]) -> String {
    let chains = chain_plans(m, imports);
    let sets = set_plans(m, imports, &chains);
    let mut out: Vec<String> = chains.iter().map(|plan| site_item(&m.name, plan)).collect();
    if !chains.is_empty() {
        out.push(site_name_item(&m.name, &chains));
    }
    for plan in &chains {
        for body in &plan.bodies {
            out.push(body_read_item(
                &body_read_fn(&m.name, &plan.field.id, body.id, None),
                body,
                &format!("the chain `{}` knows", plan.field.id),
            ));
        }
        out.push(rules_item(&m.name, plan));
    }
    out.extend(sets.iter().map(|set| set_item(&m.name, set)));
    out.join("\n")
}

/// The declarations of a C11 header of `m` after its decode for the chains
/// of `m` that state which entries they admit (docs/adr/0229): the read of a
/// participant, and for each such chain the type of its entries, how many a
/// value holds and the one at a place, whether a participant's read shows an
/// entry, and the entry each kept identity's member names. `printed` is the
/// plan of a codec printed from it, which says where a value holds a chain
/// ([`held_entries`]). `params` are the parameters the decode takes after its
/// value, each with a leading `, `, and `args` the same as the arguments that
/// hand them on. Empty where no chain of `m` states one.
pub(super) fn entry_points(
    m: &CodecModel,
    printed: Option<&EncodePlan<'_>>,
    l: &LangCtx,
    imports: &[ImportContext],
    params: &str,
    args: &str,
) -> String {
    let chains = chain_plans(m, imports);
    if chains.is_empty() {
        return String::new();
    }
    let prefix = c11_codec_prefix(&m.name);
    let value = format!("{prefix}_t");
    let mut out = vec![format!(
        "/* A participant's read of a frame (docs/adr/0173 decision 5, docs/adr/0229):\n \
          * the decode, each chain that states which entries it admits judged by\n \
          * `set`, the document's rules where it is NULL, a chain of a body it holds\n \
          * among them. An entry the set refuses ends the read with\n \
          * SCE_FORGE_CODEC_CHAIN_ENTRY_REFUSED, and is written to `*refused` where\n \
          * it is not NULL. */\n\
         static inline sce_forge_codec_status_t {name}(sce_forge_cursor_t *cursor, {value} *out{params},\n    \
             const sce_forge_admission_set_t *set, sce_forge_refused_entry_t *refused) {{\n    \
             sce_forge_admission_t _admission = sce_forge_admission_init(set);\n    \
             struct sce_forge_admission *const _held = cursor->admission;\n    \
             cursor->admission = &_admission;\n    \
             const sce_forge_codec_status_t _st = {prefix}_decode(cursor, out{args});\n    \
             cursor->admission = _held;\n    \
             if (_admission.refused_any && refused != NULL) {{\n        \
                 *refused = _admission.refused;\n    \
             }}\n    \
             return _st;\n\
         }}\n",
        name = decode_admitting_fn(&m.name),
    )];
    for plan in &chains {
        let held = held_entries(printed, l, imports, &prefix, plan.field);
        out.push(chain_entry_points(m, plan, &held, &value));
    }
    out.join("\n")
}

/// The body of the function that answers how many entries of a chain a value
/// holds in the places `held`: the count of the place that holds them, the
/// entry held as its place counted with the others, and none where none does.
fn count_body(held: &[HeldEntries]) -> String {
    each_place(held, "0u", |at| {
        let named = if at.named.is_some() { " + 1u" } else { "" };
        format!("return {}{named};\n", at.len)
    })
}

/// The body of the function that answers the entry at the place `at` of a
/// chain a value holds in the places `held`, of the type `entry`: the entry of
/// the list of the place that holds the chain, the one held as its place where
/// `at` is that place, and `NULL` past the last.
fn at_body(held: &[HeldEntries], entry: &str) -> String {
    each_place(held, "NULL", |place| {
        let (len, data) = (&place.len, &place.data);
        match &place.named {
            None => format!("return at < {len} ? &{data}[at] : NULL;\n"),
            Some(named) => format!(
                "static const {entry} named = {};\n\
                 const size_t place = {};\n\
                 if (at == place) {{\n    \
                     return &named;\n\
                 }}\n\
                 const size_t other = at < place ? at : at - 1u;\n\
                 return other < {len} ? &{data}[other] : NULL;\n",
                named.entry, named.place
            ),
        }
    })
}

/// A function's body that runs what `read` answers for the one of the places
/// `held` a value holds a chain in, and answers `none` where it holds the
/// chain in none.
fn each_place(held: &[HeldEntries], none: &str, read: impl Fn(&HeldEntries) -> String) -> String {
    let indented = |text: &str, by: &str| -> String {
        text.lines().map(|line| format!("{by}{line}\n")).collect()
    };
    let mut out = String::new();
    for place in held {
        match &place.test {
            None => return out + &indented(&read(place), "    "),
            Some(test) => out.push_str(&format!(
                "    if ({test}) {{\n{}    }}\n",
                indented(&read(place), "        ")
            )),
        }
    }
    out + &format!("    return {none};\n")
}

/// The entry points of one chain of `m` ([`entry_points`]), whose entries a
/// value of `m`, of the type `value`, holds in the places `held`.
fn chain_entry_points(
    m: &CodecModel,
    plan: &ChainPlan<'_, '_>,
    held: &[HeldEntries],
    value: &str,
) -> String {
    let field = &plan.field.id;
    let entry = entry_type(&m.name, field);
    let carrier = codec_field_local_name(&plan.spans.carrier, Language::C11);
    let rules = rules_fn(&m.name, field);
    let count = entry_count_fn(&m.name, field);
    let entry_at = entry_at_fn(&m.name, field);
    let made = if held.iter().any(|place| place.named.is_some()) {
        " The entry whose identifier is all it\n \
          * is, which a value holds as its place (docs/adr/0065 §6 R6a), is made here,\n \
          * the flag that ends the chain clear in it."
    } else {
        ""
    };
    let mut out = format!(
        "/* An entry of the chain `{field}`. */\n\
         typedef {entry_codec} {entry};\n\
         \n\
         /* How many entries of the chain `{field}` the value holds. */\n\
         static inline size_t {count}(const {value} *self) {{\n\
         {count_body}}}\n\
         \n\
         /* The entry at `at` of the chain `{field}` the value holds, in the order the\n \
          * frame holds them, NULL past the last.{made} */\n\
         static inline const {entry} *{entry_at}(const {value} *self, size_t at) {{\n\
         {at_body}}}\n\
         \n\
         /* Whether a participant's read shows `entry`, an entry of the chain\n \
          * `{field}`: an identity this build of the chain knows (docs/adr/0199, D3). */\n\
         static inline bool {shows}(const {entry} *entry) {{\n    \
             const sce_forge_chain_rules_t *rules = {rules}();\n    \
             return sce_forge_chain_knows(rules, sce_forge_chain_identity(rules, (uint64_t)(entry->{carrier})));\n\
         }}\n",
        entry_codec = plan.entry.member_type,
        shows = shows_fn(&m.name, field),
        count_body = count_body(held),
        at_body = at_body(held, &entry),
    );
    for kept in &plan.keeps {
        let body = format!(
            "    for (size_t at = {count}(self); at > 0u; --at) {{\n        \
                 const {entry} *entry = {entry_at}(self, at - 1u);\n        \
                 if (entry != NULL && sce_forge_chain_identity({rules}(), (uint64_t)(entry->{carrier})) == {id:#x}u) {{\n            \
                     return entry;\n        \
                 }}\n    \
             }}\n    \
             return NULL;\n",
            id = kept.id,
        );
        let body = match &kept.feature {
            Some(feature) => format!(
                "#if {}\n{body}#else\n    (void)self;\n    return NULL;\n#endif\n",
                c_feature_macro(feature)
            ),
            None => body,
        };
        out.push_str(&format!(
            "\n/* The entry the value keeps in `{keep}` (docs/adr/0180, D6): the last entry of\n \
              * the identity {id:#x} the chain `{field}` holds, NULL where it holds none or\n \
              * where this build does not know the identity. */\n\
             static inline const {entry} *{name}(const {value} *self) {{\n\
             {body}}}\n",
            keep = kept.keep,
            id = kept.id,
            name = kept_fn(&m.name, &kept.keep),
        ));
    }
    out
}
