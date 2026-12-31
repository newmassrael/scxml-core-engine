// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The Kotlin printer of a codec's encode plan (docs/adr/0081 §2, step 4).
//!
//! A Kotlin value presents its elements as the properties of an interface,
//! `{Codec}Source`, which the codec's data class implements and any other
//! class may, and its encode is a function over any source,
//! `{Codec}.encodeSource` of the data class's companion object beside its
//! `decode`: it reads each element the source presents once and derives every
//! other element of the frame from them, as the plan says, never from the
//! value (docs/adr/0058 §1). A byte string or a text is presented as a value
//! class that names its bound, the abstract type of §2 for Kotlin: a class
//! whose constructor is private and whose one factory, `of`, checks the bound,
//! over bytes whose count or a text that cannot change after, so a value of it
//! holds its bound for as long as it lives and the encode over it refuses
//! nothing the bound decides. An element a gate decides is `null` where it is
//! absent, and the flag that says so is derived from it. What the encode does
//! refuse, it answers before the first byte, as the runtime's `CodecError`
//! object of the refusal's name.
//!
//! The printer reads the model only through the plan and lowers its forms one
//! landing at a time (§6): [`unlowered`] names the first form a codec's plan
//! uses that it does not print, and such a codec keeps the template's encode
//! whole, so no codec has two encodes.

use super::rust_source::held_default;
use super::*;
use crate::forge::codec_constraints::{flag_bits, DispatchBits};
use crate::forge::codec_end::{EndRead, EndStep, Followed};
use crate::forge::codec_failure::{BoundKind, CodecFailure};
use crate::forge::codec_roles::{BindSite, ElementId, GateVar, InputSource, InputValue};
use crate::forge::codec_totality::{largest_held, RefusalKind};
use crate::forge::encode_plan::{
    Absent, Against, Automaton, Bound, CheckSite, Clause, CodecPlan, Derive, Element, EncodePlan,
    EntryId, Guard, HandedFrom, Law, ListWrite, Measure, Measured, Narrow, Number, NumberInto,
    Offset, Presence, PresenceFlag, TagArm, Value, Write,
};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};

pub(super) mod cbor;
pub(super) mod content_line;
pub(super) mod group;
pub(super) mod source_case;

/// The first form of `plan` the Kotlin printer does not print, as the clause
/// that names it, or `None` where it prints the codec whole.
pub(super) fn unlowered(plan: &CodecPlan<'_>, imports: &[ImportContext]) -> Option<String> {
    unlowered_forms(plan, imports).into_iter().next()
}

/// Every form of `plan` the Kotlin printer does not print, in the order
/// [`unlowered`] meets them; empty where it prints the codec whole.
///
/// It prints a positional codec whose elements are integers, flag sets, enums,
/// byte strings, texts, and bodies and lists of codecs it prints, each always
/// there, decided by a gate on a flag of the codec's own, an input or a
/// chain's kinds, or held by a group of such gates (docs/adr/0065 §6 R4b,
/// R4c, R6b), and whose variant's
/// arms are codecs it prints; whose every derived element is either a length,
/// a count or an encoded length of the elements it measures, held in a field
/// of its own and gated beside its content where its content is, a flag set
/// exactly where the one field it gates is there, a flag the arm of a group
/// the value holds gives, the tag of the arm the value holds, or the bits of a
/// carrier the arm of an embedded body's variant fills; and whose encode
/// refuses
/// only what it answers itself, before the first byte: a gate it cannot
/// derive, measures that disagree, a number past its field, or what a codec
/// it holds refuses. Every CBOR map ([`cbor`]) whose entries are of the types
/// docs/adr/0085 Landing order step 3a lowered
/// ([`crate::forge::cbor_codec::unlowered_forms`]) and every content-line
/// component ([`content_line`]) is printed.
/// `imports` are the codec's own, which say whether a codec it holds is printed
/// ([`ImportContext::kotlin_printed`]).
pub(super) fn unlowered_forms(plan: &CodecPlan<'_>, imports: &[ImportContext]) -> Vec<String> {
    match plan {
        CodecPlan::Positional(plan) => positional_forms(plan, imports),
        CodecPlan::Cbor(plan) => {
            crate::forge::cbor_codec::unlowered_forms(plan, crate::generator::Language::Kotlin)
        }
        CodecPlan::ContentLine(_) => Vec::new(),
        CodecPlan::Grammar(_) => vec!["a text codec read by a grammar".to_string()],
    }
}

/// The import of the codec a body of `plan` holds as `alias`, where the
/// Kotlin backend prints it from its plan.
fn printed_import<'i>(imports: &'i [ImportContext], alias: &str) -> Option<&'i ImportContext> {
    imports
        .iter()
        .find(|import| import.alias == alias && import.kotlin_printed)
}

/// [`unlowered_forms`] of a positional codec.
fn positional_forms(plan: &EncodePlan<'_>, imports: &[ImportContext]) -> Vec<String> {
    let m = plan.model;
    let mut forms = Vec::new();
    // A variant is presented as the arm the value holds, each arm a source of
    // its codec, and written by that codec's own `encodeSource`, which a codec
    // the Kotlin backend prints has. An arm a build feature decides
    // (docs/adr/0072) is an arm of every Kotlin build, as the template keeps it.
    // A known arm whose body's tag is chosen by bits of the arm's own tag holds
    // the one arm of its body those bits name (docs/adr/0100 §1.2), the codec
    // `Arm::held` names.
    for arm in &plan.arms {
        if printed_import(imports, arm.held()).is_none() {
            forms.push(format!(
                "a variant: the arm `{}` is a codec the Kotlin backend does not print",
                arm.held()
            ));
        }
        forms.extend(handed_form(plan, "<variant>", arm.codec));
    }
    // A catch-all that holds its tag and its body as one checked pair
    // (docs/adr/0100 §1.2) is made only by the factory that checks the two, and
    // a value made by default holds a known arm: a variant with none has no
    // value to start from.
    if held_default(plan).is_some() && plan.arms.iter().all(|arm| arm.tag.is_none()) {
        forms.push(
            "a variant whose one arm is a catch-all that holds its tag and its body as one pair"
                .to_string(),
        );
    }
    // An input the value says is read off it, by a function of the companion a
    // parent calls; one it does not say is a parameter of the encode. The
    // printer reads one a gated field says, one a body always there says in
    // every value or in some of its values only, one the arm of the variant
    // the value holds says (docs/adr/0065 §6 R4d, R4e), and one a list's law
    // starts from (R8), each of every form `InputSource` has.
    // An input a held codec says, held to what the codec is handed: a body's,
    // each entry's or an arm's, against a carrier's bit or an input of the
    // codec's own; a codec that says it in some values only disagrees with
    // nothing where it says nothing.
    // An entry held to what the entry before it is is checked by a walk of the
    // chain as its own walk hands it on.
    for check in &plan.input_checks {
        if matches!(check.against, Against::PreviousEntry { .. })
            && !matches!(check.site, CheckSite::List { .. })
        {
            forms.push(format!(
                "element '{}': an input held to what the entry before is, at no chain",
                check.at
            ));
        }
    }
    // A body or a list whose value may read to the end of the frame where
    // another read follows it is held to reading to no end there before the
    // first byte, each entry as the list holds it, and the codec answers
    // whether a value of it reads to the end by the step that may
    // (docs/adr/0102, amendment of 2026-12-22). A chain of slots holds its
    // named entry apart from the others, so neither the check of each entry
    // nor the test of its last reads the entries in the frame's order, as the
    // C++ printer refuses it.
    for check in &plan.end_checks {
        if check.entries && plan.walks_as_slots(check.field) {
            forms.push(format!(
                "field '{}': a chain of slots whose entries may read to the end of the frame",
                check.field.id
            ));
        }
    }
    for step in &plan.last_reads {
        if let EndStep::Field {
            field,
            read: EndRead::LastEntry(_),
        } = step
        {
            if plan.walks_as_slots(field) {
                forms.push(format!(
                    "field '{}': a chain of slots whose last entry may read to the end of the frame",
                    field.id
                ));
            }
        }
    }
    for element in &plan.elements {
        forms.extend(value_forms(
            plan,
            imports,
            &element.field.id,
            &element.value,
        ));
    }
    // A group (docs/adr/0065 §6 R4b, R4c) is presented as the sealed class of
    // a data class for each of its arms, or the data class of its one arm,
    // `null` where the gates allow no arm; its gates are flags of the codec's
    // own or flag inputs, derived from the arm the value holds, or a chain's
    // memberships, which the arm says (R6b), and its members are held as an
    // element alone is, always there in the arm that holds them, two lists of
    // one count (R5) as one `Aligned` of the two, and the chain in a class of
    // the kinds the arm says of it.
    for group in plan.groups() {
        for id in group.fields() {
            let member = m
                .fields
                .iter()
                .find(|f| f.id == id)
                .expect("a group's member is a field of the codec");
            let value = plan.value(member);
            // A list an arm holds is held to no law yet: its law's start
            // would be the arm's (R8).
            if matches!(&value, Value::List { law, .. } if !law.is_none()) {
                forms.push(format!(
                    "field '{id}': a list on one side of a gate held to a law"
                ));
            }
            // The value answers the entries of a chain that states which
            // entries it admits (docs/adr/0229, [`chain_entries`]) off the
            // element that holds them; a group's arm holds a chain of its
            // memberships in the class of the kinds it says, a bare entry's
            // place apart from the others (R6a), so the template, whose value
            // holds the chain's entries as the frame does, prints it.
            if matches!(
                &member.bit_size,
                BitSize::TlvChain {
                    admission: Some(_),
                    ..
                }
            ) {
                forms.push(format!(
                    "field '{id}': a chain that states which entries it admits, held by a group"
                ));
            }
            forms.extend(value_forms(plan, imports, id, &value));
        }
    }
    for derived in &plan.derivations {
        match (&derived.element, &derived.by) {
            // A number into a field, or into a flag of a carrier.
            (_, Derive::Number(number)) => {
                forms.extend(number_form(&derived.element, number, imports));
            }
            (ElementId::Flag { .. }, Derive::Presence(presence)) => {
                forms.extend(presence_form(&derived.element, presence));
            }
            // A flag of a disjunction, what the arm of the group the value
            // holds gives it (docs/adr/0065 §6 R4c).
            (ElementId::Flag { .. }, Derive::ArmFlag { .. }) => {}
            // The flag a chain's entry is closed by, which the walk of the
            // chain sets on each entry as it writes it.
            (ElementId::Flag { .. }, Derive::ChainContinuation) => {}
            // The tag of the arm the value holds, into a field of an unsigned
            // number or a flag of a carrier; and a carrier's bits the arm of an
            // embedded body's variant fills, whose body the elements above
            // hold to a printed codec.
            (ElementId::Field(id), Derive::VariantTag) => {
                let unsigned = m.fields.iter().find(|f| &f.id == id).is_some_and(|f| {
                    f.sce_type.int_bit_width().is_some() && !f.sce_type.is_signed()
                });
                if !unsigned {
                    forms.push(format!(
                        "element '{id}': a variant's tag held in a field of no unsigned number"
                    ));
                }
            }
            (ElementId::Flag { .. }, Derive::VariantTag | Derive::ParentTag(_)) => {}
            // docs/adr/0100 §3: the one value the document fixes, whole in a
            // field the value holds no property of, or in a flag of a carrier
            // the value presents whole.
            (ElementId::Field(_) | ElementId::Flag { .. }, Derive::Fixed { .. }) => {}
            (element, _) => forms.push(format!(
                "element '{element}': an element the encode derives other than a length \
                 or a presence flag"
            )),
        }
    }
    // A gate the encode cannot derive the presence from is a check the value
    // is held to before the first byte, tested on the carriers as the encode
    // writes them; a clause on a chain's entries is what the arm of the group
    // of its memberships says, or a scan of the chain's entries.
    let derived = derived_fields(plan);
    for write in &plan.program {
        match write {
            Write::Whole(field) | Write::Tail { field, .. } => {
                forms.extend(unread_form(plan, &derived, field));
            }
            Write::Byte { pieces, .. } => {
                for (field, _) in pieces {
                    forms.extend(unread_form(plan, &derived, field));
                }
            }
            Write::Streamed { field, list, .. } => {
                forms.extend(unread_form(plan, &derived, field));
                // A walk of each entry in turn, which sets on each entry but
                // the last the flag the chain ends on, hands each entry what
                // the one before it was, and writes a bare entry where the
                // value holds its place (docs/adr/0065 §6 R6a). The entries
                // of a list held to its law follow it already, which the
                // class of the list holds (R8).
                // The entries of a chain of slots a check or a law holds to an
                // input would be the others alone, the named entry left out,
                // as the C++ printer refuses them.
                let slots = list.as_ref().is_some_and(|walk| walk.slots.is_some());
                let lawful = list.as_ref().is_some_and(|walk| walk.lawful);
                let checked = plan.input_checks.iter().any(
                    |check| matches!(&check.site, CheckSite::List { list: held } if held.id == field.id),
                );
                if slots && (checked || lawful) {
                    forms.push(format!(
                        "field '{}': a chain of slots whose entries are held to an input",
                        field.id
                    ));
                }
                match &field.bit_size {
                    BitSize::Fixed { .. } => {
                        let whole =
                            BitSpan::of(field, m.default_endian).is_some_and(|span| span.whole());
                        if !whole {
                            forms.push(format!(
                                "field '{}': a streamed field of part of its bytes",
                                field.id
                            ));
                        }
                    }
                    BitSize::Vle {
                        width_bits: 16 | 32 | 64,
                    }
                    | BitSize::QuicVarint {
                        width_bits: 8 | 16 | 32 | 64,
                    }
                    | BitSize::Tail
                    | BitSize::LengthRef { .. } => {}
                    BitSize::Vle { width_bits } | BitSize::QuicVarint { width_bits } => {
                        forms.push(format!(
                            "field '{}': a variable-length integer of {width_bits} bits",
                            field.id
                        ))
                    }
                    // A body or a list, which the elements above name.
                    BitSize::Embed | BitSize::Repeat { .. } | BitSize::TlvChain { .. } => {}
                }
            }
            // The arm the value holds, which the arms above hold to printed
            // codecs.
            Write::Variant => {}
        }
    }
    forms.dedup();
    forms
}

/// What of `id`, an element of the abstract type `value` the value of `plan`
/// presents alone or a group of it holds, the printer does not print: it
/// prints an integer, a flag set, an enum, a byte string, a text, and a body or
/// a list of a codec the Kotlin backend prints, held to no law, each handed a
/// carrier's bits or an input of the codec's own.
fn value_forms(
    plan: &EncodePlan<'_>,
    imports: &[ImportContext],
    id: &str,
    value: &Value<'_>,
) -> Vec<String> {
    let mut forms = Vec::new();
    match value {
        Value::Scalar(t) if t.int_bit_width().is_some() => {}
        Value::Scalar(SceType::Enum(_)) => {}
        Value::Scalar(t) => forms.push(format!("field '{id}': a `{}` field", t.as_attr())),
        Value::Bytes(_) | Value::Text(_) => {}
        // A body is written by its codec's own `encodeSource`, which a codec
        // the Kotlin backend prints has.
        Value::Body { codec } => {
            if printed_import(imports, codec).is_none() {
                forms.push(format!(
                    "field '{id}': a body of `{codec}`, which the Kotlin backend does not print"
                ));
            }
            forms.extend(handed_form(plan, id, codec));
        }
        // A list is walked, each entry written by its codec's own
        // `encodeSource`, which a codec the Kotlin backend prints has; one
        // held to the law its entries say their inputs by is held in a class
        // of the law, which reads each input through that codec's functions.
        Value::List { codec, .. } => {
            if printed_import(imports, codec).is_none() {
                forms.push(format!(
                    "field '{id}': a list of `{codec}`, which the Kotlin backend does not print"
                ));
            }
            forms.extend(handed_form(plan, id, codec));
        }
    }
    forms
}

/// What of the derived number of `element` the printer does not print: it
/// prints a length, a count or an encoded length of the elements it measures,
/// each of which that is there says the same number or the value is refused,
/// into a field that holds nothing else, refused where it may not fit; where
/// nothing it measures is there the field holds zero, gated beside its
/// content.
fn number_form(element: &ElementId, number: &Number<'_>, imports: &[ImportContext]) -> Vec<String> {
    let mut forms = Vec::new();
    for measure in &number.measures {
        match &measure.of {
            Measured::Bytes { .. } | Measured::Entries { .. } | Measured::Encoded { .. } => {}
            // The start of a list's law, which the class of the list holds
            // (docs/adr/0065 §6 R8).
            Measured::Start { .. } => {}
            // What a body says in every value, read by its codec's function,
            // and what the arm the value holds says, read by its codec's.
            Measured::Says { codec, input, .. } if !says_partly(imports, codec, input) => {}
            Measured::ArmSays { arms }
                if arms
                    .iter()
                    .all(|said| !says_partly(imports, &said.codec, &said.input)) => {}
            Measured::Says { .. } | Measured::ArmSays { .. } => {
                forms.push(format!(
                    "element '{element}': a flag an arm or a body that says it in some values \
                     only says"
                ));
            }
        }
    }
    // A number into a field holds, where nothing it measures is there, zero,
    // what the value states, or what the arm of a group that holds it on the
    // side without its content does (docs/adr/0065 §6 R4b); one into a flag is
    // folded into its carrier, as a presence flag is.
    forms
}

/// Whether the codec imported as `alias` says its input `input` in some of its
/// values only (docs/adr/0065 §6 R4e), so that reading it answers no value at
/// times.
fn says_partly(imports: &[ImportContext], alias: &str, input: &str) -> bool {
    imports.iter().any(|import| {
        import.alias == alias && import.codec_partly_says_inputs.iter().any(|i| i == input)
    })
}

/// The function of the companion of a printed codec that reads its input
/// `input` off any source of it (docs/adr/0065 §6 R4a).
fn said_function(input: &str) -> String {
    format!("input{}", filters::to_pascal_case(input.to_string()))
}

/// What of the presence flag `element` the printer does not print: it prints
/// a flag the presence of one field decides, or of fields one group holds.
fn presence_form(element: &ElementId, presence: &PresenceFlag<'_>) -> Option<String> {
    (presence.of.len() != 1 && !presence.together)
        .then(|| format!("element '{element}': a flag the presence of several fields decides"))
}

/// What of the inputs the codec imported as `codec`, held by the element `id`,
/// is handed that the printer does not print: it hands a carrier's bits, an
/// input of the codec's own, or, to each entry of a chain, what the entry
/// before it was, which the walk of the chain `id` says (`ListWrite.previous`);
/// a codec handed nothing for an input nothing supplies is not printed.
fn handed_form(plan: &EncodePlan<'_>, id: &str, codec: &str) -> Option<String> {
    let supplied: Vec<&str> = plan
        .program
        .iter()
        .find_map(|write| match write {
            Write::Streamed {
                field,
                list: Some(walk),
                ..
            } if field.id == id => Some(
                walk.previous
                    .iter()
                    .map(|(input, _)| input.as_str())
                    .collect(),
            ),
            _ => None,
        })
        .unwrap_or_default();
    plan.handed
        .get(codec)
        .is_some_and(|handed| {
            handed
                .iter()
                .any(|h| h.from.is_none() && !supplied.contains(&h.input.as_str()))
        })
        .then(|| format!("field '{id}': a codec handed an input nothing supplies"))
}

/// The fields of `plan` whose value the encode derives as a number.
fn derived_numbers(plan: &EncodePlan<'_>) -> BTreeSet<String> {
    plan.derivations
        .iter()
        .filter(|derived| matches!(derived.by, Derive::Number(_)))
        .filter_map(|derived| match &derived.element {
            ElementId::Field(id) => Some(id.clone()),
            _ => None,
        })
        .collect()
}

/// The fields of `plan` whose value the encode derives whole: a number, the
/// tag of the arm of the codec's variant the value holds, or the one value the
/// document fixes the field to (docs/adr/0100 §3).
fn derived_fields(plan: &EncodePlan<'_>) -> BTreeSet<String> {
    plan.derivations
        .iter()
        .filter(|derived| {
            matches!(
                derived.by,
                Derive::Number(_) | Derive::VariantTag | Derive::Fixed { .. }
            )
        })
        .filter_map(|derived| match &derived.element {
            ElementId::Field(id) => Some(id.clone()),
            _ => None,
        })
        .collect()
}

/// Whether the printer cannot read `field` as a write reads it: the value
/// presents it alone or as a member of a group, or the encode derives it
/// whole.
fn unread_form(
    plan: &EncodePlan<'_>,
    derived: &BTreeSet<String>,
    field: &CodecField,
) -> Option<String> {
    (element_of(plan, &field.id).is_none()
        && plan.roles.group_of(&field.id).is_none()
        && !derived.contains(&field.id))
    .then(|| {
        format!(
            "field '{}': a field the value neither presents nor the encode derives whole",
            field.id
        )
    })
}

/// The element of `plan` the value presents as `id`, if it presents one.
fn element_of<'p, 'm>(plan: &'p EncodePlan<'m>, id: &str) -> Option<&'p Element<'m>> {
    plan.elements.iter().find(|e| e.field.id == id)
}

/// Whether the encode's local of `id`, an element the value of `plan` presents
/// alone or a member of a group of it, may be `null`: a gate decides the
/// element, or the arm of the group the value holds may hold no `id`.
fn read_optional(plan: &EncodePlan<'_>, id: &str) -> bool {
    match element_of(plan, id) {
        Some(element) => element.presence.optional(),
        None => plan
            .roles
            .group_of(id)
            .is_some_and(|group| group::member_optional(group, model_field(plan, id))),
    }
}

/// The field `id` of `plan`.
fn model_field<'m>(plan: &EncodePlan<'m>, id: &str) -> &'m CodecField {
    plan.model
        .fields
        .iter()
        .find(|f| f.id == id)
        .expect("the plan names a field of the codec")
}

/// Whether the encode reads the list `id` of `plan` as the list of its
/// entries: the chain a group of its memberships holds, each arm in a class
/// of the kinds it says of it (docs/adr/0065 §6 R6b), so the encode keeps the
/// one list every such class holds. Any other list it reads as the class of
/// its bound, whose `entries` the list is.
fn kept_list(plan: &EncodePlan<'_>, id: &str) -> bool {
    plan.roles
        .group_of(id)
        .is_some_and(|group| group.chain() == Some(id))
}

/// The entries of the list `id` of `plan`, read into `local`, which holds the
/// list here.
fn list_entries(plan: &EncodePlan<'_>, id: &str, local: &str) -> String {
    if kept_list(plan, id) {
        local.to_string()
    } else {
        format!("{local}.entries")
    }
}

/// The entries of the list `id` of `plan`, read into `local`, which may hold
/// no list: none where it holds none.
fn entries_or_none(plan: &EncodePlan<'_>, id: &str, local: &str) -> String {
    if kept_list(plan, id) {
        format!("({local} ?: emptyList())")
    } else {
        format!("({local}?.entries ?: emptyList())")
    }
}

/// The entries of the chain `id` the value `value` of `plan` holds, a plan
/// [`unlowered`] answers `None` for, as a `List` of sources of its entries'
/// codec in the order the frame holds them, empty where a gate leaves the
/// chain out (docs/adr/0229): the `entries` of the class of its bound, or of
/// the class of its law, which holds them alike. `unlowered` prints a chain
/// that states which entries it admits only where the value holds it as an
/// element of its own.
pub(super) fn chain_entries(plan: &EncodePlan<'_>, l: &LangCtx, id: &str, value: &str) -> String {
    let element = element_of(plan, id)
        .expect("`unlowered` prints a chain that states its admission as an element");
    let content = format!("{value}.{}", l.codec_field_id(id));
    if element.presence.optional() {
        entries_or_none(plan, id, &content)
    } else {
        list_entries(plan, id, &content)
    }
}

/// Whether the Kotlin value of `plan`, a plan [`unlowered`] answers `None` for,
/// holds no field `id` of its own: the encode derives it (docs/adr/0081 §3)
/// and the value does not state it while its content is absent, or a group
/// holds it (docs/adr/0065 §6 R4), which is the value's property.
pub(super) fn derived_field(plan: &EncodePlan<'_>, id: &str) -> bool {
    (derived_fields(plan).contains(id) || plan.roles.group_of(id).is_some())
        && element_of(plan, id).is_none()
}

/// The fields the number the value states as `id` measures, each gated: the
/// value states the number only while none of them is there.
fn stated_contents<'m>(plan: &EncodePlan<'m>, id: &str) -> Vec<&'m CodecField> {
    plan.derivations
        .iter()
        .filter(|derived| matches!(&derived.element, ElementId::Field(field) if field == id))
        .filter_map(|derived| match &derived.by {
            Derive::Number(number) => Some(number),
            _ => None,
        })
        .flat_map(|number| number.measures.iter())
        .map(|measure| match &measure.of {
            Measured::Bytes { field, .. } => *field,
            Measured::Entries { list } => *list,
            Measured::Encoded { body, .. } => *body,
            _ => unreachable!("a number the value states is a length or a count of gated content"),
        })
        .collect()
}

/// The class the Kotlin value of the codec whose data class is `struct_name`
/// holds its element `id` of type `ty` in, where the element is a byte string
/// or a text, which the value holds within its bound (docs/adr/0065 §6 R1).
/// The one place the name is made: the printer declares the class by it and
/// the conformance harness makes a value of it by it.
pub(crate) fn refinement_class(struct_name: &str, id: &str, ty: &SceType) -> String {
    let pascal = filters::to_pascal_case(id.to_string());
    match ty {
        SceType::String => format!("{struct_name}{pascal}Text"),
        _ => format!("{struct_name}{pascal}Bytes"),
    }
}

/// How the Kotlin value holds an element that is no Kotlin type of its own, or
/// a number it states only while its content is absent: the type its property
/// is declared as, the value it holds by default, and what its decode makes it
/// of from the locals it read.
pub(super) struct Held {
    /// The type of the property.
    pub(super) ty: String,
    /// The value it holds by default.
    pub(super) default: String,
    /// What the decode hands the constructor for it.
    pub(super) made: String,
}

/// The Kotlin text the printer gives a codec's file.
pub(super) struct KotlinSource {
    /// Before the value's class: the class of each byte string's and text's
    /// bound and the interface a source of the codec implements.
    pub(super) before: String,
    /// The encode over any source, `encodeSource`, a function of the value's
    /// companion object, at its indentation there.
    pub(super) encode: String,
    /// For each element the value holds in a class of the printer's, and each
    /// number it states while its content is absent, by field id, how it holds
    /// it.
    pub(super) held: BTreeMap<String, Held>,
    /// Whether the file declares a value class, for which it imports
    /// `JvmInline`.
    pub(super) inline: bool,
    /// The class the catch-all arm of the codec's variant holds its tag in
    /// (docs/adr/0065 §6 R3), where the variant has a catch-all: the template
    /// declares the arm with it and its decode makes the tag it read by its
    /// factory.
    pub(super) unknown_tag: Option<String>,
    /// The class of the sealed class of the codec's variant that holds the
    /// catch-all, where its tag and its body are one checked pair
    /// ([`default_pair_declaration`]): the template declares it in place of
    /// the data class of a tag beside a body, and the decode makes it by its
    /// factory.
    pub(super) default_pair: Option<String>,
    /// The statements the value's own `encode`, which a caller hands every
    /// flag input, runs before it writes: each input the value says held to
    /// what it is handed, as a frame of the value says it (docs/adr/0065 §6
    /// R4a), at the indentation of a method's body; empty where the value says
    /// none.
    pub(super) said_held: String,
    /// Each gate group the value holds as one property (docs/adr/0065 §6 R4),
    /// in the order of the plan's groups; its members are no properties of
    /// their own.
    pub(super) groups: Vec<group::GroupField>,
}

/// The statement a printed decode refuses its frame with where the factory of
/// the class of a byte string's, a text's or a list's bound refuses what the
/// decode read (docs/adr/0099, amendment of 2026-11-16): a length outside its
/// bound `LengthOutOfRange` and a count past it `TooManyElements`
/// ([`CodecFailure::over_bound`]), the kinds the decode's own guards refuse
/// such a frame with before the factory is reached.
fn past_bound(kind: BoundKind) -> String {
    CodecFailure::over_bound(kind).raise_stmt(crate::generator::Language::Kotlin)
}

/// The statement a printed decode refuses its frame with where what it read
/// disagrees with what a gate of the frame says of it: a list whose entries
/// break the law they say from the start the frame gave (docs/adr/0065 §6 R8),
/// or a chain that lacks a kind its membership flag says it holds, or holds
/// one the flag says it lacks (R6a, R6b). A gate given where its predicate
/// does not hold is `CodecError.PresentIfMismatch`, the kind the Rust decode
/// answers for a list that breaks its law.
pub(super) const GATE_DISAGREES: &str = "return Decoded.Refused(CodecError.PresentIfMismatch)";

/// How an arm of a group holds a member, always there in it: the type of its
/// property, the value it holds by default, and what the decode makes it of
/// from the local it read.
pub(super) struct Member {
    /// The type of the property.
    pub(super) ty: String,
    /// The value it holds by default.
    pub(super) default: String,
    /// What the decode hands the arm's constructor for it.
    pub(super) made: String,
}

/// How an arm of a group of the codec whose data class is `struct_name` holds
/// `field`, of the abstract type `value`, with the class of its bound declared
/// into `before`, `inline` set where that is a value class: a number as its
/// Kotlin type, a byte string, a text or a list in the class of its bound
/// (docs/adr/0065 §6 R1, R2), and a body as any source of its codec. The decode
/// read the member into a local of the field's own name, `null` where a gate
/// left it out; the arm is made only where the gates say it is there.
fn member_of(
    before: &mut String,
    inline: &mut bool,
    l: &LangCtx,
    imports: &[ImportContext],
    struct_name: &str,
    field: &CodecField,
    value: &Value<'_>,
) -> Member {
    let id = &field.id;
    let local = if field.present_if.is_some() {
        format!("{}!!", l.codec_field_decode_local(id))
    } else {
        l.codec_field_decode_local(id)
    };
    match value {
        Value::Bytes(bound) | Value::Text(bound) => {
            let class = refinement_class(struct_name, id, &field.sce_type);
            let text = matches!(value, Value::Text(_));
            before.push_str(&bounded_class(struct_name, id, &class, bound, text));
            *inline = true;
            Member {
                ty: class.clone(),
                default: format!("{class}.fewest()"),
                made: format!("{class}.of({local}) ?: {}", past_bound(BoundKind::Length)),
            }
        }
        Value::List { codec, bound, .. } => {
            let import = printed_import(imports, codec)
                .expect("`unlowered` prints a list of a printed codec only");
            let class = list_class(struct_name, id);
            before.push_str(&bounded_list_class(
                struct_name,
                id,
                &class,
                bound,
                body_type(import),
            ));
            *inline = true;
            Member {
                ty: class.clone(),
                default: format!("{class}.fewest()"),
                made: format!("{class}.of({local}) ?: {}", past_bound(BoundKind::Count)),
            }
        }
        Value::Body { codec } => {
            let import = printed_import(imports, codec)
                .expect("`unlowered` prints a body of a printed codec only");
            Member {
                ty: format!("{}Source", body_type(import)),
                default: format!("{}()", body_type(import)),
                made: local,
            }
        }
        Value::Scalar(ty) => Member {
            ty: l.type_name(ty).into_owned(),
            default: l.default_expr(ty),
            made: local,
        },
    }
}

/// The data class of the codec a printed import names, which the wildcard
/// import of its package (`ImportContext::include_stmt`) brings into scope with
/// its source interface, `{Type}Source`.
fn body_type(import: &ImportContext) -> &str {
    &import.type_name
}

/// The Kotlin text of the codec `plan`, whose value's data class is
/// `struct_name`; the plan is one [`unlowered`] answers `None` for.
pub(super) fn render(
    plan: &EncodePlan<'_>,
    l: &LangCtx,
    imports: &[ImportContext],
    struct_name: &str,
) -> KotlinSource {
    let mut before = String::new();
    let mut held = BTreeMap::new();
    // Whether the file declares a value class of a bound.
    let mut inline = false;
    // The type the source presents each element as.
    let mut presented: BTreeMap<String, String> = BTreeMap::new();
    for element in &plan.elements {
        let id = &element.field.id;
        let gated = element.presence == Presence::Gated;
        let optional = |ty: String| {
            if gated {
                l.optional_of(&ty).expect("Kotlin wraps the present type")
            } else {
                ty
            }
        };
        // A body is any source of its codec, the interface its file declares;
        // the value holds its codec's data class, which implements it, so the
        // value's property overrides the interface's with a type of its own.
        if let Value::Body { codec } = &element.value {
            let import = printed_import(imports, codec)
                .expect("`unlowered` prints a body of a printed codec only");
            presented.insert(id.clone(), optional(format!("{}Source", body_type(import))));
            continue;
        }
        // The class of the element's bound, and what its factory refusing a
        // value the decode read is refused as.
        let (class, past) = match &element.value {
            Value::Bytes(bound) | Value::Text(bound) => {
                let class = refinement_class(struct_name, id, &element.field.sce_type);
                let text = matches!(element.value, Value::Text(_));
                before.push_str(&bounded_class(struct_name, id, &class, bound, text));
                (class, past_bound(BoundKind::Length))
            }
            // A list of sources of its entries' codec, held to its bound.
            Value::List { codec, bound, law } => {
                let import = printed_import(imports, codec)
                    .expect("`unlowered` prints a list of a printed codec only");
                let class = list_class(struct_name, id);
                before.push_str(&bounded_list_class(
                    struct_name,
                    id,
                    &class,
                    bound,
                    body_type(import),
                ));
                if law.is_none() {
                    (class, past_bound(BoundKind::Count))
                } else {
                    // Held to the law its entries say their inputs by, from the
                    // start the value gives it (docs/adr/0065 §6 R8); the
                    // decode holds what it read to the law from the start the
                    // frame gave.
                    let lawful = lawful_class(struct_name, id);
                    before.push_str(&lawful_declaration(
                        plan,
                        l,
                        imports,
                        struct_name,
                        element.field,
                        law,
                        &class,
                        &lawful,
                    ));
                    inline = true;
                    let local = l.codec_field_id(id);
                    let starts = decoded_starts(plan, l, id, law);
                    let make = |list: &str| {
                        format!(
                            "{lawful}.of({class}.of({list}) ?: {}{starts}) ?: {GATE_DISAGREES}",
                            past_bound(BoundKind::Count)
                        )
                    };
                    let (default, made) = if gated {
                        (
                            "null".to_string(),
                            format!("{local}?.let {{ {} }}", make("it")),
                        )
                    } else {
                        (format!("{lawful}.fewest()"), make(&local))
                    };
                    let ty = optional(lawful);
                    presented.insert(id.clone(), ty.clone());
                    held.insert(id.clone(), Held { ty, default, made });
                    continue;
                }
            }
            _ => {
                let ty = l.type_name(&element.field.sce_type).into_owned();
                // A number the value states only while the content it measures
                // is absent (docs/adr/0058 §1): `null` while it is there, which
                // the encode then derives from it, and the decode gives back
                // `null` where it read any of it.
                if element.presence == Presence::Stated {
                    let ty = l.optional_of(&ty).expect("Kotlin wraps the present type");
                    let absent: Vec<String> = stated_contents(plan, id)
                        .iter()
                        .map(|content| format!("{} == null", l.codec_field_id(&content.id)))
                        .collect();
                    presented.insert(id.clone(), ty.clone());
                    held.insert(
                        id.clone(),
                        Held {
                            ty,
                            default: "null".to_string(),
                            made: format!(
                                "if ({}) {} else null",
                                absent.join(" && "),
                                l.codec_field_id(id)
                            ),
                        },
                    );
                    continue;
                }
                presented.insert(id.clone(), optional(ty));
                continue;
            }
        };
        inline = true;
        let local = l.codec_field_id(id);
        let (default, made) = if gated {
            (
                "null".to_string(),
                format!("{local}?.let {{ {class}.of(it) ?: {past} }}"),
            )
        } else {
            (
                format!("{class}.fewest()"),
                format!("{class}.of({local}) ?: {past}"),
            )
        };
        let ty = optional(class);
        presented.insert(id.clone(), ty.clone());
        held.insert(id.clone(), Held { ty, default, made });
    }

    // Each group, its arms' classes and the classes of its members' bounds,
    // each member held once though several arms may hold it; the chain whose
    // memberships are gates of the group in the class of the kinds each arm
    // says of it (docs/adr/0065 §6 R6b), which the group declares.
    let mut groups = Vec::new();
    for gate_group in plan.groups() {
        let mut members = BTreeMap::new();
        let mut chain = None;
        for id in gate_group.fields() {
            let field = model_field(plan, id);
            if gate_group.chain() == Some(id) {
                let Value::List { codec, bound, .. } = plan.value(field) else {
                    unreachable!("the chain whose memberships are gates is a list")
                };
                let import = printed_import(imports, codec)
                    .expect("`unlowered` prints a chain of a printed codec only");
                // The entry of the kind the one gate on a bare entry names.
                let named = if gate_group.member_is_bare() {
                    gate_group
                        .members()
                        .next()
                        .map(|(_, key)| named_entry(l, import, key))
                } else {
                    None
                };
                chain = Some(group::HeldChain {
                    field,
                    entry: body_type(import).to_string(),
                    bound,
                    kind: entry_identifier(plan, l, id, "entry"),
                    named,
                });
                continue;
            }
            members.insert(
                id.to_string(),
                member_of(
                    &mut before,
                    &mut inline,
                    l,
                    imports,
                    struct_name,
                    field,
                    &plan.value(field),
                ),
            );
        }
        groups.push(group::declare(
            plan,
            l,
            struct_name,
            gate_group,
            &members,
            chain.as_ref(),
            &mut before,
        ));
    }

    // The tag a catch-all arm holds, within the tags no arm names and, where
    // the tag leaves flags out (docs/adr/0100 §1.1), setting none of their
    // bits, the partition's own.
    let except = plan
        .tag
        .as_ref()
        .filter(|tag| tag.is_masked())
        .map_or(0, |tag| tag.excepted_bits());
    let unknown_tag = crate::forge::codec_totality::unknown_tag(plan.model).map(|unknown| {
        let class = unknown_tag_class(struct_name);
        before.push_str(&unknown_tag_declaration(
            struct_name,
            &class,
            &unknown,
            except,
            l,
        ));
        inline = true;
        class
    });
    // The catch-all's tag and body as one checked pair, where its body's arm
    // is chosen by bits of the tag (docs/adr/0100 §1.2).
    let default_pair = unknown_tag
        .as_deref()
        .and_then(|tag| default_pair_declaration(plan, imports, struct_name, tag));

    // The flags a parent may set in place of the value's.
    before.push_str(&overrides_declaration(plan, l, struct_name));

    // The source: what the encode reads, each element by the property a value
    // holds it in, `null` where a gate leaves it out, and the arm of the
    // variant the value holds, each arm a source of its codec.
    before.push_str(&format!(
        "/// The elements a value of [{struct_name}] presents, which its encode reads\n\
         /// (docs/adr/0081 §2): any object that presents them is a source of it, which\n\
         /// [{struct_name}.encodeSource] writes. The encode derives every other element\n\
         /// of the frame.\n\
         interface {struct_name}Source"
    ));
    if plan.elements.is_empty() && plan.arms.is_empty() && groups.is_empty() {
        before.push('\n');
    } else {
        before.push_str(" {\n");
        for element in &plan.elements {
            let id = &element.field.id;
            before.push_str(&format!(
                "    val {}: {}\n",
                l.codec_field_id(id),
                presented[id]
            ));
        }
        for gate_group in &groups {
            before.push_str(&format!("    val {}: {}\n", gate_group.name, gate_group.ty));
        }
        if !plan.arms.is_empty() {
            before.push_str(&format!(
                "    val {VARIANT_PROPERTY}: {}\n",
                variant_class(struct_name)
            ));
        }
        before.push_str("}\n");
    }

    KotlinSource {
        before: before.trim_end_matches('\n').to_string(),
        encode: encode_source(plan, l, imports, struct_name),
        said_held: plan
            .said
            .iter()
            .map(|said| {
                let (handed, says) = (
                    input_name(&said.input.name),
                    said_function(&said.input.name),
                );
                // A value that says nothing of the input disagrees with
                // nothing it is handed (docs/adr/0065 §6 R4e).
                let test = if plan.roles.says_input_partly(&said.input.name) {
                    format!("{says}(this).let {{ it != null && it != {handed} }}")
                } else {
                    format!("{handed} != {says}(this)")
                };
                format!("        if ({test}) return CodecError.PresentIfMismatch\n")
            })
            .collect(),
        held,
        inline,
        unknown_tag,
        default_pair,
        groups,
    }
}

/// The property a value presents the arm of its variant by, as the template's
/// data class holds it.
const VARIANT_PROPERTY: &str = crate::scxml_identifier::VARIANT_MEMBER;

/// The sealed class the Kotlin value of the codec whose data class is
/// `struct_name` holds the arm of its variant in, as the template declares it.
pub(crate) fn variant_class(struct_name: &str) -> String {
    format!("{struct_name}Variant")
}

/// The class of the sealed class of `struct_name`'s variant that holds the arm
/// whose codec is imported as `codec`, or the catch-all where `codec` is
/// `None`, as the template declares it ([`variant_arm_name`]).
pub(crate) fn arm_class(struct_name: &str, codec: Option<&str>) -> String {
    format!("{}.{}", variant_class(struct_name), variant_arm_name(codec))
}

/// The class the catch-all arm of the variant of the codec whose data class is
/// `struct_name` holds its tag in (docs/adr/0065 §6 R3), named as every backend
/// names it ([`super::rust_source::unknown_tag_type`]). The one place the
/// Kotlin name is made: the printer declares the class by it, the template
/// types the arm with it, and the conformance harness makes a value of it.
pub(crate) fn unknown_tag_class(struct_name: &str) -> String {
    super::rust_source::unknown_tag_type(struct_name)
}

/// The value class `class` the catch-all arm of `struct_name`'s variant holds
/// its tag in: a private constructor over the tag's type, and `of`, which
/// makes a value only of a tag the bits it is read from hold and no arm
/// names, so the catch-all a value holds is written and read back as the
/// catch-all (docs/adr/0065 §6 R3), and the encode refuses nothing of it. A
/// tag that leaves the bits `except` of its field out (`tag-except`,
/// docs/adr/0100 §1.1) sets none of them, so `of` refuses a tag that does and
/// `fewest` is the least tag of that domain; `except` is 0 for any other.
fn unknown_tag_declaration(
    struct_name: &str,
    class: &str,
    unknown: &crate::forge::codec_totality::UnknownTag,
    except: u64,
    l: &LangCtx,
) -> String {
    let ty = l.type_name(&unknown.ty).into_owned();
    let bits = CarrierBits::of(&unknown.ty);
    let viewed = bits.viewed("tag");
    // The tags the arms name, each run of consecutive ones a range.
    let known: Vec<String> = unknown
        .known_runs()
        .iter()
        .map(|&(first, last)| {
            if first == last {
                bits.literal(first)
            } else {
                format!("in {}..{}", bits.literal(first), bits.literal(last))
            }
        })
        .collect();
    let within = match unknown.max_below_type() {
        Some(max) => format!(
            "if ({viewed} <= {}) {class}(tag) else null",
            bits.literal(max)
        ),
        None => format!("{class}(tag)"),
    };
    let within = if except == 0 {
        within
    } else {
        format!(
            "if (({viewed} and {}) != {}) null else {within}",
            bits.literal(except),
            bits.literal(0)
        )
    };
    let of = if known.is_empty() {
        format!(" =\n            {within}")
    } else {
        format!(
            " =\n            when ({viewed}) {{\n\
             \x20               {} -> null\n\
             \x20               else -> {within}\n\
             \x20           }}",
            known.join(", ")
        )
    };
    let fewest = (0..=unknown.max())
        .find(|tag| unknown.admits(*tag) && *tag & except == 0)
        .expect("a variant whose every tag an arm names has no reachable catch-all (codec/variant-arm-unreachable)");
    let fewest = match bits.back {
        Some(back) => format!("{}.{back}()", bits.literal(fewest)),
        None => bits.literal(fewest),
    };
    let wide = ulong_of("tag", &unknown.ty);
    let left_out = if except == 0 {
        String::new()
    } else {
        format!(
            "/// The tag leaves the bits 0x{except:X} of its field out (`tag-except`,\n\
             /// docs/adr/0100 §1.1), so no tag of it sets one of them.\n"
        )
    };
    format!(
        "/// The tag the catch-all arm of [{struct_name}]'s variant holds: one the bits\n\
         /// the tag is read from hold and no arm names, held to that where a value of\n\
         /// it is made (docs/adr/0065 §6 R3, docs/adr/0081 §2), so the catch-all a value\n\
         /// holds is written and read back as the catch-all.\n\
         {left_out}\
         @JvmInline\n\
         value class {class} private constructor(val tag: {ty}) {{\n\
         \x20   /// The tag as a `ULong`, the type an encode derives a tag in.\n\
         \x20   val {UNKNOWN_TAG_WIDE}: ULong\n\
         \x20       get() = {wide}\n\
         \n\
         \x20   companion object {{\n\
         \x20       /// `tag` as a value of the catch-all, or `null` where an arm names it or the\n\
         \x20       /// bits the tag is read from do not hold it.\n\
         \x20       fun of(tag: {ty}): {class}?{of}\n\
         \n\
         \x20       /// The least tag no arm names: what a catch-all made by default holds.\n\
         \x20       fun fewest(): {class} = {class}({fewest})\n\
         \x20   }}\n\
         }}\n\n"
    )
}

/// The tag of the arm the variant of `subject`, a source of the codec whose
/// data class is `held`, holds, as a `ULong`: the tag `arms` gives each arm, and
/// the tag the catch-all holds where the variant has one (`catch_all`). Of the
/// catch-all's tag, the bits of `mask` that a carrier's flag takes, or, with
/// none, the tag whole, which is what names the arm. The one reading of a
/// body's arm, by a parent that derives its carrier's bits from it and by a
/// catch-all's pair that holds its body to the arm its tag names (docs/adr/0100
/// §1.2). The `when` is exhaustive over the body's sealed class.
fn body_arm_bits(
    held: &str,
    subject: &str,
    arms: &[TagArm],
    catch_all: bool,
    mask: Option<u64>,
) -> String {
    let mut cases = String::new();
    for arm in arms {
        cases.push_str(&format!(
            "    is {} -> 0x{:X}uL\n",
            arm_class(held, Some(arm.codec.as_str())),
            arm.tag
        ));
    }
    if catch_all {
        let taken = mask.map_or(String::new(), |mask| format!(" and 0x{mask:X}uL"));
        cases.push_str(&format!(
            "    is {} -> _v.tag.{UNKNOWN_TAG_WIDE}{taken}\n",
            arm_class(held, None)
        ));
    }
    // The body is named only where the catch-all reads its tag off it.
    let subject = if catch_all {
        format!("val _v = {subject}.{VARIANT_PROPERTY}")
    } else {
        format!("{subject}.{VARIANT_PROPERTY}")
    };
    format!("when ({subject}) {{\n{cases}}}")
}

/// The class of the sealed class of `struct_name`'s variant that holds the
/// catch-all where its body's arm is chosen by bits inside the tag
/// (`DispatchBits::Held`, docs/adr/0100 §1.2), `tag_class` the class of its
/// tag: the pair of the tag and the body, made only by `of`, which refuses a
/// body whose arm is not the one those bits name, so no value holds a tag and
/// a body that disagree: the tag of the body's arm is compared whole, since a
/// catch-all that holds a tag past those bits is not the arm they name. A
/// refinement of the pair, as a value class of a bound
/// is of its bytes (docs/adr/0081 §1.2): its constructor is private, and it
/// compares as a data class does. `None` where the catch-all holds its tag
/// beside a body it is not checked against.
fn default_pair_declaration(
    plan: &EncodePlan<'_>,
    imports: &[ImportContext],
    struct_name: &str,
    tag_class: &str,
) -> Option<String> {
    let dispatch = held_default(plan)?;
    let import = printed_import(imports, &dispatch.codec)?;
    // Written by its package: inside the sealed class an arm's class may
    // share the name of the codec it holds.
    let held = kotlin_qualified(&import.document_name, body_type(import));
    let flag = dispatch.flag;
    let mask = flag_bits(0, flag.width);
    let pair = variant_arm_name(None);
    let variant = variant_class(struct_name);
    let arm_bits = body_arm_bits(&held, "body", &dispatch.arms, dispatch.catch_all, None)
        .replace('\n', "\n                ");
    Some(format!(
        "    /// The catch-all arm of [{struct_name}]'s variant: a tag no arm names and the\n\
         \x20   /// body it holds, whose arm is chosen by the bits of `{carrier}.{flag_name}` inside\n\
         \x20   /// the tag (docs/adr/0100 §1.2). A pair is made by [of], which refuses a body\n\
         \x20   /// whose arm is not the one those bits name, so no value holds a tag and a\n\
         \x20   /// body that disagree.\n\
         \x20   class {pair} private constructor(val tag: {tag_class}, val body: {held}Source) : {variant}() {{\n\
         \x20       override fun equals(other: Any?): Boolean =\n\
         \x20           other is {pair} && other.tag == tag && other.body == body\n\
         \n\
         \x20       override fun hashCode(): Int = 31 * tag.hashCode() + body.hashCode()\n\
         \n\
         \x20       override fun toString(): String = \"{pair}(tag=$tag, body=$body)\"\n\
         \n\
         \x20       companion object {{\n\
         \x20           /// `tag` and `body` as the catch-all's value, or `null` where the arm\n\
         \x20           /// `body` holds is not the one the bits of `tag` name.\n\
         \x20           fun of(tag: {tag_class}, body: {held}Source): {pair}? {{\n\
         \x20               val named = (tag.{UNKNOWN_TAG_WIDE} shr {bit}) and 0x{mask:X}uL\n\
         \x20               val held = {arm_bits}\n\
         \x20               return if (held == named) {pair}(tag, body) else null\n\
         \x20           }}\n\
         \x20       }}\n\
         \x20   }}",
        carrier = dispatch.carrier.id,
        flag_name = flag.name,
        bit = flag.bit,
    ))
}

/// The class the Kotlin value of the codec whose data class is `struct_name`
/// holds its list `id` in, within its bound (docs/adr/0065 §6 R2). The one
/// place the name is made, as [`refinement_class`] is for a byte string.
pub(crate) fn list_class(struct_name: &str, id: &str) -> String {
    format!(
        "{struct_name}{}List",
        filters::to_pascal_case(id.to_string())
    )
}

/// The declaration of the most a bound's companion names, `MOST`, of `most`
/// entries or bytes: an `Int`, the type a size is read in, where it holds the
/// most, and a `Long` where the most lies past it, as a protocol's bound of
/// 2^32 - 1 bytes does. A size, an `Int`, is compared with either.
fn most_const(most: u64) -> String {
    if most <= i32::MAX as u64 {
        format!("const val MOST: Int = {most}")
    } else {
        format!("const val MOST: Long = {most}L")
    }
}

/// What the class of a list held within a bound says of it (docs/adr/0065 §6
/// R2, R7): the bound in words, the constants of its companion that name it,
/// the test of `entries.size` it makes, and how many entries a value made by
/// default holds.
struct ListBound {
    /// The bound in words.
    held: String,
    /// The companion's `LEAST` and `MOST`, each where the bound names it.
    consts: String,
    /// The test of `entries.size`, `None` where the bound holds every count.
    test: Option<String>,
    /// The fewest entries the bound holds.
    least: u64,
}

impl ListBound {
    fn of(bound: &Bound) -> Self {
        let least = bound.least;
        let held = match (least, bound.most) {
            (0, Some(most)) => format!("0 to {most} entries"),
            (_, Some(most)) => format!("{least} to {most} entries"),
            (0, None) => "any number of entries, the protocol stating no most".to_string(),
            (_, None) => format!("{least} or more entries, the protocol stating no most"),
        };
        let mut consts = String::new();
        if least > 0 {
            consts.push_str(&format!(
                "\n\
                 \x20       /// The fewest entries a value holds.\n\
                 \x20       const val LEAST: Int = {least}\n"
            ));
        }
        if let Some(most) = bound.most {
            consts.push_str(&format!(
                "\n\
                 \x20       /// The most entries a value holds.\n\
                 \x20       {}\n",
                most_const(most)
            ));
        }
        // Only the comparisons the bound makes: a least of zero holds every
        // count, and no most none above it.
        let test = match (least, bound.most) {
            (0, None) => None,
            (0, Some(_)) => Some("entries.size <= MOST".to_string()),
            (_, None) => Some("entries.size >= LEAST".to_string()),
            (_, Some(_)) => Some("entries.size in LEAST..MOST".to_string()),
        };
        ListBound {
            held,
            consts,
            test,
            least,
        }
    }

    /// The fewest entries the bound holds, each `entry`, a value made by
    /// default of the entries' codec's data class: no entry where the least is
    /// zero.
    fn fewest(&self, entry: &str) -> String {
        if self.least == 0 {
            "emptyList()".to_string()
        } else {
            format!("List(LEAST) {{ {entry}() }}")
        }
    }

    /// What `fewest` holds, in words.
    fn fewest_words(&self) -> &'static str {
        if self.least == 0 {
            "No entry"
        } else {
            "The fewest entries the bound holds, each made by default"
        }
    }
}

/// The value class a list `id` of `struct_name` is held in, `class`, within
/// `bound`, of sources of its entries' codec, whose data class is `entry`: a
/// private constructor, and `of`, which makes a value only of entries within
/// the bound, copied into a list of its own, so no list it was made of can
/// grow it past its bound after. A value made by default holds the fewest
/// entries the bound holds, each made by default: a chain closed by its
/// entries' flag holds one at least (docs/adr/0065 §6 R7).
fn bounded_list_class(
    struct_name: &str,
    id: &str,
    class: &str,
    bound: &Bound,
    entry: &str,
) -> String {
    bounded_list_of(
        struct_name,
        id,
        class,
        bound,
        &format!("{entry}Source"),
        entry,
    )
}

/// The value class [`bounded_list_class`] declares, of entries of the type
/// `source`, a value made by default holding the fewest entries the bound
/// holds, each `entry()`: the one declaration of a list held within its bound,
/// whether its entries are sources of a codec or the records a CBOR map holds
/// (docs/adr/0085, Landing order step 3a).
fn bounded_list_of(
    struct_name: &str,
    id: &str,
    class: &str,
    bound: &Bound,
    source: &str,
    entry: &str,
) -> String {
    let bound = ListBound::of(bound);
    let of = match &bound.test {
        Some(test) => format!(" =\n            if ({test}) {class}(entries.toList()) else null"),
        None => format!(" = {class}(entries.toList())"),
    };
    format!(
        "/// The `{id}` element of [{struct_name}], {held}, held to that bound where a\n\
         /// value of it is made (docs/adr/0065 §6 R2, docs/adr/0081 §2): its constructor is\n\
         /// private and [of] makes a value only of entries within the bound, which it\n\
         /// copies, so no list it was made of can grow it past its bound after.\n\
         @JvmInline\n\
         value class {class} private constructor(val entries: List<{source}>) : \
         com.sce.forge.runtime.Counted {{\n\
         \x20   /// How many entries the list holds, the count a frame writes of it.\n\
         \x20   override val size: Int\n\
         \x20       get() = entries.size\n\
         \n\
         \x20   companion object {{{consts}\n\
         \x20       /// `entries` as a value of the bound, or `null` where they lie outside it.\n\
         \x20       fun of(entries: List<{source}>): {class}?{of}\n\
         \n\
         \x20       /// {words}: what a value made by default holds.\n\
         \x20       fun fewest(): {class} = {class}({fewest})\n\
         \x20   }}\n\
         }}\n\n",
        held = bound.held,
        consts = bound.consts,
        words = bound.fewest_words(),
        fewest = bound.fewest(entry),
    )
}

/// The class the Kotlin value of the codec whose data class is `struct_name`
/// holds its list `id` in where the list's entries say the inputs it hands
/// them (docs/adr/0065 §6 R8): the list, in the class of its bound, and the
/// start of its law. The one place the name is made, as [`list_class`] is.
pub(crate) fn lawful_class(struct_name: &str, id: &str) -> String {
    format!(
        "{struct_name}{}Lawful",
        filters::to_pascal_case(id.to_string())
    )
}

/// The property of a class [`lawful_class`] names that holds where the law
/// over the input `input` its entries say starts: the value the list hands
/// every entry for it.
pub(crate) fn start_property(input: &str) -> String {
    format!("start{}", filters::to_pascal_case(input.to_string()))
}

/// The arguments after the list a decode hands `of` of the class of the
/// lawful list `id` of `plan` (docs/adr/0065 §6 R8): for each input of `law`
/// the list hands every entry, where the frame the decode read starts it,
/// the flag of a carrier the input is bound to, read off the local the
/// decode read the carrier into, or the codec's own input it is handed.
fn decoded_starts(plan: &EncodePlan<'_>, l: &LangCtx, id: &str, law: &Law) -> String {
    law.inputs
        .iter()
        .filter(|input| matches!(input.automaton, Automaton::Uniform))
        .map(|input| {
            let bound = plan
                .roles
                .list_laws
                .iter()
                .find(|held| {
                    held.binder.input == input.input
                        && matches!(&held.binder.site, BindSite::List { field } if field == id)
                })
                .expect("a list's law over an input it hands every entry is bound");
            let start = match &bound.against {
                InputValue::Carrier { carrier, flag } => {
                    let def = flag_def(plan, carrier, flag);
                    let bits = CarrierBits::of(&carrier_field(plan, carrier).sce_type);
                    format!(
                        "(({} shr {}) and {}) != {}",
                        bits.viewed(&l.codec_field_decode_local(carrier)),
                        def.bit,
                        bits.literal(1),
                        bits.literal(0)
                    )
                }
                InputValue::Input { name } => format!("{}.toUInt() != 0u", input_name(name)),
                InputValue::PreviousEntry { .. } => {
                    unreachable!("an input the entry before decides starts fixed")
                }
            };
            format!(", {} = {start}", start_property(&input.input))
        })
        .collect()
}

/// The class `class` the list `field` of `plan`, whose data class is
/// `struct_name`, is held in where its entries say the inputs it hands them
/// (docs/adr/0065 §6 R8), as the Rust and C++ runtimes' `Lawful` holds it: the
/// list in `list`, the class of its bound, and for each input it hands every
/// entry the start, the value it hands them. Its constructor is private and
/// `of` makes a value only of a list whose entries follow `law` from the
/// start: each entry says an input the list hands every entry as the start
/// says it, and one a chain hands from the entry before set exactly where the
/// entry before is of the kind, the first clear; an entry that says nothing
/// of an input follows any state (§6 R8b). A value made by default holds the
/// fewest entries of the bound, from the start the first of them says.
#[allow(clippy::too_many_arguments)]
fn lawful_declaration(
    plan: &EncodePlan<'_>,
    l: &LangCtx,
    imports: &[ImportContext],
    struct_name: &str,
    field: &CodecField,
    law: &Law,
    list: &str,
    class: &str,
) -> String {
    let id = &field.id;
    let alias = held_alias(plan, field);
    let entry = body_type(
        printed_import(imports, alias).expect("`unlowered` prints a list of a printed codec only"),
    );
    let source = format!("{entry}Source");
    // What the entry `of` says of `input`, by its codec's function: a `UByte`,
    // or a `UByte?` where it says it in some of its values only.
    let said = |input: &str, of: &str| format!("{entry}.{}({of})", said_function(input));
    let uniform: Vec<&str> = law
        .inputs
        .iter()
        .filter(|input| matches!(input.automaton, Automaton::Uniform))
        .map(|input| input.input.as_str())
        .collect();
    let mut states = String::new();
    let mut checks = String::new();
    let mut steps = String::new();
    for input in &law.inputs {
        let state = match input.automaton {
            Automaton::Uniform => start_property(&input.input),
            Automaton::AfterKey { id: kind } => {
                let state = format!("after{}", filters::to_pascal_case(input.input.clone()));
                states.push_str(&format!("            var {state} = false\n"));
                steps.push_str(&format!(
                    "                {state} = kind(entry) == 0x{kind:X}uL\n"
                ));
                state
            }
        };
        let says = said(&input.input, "entry");
        checks.push_str(&if says_partly(imports, alias, &input.input) {
            format!(
                "                {says}?.let {{ if ((it.toUInt() != 0u) != {state}) return null }}\n"
            )
        } else {
            format!("                if (({says}.toUInt() != 0u) != {state}) return null\n")
        });
    }
    let kind = if steps.is_empty() {
        String::new()
    } else {
        format!(
            "\n\
             \x20       /// The kind of `entry`: the identifier the chain tells its entries apart by.\n\
             \x20       private fun kind(entry: {source}): ULong = {}\n",
            entry_identifier(plan, l, id, "entry")
        )
    };
    let properties: String = uniform
        .iter()
        .map(|input| {
            format!(
                "    /// The value of the input `{input}` the list hands every entry: where its\n\
                 \x20   /// law starts.\n\
                 \x20   val {}: Boolean,\n",
                start_property(input)
            )
        })
        .collect();
    let parameters: String = uniform
        .iter()
        .map(|input| format!(", {}: Boolean", start_property(input)))
        .collect();
    let passed: String = uniform
        .iter()
        .map(|input| format!(", {}", start_property(input)))
        .collect();
    let equal: String = uniform
        .iter()
        .map(|input| {
            let p = start_property(input);
            format!(" && other.{p} == {p}")
        })
        .collect();
    let hash = uniform
        .iter()
        .fold("list.hashCode()".to_string(), |h, input| {
            format!("31 * ({h}) + {}.hashCode()", start_property(input))
        });
    let shown: String = uniform
        .iter()
        .map(|input| {
            let p = start_property(input);
            format!(", {p}=${p}")
        })
        .collect();
    // The start of the fewest entries: what the first of them says, else
    // clear, as the C++ `Uniform::start_of` reads it.
    let (first, fewest_starts) = if uniform.is_empty() {
        (String::new(), String::new())
    } else {
        (
            "\x20           val first = list.entries.firstOrNull()\n".to_string(),
            uniform
                .iter()
                .map(|input| {
                    format!(
                        ", (first?.let {{ {} }}?.toUInt() ?: 0u) != 0u",
                        said(input, "it")
                    )
                })
                .collect(),
        )
    };
    format!(
        "/// The `{id}` element of [{struct_name}], its entries held to the law they say\n\
         /// their inputs by (docs/adr/0065 §6 R8, docs/adr/0081 §2): its constructor is\n\
         /// private and [of] makes a value only of a list whose entries follow the law\n\
         /// from the start the value gives it, so the encode, which writes the flags the\n\
         /// list hands its entries from the start, refuses nothing of it.\n\
         class {class} private constructor(\n\
         \x20   /// The list, within its bound.\n\
         \x20   val list: {list},\n\
         {properties}\
         ) : com.sce.forge.runtime.Counted {{\n\
         \x20   /// The entries the list holds.\n\
         \x20   val entries: List<{source}>\n\
         \x20       get() = list.entries\n\
         \n\
         \x20   /// How many entries the list holds, the count a frame writes of it.\n\
         \x20   override val size: Int\n\
         \x20       get() = list.size\n\
         \n\
         \x20   override fun equals(other: Any?): Boolean =\n\
         \x20       other is {class} && other.list == list{equal}\n\
         \n\
         \x20   override fun hashCode(): Int = {hash}\n\
         \n\
         \x20   override fun toString(): String = \"{class}(list=$list{shown})\"\n\
         \n\
         \x20   companion object {{{kind}\n\
         \x20       /// `list` as a value of the law from the start given, or `null` where an\n\
         \x20       /// entry says a value other than the one its place asks of it.\n\
         \x20       fun of(list: {list}{parameters}): {class}? {{\n\
         {states}\
         \x20           for (entry in list.entries) {{\n\
         {checks}\
         {steps}\
         \x20           }}\n\
         \x20           return {class}(list{passed})\n\
         \x20       }}\n\
         \n\
         \x20       /// The fewest entries of the bound, each made by default, from the start\n\
         \x20       /// the first of them says: what a value made by default holds.\n\
         \x20       fun fewest(): {class} {{\n\
         \x20           val list = {list}.fewest()\n\
         {first}\
         \x20           return checkNotNull(of(list{fewest_starts})) {{ \"the entries made by default follow the law\" }}\n\
         \x20       }}\n\
         \x20   }}\n\
         }}\n\n"
    )
}

/// The value class a byte string or a text (`text`) `id` of `struct_name` is
/// held in, `class`, within `bound`: a private constructor, and `of`, which
/// makes a value only of bytes, or of a text whose UTF-8 bytes, within the
/// bound. A text no UTF-8 holds (one with a lone surrogate) is no value of it.
fn bounded_class(struct_name: &str, id: &str, class: &str, bound: &Bound, text: bool) -> String {
    let least = bound.least;
    let (unit, of_what, holder, size) = if text {
        ("UTF-8 bytes", "a text", "text: String", "size")
    } else {
        ("bytes", "bytes", "bytes: ByteArray", "bytes.size")
    };
    let held = match bound.most {
        Some(most) => format!("{least} to {most} {unit}"),
        None => format!("{least} or more {unit}, the protocol stating no most"),
    };
    let most = bound.most.map_or_else(String::new, |most| {
        format!(
            "\n\
             \x20       /// The most {unit} a value holds.\n\
             \x20       {}\n",
            most_const(most)
        )
    });
    // Only the comparisons the bound makes: a least of zero holds every count,
    // and no most none above it.
    let test = match (least, bound.most) {
        (0, None) => None,
        (0, Some(_)) => Some(format!("{size} <= MOST")),
        (_, None) => Some(format!("{size} >= LEAST")),
        (_, Some(_)) => Some(format!("{size} in LEAST..MOST")),
    };
    let argument = if text { "text" } else { "bytes" };
    let of = match (text, test) {
        (false, Some(test)) => format!(" =\n            if ({test}) {class}(bytes) else null"),
        (false, None) => format!(" = {class}(bytes)"),
        // A text's bound is counted in the bytes UTF-8 encodes it to, as every
        // backend counts a text's length on the wire.
        (true, Some(test)) => format!(
            " {{\n\
             \x20           val size = com.sce.forge.runtime.Utf8.size(text) ?: return null\n\
             \x20           return if ({test}) {class}(text) else null\n\
             \x20       }}"
        ),
        (true, None) => format!(
            " =\n            if (com.sce.forge.runtime.Utf8.size(text) != null) {class}(text) else null"
        ),
    };
    let fewest = if text {
        format!("{class}(\"\\u0000\".repeat(LEAST))")
    } else {
        format!("{class}(ByteArray(LEAST))")
    };
    format!(
        "/// The `{id}` element of [{struct_name}], {held}, held to that bound where a\n\
         /// value of it is made (docs/adr/0077 §3, docs/adr/0081 §2): its constructor is\n\
         /// private and [of] makes a value only of {of_what} within the bound. The value it\n\
         /// holds cannot change after, so a value holds its bound for as long as it lives.\n\
         @JvmInline\n\
         value class {class} private constructor(val {holder}) {{\n\
         \x20   companion object {{\n\
         \x20       /// The fewest {unit} a value holds.\n\
         \x20       const val LEAST: Int = {least}\n\
         {most}\n\
         \x20       /// `{argument}` as a value of the bound, or `null` where it lies outside it.\n\
         \x20       fun of({holder}): {class}?{of}\n\
         \n\
         \x20       /// The fewest {unit} the bound holds, each zero: what a value made by\n\
         \x20       /// default holds.\n\
         \x20       fun fewest(): {class} = {fewest}\n\
         \x20   }}\n\
         }}\n\n"
    )
}

/// `count` converted to the Kotlin type of `ty`, the type of the field a
/// derived number goes into; `count` is an `Int`.
fn int_as(count: &str, ty: &SceType) -> String {
    let conversion = match ty {
        SceType::Uint8 => "toUByte",
        SceType::Uint16 => "toUShort",
        SceType::Uint32 => "toUInt",
        SceType::Uint64 => "toULong",
        SceType::Int8 => "toByte",
        SceType::Int16 => "toShort",
        SceType::Int64 => "toLong",
        // Already an `Int`, which a conversion would only repeat.
        _ => return count.to_string(),
    };
    if count.contains(' ') {
        format!("({count}).{conversion}()")
    } else {
        format!("{count}.{conversion}()")
    }
}

/// How the bits of a carrier of type `ty` are worked on: the unsigned type of
/// its width (`UInt`, or `ULong` for 64 bits) and the conversions into it and
/// back, each `None` where the carrier is that type already. Unsigned, so a
/// mask of the top bit is a literal of the type.
struct CarrierBits {
    /// Whether the carrier is worked on as a `ULong`.
    wide: bool,
    /// The conversion into the unsigned type.
    view: Option<&'static str>,
    /// The conversion back to the carrier's type.
    back: Option<&'static str>,
}

impl CarrierBits {
    fn of(ty: &SceType) -> Self {
        let (wide, view, back) = match ty {
            SceType::Uint8 => (false, Some("toUInt"), Some("toUByte")),
            SceType::Uint16 => (false, Some("toUInt"), Some("toUShort")),
            SceType::Uint32 => (false, None, None),
            SceType::Uint64 => (true, None, None),
            SceType::Int8 => (false, Some("toUInt"), Some("toByte")),
            SceType::Int16 => (false, Some("toUInt"), Some("toShort")),
            SceType::Int64 => (true, Some("toULong"), Some("toLong")),
            _ => (false, Some("toUInt"), Some("toInt")),
        };
        CarrierBits { wide, view, back }
    }

    /// `value` as the unsigned type.
    fn viewed(&self, value: &str) -> String {
        match self.view {
            Some(view) => format!("{value}.{view}()"),
            None => value.to_string(),
        }
    }

    /// `n` as a literal of the unsigned type.
    fn literal(&self, n: u64) -> String {
        if self.wide {
            format!("0x{n:X}uL")
        } else {
            format!("0x{n:X}u")
        }
    }
}

/// `value`, the local an element of bytes or of a text (`text`) is read into,
/// as the bytes it is written as.
fn wire_bytes(value: &str, text: bool) -> String {
    if text {
        format!("{value}.text.encodeToByteArray()")
    } else {
        format!("{value}.bytes")
    }
}

/// One write of the encode at the body's indentation, its sink's failure
/// answered at once.
fn written(call: &str) -> String {
    format!("{call}?.let {{ return it }}\n")
}

/// Each line of `body` one level deeper.
fn indented(body: &str) -> String {
    body.lines()
        .map(|line| {
            if line.is_empty() {
                "\n".to_string()
            } else {
                format!("    {line}\n")
            }
        })
        .collect()
}

/// The encode of `struct_name` over any source of it, a function of the value's
/// companion object: each element read once off the source into a local, each
/// derived number made from what it measures and each derived flag folded into
/// its carrier, then the writes in wire order. A function of the companion
/// object and not a method of the value, so it writes any source, and a
/// property of the value cannot take its name.
fn encode_source(
    plan: &EncodePlan<'_>,
    l: &LangCtx,
    imports: &[ImportContext],
    struct_name: &str,
) -> String {
    let numbers = derived_numbers(plan);
    // A number the value states while its content is absent is derived where
    // the content is there; every other is derived always.
    let (stated, derived): (Vec<&String>, Vec<&String>) = numbers
        .iter()
        .partition(|id| element_of(plan, id).is_some() || plan.roles.group_of(id).is_some());
    let named = |ids: &[&String]| {
        ids.iter()
            .map(|id| format!("`{}`", l.codec_field_id(id)))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut derives = String::new();
    if !derived.is_empty() {
        derives.push_str(&format!(
            " It derives {} from what each measures, and never reads it off the\n/// source.",
            named(&derived)
        ));
    }
    if !stated.is_empty() {
        derives.push_str(&format!(
            " It derives {} where what it measures is there, and reads what\n/// the source \
             states where none is.",
            named(&stated)
        ));
    }
    // The elements the body reads, which are read off the source once, before
    // the first write.
    let reads: RefCell<BTreeSet<String>> = RefCell::new(BTreeSet::new());
    let element = |id: &str| -> String {
        reads.borrow_mut().insert(id.to_string());
        format!("_e_{}", l.codec_field_id(id))
    };
    // The flag inputs the body reads, each a parameter of the encode.
    let inputs_read: RefCell<BTreeSet<String>> = RefCell::new(BTreeSet::new());
    let input = |name: &str| -> String {
        inputs_read.borrow_mut().insert(name.to_string());
        input_name(name)
    };
    // The groups the body reads whole, by their place among the plan's groups,
    // each read off the source once, before the first write, as `_g_<group>`;
    // a member of one is read off the arm the value holds as `_e_<member>`.
    let groups_read: RefCell<BTreeSet<usize>> = RefCell::new(BTreeSet::new());
    let group_local = |at: usize| -> String {
        groups_read.borrow_mut().insert(at);
        format!("_g_{}", group::group_property(&plan.groups()[at]))
    };
    // Whether the body reads the arm of the variant the value holds, which is
    // read off the source once, before the first write, as `_r_body`.
    let variant_read = Cell::new(false);
    let variant = || -> &'static str {
        variant_read.set(true);
        VARIANT_LOCAL
    };
    let is_text = |field: &CodecField| field.sce_type == SceType::String;
    // The data class of the codec whose companion's `encodeSource` writes the
    // body `field`, or each entry of the list `field`.
    let body_writer = |field: &CodecField| -> String {
        let import = printed_import(imports, held_alias(plan, field))
            .expect("`unlowered` prints a codec it holds printed");
        body_type(import).to_string()
    };
    // A codec it holds can refuse the value as it is written, so the frame is
    // written whole first and handed to the caller's sink only once it is, as
    // a count over a sink that keeps nothing precedes the write in the other
    // printers (docs/adr/0081 §1): a refusal leaves the caller's sink as it
    // was. Every write then goes to the staged sink, `_s`.
    let mut staged = false;
    for r in plan.totality.refusals() {
        if r.kind == RefusalKind::Child {
            plan.totality.require(RefusalKind::Child, &r.element);
            staged = true;
        }
    }
    let sink = if staged { "_s" } else { "w" };
    // The bodies encoded into a buffer first, by field id: those whose length a
    // number measures.
    let mut buffered: BTreeSet<String> = BTreeSet::new();
    let mut body = String::new();
    // Each input the value says (docs/adr/0065 §6 R4a) that a gate or a check
    // of the codec reads, read off what it holds under the name the gate reads
    // it by; one none reads is left to the parent that asks for it.
    for said in plan.said.iter().filter(|said| said.read) {
        body.push_str(&format!(
            "val {} = {}\n",
            input_name(&said.input.name),
            said_value(
                plan,
                imports,
                struct_name,
                &said.input.name,
                &element,
                &|| variant().to_string(),
                &group_local
            )
        ));
    }
    // A measure of a derived number: what a body or the arm the value holds
    // says, by its codec's function, or what the source holds.
    let measure_text = |measure: &Measure<'_>| -> MeasureText {
        match &measure.of {
            // What the arm the value holds says, where it holds one that says
            // it; an `Int`, zero from any other arm.
            Measured::ArmSays { arms } => {
                let said = |i: usize, codec: &str| {
                    arms.iter().find(|said| said.arm == i).map(|said| {
                        format!("{codec}.{}(_b.body).toInt()", said_function(&said.input))
                    })
                };
                let arms_there: Vec<String> = arms
                    .iter()
                    .map(|said| {
                        let arm = &plan.arms[said.arm];
                        format!(
                            "{} is {}",
                            variant(),
                            arm_class(struct_name, arm.tag.map(|_| arm.codec))
                        )
                    })
                    .collect();
                MeasureText {
                    size: format!(
                        "({})",
                        over_arms(plan, imports, struct_name, variant(), &said, "0")
                    ),
                    present: measure
                        .gated
                        .then(|| format!("({})", arms_there.join(" || "))),
                }
            }
            Measured::Says {
                body: held, input, ..
            } => {
                let content = element(&held.id);
                MeasureText {
                    size: format!(
                        "{}.{}({content}).toInt()",
                        body_writer(held),
                        said_function(input)
                    ),
                    present: measure.gated.then(|| format!("{content} != null")),
                }
            }
            // The start of the law of the list that hands every entry the
            // input, which the class of the list holds (docs/adr/0065 §6 R8);
            // an `Int`, there where the list is.
            Measured::Start { list, input } => {
                let content = element(&list.id);
                MeasureText {
                    size: format!("(if ({content}.{}) 1 else 0)", start_property(input)),
                    present: measure.gated.then(|| format!("{content} != null")),
                }
            }
            _ => plain_measure(plan, &element, measure),
        }
    };
    // Each flag the encode derives, by its carrier: the statements that fold it
    // into the carrier's bits, `_u_<carrier>`, in place of the bits the value
    // presents.
    let mut folds: BTreeMap<String, Vec<String>> = BTreeMap::new();
    // The numbers that measure a body's frame, made once the carriers its
    // bodies may be handed are as the encode writes them.
    let mut encoded: Vec<(&ElementId, &Number<'_>)> = Vec::new();
    // The carrier of a tag that leaves flags out (docs/adr/0100 §1.1), whose
    // covered flags take the tag of the arm the value holds once, whole.
    let masked = plan.tag.as_ref().filter(|tag| tag.is_masked());
    let mut tag_folded = false;
    for derived in &plan.derivations {
        match (&derived.element, &derived.by) {
            (element_id, Derive::Number(number))
                if number
                    .measures
                    .iter()
                    .any(|m| matches!(m.of, Measured::Encoded { .. })) =>
            {
                encoded.push((element_id, number));
            }
            (element_id, Derive::Number(number)) => {
                let measured: Vec<MeasureText> =
                    number.measures.iter().map(&measure_text).collect();
                if let Some((carrier, statement)) = derive_number(
                    plan,
                    l,
                    element_id,
                    &number.into,
                    &measured,
                    &element,
                    &mut body,
                ) {
                    folds.entry(carrier).or_default().push(statement);
                }
            }
            (ElementId::Flag { field, flag }, Derive::Presence(presence)) => {
                let (gated, when_clear) =
                    presence.of.first().expect("a presence flag gates a field");
                let def = flag_def(plan, field, flag);
                let bits = CarrierBits::of(&carrier_field(plan, field).sce_type);
                let mask = bits.literal(flag_bits(def.bit, def.width));
                let test = if *when_clear { "==" } else { "!=" };
                let u = format!("_u_{}", l.codec_field_id(field));
                folds.entry(field.clone()).or_default().push(format!(
                    "{u} = ({u} and {mask}.inv()) or (if ({} {test} null) {mask} else {})\n",
                    element(&gated.id),
                    bits.literal(0)
                ));
            }
            // A flag of a disjunction that decides a group (docs/adr/0065 §6
            // R4c): set where the value holds an arm that sets it, or no arm
            // where the gates then set it.
            (ElementId::Flag { field, flag }, Derive::ArmFlag { group: at, gate }) => {
                let def = flag_def(plan, field, flag);
                let bits = CarrierBits::of(&carrier_field(plan, field).sce_type);
                let mask = bits.literal(flag_bits(def.bit, def.width));
                let u = format!("_u_{}", l.codec_field_id(field));
                let holds =
                    group::gate_holds(struct_name, &plan.groups()[*at], *gate, &group_local(*at));
                folds.entry(field.clone()).or_default().push(format!(
                    "{u} = ({u} and {mask}.inv()) or (if ({holds}) {mask} else {})\n",
                    bits.literal(0)
                ));
            }
            // A flag a tag that leaves flags out covers is a piece of the tag,
            // which sets no bit outside those it covers: the carrier takes the
            // whole tag into those bits once, for every covered flag, and the
            // bits it leaves out stay the value's or their role's
            // (docs/adr/0100 §1.1).
            (ElementId::Flag { field, .. }, Derive::VariantTag)
                if masked.is_some_and(|tag| tag.field == *field) =>
            {
                if let Some(tag) = masked.filter(|_| !tag_folded) {
                    tag_folded = true;
                    body.push_str(&arm_tag(plan, struct_name, variant()));
                    folds.entry(field.clone()).or_default().push(fold_tag(
                        plan,
                        l,
                        field,
                        tag.mask,
                        ARM_TAG_LOCAL,
                    ));
                }
            }
            // The tag of the arm the value holds: the value the document gives
            // a named arm, and the tag the catch-all holds.
            (element_id, Derive::VariantTag) => {
                body.push_str(&arm_tag(plan, struct_name, variant()));
                match element_id {
                    ElementId::Field(id) => {
                        let field = carrier_field(plan, id);
                        body.push_str(&format!(
                            "val _d_{} = {}\n",
                            l.codec_field_id(id),
                            ulong_as(ARM_TAG_LOCAL, &field.sce_type)
                        ));
                    }
                    // Masked to the flag's bits, which leave the carrier's
                    // other bits as the value presents them.
                    ElementId::Flag { field, flag } => {
                        folds.entry(field.clone()).or_default().push(fold_bits(
                            plan,
                            l,
                            field,
                            flag,
                            ARM_TAG_LOCAL,
                        ));
                    }
                    ElementId::Variant => unreachable!(
                        "a variant whose caller hands its tag derives none: the caller writes it"
                    ),
                }
            }
            // The tag of the arm each embedded body's variant holds, masked to
            // the flag's bits, the catch-all's the tag it holds, refused past
            // them (docs/adr/0100 §1.2); nothing where a gate leaves the body
            // out. Where every body is one a gate may
            // leave out and none is there, nothing says the flag, and the
            // carrier keeps the bits the value presents (docs/adr/0065 §6 R4a),
            // as a decode that read the frame left them. A dispatch at an arm or
            // at the default arm of the codec's own variant, whose flag lies
            // outside the tag (`DispatchBits::Derived`, docs/adr/0100 §1.2),
            // fills the flag from the arm its body holds, read as an embedded
            // body's is, where the value holds that arm, and nothing where it
            // holds another.
            (ElementId::Flag { field, flag }, Derive::ParentTag(tag)) => {
                let local = format!("_p_{}", derived_local(l, &derived.element));
                body.push_str(&format!("var {local}: ULong = 0x0uL\n"));
                let mut said: Option<Vec<String>> = Some(Vec::new());
                for term in &tag.terms {
                    let import = printed_import(imports, &term.codec)
                        .expect("`unlowered` prints a body of a printed codec only");
                    let content = element(&term.body.id);
                    let bits = body_arm_bits(
                        body_type(import),
                        &content,
                        &term.arms,
                        term.catch_all,
                        term.held_mask(),
                    );
                    let switch = format!("{local} = {local} or {bits}\n");
                    if read_optional(plan, &term.body.id) {
                        let there = format!("{content} != null");
                        body.push_str(&format!("if ({there}) {{\n{}}}\n", indented(&switch)));
                        if let Some(said) = said.as_mut() {
                            said.push(there);
                        }
                    } else {
                        body.push_str(&switch);
                        said = None;
                    }
                }
                let dispatched: Vec<_> = plan
                    .arm_dispatches
                    .iter()
                    .filter(|d| d.carrier.id == *field && d.flag.name == *flag)
                    .filter(|d| d.bits == DispatchBits::Derived)
                    .collect();
                if !dispatched.is_empty() {
                    let mut cases = String::new();
                    let mut held_by: Vec<String> = Vec::new();
                    for arm in &plan.arms {
                        let Some(site) = dispatched
                            .iter()
                            .find(|d| d.site.is_arm() && d.site.arm_tag() == arm.tag)
                        else {
                            continue;
                        };
                        let import = printed_import(imports, &site.codec)
                            .expect("`unlowered` prints a variant of printed arms only");
                        let bits = body_arm_bits(
                            body_type(import),
                            "_b.body",
                            &site.arms,
                            site.catch_all,
                            site.held_mask(),
                        )
                        .replace('\n', "\n    ");
                        let class = arm_class(struct_name, arm.tag.map(|_| arm.codec));
                        cases.push_str(&format!("    is {class} -> {local} = {local} or {bits}\n"));
                        held_by.push(class);
                    }
                    // A `when` over the sealed class names every arm or ends
                    // in `else`, and one that names every arm takes none.
                    let every = held_by.len() == plan.arms.len();
                    if !every {
                        cases.push_str("    else -> {}\n");
                    }
                    let held = variant();
                    body.push_str(&format!("when (val _b = {held}) {{\n{cases}}}\n"));
                    if every {
                        said = None;
                    } else if let Some(said) = said.as_mut() {
                        said.extend(held_by.iter().map(|class| format!("{held} is {class}")));
                    }
                }
                let named = derived.element.to_string();
                let past = if plan.totality.refuses(RefusalKind::LengthOutOfRange, &named) {
                    format!(
                        "if ({local} > 0x{:X}uL) {{\n    return {}\n}}\n",
                        flag_bits(0, flag_def(plan, field, flag).width),
                        refusal(plan, RefusalKind::LengthOutOfRange, &named)
                    )
                } else {
                    String::new()
                };
                let fold = format!("{past}{}", fold_bits(plan, l, field, flag, &local));
                folds.entry(field.clone()).or_default().push(match said {
                    None => fold,
                    Some(there) => {
                        format!("if ({}) {{\n{}}}\n", there.join(" || "), indented(&fold))
                    }
                });
            }
            // Set by the walk of the chain that holds the entry, through the
            // entry codec's overrides, not here.
            (ElementId::Flag { .. }, Derive::ChainContinuation) => {}
            // docs/adr/0100 §3: the one value the document fixes, whatever the
            // source presents. A field fixed whole is the number its frame
            // holds, an enum's as its carrier ([`fixed_field_as_read`]), which
            // the writes below read as they read a derived number.
            (ElementId::Field(id), Derive::Fixed { value }) => {
                let field = carrier_field(plan, id);
                body.push_str(&format!(
                    "val _d_{} = {}\n",
                    l.codec_field_id(id),
                    fixed_number(*value, &fixed_field_as_read(l, field).sce_type)
                ));
            }
            // A fixed flag is folded into its carrier over the bits the source
            // presents there, as any derived flag is.
            (ElementId::Flag { field, flag }, Derive::Fixed { value }) => {
                folds.entry(field.clone()).or_default().push(fold_bits(
                    plan,
                    l,
                    field,
                    flag,
                    &format!("0x{value:X}uL"),
                ));
            }
            _ => unreachable!("`unlowered` prints no other derivation"),
        }
    }
    // A flag a parent sets in place of the one the value presents, as a chain
    // sets the flag its entries end on, folded last: what the parent says is
    // what the wire holds.
    for (carrier, def) in &plan.overridable {
        let bits = CarrierBits::of(&carrier.sce_type);
        let mask = bits.literal(1u64 << def.bit);
        let u = format!("_u_{}", l.codec_field_id(&carrier.id));
        folds.entry(carrier.id.clone()).or_default().push(format!(
            "overrides?.{}?.let {{ {u} = ({u} and {mask}.inv()) or (if (it) {mask} else {}) }}\n",
            override_property(l, &carrier.id, &def.name),
            bits.literal(0)
        ));
    }
    // Each carrier as the encode writes it: its flags the value presents, and
    // those the encode derives folded in, in place of the value's, worked on as
    // the unsigned type of its width and read back as its own type.
    for (carrier, carried) in &folds {
        let bits = CarrierBits::of(&carrier_field(plan, carrier).sce_type);
        let name = l.codec_field_id(carrier);
        body.push_str(&format!(
            "var _u_{name} = {}\n",
            bits.viewed(&element(carrier))
        ));
        for statement in carried {
            body.push_str(statement);
        }
        let back = match bits.back {
            Some(back) => format!("_u_{name}.{back}()"),
            None => format!("_u_{name}"),
        };
        body.push_str(&format!("val _c_{name} = {back}\n"));
    }
    let wholes = derived_fields(plan);
    let read = |f: &CodecField| -> String {
        let name = l.codec_field_id(&f.id);
        if wholes.contains(&f.id) {
            format!("_d_{name}")
        } else if folds.contains_key(&f.id) {
            format!("_c_{name}")
        } else {
            element(&f.id)
        }
    };
    // A gate, tested on the carriers as the encode writes them.
    let gate_test = |f: &CodecField| -> String {
        let gate = f
            .present_if
            .as_ref()
            .expect("a field written where its gate holds is gated");
        plan.clauses(gate)
            .iter()
            .map(|clause| match clause {
                Clause::Flag {
                    carrier,
                    bit,
                    negate,
                } => {
                    let bits = CarrierBits::of(&carrier.sce_type);
                    format!(
                        "(({} shr {bit}) and {}) {} {}",
                        bits.viewed(&read(carrier)),
                        bits.literal(1),
                        if *negate { "==" } else { "!=" },
                        bits.literal(0)
                    )
                }
                // An input the encode is handed.
                Clause::Input { name, negate } => format!(
                    "{}.toUInt() {} 0u",
                    input(name),
                    if *negate { "==" } else { "!=" }
                ),
                // A membership a group's gate is: what the arm the value holds
                // says of it (docs/adr/0065 §6 R6b).
                Clause::Member {
                    held: Some((at, Some(gate))),
                    negate,
                    ..
                } => {
                    let holds = group::gate_holds(
                        struct_name,
                        &plan.groups()[*at],
                        *gate,
                        &group_local(*at),
                    );
                    if *negate {
                        format!("!({holds})")
                    } else {
                        holds
                    }
                }
                // Any other membership: whether the chain the value holds has
                // an entry of the kind, each entry told apart as the chain's
                // walk tells it (docs/adr/0065 §6 R6). A chain a gate leaves
                // out, or an arm does not hold, has none.
                Clause::Member {
                    chain, id, negate, ..
                } => {
                    let content = element(&chain.id);
                    let entries = if read_optional(plan, &chain.id) {
                        entries_or_none(plan, &chain.id, &content)
                    } else {
                        list_entries(plan, &chain.id, &content)
                    };
                    format!(
                        "{}{entries}.any {{ _x -> {} == 0x{id:X}uL }}",
                        if *negate { "!" } else { "" },
                        entry_identifier(plan, l, &chain.id, "_x")
                    )
                }
            })
            .collect::<Vec<_>>()
            .join(" || ")
    };
    // The arguments after the sink the codec imported as `alias` is handed:
    // for each input it takes and does not say, the bits of a carrier as the
    // encode writes it, or an input of this codec's own passed on.
    let handed = |alias: &str| -> String {
        plan.handed
            .get(alias)
            .map(|inputs| {
                inputs
                    .iter()
                    .map(|h| match &h.from {
                        Some(HandedFrom::Carrier {
                            carrier,
                            bit,
                            width,
                        }) => {
                            let bits = CarrierBits::of(&carrier.sce_type);
                            let mask = flag_bits(0, *width);
                            format!(
                                ", (({} shr {bit}) and {}).toUByte()",
                                bits.viewed(&read(carrier)),
                                bits.literal(mask)
                            )
                        }
                        Some(HandedFrom::Input { name }) => format!(", {}", input(name)),
                        // What the entry before was, which the walk of the
                        // chain keeps as it writes each entry.
                        None => format!(", {}", previous_local(&h.input)),
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    // Each number that measures a body's frame: the body encoded once into a
    // buffer the write of the body then writes, `null` where it is absent. A
    // body whose encode refuses answers its refusal here, before the first
    // byte of this frame.
    for (element_id, number) in encoded {
        let mut measured: Vec<MeasureText> = Vec::new();
        for measure in &number.measures {
            let Measured::Encoded { body: held, .. } = &measure.of else {
                unreachable!("{}", ENCODED_ALONE)
            };
            let content = element(&held.id);
            let name = l.codec_field_id(&held.id);
            let (list, buffer) = (format!("_l_{name}"), format!("_b_{name}"));
            if buffered.insert(held.id.clone()) {
                let encode = format!(
                    "val {list} = mutableListOf<Byte>()\n{}",
                    written(&format!(
                        "{}.encodeSource({content}, MutableListSink({list}){})",
                        body_writer(held),
                        handed(held_alias(plan, held))
                    ))
                );
                if measure.gated {
                    body.push_str(&format!(
                        "var {buffer}: ByteArray? = null\n\
                         if ({content} != null) {{\n\
                         {}    {buffer} = {list}.toByteArray()\n\
                         }}\n",
                        indented(&encode)
                    ));
                } else {
                    body.push_str(&format!("{encode}val {buffer} = {list}.toByteArray()\n"));
                }
            }
            measured.push(MeasureText {
                size: format!("{buffer}.size"),
                present: measure.gated.then(|| format!("{buffer} != null")),
            });
        }
        if derive_number(
            plan,
            l,
            element_id,
            &number.into,
            &measured,
            &element,
            &mut body,
        )
        .is_some()
        {
            unreachable!("{}", ENCODED_INTO_FIELD);
        }
    }
    // Each gate the encode cannot derive the presence from holds the field it
    // gates, before the first byte (docs/adr/0065 §2).
    for field in &plan.gate_checks {
        body.push_str(&format!(
            "if (({}) != ({} != null)) {{\n    return {}\n}}\n",
            gate_test(field),
            element(&field.id),
            refusal(plan, RefusalKind::PresentIfMismatch, &field.id)
        ));
    }
    // The test `past` of the value of `field`, under the guard the field is
    // written under.
    let where_written = |field: &CodecField, guard: Guard, past: String| match guard {
        Guard::Always => past,
        Guard::Present if !read_optional(plan, &field.id) => past,
        Guard::Present => format!("{} != null && {past}", read(field)),
        Guard::Gate => format!("({}) && {past}", gate_test(field)),
    };
    // Each 64-bit `quic-varint` whose value the source says, held to the
    // sixty-two bits its encoding carries before the first byte
    // (docs/adr/0198 D5).
    for write in &plan.program {
        let Write::Streamed { field, guard, .. } = write else {
            continue;
        };
        if !plan
            .totality
            .refuses(RefusalKind::VarintOutOfRange, &field.id)
        {
            continue;
        }
        let past = format!("{} > 0x{QUIC_VARINT_MAX:X}uL", read(field));
        body.push_str(&format!(
            "if ({}) {{\n    return {}\n}}\n",
            where_written(field, *guard, past),
            refusal(plan, RefusalKind::VarintOutOfRange, &field.id)
        ));
    }
    // Each number the source says of a field of fewer bits than its type, held
    // to them before the first byte (docs/adr/0095, amendment of 2026-12-25):
    // the low bits of a number past them are another's.
    for check in &plan.value_checks {
        let field = check.field;
        let value = l.codec_carrier_expr(&field.sce_type, &read(field));
        let past = past_the_bits(crate::generator::Language::Kotlin, check, &value);
        body.push_str(&format!(
            "if ({}) {{\n    return {}\n}}\n",
            where_written(field, check.guard, past),
            refusal(plan, check.kind(), &field.id)
        ));
    }
    // Each input a held codec says, held to what this codec hands it from
    // elsewhere, before the first byte: a value whose body or entry says
    // otherwise has no frame (docs/adr/0065 §6 R4a).
    for check in &plan.input_checks {
        let against = match &check.against {
            Against::Carrier { carrier, bit } => {
                let bits = CarrierBits::of(&carrier.sce_type);
                let flag = format!(
                    "(({} shr {bit}) and {})",
                    bits.viewed(&read(carrier)),
                    bits.literal(1)
                );
                // The flag is a `UInt` already, but of a carrier worked on as
                // a `ULong`: converting a `UInt` again is a call kotlinc
                // calls redundant, which `-Werror` refuses.
                if bits.wide {
                    format!("{flag}.toUInt()")
                } else {
                    flag
                }
            }
            Against::Input { name } => format!("{}.toUInt()", input(name)),
            // Whether the entry before is of the kind, which the walk of the
            // check below keeps, clear for the first.
            Against::PreviousEntry { .. } => format!(
                "_before_{}",
                filters::to_snake_case(format!("{}_{}", check.at, check.input))
            ),
        };
        let import = printed_import(imports, &check.codec)
            .expect("`unlowered` prints a codec it holds printed");
        // Whether `held` says the input otherwise than it is handed; a codec
        // that says it in some of its values only disagrees with nothing
        // where it says nothing (docs/adr/0065 §6 R4e).
        let says = |held: &str| {
            let said = format!(
                "{}.{}({held})",
                body_type(import),
                said_function(&check.input)
            );
            if check.partly {
                format!("{said}.let {{ it != null && it.toUInt() != {against} }}")
            } else {
                format!("{said}.toUInt() != {against}")
            }
        };
        let fail = refusal(plan, RefusalKind::PresentIfMismatch, &check.at);
        match &check.site {
            CheckSite::Embed { body: held } => {
                let content = element(&held.id);
                let test = if read_optional(plan, &held.id) {
                    format!("{content} != null && {}", says(&content))
                } else {
                    says(&content)
                };
                body.push_str(&format!("if ({test}) {{\n    return {fail}\n}}\n"));
            }
            CheckSite::List { list } => {
                let content = element(&list.id);
                // A list a gate leaves out holds no entry to check.
                let entries = if read_optional(plan, &list.id) {
                    entries_or_none(plan, &list.id, &content)
                } else {
                    list_entries(plan, &list.id, &content)
                };
                // Held to the entry before: the walk keeps whether the entry
                // it checked last is of the kind, as the chain's own walk
                // hands it on.
                let (before, kept) = match &check.against {
                    Against::PreviousEntry { id } => (
                        format!("var {against} = 0u\n"),
                        format!(
                            "    {against} = if ({} == 0x{id:X}uL) 1u else 0u\n",
                            entry_identifier(plan, l, &list.id, "_entry")
                        ),
                    ),
                    _ => (String::new(), String::new()),
                };
                let walk = format!(
                    "{before}for (_entry in {entries}) {{\n    if ({}) {{\n        return {fail}\n    }}\n{kept}}}\n",
                    says("_entry")
                );
                body.push_str(&walk);
            }
            // The arm the value holds, where it is one whose codec says the
            // input: the local the arm is read into narrows to its class.
            CheckSite::Arm { arms } => {
                let held = variant();
                for &i in arms {
                    let arm = &plan.arms[i];
                    body.push_str(&format!(
                        "if ({held} is {} && {}) {{\n    return {fail}\n}}\n",
                        arm_class(struct_name, arm.tag.map(|_| arm.codec)),
                        says(&format!("{held}.body"))
                    ));
                }
            }
        }
    }
    // A body or a list whose value reads to the end of the frame where another
    // read follows it in the value (docs/adr/0102, amendment of 2026-12-22):
    // each entry but the last, the last too where a read follows the list, and
    // a body a read follows, as the codec it holds answers it. What follows is
    // a read every value holds, or the gated fields after it where the value
    // holds one: one it presents where it presents it, one the encode derives
    // where its gate holds.
    for check in &plan.end_checks {
        let field = check.field;
        let import = printed_import(imports, &check.codec)
            .expect("`unlowered` prints a codec it holds printed");
        let reads = |value: &str| format!("{}.readsToEnd({value})", body_type(import));
        let fail = refusal(plan, RefusalKind::ReadToEndNotLast, &field.id);
        // `None` where a read every value holds follows the element.
        let after: Option<Option<String>> = match &check.followed {
            Followed::Never => Some(None),
            Followed::Always => None,
            Followed::When(later) => {
                let presented = |f: &CodecField| {
                    element_of(plan, &f.id).is_some() || plan.roles.group_of(&f.id).is_some()
                };
                if later
                    .iter()
                    .any(|&f| presented(f) && !read_optional(plan, &f.id))
                {
                    None
                } else {
                    Some(Some(
                        later
                            .iter()
                            .map(|&f| {
                                if presented(f) {
                                    format!("{} != null", element(&f.id))
                                } else {
                                    format!("({})", gate_test(f))
                                }
                            })
                            .collect::<Vec<_>>()
                            .join(" || "),
                    ))
                }
            }
        };
        let content = element(&field.id);
        let optional = read_optional(plan, &field.id);
        if check.entries {
            let entries = if optional {
                entries_or_none(plan, &field.id, &content)
            } else {
                list_entries(plan, &field.id, &content)
            };
            body.push_str(&match after {
                // Every entry is followed: by the next, or by what follows
                // the list.
                None => format!(
                    "for (_x in {entries}) {{\n    if ({}) {{\n        return {fail}\n    }}\n}}\n",
                    reads("_x")
                ),
                Some(after) => {
                    let more = match after {
                        Some(after) => format!("_i + 1 < {entries}.size || {after}"),
                        None => format!("_i + 1 < {entries}.size"),
                    };
                    format!(
                        "for ((_i, _x) in {entries}.withIndex()) {{\n    if (({more}) && {}) {{\n        return {fail}\n    }}\n}}\n",
                        reads("_x")
                    )
                }
            });
        } else {
            let mut tests: Vec<String> = Vec::new();
            if optional {
                tests.push(format!("{content} != null"));
            }
            if let Some(Some(after)) = &after {
                tests.push(format!("({after})"));
            }
            tests.push(reads(&content));
            body.push_str(&format!(
                "if ({}) {{\n    return {fail}\n}}\n",
                tests.join(" && ")
            ));
        }
    }
    if staged {
        body.push_str("val _f = mutableListOf<Byte>()\nval _s = MutableListSink(_f)\n");
    }
    let endian = plan.model.default_endian;
    // docs/adr/0100 §3: a field the document fixes is written as the number
    // its local holds, an enum's as its carrier ([`fixed_field_as_read`]):
    // every other field is written as its own type.
    for write in &plan.program {
        match write {
            Write::Whole(field) => {
                let written_as = fixed_field_as_read(l, field);
                for byte in encode_whole_field_read_as(&written_as, endian, &read(field), l) {
                    body.push_str(&written(&format!("{sink}.writeU8({byte})")));
                }
            }
            Write::Byte { pieces, .. } => {
                let written_as: Vec<_> = pieces
                    .iter()
                    .map(|(field, piece)| (fixed_field_as_read(l, field), *piece))
                    .collect();
                let pieces: Vec<(&CodecField, Piece)> = written_as
                    .iter()
                    .map(|(field, piece)| (field.as_ref(), *piece))
                    .collect();
                body.push_str(&written(&format!(
                    "{sink}.writeU8({})",
                    encode_byte_read_by(&pieces, l, &read)
                )));
            }
            Write::Tail { field, pad } => {
                // A field the layout aligns follows zeros up to its offset.
                if *pad {
                    body.push_str(&format!(
                        "while ({sink}.position() < {}) {{\n    {}}}\n",
                        field.byte_offset,
                        written(&format!("{sink}.writeU8(0)"))
                    ));
                }
                body.push_str(&written(&format!(
                    "{sink}.writeBytes({})",
                    wire_bytes(&read(field), is_text(field))
                )));
            }
            Write::Streamed { field, guard, list } => {
                let written_as = fixed_field_as_read(l, field);
                let write = match &field.bit_size {
                    BitSize::Fixed { .. } => {
                        encode_whole_field_read_as(&written_as, endian, &read(field), l)
                            .iter()
                            .map(|byte| written(&format!("{sink}.writeU8({byte})")))
                            .collect::<String>()
                    }
                    // The runtime's writer of a VLE or a QUIC integer of the
                    // field's width, which takes the value as the unsigned type
                    // of it (docs/adr/0198).
                    BitSize::Vle { .. } | BitSize::QuicVarint { .. } => {
                        let varint = Varint::of(&field.bit_size)
                            .expect("a VLE or a QUIC integer is a varint");
                        written(&format!(
                            "{sink}.write{}({})",
                            varint.pascal(l.lang),
                            l.codec_carrier_expr(&written_as.sce_type, &read(field))
                        ))
                    }
                    BitSize::Tail | BitSize::LengthRef { .. } => written(&format!(
                        "{sink}.writeBytes({})",
                        wire_bytes(&read(field), is_text(field))
                    )),
                    // A body: the buffer its length was measured over, or its
                    // codec's encode over the source it is presented as.
                    BitSize::Embed if buffered.contains(&field.id) => written(&format!(
                        "{sink}.writeBytes(_b_{})",
                        l.codec_field_id(&field.id)
                    )),
                    BitSize::Embed => written(&format!(
                        "{}.encodeSource({}, {sink}{})",
                        body_writer(field),
                        read(field),
                        handed(held_alias(plan, field))
                    )),
                    // A list or a chain walked entry by entry, each written by
                    // its codec's encode over the source the list holds.
                    // A chain sets on each entry but the last the flag its
                    // entries end on, in place of the one the entry presents,
                    // and hands each entry, for each input it takes from the
                    // entry before, whether that entry was of the kind the
                    // input waits for, clear for the first.
                    BitSize::Repeat { .. } | BitSize::TlvChain { .. }
                        if list.as_ref().is_some_and(|walk| walk.slots.is_some()) =>
                    {
                        slots_walk(
                            plan,
                            l,
                            struct_name,
                            field,
                            list.as_ref().expect("a chain of slots is walked"),
                            &list_entries(plan, &field.id, &read(field)),
                            &body_writer(field),
                            &handed(held_alias(plan, field)),
                            sink,
                        )
                    }
                    BitSize::Repeat { .. } | BitSize::TlvChain { .. } => {
                        let entries = list_entries(plan, &field.id, &read(field));
                        let mut before = String::new();
                        let mut left = String::new();
                        let mut ends = String::new();
                        let mut kept = String::new();
                        if let Some(walk) = list {
                            for (input, kind) in &walk.previous {
                                let local = previous_local(input);
                                before.push_str(&format!("var {local}: UByte = 0u\n"));
                                kept.push_str(&format!(
                                    "    {local} = (if ({} == 0x{kind:X}uL) 1 else 0).toUByte()\n",
                                    entry_identifier(plan, l, &field.id, "_entry")
                                ));
                            }
                            if let Some((carrier, flag)) = &walk.ends {
                                let name = format!("_left_{}", l.codec_field_id(&field.id));
                                before.push_str(&format!("var {name} = {entries}.size\n"));
                                left.push_str(&format!("    {name} -= 1\n"));
                                ends.push_str(&format!(
                                    ", {}({} = {name} != 0)",
                                    overrides_class(&body_writer(field)),
                                    override_property(l, carrier, flag)
                                ));
                            }
                        }
                        format!(
                            "{before}for (_entry in {entries}) {{\n{left}    {}{kept}}}\n",
                            written(&format!(
                                "{}.encodeSource(_entry, {sink}{}{ends})",
                                body_writer(field),
                                handed(held_alias(plan, field))
                            ))
                        )
                    }
                };
                // What says whether the value holds the field: the local it
                // was read into, or the buffer a body was encoded into, which
                // is `null` where the body is absent.
                let held = if buffered.contains(&field.id) {
                    format!("_b_{}", l.codec_field_id(&field.id))
                } else {
                    read(field)
                };
                body.push_str(&match guard {
                    Guard::Always => write,
                    // Where the value holds it: the local it is tested by is
                    // not `null`, which narrows it for the write; a member
                    // every arm holds, of a group the value always holds an
                    // arm of, is always there.
                    Guard::Present if !read_optional(plan, &field.id) => write,
                    Guard::Present => {
                        format!("if ({held} != null) {{\n{}}}\n", indented(&write))
                    }
                    // Derived whole and gated: where its gate holds, as the
                    // carriers the encode writes say.
                    Guard::Gate => {
                        format!("if ({}) {{\n{}}}\n", gate_test(field), indented(&write))
                    }
                });
            }
            // The arm the value holds, written by its codec's encode over the
            // source the arm holds, handed what the arm's codec is handed.
            // A known arm whose body's tag is the arm's own holds the one arm of
            // its body that tag names (docs/adr/0100 §1.2), written by that
            // arm's codec.
            Write::Variant => {
                let mut cases = String::new();
                for arm in &plan.arms {
                    let import = printed_import(imports, arm.held())
                        .expect("`unlowered` prints a variant of printed arms only");
                    cases.push_str(&format!(
                        "    is {} -> {}",
                        arm_class(struct_name, arm.tag.map(|_| arm.codec)),
                        written(&format!(
                            "{}.encodeSource(_b.body, {sink}{})",
                            body_type(import),
                            handed(arm.codec)
                        ))
                    ));
                }
                body.push_str(&format!("when (val _b = {}) {{\n{cases}}}\n", variant()));
            }
        }
    }
    // The staged frame, handed to the caller's sink whole.
    if staged {
        body.push_str(&written("w.writeBytes(_f.toByteArray())"));
    }
    body.push_str("return null\n");
    // Every refusal the totality analysis names is one the encode answers
    // (docs/adr/0065 §2).
    plan.totality.assert_all_written(struct_name);

    // Each element the body reads, once, in declaration order.
    let reads = reads.into_inner();
    let mut bound = String::new();
    for element in &plan.elements {
        if reads.contains(&element.field.id) {
            let name = l.codec_field_id(&element.field.id);
            bound.push_str(&format!("val _e_{name} = src.{name}\n"));
        }
    }
    // Each member of a group the body reads, off the arm the value holds, `null`
    // where that arm holds none; each group read whole once, before its
    // members.
    let mut members = String::new();
    for (at, gate_group) in plan.groups().iter().enumerate() {
        for id in gate_group.fields() {
            if reads.contains(id) {
                members.push_str(&format!(
                    "val _e_{} = {}\n",
                    l.codec_field_id(id),
                    group::member_read(
                        l,
                        struct_name,
                        gate_group,
                        model_field(plan, id),
                        &group_local(at)
                    )
                ));
                // Where the named entry of a bare entry's chain stands, which
                // the walk of the chain as slots reads.
                if gate_group.member_is_bare() && gate_group.chain() == Some(id) {
                    members.push_str(&format!(
                        "val _p_{} = {}\n",
                        l.codec_field_id(id),
                        group::place_read(
                            l,
                            struct_name,
                            gate_group,
                            model_field(plan, id),
                            &group_local(at)
                        )
                    ));
                }
            }
        }
    }
    for at in groups_read.into_inner() {
        let name = group::group_property(&plan.groups()[at]);
        bound.push_str(&format!("val _g_{name} = src.{name}\n"));
    }
    bound.push_str(&members);
    // The arm of the variant, after the elements, as the source declares it.
    if variant_read.get() {
        bound.push_str(&format!("val {VARIANT_LOCAL} = src.{VARIANT_PROPERTY}\n"));
    }
    // A codec that writes nothing reads no element and touches no sink, and an
    // input the encode is handed may be one only its decode reads.
    let inputs_read = inputs_read.into_inner();
    let suppress = if (reads.is_empty() && !variant_read.get())
        || plan
            .given
            .iter()
            .any(|given| !inputs_read.contains(&given.name))
    {
        "@Suppress(\"UNUSED_PARAMETER\")\n"
    } else {
        ""
    };
    // What the encode refuses, each refusal the runtime's error object:
    // nothing, or what the plan's totality names, before the first byte.
    let refuses = if plan.totality.is_total() {
        " It refuses no value: it answers `null`, or\n/// [CodecError.BufferOverflow] from \
         a bounded sink with no room left."
            .to_string()
    } else {
        let mut answered: Vec<String> = plan
            .totality
            .refusals()
            .iter()
            .map(|r| match r.kind.error_variant() {
                Some(variant) => format!("[CodecError.{variant}]"),
                None => "what a codec it holds answers".to_string(),
            })
            .collect();
        answered.sort();
        answered.dedup();
        format!(
            " It answers\n/// {} for a value no frame carries,\n/// before it writes a byte \
             to `w`; otherwise `null`, or [CodecError.BufferOverflow]\n/// from a bounded \
             sink with no room left.",
            answered.join(", ")
        )
    };
    // The flag inputs the encode is handed, those the value does not say,
    // after the sink, as the decode is handed them after the cursor.
    let mut given: String = plan
        .given
        .iter()
        .map(|input| format!(", {}: UByte", input_name(&input.name)))
        .collect();
    // The flags a parent sets in place of the value's, which a caller that
    // sets none leaves out.
    let mut overrides = String::new();
    if !plan.overridable.is_empty() {
        given.push_str(&format!(
            ", overrides: {}? = null",
            overrides_class(struct_name)
        ));
        overrides.push_str(
            " A chain that holds it\n/// sets the flag its entries end on by `overrides`, in \
             place of the value's.",
        );
    }
    let mut text = format!(
        "/// Write any source of [{struct_name}] into `w`: each element read once off\n\
         /// `src` and written where the codec's encode plan lays it out\n\
         /// (docs/adr/0081).{derives}{overrides}{refuses}\n\
         {suppress}\
         fun encodeSource(src: {struct_name}Source, w: SceSink{given}): CodecError? {{\n\
         {}\
         }}",
        indented(&format!("{bound}{body}"))
    );
    // Each input the value says, read off any source of it: what a parent that
    // holds this codec derives the flag it binds to the input from, or holds
    // what it hands the codec to (docs/adr/0065 §6 R4a).
    for said in &plan.said {
        let value = said_value(
            plan,
            imports,
            struct_name,
            &said.input.name,
            &|id: &str| format!("src.{}", l.codec_field_id(id)),
            &|| format!("src.{VARIANT_PROPERTY}"),
            &|at: usize| format!("src.{}", group::group_property(&plan.groups()[at])),
        );
        // A value that can say nothing of the input answers `null` then
        // (docs/adr/0065 §6 R4e).
        let (answer, nothing) = if plan.roles.says_input_partly(&said.input.name) {
            ("UByte?", ", and `null` where the value says nothing of it")
        } else {
            ("UByte", "")
        };
        text.push_str(&format!(
            "\n\n/// The flag input `{}` a source of [{struct_name}] says, which its encode\n\
             /// is not handed (docs/adr/0065 §6 R4a){nothing}.\n\
             fun {}(src: {struct_name}Source): {answer} =\n    {value}",
            said.input.name,
            said_function(&said.input.name)
        ));
    }
    text.push_str(&end_function(plan, l, imports, struct_name));
    indented(&indented(&text))
        .trim_end_matches('\n')
        .to_string()
}

/// `readsToEnd` of the companion, of a codec some value of which reads to the
/// end of its frame ([`EncodePlan::last_reads`], docs/adr/0102, amendment of
/// 2026-12-22): whether the value a source presents does, so that a codec that
/// holds it before another read refuses it where it does. The value does where
/// a step that may is there and does; the read after such a step is never
/// there in a value the encode writes, so nothing else is tested. Nothing for a
/// codec no value of which reads to the end.
fn end_function(
    plan: &EncodePlan<'_>,
    l: &LangCtx,
    imports: &[ImportContext],
    struct_name: &str,
) -> String {
    if plan.last_reads.is_empty() {
        return String::new();
    }
    let held_codec = |alias: &str| {
        body_type(
            printed_import(imports, alias).expect("`unlowered` prints a codec it holds printed"),
        )
        .to_string()
    };
    let mut binds = String::new();
    let mut tests: Vec<String> = Vec::new();
    for step in &plan.last_reads {
        match step {
            // The arm the value holds, whose body reads to the end where its
            // codec's own test says; any other arm does not.
            EndStep::Variant { reading } => {
                let each = |i: usize, codec: &str| {
                    reading
                        .iter()
                        .any(|alias| alias == plan.arms[i].held())
                        .then(|| format!("{codec}.readsToEnd(_b.body)"))
                };
                tests.push(over_arms(
                    plan,
                    imports,
                    struct_name,
                    &format!("src.{VARIANT_PROPERTY}"),
                    &each,
                    "false",
                ));
            }
            EndStep::Field { field, read } => {
                let optional = read_optional(plan, &field.id);
                if matches!(read, EndRead::Itself) && !optional {
                    tests.push("true".to_string());
                    continue;
                }
                // What the source presents of the step: the element, or what
                // the arm of its group the value holds holds of it.
                let presented = match plan.roles.group_of(&field.id) {
                    Some(gate_group) => group::member_read(
                        l,
                        struct_name,
                        gate_group,
                        field,
                        &format!("src.{}", group::group_property(gate_group)),
                    ),
                    None => format!("src.{}", l.codec_field_id(&field.id)),
                };
                let local = format!("_r_{}", l.codec_field_id(&field.id));
                binds.push_str(&format!("    val {local} = {presented}\n"));
                // What the step reads to the end by where the value holds it:
                // itself, or the body or the last entry its codec answers for.
                tests.push(match read {
                    EndRead::Never => unreachable!("a step reads to the end in some value"),
                    EndRead::Itself => format!("{local} != null"),
                    EndRead::Body(alias) if optional => format!(
                        "({local} != null && {}.readsToEnd({local}))",
                        held_codec(alias)
                    ),
                    EndRead::Body(alias) => format!("{}.readsToEnd({local})", held_codec(alias)),
                    // The last entry, as the list's own walk reads its entries.
                    EndRead::LastEntry(alias) => {
                        let entries = if optional {
                            entries_or_none(plan, &field.id, &local)
                        } else {
                            list_entries(plan, &field.id, &local)
                        };
                        format!(
                            "({entries}.lastOrNull()?.let {{ {}.readsToEnd(it) }} ?: false)",
                            held_codec(alias)
                        )
                    }
                });
            }
        }
    }
    // A codec whose last read reads to the end in every value reads nothing
    // off the source to say so.
    let suppress = if binds.is_empty() && tests.iter().all(|test| test == "true") {
        "@Suppress(\"UNUSED_PARAMETER\")\n"
    } else {
        ""
    };
    format!(
        "\n\n/// Whether the frame [encodeSource] writes for `src` ends with a read to the\n\
         /// end of the frame, which a codec that holds the value before another\n\
         /// read refuses (docs/adr/0102, amendment of 2026-12-22).\n\
         {suppress}\
         fun readsToEnd(src: {struct_name}Source): Boolean {{\n\
         {binds}\
         \x20   return {}\n\
         }}",
        tests.join("\n        || ")
    )
}

/// The local the encode reads the arm of the variant the value holds into.
const VARIANT_LOCAL: &str = "_r_body";

/// The local the encode derives the tag of the arm the value holds into, a
/// `ULong`.
const ARM_TAG_LOCAL: &str = "_t_body";

/// The property of a catch-all's tag class that answers the tag as a `ULong`.
const UNKNOWN_TAG_WIDE: &str = "wide";

/// `value`, of the unsigned integer type `ty`, as a `ULong`.
pub(super) fn ulong_of(value: &str, ty: &SceType) -> String {
    match ty {
        SceType::Uint64 => value.to_string(),
        _ => format!("{value}.toULong()"),
    }
}

/// The number `value` the document fixes a field to (docs/adr/0100 §3), as a
/// value of `ty`, the integer type the field is read and written as: an
/// unsigned literal of the type, or one converted to it, since Kotlin types an
/// unsigned literal `UInt` or `ULong` and no narrower.
fn fixed_number(value: u64, ty: &SceType) -> String {
    match ty {
        SceType::Uint8 => format!("0x{value:X}u.toUByte()"),
        SceType::Uint16 => format!("0x{value:X}u.toUShort()"),
        SceType::Uint32 => format!("0x{value:X}u"),
        SceType::Uint64 => format!("0x{value:X}uL"),
        SceType::Int8 => format!("0x{value:X}u.toByte()"),
        SceType::Int16 => format!("0x{value:X}u.toShort()"),
        SceType::Int32 => format!("0x{value:X}u.toInt()"),
        SceType::Int64 => format!("0x{value:X}uL.toLong()"),
        _ => unreachable!("a field the document fixes is read as an integer"),
    }
}

/// `value`, a `ULong`, as the unsigned integer type `ty`.
fn ulong_as(value: &str, ty: &SceType) -> String {
    let conversion = match ty {
        SceType::Uint8 => "toUByte",
        SceType::Uint16 => "toUShort",
        SceType::Uint32 => "toUInt",
        SceType::Uint64 => return value.to_string(),
        _ => unreachable!("`unlowered` prints a variant's tag held in an unsigned field only"),
    };
    format!("{value}.{conversion}()")
}

/// A `when` over `variant`, the arm a value of `plan`, whose data class is
/// `struct_name`, holds, exhaustive over the sealed class: for the arm at
/// each place `i`, `each(i, codec)`, `codec` the data class of the codec the
/// arm holds (`Arm::held`) and the arm's source `_b.body`, or `otherwise`
/// where it answers `None`. The arm is named `_b` only where a case reads it.
fn over_arms(
    plan: &EncodePlan<'_>,
    imports: &[ImportContext],
    struct_name: &str,
    variant: &str,
    each: &dyn Fn(usize, &str) -> Option<String>,
    otherwise: &str,
) -> String {
    let mut named = false;
    let mut cases = Vec::new();
    for (i, arm) in plan.arms.iter().enumerate() {
        let import = printed_import(imports, arm.held())
            .expect("`unlowered` prints a variant of printed arms only");
        let case = match each(i, body_type(import)) {
            Some(case) => {
                named = true;
                case
            }
            None => otherwise.to_string(),
        };
        cases.push(format!(
            "is {} -> {case}",
            arm_class(struct_name, arm.tag.map(|_| arm.codec))
        ));
    }
    let subject = if named {
        format!("val _b = {variant}")
    } else {
        variant.to_string()
    };
    format!("when ({subject}) {{ {} }}", cases.join("; "))
}

/// The statement that derives the tag of the arm the value of `plan`, whose
/// data class is `struct_name`, holds, read as `variant`, into
/// [`ARM_TAG_LOCAL`]: the value the document gives a named arm, and the tag the
/// catch-all holds. The `when` is exhaustive over the sealed class.
fn arm_tag(plan: &EncodePlan<'_>, struct_name: &str, variant: &str) -> String {
    let mut cases = String::new();
    for arm in &plan.arms {
        let class = arm_class(struct_name, arm.tag.map(|_| arm.codec));
        cases.push_str(&match arm.tag {
            Some(tag) => format!("    is {class} -> 0x{tag:X}uL\n"),
            None => format!("    is {class} -> _b.tag.{UNKNOWN_TAG_WIDE}\n"),
        });
    }
    // The arm is named only where the catch-all reads its tag off it.
    let subject = if plan.arms.iter().any(|arm| arm.tag.is_none()) {
        format!("val _b = {variant}")
    } else {
        variant.to_string()
    };
    format!("val {ARM_TAG_LOCAL}: ULong = when ({subject}) {{\n{cases}}}\n")
}

/// The statement that folds `bits`, a `ULong`, masked to the bits of the flag
/// `flag` of the carrier `carrier` of `plan`, into the carrier's bits as the
/// encode writes it, `_u_<carrier>`, in place of the bits the value presents.
fn fold_bits(plan: &EncodePlan<'_>, l: &LangCtx, carrier: &str, flag: &str, bits: &str) -> String {
    let def = flag_def(plan, carrier, flag);
    let worked = CarrierBits::of(&carrier_field(plan, carrier).sce_type);
    let width_mask = flag_bits(0, def.width);
    let mask = worked.literal(width_mask << def.bit);
    let u = format!("_u_{}", l.codec_field_id(carrier));
    let masked = format!("({bits} and 0x{width_mask:X}uL)");
    let number = if worked.wide {
        masked
    } else {
        format!("{masked}.toUInt()")
    };
    format!(
        "{u} = ({u} and {mask}.inv()) or ({number} shl {})\n",
        def.bit
    )
}

/// The statement that writes `tag`, a `ULong` that sets no bit outside `mask`,
/// into the bits `mask` of the carrier `carrier` of `plan` as the encode
/// writes it, `_u_<carrier>`, in place of the bits the value presents there: a
/// tag that leaves flags out (docs/adr/0100 §1.1) is written whole into the
/// bits it covers, and the bits it leaves out keep what the value or their
/// role gives them.
fn fold_tag(plan: &EncodePlan<'_>, l: &LangCtx, carrier: &str, mask: u64, tag: &str) -> String {
    let worked = CarrierBits::of(&carrier_field(plan, carrier).sce_type);
    let u = format!("_u_{}", l.codec_field_id(carrier));
    let number = if worked.wide {
        tag.to_string()
    } else {
        format!("{tag}.toUInt()")
    };
    format!(
        "{u} = ({u} and {}.inv()) or {number}\n",
        worked.literal(mask)
    )
}

/// The import alias of the codec the body `field`, or each entry of the list
/// `field`, of `plan` is a value of, presented alone or held by a group.
fn held_alias<'f>(plan: &EncodePlan<'_>, field: &'f CodecField) -> &'f str {
    match plan.value(field) {
        Value::Body { codec } | Value::List { codec, .. } => codec,
        _ => unreachable!("`{}` is a body or a list the value presents", field.id),
    }
}

/// The flag input `input` the value of `plan`, whose data class is
/// `struct_name`, says, as a `UByte` read through `read`, which names each
/// element it reads, and `variant`, which names the arm the value holds: set
/// exactly where the field gated on it alone is there (clear, for one gated on
/// its clear state), what the body always there it hands the input on to says,
/// or what the arm the value holds says, each read by its codec's function
/// (docs/adr/0065 §6 R4a, R4d). Where the value can say nothing of the input
/// (§6 R4e), a `UByte?`: what a body that says it in some of its values only
/// answers, and `null` from an arm that does not read it.
fn said_value(
    plan: &EncodePlan<'_>,
    imports: &[ImportContext],
    struct_name: &str,
    input: &str,
    read: &dyn Fn(&str) -> String,
    variant: &dyn Fn() -> String,
    group: &dyn Fn(usize) -> String,
) -> String {
    let source = &plan.roles.inputs[input];
    match source {
        // Set where the value holds an arm of the group gated on it that sets
        // it, or no arm where the gates then set it (docs/adr/0065 §6 R4b).
        InputSource::Group => {
            let gate = GateVar::Input(input.to_string());
            let (at, gate_group) = plan
                .groups()
                .iter()
                .enumerate()
                .find(|(_, g)| g.gates.contains(&gate))
                .expect("an input a group says has its group");
            let place = gate_group
                .gates
                .iter()
                .position(|g| *g == gate)
                .expect("found by the gate");
            format!(
                "(if ({}) 1 else 0).toUByte()",
                group::gate_holds(struct_name, gate_group, place, &group(at))
            )
        }
        InputSource::Gate { field, when_clear } => {
            let (set, clear) = if *when_clear { (0, 1) } else { (1, 0) };
            format!(
                "(if ({} != null) {set} else {clear}).toUByte()",
                read(field)
            )
        }
        InputSource::Forward {
            embed,
            alias,
            input: held,
            ..
        } => {
            let import = printed_import(imports, alias)
                .expect("`unlowered` prints a codec it holds printed");
            format!(
                "{}.{}({})",
                body_type(import),
                said_function(held),
                read(embed)
            )
        }
        // What the arm the value holds says, where its codec says the input
        // `arms` binds on it. Every arm says it where every arm does, so no
        // case answers otherwise; from any other arm the value says nothing.
        InputSource::EveryArm { arms } | InputSource::SomeArms { arms } => {
            let otherwise = if source.is_partial() {
                "null"
            } else {
                "0.toUByte()"
            };
            let each = |i: usize, codec: &str| -> Option<String> {
                arms.get(plan.arms[i].codec)
                    .map(|held| format!("{codec}.{}(_b.body)", said_function(held)))
            };
            over_arms(plan, imports, struct_name, &variant(), &each, otherwise)
        }
        // Where the law of the list that hands every entry the input starts,
        // which the class of the list holds (docs/adr/0065 §6 R8); nothing
        // where a gate leaves the list out.
        InputSource::List {
            list,
            input: held,
            partly,
            ..
        } => {
            let start = start_property(held);
            if *partly {
                format!(
                    "{}?.let {{ (if (it.{start}) 1 else 0).toUByte() }}",
                    read(list)
                )
            } else {
                format!("(if ({}.{start}) 1 else 0).toUByte()", read(list))
            }
        }
    }
}

/// The field `id` of `plan`, a carrier a derived flag is folded into.
fn carrier_field<'m>(plan: &EncodePlan<'m>, id: &str) -> &'m CodecField {
    plan.model
        .fields
        .iter()
        .find(|f| f.id == id)
        .expect("a derived flag is of a field of the codec")
}

/// The flag `flag` of the carrier `carrier` of `plan`.
fn flag_def<'m>(plan: &EncodePlan<'m>, carrier: &str, flag: &str) -> &'m FlagDef {
    carrier_field(plan, carrier)
        .flags
        .iter()
        .find(|d| d.name == flag)
        .expect("the parser found the flag a derivation names")
}

/// The local the walk of a chain keeps the input `input` of its entries in:
/// whether the entry it wrote last is of the kind the input waits for, clear
/// before the first.
fn previous_local(input: &str) -> String {
    format!("_prev_{}", input_name(input))
}

/// The walk of the chain `field` of `plan`, whose data class is
/// `struct_name`, as slots (docs/adr/0065 §6 R6a), into `sink`: the entries
/// `entries`, the others of the bare entry's place where the value holds it,
/// in order, and the named entry where the value holds its place (`_p_<chain>`,
/// `null` where it holds none), each written by `writer`'s encode handed
/// `handed`. A chain that ends on its entries' flag sets it on each slot but
/// the last, and one that hands an entry what the entry before was keeps it,
/// the named entry being of its kind.
#[allow(clippy::too_many_arguments)]
fn slots_walk(
    plan: &EncodePlan<'_>,
    l: &LangCtx,
    struct_name: &str,
    field: &CodecField,
    walk: &ListWrite,
    entries: &str,
    writer: &str,
    handed: &str,
    sink: &str,
) -> String {
    let kind = walk
        .slots
        .expect("a chain walked as slots names its bare entry's kind");
    let name = l.codec_field_id(&field.id);
    let (count, place, next) = (
        format!("_k_{name}"),
        format!("_p_{name}"),
        format!("_n_{name}"),
    );
    let mut declared = String::new();
    let mut named_kept = String::new();
    let mut entry_kept = String::new();
    for (input, waits) in &walk.previous {
        let local = previous_local(input);
        declared.push_str(&format!("var {local}: UByte = 0u\n"));
        // The named entry's identifier is its kind.
        named_kept.push_str(&format!(
            "        {local} = {}u\n",
            u8::from(kind == *waits)
        ));
        entry_kept.push_str(&format!(
            "        {local} = (if ({} == 0x{waits:X}uL) 1 else 0).toUByte()\n",
            entry_identifier(plan, l, &field.id, "_entry")
        ));
    }
    let overrides = walk
        .ends
        .as_ref()
        .map(|(carrier, flag)| {
            format!(
                ", {}({} = _i + 1 < {count})",
                overrides_class(writer),
                override_property(l, carrier, flag)
            )
        })
        .unwrap_or_default();
    let named = format!(
        "{}.named()",
        group::placed_class(struct_name, &field.id, kind)
    );
    format!(
        "{declared}val {count} = {entries}.size + (if ({place} != null) 1 else 0)\n\
         var {next} = 0\n\
         for (_i in 0 until {count}) {{\n\
         \x20   if (_i == {place}) {{\n\
         \x20       {}\
         {named_kept}\
         \x20   }} else {{\n\
         \x20       val _entry = {entries}[{next}]\n\
         \x20       {next} += 1\n\
         \x20       {}\
         {entry_kept}\
         \x20   }}\n\
         }}\n",
        written(&format!(
            "{writer}.encodeSource({named}, {sink}{handed}{overrides})"
        )),
        written(&format!(
            "{writer}.encodeSource(_entry, {sink}{handed}{overrides})"
        )),
    )
}

/// The identifier of `entry`, a source of the entry codec of the chain `chain`
/// of `plan`, as a `ULong`: the flag or field the chain's `entry-id` names,
/// read off the entry, less the flags it leaves out. The identifier is a
/// number Kotlin converts: where the import is resolved, an identifier that is
/// not an integer field or a multi-bit flag of the entry codec, an enum-typed
/// field among them, is refused (`resolve_chain_entry_identifier`).
fn entry_identifier(plan: &EncodePlan<'_>, l: &LangCtx, chain: &str, entry: &str) -> String {
    match plan
        .entry_ids
        .get(chain)
        .expect("a chain whose entries a gate or a law tells apart declares entry-id")
    {
        EntryId::Flag { carrier, bit, mask } => format!(
            "(({entry}.{}.toULong() shr {bit}) and 0x{mask:X}uL)",
            l.codec_field_id(carrier)
        ),
        EntryId::Whole {
            field,
            mask: Some(mask),
        } => format!(
            "({entry}.{}.toULong() and 0x{mask:X}uL)",
            l.codec_field_id(field)
        ),
        EntryId::Whole { field, mask: None } => {
            format!("{entry}.{}.toULong()", l.codec_field_id(field))
        }
    }
}

/// The entry of the kind `key` of a chain of a bare entry, of the codec
/// `import` holds (docs/adr/0065 §6 R6a), as an expression of that codec's
/// data class: its carrier the identifier, and where the codec has a variant,
/// the arm the identifier's tag bits select, whose codec presents nothing,
/// made by default, as the C++ key's `named()` makes it. The rest of the
/// carrier is what the entry's own encode derives: a bare entry's
/// identifier is all of its value (`codec_roles::named_entry_is_bare`).
fn named_entry(l: &LangCtx, import: &ImportContext, key: u64) -> String {
    let entry = body_type(import);
    let carrier = import
        .codec_fields
        .first()
        .expect("a bare entry is its carrier");
    let body = match &import.codec_variant {
        None => String::new(),
        Some(variant) => {
            let flag = carrier
                .flags
                .iter()
                .find(|f| variant.tag_flag.as_deref() == Some(f.name.as_str()))
                .expect("a bare entry's tag is a flag of its carrier");
            let mask = flag_bits(0, flag.width);
            let tag = key.checked_shr(flag.bit).unwrap_or(0) & mask;
            let arm = variant
                .arms
                .iter()
                .find(|a| a.value == tag)
                .expect("a bare entry's tag selects an arm");
            let empty = import
                .codec_empty_arms
                .iter()
                .find(|empty| empty.value == tag)
                .expect("a bare entry's arm presents nothing (named_entry_is_bare)");
            format!(
                ", {VARIANT_PROPERTY} = {}({}())",
                arm_class(entry, Some(arm.body_alias.as_str())),
                kotlin_qualified(
                    &empty.document_name,
                    &filters::to_pascal_case(empty.document_name.clone())
                )
            )
        }
    };
    format!(
        "{entry}({} = {}{body})",
        l.codec_field_id(&carrier.id),
        kotlin_literal(&format!("0x{key:X}"), &carrier.sce_type)
    )
}

/// The class of the one-bit flags a parent may set in place of the ones a
/// value of the codec whose data class is `struct_name` presents
/// (`EncodePlan::overridable`), which its `encodeSource` takes last. The one
/// place the name is made: the codec declares it and a chain that holds the
/// codec makes a value of it for each entry it writes.
pub(crate) fn overrides_class(struct_name: &str) -> String {
    format!("{struct_name}Overrides")
}

/// The property of [`overrides_class`] that sets the flag `flag` of the
/// carrier `carrier`.
fn override_property(l: &LangCtx, carrier: &str, flag: &str) -> String {
    format!("{}_{flag}", l.codec_field_id(carrier))
}

/// The class [`overrides_class`] names for `plan`, whose data class is
/// `struct_name`, or nothing where the value presents no one-bit flag of a
/// carrier: each flag a `Boolean?`, `null` where the parent leaves the value's
/// own.
fn overrides_declaration(plan: &EncodePlan<'_>, l: &LangCtx, struct_name: &str) -> String {
    if plan.overridable.is_empty() {
        return String::new();
    }
    let members: Vec<String> = plan
        .overridable
        .iter()
        .map(|(carrier, def)| {
            format!(
                "    /// The `{}` flag of `{}`, where a parent sets it.\n    val {}: Boolean? = null",
                def.name,
                carrier.id,
                override_property(l, &carrier.id, &def.name)
            )
        })
        .collect();
    format!(
        "/// One-bit flags of [{struct_name}] a parent may set in place of the ones a value\n\
         /// presents, such as the flag a chain whose entries are [{struct_name}] ends them\n\
         /// on, which the chain derives from where each entry stands.\n\
         class {}(\n{},\n)\n\n",
        overrides_class(struct_name),
        members.join(",\n")
    )
}

/// The Kotlin name of the flag input `name`: the parameter the encode and the
/// decode are handed it by.
fn input_name(name: &str) -> String {
    filters::to_camel_case(name.to_string())
}

/// What the encode answers where it refuses a value with `kind` at `at`, the
/// runtime's error object of the refusal's name, which the totality analysis
/// names (`Totality::require`, docs/adr/0065 §2).
fn refusal(plan: &EncodePlan<'_>, kind: RefusalKind, at: &str) -> String {
    plan.totality.require(kind, at).replace("::", ".")
}

/// Why a number that measures a body's frame measures nothing else: a document
/// whose declarations of two kinds name one element is refused before a plan is
/// made of it, for every language.
const ENCODED_ALONE: &str = "a number of encoded lengths measures nothing else \
     (validate_codec_elements_derived_once)";

/// Why an encoded length is held in a field: `length-from` names a field
/// declared before the embed, never a flag (`validate_codec_embed_length_from`).
const ENCODED_INTO_FIELD: &str = "length-from names a field declared before the embed, never a \
     flag (validate_codec_embed_length_from)";

/// Why a length the wire holds less a constant is never past its content: a
/// length-ref field's bound takes its fewest bytes from that constant, so the
/// class of its bytes holds at least what the wire takes off
/// (`codec_totality::held_to_offset`, docs/adr/0077 §3), and the analysis
/// names no refusal at the content.
const LESS_IS_HELD: &str = "a length-ref's bound holds at least the bytes its length-arith takes \
     off (LengthBound::of), so the length is never negative";

/// One measure of a derived number as the encode reads it.
struct MeasureText {
    /// The number, an `Int`, which is read only where the measure is there.
    size: String,
    /// Where the measure may be absent, the test that it is there, which
    /// narrows the local the number reads.
    present: Option<String>,
}

/// A measure of a derived number of `plan` that reads the source alone: the
/// bytes of a byte string or a text, less or more its `sce:length-arith`, or
/// the entries of a list, each tested present where a gate may leave it out.
/// `element` names the local each element is read into.
fn plain_measure(
    plan: &EncodePlan<'_>,
    element: &dyn Fn(&str) -> String,
    measure: &Measure<'_>,
) -> MeasureText {
    let (content, size) = match &measure.of {
        Measured::Bytes { field, offset } => {
            let arith = match offset {
                Offset::None => String::new(),
                Offset::More { by } => format!(" + {by}"),
                Offset::Less { by, held: true } => format!(" - {by}"),
                Offset::Less { held: false, .. } => {
                    unreachable!("`{}`: {}", field.id, LESS_IS_HELD)
                }
            };
            let content = element(&field.id);
            let size = format!(
                "{}.size{arith}",
                wire_bytes(&content, field.sce_type == SceType::String)
            );
            (content, size)
        }
        // How many entries the list holds, within its bound.
        Measured::Entries { list } => {
            let content = element(&list.id);
            let size = format!("{}.size", list_entries(plan, &list.id, &content));
            (content, size)
        }
        _ => unreachable!("`unlowered` prints a length or a count only"),
    };
    MeasureText {
        size,
        present: measure.gated.then(|| format!("{content} != null")),
    }
}

/// The name the encode's locals of the derived `element` are named by.
fn derived_local(l: &LangCtx, element: &ElementId) -> String {
    match element {
        ElementId::Field(id) => l.codec_field_id(id),
        ElementId::Flag { field, flag } => format!(
            "{}_{}",
            l.codec_field_id(field),
            filters::to_snake_case(flag.clone())
        ),
        ElementId::Variant => unreachable!("the plan derives nothing into the variant"),
    }
}

/// The statements, written into `out`, that make the derived number of
/// `element_id` from what it measures, as the Rust encode's `combine` makes it
/// (docs/adr/0081 §1): the first measure always there fixes it, and every
/// other one there must say the same, or the value is refused as
/// `InconsistentSource`; where every measure may be absent, it is the first
/// one there. A field holds it as `_d_<field>`, refused as `LengthOutOfRange`
/// where it may not fit; where nothing it measures is there, the field holds
/// zero or what the value states, read by `element`. A number held in a flag
/// is answered as the carrier and the statement that folds it into the
/// carrier's bits, `_u_<carrier>`.
fn derive_number(
    plan: &EncodePlan<'_>,
    l: &LangCtx,
    element_id: &ElementId,
    into: &NumberInto<'_>,
    measures: &[MeasureText],
    element: &dyn Fn(&str) -> String,
    out: &mut String,
) -> Option<(String, String)> {
    let named = element_id.to_string();
    let disagree = || {
        format!(
            "return {}",
            refusal(plan, RefusalKind::InconsistentSource, &named)
        )
    };
    let there = |m: &MeasureText| {
        m.present
            .clone()
            .expect("a measure that may be absent has a test that it is there")
    };
    // The number, and where it may not be there, the test that it is.
    let (size, present) = match measures {
        // Nothing measured: zero, as the Rust encode's `combine` holds it.
        [] => ("0".to_string(), None),
        [one] => (one.size.clone(), one.present.clone()),
        _ => {
            let always: Vec<&MeasureText> =
                measures.iter().filter(|m| m.present.is_none()).collect();
            let gated: Vec<&MeasureText> =
                measures.iter().filter(|m| m.present.is_some()).collect();
            if let Some((anchor, others)) = always.split_first() {
                for other in others {
                    out.push_str(&format!(
                        "if ({} != {}) {{\n    {}\n}}\n",
                        other.size,
                        anchor.size,
                        disagree()
                    ));
                }
                for g in &gated {
                    out.push_str(&format!(
                        "if ({} && {} != {}) {{\n    {}\n}}\n",
                        there(g),
                        g.size,
                        anchor.size,
                        disagree()
                    ));
                }
                (anchor.size.clone(), None)
            } else {
                // The first one there, `null` where none is.
                let first = format!("_f_{}", derived_local(l, element_id));
                out.push_str(&format!("var {first}: Int? = null\n"));
                // The branches of one `when`, which stand side by side: an
                // `else if` stands within the `if` before it, a level of nesting
                // for each of them that kotlinc has to read (docs/adr/0245).
                out.push_str("when {\n");
                for g in &gated {
                    out.push_str(&format!("    {} -> {first} = {}\n", there(g), g.size));
                }
                out.push_str("}\n");
                for g in gated.iter().skip(1) {
                    out.push_str(&format!(
                        "if ({} && {} != {first}) {{\n    {}\n}}\n",
                        there(g),
                        g.size,
                        disagree()
                    ));
                }
                let found = format!("{first} != null");
                (first, Some(found))
            }
        }
    };
    let (field, narrow, absent) = match (element_id, into) {
        (
            ElementId::Field(_),
            NumberInto::Field {
                field,
                narrow,
                absent,
            },
        ) => (field, narrow, absent),
        // Folded into its carrier in place of the bits the value presents,
        // where it is there; where it is free and nothing it measures is
        // there, the carrier keeps the value's bits. A number the flag's bits
        // cannot hold is no frame, where the grammar does not bound it within
        // them.
        (ElementId::Flag { field, flag }, NumberInto::Flag) => {
            let def = flag_def(plan, field, flag);
            let bits = CarrierBits::of(&carrier_field(plan, field).sce_type);
            let width_mask = flag_bits(0, def.width);
            let mask = bits.literal(width_mask << def.bit);
            let u = format!("_u_{}", l.codec_field_id(field));
            let mut set = String::new();
            if plan.totality.refuses(RefusalKind::LengthOutOfRange, &named) {
                set.push_str(&format!(
                    "if ({size} > 0x{width_mask:X}) {{\n    return {}\n}}\n",
                    refusal(plan, RefusalKind::LengthOutOfRange, &named)
                ));
            }
            let number = if bits.wide {
                format!("({size}).toULong()")
            } else {
                format!("({size}).toUInt()")
            };
            set.push_str(&format!(
                "{u} = ({u} and {mask}.inv()) or ({number} shl {})\n",
                def.bit
            ));
            let statement = match &present {
                None => set,
                Some(there) => format!("if ({there}) {{\n{}}}\n", indented(&set)),
            };
            return Some((field.clone(), statement));
        }
        _ => unreachable!("a number goes into the field or the flag it names"),
    };
    let name = l.codec_field_id(&field.id);
    // A number past what the field holds is no frame (docs/adr/0065 §5). The
    // number is an `Int`, which Kotlin compares with a literal past an `Int`'s
    // range as a `Long`.
    if *narrow == Narrow::Checked {
        let most = largest_held(field)
            .filter(|most| *most <= i64::MAX as u64)
            .expect("a length that may not fit its field is held in an integer field");
        let past = format!("{size} > 0x{most:X}");
        let test = match &present {
            Some(there) => format!("{there} && {past}"),
            None => past,
        };
        out.push_str(&format!(
            "if ({test}) {{\n    return {}\n}}\n",
            refusal(plan, RefusalKind::LengthOutOfRange, &named)
        ));
    }
    // Where the content is not, zero, the field gated beside it and not
    // written, or what the value states.
    let number = int_as(&size, &field.sce_type);
    let zero = int_as("0", &field.sce_type);
    let value = match (&present, absent) {
        (None, _) => number,
        (Some(there), Absent::Never | Absent::Zero) => {
            format!("if ({there}) {number} else {zero}")
        }
        // What the value states, alone or in the arm of the group that holds
        // it on the side without its content (docs/adr/0065 §6 R4b), which
        // the arms keep apart from the content, so the two never both say it.
        (Some(there), Absent::Stated | Absent::Group) => format!(
            "if ({there}) {number} else ({} ?: {zero})",
            element(&field.id)
        ),
    };
    out.push_str(&format!("val _d_{name} = {value}\n"));
    // A value that states the number beside content says it twice, and must
    // say what the content does.
    if *absent == Absent::Stated {
        let there = present
            .as_deref()
            .expect("a number the value states is free: every measure may be absent");
        let stated = element(&field.id);
        out.push_str(&format!(
            "if ({there} && {stated} != null && {stated} != _d_{name}) {{\n    {}\n}}\n",
            disagree()
        ));
    }
    None
}
