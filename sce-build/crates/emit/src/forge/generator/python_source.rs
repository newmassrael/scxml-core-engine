// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The Python printer of a codec's encode plan (docs/adr/0081 §2, step 4).
//!
//! A Python value presents its elements as attributes, the members of a
//! `typing.Protocol` that names what a source of the codec is, and its encode
//! is a function over any source, `encode_source` of the codec's module: it
//! reads each element the source presents and derives every other element of
//! the frame from them, as the plan says, never from the value (docs/adr/0058
//! §1). A byte string or a text is presented as a subclass of the runtime's
//! `BoundedBytes` or `BoundedText` that names its bound, the abstract type of
//! §2 for Python: a class whose constructor checks, of an immutable value, so a
//! value of it holds its bound for as long as it lives and the encode over it
//! refuses nothing the bound decides. An element a gate decides is `None` where
//! it is absent, and the flag that says so is derived from it. What the encode
//! does refuse, it raises before the first byte, as the runtime's exception
//! class of the refusal's name.
//!
//! The printer reads the model only through the plan (§6): [`unlowered`] names
//! the first form a codec's plan uses that it does not print, and the Python
//! backend refuses such a codec by that form, as the C++ backend refuses one.
//! There is no other Python encode.

use super::*;
use crate::forge::codec_constraints::{flag_bits, DispatchBits, UseSite};
use crate::forge::codec_end::{EndRead, EndStep, Followed};
use crate::forge::codec_roles::{ElementId, GateGroup, GateVar, GroupArm, InputSource, InputValue};
use crate::forge::codec_totality::{largest_held, Refusal, RefusalKind};
use crate::forge::encode_plan::{
    Absent, Against, ArmDispatch, Automaton, CheckSite, Clause, CodecPlan, Derive, Element,
    EncodePlan, EntryId, Guard, HandedFrom, InputCheck, Law, Measure, Measured, Narrow, Number,
    NumberInto, Offset, Presence, Value, ValueCheck, Write,
};
use std::collections::{BTreeMap, BTreeSet};

pub(super) mod cbor;
pub(super) mod content_line;
pub(super) mod source_case;

/// Why a VLE or a QUIC integer the printer writes is of a width the runtime's
/// writer takes: the parser makes a VLE only of `uint16`, `uint32` or `uint64`
/// ("vle requires sce:type in {uint16, uint32, uint64}"), and a QUIC one only of
/// an unsigned type (docs/adr/0198).
const EVERY_VLE_WRITTEN: &str = "the parser makes a VLE only of uint16, uint32 or uint64, and a \
     QUIC integer only of an unsigned type, which the runtime writes";

/// Why a fixed field of a frame written field by field is of whole bytes: the
/// parser refuses one of part of its bytes there, which leaves bits no other
/// field can use (`bit_layout::refusal`); a field of part of its bytes is one
/// of a frame laid out by byte, written as a piece of its byte.
const STREAMED_WHOLE: &str = "the parser refuses a field of part of its bytes in a frame \
     written field by field (bit_layout::refusal)";

/// Why a flag the presence of several fields decides is one of fields held
/// together: two or more fields gated on one flag alone are the sides of one
/// group of it (`codec_roles::gate_groups`), as the C++ printer holds it.
const PRESENCE_TOGETHER: &str = "two or more fields gated on one flag alone are the sides of one \
     group of it, so they are there together (codec_roles::gate_groups)";

/// The first form of `plan` the Python printer does not print, as the clause
/// that names it, or `None` where it prints the codec whole.
pub(super) fn unlowered(plan: &CodecPlan<'_>, imports: &[ImportContext]) -> Option<String> {
    unlowered_forms(plan, imports).into_iter().next()
}

/// Every form of `plan` the Python printer does not print, in the order
/// [`unlowered`] meets them; empty where it prints the codec whole.
///
/// It prints a positional codec whose elements are integers, flag sets, enums,
/// byte strings, texts and bodies of codecs it prints that are handed no flag
/// input, each always there or decided by a gate on a flag of the codec's own;
/// whose every derived element is either a length, a count or an encoded
/// length of the elements it measures, held in a field of its own and gated
/// beside its content where its content is, a flag set exactly where the one
/// field it gates is there, or a flag a body says; whose every flag input the
/// value says is said by the field gated on it alone or by a body it is handed
/// on to or by the arm of its variant or by the start of a list held to a law;
/// whose lists may be held to the law their entries say their inputs by;
/// whose variant's arms are codecs it
/// prints, no two named ones of one class; and whose encode refuses only what
/// it raises itself, before the first
/// byte: a gate it cannot derive, an input a body or the entries of a list say
/// otherwise than they are handed, measures that disagree, a number past its
/// field, or what a codec it holds refuses. Every CBOR map ([`cbor`]) whose
/// entries are of the types docs/adr/0085 Landing order step 3a lowered
/// ([`crate::forge::cbor_codec::unlowered_forms`]) and every content-line
/// component ([`content_line`]) is printed. `imports` are the codec's own,
/// which say whether a codec it holds is printed
/// ([`ImportContext::python_printed`]).
pub(super) fn unlowered_forms(plan: &CodecPlan<'_>, imports: &[ImportContext]) -> Vec<String> {
    match plan {
        CodecPlan::Positional(plan) => positional_forms(plan, imports),
        CodecPlan::Cbor(plan) => {
            crate::forge::cbor_codec::unlowered_forms(plan, crate::generator::Language::Python)
        }
        CodecPlan::ContentLine(_) => Vec::new(),
        CodecPlan::Grammar(_) => vec!["a text codec read by a grammar".to_string()],
    }
}

/// The import of the codec a body of `plan` holds as `alias`, where the
/// Python backend prints it from its plan.
fn printed_import<'i>(imports: &'i [ImportContext], alias: &str) -> Option<&'i ImportContext> {
    imports
        .iter()
        .find(|import| import.alias == alias && import.python_printed)
}

/// Why the codec `plan` holds as `alias` is one the Python backend refuses,
/// the clause its own refusal names it by, or `None` where it prints it: a
/// codec that holds a refused codec is refused for it, at the field or the arm
/// that holds it, as the C++ backend refuses one.
fn refused_import(imports: &[ImportContext], alias: &str) -> Option<String> {
    match imports.iter().find(|import| import.alias == alias) {
        Some(import) if import.python_printed => None,
        Some(import) => {
            Some(import.python_unlowered.clone().unwrap_or_else(|| {
                "it was not read as the Python backend generates it".to_string()
            }))
        }
        None => Some("it is not imported".to_string()),
    }
}

/// [`unlowered_forms`] of a positional codec.
fn positional_forms(plan: &EncodePlan<'_>, imports: &[ImportContext]) -> Vec<String> {
    let m = plan.model;
    let mut forms = Vec::new();
    // A variant is presented as the arm the value holds, a value of the class
    // of the codec the arm holds, the default arm a `{Codec}Default` of the tag
    // it keeps and its body; the class of the arm says which arm it is, so two
    // arms whose codecs are one class could not be told apart. A known arm whose
    // body's tag is the arm's own holds the one arm of the body that tag names
    // (docs/adr/0100 §1.2, `Arm::held`). Each arm is written by the `encode_source`
    // of the codec it holds, which a codec the Python backend prints has.
    let mut classes: BTreeMap<(String, String), &str> = BTreeMap::new();
    for arm in &plan.arms {
        let held = arm.held();
        let Some(import) = printed_import(imports, held) else {
            let why = refused_import(imports, held)
                .expect("an import the Python backend does not print is one it refuses");
            forms.push(format!(
                "the arm `{held}` is a codec the Python backend refuses ({why})"
            ));
            continue;
        };
        if arm.tag.is_none() {
            continue;
        }
        let class = (import.namespace.clone(), import.type_name.clone());
        if let Some(other) = classes.insert(class, held) {
            forms.push(format!(
                "the arms `{other}` and `{held}` are values of one Python class, which a value \
                 cannot tell apart"
            ));
        }
    }
    // An input the value says (docs/adr/0065 §6 R4a) is read off it, by a
    // function of the module a parent calls, `input_<name>`, and by the encode
    // where a gate or a check reads it; one it does not say is a parameter of
    // the encode. It is said by the field gated on it alone, by the group
    // gated on it, by the body, always there, it is handed on to, by the arm
    // of the variant the value holds, through that body's or arm's codec's
    // own function, which a codec the Python backend prints has, or by the
    // start of the list held to it (docs/adr/0065 §6 R8), which the value
    // presents alone or a group holds, read off the arm the value holds
    // ([`said_input`]).
    for element in &plan.elements {
        forms.extend(value_forms(imports, &element.field.id, &element.value));
    }
    // A group (docs/adr/0065 §6 R4b, R4c) is presented as the dataclass of
    // its one arm's members, or the `Union` of a dataclass for each of its
    // arms, held optionally where the gates allow no arm; its gates are flags
    // of the codec's own or flag inputs, derived from the arm the value holds.
    // Its members are held as an element alone is, two lists of one count
    // (R5) as one `Aligned` of the two, and a list held to a law as a
    // `Lawful` of it, as one alone is, in that `Aligned` too, whichever of
    // the two it is: a flag of the codec's own bound to every entry is
    // derived from the start of the list the arm the value holds keeps, and
    // is the bits the value presents where it holds another arm or none; an
    // input of the codec's own is said by that start, read off the arm
    // ([`said_input`]), and by nothing where the value holds another arm.
    // The chain whose memberships are gates of a group (R6b) is held in each
    // arm as a `Chain` of the kinds the arm says, optionally where a gate of
    // its own may leave it out, and where the one gate on a bare entry holds as
    // the entry's `Placed` among the others (R6a); the roles hold no such
    // chain to a law, its entries' inputs being checked one by one.
    for group in plan.groups() {
        let label = super::rust_source::gates_label(group);
        for id in group.fields() {
            let member = m
                .fields
                .iter()
                .find(|f| f.id == id)
                .expect("a group's member is a field of the codec");
            let value = plan.value(member);
            forms.extend(value_forms(imports, id, &value));
            if matches!(&value, Value::List { law, .. } if !law.is_none())
                && group.chain() == Some(id)
            {
                forms.push(format!(
                    "group '{label}': a chain whose memberships are gates, held to a law"
                ));
            }
        }
    }
    for derived in &plan.derivations {
        match (&derived.element, &derived.by) {
            // A number into a field, or into a flag of a carrier: a length, a
            // count or an encoded length of the elements it measures, the
            // input a body or the arm the value holds says, read through its
            // codec's own function, or the start of a list held to a law
            // (docs/adr/0065 §6 R8), each of which that is there says the
            // same number or the value is refused. A field holds it where it
            // may fit, refused where it may not; where nothing it measures is
            // there the field holds zero, what the value states, or what the
            // arm of a group that holds it on the side without its content
            // does (R4b); a flag folds it into its carrier, as a presence flag
            // is folded.
            (_, Derive::Number(_)) => {}
            // A presence flag, set exactly where the field it gates is there,
            // or the first of fields one group holds together
            // ([`PRESENCE_TOGETHER`]).
            (ElementId::Flag { .. }, Derive::Presence(_)) => {}
            // A flag of a disjunction, what the arm the value holds gives it
            // (docs/adr/0065 §6 R4c).
            (ElementId::Flag { .. }, Derive::ArmFlag { .. }) => {}
            // The tag of the arm of the variant the value holds, into a field
            // or a flag of a carrier, and the bits of a carrier the arm of
            // each embedded body's variant fills, each read through that
            // body's codec's own `tag`.
            (ElementId::Field(_) | ElementId::Flag { .. }, Derive::VariantTag) => {}
            (ElementId::Flag { .. }, Derive::ParentTag(_)) => {}
            // The flag a chain's entry is closed by, which the walk of the
            // chain sets on each entry as it writes it.
            (ElementId::Flag { .. }, Derive::ChainContinuation) => {}
            // docs/adr/0100 §3: the one value the document fixes, whole in a
            // field the value holds no attribute of, or in a flag of a carrier
            // the value presents whole.
            (ElementId::Field(_) | ElementId::Flag { .. }, Derive::Fixed { .. }) => {}
            (element, _) => forms.push(format!(
                "element '{element}': an element the encode derives other than a length, \
                 a presence flag, a group's flag or a variant's tag"
            )),
        }
    }
    // A gate the encode cannot derive the presence from is a check the value
    // is held to before the first byte, as the encode writes the carriers it
    // reads: a flag of the codec's own carriers, an input it is handed, what
    // the arm the value holds of a group of a chain's memberships says, or
    // whether the chain the value holds has an entry of a kind.
    // An input a body or the entries of a list say, held before the first
    // byte to what this codec hands them from a carrier or an input of its
    // own; a value that says nothing of it disagrees with nothing
    // (docs/adr/0065 §6 R4e).
    // An input a chain's entry says that the chain supplies from the entry
    // before is held, entry by entry, to whether the entry before was of the
    // kind. A chain walked as slots holds its named entry apart from the
    // others, which a check of each entry would not read; as in C++, it has no
    // lowering.
    for check in &plan.input_checks {
        if let CheckSite::List { list } = &check.site {
            if plan.walks_as_slots(list) {
                forms.push(format!(
                    "field '{}': a chain of slots whose entries are held to an input",
                    list.id
                ));
            }
        }
    }
    // A body or a list whose value may read to the end of the frame where
    // another read follows it is held to reading to no end there before the
    // first byte, each entry as the list holds it, and the codec answers
    // whether a value of it reads to the end by the step that may
    // (docs/adr/0102, amendment of 2026-12-22). A chain of slots holds its
    // named entry apart from the others, which neither the check of each
    // entry nor the test of its last reads in the frame's order; as in C++, it
    // has no lowering.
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
    let numbers = derived_whole(plan);
    for write in &plan.program {
        match write {
            Write::Whole(field) | Write::Tail { field, .. } => {
                forms.extend(unread_form(plan, &numbers, field));
            }
            Write::Byte { pieces, .. } => {
                for (field, _) in pieces {
                    forms.extend(unread_form(plan, &numbers, field));
                }
            }
            // A field is written always, where the value holds it, or where its
            // gate holds, tested on the carriers as the encode writes them, on
            // the inputs it is handed, on the arm the value holds of a group
            // whose gate is a chain's membership, and on the entries of a chain
            // for any other membership. A fixed field is of whole bytes
            // ([`STREAMED_WHOLE`]) and a VLE of a width the runtime writes
            // ([`EVERY_VLE_WRITTEN`]); a body or a list is named by the
            // elements above. A list is walked entry by entry, setting on each
            // entry but the last the flag the chain ends on and handing each
            // entry what the one before it was; a list held to a law through
            // its `Lawful`, and a bare entry's chain through its `Placed`, each
            // of which reads as its entries, the named entry made at its place
            // (docs/adr/0065 §6 R6a).
            Write::Streamed { field, .. } => {
                forms.extend(unread_form(plan, &numbers, field));
            }
            // The variant above names it.
            Write::Variant => {}
        }
    }
    forms.dedup();
    forms
}

/// What of `id`, an element of the abstract type `value` the value presents
/// alone or a group of it holds, the printer does not print: it prints an
/// integer, a flag set, an enum, a byte string, a text, and a body or a list
/// of a codec the Python backend prints, a list held to the law its entries
/// say their inputs by as a `Lawful` of it (docs/adr/0065 §6 R8). A float and
/// a bool have no lowering, as in C++.
fn value_forms(imports: &[ImportContext], id: &str, value: &Value<'_>) -> Vec<String> {
    let mut forms = Vec::new();
    match value {
        Value::Scalar(t) if t.int_bit_width().is_some() => {}
        Value::Scalar(SceType::Enum(_)) => {}
        Value::Scalar(t) => forms.push(format!("field '{id}': a `{}` field", t.as_attr())),
        Value::Bytes(_) | Value::Text(_) => {}
        // A body is written by its codec's own `encode_source`, which a codec
        // the Python backend prints has, handed each input it takes and does
        // not say from a carrier or an input of this codec's.
        Value::Body { codec } => {
            if let Some(why) = refused_import(imports, codec) {
                forms.push(format!(
                    "field '{id}': a body of `{codec}`, a codec the Python backend refuses ({why})"
                ));
            }
        }
        // A list is walked, each entry written by its codec's own
        // `encode_source`, which a codec the Python backend prints has, handed
        // as a body is; its law reads each entry through that codec's own
        // `input_<name>`.
        Value::List { codec, .. } => {
            if let Some(why) = refused_import(imports, codec) {
                forms.push(format!(
                    "field '{id}': a list of `{codec}`, a codec the Python backend refuses ({why})"
                ));
            }
        }
    }
    forms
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

/// The fields of `plan` the encode derives whole, each written as its local
/// `_d_<field>`: a number, the tag of the arm of the variant the value
/// holds, or the one value the document fixes the field to (docs/adr/0100
/// §3).
fn derived_whole(plan: &EncodePlan<'_>) -> BTreeSet<String> {
    let mut whole = derived_numbers(plan);
    for derived in &plan.derivations {
        if let (ElementId::Field(id), Derive::VariantTag | Derive::Fixed { .. }) =
            (&derived.element, &derived.by)
        {
            whole.insert(id.clone());
        }
    }
    whole
}

/// Whether the printer cannot read `field` as a write reads it: the value
/// presents it alone or as a member of a group, or the encode derives it
/// whole.
fn unread_form(
    plan: &EncodePlan<'_>,
    numbers: &BTreeSet<String>,
    field: &CodecField,
) -> Option<String> {
    (element_of(plan, &field.id).is_none()
        && plan.roles.group_of(&field.id).is_none()
        && !numbers.contains(&field.id))
    .then(|| {
        format!(
            "field '{}': a field the value neither presents nor the encode derives as a number",
            field.id
        )
    })
}

/// The element of `plan` the value presents as `id`, if it presents one.
fn element_of<'p, 'm>(plan: &'p EncodePlan<'m>, id: &str) -> Option<&'p Element<'m>> {
    plan.elements.iter().find(|e| e.field.id == id)
}

/// Whether the Python value of `plan`, a plan [`unlowered`] answers `None` for,
/// holds no field `id` of its own: the encode derives it (docs/adr/0081 §3)
/// and the value does not state it while its content is absent, or a group
/// holds it (docs/adr/0065 §6 R4), which is the value's field.
pub(super) fn derived_field(plan: &EncodePlan<'_>, id: &str) -> bool {
    (derived_whole(plan).contains(id) || plan.roles.group_of(id).is_some())
        && element_of(plan, id).is_none()
}

/// The chain `id` the value `value` of `plan`, whose class is `struct_name`,
/// holds (docs/adr/0229): its attribute, or, for a chain a gate group holds
/// (docs/adr/0065 §6 R4), its member of the arm the value holds, read as the
/// encode reads a member ([`off_arm`]); and whether it is `None` where the
/// value holds no chain, a chain a gate decides or a group holds. Whatever
/// the class it is held in (a bound's, a law's, an arm's `Chain` or
/// `Placed`), it is its entries in the order the frame holds them.
pub(super) fn chain_entries(
    plan: &EncodePlan<'_>,
    l: &LangCtx,
    struct_name: &str,
    id: &str,
    value: &str,
) -> (String, bool) {
    match plan.roles.group_of(id) {
        Some(group) => {
            let held = format!("{value}.{}", super::rust_source::group_accessor(group));
            (
                off_arm(
                    l,
                    struct_name,
                    group,
                    id,
                    &held,
                    &|read: &str| read.to_string(),
                    Some("None"),
                ),
                true,
            )
        }
        None => (
            format!("{value}.{}", l.codec_field_id(id)),
            element_of(plan, id).is_some_and(|element| element.presence.optional()),
        ),
    }
}

/// The expression the encode reads the element `id` by: an attribute of the
/// source, or, for a member of a group, the local the encode binds it to off
/// the arm the value holds, `None` where that arm does not hold it.
fn element_read(plan: &EncodePlan<'_>, l: &LangCtx, id: &str) -> String {
    let name = l.codec_field_id(id);
    if plan.roles.group_of(id).is_some() {
        format!("_e_{name}")
    } else {
        format!("src.{name}")
    }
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

/// The Python text the printer gives a codec's module.
pub(super) struct PythonSource {
    /// Before the value's class: the class of each byte string's and text's
    /// bound, the `Protocol` a source of the codec satisfies, and the encode
    /// over any source, `encode_source`.
    pub(super) before: String,
    /// The value's `__setattr__`, which holds each byte string and text to its
    /// bound wherever it is set, where the value is made and after; empty
    /// where it presents none.
    pub(super) hold: String,
    /// For each byte string, text and body the value presents, by field id,
    /// the type the value's field is declared as and the default it takes.
    pub(super) declared: BTreeMap<String, (String, String)>,
    /// The import of the runtime's classes the module names, one statement for
    /// each module of `sce_forge_runtime` a line; empty where it names none.
    pub(super) runtime: String,
    /// The modules of the printed codecs the value holds a body of, each
    /// imported whole under its alias, one statement a line; empty where it
    /// holds none.
    pub(super) modules: String,
    /// Whether a default of the value's fields is made by a factory, a body's
    /// class, which the module imports `field` of `dataclasses` for.
    pub(super) factory: bool,
    /// For each element the decode makes other than as the local it read, by
    /// field id, the expression it makes it of.
    pub(super) decoded: BTreeMap<String, String>,
    /// Each gate group the value holds as one field (docs/adr/0065 §6 R4), in
    /// the order of the plan's groups; its members are no fields of their own.
    pub(super) groups: Vec<GroupField>,
    /// Whether the module names `typing.Union`, the type of a group of several
    /// arms and of a variant.
    pub(super) union: bool,
    /// The variant the value holds in its `body`, where the codec has one.
    pub(super) variant: Option<VariantField>,
}

/// The variant as the value holds it: its `body`, of the type
/// `{Codec}Variant`, the `Union` of a class for each arm.
pub(super) struct VariantField {
    /// The default `body` takes: a factory of the arm the document marks as
    /// the one a value starts in, or else of the first.
    pub(super) default: String,
    /// The class of the default arm, which the decode makes of the tag it
    /// read and the body, where the variant has one.
    pub(super) default_arm: Option<String>,
}

/// The attribute a value holds its variant's arm in, as every printer names
/// it (`VARIANT_MEMBER`).
const VARIANT: &str = super::rust_source::VARIANT_MEMBER;

impl PythonSource {
    /// What the codec's template reads of the printed text, as its
    /// `python_source`: the template names each part, and the printer says
    /// what each holds.
    pub(super) fn context(&self) -> serde_json::Value {
        serde_json::json!({
            "before": self.before,
            "hold": self.hold,
            "runtime": self.runtime,
            "modules": self.modules,
            "factory": self.factory,
            "union": self.union,
            "groups": self
                .groups
                .iter()
                .map(|group| serde_json::json!({
                    "name": group.name,
                    "ty": group.ty,
                    "default": group.default,
                    "decoded": group.decoded,
                }))
                .collect::<Vec<_>>(),
            "variant": self.variant.as_ref().map(|variant| serde_json::json!({
                "default": variant.default,
                "default_arm": variant.default_arm,
            })),
        })
    }
}

/// A gate group as the value holds it: one field of the value's class.
pub(super) struct GroupField {
    /// The field's name, the group's accessor.
    pub(super) name: String,
    /// The type it is declared as.
    pub(super) ty: String,
    /// The default it takes.
    pub(super) default: String,
    /// The expression the decode makes it of, over the locals it read each
    /// member and carrier into and the inputs it is handed.
    pub(super) decoded: String,
}

/// The module alias a printed codec's module is imported under where a
/// printed parent writes a body of it (`python_module_alias`), and the class
/// of its value.
fn body_module(import: &ImportContext) -> (String, &str) {
    (python_module_alias(&import.namespace), &import.type_name)
}

/// One arm of the codec's variant as the printed module reads it off the arm
/// a value holds: by the class of the arm, a value of the arm's codec's class
/// or, for the default arm, the `{Codec}Default` that keeps its tag beside its
/// body.
struct ArmRead {
    /// The class `isinstance` tests the arm a value holds against.
    class: String,
    /// The alias the module imports the arm's codec's module under, whose
    /// `encode_source` and `input_<name>` read the arm's body.
    module: String,
    /// The import alias of the arm's codec, which the plan names it by.
    alias: String,
    /// The import alias of the codec the arm holds: `alias`, or for a known
    /// arm whose body's tag is the arm's own, the codec of the one arm of the
    /// body that tag names (docs/adr/0100 §1.2, `Arm::held`).
    held: String,
    /// The tag the arm names, `None` for the default arm, which keeps its own.
    tag: Option<u64>,
}

impl ArmRead {
    /// The arm's body, a source of its codec, read off `arm`, what the value
    /// holds where it holds this arm: the arm itself, or the default arm's
    /// body.
    fn body(&self, arm: &str) -> String {
        match self.tag {
            Some(_) => arm.to_string(),
            None => format!("{arm}.body"),
        }
    }

    /// The tag of the arm, read off `arm` for the default arm.
    fn tag(&self, arm: &str) -> String {
        match self.tag {
            Some(tag) => tag.to_string(),
            None => format!("{arm}.tag"),
        }
    }
}

/// The class of the default arm of the variant of the codec `struct_name`.
fn default_arm_class(struct_name: &str) -> String {
    format!("{struct_name}Default")
}

/// The local the encode reads the arm the value holds by.
const ARM: &str = "_v_body";

/// The arms of the variant of `plan`, in the plan's order (those it names,
/// then the default), each a codec the Python backend prints; empty where the
/// codec has no variant.
fn variant_arms(
    plan: &EncodePlan<'_>,
    imports: &[ImportContext],
    struct_name: &str,
) -> Vec<ArmRead> {
    plan.arms
        .iter()
        .map(|arm| {
            let import = printed_import(imports, arm.held())
                .expect("`unlowered` prints a variant whose every arm is printed");
            let (module, class) = body_module(import);
            ArmRead {
                class: match arm.tag {
                    Some(_) => format!("{module}.{class}"),
                    None => default_arm_class(struct_name),
                },
                module,
                alias: arm.codec.to_string(),
                held: arm.held().to_string(),
                tag: arm.tag,
            }
        })
        .collect()
}

/// A Python expression that is `each(arm)` of the arm `held` holds among
/// `arms`, each tested by its class but the last, which is what `held` holds
/// where it holds none of the others; `otherwise` where `held` may hold an arm
/// outside `arms`, which then ends the chain.
fn arm_chain(
    arms: &[&ArmRead],
    held: &str,
    otherwise: Option<&str>,
    each: &dyn Fn(&ArmRead) -> String,
) -> String {
    let mut chain = String::new();
    for (i, arm) in arms.iter().enumerate() {
        if i + 1 == arms.len() && otherwise.is_none() {
            chain.push_str(&each(arm));
        } else {
            chain.push_str(&format!(
                "{} if isinstance({held}, {}) else ",
                each(arm),
                arm.class
            ));
        }
    }
    if let Some(otherwise) = otherwise {
        chain.push_str(otherwise);
    }
    format!("({chain})")
}

/// Each arm of `arms`, the arms of `plan`'s variant, whose body is dispatched
/// on the flag `flag` of `carrier` where that flag lies outside the variant's
/// tag (`DispatchBits::Derived`, docs/adr/0100 §1.2), with its dispatch, in
/// the order of the arms: read from the plan's `arm_dispatches` alone.
fn arm_dispatches_into<'a, 'm>(
    plan: &'a EncodePlan<'m>,
    arms: &'a [ArmRead],
    carrier: &str,
    flag: &str,
) -> Vec<(&'a ArmRead, &'a ArmDispatch<'m>)> {
    arms.iter()
        .filter_map(|arm| {
            plan.arm_dispatches
                .iter()
                .filter(|d| d.carrier.id == carrier && d.flag.name == flag)
                .filter(|d| d.bits == DispatchBits::Derived)
                .find(|d| match d.site {
                    UseSite::Arm { tag } => arm.tag == Some(tag),
                    UseSite::Default => arm.tag.is_none(),
                    UseSite::Embed { .. } => false,
                })
                .map(|d| (arm, d))
        })
        .collect()
}

/// What an encode takes of the tag a body's arm holds: the bits `mask`, or the
/// tag whole, with none, where the encode refuses one past the flag
/// (`TagTerm::held_mask`, `ArmDispatch::held_mask`).
fn taken(mask: Option<u64>) -> String {
    mask.map_or(String::new(), |mask| format!(" & 0x{mask:X}"))
}

/// The class a byte string, a text or a list of `struct_name` is held in, the
/// runtime class it is a subclass of, what it counts, and a literal of its
/// fewest `least` units; a list's fewest entries are values of the entries'
/// codec, which `held_as` makes, so its literal is the empty one.
fn bounded_class(
    struct_name: &str,
    id: &str,
    value: &Value<'_>,
    least: u64,
) -> (String, &'static str, &'static str, String) {
    let pascal = filters::to_pascal_case(id.to_string());
    // The fewest units the class holds, zeros, spelled as a literal: the
    // default is evaluated in the class body, where a field named `bytes`
    // declared before it would hide the builtin.
    match value {
        Value::Text(_) => (
            format!("{struct_name}{pascal}Text"),
            "BoundedText",
            "UTF-8 bytes",
            format!("\"\\x00\" * {least}"),
        ),
        Value::List { .. } => (
            format!("{struct_name}{pascal}List"),
            "BoundedTuple",
            "entries",
            "()".to_string(),
        ),
        _ => (
            format!("{struct_name}{pascal}Bytes"),
            "BoundedBytes",
            "bytes",
            format!("b\"\\x00\" * {least}"),
        ),
    }
}

/// The bits and the signedness of the integer `field` holds, `None` where it
/// holds none: its type's, narrowed to the bits a fixed field has on the wire
/// (a VLE's type bounds its value alone, as the wire carries any ZInt64).
fn int_width(field: &CodecField) -> Option<(u32, bool)> {
    let bits = field.sce_type.int_bit_width()?;
    let bits = match field.bit_size {
        BitSize::Fixed { bits: wire } => wire.min(bits),
        _ => bits,
    };
    Some((bits, field.sce_type.is_signed()))
}

/// The class the integer `field` of `struct_name` is held in, a subclass of
/// the runtime's `BoundedInt` that names its width and signedness
/// ([`int_width`]), its definition put into `gathered`.
fn int_class(gathered: &mut Gathered, struct_name: &str, field: &CodecField) -> String {
    let (bits, signed) = int_width(field).expect("the field holds an integer");
    let id = &field.id;
    let class = format!(
        "{struct_name}{}Int",
        filters::to_pascal_case(id.to_string())
    );
    gathered.runtime("bounded", "BoundedInt");
    let kind = if signed { "a signed" } else { "an unsigned" };
    gathered.classes.push_str(&format!(
        "class {class}(BoundedInt):\n\
         \x20   \"\"\"The ``{id}`` element of :class:`{struct_name}`, {kind} integer of\n\
         \x20   {bits} bits, held to them where a value of it is made (docs/adr/0081 §2).\"\"\"\n\
         \n\
         \x20   BITS = {bits}\n\
         \x20   SIGNED = {}\n\n\n",
        if signed { "True" } else { "False" }
    ));
    class
}

/// The Python text of the codec `plan`, whose value's class is `struct_name`;
/// the plan is one [`unlowered`] answers `None` for.
pub(super) fn render(
    plan: &EncodePlan<'_>,
    l: &LangCtx,
    imports: &[ImportContext],
    struct_name: &str,
) -> PythonSource {
    let codec = Printed {
        plan,
        l,
        imports,
        struct_name,
    };
    let mut gathered = Gathered::default();
    let mut hold = String::new();
    let mut declared = BTreeMap::new();
    let mut decoded = BTreeMap::new();
    // The type the source presents each element as.
    let mut presented: BTreeMap<String, String> = BTreeMap::new();
    for element in &plan.elements {
        let id = &element.field.id;
        let gated = element.presence == Presence::Gated;
        // A number the value states only while the content it measures is
        // absent (docs/adr/0058 §1): `None` while it is there, which the
        // encode then derives from it, and the decode gives back `None` where
        // it read any of it.
        // It is an integer of its field's width, as any is.
        if element.presence == Presence::Stated {
            let class = int_class(&mut gathered, struct_name, element.field);
            let optional = format!("Optional[{class}]");
            presented.insert(id.clone(), optional.clone());
            declared.insert(id.clone(), (optional, "None".to_string()));
            hold.push_str(&hold_line(
                &hold,
                &l.codec_field_id(id),
                &format!("None if value is None else {class}(value)"),
            ));
            let contents: Vec<String> = stated_contents(plan, id)
                .iter()
                .map(|content| format!("{} is None", l.codec_field_decode_local(&content.id)))
                .collect();
            decoded.insert(
                id.clone(),
                format!(
                    "{} if {} else None",
                    l.codec_field_decode_local(id),
                    contents.join(" and ")
                ),
            );
            continue;
        }
        let held = held_as(&mut gathered, &codec, element.field, &element.value, gated);
        presented.insert(id.clone(), held.presented);
        // An integer is the number the decode read, signed where its field is
        // (`byte_read`, `decode_multibyte_unified`), which `__setattr__` makes
        // a value of its class as it is set.
        // A list held to a law is made of the start the frame gave and the
        // entries the decode read, where it read it.
        if let Some(lawful) = decoded_lawful(plan, l, struct_name, id) {
            let made = if gated {
                format!(
                    "None if {} is None else {lawful}",
                    l.codec_field_decode_local(id)
                )
            } else {
                lawful
            };
            decoded.insert(id.clone(), made);
        }
        if let Some(line) = held.hold {
            hold.push_str(&hold_line(&hold, &l.codec_field_id(id), &line));
        }
        // An enum takes the type and the default the template gives every
        // field of its type; an integer is declared as the class of its
        // width, and a flag set keeps the default its flags give it, which
        // the template prefers to the one declared here.
        if held.class.is_some() || !matches!(element.value, Value::Scalar(_)) {
            declared.insert(id.clone(), (held.ty, held.default));
        }
    }
    // Each group, its arms' classes before the source that presents it.
    let mut groups = Vec::new();
    let mut union = false;
    for group in plan.groups() {
        let (field, presents) = group_part(&mut gathered, &codec, group, &mut union);
        presented.insert(field.name.clone(), presents);
        groups.push(field);
    }
    // The variant, its classes after the groups'.
    let variant = variant_part(&mut gathered, plan, imports, struct_name);
    if variant.is_some() {
        union = true;
        presented.insert(VARIANT.to_string(), format!("{struct_name}Variant"));
    }
    let runtime = gathered.runtime_imports();
    let Gathered {
        classes: mut before,
        modules,
        factory,
        ..
    } = gathered;

    // The source: what the encode reads, each element by the attribute a value
    // holds it in, `None` where a gate leaves it out.
    before.push_str(&format!(
        "class {struct_name}Source(Protocol):\n\
         \x20   \"\"\"The elements a value of :class:`{struct_name}` presents, which its encode\n\
         \x20   reads (docs/adr/0081 §2): any object that presents them is a source of it.\n\
         \x20   The encode derives every other element of the frame.\"\"\"\n"
    ));
    let names = plan
        .elements
        .iter()
        .map(|element| (l.codec_field_id(&element.field.id), &element.field.id))
        .chain(groups.iter().map(|group| (group.name.clone(), &group.name)));
    let variant_key = VARIANT.to_string();
    let names = names.chain(
        variant
            .is_some()
            .then(|| (variant_key.clone(), &variant_key)),
    );
    for (name, key) in names {
        before.push_str(&format!(
            "\n    @property\n    def {name}(self) -> {}: ...\n",
            presented[key]
        ));
    }

    // A dataclass's constructor sets each field as an attribute, so one
    // `__setattr__` holds a byte string or a text to its bound where the value
    // is made and wherever it is set after.
    let hold = setattr(&hold);

    PythonSource {
        before: format!(
            "{}\n\n\n{}{}{}{}",
            before.trim_end_matches('\n'),
            encode_source(plan, l, imports, struct_name),
            input_functions(plan, l, imports, struct_name),
            end_function(plan, l, imports, struct_name),
            tag_function(plan, imports, struct_name)
        ),
        variant,
        hold: hold.trim_end_matches('\n').to_string(),
        declared,
        runtime,
        modules: modules.into_iter().collect::<Vec<_>>().join("\n"),
        factory,
        decoded,
        groups,
        union,
    }
}

/// What the declarations of a module's elements gather as they are printed:
/// the classes before the source (each bound's, each group arm's), the
/// runtime's classes they name, the modules of the codecs they hold, and
/// whether a default is made by a factory.
#[derive(Default)]
struct Gathered {
    /// The classes, each followed by two blank lines.
    classes: String,
    /// The runtime's classes named, by the module of `sce_forge_runtime`
    /// that defines them.
    runtime: BTreeMap<&'static str, BTreeSet<&'static str>>,
    /// The `from . import` statements of the held codecs' modules.
    modules: BTreeSet<String>,
    /// Whether a default is made by `field(default_factory=..)`.
    factory: bool,
    /// The kinds of entry whose classes are among `classes`, each once.
    keys: BTreeSet<String>,
}

impl Gathered {
    /// Names the runtime's class `name` of its module `module`.
    fn runtime(&mut self, module: &'static str, name: &'static str) {
        self.runtime.entry(module).or_default().insert(name);
    }

    /// The import statements of the runtime's classes named, one a line.
    fn runtime_imports(&self) -> String {
        self.runtime
            .iter()
            .map(|(module, names)| {
                format!(
                    "from sce_forge_runtime.{module} import {}",
                    names.iter().copied().collect::<Vec<_>>().join(", ")
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// The codec a module is printed for: its plan, the language, its imports,
/// and the class of its value.
struct Printed<'p, 'm> {
    plan: &'p EncodePlan<'m>,
    l: &'p LangCtx,
    imports: &'p [ImportContext],
    struct_name: &'p str,
}

/// How a class of the module holds one element where it is there.
struct Held {
    /// The type a source presents it as.
    presented: String,
    /// The type the class declares it as.
    ty: String,
    /// The default the class gives it.
    default: String,
    /// Where a class holds its bound, what `__setattr__` makes of `value`.
    hold: Option<String>,
    /// The class of its bound, where it has one.
    class: Option<String>,
    /// For a list always there, the expression that makes its default anew,
    /// and whether that value may be shared as a class's default: a tuple or a
    /// `Lawful` of no entries, which cannot change, may; one that holds entries
    /// made by default, each a dataclass a caller can change, may not.
    fresh: Option<(String, bool)>,
    /// Whether it is a list held as the `Lawful` of its law, which is made of
    /// a start and entries where a list alone is made of its entries.
    lawful: bool,
}

impl Held {
    /// What a class makes of `list`, a list of the element as a value sets
    /// it: the class of its bound made of it, or the `Lawful` made of the
    /// start and the entries it holds.
    fn remade(&self, list: &str) -> String {
        let class = self
            .class
            .as_ref()
            .expect("a list is held in the class of its bound or its law");
        if self.lawful {
            format!("{class}({list}.start, {list}.entries)")
        } else {
            format!("{class}({list})")
        }
    }
}

/// How a class holds `field`, of the abstract type `value`, `Optional` where
/// `gated`: a body as any source of its codec, held as its codec's value, made
/// by default by its class; a byte string, a text or a list as the class of
/// its bound, which `__setattr__` makes wherever it is set, and a list held to
/// a law as the `Lawful` of it ([`law_part`]); anything else as its declared
/// type. The classes and modules it names go into `gathered`.
fn held_as(
    gathered: &mut Gathered,
    codec: &Printed<'_, '_>,
    field: &CodecField,
    value: &Value<'_>,
    gated: bool,
) -> Held {
    let (l, imports, struct_name) = (codec.l, codec.imports, codec.struct_name);
    let optional = |ty: &str| {
        if gated {
            format!("Optional[{ty}]")
        } else {
            ty.to_string()
        }
    };
    let id = &field.id;
    // The bound, and for a list the class of its entries.
    let (bound, entry) = match value {
        // A body is any source of its codec, which that codec's module names;
        // a class holds its codec's value, made by default by its class.
        Value::Body { codec } => {
            let import = printed_import(imports, codec)
                .expect("`unlowered` prints a body of a printed codec only");
            let (alias, class) = body_module(import);
            gathered
                .modules
                .insert(format!("from . import {} as {alias}", import.namespace));
            let default = if gated {
                "None".to_string()
            } else {
                gathered.factory = true;
                format!("field(default_factory={class})")
            };
            return Held {
                presented: optional(&format!("{alias}.{class}Source")),
                ty: optional(class),
                default,
                hold: None,
                class: None,
                fresh: None,
                lawful: false,
            };
        }
        // An integer is held in the class of its field's width and
        // signedness, which `__setattr__` makes wherever it is set, so a
        // number past the width is refused where it is made, never written as
        // the bits of it the field holds.
        Value::Scalar(_) if int_width(field).is_some() => {
            let class = int_class(gathered, struct_name, field);
            return Held {
                presented: optional(&class),
                ty: optional(&class),
                default: if gated {
                    "None".to_string()
                } else {
                    l.default_expr(&field.sce_type)
                },
                hold: Some(if gated {
                    format!("None if value is None else {class}(value)")
                } else {
                    format!("{class}(value)")
                }),
                class: Some(class),
                fresh: None,
                lawful: false,
            };
        }
        // An enum's first variant is made where it is called
        // (`class_body_default`), by the factory the class body names.
        Value::Scalar(ty) => {
            gathered.factory |= !gated && matches!(field.sce_type, SceType::Enum(_));
            let ty = l.type_name(ty);
            return Held {
                presented: optional(&ty),
                ty: optional(&ty),
                default: if gated {
                    "None".to_string()
                } else {
                    class_body_default(l, &field.sce_type)
                },
                hold: None,
                class: None,
                fresh: None,
                lawful: false,
            };
        }
        Value::Bytes(bound) | Value::Text(bound) => (bound, None),
        // A list's entries are written by their codec's module, imported whole
        // as a body's is.
        Value::List { codec, bound, .. } => {
            let import = printed_import(imports, codec)
                .expect("`unlowered` prints a list of a printed codec only");
            let (module, entry) = body_module(import);
            gathered
                .modules
                .insert(format!("from . import {} as {module}", import.namespace));
            (bound, Some(format!("{module}.{entry}")))
        }
    };
    let (class, base, unit, fewest) = bounded_class(struct_name, id, value, bound.least);
    gathered.runtime("bounded", base);
    let held = match bound.most {
        Some(most) => format!("{} to {most} {unit}", bound.least),
        None => format!(
            "{} or more {unit}, the protocol stating no most",
            bound.least
        ),
    };
    let most = bound
        .most
        .map_or_else(|| "None".to_string(), |most| most.to_string());
    gathered.classes.push_str(&format!(
        "class {class}({base}):\n\
         \x20   \"\"\"The ``{id}`` element of :class:`{struct_name}`, {held},\n\
         \x20   held to that bound where a value of it is made (docs/adr/0077 §3).\"\"\"\n\
         \n\
         \x20   LEAST = {least}\n\
         \x20   MOST = {most}\n\n\n",
        least = bound.least
    ));
    let made = if gated {
        format!("None if value is None else {class}(value)")
    } else {
        format!("{class}(value)")
    };
    let default = if gated {
        "None".to_string()
    } else if bound.least == 0 {
        format!("{class}()")
    } else if let Some(entry) = &entry {
        // A chain of a least past zero (docs/adr/0065 §6 R7) starts with that
        // many entries, each its codec's value made by default and each a
        // value of its own, so the default is made anew for every value.
        gathered.factory = true;
        format!(
            "field(default_factory=lambda: {class}({entry}() for _ in range({})))",
            bound.least
        )
    } else {
        format!("{class}({fewest})")
    };
    // The fewest entries of a list always there, each its codec's value made
    // by default, of the class `of` makes them into, and whether the value it
    // makes may be shared: one of no entries holds nothing a caller can change.
    let made_anew = |of: &str, entry: &str| {
        if bound.least == 0 {
            (format!("{of}()"), true)
        } else {
            (
                format!("{of}({entry}() for _ in range({}))", bound.least),
                false,
            )
        }
    };
    // A list held to the law its entries say their inputs by is held as the
    // `Lawful` of it, its entries in the class of their bound: made of the
    // start and the entries wherever it is set, and by default from the start
    // its first entry says.
    if let (
        Value::List {
            codec: entries,
            law,
            ..
        },
        Some(entry),
    ) = (value, &entry)
    {
        if !law.is_none() {
            let lawful = law_part(gathered, codec, id, entries, law, &class);
            gathered.factory |= !gated;
            let mut held = Held {
                presented: optional(&lawful),
                ty: optional(&lawful),
                default: if gated {
                    "None".to_string()
                } else if bound.least == 0 {
                    format!("field(default_factory={lawful}.of)")
                } else {
                    format!(
                        "field(default_factory=lambda: {lawful}.of({entry}() for _ in range({})))",
                        bound.least
                    )
                },
                hold: None,
                fresh: (!gated).then(|| made_anew(&format!("{lawful}.of"), entry)),
                class: Some(lawful),
                lawful: true,
            };
            let made = held.remade("value");
            held.hold = Some(if gated {
                format!("None if value is None else {made}")
            } else {
                made
            });
            return held;
        }
    }
    let fresh = match &entry {
        Some(entry) if !gated => Some(made_anew(&class, entry)),
        _ => None,
    };
    Held {
        presented: optional(&class),
        ty: optional(&class),
        default,
        hold: Some(made),
        class: Some(class),
        fresh,
        lawful: false,
    }
}

/// The class of the list `id` of the codec whose value's class is
/// `struct_name`, held to the law its entries say their inputs by
/// (docs/adr/0065 §6 R8).
fn lawful_class(struct_name: &str, id: &str) -> String {
    format!(
        "{struct_name}{}Lawful",
        filters::to_pascal_case(id.to_string())
    )
}

/// `items` as a Python tuple's literal.
fn tuple_literal(items: &[String]) -> String {
    match items {
        [] => "()".to_string(),
        [one] => format!("({one},)"),
        many => format!("({})", many.join(", ")),
    }
}

/// The law of the list `id` of `codec`, whose entries are values of the codec
/// imported as `entries` held in the class `list` of their bound, and the
/// class that holds the list to it, into `gathered` (docs/adr/0065 §6 R8): the
/// runtime's automaton for each input the list hands its entries, reading it
/// off an entry through the entry codec's own `input_<name>`, a `Uniform` of a
/// flag bound to every entry and an `AfterKey` of an input the chain supplies
/// from the entry before, named as every printer names the law; and the
/// `Lawful` of it, which a value holds the list as. Answers the class.
fn law_part(
    gathered: &mut Gathered,
    codec: &Printed<'_, '_>,
    id: &str,
    entries: &str,
    law: &Law,
    list: &str,
) -> String {
    let struct_name = codec.struct_name;
    let import = printed_import(codec.imports, entries)
        .expect("`unlowered` prints a list of a printed codec only");
    let (module, _) = body_module(import);
    let mut automata = Vec::new();
    for input in &law.inputs {
        let says = format!("{module}.input_{}", input_name(&input.input));
        automata.push(match input.automaton {
            Automaton::Uniform => {
                gathered.runtime("law", "Uniform");
                format!("Uniform({says})")
            }
            Automaton::AfterKey { id: kind } => {
                gathered.runtime("law", "AfterKey");
                let key = key_class(gathered, codec, id, kind);
                format!("AfterKey({says}, {key}.matches)")
            }
        });
    }
    gathered.runtime("law", "Lawful");
    let name = super::rust_source::law_type(&codec.plan.roles, struct_name, id)
        .expect("a list held to a law has its law's name");
    let lawful = lawful_class(struct_name, id);
    gathered.classes.push_str(&format!(
        "{name} = {}\n\
         \"\"\"The law the entries of ``{id}`` of :class:`{struct_name}` follow in the inputs\n\
         they say, an automaton for each, which the list holds them to (docs/adr/0065 §6 R8).\"\"\"\n\
         \n\n\
         class {lawful}(Lawful):\n\
         \x20   \"\"\"The ``{id}`` element of :class:`{struct_name}`, its entries held to their\n\
         \x20   law from the start the value gives (docs/adr/0065 §6 R8).\"\"\"\n\
         \n\
         \x20   ENTRIES = {list}\n\
         \x20   LAW = {name}\n\n\n",
        tuple_literal(&automata)
    ));
    lawful
}

/// The class of the kind `key` of entry of the chain `chain` of `codec` a gate
/// or a law asks for (docs/adr/0065 §6 R6, R8), into `gathered` once, named
/// as every printer names it: `matches`, whether an entry, any source of the
/// entry codec, is of the kind by the identifier the chain's `entry-id`
/// names. Answers the class.
fn key_class(gathered: &mut Gathered, codec: &Printed<'_, '_>, chain: &str, key: u64) -> String {
    let (plan, l, struct_name) = (codec.plan, codec.l, codec.struct_name);
    let name = super::rust_source::key_type(struct_name, chain, key);
    if !gathered.keys.insert(name.clone()) {
        return name;
    }
    let field = plan
        .model
        .fields
        .iter()
        .find(|f| f.id == chain)
        .expect("a kind is asked of a chain of the codec");
    let import = printed_import(codec.imports, held_alias(plan, field))
        .expect("`unlowered` prints a chain of a printed codec only");
    let (module, entry) = body_module(import);
    // The kind of a bare entry, which the value holds the place of, also makes
    // the entry (docs/adr/0065 §6 R6a).
    let bare = plan.groups().iter().any(|group| {
        group.chain() == Some(chain)
            && group.member_is_bare()
            && group.members().any(|(_, kind)| kind == key)
    });
    let named = if bare {
        named_entry(plan, l, import, chain, key)
    } else {
        String::new()
    };
    gathered.classes.push_str(&format!(
        "class {name}:\n\
         \x20   \"\"\"The kind of entry of ``{chain}`` of :class:`{struct_name}` a gate or a\n\
         \x20   law asks for: an entry whose identifier is 0x{key:X} (docs/adr/0065 §6 R6).\"\"\"\n\
         \n\
         \x20   @staticmethod\n\
         \x20   def matches(entry: {module}.{entry}Source) -> bool:\n\
         \x20       \"\"\"Whether ``entry`` is of the kind.\"\"\"\n\
         \x20       return {} == 0x{key:X}\n{named}\n\n",
        entry_identifier(plan, l, chain, "entry")
    ));
    name
}

/// The `named` of the kind `key` of a bare entry of the chain `chain` of
/// `plan`, whose entries are values of the codec `import` (docs/adr/0065 §6
/// R6a): the entry of the kind, its identifier where the chain's `entry-id`
/// reads it and, where the entry codec has a variant, the arm the identifier's
/// tag bits select, made by default through the class the entry codec's
/// module names for that tag (`ARM_CLASSES`), as the C++ and Rust keys'
/// `named()` make it.
fn named_entry(
    plan: &EncodePlan<'_>,
    l: &LangCtx,
    import: &ImportContext,
    chain: &str,
    key: u64,
) -> String {
    let (module, entry) = body_module(import);
    let (carrier, value) = match plan
        .entry_ids
        .get(chain)
        .expect("a chain whose entries a gate tells apart declares entry-id")
    {
        EntryId::Flag { carrier, bit, .. } => (carrier.as_str(), key << bit),
        EntryId::Whole { field, .. } => (field.as_str(), key),
    };
    let body = match &import.codec_variant {
        None => String::new(),
        Some(variant) => {
            let tag_field = variant
                .tag_field
                .as_deref()
                .expect("a bare entry's variant takes its tag from its own carrier");
            let carried = if tag_field == carrier { value } else { 0 };
            let tag = match &variant.tag_flag {
                None => carried,
                Some(flag) => {
                    let def = import
                        .codec_fields
                        .iter()
                        .find(|f| f.id == tag_field)
                        .and_then(|f| f.flags.iter().find(|d| &d.name == flag))
                        .expect("a bare entry's tag is a flag of its carrier");
                    let mask = flag_bits(0, def.width);
                    carried.checked_shr(def.bit).unwrap_or(0) & mask
                }
            };
            assert!(
                variant.arms.iter().any(|arm| arm.value == tag),
                "a bare entry's tag selects an arm"
            );
            format!(", {VARIANT}={module}.ARM_CLASSES[0x{tag:X}]()")
        }
    };
    format!(
        "\n\
         \x20   @staticmethod\n\
         \x20   def named() -> {module}.{entry}:\n\
         \x20       \"\"\"The entry of the kind: its identifier, and nothing else to say.\"\"\"\n\
         \x20       return {module}.{entry}({}=0x{value:X}{body})\n",
        l.codec_field_id(carrier)
    )
}

/// The start of the law of the list `list` of `plan` for the input `input` its
/// entries say, read off `held`, the list as a `Lawful` (docs/adr/0065 §6 R8):
/// the start itself where the law has one input, or its place among the
/// starts of several.
fn law_start(plan: &EncodePlan<'_>, list: &str, input: &str, held: &str) -> String {
    let laws = super::rust_source::list_laws(&plan.roles, list);
    if laws.len() == 1 {
        return format!("{held}.start");
    }
    let at = laws
        .iter()
        .position(|law| law.binder.input == input)
        .expect("the list holds the input by its law");
    format!("{held}.start[{at}]")
}

/// The expression the decode makes the list `id` of `plan` of, held to its
/// law, from the local it read it into (docs/adr/0065 §6 R8): the `Lawful` of
/// the start the frame gave, for each input the list hands its entries the
/// carrier's bit or the input the decode is handed, `None` for one a chain
/// supplies from the entry before, whose start is fixed; and the entries.
/// `None` where the list has no law.
fn decoded_lawful(
    plan: &EncodePlan<'_>,
    l: &LangCtx,
    struct_name: &str,
    id: &str,
) -> Option<String> {
    let laws = super::rust_source::list_laws(&plan.roles, id);
    if laws.is_empty() {
        return None;
    }
    let starts: Vec<String> = laws
        .iter()
        .map(|law| match &law.against {
            InputValue::Carrier { carrier, flag } => {
                let (_, _, bit) = flag_masks(plan, carrier, flag);
                format!(
                    "((({} >> {bit}) & 1) != 0)",
                    l.codec_field_decode_local(carrier)
                )
            }
            InputValue::Input { name } => format!("({} != 0)", input_name(name)),
            InputValue::PreviousEntry { .. } => "None".to_string(),
        })
        .collect();
    let start = match starts.as_slice() {
        [one] => one.clone(),
        all => format!("({})", all.join(", ")),
    };
    Some(format!(
        "{}({start}, {})",
        lawful_class(struct_name, id),
        l.codec_field_decode_local(id)
    ))
}

/// The branch of a `__setattr__` whose branches so far are `so_far` that makes
/// `made` of the value set as the attribute `name`.
fn hold_line(so_far: &str, name: &str, made: &str) -> String {
    let keyword = if so_far.is_empty() { "if" } else { "elif" };
    format!("        {keyword} name == \"{name}\":\n            value = {made}\n")
}

/// The attribute of an arm that holds the two lists `first` and `second` of
/// one count (docs/adr/0065 §6 R5) as one `Aligned`, named as every printer
/// names it (`aligned_name`).
fn aligned_member(l: &LangCtx, first: &str, second: &str) -> String {
    super::rust_source::aligned_name(&l.codec_field_id(first), &l.codec_field_id(second))
}

/// The default a class body declares a field of `ty` with, in a class whose
/// members are the author's names (the value of a positional codec, of a CBOR
/// map or of a content-line component, a group's arm, a line record): an
/// enum's first variant made by a lambda, which reaches it through the module
/// alias its import is bound to (`python_module_alias`) where it is called,
/// since a field declared before it and spelled as that alias would be read in
/// the module's place in the class body; any other type's literal
/// (`LangCtx::default_expr`), which names nothing. The template's default of
/// a positional codec's field is made here too (`render_codec`), so the class
/// body of every encoding names an enum's module nowhere.
pub(super) fn class_body_default(l: &LangCtx, ty: &SceType) -> String {
    let default = l.default_expr(ty);
    if matches!(ty, SceType::Enum(_)) {
        format!("field(default_factory=lambda: {default})")
    } else {
        default
    }
}

/// The `__setattr__` of a class whose branches are `hold`, which holds each
/// byte string, text and list to its bound wherever it is set, where a value
/// is made and after; empty where it has none.
fn setattr(hold: &str) -> String {
    if hold.is_empty() {
        return String::new();
    }
    format!(
        "    def __setattr__(self, name: str, value: object) -> None:\n\
         \x20       # Each integer, byte string and text is held to its bound\n\
         \x20       # wherever it is set, where the value is made and after\n\
         \x20       # (docs/adr/0081 §2), whatever it was handed.\n\
         {hold}\
         \x20       object.__setattr__(self, name, value)\n"
    )
}

/// The class of each arm of `group`, a group of the codec whose value's class
/// is `struct_name`, in the plan's order: one for each arm of a sum, named
/// after the group's type and the arm, and the group's type itself for a group
/// of one arm.
fn arm_classes(struct_name: &str, group: &GateGroup) -> Vec<String> {
    let base = super::rust_source::group_type(struct_name, group);
    if group.is_sum() {
        group
            .arms
            .iter()
            .map(|arm| format!("{base}{}", super::rust_source::group_arm_name(group, arm)))
            .collect()
    } else {
        vec![base]
    }
}

/// The classes of the gate group `group` (docs/adr/0065 §6 R4b, R4c), into
/// `gathered`, and the field the value holds it in with the type a source
/// presents it as. Each arm is a dataclass of the members present while the
/// gates hold the arm's values, each held as an element alone is but always
/// there; a group of several arms is the `Union` of their classes (`union`
/// then set), which a value holds one of, or `None` where the gates allow no
/// arm. The decode makes the arm the gates it read select, from the locals it
/// read each member into.
fn group_part(
    gathered: &mut Gathered,
    codec: &Printed<'_, '_>,
    group: &GateGroup,
    union: &mut bool,
) -> (GroupField, String) {
    let (plan, l, struct_name) = (codec.plan, codec.l, codec.struct_name);
    let name = super::rust_source::group_accessor(group);
    let base = super::rust_source::group_type(struct_name, group);
    let classes = arm_classes(struct_name, group);
    // How each member is held, once, though several arms may hold it.
    // The chain whose memberships are gates of the group is held by each arm
    // in a class of its own ([`chain_member`]), and is none of these.
    let mut helds: BTreeMap<&str, Held> = BTreeMap::new();
    for id in group.fields() {
        if group.chain() == Some(id) {
            continue;
        }
        let field = plan
            .model
            .fields
            .iter()
            .find(|f| f.id == id)
            .expect("a group's member is a field of the codec");
        let held = held_as(gathered, codec, field, &plan.value(field), false);
        helds.insert(id, held);
    }
    let mut made = Vec::new();
    for (arm, class) in group.arms.iter().zip(&classes) {
        let when: Vec<String> = group
            .gates
            .iter()
            .zip(&arm.values)
            .map(|(gate, value)| {
                if *value {
                    format!("``{gate}`` holds")
                } else {
                    format!("``{gate}`` does not hold")
                }
            })
            .collect();
        let mut members = String::new();
        let mut hold = String::new();
        let mut args = Vec::new();
        for id in &arm.fields {
            // Two lists of one count are one member of an arm that holds both
            // (docs/adr/0065 §6 R5), where the first is: an `Aligned` of the
            // two, each held in the class of its bound.
            if group.is_second_in(arm, id) {
                continue;
            }
            // A list held to the law its entries say their inputs by is the
            // `Lawful` of it in the pair, as it is alone (R8): set as the
            // `Lawful` of the start and the entries the pair is handed, and
            // decoded as the `Lawful` of the start the frame gave, which
            // refuses entries that break the law before the two are paired.
            if let Some(second) = group.second_of(arm, id) {
                let (one, two) = (&helds[id.as_str()], &helds[second]);
                let bound_of = |held: &Held| {
                    held.class
                        .clone()
                        .expect("two lists of one count are each held in the class of its bound")
                };
                let fresh_of = |held: &Held| {
                    held.fresh
                        .clone()
                        .expect("two lists of one count are each always there in the arm")
                };
                let (first_class, second_class) = (bound_of(one), bound_of(two));
                let ((first_made, first_shared), (second_made, second_shared)) =
                    (fresh_of(one), fresh_of(two));
                let pair = aligned_member(l, id, second);
                gathered.runtime("bounded", "Aligned");
                // A pair of lists of no entries holds nothing a caller can
                // change, so every value may share it; one of entries made by
                // default is made anew for every value.
                let paired = format!("Aligned({first_made}, {second_made})");
                let default = if first_shared && second_shared {
                    paired
                } else {
                    gathered.factory = true;
                    format!("field(default_factory=lambda: {paired})")
                };
                members.push_str(&format!(
                    "    {pair}: Aligned[{first_class}, {second_class}] = {default}\n"
                ));
                hold.push_str(&hold_line(
                    &hold,
                    &pair,
                    &format!(
                        "Aligned({}, {})",
                        one.remade("value.first"),
                        two.remade("value.second")
                    ),
                ));
                let decoded = |list: &str| {
                    decoded_lawful(plan, l, struct_name, list)
                        .unwrap_or_else(|| l.codec_field_decode_local(list))
                };
                args.push(format!(
                    "{pair}=Aligned({}, {})",
                    decoded(id),
                    decoded(second)
                ));
                continue;
            }
            if group.chain() == Some(id.as_str()) {
                let chained = chain_member(gathered, codec, group, arm, class, id);
                let member = l.codec_field_id(id);
                members.push_str(&format!(
                    "    {member}: {} = {}\n",
                    chained.ty, chained.default
                ));
                if let Some(line) = &chained.hold {
                    hold.push_str(&hold_line(&hold, &member, line));
                }
                args.push(format!("{member}={}", chained.decoded));
                continue;
            }
            let held = &helds[id.as_str()];
            let member = l.codec_field_id(id);
            members.push_str(&format!("    {member}: {} = {}\n", held.ty, held.default));
            if let Some(line) = &held.hold {
                hold.push_str(&hold_line(&hold, &member, line));
            }
            // A list held to a law is held to it from the start the frame
            // gave before the arm is made; any other member is the value the
            // decode read, an integer signed where its field is.
            let read = decoded_lawful(plan, l, struct_name, id)
                .unwrap_or_else(|| l.codec_field_decode_local(id));
            args.push(format!("{member}={read}"));
        }
        let hold = setattr(&hold);
        gathered.classes.push_str(&format!(
            "@dataclass\n\
             class {class}:\n\
             \x20   \"\"\"The ``{name}`` group of :class:`{struct_name}` where {}\n\
             \x20   (docs/adr/0065 §6 R4): the members present then.\"\"\"\n\
             \n\
             {members}{}{hold}\n\n",
            when.join(" and "),
            if hold.is_empty() { "" } else { "\n" },
        ));
        made.push((
            format!("{class}({})", args.join(", ")),
            decoded_arm_test(plan, l, group, &arm.values),
        ));
    }
    if group.is_sum() {
        *union = true;
        gathered.classes.push_str(&format!(
            "{base} = Union[{}]\n\
             \"\"\"The ``{name}`` group of :class:`{struct_name}`: the arm the value holds.\"\"\"\n\n\n",
            classes.join(", ")
        ));
    }
    // The arms the gates select, in turn; where the gates may select none,
    // the value holds no arm.
    let mut decoded = String::new();
    let last = made.len() - 1;
    for (i, (arm, test)) in made.into_iter().enumerate() {
        if i == last && group.absent.is_none() {
            decoded.push_str(&arm);
        } else {
            decoded.push_str(&format!("{arm} if {test} else "));
        }
    }
    let (ty, default) = match &group.absent {
        Some(_) => {
            decoded.push_str("None");
            (format!("Optional[{base}]"), "None".to_string())
        }
        // A value made by default holds the arm present while no gate holds,
        // where there is one, else the first, as in C++: an arm whose chain
        // must hold an entry of a kind has no chain made by default.
        None => {
            gathered.factory = true;
            let start = group
                .arms
                .iter()
                .position(|arm| arm.values.iter().all(|v| !*v))
                .unwrap_or(0);
            (base, format!("field(default_factory={})", classes[start]))
        }
    };
    (
        GroupField {
            name,
            ty: ty.clone(),
            default,
            decoded,
        },
        ty,
    )
}

/// The chain an arm of a group of its memberships holds, as the arm's class
/// declares it.
struct ChainMember {
    /// The type the arm declares it as.
    ty: String,
    /// The default it takes.
    default: String,
    /// What `__setattr__` makes of `value`.
    hold: Option<String>,
    /// The expression the decode makes it of, over the local it read the
    /// chain into.
    decoded: String,
}

/// The chain `id` of `codec` as the arm `arm` of `group`, a group of its
/// memberships whose class is `arm_class`, holds it (docs/adr/0065 §6 R6), its
/// class into `gathered`: a `{Arm}Chain`, the chain whole with an entry of each
/// kind the arm sets and of none it clears, `Optional` where a gate of the
/// chain's own may leave it out and the arm holds no kind (R6b); and where the
/// one gate on a bare entry holds, a `{Arm}Placed`, the others and the named
/// entry's place (R6a). Each kind is the class `{Codec}{Chain}{Kind}Key`.
fn chain_member(
    gathered: &mut Gathered,
    codec: &Printed<'_, '_>,
    group: &GateGroup,
    arm: &GroupArm,
    arm_class: &str,
    id: &str,
) -> ChainMember {
    let (plan, l) = (codec.plan, codec.l);
    let field = plan
        .model
        .fields
        .iter()
        .find(|f| f.id == id)
        .expect("a group's chain is a field of the codec");
    let Value::List {
        codec: entries,
        bound,
        ..
    } = plan.value(field)
    else {
        unreachable!("the chain whose memberships are gates is a list")
    };
    let import = printed_import(codec.imports, entries)
        .expect("`unlowered` prints a chain of a printed codec only");
    let (module, entry) = body_module(import);
    gathered
        .modules
        .insert(format!("from . import {} as {module}", import.namespace));
    let (holds, lacks) = group.kinds_in(arm);
    let mut keys = |kinds: &[u64]| -> Vec<String> {
        kinds
            .iter()
            .map(|kind| key_class(gathered, codec, id, *kind))
            .collect()
    };
    let (held_keys, lacked_keys) = (keys(&holds), keys(&lacks));
    let most = bound
        .most
        .map_or_else(|| "None".to_string(), |most| most.to_string());
    let local = l.codec_field_decode_local(id);
    gathered.factory = true;
    // Where the one gate on a bare entry holds, the others and the named
    // entry's place.
    if group.member_is_bare() && !held_keys.is_empty() {
        let class = format!("{arm_class}Placed");
        gathered.runtime("membership", "Placed");
        gathered.classes.push_str(&format!(
            "class {class}(Placed):\n\
             \x20   \"\"\"The ``{id}`` chain :class:`{arm_class}` holds: the entries other than\n\
             \x20   the one of the kind {key}, which is its identifier alone, and its place\n\
             \x20   among them (docs/adr/0065 §6 R6a).\"\"\"\n\
             \n\
             \x20   LEAST = {least}\n\
             \x20   MOST = {most}\n\
             \x20   KEY = {key}\n\n\n",
            key = held_keys[0],
            least = bound.least
        ));
        return ChainMember {
            ty: class.clone(),
            default: format!("field(default_factory={class})"),
            hold: Some(format!("{class}(value.rest, value.place)")),
            decoded: format!("{class}.place_first({local})"),
        };
    }
    let class = format!("{arm_class}Chain");
    gathered.runtime("membership", "Chain");
    gathered.classes.push_str(&format!(
        "class {class}(Chain):\n\
         \x20   \"\"\"The ``{id}`` chain :class:`{arm_class}` holds: an entry of each kind of\n\
         \x20   ``HOLDS`` and of none of ``LACKS`` (docs/adr/0065 §6 R6b).\"\"\"\n\
         \n\
         \x20   LEAST = {least}\n\
         \x20   MOST = {most}\n\
         \x20   HOLDS = {}\n\
         \x20   LACKS = {}\n\n\n",
        tuple_literal(&held_keys),
        tuple_literal(&lacked_keys),
        least = bound.least
    ));
    if super::rust_source::chain_optional_in(group, field, arm) {
        return ChainMember {
            ty: format!("Optional[{class}]"),
            default: "None".to_string(),
            hold: Some(format!("None if value is None else {class}(value)")),
            decoded: format!("None if {local} is None else {class}({local})"),
        };
    }
    // A chain that must hold an entry of a kind has no value made by
    // default: its factory refuses, so such an arm is made with its chain.
    // One that holds no kind starts with its fewest entries, each its codec's
    // value made by default.
    let default = if held_keys.is_empty() && bound.least > 0 {
        format!(
            "field(default_factory=lambda: {class}({module}.{entry}() for _ in range({})))",
            bound.least
        )
    } else {
        format!("field(default_factory={class})")
    };
    ChainMember {
        ty: class.clone(),
        default,
        hold: Some(format!("{class}(value)")),
        decoded: format!("{class}({local})"),
    }
}

/// Whether the gates of `group`, as the decode read them, hold `values`: each
/// flag tested on the local its carrier was read into, each input as the
/// decode is handed it.
fn decoded_arm_test(
    plan: &EncodePlan<'_>,
    l: &LangCtx,
    group: &GateGroup,
    values: &[bool],
) -> String {
    group
        .gates
        .iter()
        .zip(values)
        .map(|(gate, value)| {
            let holds = match gate {
                GateVar::Flag { carrier, flag } => {
                    let bit = plan
                        .model
                        .fields
                        .iter()
                        .find(|f| &f.id == carrier)
                        .and_then(|f| f.flags.iter().find(|d| &d.name == flag))
                        .map(|d| d.bit)
                        .expect("the parser found the flag a gate reads");
                    format!(
                        "(({} >> {bit}) & 1) != 0",
                        l.codec_field_decode_local(carrier)
                    )
                }
                GateVar::Input(name) => format!("{} != 0", input_name(name)),
                // Whether the chain the decode read has an entry of the kind.
                GateVar::Member { chain, key, .. } => {
                    chain_has(plan, l, chain, *key, &l.codec_field_decode_local(chain))
                }
            };
            if *value {
                format!("({holds})")
            } else {
                format!("not ({holds})")
            }
        })
        .collect::<Vec<_>>()
        .join(" and ")
}

/// Whether the chain `chain` of `plan`, read as `entries`, `None` where the
/// value or the frame holds none, has an entry of the kind `id`, each entry's
/// kind read as the chain's `entry-id` says (docs/adr/0065 §6 R6).
fn chain_has(plan: &EncodePlan<'_>, l: &LangCtx, chain: &str, id: u64, entries: &str) -> String {
    let kind = entry_identifier(plan, l, chain, "_x");
    format!("({entries} is not None and any({kind} == 0x{id:X} for _x in {entries}))")
}

/// Whether the gate at `gate` among those of `group` holds where the value
/// holds `held`, the group as it holds it: it holds one of the arms that set
/// the gate, or no arm where the gates the value then has set it.
fn gate_holds(struct_name: &str, group: &GateGroup, gate: usize, held: &str) -> String {
    let set: Vec<String> = arm_classes(struct_name, group)
        .into_iter()
        .zip(&group.arms)
        .filter(|(_, arm)| arm.values[gate])
        .map(|(class, _)| class)
        .collect();
    let some = match set.as_slice() {
        [] => None,
        [one] => Some(format!("isinstance({held}, {one})")),
        many => Some(format!("isinstance({held}, ({}))", many.join(", "))),
    };
    let none = group.absent.as_ref().is_some_and(|absent| absent[gate]);
    match (some, none) {
        (None, false) => "False".to_string(),
        (None, true) => format!("{held} is None"),
        (Some(some), false) => some,
        (Some(some), true) => format!("({held} is None or {some})"),
    }
}

/// A Python expression that is `each` of the member `id` of `group`, read off
/// `held`, the group as the value holds it, where the arm it holds holds the
/// member, and `otherwise` where it holds another arm or none. Each arm reads
/// the member as its attribute, or as one of the two lists of one count it
/// holds as one `Aligned` (docs/adr/0065 §6 R5), and the arms that read it
/// alike are tested together. `otherwise` is `None` only for a member every
/// arm holds of a group the value always holds an arm of
/// ([`EVERY_ARM_HOLDS_IT`]), which the last arm tested then holds untested.
fn off_arm(
    l: &LangCtx,
    struct_name: &str,
    group: &GateGroup,
    id: &str,
    held: &str,
    each: &dyn Fn(&str) -> String,
    otherwise: Option<&str>,
) -> String {
    let classes = arm_classes(struct_name, group);
    let mut reads: Vec<(String, Vec<&str>)> = Vec::new();
    for (class, arm) in classes.iter().zip(&group.arms) {
        if !arm.fields.iter().any(|f| f == id) {
            continue;
        }
        let read = if let Some(second) = group.second_of(arm, id) {
            format!("{held}.{}.first", aligned_member(l, id, second))
        } else if group.is_second_in(arm, id) {
            let (first, _) = group
                .aligned
                .as_ref()
                .expect("the second of two lists of one count is aligned");
            format!("{held}.{}.second", aligned_member(l, first, id))
        } else {
            format!("{held}.{}", l.codec_field_id(id))
        };
        match reads.iter_mut().find(|(r, _)| *r == read) {
            Some((_, arms)) => arms.push(class.as_str()),
            None => reads.push((read, vec![class.as_str()])),
        }
    }
    let held_by: usize = reads.iter().map(|(_, arms)| arms.len()).sum();
    let always = held_by == group.arms.len() && group.absent.is_none();
    if otherwise.is_none() {
        assert!(always, "`{id}`: {}", EVERY_ARM_HOLDS_IT);
    }
    match (reads.as_slice(), otherwise) {
        ([(read, _)], _) if always => each(read),
        ([(read, arms)], Some(otherwise)) if arms.len() == group.arms.len() => {
            format!("{otherwise} if {held} is None else {}", each(read))
        }
        _ => {
            let mut chain = String::new();
            for (i, (read, arms)) in reads.iter().enumerate() {
                if otherwise.is_none() && i + 1 == reads.len() {
                    chain.push_str(&each(read));
                    continue;
                }
                let tested = match arms.as_slice() {
                    [one] => one.to_string(),
                    many => format!("({})", many.join(", ")),
                };
                chain.push_str(&format!(
                    "{} if isinstance({held}, {tested}) else ",
                    each(read)
                ));
            }
            if let Some(otherwise) = otherwise {
                chain.push_str(otherwise);
            }
            chain
        }
    }
}

/// Why a member read off the arm the value holds with nothing to answer where
/// it holds none is in every arm: such a read is of a list no gate decides,
/// which the roles put into every arm of the group it shares its count with
/// (docs/adr/0065 §6 R5), a group of one flag whose two values are each an arm.
const EVERY_ARM_HOLDS_IT: &str = "a member read with no answer for another arm is a list no \
     gate decides, held by every arm of a group the value always holds one of \
     (codec_roles::gate_groups)";

/// The classes of the variant of `plan`, into `gathered`, and how the value
/// holds it, where the codec has one: the arm a value holds is a value of the
/// arm's codec's class, imported whole as a body's is, or a `{Codec}Default`
/// of the tag the default arm keeps, held to the tags no arm names
/// (`{Codec}UnknownTag`, docs/adr/0065 §6 R3), and its body; the variant is the
/// `Union` of the arms' classes, `{Codec}Variant`.
fn variant_part(
    gathered: &mut Gathered,
    plan: &EncodePlan<'_>,
    imports: &[ImportContext],
    struct_name: &str,
) -> Option<VariantField> {
    let variant = plan.model.variant.as_ref()?;
    let arms = variant_arms(plan, imports, struct_name);
    let mut default_arm = None;
    for arm in &arms {
        let import = printed_import(imports, &arm.held)
            .expect("`unlowered` prints a variant whose every arm is printed");
        gathered.modules.insert(format!(
            "from . import {} as {}",
            import.namespace, arm.module
        ));
        if arm.tag.is_some() {
            continue;
        }
        let unknown = crate::forge::codec_totality::unknown_tag(plan.model)
            .expect("a variant with a default arm holds its tag as an unknown tag");
        let tag_class = format!("{struct_name}UnknownTag");
        let mut known = unknown.known.clone();
        known.sort_unstable();
        known.dedup();
        let known = if known.is_empty() {
            "frozenset()".to_string()
        } else {
            format!(
                "frozenset({{{}}})",
                known
                    .iter()
                    .map(u64::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        };
        // docs/adr/0100 §1.1: a tag that leaves flags out admits no tag that
        // sets one of their bits, the partition's own.
        let except = plan
            .tag
            .as_ref()
            .filter(|tag| tag.is_masked())
            .map(|tag| tag.excepted_bits());
        let (except_doc, except_line) = match except {
            Some(bits) => (
                format!(
                    " It sets\n\
                     \x20   no bit of 0x{bits:X}, which the tag leaves out of its field (docs/adr/0100 §1.1)."
                ),
                format!("\x20   EXCEPT = 0x{bits:X}\n"),
            ),
            None => (String::new(), String::new()),
        };
        let body = format!("{}.{}", arm.module, import.type_name);
        let class = default_arm_class(struct_name);
        gathered.runtime("bounded", "UnknownTag");
        gathered.classes.push_str(&format!(
            "class {tag_class}(UnknownTag):\n\
             \x20   \"\"\"The tag the default arm of :class:`{struct_name}`'s variant keeps: at\n\
             \x20   most {most}, and none an arm names (docs/adr/0065 §6 R3).{except_doc}\"\"\"\n\
             \n\
             \x20   MOST = {most}\n\
             \x20   KNOWN = {known}\n\
             {except_line}\n\n",
            most = unknown.max(),
        ));
        // docs/adr/0100 §1.2: where the body is handed bits of the tag, the
        // default arm is the pair of its tag and its body, made by one
        // constructor that refuses a body whose arm those bits do not name
        // (the runtime's `DefaultPair`, the refinement of docs/adr/0081 §2).
        if let Some(dispatch) = super::rust_source::held_default(plan) {
            gathered.runtime("bounded", "DefaultPair");
            gathered.classes.push_str(&format!(
                "class {class}(DefaultPair):\n\
                 \x20   \"\"\"The default arm of :class:`{struct_name}`'s variant: a tag no arm names\n\
                 \x20   and the body it holds, whose arm is chosen by the bits of\n\
                 \x20   ``{carrier}.{flag}`` inside the tag (docs/adr/0100 §1.2). Made only by its\n\
                 \x20   constructor, which raises :class:`ValueError` where the arm the body\n\
                 \x20   holds is not the one those bits name, so no value holds a tag and a\n\
                 \x20   body that disagree.\"\"\"\n\
                 \n\
                 \x20   TAG = {tag_class}\n\
                 \x20   BIT = {bit}\n\
                 \x20   MASK = 0x{mask:X}\n\
                 \n\
                 \x20   @staticmethod\n\
                 \x20   def arm_of(body: {body}) -> int:\n\
                 \x20       \"\"\"The tag of the arm ``body`` holds, as its codec's module answers it.\"\"\"\n\
                 \x20       return {module}.tag(body)\n\n\n",
                carrier = dispatch.carrier.id,
                flag = dispatch.flag.name,
                bit = dispatch.flag.bit,
                mask = flag_bits(0, dispatch.flag.width),
                module = arm.module,
            ));
            default_arm = Some(class);
            continue;
        }
        let least = (0..=unknown.max())
            .find(|tag| unknown.admits(*tag) && (*tag & except.unwrap_or(0)) == 0)
            .expect(
                "a default arm is reached by a tag no arm names (codec/variant-arm-unreachable)",
            );
        // The body's factory names the arm's module where it is called, as the
        // value's own does below.
        gathered.factory = true;
        gathered.classes.push_str(&format!(
            "@dataclass\n\
             class {class}:\n\
             \x20   \"\"\"The default arm of :class:`{struct_name}`'s variant: the tag no arm\n\
             \x20   names, which it keeps, and its body.\"\"\"\n\
             \n\
             \x20   tag: {tag_class} = {tag_class}({least})\n\
             \x20   body: {body} = field(default_factory=lambda: {body}())\n\
             \n\
             \x20   def __setattr__(self, name: str, value: object) -> None:\n\
             \x20       # The tag is held to the tags no arm names wherever it is set,\n\
             \x20       # where the arm is made and after (docs/adr/0065 §6 R3).\n\
             \x20       if name == \"tag\":\n\
             \x20           value = {tag_class}(value)\n\
             \x20       object.__setattr__(self, name, value)\n\n\n",
        ));
        default_arm = Some(class);
    }
    let classes: Vec<&str> = arms.iter().map(|arm| arm.class.as_str()).collect();
    gathered.classes.push_str(&format!(
        "{struct_name}Variant = Union[{}]\n\
         \"\"\"The arm a value of :class:`{struct_name}` holds: a value of the arm's codec,\n\
         or the default arm.\"\"\"\n\n\n",
        classes.join(", ")
    ));
    // The class of each named arm by its tag, which a parent that makes an
    // entry of a kind makes the arm its tag selects of (docs/adr/0065 §6
    // R6a).
    let named: Vec<String> = arms
        .iter()
        .filter_map(|arm| arm.tag.map(|tag| format!("0x{tag:X}: {}", arm.class)))
        .collect();
    gathered.classes.push_str(&format!(
        "ARM_CLASSES = {{{}}}\n\
         \"\"\"The class of the arm of :class:`{struct_name}`'s variant each tag names.\"\"\"\n\n\n",
        named.join(", ")
    ));
    // The arm a value starts in: the one the document marks, or the first.
    let start = variant
        .arms
        .iter()
        .position(|arm| arm.is_default)
        .unwrap_or(0);
    // The factory names the arm's class where it is called, in the module's
    // scope: a class body binds each field as it goes, so a field declared
    // before the variant and spelled as an arm's module alias
    // (`python_module_alias`) would be read in the module's place, and only
    // `PYTHON_CLASS_BODY_NAMES` may be evaluated there.
    gathered.factory = true;
    Some(VariantField {
        default: format!("field(default_factory=lambda: {}())", classes[start]),
        default_arm,
    })
}

/// The module's `tag`, over any source of the codec of `plan`, where its
/// variant takes its tag from its caller: the tag of the arm the source holds,
/// the one the arm names or the one the default arm keeps. It is what a parent
/// that holds the codec writes where the arm says the bits of its carrier, and
/// the tag a caller hands the decode. A variant with a tag of its own writes
/// it itself, and has none, as in every printer. It follows the text before
/// it, two blank lines apart; empty where the codec has no such variant.
fn tag_function(plan: &EncodePlan<'_>, imports: &[ImportContext], struct_name: &str) -> String {
    if !plan
        .model
        .variant
        .as_ref()
        .is_some_and(|variant| variant.tag_field.is_none())
    {
        return String::new();
    }
    let arms = variant_arms(plan, imports, struct_name);
    let mut cases = String::new();
    for arm in &arms {
        cases.push_str(&format!(
            "    if isinstance(_v, {}):\n        return {}\n",
            arm.class,
            arm.tag("_v")
        ));
    }
    format!(
        "\n\n\ndef tag(src: {struct_name}Source) -> int:\n\
         \x20   \"\"\"The tag of the arm a source of :class:`{struct_name}` holds: the one the\n\
         \x20   arm names, or the one the default arm keeps. It is what a parent writes\n\
         \x20   where the arm says its bits, and the tag a caller hands the decode.\n\
         \x20   Raises :class:`TypeError` for a source whose ``{VARIANT}`` is no arm.\"\"\"\n\
         \x20   _v = src.{VARIANT}\n\
         {cases}\
         \x20   raise TypeError(f\"{{type(_v).__name__}} is no arm of {struct_name}'s variant\")"
    )
}

/// `value`, the bytes or text `field` holds, as the bytes it is written as.
fn wire_bytes(field: &CodecField, value: &str) -> String {
    if field.sce_type == SceType::String {
        format!("{value}.encode(\"utf-8\")")
    } else {
        value.to_string()
    }
}

/// Each line of `body` one level deeper.
fn indented(body: &str) -> String {
    body.lines().map(|line| format!("    {line}\n")).collect()
}

/// The encode of `struct_name` over any source of it, a function of the
/// module, which is the codec's namespace as a C++ codec's namespace is: each
/// derived number made from what it measures and each derived flag folded into
/// its carrier, then the writes in wire order, each element read off the
/// source. A function of the module and not a method of the value's class, so
/// no field of the value, a class attribute, can take its name.
///
/// A body whose encoded length the codec carries is encoded once, into a
/// buffer whose length is the number, and the buffer is what is written where
/// the body is; any other body is encoded straight into the sink.
fn encode_source(
    plan: &EncodePlan<'_>,
    l: &LangCtx,
    imports: &[ImportContext],
    struct_name: &str,
) -> String {
    let numbers = derived_numbers(plan);
    let (stated, derived): (Vec<&String>, Vec<&String>) = numbers
        .iter()
        .partition(|id| element_of(plan, id).is_some() || plan.roles.group_of(id).is_some());
    let named = |ids: &[&String]| {
        ids.iter()
            .map(|id| format!("``{id}``"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut derives = String::new();
    if !derived.is_empty() {
        derives.push_str(&format!(
            " It derives {} from what each measures, and never reads it off\n    the source.",
            named(&derived)
        ));
    }
    if !stated.is_empty() {
        derives.push_str(&format!(
            " It derives {} where what it measures is there, and reads\n    what the source \
             states where none is.",
            named(&stated)
        ));
    }
    // What the encode refuses, each refusal the runtime's exception class:
    // nothing, or what the plan's totality names, before the first byte, but
    // for a number the bits of its field do not hold, which the class of its
    // element refuses where the value is made (`held_by_its_class`).
    let mut raised: Vec<String> = plan
        .totality
        .refusals()
        .iter()
        .filter(|r| !held_by_its_class(plan, r))
        .map(|r| match r.kind.error_variant() {
            Some(variant) => format!(":class:`{variant}`"),
            None => "what a codec it holds raises".to_string(),
        })
        .collect();
    raised.sort();
    raised.dedup();
    let refuses = if raised.is_empty() {
        " It refuses no value;".to_string()
    } else {
        format!(
            " It raises\n    {} for a value no frame carries, before\n    it writes a byte to ``w``;",
            raised.join(", ")
        )
    };
    // The flag inputs the encode is handed, those the value does not say,
    // after the sink, as the decode is handed them after the cursor.
    let mut given: String = plan
        .given
        .iter()
        .map(|input| format!(", {}: int", input_name(&input.name)))
        .collect();
    // The flags a chain that holds the codec sets in place of the ones the
    // value presents (the flag its entries end on), each a keyword the
    // chain's walk hands and every other caller leaves out.
    let mut overrides = String::new();
    if !plan.overridable.is_empty() {
        given.push_str(", *");
        for (carrier, def) in &plan.overridable {
            given.push_str(&format!(
                ", {}: Optional[int] = None",
                override_name(l, &carrier.id, &def.name)
            ));
        }
        overrides.push_str(
            " A chain that holds it\n    sets the flag its entries end on by its keyword, in \
             place of the value's.",
        );
    }
    let mut out = format!(
        "def encode_source(src: {struct_name}Source, w: SceSink{given}) -> None:\n\
         \x20   \"\"\"Write any source of :class:`{struct_name}` into ``w``, each element read\n\
         \x20   off ``src`` and written where the codec's encode plan lays it out\n\
         \x20   (docs/adr/0081).{derives}{overrides}{refuses} a bounded sink raises\n\
         \x20   :class:`BufferOverflow` where it has no room left.\"\"\"\n"
    );
    let source = |id: &str| element_read(plan, l, id);
    // Each group read once, as `_g_<group>`, and each of its members bound to
    // `_e_<member>` off the arm the value holds where that arm holds it, and
    // `None` where it does not, so each statement that reads a member reads
    // it as it reads an element a gate decides.
    for group in plan.groups() {
        let name = super::rust_source::group_accessor(group);
        let held = format!("_g_{name}");
        out.push_str(&format!("    {held} = src.{name}\n"));
        for id in group.fields() {
            out.push_str(&indented(&member_binding(plan, l, struct_name, group, id)));
        }
    }
    // The arm of the variant the value holds, read once and held to being one
    // of the arms, so each statement after it that tests which arm it is
    // takes the last arm it tests for as the one held where it is none of
    // the others.
    let arms = variant_arms(plan, imports, struct_name);
    if !arms.is_empty() {
        let classes: Vec<&str> = arms.iter().map(|arm| arm.class.as_str()).collect();
        out.push_str(&format!(
            "    {ARM} = src.{VARIANT}\n\
             \x20   if not isinstance({ARM}, ({},)):\n\
             \x20       raise TypeError(f\"{{type({ARM}).__name__}} is no arm of {struct_name}'s variant\")\n",
            classes.join(", ")
        ));
    }
    // Each input the value says that a gate or a check of the codec reads,
    // read off the source under the name the gate reads it by, as a parent
    // reads it through `input_<name>`; one no gate reads is left to the parent
    // that asks for it.
    for said in plan.said.iter().filter(|said| said.read) {
        let name = &said.input.name;
        let value = match &plan.roles.inputs[name] {
            // The start of the list, read off the local it is bound to: the
            // source's element, or for a member of a group the local bound off
            // the arm the value holds (docs/adr/0065 §6 R4b). A list a gate
            // leaves out says nothing of the input, and its gate reads it
            // clear, as every printer reads it (R8).
            InputSource::List {
                list,
                input,
                partly,
                ..
            } => {
                let held = element_read(plan, l, list);
                let start = format!("int({})", law_start(plan, list, input, &held));
                if *partly {
                    format!("(0 if {held} is None else {start})")
                } else {
                    start
                }
            }
            _ if plan.roles.says_input_partly(name) => {
                unreachable!("`{name}`: {}", FORWARD_READ_BY_NO_GATE)
            }
            _ => said_input(plan, l, imports, struct_name, name),
        };
        out.push_str(&format!("    {} = {value}\n", input_name(name)));
    }
    // The `encode_source` of the module that writes the body `field`, or each
    // entry of the list `field`.
    let body_writer = |field: &CodecField| -> String {
        let import = printed_import(imports, held_alias(plan, field))
            .expect("`unlowered` prints a codec it holds printed");
        format!("{}.encode_source", body_module(import).0)
    };
    // The bodies encoded into a buffer first, by field id: those whose length
    // a number measures.
    let mut buffered: BTreeSet<String> = BTreeSet::new();
    // Each flag the encode derives, by its carrier: the statements that fold
    // it into the carrier's local, `_c_<carrier>`, in place of the bits the
    // value presents.
    let mut folds: BTreeMap<String, Vec<String>> = BTreeMap::new();
    // The numbers that measure a body's frame, made once the carriers its
    // bodies may be handed are as the encode writes them.
    let mut encoded: Vec<(&ElementId, &Number<'_>)> = Vec::new();
    // The tag of a variant on a whole field that leaves flags out
    // (docs/adr/0100 §1.1), whose covered flags the tag fills, and whether it
    // is folded into its carrier yet.
    let covered_tag = plan.tag.as_ref().filter(|tag| tag.is_masked());
    let mut tag_folded = false;
    for derived in &plan.derivations {
        match (&derived.element, &derived.by) {
            (element, Derive::Number(number))
                if number
                    .measures
                    .iter()
                    .any(|m| matches!(m.of, Measured::Encoded { .. })) =>
            {
                encoded.push((element, number));
            }
            (element, Derive::Number(number)) => {
                let measured: Vec<MeasureText> = number
                    .measures
                    .iter()
                    .map(|measure| plain_measure(plan, l, imports, &arms, measure))
                    .collect();
                if let Some((carrier, statement)) =
                    derive_number(plan, l, element, &number.into, &measured, &mut out)
                {
                    folds.entry(carrier).or_default().push(statement);
                }
            }
            (ElementId::Flag { field, flag }, Derive::Presence(presence)) => {
                if presence.of.len() > 1 && !presence.together {
                    unreachable!("`{}`: {}", derived.element, PRESENCE_TOGETHER);
                }
                let (gated, when_clear) =
                    presence.of.first().expect("a presence flag gates a field");
                let def = plan
                    .model
                    .fields
                    .iter()
                    .find(|f| f.id == *field)
                    .and_then(|carrier| carrier.flags.iter().find(|d| d.name == *flag))
                    .expect("the parser found the flag a gate reads");
                let mask = flag_bits(def.bit, def.width);
                let test = if *when_clear {
                    "is None"
                } else {
                    "is not None"
                };
                let c = format!("_c_{}", l.codec_field_id(field));
                folds.entry(field.clone()).or_default().push(format!(
                    "{c} = ({c} & ~0x{mask:X}) | (0x{mask:X} if {} {test} else 0)\n",
                    source(&gated.id)
                ));
            }
            // A flag of a disjunction that decides a group (docs/adr/0065 §6
            // R4c): set where the value holds an arm that sets it, or no arm
            // where the gates then set it.
            (ElementId::Flag { field, flag }, Derive::ArmFlag { group, gate }) => {
                let group = &plan.groups()[*group];
                let def = plan
                    .model
                    .fields
                    .iter()
                    .find(|f| f.id == *field)
                    .and_then(|carrier| carrier.flags.iter().find(|d| d.name == *flag))
                    .expect("the parser found the flag a gate reads");
                let mask = flag_bits(def.bit, def.width);
                let held = format!("_g_{}", super::rust_source::group_accessor(group));
                let c = format!("_c_{}", l.codec_field_id(field));
                folds.entry(field.clone()).or_default().push(format!(
                    "{c} = ({c} & ~0x{mask:X}) | (0x{mask:X} if {} else 0)\n",
                    gate_holds(struct_name, group, *gate, &held)
                ));
            }
            // A flag a tag that leaves flags out covers (docs/adr/0100 §1.1) is
            // a piece of the tag, which sets no bit outside those it covers: the
            // carrier takes the tag of the arm the value holds into those bits
            // once, for every covered flag, and the bits it leaves out stay the
            // value's or their role's.
            (ElementId::Flag { field, .. }, Derive::VariantTag)
                if covered_tag.is_some_and(|tag| tag.field == *field) =>
            {
                if !tag_folded {
                    tag_folded = true;
                    let every: Vec<&ArmRead> = arms.iter().collect();
                    let tag_of = |arm: &ArmRead| arm.tag(ARM);
                    out.push_str(&format!(
                        "    _t_body = {}\n",
                        arm_chain(&every, ARM, None, &tag_of)
                    ));
                    let mask = covered_tag.map_or(0, |tag| tag.mask);
                    let c = format!("_c_{}", l.codec_field_id(field));
                    folds
                        .entry(field.clone())
                        .or_default()
                        .push(format!("{c} = ({c} & ~0x{mask:X}) | _t_body\n"));
                }
            }
            // The tag of the arm the value holds: the one the arm names, or
            // the one the default arm keeps, into the field that holds it or
            // masked to the bits of its flag.
            (element, Derive::VariantTag) => {
                let every: Vec<&ArmRead> = arms.iter().collect();
                let tag_of = |arm: &ArmRead| arm.tag(ARM);
                out.push_str(&format!(
                    "    _t_body = {}\n",
                    arm_chain(&every, ARM, None, &tag_of)
                ));
                match element {
                    ElementId::Field(id) => {
                        out.push_str(&format!("    _d_{} = _t_body\n", l.codec_field_id(id)));
                    }
                    ElementId::Flag { field, flag } => {
                        let (mask, width_mask, bit) = flag_masks(plan, field, flag);
                        let c = format!("_c_{}", l.codec_field_id(field));
                        folds.entry(field.clone()).or_default().push(format!(
                            "{c} = ({c} & ~0x{mask:X}) | ((_t_body & 0x{width_mask:X}) << {bit})\n"
                        ));
                    }
                    ElementId::Variant => unreachable!(
                        "a variant whose caller hands its tag derives none: the caller writes it"
                    ),
                }
            }
            // The bits of a carrier the arm of each embedded body's variant
            // fills: the tag of the arm the body holds, read through its
            // codec's own `tag`, which a variant whose caller hands its tag
            // has, masked to the bits, or whole where a tag past them is
            // refused below (docs/adr/0100 §1.2); nothing where a gate leaves
            // the body out. Where every body is one a gate may leave out and none is
            // there, nothing says the flag, and the carrier keeps the bits the
            // value presents (docs/adr/0065 §6 R4a), as a decode that read the
            // frame left them.
            (ElementId::Flag { field, flag }, Derive::ParentTag(tag)) => {
                let local = format!("_p_{}", derived_local(l, &derived.element));
                out.push_str(&format!("    {local} = 0\n"));
                let mut said: Option<Vec<String>> = Some(Vec::new());
                for term in &tag.terms {
                    let import = printed_import(imports, &term.codec)
                        .expect("`unlowered` prints a body of a printed codec only");
                    let body = element_read(plan, l, &term.body.id);
                    let fill = format!(
                        "{local} |= {}.tag({body}){}\n",
                        body_module(import).0,
                        taken(term.held_mask())
                    );
                    if term.body.present_if.is_some()
                        || plan.roles.group_of(&term.body.id).is_some()
                    {
                        let there = format!("{body} is not None");
                        out.push_str(&indented(&format!("if {there}:\n{}", indented(&fill))));
                        if let Some(said) = said.as_mut() {
                            said.push(there);
                        }
                    } else {
                        out.push_str(&indented(&fill));
                        said = None;
                    }
                }
                // A dispatch at an arm or at the default arm whose flag lies
                // outside the variant's tag (docs/adr/0100 §1.2) fills the bits
                // as an embed's body does, from the arm its body holds, where
                // the value holds that arm, and nothing where it holds another:
                // read through the body's codec's own `tag`, as an embed's is.
                for (arm, dispatch) in arm_dispatches_into(plan, &arms, field, flag) {
                    let import = printed_import(imports, &dispatch.codec)
                        .expect("`unlowered` prints a variant whose every arm is printed");
                    let there = format!("isinstance({ARM}, {})", arm.class);
                    let fill = format!(
                        "{local} |= {}.tag({}){}\n",
                        body_module(import).0,
                        arm.body(ARM),
                        taken(dispatch.held_mask())
                    );
                    out.push_str(&indented(&format!("if {there}:\n{}", indented(&fill))));
                    if let Some(said) = said.as_mut() {
                        said.push(there);
                    }
                }
                let (mask, width_mask, bit) = flag_masks(plan, field, flag);
                let c = format!("_c_{}", l.codec_field_id(field));
                let named = derived.element.to_string();
                let past = if plan.totality.refuses(RefusalKind::LengthOutOfRange, &named) {
                    format!(
                        "if {local} > 0x{width_mask:X}:\n    {}\n",
                        raise(plan, RefusalKind::LengthOutOfRange, &named)
                    )
                } else {
                    String::new()
                };
                let fold = format!(
                    "{past}{c} = ({c} & ~0x{mask:X}) | (({local} & 0x{width_mask:X}) << {bit})\n"
                );
                folds.entry(field.clone()).or_default().push(match said {
                    None => fold,
                    Some(there) => format!("if {}:\n{}", there.join(" or "), indented(&fold)),
                });
            }
            // Set by the walk of the chain that holds the entry, not here.
            (ElementId::Flag { .. }, Derive::ChainContinuation) => {}
            // docs/adr/0100 §3: the one value the document fixes, whatever the
            // source presents. A field fixed whole is the number its frame
            // holds, an enum's as its carrier ([`fixed_field_as_read`]), which
            // the writes below read as they read a derived number.
            (ElementId::Field(id), Derive::Fixed { value }) => {
                out.push_str(&format!("    _d_{} = 0x{value:X}\n", l.codec_field_id(id)));
            }
            // A fixed flag is folded into its carrier over the bits the source
            // presents there, as any derived flag is.
            (ElementId::Flag { field, flag }, Derive::Fixed { value }) => {
                let (mask, width_mask, bit) = flag_masks(plan, field, flag);
                let c = format!("_c_{}", l.codec_field_id(field));
                folds.entry(field.clone()).or_default().push(format!(
                    "{c} = ({c} & ~0x{mask:X}) | ((0x{value:X} & 0x{width_mask:X}) << {bit})\n"
                ));
            }
            _ => unreachable!("`unlowered` prints no other derivation"),
        }
    }
    // A flag a chain sets in place of the one the value presents, folded
    // last: what the chain says is what the wire holds.
    for (carrier, def) in &plan.overridable {
        let name = override_name(l, &carrier.id, &def.name);
        let (mask, width_mask, bit) = flag_masks(plan, &carrier.id, &def.name);
        let c = format!("_c_{}", l.codec_field_id(&carrier.id));
        folds.entry(carrier.id.clone()).or_default().push(format!(
            "if {name} is not None:\n    {c} = ({c} & ~0x{mask:X}) | (({name} & 0x{width_mask:X}) << {bit})\n"
        ));
    }
    // Each carrier as the encode writes it: its flags the value presents, and
    // those the encode derives folded in, in place of the value's.
    for (carrier, carried) in &folds {
        let name = l.codec_field_id(carrier);
        out.push_str(&format!("    _c_{name} = {}\n", source(carrier)));
        for statement in carried {
            out.push_str(&indented(statement));
        }
    }
    let whole = derived_whole(plan);
    let read = |f: &CodecField| -> String {
        let name = l.codec_field_id(&f.id);
        if whole.contains(&f.id) {
            format!("_d_{name}")
        } else if folds.contains_key(&f.id) {
            format!("_c_{name}")
        } else {
            source(&f.id)
        }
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
                            let mask = flag_bits(0, *width);
                            format!(", ({} >> {bit}) & 0x{mask:X}", read(carrier))
                        }
                        Some(HandedFrom::Input { name }) => format!(", {}", input_name(name)),
                        // What the entry before was, which the walk of the
                        // chain keeps as it writes each entry.
                        None => format!(", {}", previous_local(&h.input)),
                    })
                    .collect()
            })
            .unwrap_or_default()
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
                } => format!(
                    "(({} >> {bit}) & 1) {} 0",
                    read(carrier),
                    if *negate { "==" } else { "!=" }
                ),
                // An input the encode is handed.
                Clause::Input { name, negate } => format!(
                    "{} {} 0",
                    input_name(name),
                    if *negate { "==" } else { "!=" }
                ),
                // A membership a group's gate is: what the arm the value holds
                // says of it (docs/adr/0065 §6 R6b).
                Clause::Member {
                    held: Some((group, Some(gate))),
                    negate,
                    ..
                } => {
                    let group = &plan.groups()[*group];
                    let held = format!("_g_{}", super::rust_source::group_accessor(group));
                    let holds = gate_holds(struct_name, group, *gate, &held);
                    if *negate {
                        format!("not ({holds})")
                    } else {
                        format!("({holds})")
                    }
                }
                // Any other membership: whether the chain the value holds has
                // an entry of the kind, its entries read as the chain's own
                // walk reads them (docs/adr/0065 §6 R6). A chain a gate leaves
                // out, or an arm does not hold, has none.
                Clause::Member {
                    chain, id, negate, ..
                } => {
                    let has = chain_has(plan, l, &chain.id, *id, &element_read(plan, l, &chain.id));
                    if *negate {
                        format!("not {has}")
                    } else {
                        has
                    }
                }
            })
            .collect::<Vec<_>>()
            .join(" or ")
    };
    // What a value is held to before the first byte (docs/adr/0065 §2), so a
    // refusal leaves the sink untouched: each input a held codec says, to what
    // this codec hands it from a carrier as the encode writes it or from an
    // input of its own, and each gate the encode cannot derive the presence
    // from, to the field it gates.
    for check in &plan.input_checks {
        out.push_str(&indented(&input_check(
            plan, l, imports, &arms, check, &read,
        )));
    }
    for field in &plan.gate_checks {
        out.push_str(&format!(
            "    if ({}) != ({} is not None):\n        {}\n",
            gate_test(field),
            source(&field.id),
            raise(plan, RefusalKind::PresentIfMismatch, &field.id)
        ));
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
        let ends = format!("{}.reads_to_end", body_module(import).0);
        let fail = raise(plan, RefusalKind::ReadToEndNotLast, &field.id);
        let presented = |f: &CodecField| {
            element_of(plan, &f.id).is_some() || plan.roles.group_of(&f.id).is_some()
        };
        // `None` where a read every value holds follows the element.
        let after: Option<Option<String>> = match &check.followed {
            Followed::Never => Some(None),
            Followed::Always => None,
            Followed::When(later)
                if later
                    .iter()
                    .any(|&f| presented(f) && !may_be_absent(plan, f)) =>
            {
                None
            }
            Followed::When(later) => Some(Some(
                later
                    .iter()
                    .map(|&f| {
                        if presented(f) {
                            format!("{} is not None", source(&f.id))
                        } else {
                            format!("({})", gate_test(f))
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(" or "),
            )),
        };
        let value = source(&field.id);
        let test = if check.entries {
            match after {
                // Every entry is followed: by the next, or by what follows
                // the list.
                None => format!("for _x in {value}:\n    if {ends}(_x):\n        {fail}\n"),
                Some(after) => {
                    let followed = match after {
                        Some(after) => format!("(_i + 1 < _n or {after})"),
                        None => "_i + 1 < _n".to_string(),
                    };
                    format!(
                        "_n = len({value})\n\
                         for _i, _x in enumerate({value}):\n\
                         \x20   if {followed} and {ends}(_x):\n\
                         \x20       {fail}\n"
                    )
                }
            }
        } else {
            let reads = format!("{ends}({value})");
            let test = match &after {
                Some(Some(after)) => format!("({after}) and {reads}"),
                _ => reads,
            };
            format!("if {test}:\n    {fail}\n")
        };
        out.push_str(&indented(&if may_be_absent(plan, field) {
            format!("if {value} is not None:\n{}", indented(&test))
        } else {
            test
        }));
    }
    // Each number that measures a body's frame: the body encoded once into a
    // buffer the write of the body then writes, `None` where it is absent. A
    // body whose encode refuses raises here, before the first byte of this
    // frame, and after every check of this codec's own.
    for (element, number) in encoded {
        let mut measured: Vec<MeasureText> = Vec::new();
        for measure in &number.measures {
            let Measured::Encoded { body, .. } = &measure.of else {
                unreachable!("{}", ENCODED_ALONE)
            };
            let content = source(&body.id);
            let buffer = format!("_b_{}", l.codec_field_id(&body.id));
            if buffered.insert(body.id.clone()) {
                let encode = format!(
                    "{buffer} = bytearray()\n{}({content}, BytearraySink({buffer}){})\n",
                    body_writer(body),
                    handed(held_alias(plan, body))
                );
                if measure.gated {
                    out.push_str(&format!("    {buffer} = None\n"));
                    out.push_str(&format!(
                        "    if {content} is not None:\n{}",
                        indented(&indented(&encode))
                    ));
                } else {
                    out.push_str(&indented(&encode));
                }
            }
            measured.push(MeasureText {
                size: format!("len({buffer})"),
                present: measure.gated.then(|| format!("{buffer} is not None")),
            });
        }
        if derive_number(plan, l, element, &number.into, &measured, &mut out).is_some() {
            unreachable!("{}", ENCODED_INTO_FIELD);
        }
    }
    // The test `past` of the value of `field`, under the guard the field is
    // written under.
    let where_written = |field: &CodecField, guard: Guard, past: String| match guard {
        Guard::Always => past,
        Guard::Present => format!("{} is not None and {past}", read(field)),
        Guard::Gate => format!("({}) and {past}", gate_test(field)),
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
        let past = format!("{} > 0x{QUIC_VARINT_MAX:X}", read(field));
        out.push_str(&format!(
            "    if {}:\n        {}\n",
            where_written(field, *guard, past),
            raise(plan, RefusalKind::VarintOutOfRange, &field.id)
        ));
    }
    // Each number the source says of a field of fewer bits than its type, held
    // to them before the first byte (docs/adr/0095, amendment of 2026-12-25):
    // the low bits of a number past them are another's. An integer is of the
    // class of its element, which holds those bits already.
    for check in &plan.value_checks {
        let field = check.field;
        if class_holds(check) {
            plan.totality.held_by_type(check.kind(), &field.id);
            continue;
        }
        let value = l.codec_carrier_expr(&field.sce_type, &read(field));
        let past = past_the_bits(crate::generator::Language::Python, check, &value);
        out.push_str(&format!(
            "    if {}:\n        {}\n",
            where_written(field, check.guard, past),
            raise(plan, check.kind(), &field.id)
        ));
    }
    // A codec it holds can refuse the value as it is written, so the frame is
    // written whole first and handed to the caller's sink only once it is, as
    // a count over a sink that keeps nothing precedes the write in the other
    // printers (docs/adr/0081 §1): a refusal leaves the caller's sink as it
    // was.
    let mut staged = false;
    for r in plan.totality.refusals() {
        if r.kind == RefusalKind::Child {
            plan.totality.require(RefusalKind::Child, &r.element);
            staged = true;
        }
    }
    if staged {
        out.push_str("    _w = w\n    _frame = bytearray()\n    w = BytearraySink(_frame)\n");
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
                    out.push_str(&format!("    w.write_u8({byte})\n"));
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
                out.push_str(&format!(
                    "    w.write_u8({})\n",
                    encode_byte_read_by(&pieces, l, &read)
                ));
            }
            Write::Tail { field, pad } => {
                // A field the layout aligns follows zeros up to its offset.
                if *pad {
                    out.push_str(&format!(
                        "    while w.position() < {}:\n        w.write_u8(0)\n",
                        field.byte_offset
                    ));
                }
                out.push_str(&format!(
                    "    w.write_bytes({})\n",
                    wire_bytes(field, &read(field))
                ));
            }
            Write::Streamed { field, guard, list } => {
                let written_as = fixed_field_as_read(l, field);
                let body = match &field.bit_size {
                    BitSize::Fixed { .. } => {
                        assert!(
                            BitSpan::of(field, endian).is_some_and(|span| span.whole()),
                            "`{}`: {}",
                            field.id,
                            STREAMED_WHOLE
                        );
                        encode_whole_field_read_as(&written_as, endian, &read(field), l)
                            .iter()
                            .map(|byte| format!("    w.write_u8({byte})\n"))
                            .collect::<String>()
                    }
                    // The runtime's writer, as the template's encode calls it,
                    // at the body's indentation of a function of the module.
                    BitSize::Vle { .. } | BitSize::QuicVarint { .. } => {
                        let varint = Varint::of(&field.bit_size)
                            .filter(|varint| varint.supported())
                            .unwrap_or_else(|| {
                                unreachable!("`{}`: {}", field.id, EVERY_VLE_WRITTEN)
                            });
                        let value = l.codec_carrier_expr(&written_as.sce_type, &read(field));
                        format!(
                            "    {}\n",
                            varint_encode_block(&value, varint, l.lang).trim()
                        )
                    }
                    BitSize::Tail | BitSize::LengthRef { .. } => {
                        format!("    w.write_bytes({})\n", wire_bytes(field, &read(field)))
                    }
                    // A body: the buffer its length was measured over, or its
                    // codec's encode over the source it is presented as.
                    BitSize::Embed if buffered.contains(&field.id) => {
                        format!("    w.write_bytes(_b_{})\n", l.codec_field_id(&field.id))
                    }
                    BitSize::Embed => {
                        format!(
                            "    {}({}, w{})\n",
                            body_writer(field),
                            read(field),
                            handed(held_alias(plan, field))
                        )
                    }
                    // A list or a chain walked entry by entry, each written by
                    // its codec's encode over the source the list holds it as.
                    // A chain sets on each entry but the last the flag its
                    // entries end on, in place of the one the entry presents,
                    // and hands each entry, for each input it takes from the
                    // entry before, whether that entry was of the kind the
                    // input waits for, 0 for the first.
                    BitSize::Repeat { .. } | BitSize::TlvChain { .. } => {
                        let entries = read(field);
                        let mut before = String::new();
                        let mut left = String::new();
                        let mut ends = String::new();
                        let mut kept = String::new();
                        if let Some(walk) = list {
                            for (input, kind) in &walk.previous {
                                let local = previous_local(input);
                                before.push_str(&format!("    {local} = 0\n"));
                                kept.push_str(&format!(
                                    "        {local} = 1 if {} == 0x{kind:X} else 0\n",
                                    entry_identifier(plan, l, &field.id, "_entry")
                                ));
                            }
                            if let Some((carrier, flag)) = &walk.ends {
                                let name = format!("_left_{}", l.codec_field_id(&field.id));
                                before.push_str(&format!("    {name} = len({entries})\n"));
                                left.push_str(&format!("        {name} -= 1\n"));
                                ends.push_str(&format!(
                                    ", {}=1 if {name} != 0 else 0",
                                    override_name(l, carrier, flag)
                                ));
                            }
                        }
                        format!(
                            "{before}    for _entry in {entries}:\n{left}        \
                             {}(_entry, w{}{ends})\n{kept}",
                            body_writer(field),
                            handed(held_alias(plan, field))
                        )
                    }
                };
                out.push_str(&match guard {
                    Guard::Always => body,
                    // Where the value holds it.
                    Guard::Present => {
                        format!("    if {} is not None:\n{}", read(field), indented(&body))
                    }
                    // Derived whole and gated: where its gate holds, as the
                    // carriers the encode writes say.
                    Guard::Gate => format!("    if {}:\n{}", gate_test(field), indented(&body)),
                });
            }
            // The arm the value holds, written by its codec's encode over its
            // body, each handed what its codec takes and does not say.
            Write::Variant => {
                for (i, arm) in arms.iter().enumerate() {
                    let keyword = match i {
                        0 => format!("if isinstance({ARM}, {}):", arm.class),
                        _ if i + 1 == arms.len() => "else:".to_string(),
                        _ => format!("elif isinstance({ARM}, {}):", arm.class),
                    };
                    let write = format!(
                        "{}.encode_source({}, w{})\n",
                        arm.module,
                        arm.body(ARM),
                        handed(&arm.alias)
                    );
                    if arms.len() == 1 {
                        out.push_str(&indented(&write));
                    } else {
                        out.push_str(&format!("    {keyword}\n{}", indented(&indented(&write))));
                    }
                }
            }
        }
    }
    if staged {
        out.push_str("    _w.write_bytes(_frame)\n");
    }
    // Every refusal the totality analysis names is one the encode raises
    // (docs/adr/0065 §2).
    plan.totality.assert_all_written(struct_name);
    out.trim_end_matches('\n').to_string()
}

/// The statement, unindented, that binds the member `id` of `group` to the
/// local the encode reads it by ([`element_read`]), off `_g_<group>`, the group
/// as the source holds it: what the arm it holds holds of the member, and
/// `None` where it holds another arm or none.
fn member_binding(
    plan: &EncodePlan<'_>,
    l: &LangCtx,
    struct_name: &str,
    group: &GateGroup,
    id: &str,
) -> String {
    let held = format!("_g_{}", super::rust_source::group_accessor(group));
    let bound = off_arm(
        l,
        struct_name,
        group,
        id,
        &held,
        &|read: &str| read.to_string(),
        Some("None"),
    );
    format!("{} = {bound}\n", element_read(plan, l, id))
}

/// Whether the encode may read `field` of `plan` as `None`: a gate decides
/// it, or it is a member of a group, which the arm the value holds may not
/// hold.
fn may_be_absent(plan: &EncodePlan<'_>, field: &CodecField) -> bool {
    field.present_if.is_some() || plan.roles.group_of(&field.id).is_some()
}

/// `reads_to_end` of the module, of a codec some value of which reads to the
/// end of its frame ([`EncodePlan::last_reads`], docs/adr/0102, amendment of
/// 2026-12-22): whether the value a source presents does, so that a codec that
/// holds it before another read refuses it where it does. The value does where
/// a step that may is there and does; the read after such a step is never
/// there in a value the encode writes, so nothing else is tested. A member of
/// a group is read off the group as the encode reads it ([`member_binding`]).
/// It follows the text before it, two blank lines apart; empty for a codec no
/// value of which reads to the end.
fn end_function(
    plan: &EncodePlan<'_>,
    l: &LangCtx,
    imports: &[ImportContext],
    struct_name: &str,
) -> String {
    if plan.last_reads.is_empty() {
        return String::new();
    }
    let ends = |alias: &str| {
        let import =
            printed_import(imports, alias).expect("`unlowered` prints a codec it holds printed");
        format!("{}.reads_to_end", body_module(import).0)
    };
    let mut binds = String::new();
    let mut bound_groups: BTreeSet<String> = BTreeSet::new();
    let mut tests: Vec<String> = Vec::new();
    for step in &plan.last_reads {
        match step {
            // The arm the value holds, whose body reads to the end where its
            // codec's own test says; any other arm does not.
            EndStep::Variant { reading } => {
                let mut cases = String::new();
                for arm in variant_arms(plan, imports, struct_name) {
                    if reading.contains(&arm.held) {
                        cases.push_str(&format!(
                            "if isinstance({ARM}, {}):\n    return {}({})\n",
                            arm.class,
                            ends(&arm.held),
                            arm.body(ARM)
                        ));
                    }
                }
                if !cases.is_empty() {
                    binds.push_str(&format!("{ARM} = src.{VARIANT}\n{cases}"));
                }
                tests.push("False".to_string());
            }
            EndStep::Field { field, read } => {
                if let Some(group) = plan.roles.group_of(&field.id) {
                    let accessor = super::rust_source::group_accessor(group);
                    if bound_groups.insert(accessor.clone()) {
                        binds.push_str(&format!("_g_{accessor} = src.{accessor}\n"));
                    }
                    binds.push_str(&member_binding(plan, l, struct_name, group, &field.id));
                }
                let optional = may_be_absent(plan, field);
                let value = element_read(plan, l, &field.id);
                tests.push(match read {
                    EndRead::Never => unreachable!("a step reads to the end in some value"),
                    EndRead::Itself if optional => format!("{value} is not None"),
                    EndRead::Itself => "True".to_string(),
                    EndRead::Body(alias) if optional => {
                        format!("({value} is not None and {}({value}))", ends(alias))
                    }
                    EndRead::Body(alias) => format!("{}({value})", ends(alias)),
                    // The last entry, as the list's own walk reads its
                    // entries, kept in a local of its own.
                    EndRead::LastEntry(alias) => {
                        let last = format!("_last_{}", l.codec_field_id(&field.id));
                        let walk =
                            format!("for _x in {value}:\n    {last} = {}(_x)\n", ends(alias));
                        binds.push_str(&format!("{last} = False\n"));
                        binds.push_str(&if optional {
                            format!("if {value} is not None:\n{}", indented(&walk))
                        } else {
                            walk
                        });
                        last
                    }
                });
            }
        }
    }
    format!(
        "\n\n\ndef reads_to_end(src: {struct_name}Source) -> bool:\n\
         \x20   \"\"\"Whether the frame :func:`encode_source` writes for ``src`` ends with a\n\
         \x20   read to the end of the frame, which a codec that holds the value before\n\
         \x20   another read refuses (docs/adr/0102, amendment of 2026-12-22).\"\"\"\n\
         {}\
         \x20   return {}",
        indented(&binds),
        tests.join(" or ")
    )
}

/// Each flag input the value says (docs/adr/0065 §6 R4a), read off any source
/// of it by a function of the module, `input_<name>`, which its encode is not
/// handed: what a parent that holds this codec derives the flag it binds to the
/// input from, or holds the flag to. Each follows the text before it, two blank
/// lines apart; empty where the value says none.
fn input_functions(
    plan: &EncodePlan<'_>,
    l: &LangCtx,
    imports: &[ImportContext],
    struct_name: &str,
) -> String {
    let mut out = String::new();
    for said in &plan.said {
        let name = &said.input.name;
        // A value that can say nothing of the input answers `None` then
        // (docs/adr/0065 §6 R4e).
        let (answer, nothing) = if plan.roles.says_input_partly(name) {
            (
                "Optional[int]",
                ",\n    or ``None`` where the value says nothing of it",
            )
        } else {
            ("int", "")
        };
        // An input the start of a list a group holds says is read off the
        // group, read once, as the encode reads it.
        let group = said_group(plan, name)
            .map(|group| {
                let accessor = super::rust_source::group_accessor(group);
                format!("    _g_{accessor} = src.{accessor}\n")
            })
            .unwrap_or_default();
        out.push_str(&format!(
            "\n\n\ndef input_{snake}(src: {struct_name}Source) -> {answer}:\n\
             \x20   \"\"\"The flag input ``{name}`` a source of :class:`{struct_name}` says, which\n\
             \x20   its encode is not handed (docs/adr/0065 §6 R4a){nothing}.\"\"\"\n\
             {group}\
             \x20   return {}\n",
            said_input(plan, l, imports, struct_name, name),
            snake = input_name(name),
        ));
    }
    out.trim_end_matches('\n').to_string()
}

/// The group that holds the list whose start says the flag input `input` of
/// `plan` (docs/adr/0065 §6 R4b, R8), which [`said_input`] reads the list off
/// as `_g_<group>`; `None` where no list a group holds says it.
fn said_group<'p>(plan: &'p EncodePlan<'_>, input: &str) -> Option<&'p GateGroup> {
    match &plan.roles.inputs[input] {
        InputSource::List { list, .. } => plan.roles.group_of(list),
        _ => None,
    }
}

/// The value of the flag input `input` the value says (docs/adr/0065 §6 R4a),
/// as an expression over `src`, any source of the codec: set exactly when the
/// field gated on it alone is there (clear, for a field gated on its clear
/// state), what the arm of the group gated on it gives it, or what the body it
/// is handed on to says, read through that body's codec's own `input_<name>`,
/// `None` where that body can say nothing of it. `struct_name` is the class of
/// the codec's value, which names its groups' arms. [`unlowered`] refuses every
/// other way a value says one.
fn said_input(
    plan: &EncodePlan<'_>,
    l: &LangCtx,
    imports: &[ImportContext],
    struct_name: &str,
    input: &str,
) -> String {
    match &plan.roles.inputs[input] {
        InputSource::Gate { field, when_clear } => {
            let (set, clear) = if *when_clear { (0, 1) } else { (1, 0) };
            format!(
                "({set} if src.{} is not None else {clear})",
                l.codec_field_id(field)
            )
        }
        InputSource::Forward {
            embed,
            alias,
            input,
            ..
        } => {
            let import = printed_import(imports, alias)
                .expect("`unlowered` prints a body of a printed codec only");
            format!(
                "{}.input_{}(src.{})",
                body_module(import).0,
                input_name(input),
                l.codec_field_id(embed)
            )
        }
        // Set where the value holds an arm of the group gated on it that sets
        // it, or no arm where the gates then set it (docs/adr/0065 §6 R4b).
        InputSource::Group => {
            let gate = GateVar::Input(input.to_string());
            let group = plan
                .groups()
                .iter()
                .find(|g| g.gates.contains(&gate))
                .expect("an input a group says has its group");
            let at = group
                .gates
                .iter()
                .position(|g| *g == gate)
                .expect("filtered to the group gated on it");
            let held = format!("src.{}", super::rust_source::group_accessor(group));
            format!(
                "(1 if {} else 0)",
                gate_holds(struct_name, group, at, &held)
            )
        }
        // What the arm the value holds says, read through that arm's codec
        // off its body (docs/adr/0065 §6 R4d); an arm whose codec does not
        // read the input has no bit it could change, and says nothing of it
        // (R4e).
        InputSource::EveryArm { arms: bound } | InputSource::SomeArms { arms: bound } => {
            let arms = variant_arms(plan, imports, struct_name);
            let saying: Vec<&ArmRead> = arms
                .iter()
                .filter(|arm| bound.contains_key(&arm.alias))
                .collect();
            let nothing = if plan.roles.says_input_partly(input) {
                "None"
            } else {
                "0"
            };
            let held = format!("src.{VARIANT}");
            arm_chain(&saying, &held, Some(nothing), &|arm: &ArmRead| {
                format!(
                    "{}.input_{}({})",
                    arm.module,
                    input_name(&bound[&arm.alias]),
                    arm.body(&held)
                )
            })
        }
        // The start of the list held to a law that every entry says the input
        // by (docs/adr/0065 §6 R8), `None` where a gate leaves the list out:
        // it then says nothing of it.
        InputSource::List {
            list,
            input: entry_input,
            partly,
            ..
        } => {
            let start = |held: &str| format!("int({})", law_start(plan, list, entry_input, held));
            // A list a group holds is read off the arm the value holds that
            // holds it (docs/adr/0065 §6 R4b), off the group read once as
            // `_g_<group>` ([`said_group`]); it says nothing where the value
            // holds another arm or none.
            if let Some(group) = plan.roles.group_of(list) {
                let held = format!("_g_{}", super::rust_source::group_accessor(group));
                return format!(
                    "({})",
                    off_arm(
                        l,
                        struct_name,
                        group,
                        list,
                        &held,
                        &start,
                        partly.then_some("None")
                    )
                );
            }
            let held = format!("src.{}", l.codec_field_id(list));
            if *partly {
                format!("(None if {held} is None else {})", start(&held))
            } else {
                start(&held)
            }
        }
    }
}

/// The statements, at the encode's top level less one indentation, that hold
/// the codec `check` names to what this codec hands it for its input
/// (docs/adr/0065 §6 R4a): `_h`, the bit of a carrier as the encode writes it
/// (`read`) or an input of this codec's own, against what the body or each
/// entry of the list, or the arm of the variant the value holds where it is
/// one of the arms checked, says through its codec's own `input_<name>`. A
/// value that says nothing of the input disagrees with nothing (R4e), and a
/// body or a list a gate leaves out holds nothing that could disagree.
fn input_check(
    plan: &EncodePlan<'_>,
    l: &LangCtx,
    imports: &[ImportContext],
    arms: &[ArmRead],
    check: &InputCheck<'_>,
    read: &dyn Fn(&CodecField) -> String,
) -> String {
    let import = printed_import(imports, &check.codec)
        .expect("`unlowered` prints a codec whose input is checked only where it is printed");
    let says = |entry: &str| {
        format!(
            "{}.input_{}({entry})",
            body_module(import).0,
            input_name(&check.input)
        )
    };
    let fail = raise(plan, RefusalKind::PresentIfMismatch, &check.at);
    // Whether `entry` says the input otherwise than `handed`, a `bool`.
    let test = |entry: &str, handed: &str| {
        if check.partly {
            format!(
                "_s = {}\nif _s is not None and (_s != 0) != {handed}:\n    {fail}\n",
                says(entry)
            )
        } else {
            format!("if ({} != 0) != {handed}:\n    {fail}\n", says(entry))
        }
    };
    let handed = match &check.against {
        Against::Carrier { carrier, bit } => format!("(({} >> {bit}) & 1) != 0", read(carrier)),
        Against::Input { name } => format!("{} != 0", input_name(name)),
        // Each entry says whether the entry before is of the kind, which the
        // first entry has none before it to be (docs/adr/0065 §6 R8b).
        Against::PreviousEntry { id } => {
            let CheckSite::List { list: chain } = &check.site else {
                unreachable!("a chain supplies an input from the entry before")
            };
            let entries = element_read(plan, l, &chain.id);
            let kind = entry_identifier(plan, l, &chain.id, "_x");
            let walk = format!(
                "_prev = False\nfor _x in {entries}:\n{}    _prev = {kind} == 0x{id:X}\n",
                indented(&test("_x", "_prev"))
            );
            return if chain.present_if.is_some() || plan.roles.group_of(&chain.id).is_some() {
                format!("if {entries} is not None:\n{}", indented(&walk))
            } else {
                walk
            };
        }
    };
    let (held, statements) = match &check.site {
        CheckSite::List { list } => {
            let entries = element_read(plan, l, &list.id);
            let walk = format!("for _x in {entries}:\n{}", indented(&test("_x", "_h")));
            (list, walk)
        }
        CheckSite::Embed { body } => (body, test(&element_read(plan, l, &body.id), "_h")),
        // The arm the value holds, where it is one the check names; every
        // arm is there, so nothing gates it.
        CheckSite::Arm { arms: checked } => {
            let mut statements = String::new();
            for (n, &i) in checked.iter().enumerate() {
                let arm = &arms[i];
                let keyword = if n == 0 { "if" } else { "elif" };
                statements.push_str(&format!(
                    "{keyword} isinstance({ARM}, {}):\n{}",
                    arm.class,
                    indented(&test(&arm.body(ARM), "_h"))
                ));
            }
            return format!("_h = {handed}\n{statements}");
        }
    };
    // A gated element, or a member of a group the arm the value holds may not
    // hold, is read where it is there.
    let statements = if held.present_if.is_some() || plan.roles.group_of(&held.id).is_some() {
        format!(
            "if {} is not None:\n{}",
            element_read(plan, l, &held.id),
            indented(&statements)
        )
    } else {
        statements
    };
    format!("_h = {handed}\n{statements}")
}

/// Why the encode never reads an input a value may say nothing of, but the
/// start of a list a gate leaves out, which it reads clear: the roles forward
/// an input only where no gate of the codec names it and one bind alone hands
/// it on (`codec_roles::said_inputs`), and the body that forwards it, or the
/// arm that may not read it, is derived from it rather than checked against
/// it, so neither a gate nor a check reads it (`Said::read`); only a parent
/// asks for it.
const FORWARD_READ_BY_NO_GATE: &str = "no gate or check of the codec reads an input a body \
     forwards (codec_roles::said_inputs), so only a parent asks for it";

/// Why a flag derived from the input a body says is read off a body that says
/// it in every value: the roles hold a body that says the input in some of its
/// values only to the flag by a check, and derive the flag only from one that
/// says it in every value (`codec_roles::classify`).
const SAYS_IN_EVERY_VALUE: &str = "the roles derive a flag from a body only where it says the \
     input in every value, and check the others (codec_roles::classify)";

/// The import alias of the codec the body `field`, or each entry of the list
/// `field`, of `plan` is a value of.
fn held_alias<'f>(plan: &EncodePlan<'_>, field: &'f CodecField) -> &'f str {
    match plan.value(field) {
        Value::Body { codec } | Value::List { codec, .. } => codec,
        _ => unreachable!("`{}` is a body or a list the value presents", field.id),
    }
}

/// The Python name of the flag input `name`: the parameter the encode and the
/// decode are handed it by.
fn input_name(name: &str) -> String {
    filters::to_snake_case(name.to_string())
}

/// A measure of a derived number that reads the source alone: the bytes of a
/// byte string or a text, less or more its `sce:length-arith`, the entries of
/// a list, or the input a body says (docs/adr/0065 §6 R4a), read through the
/// body's codec's own `input_<name>`; each tested present where a gate may
/// leave it out.
fn plain_measure(
    plan: &EncodePlan<'_>,
    l: &LangCtx,
    imports: &[ImportContext],
    arms: &[ArmRead],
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
            let content = element_read(plan, l, &field.id);
            let size = format!("len({}){arith}", wire_bytes(field, &content));
            (content, size)
        }
        // How many entries the list holds, within its bound.
        Measured::Entries { list } => {
            let content = element_read(plan, l, &list.id);
            let size = format!("len({content})");
            (content, size)
        }
        // The input the body says, 0 or 1; where a gate leaves the body out,
        // it says nothing, and a field beside it holds zero and a flag keeps
        // the bits the value presents.
        Measured::Says { body, codec, input } => {
            let import = printed_import(imports, codec)
                .expect("`unlowered` prints a body of a printed codec only");
            if import.codec_partly_says_inputs.contains(input) {
                unreachable!("`{}`: {}", body.id, SAYS_IN_EVERY_VALUE);
            }
            let content = element_read(plan, l, &body.id);
            let size = format!(
                "{}.input_{}({content})",
                body_module(import).0,
                input_name(input)
            );
            (content, size)
        }
        Measured::Encoded { .. } => unreachable!("a number of encoded lengths is counted apart"),
        // The input the arm the value holds says, 0 or 1, read through the
        // arm's codec off its body, where the value holds one of the arms
        // that say it; where it holds another, a field beside it holds zero
        // and a flag keeps the bits the value presents.
        Measured::ArmSays { arms: said } => {
            let mut saying: Vec<&ArmRead> = Vec::new();
            for input in said {
                let import = printed_import(imports, &input.codec)
                    .expect("`unlowered` prints a variant whose every arm is printed");
                if import.codec_partly_says_inputs.contains(&input.input) {
                    unreachable!("`{}`: {}", input.codec, SAYS_IN_EVERY_VALUE);
                }
                saying.push(&arms[input.arm]);
            }
            let size = arm_chain(&saying, ARM, Some("0"), &|arm: &ArmRead| {
                let input = said
                    .iter()
                    .find(|one| arms[one.arm].alias == arm.alias)
                    .expect("each arm that says the input names it");
                format!(
                    "{}.input_{}({})",
                    arm.module,
                    input_name(&input.input),
                    arm.body(ARM)
                )
            });
            let classes: Vec<&str> = saying.iter().map(|arm| arm.class.as_str()).collect();
            return MeasureText {
                size,
                present: measure
                    .gated
                    .then(|| format!("isinstance({ARM}, ({},))", classes.join(", "))),
            };
        }
        // The start of the list held to a law that every entry says the input
        // as (docs/adr/0065 §6 R8), 0 or 1; where a gate leaves the list
        // out, or the arm the value holds does not hold it, the flag keeps
        // the bits the value presents.
        Measured::Start { list, input } => {
            let content = element_read(plan, l, &list.id);
            let size = format!("int({})", law_start(plan, &list.id, input, &content));
            (content, size)
        }
    };
    MeasureText {
        size,
        present: measure.gated.then(|| format!("{content} is not None")),
    }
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

/// One measure of a derived number as the encode reads it.
struct MeasureText {
    /// The number, which is read only where the measure is there.
    size: String,
    /// Where the measure may be absent, the test that it is there.
    present: Option<String>,
}

/// Why a length the wire holds less a constant is never past its content: a
/// length-ref field's bound takes its fewest bytes from that constant, so the
/// class of its bytes holds at least what the wire takes off
/// (`codec_totality::held_to_offset`, docs/adr/0077 §3), and the analysis
/// names no refusal at the content.
const LESS_IS_HELD: &str = "a length-ref's bound holds at least the bytes its length-arith takes \
     off (LengthBound::of), so the length is never negative";

/// Whether the class `check`'s element is held in refuses what `check` does,
/// so no encode meets it: an integer the bits of its field do not hold is no
/// value of its `BoundedInt` ([`int_width`]), whose constructor raises
/// `OverflowError` (docs/adr/0081 §2, amendment of 2026-11-17). An enum's class
/// holds every number of its carrier, so the encode refuses one the bits do
/// not hold. A range the document states would be the encode's to refuse too,
/// and Python refuses a codec that states one by name
/// (`prints_value_constraint`).
fn class_holds(check: &ValueCheck<'_>) -> bool {
    check.range().is_some() && int_width(check.field).is_some()
}

/// Whether the encode of `plan` never raises `refusal`, since the class of its
/// element holds the value to it ([`class_holds`]).
fn held_by_its_class(plan: &EncodePlan<'_>, refusal: &Refusal) -> bool {
    plan.value_checks.iter().any(|check| {
        class_holds(check) && check.kind() == refusal.kind && check.field.id == refusal.element
    })
}

/// Whether the encode of `plan` raises an exception of its own or of a codec it
/// holds: it refuses a value that the classes of its elements do not
/// ([`held_by_its_class`]).
pub(super) fn raises(plan: &EncodePlan<'_>) -> bool {
    plan.totality
        .refusals()
        .iter()
        .any(|refusal| !held_by_its_class(plan, refusal))
}

/// Whether the encode of `plan` raises `kind` itself.
pub(super) fn raises_kind(plan: &EncodePlan<'_>, kind: RefusalKind) -> bool {
    plan.totality
        .refusals()
        .iter()
        .any(|refusal| refusal.kind == kind && !held_by_its_class(plan, refusal))
}

/// The statement that raises the refusal of `kind` at `at`, the runtime's
/// exception class of the refusal's name, which the totality analysis names
/// (`Totality::require`, docs/adr/0065 §2).
fn raise(plan: &EncodePlan<'_>, kind: RefusalKind, at: &str) -> String {
    let error = plan.totality.require(kind, at);
    let class = error.trim_start_matches("CodecError::");
    format!("raise {class}(\"{at}\")")
}

/// The identifier of `entry`, a source of the entry codec of the chain
/// `chain`, as an `int`: the flag or field the chain's `entry-id` names, read
/// off the entry, less the flags it leaves out.
fn entry_identifier(plan: &EncodePlan<'_>, l: &LangCtx, chain: &str, entry: &str) -> String {
    match plan
        .entry_ids
        .get(chain)
        .expect("a chain whose entries a gate or a law tells apart declares entry-id")
    {
        EntryId::Flag { carrier, bit, mask } => format!(
            "(({entry}.{} >> {bit}) & 0x{mask:X})",
            l.codec_field_id(carrier)
        ),
        EntryId::Whole {
            field,
            mask: Some(mask),
        } => format!("({entry}.{} & 0x{mask:X})", l.codec_field_id(field)),
        EntryId::Whole { field, mask: None } => {
            format!("{entry}.{}", l.codec_field_id(field))
        }
    }
}

/// The local the walk of a chain keeps the input `input` of its entries in:
/// whether the entry it wrote last is of the kind the input waits for, 0 before
/// the first.
fn previous_local(input: &str) -> String {
    format!("_prev_{}", input_name(input))
}

/// The keyword of the encode a chain sets the flag `flag` of the carrier
/// `carrier` by, in place of the one the value presents.
fn override_name(l: &LangCtx, carrier: &str, flag: &str) -> String {
    format!(
        "override_{}_{}",
        l.codec_field_id(carrier),
        filters::to_snake_case(flag.to_string())
    )
}

/// The bits of the flag `flag` of the carrier `carrier`: the mask of them in
/// place, the mask of their width, and the lowest bit.
fn flag_masks(plan: &EncodePlan<'_>, carrier: &str, flag: &str) -> (u64, u64, u32) {
    let def = plan
        .model
        .fields
        .iter()
        .find(|f| f.id == carrier)
        .and_then(|c| c.flags.iter().find(|d| d.name == flag))
        .expect("a derived flag is a flag of a carrier of the codec");
    let width_mask = flag_bits(0, def.width);
    (width_mask << def.bit, width_mask, def.bit)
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
/// `element` from what it measures, as the Rust encode's `combine` makes it
/// (docs/adr/0081 §1): the first measure always there fixes it, and every
/// other one there must say the same, or the value is refused as
/// `InconsistentSource`; where every measure may be absent, it is the first
/// one there. A field holds it as `_d_<field>`, refused as `LengthOutOfRange`
/// where it may not fit; where nothing it measures is there, the field holds
/// zero or what the value states. A number held in a flag is answered as the
/// carrier and the statement that folds it into the carrier's local.
fn derive_number(
    plan: &EncodePlan<'_>,
    l: &LangCtx,
    element: &ElementId,
    into: &NumberInto<'_>,
    measures: &[MeasureText],
    out: &mut String,
) -> Option<(String, String)> {
    let named = element.to_string();
    let disagree = || raise(plan, RefusalKind::InconsistentSource, &named);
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
                        "    if {} != {}:\n        {}\n",
                        other.size,
                        anchor.size,
                        disagree()
                    ));
                }
                for g in &gated {
                    out.push_str(&format!(
                        "    if {} and {} != {}:\n        {}\n",
                        there(g),
                        g.size,
                        anchor.size,
                        disagree()
                    ));
                }
                (anchor.size.clone(), None)
            } else {
                let first = format!("_f_{}", derived_local(l, element));
                out.push_str(&format!("    {first} = None\n"));
                for (i, g) in gated.iter().enumerate() {
                    let keyword = if i == 0 { "if" } else { "elif" };
                    out.push_str(&format!(
                        "    {keyword} {}:\n        {first} = {}\n",
                        there(g),
                        g.size
                    ));
                }
                for g in gated.iter().skip(1) {
                    out.push_str(&format!(
                        "    if {} and {} != {first}:\n        {}\n",
                        there(g),
                        g.size,
                        disagree()
                    ));
                }
                let found = format!("{first} is not None");
                (first, Some(found))
            }
        }
    };
    let (field, narrow, absent) = match (element, into) {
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
            let def = plan
                .model
                .fields
                .iter()
                .find(|f| f.id == *field)
                .and_then(|carrier| carrier.flags.iter().find(|d| d.name == *flag))
                .expect("a number held in a flag is held in a flag of its carrier");
            let width_mask = flag_bits(0, def.width);
            let mask = width_mask << def.bit;
            let c = format!("_c_{}", l.codec_field_id(field));
            let mut set = String::new();
            if plan.totality.refuses(RefusalKind::LengthOutOfRange, &named) {
                set.push_str(&format!(
                    "if {size} > 0x{width_mask:X}:\n    {}\n",
                    raise(plan, RefusalKind::LengthOutOfRange, &named)
                ));
            }
            set.push_str(&format!(
                "{c} = ({c} & ~0x{mask:X}) | (({size}) << {})\n",
                def.bit
            ));
            let statement = match &present {
                None => set,
                Some(there) => format!("if {there}:\n{}", indented(&set)),
            };
            return Some((field.clone(), statement));
        }
        _ => unreachable!("a number goes into the field or the flag it names"),
    };
    let name = l.codec_field_id(&field.id);
    // A number past what the field holds is no frame (docs/adr/0065 §5).
    if *narrow == Narrow::Checked {
        let most = largest_held(field)
            .expect("a length that may not fit its field is held in an integer field");
        let past = format!("{size} > 0x{most:X}");
        let test = match &present {
            Some(there) => format!("{there} and {past}"),
            None => past,
        };
        out.push_str(&format!(
            "    if {test}:\n        {}\n",
            raise(plan, RefusalKind::LengthOutOfRange, &named)
        ));
    }
    // Where the content is not, zero, the field gated beside it and not
    // written, or what the value states: alone, or in the arm of the group
    // that holds it on the side without its content (docs/adr/0065 §6 R4b),
    // which the arms keep apart from the content, so the two never both say
    // it.
    let stated = element_read(plan, l, &field.id);
    let otherwise = match absent {
        Absent::Never | Absent::Zero => "0".to_string(),
        Absent::Stated | Absent::Group => format!("(0 if {stated} is None else {stated})"),
    };
    let value = match &present {
        None => size,
        Some(there) => format!("({size}) if {there} else {otherwise}"),
    };
    out.push_str(&format!("    _d_{name} = {value}\n"));
    // A value that states the number beside content says it twice, and must
    // say what the content does.
    if *absent == Absent::Stated {
        let there = present
            .as_deref()
            .expect("a number the value states is free: every measure may be absent");
        out.push_str(&format!(
            "    if {there} and {stated} is not None and {stated} != _d_{name}:\n        {}\n",
            disagree()
        ));
    }
    None
}
