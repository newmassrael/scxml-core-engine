// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The C11 printing of a chain that states which entries it admits and of the
//! admission sets its document names (docs/adr/0229): the rules of each chain
//! and the reads of the bodies a codec reads, each a function of the codec's
//! header, the sets, the read of a participant, and the entry each kept
//! identity's member names. The walk of the chain judges each entry it reads by
//! the runtime's `sce_forge_cursor_admit` (`sce/c/forge/codec.h`), where the
//! read's cursor holds an admission.

use super::admission_plan::{chain_plans, set_plans, ChainPlan, KnownBody, SetPlan};
use super::{c11_codec_prefix, c_feature_macro, codec_field_local_name, filters, ImportContext};
use crate::forge::model::{CodecField, CodecModel};
use crate::generator::Language;

/// What the C11 walk of a chain that states which entries it admits judges
/// each entry by ([`chain_admit`]).
pub(super) struct C11ChainAdmit {
    /// The function that answers the chain's rules.
    rules: String,
    /// The member of an entry that holds the carrier its identity is read off.
    carrier: String,
}

impl C11ChainAdmit {
    /// The declarations before the walk's loop: the known identities the
    /// chain has read and the place of the next entry, each followed by a
    /// newline and `indent`.
    pub(super) fn decls(&self, indent: &str) -> String {
        format!("uint64_t _seen = 0u;\n{indent}size_t _place = 0u;\n{indent}")
    }

    /// The statement, before an entry is read, that notes where it starts.
    pub(super) fn mark_line(&self) -> String {
        "const size_t _from = cursor->pos;".to_string()
    }

    /// The statements, after the entry `entry` is read, that judge it where
    /// the read is a participant's, and refuse the frame with it.
    pub(super) fn judge_lines(&self, entry: &str) -> Vec<String> {
        vec![
            format!(
                "const sce_forge_codec_status_t _admit = sce_forge_cursor_admit(cursor, {}(), \
                 (uint64_t)({entry}.{}), _from, _place++, &_seen);",
                self.rules, self.carrier
            ),
            "if (_admit != SCE_FORGE_CODEC_OK) return _admit;".to_string(),
        ]
    }
}

/// What the C11 walk of the chain `f` of `m` judges its entries by, or
/// `None` where it states no admission.
pub(super) fn chain_admit(
    m: &CodecModel,
    f: &CodecField,
    imports: &[ImportContext],
) -> Option<C11ChainAdmit> {
    let plan = super::admission_plan::chain_plan(f, imports)?;
    Some(C11ChainAdmit {
        rules: rules_fn(&m.name, &f.id),
        carrier: codec_field_local_name(&plan.spans.carrier, Language::C11),
    })
}

/// The snake case of a name a C11 symbol is spelled from.
fn snake(name: &str) -> String {
    filters::to_snake_case(name.to_string())
}

/// The function that answers the rules of the chain `field` of the codec
/// `codec`: `{codec}_{field}_rules`.
pub(crate) fn rules_fn(codec: &str, field: &str) -> String {
    format!("{}_{}_rules", c11_codec_prefix(codec), snake(field))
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

/// The function that answers the entries of the chain `field` a value of
/// `codec` holds: `{codec}_{field}_entries`.
pub(crate) fn entries_fn(codec: &str, field: &str) -> String {
    format!("{}_{}_entries", c11_codec_prefix(codec), snake(field))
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

/// `text` under the build feature `feature` (docs/adr/0199, D3): between the
/// `#if` of its macro and its `#endif`, or as it is where every build holds
/// it.
fn under_feature(feature: Option<&str>, text: &str) -> String {
    match feature {
        Some(feature) => format!("#if {}\n{text}#endif\n", c_feature_macro(feature)),
        None => text.to_string(),
    }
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
            under_feature(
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
          * entry mandatory, the value it reserves and the byte a body starts at. */\n\
         static inline const sce_forge_chain_rules_t *{name}(void) {{\n    \
             static const sce_forge_known_t known[] = {{\n\
         {known}        {{UINT64_MAX, false, NULL}},\n    \
             }};\n    \
             static const sce_forge_chain_rules_t rules = {{\n        \
                 {{\"{codec}\", \"{field}\"}},\n        \
                 known,\n        \
                 (sizeof known / sizeof known[0]) - 1u,\n        \
                 {id_shift}u,\n        \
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
        id_shift = plan.spans.id_shift,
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
            "        {{{{\"{codec}\", \"{chain}\"}}, {id:#x}u, \"{document}\", {name}}},\n",
            chain = body.chain,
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
        set.refuse_reserved,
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
/// (docs/adr/0229): the read of each body a codec of the document reads, the
/// rules of each chain and each set. Empty where it states none.
pub(super) fn items(m: &CodecModel, imports: &[ImportContext]) -> String {
    let chains = chain_plans(m, imports);
    let sets = set_plans(m, imports, &chains);
    let mut out = Vec::new();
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
/// participant, and for each such chain the type of its entries, the entries a
/// value holds, whether a participant's read shows an entry, and the entry each
/// kept identity's member names. `params` are the parameters the decode takes
/// after its value, each with a leading `, `, and `args` the same as the
/// arguments that hand them on. Empty where no chain of `m` states one.
pub(super) fn entry_points(
    m: &CodecModel,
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
        out.push(chain_entry_points(m, plan, &value));
    }
    out.join("\n")
}

/// The entry points of one chain of `m` ([`entry_points`]), `value` the type
/// of a value of `m`.
fn chain_entry_points(m: &CodecModel, plan: &ChainPlan<'_, '_>, value: &str) -> String {
    let field = &plan.field.id;
    let member = snake(field);
    let entry = entry_type(&m.name, field);
    let carrier = codec_field_local_name(&plan.spans.carrier, Language::C11);
    let rules = rules_fn(&m.name, field);
    let entries = entries_fn(&m.name, field);
    let (len, data) = if plan.field.present_if.is_some() {
        (
            format!("self->{member}.present ? self->{member}.value.len : 0u"),
            format!("self->{member}.value.data"),
        )
    } else {
        (format!("self->{member}_len"), format!("self->{member}"))
    };
    let mut out = format!(
        "/* An entry of the chain `{field}`. */\n\
         typedef {entry_codec} {entry};\n\
         \n\
         /* The entries of the chain `{field}` the value holds, `*len` of them. */\n\
         static inline const {entry} *{entries}(const {value} *self, size_t *len) {{\n    \
             *len = {len};\n    \
             return {data};\n\
         }}\n\
         \n\
         /* Whether a participant's read shows `entry`, an entry of the chain\n \
          * `{field}`: an identity this build of the chain knows (docs/adr/0199, D3). */\n\
         static inline bool {shows}(const {entry} *entry) {{\n    \
             const sce_forge_chain_rules_t *rules = {rules}();\n    \
             return sce_forge_chain_knows(rules, sce_forge_chain_identity(rules, (uint64_t)(entry->{carrier})));\n\
         }}\n",
        entry_codec = plan.entry.member_type,
        shows = shows_fn(&m.name, field),
    );
    for kept in &plan.keeps {
        let body = format!(
            "    size_t len = 0u;\n    \
             const {entry} *entries = {entries}(self, &len);\n    \
             const {entry} *kept = NULL;\n    \
             for (size_t i = 0u; i < len; ++i) {{\n        \
                 if (sce_forge_chain_identity({rules}(), (uint64_t)(entries[i].{carrier})) == {id:#x}u) {{\n            \
                     kept = &entries[i];\n        \
                 }}\n    \
             }}\n    \
             return kept;\n",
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

/// The macro of each build feature an identity a chain of `m` knows is known
/// under (docs/adr/0199, D3), which the header defines to 1 where the build
/// does not.
pub(super) fn feature_macros(m: &CodecModel) -> impl Iterator<Item = String> + '_ {
    m.fields.iter().flat_map(|f| match &f.bit_size {
        crate::forge::model::BitSize::TlvChain {
            admission: Some(admission),
            ..
        } => admission
            .known
            .iter()
            .filter_map(|known| known.feature.as_deref().map(c_feature_macro))
            .collect::<Vec<_>>(),
        _ => Vec::new(),
    })
}
