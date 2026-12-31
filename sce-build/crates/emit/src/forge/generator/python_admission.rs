// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The Python printing of a chain that states which entries it admits and of
//! the admission sets its document names (docs/adr/0229): constants of the
//! codec's module for the rules of each chain, each with the reads of the
//! bodies a codec of the document reads, and for the sets, and a function of
//! the module that answers whether a participant's read shows an entry of
//! each chain; the read of a participant, a class method of the value's class
//! beside its decode; and methods of the value for the entries of each chain
//! and the entry each kept identity names. The walk of the chain judges each
//! entry it reads by the runtime's `cursor_admit` (`sce_forge_runtime.admission`),
//! where the read's cursor holds a set, and the entry it refuses ends the read
//! as the `ChainEntryRefused` that carries it. A Python codec keeps every
//! identity a chain knows under a build feature in every build, as it keeps
//! every arm (docs/adr/0072).

use super::admission_plan::{chain_plans, set_plans, ChainPlan, KnownBody, SetPlan};
use super::{filters, python_source, LangCtx};
use crate::forge::encode_plan::EncodePlan;
use crate::forge::model::CodecModel;

/// The name the codec's module imports the runtime's `admission` module
/// under: `_sce_admission`, a name no module of a codec is imported under
/// (`python_module_alias`) and no author's name at the module's level is.
pub(crate) const RUNTIME: &str = "_sce_admission";

/// The UPPER_SNAKE of a name a Python constant is spelled from.
fn upper(name: &str) -> String {
    filters::to_snake_case(name.to_string()).to_uppercase()
}

/// The snake_case of a name a Python function is spelled from.
fn snake(name: &str) -> String {
    filters::to_snake_case(name.to_string())
}

/// The constant of the module that is the rules of the chain `field`:
/// `CHAIN_RULES_{FIELD}`.
pub(crate) fn rules_const(field: &str) -> String {
    format!("CHAIN_RULES_{}", upper(field))
}

/// The constant of the module that is the admission set `set`:
/// `ADMISSION_{SET}`.
pub(crate) fn set_const(set: &str) -> String {
    format!("ADMISSION_{}", upper(set))
}

/// The method of the value that answers the entries of the chain `field`:
/// `chain_entries_{field}`.
pub(crate) fn entries_fn(field: &str) -> String {
    format!("chain_entries_{}", snake(field))
}

/// The function of the module that answers whether a participant's read
/// shows an entry of the chain `field`: `chain_shows_{field}`.
pub(crate) fn shows_fn(field: &str) -> String {
    format!("chain_shows_{}", snake(field))
}

/// The method of the value that answers the entry it keeps in `keep`:
/// `kept_{keep}`.
pub(crate) fn kept_fn(keep: &str) -> String {
    format!("kept_{}", snake(keep))
}

/// A Python boolean.
fn boolean(value: bool) -> &'static str {
    if value {
        "True"
    } else {
        "False"
    }
}

/// A tuple of the items `items` holds, each on a line of its own with a
/// trailing comma (so a tuple of one is one), `()` where it holds none.
fn tuple(items: &str) -> String {
    if items.is_empty() {
        "()".to_string()
    } else {
        format!("(\n{items}    )")
    }
}

/// The read of a body by the codec `body` names, as the runtime's `BodyRead`:
/// the codec's decode, which raises the `CodecError` it refused the body with.
fn body_read(body: &KnownBody<'_>) -> String {
    format!("{}.decode", body.codec.member_type)
}

/// The site of the chain `field` of `codec`, as a Python value.
fn site(codec: &str, field: &str) -> String {
    format!("{RUNTIME}.ChainSite(\"{codec}\", \"{field}\")")
}

/// The rules of the chain of `plan`, a constant of the module of `codec`.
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
                .unwrap_or_else(|| "None".to_string());
            format!(
                "        {RUNTIME}.KnownIdentity({:#x}, {}, {read}),\n",
                known.id,
                boolean(known.refuse)
            )
        })
        .collect();
    let known = tuple(&known);
    let (reserved_mask, reserved_bits) = plan.reserved_mask_bits();
    format!(
        "{name} = {RUNTIME}.ChainRules(\n\
         \x20   site={site},\n\
         \x20   known={known},\n\
         \x20   id_shift={id_shift},\n\
         \x20   id_mask={id_mask:#x},\n\
         \x20   mandatory_mask={mandatory_mask:#x},\n\
         \x20   reserved_mask={reserved_mask:#x},\n\
         \x20   reserved_bits={reserved_bits:#x},\n\
         \x20   body_at={body_at},\n\
         {refuse_reserved}\
         )\n\
         \"\"\"The rules of the chain ``{field}`` (docs/adr/0199): the identities it knows,\n\
         whole and ascending, each the read of its body where a codec of the document\n\
         reads it; the range of the carrier ``{carrier}`` an identity is read off, the bit\n\
         that marks an entry mandatory, the value it reserves and the byte a body starts\n\
         at.\"\"\"\n",
        name = rules_const(field),
        carrier = plan.spans.carrier,
        site = site(codec, field),
        id_shift = plan.spans.id_shift,
        // The default says the chain's own rule reads it.
        refuse_reserved = if plan.refuses_reserved() {
            "    refuse_reserved=True,\n"
        } else {
            ""
        },
        id_mask = plan.spans.id_mask,
        mandatory_mask = plan.mandatory_mask(),
        body_at = plan.body_at(),
    )
}

/// The admission set `set` of the document of `codec`, a constant of its
/// module, each body it reads by a codec of its own read by that codec.
fn set_item(codec: &str, set: &SetPlan<'_, '_>) -> String {
    let bodies: String = set
        .bodies
        .iter()
        .map(|body| {
            format!(
                "        {RUNTIME}.SetBody({site}, {id:#x}, \"{document}\", {read}),\n",
                site = site(codec, body.chain),
                id = body.body.id,
                document = body.body.codec.document_name,
                read = body_read(&body.body),
            )
        })
        .collect();
    let bodies = tuple(&bodies);
    let rule = |refuse: bool, refused: &'static str, otherwise: &'static str| {
        if refuse {
            refused
        } else {
            otherwise
        }
    };
    format!(
        "{item} = {RUNTIME}.AdmissionSet(\n\
         \x20   refuse_unknown_mandatory={},\n\
         \x20   reserved={RUNTIME}.ReservedRule.{},\n\
         \x20   refuse_unread_body={},\n\
         \x20   bodies={bodies},\n\
         )\n\
         \"\"\"The admission set ``{name}`` of the document (docs/adr/0199, D1): an unknown\n\
         mandatory entry {unknown}, the reserved value {reserved}, the bytes a known body\n\
         leaves unread {unread}.\"\"\"\n",
        boolean(set.refuse_unknown_mandatory),
        rule(set.refuse_reserved, "REFUSE", "READ"),
        boolean(set.refuse_unread_body),
        name = set.name,
        item = set_const(set.name),
        unknown = rule(set.refuse_unknown_mandatory, "refused", "read past"),
        reserved = rule(set.refuse_reserved, "refused", "read"),
        unread = rule(set.refuse_unread_body, "refused", "read past"),
    )
}

/// What a Python codec whose chains state which entries they admit, or whose
/// document names a set, holds for them (docs/adr/0229).
#[derive(Default)]
pub(super) struct PythonAdmission {
    /// The methods of the value's class, after its encode: the read of a
    /// participant, a class method, and for each such chain the entries the
    /// value holds and the entry each kept identity names.
    pub(super) members: String,
    /// The statements of the module after the value's class: the rules of
    /// each such chain, each set, and whether a participant's read shows an
    /// entry of each chain; empty where the module holds none, which then
    /// imports no `admission`.
    pub(super) module: String,
}

/// [`PythonAdmission`] of `m`, empty where no chain of `m` states which
/// entries it admits and its document names no set. `params` are the
/// parameters the decode takes after its cursor, each with a leading `, `, and
/// `args` the same as the arguments that hand them on; `plan` is the plan `m`
/// is printed from (docs/adr/0081 step 4), whose value holds each chain as
/// the printer holds it, and `l` spells its attributes.
pub(super) fn items(
    m: &CodecModel,
    imports: &[super::ImportContext],
    l: &LangCtx,
    params: &str,
    args: &str,
    plan: &EncodePlan<'_>,
) -> PythonAdmission {
    let chains = chain_plans(m, imports);
    let sets = set_plans(m, imports, &chains);
    let mut module: Vec<String> = chains
        .iter()
        .map(|chain| rules_item(&m.name, chain))
        .collect();
    module.extend(sets.iter().map(|set| set_item(&m.name, set)));
    let mut members = Vec::new();
    if !chains.is_empty() {
        let value = filters::to_pascal_case(m.name.clone());
        members.push(format!(
            "    @classmethod\n\
             \x20   def decode_admitting(cls, cursor: SceCursor{params}, *, admission_set: Optional[{RUNTIME}.AdmissionSet] = None) -> {value}:\n\
             \x20       \"\"\"A participant's read of a frame (docs/adr/0173 decision 5,\n\
             \x20       docs/adr/0229): the decode, each chain that states which entries it\n\
             \x20       admits judged by ``admission_set``, the document's rules where it is\n\
             \x20       ``None``, a chain of a body it holds among them. An entry the set refuses\n\
             \x20       ends the read with :class:`sce_forge_runtime.codec.ChainEntryRefused`,\n\
             \x20       whose ``entry`` is that entry; the cursor holds the set it held before\n\
             \x20       whatever the read answers.\"\"\"\n\
             \x20       _held = cursor.admission\n\
             \x20       cursor.admission = {RUNTIME}.DOCUMENT if admission_set is None else admission_set\n\
             \x20       try:\n\
             \x20           return cls.decode(cursor{args})\n\
             \x20       finally:\n\
             \x20           cursor.admission = _held\n"
        ));
        for chain in &chains {
            let (shows, held) = chain_items(chain, l, &value, plan);
            module.push(shows);
            members.push(held);
        }
    }
    PythonAdmission {
        members: members.join("\n"),
        module: module.join("\n\n"),
    }
}

/// Of one chain ([`items`]): whether a participant's read shows an entry, a
/// function of the module; and the entries the value holds and the entry each
/// kept identity names, methods of the value's class `struct_name`.
fn chain_items(
    chain: &ChainPlan<'_, '_>,
    l: &LangCtx,
    struct_name: &str,
    plan: &EncodePlan<'_>,
) -> (String, String) {
    let field = &chain.field.id;
    let carrier = l.codec_field_id(&chain.spans.carrier);
    let rules = rules_const(field);
    let entries = entries_fn(field);
    let entry = &chain.entry.member_type;
    let shows = format!(
        "def {name}(entry: {entry}) -> bool:\n\
         \x20   \"\"\"Whether a participant's read shows ``entry``, an entry of the chain\n\
         \x20   ``{field}``: an identity the chain knows (docs/adr/0199, D3).\"\"\"\n\
         \x20   return {RUNTIME}.chain_knows({rules}, {RUNTIME}.chain_identity({rules}, int(entry.{carrier})))\n",
        name = shows_fn(field),
    );
    // The chain the value holds: its attribute, or the member of the arm of
    // the gate group that holds it, either `None` where the value holds no
    // chain.
    let (held, optional) = python_source::chain_entries(plan, l, struct_name, field, "self");
    let listed = if optional {
        format!("_entries = {held}\n        return [] if _entries is None else list(_entries)")
    } else {
        format!("return list({held})")
    };
    let mut members = format!(
        "    def {entries}(self) -> List[{entry}]:\n\
         \x20       \"\"\"The entries of the chain ``{field}`` the value holds, in the order the\n\
         \x20       frame holds them.\"\"\"\n\
         \x20       {listed}\n"
    );
    for kept in &chain.keeps {
        members.push_str(&format!(
            "\n    def {name}(self) -> Optional[{entry}]:\n\
             \x20       \"\"\"The entry the value keeps in ``{keep}`` (docs/adr/0180, D6): the last\n\
             \x20       entry of the identity {id:#x} the chain ``{field}`` holds, ``None`` where it\n\
             \x20       holds none.\"\"\"\n\
             \x20       for _entry in reversed(self.{entries}()):\n\
             \x20           if {RUNTIME}.chain_identity({rules}, int(_entry.{carrier})) == {id:#x}:\n\
             \x20               return _entry\n\
             \x20       return None\n",
            keep = kept.keep,
            id = kept.id,
            name = kept_fn(&kept.keep),
        ));
    }
    (shows, members)
}
