// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The C++ printing of a chain that states which entries it admits and of the
//! admission sets its document names (docs/adr/0229): members of the codec's
//! struct for the site of each chain, a constant (docs/adr/0225, D7, sixteenth
//! amendment), the rules of each chain, the reads of the bodies a codec reads,
//! the sets, the read of a participant, and the entry each kept identity names.
//! The walk of the chain judges each entry it reads by the runtime's
//! `::SCE::Forge::cursor_admit` (`sce/forge/codec.h`), where the read's cursor
//! holds an admission.

use super::admission_plan::{
    chain_plans, set_plans, under_c_feature, ChainPlan, KnownBody, SetPlan,
};
use super::{c_feature_macro, codec_field_local_name, cpp_source, filters, ImportContext, LangCtx};
use crate::forge::chain_site;
use crate::forge::encode_plan::EncodePlan;
use crate::forge::model::CodecModel;
use crate::generator::Language;

/// The snake case of a name a C++ member is spelled from.
fn snake(name: &str) -> String {
    filters::to_snake_case(name.to_string())
}

/// The static member that answers the rules of the chain `field`:
/// `chain_rules_{field}`.
pub(crate) fn rules_fn(field: &str) -> String {
    format!("chain_rules_{}", snake(field))
}

/// The constant of the site of the chain `field` (docs/adr/0225, D7, sixteenth
/// amendment): `chain_site_of_{field}`, which no field spells as
/// [`SITE_NAME_FN`].
pub(crate) fn site_const(field: &str) -> String {
    format!("chain_site_of_{}", snake(field))
}

/// The static member that answers the names the site of a chain of the codec
/// stands for.
pub(crate) const SITE_NAME_FN: &str = "chain_site_name";

/// The static member that reads the body of an entry of the identity `id`,
/// whole, of the chain `field` by the document's codec, and by the codec of the
/// admission set `set` where it names one.
fn body_read_fn(field: &str, id: u64, set: Option<&str>) -> String {
    let by = set
        .map(|set| format!("_by_{}", snake(set)))
        .unwrap_or_default();
    format!("chain_body_{}_{id:x}{by}", snake(field))
}

/// The static member that answers the admission set `set`: `admission_{set}`.
pub(crate) fn set_fn(set: &str) -> String {
    format!("admission_{}", snake(set))
}

/// The member that answers the entries of the chain `field` a value holds:
/// `chain_entries_{field}`.
pub(crate) fn entries_fn(field: &str) -> String {
    format!("chain_entries_{}", snake(field))
}

/// The static member that answers whether a participant's read shows an entry
/// of the chain `field`: `chain_shows_{field}`.
pub(crate) fn shows_fn(field: &str) -> String {
    format!("chain_shows_{}", snake(field))
}

/// The member that answers the entry a value keeps in `keep`: `kept_{keep}`.
pub(crate) fn kept_fn(keep: &str) -> String {
    format!("kept_{}", snake(keep))
}

/// The static member that reads a body by the codec `body` imports, named
/// `name`, said by `what`.
fn body_read_item(name: &str, body: &KnownBody<'_>, what: &str) -> String {
    format!(
        "    /// The read of the body of an entry of the identity {id:#x} {what}, by\n\
         \x20   /// `{document}` (docs/adr/0199, D4): the kind its decode refused it with,\n\
         \x20   /// `std::nullopt` where it read it, the cursor left where it stopped.\n\
         \x20   static std::optional<::SCE::Forge::CodecError> {name}(::SCE::Forge::SceCursor& cursor) {{\n\
         \x20       const auto _body = {ty}::decode(cursor);\n\
         \x20       if (!_body.has_value()) return _body.error();\n\
         \x20       return std::nullopt;\n\
         \x20   }}\n",
        id = body.id,
        document = body.codec.document_name,
        ty = body.codec.member_type,
    )
}

/// The constant of the site of the chain of `plan`, a chain of `codec`.
fn site_item(codec: &str, plan: &ChainPlan<'_, '_>) -> String {
    let field = &plan.field.id;
    format!(
        "    /// The site of the chain `{field}`, a number of its set, by which a caller\n\
         \x20   /// names the chain of a refused entry (docs/adr/0199, D6; docs/adr/0225,\n\
         \x20   /// D7, sixteenth amendment).\n\
         \x20   static constexpr ::SCE::Forge::ChainSite {name}{{{number}u}};\n",
        name = site_const(field),
        number = chain_site::literal(chain_site::number(codec, field)),
    )
}

/// The static member of the struct of `codec` that answers the names the site
/// of each of its `chains` stands for. An image that calls it nowhere holds no
/// name.
fn site_name_item(codec: &str, chains: &[ChainPlan<'_, '_>]) -> String {
    let answers: String = chains
        .iter()
        .map(|plan| {
            let field = &plan.field.id;
            format!(
                "        if (site == {site}) return ::SCE::Forge::ChainSiteName{{\"{codec}\", \"{field}\"}};\n",
                site = site_const(field),
            )
        })
        .collect();
    format!(
        "    /// The names the chain `site` stands for, `std::nullopt` where it is no\n\
         \x20   /// chain of this codec (docs/adr/0225, D7, sixteenth amendment).\n\
         \x20   [[nodiscard]] static std::optional<::SCE::Forge::ChainSiteName> {SITE_NAME_FN}(\n\
         \x20       ::SCE::Forge::ChainSite site) noexcept {{\n\
         {answers}\
         \x20       return std::nullopt;\n\
         \x20   }}\n"
    )
}

/// The rules of the chain of `plan`, a static member of the struct of its
/// codec.
fn rules_item(plan: &ChainPlan<'_, '_>) -> String {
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
                .unwrap_or_else(|| "nullptr".to_string());
            under_c_feature(
                known.feature.as_deref(),
                &format!(
                    "            {{{:#x}u, {}, {read}}},\n",
                    known.id,
                    if known.refuse { "true" } else { "false" }
                ),
            )
        })
        .collect();
    let (reserved_mask, reserved_bits) = plan.reserved_mask_bits();
    format!(
        "    /// The rules of the chain `{field}` (docs/adr/0199): the identities it\n\
         \x20   /// knows, whole and ascending, each the read of its body where a codec of\n\
         \x20   /// the document reads it, ended by an entry of no identity; the range of\n\
         \x20   /// the carrier `{carrier}` an identity is read off, the bit that marks an\n\
         \x20   /// entry mandatory, the value it reserves, whether its own document\n\
         \x20   /// refuses that value, and the byte a body starts at.\n\
         \x20   static const ::SCE::Forge::ChainRules& {name}() noexcept {{\n\
         \x20       static const ::SCE::Forge::KnownIdentity known[] = {{\n\
         {known}            {{UINT64_MAX, false, nullptr}},\n\
         \x20       }};\n\
         \x20       static const ::SCE::Forge::ChainRules rules{{\n\
         \x20           {site},\n\
         \x20           {id_shift}u,\n\
         \x20           {refuse_reserved},\n\
         \x20           known,\n\
         \x20           (sizeof known / sizeof known[0]) - 1u,\n\
         \x20           {id_mask:#x}u,\n\
         \x20           {mandatory_mask:#x}u,\n\
         \x20           {reserved_mask:#x}u,\n\
         \x20           {reserved_bits:#x}u,\n\
         \x20           {body_at}u,\n\
         \x20       }};\n\
         \x20       return rules;\n\
         \x20   }}\n",
        carrier = plan.spans.carrier,
        name = rules_fn(field),
        site = site_const(field),
        id_shift = plan.spans.id_shift,
        refuse_reserved = plan.refuses_reserved(),
        id_mask = plan.spans.id_mask,
        mandatory_mask = plan.mandatory_mask(),
        body_at = plan.body_at(),
    )
}

/// The admission set `set` of a codec's document, a static member of its
/// struct, after the read of each body it reads by a codec of its own.
fn set_item(set: &SetPlan<'_, '_>) -> String {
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
            "            {{{site}, {id:#x}u, \"{document}\", {name}}},\n",
            site = site_const(body.chain),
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
        (String::new(), "nullptr", "0u")
    } else {
        (
            format!(
                "        static const ::SCE::Forge::SetBody bodies[] = {{\n{bodies}        }};\n"
            ),
            "bodies",
            "sizeof bodies / sizeof bodies[0]",
        )
    };
    format!(
        "{reads}    /// The admission set `{name}` of the document (docs/adr/0199, D1): an\n\
         \x20   /// unknown mandatory entry {unknown}, the reserved value {reserved}, the\n\
         \x20   /// bytes a known body leaves unread {unread}.\n\
         \x20   static const ::SCE::Forge::AdmissionSet& {item}() noexcept {{\n\
         {table}        static const ::SCE::Forge::AdmissionSet set{{{}, {}, {}, {list}, {len}}};\n\
         \x20       return set;\n\
         \x20   }}\n",
        set.refuse_unknown_mandatory,
        rule(
            set.refuse_reserved,
            "::SCE::Forge::ReservedRule::Refuse",
            "::SCE::Forge::ReservedRule::Read"
        ),
        set.refuse_unread_body,
        name = set.name,
        item = set_fn(set.name),
        unknown = rule(set.refuse_unknown_mandatory, "refused", "read past"),
        reserved = rule(set.refuse_reserved, "refused", "read"),
        unread = rule(set.refuse_unread_body, "refused", "read past"),
    )
}

/// The members of the C++ struct of `m` for the chains of `m` that state which
/// entries they admit and the sets its document names (docs/adr/0229): the
/// site of each chain and the function that answers the names the sites stand
/// for, the read of each body a codec of the document reads, the rules of each
/// chain, each set, the read of a participant, and for each such chain the entries a
/// value holds, whether a participant's read shows an entry, and the entry each
/// kept identity names. `plan` is the plan `m` is printed from, which says
/// where a value holds a chain. `params` are the parameters the decode takes
/// after its cursor, each with a leading `, `, and `args` the same as the
/// arguments that hand them on. Empty where no chain of `m` states one and its
/// document names no set.
pub(super) fn members(
    m: &CodecModel,
    plan: &EncodePlan<'_>,
    l: &LangCtx,
    imports: &[ImportContext],
    params: &str,
    args: &str,
) -> String {
    let chains = chain_plans(m, imports);
    let sets = set_plans(m, imports, &chains);
    let mut out: Vec<String> = chains.iter().map(|plan| site_item(&m.name, plan)).collect();
    if !chains.is_empty() {
        out.push(site_name_item(&m.name, &chains));
    }
    for plan in &chains {
        for body in &plan.bodies {
            out.push(body_read_item(
                &body_read_fn(&plan.field.id, body.id, None),
                body,
                &format!("the chain `{}` knows", plan.field.id),
            ));
        }
        out.push(rules_item(plan));
    }
    out.extend(sets.iter().map(set_item));
    if !chains.is_empty() {
        out.push(format!(
            "    /// A participant's read of a frame (docs/adr/0173 decision 5, docs/adr/0229):\n\
             \x20   /// the decode, each chain that states which entries it admits judged by\n\
             \x20   /// `admission_set`, the document's rules where it is `nullptr`, a chain of a\n\
             \x20   /// body it holds among them. An entry the set refuses ends the read with\n\
             \x20   /// `CodecError::ChainEntryRefused`, and is written to `*refused_entry` where\n\
             \x20   /// it is not `nullptr`.\n\
             \x20   static ::SCE::Forge::Decoded<{value}> decode_admitting(::SCE::Forge::SceCursor& cursor{params},\n\
             \x20       const ::SCE::Forge::AdmissionSet* admission_set, ::SCE::Forge::RefusedEntry* refused_entry) {{\n\
             \x20       ::SCE::Forge::Admission _admission(admission_set);\n\
             \x20       ::SCE::Forge::Admission* const _held = cursor.admission();\n\
             \x20       cursor.set_admission(&_admission);\n\
             \x20       auto _decoded = decode(cursor{args});\n\
             \x20       cursor.set_admission(_held);\n\
             \x20       if (_admission.refused_any && refused_entry != nullptr) {{\n\
             \x20           *refused_entry = _admission.refused;\n\
             \x20       }}\n\
             \x20       return _decoded;\n\
             \x20   }}\n",
            value = filters::to_pascal_case(m.name.clone()),
        ));
    }
    let value = filters::to_pascal_case(m.name.clone());
    out.extend(chains.iter().map(|chain| {
        let entry = &chain.entry.member_type;
        let read = cpp_source::entries_read(plan, l, imports, &value, chain.field, entry);
        chain_members(chain, &read)
    }));
    out.join("\n")
}

/// The members of one chain ([`members`]), `read` the statements that answer
/// the entries a value holds of it ([`cpp_source::entries_read`]).
fn chain_members(plan: &ChainPlan<'_, '_>, read: &str) -> String {
    let field = &plan.field.id;
    let entry = &plan.entry.member_type;
    let carrier = codec_field_local_name(&plan.spans.carrier, Language::Cpp);
    let rules = rules_fn(field);
    let entries = entries_fn(field);
    let mut out = format!(
        "    /// The entries of the chain `{field}` the value holds, in the order the frame\n\
         \x20   /// holds them. They are the value's: good while it stands unchanged.\n\
         \x20   [[nodiscard]] ::SCE::Forge::ChainEntries<{entry}> {entries}() const noexcept {{\n\
         {read}\
         \x20   }}\n\
         \n\
         \x20   /// Whether a participant's read shows `entry`, an entry of the chain\n\
         \x20   /// `{field}`: an identity this build of the chain knows (docs/adr/0199, D3).\n\
         \x20   [[nodiscard]] static bool {shows}(const {entry}& entry) noexcept {{\n\
         \x20       const ::SCE::Forge::ChainRules& rules = {rules}();\n\
         \x20       return ::SCE::Forge::chain_knows(rules, ::SCE::Forge::chain_identity(rules, static_cast<std::uint64_t>(entry.{carrier}())));\n\
         \x20   }}\n",
        shows = shows_fn(field),
    );
    for kept in &plan.keeps {
        let body = format!(
            "        const {entry}* kept = nullptr;\n\
             \x20       for (const {entry}& entry : {entries}()) {{\n\
             \x20           if (::SCE::Forge::chain_identity({rules}(), static_cast<std::uint64_t>(entry.{carrier}())) == {id:#x}u) {{\n\
             \x20               kept = &entry;\n\
             \x20           }}\n\
             \x20       }}\n\
             \x20       return kept;\n",
            id = kept.id,
        );
        let body = match &kept.feature {
            Some(feature) => format!(
                "#if {}\n{body}#else\n        return nullptr;\n#endif\n",
                c_feature_macro(feature)
            ),
            None => body,
        };
        out.push_str(&format!(
            "\n    /// The entry the value keeps in `{keep}` (docs/adr/0180, D6): the last entry of\n\
             \x20   /// the identity {id:#x} the chain `{field}` holds, `nullptr` where it holds\n\
             \x20   /// none or where this build does not know the identity.\n\
             \x20   [[nodiscard]] const {entry}* {name}() const noexcept {{\n\
             {body}    }}\n",
            keep = kept.keep,
            id = kept.id,
            name = kept_fn(&kept.keep),
        ));
    }
    out
}
