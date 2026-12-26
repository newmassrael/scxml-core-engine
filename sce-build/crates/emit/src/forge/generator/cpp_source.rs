// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The C++ printer of a codec's encode plan (docs/adr/0081 §2, step 4).
//!
//! A C++ value presents its elements through accessor functions and is made
//! only by its constructor; the encode is a template over any source of the
//! codec, reading each element through a customization point (the member
//! function where the type has one, otherwise a function its namespace
//! declares) and checked by a C++17 trait (ADR 0059 §3). The printer reads the
//! model only through the plan, and every codec the C++ backend writes is
//! printed from it: [`unlowered`] names the first form a codec's plan uses that
//! it does not print, and the generator refuses such a codec by that name
//! (`generate/unsupported-feature`), as it refuses each codec that holds it.

use super::printed_codec::{DerivedNumber, PrintedMade, PrintedPart, PrintedRebuild, Reading};
use super::*;
use crate::forge::bit_layout::BitSpan;
use crate::forge::codec_constraints::{flag_bits, DispatchBits, UseSite};
use crate::forge::codec_end::{EndRead, EndStep, Followed};
use crate::forge::codec_roles::{ElementId, GateGroup, GateVar, GroupArm, InputSource, InputValue};
use crate::forge::codec_totality::{largest_held, RefusalKind};
use crate::forge::encode_plan::{
    list_law, Absent, Against, ArmDispatch, Automaton, Bound, CheckSite, Clause, CodecPlan, Derive,
    Derived, EncodePlan, EntryId, Guard, HandedFrom, Measure, Measured, Narrow, Number, NumberInto,
    Offset, Presence, TagArm, Value, Write,
};

pub(super) mod cbor;
pub(super) mod content_line;
pub(super) mod source_case;

/// The first form of `plan` the C++ printer does not print, as the clause the
/// codec's refusal names it by, or `None` where it prints the codec whole.
/// `imports` are the codec's own, which say whether a codec it holds is
/// refused too ([`ImportContext::cpp_unlowered`]).
pub(super) fn unlowered(plan: &CodecPlan<'_>, imports: &[ImportContext]) -> Option<String> {
    unlowered_forms(plan, imports).into_iter().next()
}

/// Every form of `plan` the C++ printer does not print, in the order
/// [`unlowered`] meets them; empty where it prints the codec whole. They are a
/// number a C++ value has no type for yet (a float or a bool), a chain of slots
/// whose entries are held to an input, which the Rust printer does not write
/// either, and a codec held that is refused for one of these.
pub(super) fn unlowered_forms(plan: &CodecPlan<'_>, imports: &[ImportContext]) -> Vec<String> {
    let plan = match plan {
        CodecPlan::Positional(plan) => plan,
        CodecPlan::Cbor(plan) => return cbor::unlowered_forms(plan, imports),
        // Every form of a content-line plan is printed (`content_line`).
        CodecPlan::ContentLine(_) => return Vec::new(),
        CodecPlan::Grammar(_) => return vec!["a text codec read by a grammar".to_string()],
    };
    let m = plan.model;
    let mut forms = Vec::new();
    // A variant is presented as the arm the value holds, each arm's body a
    // source of its codec, and written by that codec's encode; its tag is
    // derived from the arm into a field of the codec's own, written by the
    // arm's codec with the rest of the arm where the arm's own header holds it
    // (a peek byte), or, where its caller hands it, written by the caller,
    // which derives it from the arm the value holds and hands it to the decode
    // (`tag()`).
    // An arm a build feature decides (docs/adr/0072) is an alternative, a case
    // and a test of the build that has it ([`Alternatives`]). Every input an
    // arm's codec is handed is bound on its import ([`UNBOUND_ARM_OR_BODY`]).
    // A tag that leaves flags out (docs/adr/0100 §1.1) is matched masked and
    // written into the bits it covers; a known arm whose body's tag is chosen
    // inside it holds the one inner arm that tag names, and a default arm whose
    // body's is, the pair of its tag and its body ([`default_pair`]), which no
    // value made by default holds: a variant whose only arm it is has no value
    // made by default.
    if m.variant.is_some() {
        for arm in &plan.arms {
            if let Some(why) = held_refused(imports, arm.held()) {
                forms.push(format!(
                    "the arm `{}` is a codec the C++ backend refuses ({why})",
                    arm.held()
                ));
            }
        }
        if plan.arms.iter().all(|arm| arm.tag.is_none())
            && super::rust_source::held_default(plan).is_some()
        {
            forms.push(
                "a variant whose only arm is its default arm, held as the pair of its tag and \
                 its body (docs/adr/0100 §1.2), has no C++ lowering: no value is made by default"
                    .to_string(),
            );
        }
    }
    for element in &plan.elements {
        let id = &element.field.id;
        match &element.value {
            Value::Scalar(t) if t.int_bit_width().is_some() => {}
            // A value of an imported enum is presented as the enum's type and
            // written as its carrier; the decode reads the carrier into the
            // type, refusing one a closed set does not declare.
            Value::Scalar(SceType::Enum(_)) => {}
            // A float or a bool, which no C++ value presents yet.
            Value::Scalar(t) => forms.push(untyped_scalar(id, t)),
            // A byte string is presented within its bound (docs/adr/0077 §3),
            // and a text likewise, in UTF-8 bytes; one the protocol states no
            // bound of is held to `kUnbounded` (§7).
            Value::Bytes(_) | Value::Text(_) => {}
            // A body or a list of entries ([`held_codec_forms`]); one a gate
            // decides is presented as an optional value and written where it
            // is present.
            Value::Body { .. } | Value::List { .. } => {
                forms.extend(held_codec_forms(imports, id, &element.value));
            }
        }
        // A gated element is presented as an optional value, and so is a
        // number the value states only while its content is absent, which the
        // encode derives while there is content and refuses where the value
        // states another beside it.
    }
    // A group (docs/adr/0065 §6 R4b, R4c) is presented as the class of the
    // members of its one side, held optionally, or as a variant of a class for
    // each of its arms; its members are integers, enums, byte strings, texts,
    // bodies or lists, its gates flag inputs or one-bit flags of the codec's
    // own. The encode keeps a body or a list as the arms that hold it present
    // it, all as one type, and two lists of one count as one `Aligned` of the
    // two (R5). A list held to a law is held to it in each arm that holds it,
    // as it is held alone (docs/adr/0065 §6 R8): the encode derives a flag
    // bound to every entry from the start of the list the arm the value holds
    // keeps, the value says an input of the codec's own bound to every entry
    // by that start, read off the arm, and the decode holds the list it read
    // to the law from the start the frame gave, before it makes the arm. Two
    // lists of one count are held so in their `Aligned`, which counts a
    // `Lawful` as the list it holds: the one a gate decides, and the one always
    // there, which every arm holds and whose start derives its flag whichever
    // arm the value holds.
    // A float and a bool have no C++ type, as an element of one has not.
    for group in plan.groups() {
        // A chain's memberships make arms that each hold the chain as a `Chain`
        // of the kinds the arm says (R6b), optionally where a gate of its own
        // may leave it out, and a bare entry's the arm where its gate holds
        // as the entry's place among the others (R6a).
        for id in group.fields() {
            let member = m
                .fields
                .iter()
                .find(|f| f.id == id)
                .expect("a group's member is a field of the codec");
            let value = plan.value(member);
            match &value {
                Value::Scalar(t) if t.int_bit_width().is_some() => {}
                // Presented as the enum's type and written as its carrier, as
                // an element of one is; the arm starts it at its first value.
                Value::Scalar(SceType::Enum(_)) => {}
                Value::Bytes(_) | Value::Text(_) => {}
                Value::Body { .. } | Value::List { .. } => {
                    forms.extend(held_codec_forms(imports, id, &value));
                }
                Value::Scalar(t) => forms.push(untyped_scalar(id, t)),
            }
        }
    }
    // Every derivation is printed: a number of any measures, held to what
    // they say together and to what holds it ([`derive_number`]); a flag set
    // exactly when the fields it gates are there, which cannot disagree
    // ([`PRESENCE_TOGETHER`]); the tag of the arm the value holds; the flag a
    // chain's entry is closed by; a flag of a disjunction that decides a group
    // (docs/adr/0065 §6 R4c); the tag of the arm each embedded body's variant
    // holds; and the one value the document fixes a field or a flag to
    // (docs/adr/0100 §3). The roles derive nothing else
    // ([`DERIVED_AS_ROLES_SAY`]).
    // Each field is an element the value presents, a member of a group it
    // presents, or a number the encode derives whole (docs/adr/0081 §3): the
    // roles derive a field only by a length, a count, an encoded length, a
    // variant's tag or a fixed value, each a number or a tag the plan derives
    // whole ([`NO_FIELD_UNPRESENTED`]).
    // An input the caller hands the encode is a parameter of it. One the value
    // says (docs/adr/0065 §6 R4a) is read off it: off the field gated on it
    // alone, off the group gated on it, off the body always there that says it
    // in every value or in some of its values only, off the arm of the variant
    // the value holds (§6 R4d, R4e), or off the start of the list held to it
    // (§6 R8), in the arm the value holds for a list a group holds. The roles
    // forward only an input of a body no gate decides
    // ([`FORWARD_IS_UNGATED`]), and derive a flag from a body only where the
    // body says it in every value ([`SAYS_IN_EVERY_VALUE`]).
    // A body that says it in some of its values only answers no value from the
    // others, which a parent reads off it as the body's own function answers
    // it; no gate of this codec reads it ([`FORWARD_READ_BY_NO_GATE`]).
    // The encode refuses before its first byte what a check holds a value to:
    // an input a held codec says, to what this codec hands it, and a gate it
    // cannot derive the presence from, to the field it gates; a number past
    // what holds it, or a length less a constant past the content; two
    // measures of one number that disagree; and a held codec's own refusal,
    // which a count of the writes finds first. Each refusal the totality
    // analysis names is one the encode writes (`assert_all_written`). A chain
    // walked as slots holds its named entry apart from the others, which a
    // check of each entry would not read; the Rust printer's check of each
    // entry reads the chain as a list of entries too, so neither printer
    // determines it.
    for check in &plan.input_checks {
        if let CheckSite::List { list } = &check.site {
            if plan.walks_as_slots(list) {
                forms.push(format!(
                    "field '{}': a chain of slots whose entries are held to an input has no \
                     C++ lowering",
                    list.id
                ));
            }
        }
    }
    // A value whose body or list reads to the end of the frame before another
    // read is refused where it does, each entry or body tested by the
    // `reads_to_end` of the codec it holds, and a value that ends with such a
    // read says so by its own (docs/adr/0102, amendment of 2026-12-22). The
    // test of each entry reads a chain of slots as a list of entries, which
    // misses its named entry, and the codec's own `reads_to_end` binds no
    // group, so neither is printed.
    for check in &plan.end_checks {
        if plan.roles.group_of(&check.field.id).is_some() {
            forms.push(format!(
                "field '{}': a body or a list a group holds, whose value may read to the end \
                 of the frame before another read, has no C++ lowering",
                check.field.id
            ));
        } else if check.entries && plan.walks_as_slots(check.field) {
            forms.push(format!(
                "field '{}': a chain of slots whose entries may read to the end of the frame \
                 has no C++ lowering",
                check.field.id
            ));
        }
    }
    for step in &plan.last_reads {
        let EndStep::Field { field, read } = step else {
            continue;
        };
        if plan.roles.group_of(&field.id).is_some() {
            forms.push(format!(
                "field '{}': a read to the end of the frame a group holds, which the codec's \
                 own reads_to_end reads, has no C++ lowering",
                field.id
            ));
        } else if matches!(read, EndRead::LastEntry(_)) && plan.walks_as_slots(field) {
            forms.push(format!(
                "field '{}': a chain of slots whose last entry may read to the end of the frame \
                 has no C++ lowering",
                field.id
            ));
        }
    }
    // A fixed layout has no field a gate decides ([`FIXED_LAYOUT_UNGATED`]),
    // and a field is written in its declared bits (the pieces of its word in
    // each byte, or its whole bytes, docs/adr/0095 §2), as the bytes it holds,
    // as a VLE of a width the sink writes, or as the body of the codec it
    // embeds ([`EVERY_WIDTH_WRITTEN`]). A streamed field is written always,
    // where the value holds it (an element it presents as an optional value,
    // or a member of a group it holds), or where its gate holds
    // ([`PRESENT_IS_HELD`], [`NO_LIST_DERIVED`]), which the printer tests on
    // the carriers as the encode writes them, on the inputs it is handed, on
    // the arm the value holds of a group whose gate is a chain's membership,
    // and on the entries of a chain for any other membership. A list is
    // walked entry by entry, each entry written whole, a chain setting on each
    // entry but the last the flag its entries end on, and one a gate decides
    // is walked where the value holds it. An entry says the input a chain
    // supplies from the entry before, which the list's law holds it to
    // (docs/adr/0065 §6 R8b), or is handed it, set where the entry before is
    // of the kind the bind waits for. A bare entry's chain is walked as slots,
    // the named entry where the value holds its place (R6a).
    forms
}

/// Why no arm, body or list the printer writes is handed an input nothing
/// binds, but the entries of a chain that supplies the input from the entry
/// before: the generator refuses any other such document before it prints any
/// backend (`validate_cross_codec_flag_bind`, Check 1b), which asks every input
/// a held codec takes to be bound on its import, unless every field that holds
/// the codec is a chain that supplies the input, and no arm holds it.
const UNBOUND_ARM_OR_BODY: &str = "every input a held codec takes is bound on its import, but one \
     a chain supplies from the entry before (validate_cross_codec_flag_bind, Check 1b)";

/// Why every field of a positional codec the printer writes is an element the
/// value presents, a member of a group it holds, or a number it derives whole:
/// the roles derive a field only as the length, the count or the encoded
/// length of something (`ElementId::of_reference` of a `length-field`, a
/// `count` or a `length-from`, whose targets the parser holds to integer
/// fields), as a variant's tag, or as the value its document fixes
/// (docs/adr/0100 §3); every other derivation names a flag
/// (`codec_roles::classify`). A field no derivation names is presented.
const NO_FIELD_UNPRESENTED: &str = "a field the roles do not derive is presented, and they derive \
     a field only as a number, a variant's tag or a fixed value the plan derives whole \
     (codec_roles::classify)";

/// Why an input a body forwards is read off a body the value always holds: the
/// roles forward an input only from an embed whose field has no gate
/// (`codec_roles::said_inputs`), and only an ungated list, a stated length or a
/// field a gate decides joins a group.
const FORWARD_IS_UNGATED: &str = "the roles forward an input only from an embed no gate decides \
     (codec_roles::said_inputs)";

/// Why the encode never reads an input a body forwards: the roles forward an
/// input only where no gate of the codec names it and one bind alone hands it
/// on (`codec_roles::said_inputs`), and the body that forwards it is derived
/// from it rather than checked against it, so neither a gate nor a check
/// reads it (`Said::read`); only a parent asks for it.
const FORWARD_READ_BY_NO_GATE: &str = "no gate or check of the codec reads an input a body \
     forwards (codec_roles::said_inputs), so only a parent asks for it";

/// Why a flag derived from the input a body says is read off a body that says
/// it in every value: the roles hold a body that says the input in some of its
/// values only to the flag by a check, and derive the flag only from one that
/// says it in every value (`codec_roles::classify`, the bind of an embed or an
/// arm is derived only where it is not said in part).
const SAYS_IN_EVERY_VALUE: &str = "the roles derive a flag from a body only where it says the \
     input in every value, and check the others (codec_roles::classify)";

/// Why no field of a fixed layout is gated: the plan lays out by byte only
/// codecs whose fields have no `sce:present-if` (`fields_lay_out_by_byte`),
/// and a group holds only fields a gate decides, a length stated beside them,
/// or a list that shares a count with one, none of which such a codec has.
const FIXED_LAYOUT_UNGATED: &str =
    "a fixed layout has no gated field and no group (model::fields_lay_out_by_byte)";

/// Why every field has a width the printer writes: the bit sizes are fixed,
/// tail, length-ref, embed, repeat, chain, VLE or QUIC integer, and the parser
/// makes a VLE only of `uint16`, `uint32` or `uint64` and a QUIC integer only
/// of an unsigned type (docs/adr/0198), which the sink writes whole.
const EVERY_WIDTH_WRITTEN: &str = "the parser makes a VLE only of uint16, uint32 or uint64, and a \
     QUIC integer only of an unsigned type, which the sink writes whole";

/// Why a field written where the value holds it is an element the value
/// presents as an optional value or a member of a group: the plan guards a
/// write so only where the field is presented and gated, a chain of a group's
/// memberships, or a list another shares its count with, and the last two are
/// members of their group (`encode_plan::guard`).
const PRESENT_IS_HELD: &str = "a field written where the value holds it is gated and presented, \
     or a member of its group (encode_plan::guard)";

/// Why no list is written where its gate holds: only a field derived whole is,
/// and the roles derive no list, since the targets of a `length-field`, a
/// `count` and a `length-from` are integer fields (the parser's
/// `validate_codec_length_field_refs`, `validate_codec_repeat_count_refs` and
/// `validate_codec_embed_length_from`).
const NO_LIST_DERIVED: &str = "no list is derived whole: lengths, counts and encoded lengths \
     name integer fields (the parser's length, count and length-from checks)";

/// The member of a codec's `Overrides` that sets `flag` of its carrier
/// `carrier`: the codec's own name for it, which a chain holding the codec
/// spells alike.
fn override_member(l: &LangCtx, carrier: &str, flag: &str) -> String {
    format!(
        "{}_{}",
        l.codec_field_id(carrier),
        filters::to_snake_case(flag.to_string())
    )
}

/// Why the C++ backend refuses the codec a value holds as `alias`, or `None`
/// where it prints it, so its namespace has the encode over any source of it
/// (`Wire`). The import says why ([`ImportContext::cpp_unlowered`]), read as
/// the codec is generated, its own imports resolved; an import not read as C++
/// generates it says nothing of the codec, and is refused for that.
fn held_refused(imports: &[ImportContext], alias: &str) -> Option<String> {
    match imports.iter().find(|import| import.alias == alias) {
        Some(import) if import.printed.is_some() => None,
        Some(import) => Some(
            import
                .cpp_unlowered
                .clone()
                .unwrap_or_else(|| "it was not read as the C++ backend generates it".to_string()),
        ),
        None => Some("it is not imported".to_string()),
    }
}

/// What a C++ value has no type for: `id`, a float or a bool of the type `ty`.
fn untyped_scalar(id: &str, ty: &SceType) -> String {
    format!(
        "field '{id}': a `{}` field has no C++ type yet",
        ty.as_attr()
    )
}

/// What of `id`, a body or a list of entries the value presents alone or a
/// group of it holds, the printer does not print: one of a codec the C++
/// backend refuses.
///
/// A body is encoded over a source of its codec, which a codec the printer
/// prints has; it is written whole, every input it takes handed by what the
/// parent binds to it. A list of entries is held to its bound, `kUnbounded`
/// where the protocol states none (docs/adr/0077 §7), and walked entry by
/// entry, each written by its codec's encode over the source the list holds it
/// as. One whose entries say the inputs it hands them is held to its law
/// (docs/adr/0065 §6 R8), an entry that says an input in some of its values
/// only agreeing with any state of it from the others (R8b).
fn held_codec_forms(imports: &[ImportContext], id: &str, value: &Value<'_>) -> Vec<String> {
    let mut forms = Vec::new();
    match value {
        Value::Body { codec } => {
            // Every input it is handed is bound on its import
            // ([`UNBOUND_ARM_OR_BODY`]).
            if let Some(why) = held_refused(imports, codec) {
                forms.push(format!(
                    "field '{id}': a body of `{codec}`, a codec the C++ backend refuses ({why})"
                ));
            }
        }
        Value::List { codec, .. } => {
            // An input its entries are handed that the import binds nothing to
            // is one the chain supplies from the entry before
            // ([`UNBOUND_ARM_OR_BODY`]), which the walk hands each entry.
            if let Some(why) = held_refused(imports, codec) {
                forms.push(format!(
                    "field '{id}': a list of `{codec}`, a codec the C++ backend refuses ({why})"
                ));
            }
        }
        Value::Scalar(_) | Value::Bytes(_) | Value::Text(_) => {}
    }
    forms
}

/// The C++ class of the codec a value holds as `alias`, and the namespace that
/// holds its `Wire` and its traits: a generated codec's class is named as its
/// namespace is (`::SCE::Generated::X::X`).
fn held_codec<'i>(imports: &'i [ImportContext], alias: &str) -> (&'i str, &'i str) {
    let import = imports
        .iter()
        .find(|import| import.alias == alias)
        .expect("`unlowered` refuses a body of a codec not imported");
    let class = import.member_type.as_str();
    let namespace = class
        .rsplit_once("::")
        .map(|(namespace, _)| namespace)
        .expect("a generated C++ codec's class is named in its namespace");
    (class, namespace)
}

/// The statements that or into `local` the tag of the arm a source of a variant
/// codec holds, the source read as `source` through the readers of that codec's
/// namespace `namespace`: the tag `arms` gives each arm, and where the codec has
/// a catch-all (`catch_all`), the tag it holds: the bits of `mask` that a
/// carrier's flag takes, or, with none, the tag whole, which is what names the
/// arm. An arm the codec compiles under a build feature is a case of the build
/// that has it. Each line starts with `indent`. What an embed's body, an arm's
/// body and a default arm's pair (docs/adr/0100 §1.2) are read by alike.
fn body_arm_switch(
    local: &str,
    source: &str,
    namespace: &str,
    arms: &[TagArm],
    catch_all: bool,
    mask: Option<u64>,
    indent: &str,
) -> String {
    // The body's alternatives in every build: its arms, an arm a build feature
    // decides only where its macro is 1, then the catch-all, which every build
    // holds.
    let alternatives = Alternatives::of(
        arms.iter()
            .map(|arm| arm.feature.as_deref())
            .chain(catch_all.then_some(None)),
    );
    let mut cases = String::new();
    for (i, arm) in arms.iter().enumerate() {
        let index = alternatives.index(i);
        cases.push_str(&alternatives.guarded(
            i,
            &format!(
                "{indent}    case {index}: {local} |= 0x{:X}ull; break;\n",
                arm.tag
            ),
        ));
    }
    if catch_all {
        let index = alternatives.index(arms.len());
        let taken = mask.map_or(String::new(), |mask| format!(" & 0x{mask:X}ull"));
        cases.push_str(&format!(
            "{indent}    case {index}: {local} |= static_cast<std::uint64_t>(std::get_if<{index}>(&_v)->tag){taken}; break;\n"
        ));
    }
    format!(
        "{indent}const auto& _v = {namespace}::source::body({source});\n\
         {indent}switch (_v.index()) {{\n\
         {cases}\
         {indent}    default: break;\n\
         {indent}}}\n"
    )
}

/// How the arms of a codec's own variant fill a flag of its carrier their
/// bodies are dispatched on outside the tag ([`arm_dispatch_switch`]).
struct ArmDispatchSwitch {
    /// The statements that fill the flag's local.
    switch: String,
    /// The local that says whether the value holds an arm that fills it,
    /// where some arm does not; `None` where every arm does.
    held: Option<String>,
}

/// The statements by which the arms of the codec `plan`'s own variant whose
/// import dispatches the flag `flag` of `carrier` outside the tag fill
/// `local` (docs/adr/0100 §1.2, `DispatchBits::Derived`): the tag of the arm
/// the body of the arm the value holds holds, masked to the flag's bits, or
/// whole where the encode refuses one past them, read as an embed's body is
/// read ([`body_arm_switch`]). Where the value holds an
/// arm that does not dispatch the flag, nothing says it, and the carrier keeps
/// the bits the value presents, as for a gated embed that is absent. `None`
/// where no arm dispatches the flag.
fn arm_dispatch_switch(
    plan: &EncodePlan<'_>,
    imports: &[ImportContext],
    variant: Option<&VariantPart>,
    carrier: &str,
    flag: &str,
    local: &str,
) -> Option<ArmDispatchSwitch> {
    let sites: Vec<&ArmDispatch<'_>> = plan
        .arm_dispatches
        .iter()
        .filter(|d| d.carrier.id == carrier && d.flag.name == flag)
        .filter(|d| d.bits == DispatchBits::Derived)
        .collect();
    if sites.is_empty() {
        return None;
    }
    let variant = variant.expect("a dispatch at an arm is at an arm of the codec's variant");
    let site_of = |tag: Option<u64>| {
        sites.iter().find(|d| match &d.site {
            UseSite::Arm { tag: at } => tag == Some(*at),
            UseSite::Default => tag.is_none(),
            UseSite::Embed { .. } => false,
        })
    };
    let every = plan.arms.iter().all(|arm| site_of(arm.tag).is_some());
    let held = format!("{local}_said");
    let mark = if every {
        String::new()
    } else {
        format!("                {held} = true;\n")
    };
    let mut cases = String::new();
    for (i, arm) in plan.arms.iter().enumerate() {
        let Some(site) = site_of(arm.tag) else {
            continue;
        };
        let (_, namespace) = held_codec(imports, &site.codec);
        let read = body_arm_switch(
            local,
            &variant.arm_body(i, "_r_body"),
            namespace,
            &site.arms,
            site.catch_all,
            site.held_mask(),
            "                ",
        );
        cases.push_str(&variant.guarded(
            i,
            &format!(
                "            case {}: {{\n{read}{mark}                break;\n            }}\n",
                variant.index(i)
            ),
        ));
    }
    let mut switch = String::new();
    if !every {
        switch.push_str(&format!("        bool {held} = false;\n"));
    }
    switch.push_str(&format!(
        "        switch (_r_body.index()) {{\n\
         {cases}\
         \x20           default: break;\n\
         \x20       }}\n"
    ));
    Some(ArmDispatchSwitch {
        switch,
        held: (!every).then_some(held),
    })
}

/// The name of the class template the default arm of the codec `struct_name`
/// is, where it holds its tag and its body as one checked pair
/// ([`default_pair`]).
pub(super) fn default_pair_type(struct_name: &str) -> String {
    format!("{struct_name}DefaultArm")
}

/// The default arm of the codec `plan`, named `struct_name` in C++, whose tag
/// is of the type `tag_ty`, where a dispatch at it lies inside the variant's
/// tag (`DispatchBits::Held`, docs/adr/0100 §1.2): its value is the pair of its
/// tag and its body, a refinement (docs/adr/0081 §2, a class template) made by
/// one checked function, `make`, which refuses a tag the default arm does not
/// hold (an arm's, or one that sets a bit the tag leaves out) and a body whose
/// arm is not the one the bits of the tag name: the tag of the body's arm is
/// compared whole, since a catch-all that holds a tag past those bits is not
/// the arm they name. The codec's decode, which reads a tag no arm names with
/// the bits the tag leaves out cleared and decodes the body under the bits it
/// names, makes the pair it read. Answered as the class template's
/// text, which the header declares before the variant, and the type of the
/// variant's alternative, the pair of a value of the body's codec. `None` where
/// the default arm holds its tag beside a body it is not checked against.
pub(super) fn default_pair(
    plan: &EncodePlan<'_>,
    imports: &[ImportContext],
    struct_name: &str,
    tag_ty: &str,
) -> Option<(String, String)> {
    let dispatch = super::rust_source::held_default(plan)?;
    let tag = plan.tag.as_ref()?;
    let (body_class, namespace) = held_codec(imports, &dispatch.codec);
    let pair = default_pair_type(struct_name);
    let flag = dispatch.flag;
    let mask = crate::forge::codec_constraints::flag_bits(0, flag.width);
    let named = if flag.bit == 0 {
        format!("(static_cast<std::uint64_t>(tag) & 0x{mask:X}ull)")
    } else {
        format!(
            "((static_cast<std::uint64_t>(tag) >> {}) & 0x{mask:X}ull)",
            flag.bit
        )
    };
    // A tag that sets a bit the tag leaves out, or one an arm names, is no
    // tag the default arm holds (docs/adr/0065 §6 R3, docs/adr/0100 §1.1).
    let mut refused = String::new();
    let except = tag.excepted_bits();
    if except != 0 {
        refused.push_str(&format!(
            "        if ((static_cast<std::uint64_t>(tag) & 0x{except:X}ull) != 0) return std::nullopt;\n"
        ));
    }
    let arms: std::collections::BTreeSet<u64> = tag.named.iter().copied().collect();
    if !arms.is_empty() {
        let cases: String = arms
            .iter()
            .map(|value| format!("            case 0x{value:X}:\n"))
            .collect();
        refused.push_str(&format!(
            "        switch (tag) {{\n\
             {cases}\
             \x20               return std::nullopt;\n\
             \x20           default:\n\
             \x20               break;\n\
             \x20       }}\n"
        ));
    }
    let body_arm = body_arm_switch(
        "_named",
        "body",
        namespace,
        &dispatch.arms,
        dispatch.catch_all,
        None,
        "            ",
    );
    let class = format!(
        "/// The default arm of `{struct_name}`: a tag no arm names and the body it\n\
         /// holds, whose arm is chosen by the bits of `{carrier}.{flag_name}` inside the\n\
         /// tag (docs/adr/0100 §1.2). A pair is made by `make`, which refuses a tag\n\
         /// the default arm does not hold and a body whose arm is not the one those\n\
         /// bits name, so no value holds a tag and a body that disagree.\n\
         template <class B>\n\
         class {pair} {{\n\
         public:\n\
         \x20   /// `tag` and `body` as the default arm's value, or `std::nullopt` where an\n\
         \x20   /// arm names `tag`, it sets a bit the tag leaves out, or the arm `body`\n\
         \x20   /// holds is not the one the bits of `tag` name.\n\
         \x20   [[nodiscard]] static std::optional<{pair}> make({tag_ty} tag, B body) {{\n\
         {refused}\
         \x20       std::uint64_t _named = 0;\n\
         \x20       {{\n\
         {body_arm}\
         \x20       }}\n\
         \x20       if (_named != {named}) return std::nullopt;\n\
         \x20       return {pair}(tag, std::move(body));\n\
         \x20   }}\n\n\
         \x20   /// The tag the arm holds.\n\
         \x20   [[nodiscard]] {tag_ty} tag() const noexcept {{ return tag_; }}\n\
         \x20   /// The body the arm holds.\n\
         \x20   [[nodiscard]] const B& body() const noexcept {{ return body_; }}\n\n\
         private:\n\
         \x20   // The codec's decode makes the pair it read: a tag no arm names,\n\
         \x20   // read with the bits the tag leaves out cleared, and the body decoded\n\
         \x20   // under the bits it names.\n\
         \x20   friend struct {struct_name};\n\n\
         \x20   {pair}({tag_ty} tag, B body) : tag_(tag), body_(std::move(body)) {{}}\n\n\
         \x20   {tag_ty} tag_;\n\
         \x20   B body_;\n\
         }};",
        carrier = dispatch.carrier.id,
        flag_name = flag.name,
    );
    Some((class, format!("{pair}<{body_class}>")))
}

/// Why a length the wire holds less a constant is never past its content: a
/// length-ref field's bound takes its fewest bytes from that constant
/// (`LengthBound::of`, `min = arith`), so its type holds at least the bytes
/// the wire takes off (`codec_totality::held_to_offset`, docs/adr/0077 §3),
/// and the analysis names no refusal at the content.
const LESS_IS_HELD: &str = "a length-ref's bound holds at least the bytes its length-arith takes \
     off (LengthBound::of), so the length is never negative";

/// Why the fields a presence flag says are there together: the roles derive a
/// flag's presence from every field gated on that one-bit flag alone, and such
/// fields, two or more, are the two sides of one group of that flag
/// (`codec_roles::gate_groups`), since a flag the roles derive is no atom of a
/// group of a chain's memberships, and a field on it joins no other group. The
/// analysis names no refusal for them either.
const PRESENCE_TOGETHER: &str = "two or more fields gated on one flag alone are the sides of one \
     group of it, so they are there together (codec_roles::gate_groups)";

/// Why the roles derive only what the printer derives: a presence, a parent's
/// tag, a disjunction's flag, a chain's end flag and an input a held codec
/// says are derived into a flag of a carrier, a length, a count and an encoded
/// length into the field or the flag their declaration names, a variant's
/// tag into its field or flag, and the value a document fixes into the field
/// or the flag that states it (docs/adr/0100 §3); nothing is derived into the
/// variant (`codec_roles::classify`).
const DERIVED_AS_ROLES_SAY: &str = "the roles derive flags, numbers, tags and fixed values into a \
     field or a flag, and nothing into the variant (codec_roles::classify)";

/// Why an encoded length is held in a field: `length-from` names a sibling
/// field by its id, and the parser refuses one that names no field declared
/// before the embed (`validate_codec_embed_length_from`), so it names no flag.
const ENCODED_INTO_FIELD: &str = "length-from names a field declared before the embed, never a \
     flag (validate_codec_embed_length_from)";

/// Why a number goes into an element of its own kind: the plan derives into a
/// field what the roles derive into a field, and into a flag what they derive
/// into a flag (`encode_plan::number`).
const NUMBER_INTO_ITS_KIND: &str =
    "a number derived into a field goes into the field, and into a flag into the flag";

/// Whether the plan derives the field `id` whole, as a number, as the tag of
/// the arm the value holds or as the one value the document fixes it to
/// (docs/adr/0100 §3), which the value does not present: the encode computes
/// it as the local `_d_<id>`, and the decode reads it, holds a fixed one to
/// its value, and drops it.
fn derived_number(plan: &EncodePlan<'_>, id: &str) -> bool {
    plan.derivations.iter().any(|derived| {
        matches!(&derived.element, ElementId::Field(element) if element == id)
            && matches!(
                derived.by,
                Derive::Number(_) | Derive::VariantTag | Derive::Fixed { .. }
            )
    })
}

/// The field a number the plan derives into a field of the codec's own goes
/// into: the field of a length, a count or an encoded length, or of the tag of
/// the arm the value holds; `None` for anything else the plan derives.
fn number_field<'m>(plan: &EncodePlan<'m>, derived: &Derived<'m>) -> Option<&'m CodecField> {
    let ElementId::Field(id) = &derived.element else {
        return None;
    };
    match &derived.by {
        Derive::Number(Number {
            into: NumberInto::Field { field, .. },
            ..
        }) => Some(*field),
        Derive::VariantTag => plan.model.fields.iter().find(|f| f.id == *id),
        _ => None,
    }
}

/// Whether the bits `width` wide at `bit` of `carrier` go onto the wire as the
/// value presents them: the carrier is an element the value presents alone and
/// always, holding no number the encode derives, and no flag the encode derives
/// or a parent sets lies in the bits. A flag of the carrier the encode derives
/// that the carrier does not declare is taken to lie in them.
fn carrier_bits_presented(
    plan: &EncodePlan<'_>,
    carrier: &CodecField,
    bit: u32,
    width: u32,
) -> bool {
    let alone = plan
        .elements
        .iter()
        .any(|e| e.field.id == carrier.id && !e.presence.optional());
    let lies_in = |name: &str| match carrier.flags.iter().find(|d| d.name == name) {
        Some(def) => def.bit < bit + width && bit < def.bit + def.width,
        None => true,
    };
    let derived = plan.derivations.iter().any(|d| {
        matches!(&d.element, ElementId::Flag { field, flag } if *field == carrier.id && lies_in(flag))
    });
    let overridden = plan
        .overridable
        .iter()
        .any(|(c, def)| c.id == carrier.id && lies_in(&def.name));
    alone && !derived_number(plan, &carrier.id) && !derived && !overridden
}

/// Whether a source of the codec `plan` says all of what `measure` measures,
/// so that a read of the source answers it as the encode derives it: the bytes
/// of a byte string or a text, the entries of a list, or the encoded length of
/// a body each of whose inputs the codec hands it from bits of a carrier that
/// go onto the wire as the value presents them ([`carrier_bits_presented`]).
/// A body handed an input the encode is handed, or one the value says, is
/// counted with what the source alone does not say.
fn source_says(plan: &EncodePlan<'_>, measure: &Measure<'_>) -> bool {
    match &measure.of {
        Measured::Bytes { .. } | Measured::Entries { .. } => true,
        Measured::Encoded { codec, .. } => {
            plan.handed
                .get(*codec)
                .into_iter()
                .flatten()
                .all(|handed| match &handed.from {
                    Some(HandedFrom::Carrier {
                        carrier,
                        bit,
                        width,
                    }) => carrier_bits_presented(plan, carrier, *bit, *width),
                    _ => false,
                })
        }
        _ => false,
    }
}

/// Each number the encode of `plan` derives into a field that a read of any
/// source answers as the encode derives it ([`wire_function`]), each field
/// once, in the order of the derivations: a length, a count or an encoded
/// length whose every measure a source says ([`source_says`]), and the tag of
/// the arm the value holds. The value holds no field for any of them
/// (docs/adr/0081 §3), so a reader of a value reads the number its frame
/// carries through this.
fn answered_numbers<'p, 'm>(plan: &'p EncodePlan<'m>) -> Vec<&'p Derived<'m>> {
    let mut seen: Vec<&'m str> = Vec::new();
    let mut out = Vec::new();
    for derived in &plan.derivations {
        let Some(field) = number_field(plan, derived) else {
            continue;
        };
        let answered = match &derived.by {
            Derive::Number(number) => number.measures.iter().all(|m| source_says(plan, m)),
            _ => true,
        };
        if answered && !seen.contains(&field.id.as_str()) {
            seen.push(field.id.as_str());
            out.push(derived);
        }
    }
    out
}

/// The name of the function of a printed codec's namespace that answers the
/// number its encode derives into the field `id`, read off any source
/// ([`wire_function`]): `wire_` and the field's accessor name. A length the
/// value states while its content is absent is presented by the accessor of
/// the field's own name, so the number the frame carries is a function of
/// another name.
fn wire_name(l: &LangCtx, id: &str) -> String {
    format!("wire_{}", l.codec_field_id(id))
}

/// The function of the codec's namespace that answers the number `derived`
/// goes into a field as, read off any source of the codec `struct_name` as
/// its encode derives it (docs/adr/0081 §3), one of [`answered_numbers`]: each
/// element and group that holds what the number measures is read as the
/// encode reads it, and the number combined from the measures there as the
/// encode combines them. Where nothing it measures is there, it is zero, what
/// the value states, or what the group that holds the field holds on that
/// side; where the field is gated beside its content, the function answers
/// none. A value the encode refuses, whose measures disagree, is answered by
/// its first measure there.
fn wire_function<'m, 'p>(
    plan: &EncodePlan<'m>,
    l: &LangCtx,
    elements: &[Presented<'p>],
    groups: &[GroupPart<'p>],
    variant: Option<&VariantPart>,
    struct_name: &str,
    derived: &Derived<'m>,
) -> String {
    let field = number_field(plan, derived).expect("an answered number goes into a field");
    let element = |f: &CodecField| {
        elements
            .iter()
            .chain(groups.iter().flat_map(|g| g.members.iter()))
            .find(|e| e.field.id == f.id)
    };
    // The fields read off the source: what the number measures, and, where
    // nothing it measures is there and the field holds what the value states
    // or what its group holds, the field itself.
    let mut held: Vec<&CodecField> = Vec::new();
    let mut body = String::new();
    let (size, present, absent) = match &derived.by {
        Derive::Number(number) => {
            let NumberInto::Field { absent, .. } = &number.into else {
                unreachable!("{}", NUMBER_INTO_ITS_KIND);
            };
            if matches!(absent, Absent::Stated | Absent::Group) {
                held.push(field);
            }
            let mut counts = String::new();
            let mut measured: Vec<MeasureText> = Vec::new();
            for measure in &number.measures {
                match &measure.of {
                    Measured::Encoded {
                        body: counted,
                        codec,
                        ..
                    } => {
                        held.push(*counted);
                        let presented = element(counted)
                            .expect("an encoded length measures a body the value presents");
                        measured.push(encoded_measure(
                            presented,
                            &handed_off_source(plan, l, codec),
                            false,
                            measure,
                            &mut counts,
                        ));
                    }
                    Measured::Bytes { field: content, .. }
                    | Measured::Entries { list: content } => {
                        held.push(*content);
                        let (size, present) = content_measure(l, element, measure)
                            .expect("a measure of bytes or of entries is of content");
                        measured.push(MeasureText {
                            size,
                            present,
                            gated: measure.gated,
                        });
                    }
                    _ => unreachable!("an answered number measures what a source says"),
                }
            }
            let (size, present) = combine(plan, l, &derived.element, &measured, false, &mut counts);
            // Each element and group is read before anything is counted.
            let mut bound: Vec<&str> = Vec::new();
            for f in &held {
                if let Some(e) = elements.iter().find(|e| e.field.id == f.id) {
                    if !bound.contains(&e.name.as_str()) {
                        bound.push(e.name.as_str());
                        body.push_str(&e.read_once());
                    }
                } else if let Some(g) = groups.iter().find(|g| g.member(&f.id).is_some()) {
                    if !bound.contains(&g.name.as_str()) {
                        bound.push(g.name.as_str());
                        body.push_str(&g.bind_members());
                    }
                }
            }
            body.push_str(&counts);
            (size, present, *absent)
        }
        Derive::VariantTag => {
            let variant = variant.expect("a variant's tag is derived only where the codec has one");
            body.push_str("        const auto& _r_body = source::body(src);\n");
            body.push_str(&variant.tag_switch());
            ("_t_body".to_string(), None, Absent::Never)
        }
        _ => unreachable!("an answered number is a number or a variant's tag"),
    };
    if body.is_empty() {
        body.push_str("        (void)src;\n");
    }
    let ty = l.type_name(&field.sce_type);
    let name = l.codec_field_id(&field.id);
    let number = format!("static_cast<{ty}>({size})");
    let (returned, answer, absent_said) = match (present, absent) {
        (None, Absent::Zero) => (
            format!("std::optional<{ty}>"),
            format!("        return {number};\n"),
            ", and none where the content it is gated beside is absent",
        ),
        (None, _) => (ty.to_string(), format!("        return {number};\n"), ""),
        (Some(there), Absent::Zero) => (
            format!("std::optional<{ty}>"),
            format!(
                "        if (!({there})) {{\n\
                 \x20           return std::nullopt;\n\
                 \x20       }}\n\
                 \x20       return {number};\n"
            ),
            ", and none where the content it is gated beside is absent",
        ),
        (Some(there), Absent::Never) => (
            ty.to_string(),
            format!("        return ({there}) ? {number} : {ty}{{0}};\n"),
            ", zero where nothing it measures is there",
        ),
        (Some(there), Absent::Stated | Absent::Group) => (
            ty.to_string(),
            format!("        return ({there}) ? {number} : _e_{name}.value_or({ty}{{0}});\n"),
            ", and what the value holds of the field where nothing it measures is there",
        ),
    };
    body.push_str(&answer);
    // The statements are written as the encode's are, inside `Wire`; a
    // function of the namespace holds them one level out.
    let mut dedented = String::new();
    for line in body.lines() {
        dedented.push_str(line.strip_prefix("    ").unwrap_or(line));
        dedented.push('\n');
    }
    let body = dedented;
    format!(
        "/// The `{id}` the frame of a source of `{struct_name}` carries, which its encode\n\
         /// derives from what it measures and no value holds (docs/adr/0081 §3){absent_said}.\n\
         template <class S>\n\
         [[nodiscard]] {returned} {function}(const S& src) noexcept(is_nothrow_source<S>::value) {{\n\
         \x20   static_assert(is_source<S>::value, \"S presents every element of {struct_name}\");\n\
         {body}\
         }}\n\n",
        id = field.id,
        function = wire_name(l, &field.id)
    )
}

/// What the body of the codec imported as `alias` is handed for each input
/// it takes, as the trailing arguments of its encode, read off the source
/// `src`: the bits of a carrier the value presents, which go onto the wire as
/// it presents them ([`source_says`]).
fn handed_off_source(plan: &EncodePlan<'_>, l: &LangCtx, alias: &str) -> String {
    plan.handed
        .get(alias)
        .into_iter()
        .flatten()
        .map(|handed| match &handed.from {
            Some(HandedFrom::Carrier {
                carrier,
                bit,
                width,
            }) => {
                let mask = flag_bits(0, *width);
                let read = l.codec_carrier_expr(
                    &carrier.sce_type,
                    &format!("source::{}(src)", l.codec_field_id(&carrier.id)),
                );
                format!(
                    ", static_cast<std::uint8_t>((static_cast<std::uint64_t>({read}) >> {bit}) & 0x{mask:X}ull)"
                )
            }
            _ => unreachable!("an answered number's body is handed bits of a carrier alone"),
        })
        .collect()
}

/// The local a rebuild holds the value assigned to a byte string or a text
/// in, which the bounded value made of it views ([`PrintedRebuild::made`]).
pub(crate) const CPP_REBUILT_VALUE: &str = "_sce_value";

/// The local a rebuild reads the bounded value it made of the value assigned
/// from ([`PrintedRebuild::made`]), an optional the call leaves empty where it
/// refuses.
pub(crate) const CPP_REBUILT_ELEMENT: &str = "_sce_made";

/// What a reader in another document knows of the codec `plan`, which the C++
/// backend prints ([`unlowered`] answers `None` for it), in the shape every
/// printer gives it (docs/adr/0081 step 4): what its constructor takes, in its
/// order, each element by its accessor, and each number its encode derives
/// into a field by the function of its namespace that answers it
/// ([`wire_function`]), answered to a reader where a source says all of what
/// it measures ([`source_says`]). A procedure and a validator that hold a
/// value of the codec read it and make it again through this
/// ([`cpp_read`], [`cpp_rebuilt`]), so neither
/// spells a printed codec's interface of its own. A CBOR or a content-line
/// codec presents no field of the codec's own a reader names as a record's, so
/// it is known by nothing.
pub(crate) fn printed_codec(plan: &CodecPlan<'_>) -> PrintedCodec {
    let CodecPlan::Positional(plan) = plan else {
        return PrintedCodec::default();
    };
    let l = LangCtx::new(crate::generator::Language::Cpp, &[]);
    let mut parts: Vec<PrintedPart> = declared_parts(plan)
        .into_iter()
        .map(|part| match part {
            Part::Element(index) => {
                let element = &plan.elements[index];
                PrintedPart::Element {
                    id: element.field.id.clone(),
                    accessor: l.codec_field_id(&element.field.id),
                    made: PrintedMade::of(&element.value, element.presence.optional()),
                }
            }
            Part::Group(index) => PrintedPart::Whole {
                accessor: super::rust_source::group_accessor(&plan.groups()[index]),
            },
        })
        .collect();
    // The arm a variant holds comes last, after the fields before it.
    if plan.model.variant.is_some() {
        parts.push(PrintedPart::Whole {
            accessor: "body".to_string(),
        });
    }
    let answered: Vec<&str> = answered_numbers(plan)
        .into_iter()
        .filter_map(|derived| number_field(plan, derived))
        .map(|field| field.id.as_str())
        .collect();
    let mut numbers: Vec<DerivedNumber> = Vec::new();
    for derived in &plan.derivations {
        let Some(field) = number_field(plan, derived) else {
            continue;
        };
        if numbers.iter().any(|number| number.id == field.id) {
            continue;
        }
        numbers.push(DerivedNumber {
            id: field.id.clone(),
            by: wire_name(&l, &field.id),
            answered: answered.contains(&field.id.as_str()),
        });
    }
    PrintedCodec { parts, numbers }
}

/// The C++ read of the field `id` of the value `held` of `codec`, whose codec's
/// namespace is `namespace`: a number the encode derives by the function
/// of the namespace that derives it as the encode does, since the value
/// holds no field for it (docs/adr/0081 §3), and a length the value states
/// while its content is absent as the number the frame carries, which that
/// function answers too; an element by its accessor. `None` where a reader
/// may not name the field ([`PrintedCodec::reads`]).
pub(crate) fn cpp_read(
    codec: &PrintedCodec,
    held: &str,
    namespace: &str,
    id: &str,
) -> Option<String> {
    Some(match codec.reading(id)? {
        Reading::Number(function) => format!("{namespace}::{function}({held})"),
        Reading::Element { accessor, .. } => format!("{held}.{accessor}()"),
    })
}

/// The C++ rebuild of the value `held` of `codec`, made by the constructor of
/// `class`, with the element `element` assigned `value` and everything
/// else the constructor takes read by its accessor
/// ([`PrintedCodec::rebuilt_by`]). A byte string or a text is made into
/// its bounded value by `make` of the type the accessor presents it as,
/// which refuses one past its bound or a text that is not UTF-8
/// ([`PrintedRebuild::made`]); one a gate decides, by `make` of the type
/// its optional holds. Any other element is handed as the expression gives
/// it, which the parenthesised call converts as the assignment it replaces
/// did.
pub(crate) fn cpp_rebuilt(
    codec: &PrintedCodec,
    held: &str,
    class: &str,
    element: &str,
    value: &str,
) -> Result<PrintedRebuild, String> {
    codec.rebuilt_by(held, class, element, value, |accessor, _, optional| {
        let presented = format!("std::decay_t<decltype({held}.{accessor}())>");
        // The optional `make` answers is the optional type the
        // constructor takes, holding a value once it is tested.
        if optional {
            (
                format!("{presented}::value_type::make({CPP_REBUILT_VALUE})"),
                CPP_REBUILT_ELEMENT.to_string(),
            )
        } else {
            (
                format!("{presented}::make({CPP_REBUILT_VALUE})"),
                format!("*{CPP_REBUILT_ELEMENT}"),
            )
        }
    })
}

/// The text the C++ printer gives the codec's header.
pub(super) struct CppSource {
    /// Before the value's class: the readers of each element, the trait a
    /// source satisfies, and the encode over any source (`Wire`).
    pub(super) before: String,
    /// Inside the class, where the public members were: the constructor and
    /// an accessor for each element.
    pub(super) members: String,
    /// At the end of the class: the elements it holds.
    pub(super) private: String,
    /// In the decode, once each field is read into a local of its name: the
    /// statements that make the value `_decoded` from them, refusing a byte
    /// string outside its bound as the cursor's `LengthOutOfRange`.
    pub(super) decoded: String,
    /// The value of the codec that borrows the byte string its decode reads,
    /// where the codec has one to lend ([`CodecModel::c11_lent_bytes`]).
    pub(super) borrowed: Option<CppBorrowed>,
}

/// The value of a codec that owns no bytes (docs/adr/0233, D9 step 2): the
/// elements of the codec's value, presented by the same accessors, but the byte
/// string its decode lends ([`CodecModel::c11_lent_bytes`]) is held as the
/// view of the bytes it was decoded from, where they lie, and is no copy. It is
/// good for as long as those bytes stand, and is read, neither kept nor
/// encoded: the codec's own value is the one that owns its bytes. A link whose
/// row decodes by the codec hands such a value on where its frame lies in a
/// slot of its receive pool, which a machine lends on as the slot.
pub(super) struct CppBorrowed {
    /// Its name, in the codec's namespace ([`borrowed_type`]).
    pub(super) name: String,
    /// Inside its class: its constructors and an accessor for each element.
    pub(super) members: String,
    /// At the end of its class: the elements it holds, the byte string as the
    /// view.
    pub(super) private: String,
    /// In its decode, once each field is read into a local of its name, the
    /// byte string as the view of the frame: the statements that make it
    /// `_decoded`, as [`CppSource::decoded`] makes the codec's value.
    pub(super) decoded: String,
}

/// The name of the value of the C++ codec whose value is `value` that borrows
/// the byte string its decode reads ([`CppBorrowed`]): beside the codec's
/// value, in its namespace, so a qualified name of the value is one of it with
/// the suffix.
pub(crate) fn borrowed_type(value: &str) -> String {
    format!("{value}Borrowed")
}

/// The name the value's class holds the element `id` under.
pub(super) fn member(id: &str) -> String {
    format!("{id}_")
}

/// Where an input the value says is read: in the encode, off the elements it
/// read once (`_e_<field>`, `_r_<body>`), or in the input's own function a
/// parent calls, off the source it is handed.
#[derive(Clone, Copy)]
enum Read {
    Encode,
    Source,
}

/// The `std::uint8_t` the input `input` that the value says holds
/// (docs/adr/0065 §6 R4a): set exactly when the field gated on it alone is
/// present (absent, for a field gated on its clear state), or what the body
/// that forwards it says, read through that body's codec. [`unlowered`] refuses
/// every other way a value says one. An input the arms of the variant say is
/// read off `_r_body`, the body as the value holds it, which the encode and the
/// input's own function bind before they read it; one the start of a list a
/// group holds says, off the arm the value holds, which the input's own
/// function reads off the group it binds as `_r_<group>`.
fn said_input(
    plan: &EncodePlan<'_>,
    imports: &[ImportContext],
    elements: &[Presented<'_>],
    groups: &[GroupPart<'_>],
    variant: Option<&VariantPart>,
    input: &str,
    at: Read,
) -> String {
    let element = |id: &str| {
        elements
            .iter()
            .find(|e| e.field.id == id)
            .expect("an input the value says is said by an element it presents")
    };
    match &plan.roles.inputs[input] {
        InputSource::Gate { field, when_clear } => {
            let e = element(field);
            let present = match at {
                Read::Encode => format!("{}.has_value()", e.local()),
                Read::Source => e.source_has_value(),
            };
            let (set, clear) = if *when_clear { (0, 1) } else { (1, 0) };
            format!("static_cast<std::uint8_t>({present} ? {set} : {clear})")
        }
        // What the body says, as its codec's own function answers it: an
        // optional value where the body says it in some of its values only,
        // which the input's own function then answers too.
        InputSource::Forward {
            embed,
            input,
            partly,
            ..
        } => {
            let e = element(embed);
            if e.optional {
                unreachable!("{}", FORWARD_IS_UNGATED);
            }
            if *partly && matches!(at, Read::Encode) {
                unreachable!("`{input}`: {}", FORWARD_READ_BY_NO_GATE);
            }
            let held = e
                .body
                .as_ref()
                .expect("an input forwarded from a body is said by a body");
            let body = match at {
                Read::Encode => format!("_r_{}", e.name),
                Read::Source => format!("source::{}(src)", e.name),
            };
            format!(
                "{}::input_{}({body})",
                held.namespace,
                filters::to_snake_case(input.clone())
            )
        }
        // The value the arm of the group gated on it that the value holds
        // gives it, or the one it has while the value holds no arm.
        InputSource::Group => {
            let gate = GateVar::Input(input.to_string());
            let group = groups
                .iter()
                .find(|g| g.group.gates.contains(&gate))
                .expect("an input a group says has its group");
            let held = match at {
                Read::Encode => format!("_r_{}", group.name),
                Read::Source => format!("source::{}(src)", group.name),
            };
            group.gate_value(&gate, &held)
        }
        // The start of the list held to a law that every entry of says
        // (docs/adr/0065 §6 R8). A list a gate leaves out says nothing: the
        // encode reads it as clear, and a source answers no value.
        InputSource::List {
            list,
            input: entry_input,
            partly,
            ..
        } => {
            let laws = super::rust_source::list_laws(&plan.roles, list);
            let start = |lawful: &str| {
                let start = format!("{lawful}.start()");
                if laws.len() == 1 {
                    format!("static_cast<std::uint8_t>({start})")
                } else {
                    let at = laws
                        .iter()
                        .position(|law| law.binder.input == *entry_input)
                        .expect("the list holds the input by its law");
                    format!("static_cast<std::uint8_t>(std::get<{at}>({start}))")
                }
            };
            // A list a group holds is read off the arm the value holds that
            // holds it (docs/adr/0065 §6 R4b): in the encode, off what it kept
            // of the arm (`_r_<list>`); in the input's own function, off the
            // group it binds (`_r_<group>`). It says nothing where the value
            // holds another arm or none.
            if let Some((group, member)) = groups
                .iter()
                .find_map(|g| g.member(list).map(|member| (g, member)))
            {
                let kept = member.local();
                return match (at, partly) {
                    (Read::Encode, false) => start(&format!("(*{kept})")),
                    (Read::Encode, true) => format!(
                        "({kept}.has_value() ? {} : std::uint8_t{{0}})",
                        start(&format!("(*{kept})"))
                    ),
                    (Read::Source, _) => group.said_off_arms(&member.name, *partly, &start),
                };
            }
            let e = element(list);
            let (local, name) = (e.local(), &e.name);
            match (at, partly) {
                (Read::Encode, false) => start(&local),
                (Read::Encode, true) => format!(
                    "({local}.has_value() ? {} : std::uint8_t{{0}})",
                    start(&format!("(*{local})"))
                ),
                (Read::Source, false) => start(&format!("source::{name}(src)")),
                (Read::Source, true) => format!(
                    "(source::{name}(src).has_value() ? std::optional<std::uint8_t>({}) : std::nullopt)",
                    start(&format!("(*source::{name}(src))"))
                ),
            }
        }
        // What the arm the value holds says, read through that arm's codec
        // (docs/adr/0065 §6 R4d). A body that holds no arm says nothing, as its
        // write writes nothing.
        InputSource::EveryArm { arms } => {
            let said = arm_said_input(imports, variant, arms, false);
            format!("({said}std::uint8_t{{0}})")
        }
        // As above, and nothing from an arm that does not read the input: it
        // has no bit the input could change (docs/adr/0065 §6 R4e). No gate of
        // the codec reads such an input, so only a parent asks for it.
        InputSource::SomeArms { arms } => match at {
            Read::Source => {
                let said = arm_said_input(imports, variant, arms, true);
                format!("({said}std::optional<std::uint8_t>{{}})")
            }
            Read::Encode => {
                unreachable!("no gate reads an input some arms of the variant say")
            }
        },
    }
}

/// `_r_body.index() == i ? <said> : ` for each arm `i` of the variant whose
/// codec `arms` binds an input of, `<said>` being that input as the codec's
/// `input_<name>` reads it off the arm; held `optional`, an arm whose codec says
/// it in every value is wrapped as one.
fn arm_said_input(
    imports: &[ImportContext],
    variant: Option<&VariantPart>,
    arms: &std::collections::BTreeMap<String, String>,
    optional: bool,
) -> String {
    let variant = variant.expect("an input the arms say is said by a codec with a variant");
    variant
        .arms
        .iter()
        .enumerate()
        .filter_map(|(i, (held, _))| {
            let input = arms.get(&held.alias)?;
            let index = variant.index(i);
            let arm = variant.arm_body(i, "_r_body");
            let read = format!(
                "{}::input_{}({arm})",
                held.namespace,
                filters::to_snake_case(input.clone())
            );
            let partly = imports.iter().any(|import| {
                import.alias == held.alias && import.codec_partly_says_inputs.contains(input)
            });
            let read = if optional && !partly {
                format!("std::optional<std::uint8_t>({read})")
            } else {
                read
            };
            // An arm a build may lack is a term of the build that has it, on
            // lines of its own inside its guard.
            let term = format!("_r_body.index() == {index} ? {read} : ");
            Some(if variant.alternatives.macros[i].is_some() {
                format!("\n{}", variant.guarded(i, &format!("{term}\n")))
            } else {
                term
            })
        })
        .collect()
}

/// The identifier of `entry`, a source of the entry codec of the chain `chain`
/// whose namespace is `ns`, as a `std::uint64_t`: the flag or field the chain's
/// `entry-id` names, read through the entry codec's readers, less the flags it
/// leaves out.
fn entry_identifier(
    plan: &EncodePlan<'_>,
    l: &LangCtx,
    ns: &str,
    chain: &str,
    entry: &str,
) -> String {
    match plan
        .entry_ids
        .get(chain)
        .expect("a chain whose entries a gate or a law tells apart declares entry-id")
    {
        EntryId::Flag { carrier, bit, mask } => format!(
            "((static_cast<std::uint64_t>({ns}::source::{}({entry})) >> {bit}) & 0x{mask:X}u)",
            l.codec_field_id(carrier)
        ),
        EntryId::Whole {
            field,
            mask: Some(mask),
        } => format!(
            "(static_cast<std::uint64_t>({ns}::source::{}({entry})) & 0x{mask:X}u)",
            l.codec_field_id(field)
        ),
        EntryId::Whole { field, mask: None } => format!(
            "static_cast<std::uint64_t>({ns}::source::{}({entry}))",
            l.codec_field_id(field)
        ),
    }
}

/// The readers of a printed codec's `source` namespace, one for each of
/// `names`: a customization point object that reads the element by name, the
/// member function where the type has one, otherwise a function the type's own
/// namespace declares, found by argument-dependent lookup (docs/adr/0081 step
/// 4, the C++ interface).
fn source_readers(names: &[&str]) -> String {
    names
        .iter()
        .map(|name| {
            format!(
                "namespace detail_{name} {{\n\
                 void {name}() = delete;\n\
                 template <class S>\n\
                 constexpr auto read(const S& s, ::SCE::Forge::PreferMember) noexcept(noexcept(s.{name}())) -> decltype(s.{name}()) {{\n\
                 \x20   return s.{name}();\n\
                 }}\n\
                 template <class S>\n\
                 constexpr auto read(const S& s, ::SCE::Forge::PreferFree) noexcept(noexcept({name}(s))) -> decltype({name}(s)) {{\n\
                 \x20   return {name}(s);\n\
                 }}\n\
                 struct Read {{\n\
                 \x20   template <class S>\n\
                 \x20   constexpr auto operator()(const S& s) const\n\
                 \x20       noexcept(noexcept(read(s, ::SCE::Forge::PreferMember{{}})))\n\
                 \x20       -> decltype(read(s, ::SCE::Forge::PreferMember{{}})) {{\n\
                 \x20       return read(s, ::SCE::Forge::PreferMember{{}});\n\
                 \x20   }}\n\
                 }};\n\
                 }}  // namespace detail_{name}\n\
                 /// The `{name}` element of a source.\n\
                 inline constexpr detail_{name}::Read {name}{{}};\n"
            )
        })
        .collect()
}

/// The member of the key of the kind `key` of a bare entry of the chain
/// `chain` (docs/adr/0065 §6 R6a) that makes the entry of the kind: its
/// carrier, the identifier, and, where the entry codec has a variant, the arm
/// the identifier's tag bits select, value-made, as the Rust key's `named()`.
fn named_entry(plan: &EncodePlan<'_>, imports: &[ImportContext], chain: &str, key: u64) -> String {
    let field = plan
        .model
        .fields
        .iter()
        .find(|f| f.id == chain)
        .expect("a membership names a chain of the codec");
    let Value::List { codec, .. } = plan.value(field) else {
        unreachable!("the chain whose memberships are gates is a list")
    };
    let (class, _) = held_codec(imports, codec);
    let import = imports
        .iter()
        .find(|i| i.alias == codec)
        .expect("a chain imports its entry codec");
    let body = match &import.codec_variant {
        None => String::new(),
        Some(variant) => {
            let carrier = import
                .codec_fields
                .first()
                .expect("a bare entry is its carrier");
            let flag = carrier
                .flags
                .iter()
                .find(|f| variant.tag_flag.as_deref() == Some(f.name.as_str()))
                .expect("a bare entry's tag is a flag of its carrier");
            let mask = flag_bits(0, flag.width);
            let tag = key.checked_shr(flag.bit).unwrap_or(0) & mask;
            let i = variant
                .arms
                .iter()
                .position(|a| a.value == tag)
                .expect("a bare entry's tag selects an arm");
            let index =
                Alternatives::of(variant.arms.iter().map(|a| a.feature.as_deref())).index(i);
            format!(", {class}Variant{{std::in_place_index<{index}>}}")
        }
    };
    format!(
        "\x20   /// The entry of the kind: its identifier, and nothing else to say.\n\
         \x20   [[nodiscard]] static {class} named() {{\n\
         \x20       return {class}{{0x{key:X}{body}}};\n\
         \x20   }}\n"
    )
}

/// The types each list of `lists` held to a law is held by (docs/adr/0065 §6
/// R8), in the codec's namespace: for each input its entries say, the type
/// that reads it off any source of an entry through the entry codec's
/// `input_<name>`; for each kind of entry a chain supplies an input after, the
/// type that tells an entry of that kind by its identifier; and the law, the
/// runtime's automaton for each input, several run together as `Laws`.
/// `lists` are the elements the value presents alone and the members of its
/// groups, each once.
fn law_definitions<'e, 'p: 'e>(
    plan: &EncodePlan<'_>,
    imports: &[ImportContext],
    lists: impl Iterator<Item = &'e Presented<'p>>,
    l: &LangCtx,
    struct_name: &str,
) -> String {
    let mut out = String::new();
    for e in lists.filter(|e| e.law.is_some()) {
        let field = &e.field.id;
        let (held, _) = e.list.as_ref().expect("a list held to a law is a list");
        let ns = &held.namespace;
        let mut keys: Vec<u64> = Vec::new();
        for law in super::rust_source::list_laws(&plan.roles, field) {
            let input = &law.binder.input;
            let says = super::rust_source::says_type(struct_name, field, input);
            let read = format!(
                "{ns}::input_{}(entry)",
                filters::to_snake_case(input.clone())
            );
            // An entry that says the input in some of its values only answers
            // nothing from the others, which disagrees with no state (R8b).
            let partly = imports.iter().any(|import| {
                import.alias == law.binder.alias && import.codec_partly_says_inputs.contains(input)
            });
            let said = if partly {
                format!(
                    "const std::optional<std::uint8_t> said = {read};\n\
                     \x20       return said.has_value() ? std::optional<bool>(*said != 0) : std::nullopt;"
                )
            } else {
                format!("return {read} != 0;")
            };
            out.push_str(&format!(
                "/// The input `{input}` each entry of `{field}` says, which the list hands every\n\
                 /// entry as {} and holds to its law (docs/adr/0065 §6 R8).\n\
                 struct {says} {{\n\
                 \x20   template <class E>\n\
                 \x20   [[nodiscard]] static std::optional<bool> says(const E& entry) {{\n\
                 \x20       {said}\n\
                 \x20   }}\n\
                 }};\n\n",
                law.against,
            ));
            if let InputValue::PreviousEntry { id } = law.against {
                if !keys.contains(&id) {
                    keys.push(id);
                }
            }
        }
        for id in keys {
            let key = super::rust_source::key_type(struct_name, field, id);
            let identifier = entry_identifier(plan, l, ns, field, "entry");
            out.push_str(&format!(
                "/// The kind of entry after which `{field}` supplies its input set: an entry\n\
                 /// whose identifier is 0x{id:X} (docs/adr/0065 §6 R8b).\n\
                 struct {key} {{\n\
                 \x20   template <class E>\n\
                 \x20   [[nodiscard]] static bool matches(const E& entry) {{\n\
                 \x20       return {identifier} == 0x{id:X}u;\n\
                 \x20   }}\n\
                 }};\n\n"
            ));
        }
        let automata: Vec<String> = list_law(&plan.roles, field)
            .inputs
            .iter()
            .map(|input| {
                let says = super::rust_source::says_type(struct_name, field, &input.input);
                match input.automaton {
                    Automaton::Uniform => format!("::SCE::Forge::Uniform<{says}>"),
                    Automaton::AfterKey { id } => format!(
                        "::SCE::Forge::AfterKey<{says}, {}>",
                        super::rust_source::key_type(struct_name, field, id)
                    ),
                }
            })
            .collect();
        let definition = match automata.as_slice() {
            [one] => one.clone(),
            all => format!("::SCE::Forge::Laws<{}>", all.join(", ")),
        };
        out.push_str(&format!(
            "/// The law the entries of `{field}` follow in the inputs they say, which the\n\
             /// list holds them to (docs/adr/0065 §6 R8).\n\
             using {} = {definition};\n\n",
            e.law.as_ref().expect("filtered to a list held to a law")
        ));
    }
    out
}

/// The start the decode holds the list `field`, viewed as `view`, to its law
/// from (docs/adr/0065 §6 R8): for each input the list hands its entries, the
/// value it hands them, read off the carrier or the input the decode read;
/// none for an input a chain supplies from the entry before, whose start is
/// fixed. A law of one input starts from its own; several, from each one's.
fn decoded_law_start(plan: &EncodePlan<'_>, l: &LangCtx, field: &str, view: &str) -> String {
    let starts: Vec<String> = super::rust_source::list_laws(&plan.roles, field)
        .iter()
        .map(|law| match &law.against {
            InputValue::Carrier { carrier, flag } => {
                let bit = plan
                    .model
                    .fields
                    .iter()
                    .find(|f| f.id == *carrier)
                    .and_then(|f| f.flags.iter().find(|fl| fl.name == *flag))
                    .map(|fl| fl.bit)
                    .expect("a list's bound flag is a flag of the codec's carrier");
                format!("((({} >> {bit}) & 0x1) != 0)", l.codec_field_id(carrier))
            }
            InputValue::Input { name } => {
                format!("(({} & 0x01) != 0)", filters::to_snake_case(name.clone()))
            }
            InputValue::PreviousEntry { .. } => "::SCE::Forge::FixedStart{}".to_string(),
        })
        .collect();
    match starts.as_slice() {
        [one] => one.clone(),
        all => format!("{view}::start_type{{{}}}", all.join(", ")),
    }
}

/// A bit-range of a carrier the encode derives, folded into the carrier's
/// value before the carrier is written.
struct Fold {
    /// The flag.
    flag: String,
    /// What the bits hold, as a `std::uint64_t`.
    bits: String,
    /// Where it is a number of bytes a gate may leave out, the test that they
    /// are there; the carrier keeps the bits the value presents where they are
    /// not.
    present: Option<String>,
}

/// One element a printed value presents.
struct Presented<'p> {
    field: &'p CodecField,
    /// The name of its accessor, of its reader in `source`, and of its
    /// constructor's parameter.
    name: String,
    /// What it is presented as where it is present.
    view: String,
    /// What the value holds it as where it is present.
    held: String,
    /// Whether it is a byte string or a text, held to its bound.
    bytes: bool,
    /// Whether it is a text, whose UTF-8 bytes are `char`s.
    text: bool,
    /// Whether a gate decides it, so that it is presented as an optional
    /// value (docs/adr/0055).
    optional: bool,
    /// The fewest elements it holds where it is a byte string, a text or a
    /// list, its bound's least; none for anything else.
    least: u64,
    /// Where it is the body of a codec it holds, that codec.
    body: Option<HeldCodec>,
    /// Where it is a list of entries of a codec, that codec and the list's
    /// bounds, as `Max` or `Max, Min`.
    list: Option<(HeldCodec, String)>,
    /// Where it is a list whose entries say inputs it hands them, the type of
    /// the law it holds them to (docs/adr/0065 §6 R8): it is then viewed and
    /// held as a `::SCE::Forge::Lawful` of that law.
    law: Option<String>,
    /// Where it is two lists of one count an arm of a group holds as one
    /// member (docs/adr/0065 §6 R5), the two lists: it is then viewed and held
    /// as a `::SCE::Forge::Aligned` of them.
    aligned: Option<AlignedLists>,
    /// Where it is the chain an arm of the gates on its entries holds
    /// (docs/adr/0065 §6 R6b), the kinds the arm says of it: it is then viewed
    /// and held as a `::SCE::Forge::Chain` of those kinds.
    chain: Option<ChainKinds>,
}

/// The kinds of entry the chain one arm of a group of its memberships holds
/// has an entry of, and has none of (docs/adr/0065 §6 R6b).
struct ChainKinds {
    /// The key type of each kind it holds an entry of.
    holds: Vec<String>,
    /// The key type of each kind it holds no entry of.
    lacks: Vec<String>,
    /// The trait that says whether a type is such a chain a source may present.
    trait_name: String,
    /// The chain's bounds, the most and the fewest, as `WithinBounds` reads them.
    most: String,
    least: u64,
    /// The namespace of the chain's entry codec.
    namespace: String,
    /// The value class of the chain's entry codec.
    entry: String,
    /// The view of the chain itself, which the decode makes of what it read.
    view: String,
    /// Whether the arm may hold no chain: the chain is gated itself, and the
    /// arm holds no kind of entry, which an absent chain holds none of either.
    /// It is then viewed and held as a `std::optional` of the chain.
    optional: bool,
    /// Whether the arm is the one where the gate on a bare entry holds
    /// (docs/adr/0065 §6 R6a): it then holds the other entries and the named
    /// entry's place, a `::SCE::Forge::Placed` of the one kind it holds.
    placed: bool,
}

impl ChainKinds {
    /// Whether the arm's chain has a value made by default: one that must
    /// hold no kind holds the fewest entries value-made, and a bare entry's
    /// place the named entry alone; one that must hold an entry of some kind
    /// has none.
    fn has_default(&self) -> bool {
        self.holds.is_empty() || self.placed
    }

    /// What the encode keeps of the chain the arm holds: the others of a bare
    /// entry's place, or the list a chain holds.
    fn list_read(&self) -> &'static str {
        if self.placed {
            "rest()"
        } else {
            "inner()"
        }
    }

    /// The trait that says whether a type is what a source may present for
    /// the chain in the arm: the chain, or an optional of it.
    fn presented_trait(&self) -> String {
        if self.optional {
            format!("{}_present", self.trait_name)
        } else {
            self.trait_name.clone()
        }
    }
}

/// The two lists of one count an arm of a group holds as one member
/// (docs/adr/0065 §6 R5): each list's member of the group, and the namespace
/// of each list's entry codec.
struct AlignedLists {
    first: String,
    second: String,
    first_namespace: String,
    second_namespace: String,
}

/// Where each alternative of a C++ `std::variant` of a codec's arms sits in
/// every build (docs/adr/0072): the arms in declaration order, then the
/// catch-all's wrapper. An arm compiled under a build feature is an
/// alternative only where its macro is 1, so each alternative after it sits
/// one place later there; its place is a constant expression of the macros of
/// the gated arms before it, which the header defines to 0 or 1, and the lines
/// that name a gated arm are inside the guard of its macro.
struct Alternatives {
    /// The macro each alternative is guarded by, `None` for one every build
    /// holds.
    macros: Vec<Option<String>>,
}

impl Alternatives {
    fn of<'f>(features: impl Iterator<Item = Option<&'f str>>) -> Self {
        Alternatives {
            macros: features
                .map(|feature| feature.map(super::c_feature_macro))
                .collect(),
        }
    }

    /// The place of alternative `i` among the alternatives of a build.
    fn index(&self, i: usize) -> String {
        let before = &self.macros[..i];
        let gated: Vec<&str> = before.iter().filter_map(|m| m.as_deref()).collect();
        if gated.is_empty() {
            return i.to_string();
        }
        let held = before.len() - gated.len();
        format!("({held} + {})", gated.join(" + "))
    }

    /// Whether a build feature decides some alternative.
    fn any_gated(&self) -> bool {
        self.macros.iter().any(Option::is_some)
    }

    /// How many alternatives a build holds.
    fn count(&self) -> String {
        let n = self.macros.len();
        let gated: Vec<&str> = self.macros.iter().filter_map(|m| m.as_deref()).collect();
        if gated.is_empty() {
            return n.to_string();
        }
        format!("({} + {})", n - gated.len(), gated.join(" + "))
    }

    /// `lines`, each ending in a new line, as a build holds them: inside the
    /// guard of alternative `i`'s macro where it has one.
    fn guarded(&self, i: usize, lines: &str) -> String {
        match &self.macros[i] {
            Some(m) => format!("#if {m}\n{lines}#endif\n"),
            None => lines.to_string(),
        }
    }

    /// `first`, then each item of alternative `i` (`items[i]`) with `separator`
    /// before it. The item of an alternative a build may lack is inside the
    /// guard of its macro, on lines of its own with its separator, so no
    /// build's list has a stray separator.
    fn joined(&self, first: &str, separator: &str, items: &[String]) -> String {
        let mut out = first.to_string();
        for (i, item) in items.iter().enumerate() {
            match &self.macros[i] {
                Some(m) => out.push_str(&format!("\n#if {m}\n{separator}{item}\n#endif\n")),
                None => out.push_str(&format!("{separator}{item}")),
            }
        }
        out
    }
}

/// The variant of a printed codec: the type the value holds the arm in (the
/// template's `{Codec}Variant`, a `std::variant` of each arm's value in the
/// plan's order, the catch-all `{Codec}Default` last), each arm's codec and the
/// tag it names (`None` for the catch-all, which holds its tag), where each
/// sits in every build, and the arm a value made by default holds. An arm's
/// codec is the one it holds (`encode_plan::Arm::held`): for a known arm whose
/// body's tag is chosen by bits inside the variant's own tag, the one inner arm
/// those bits name (docs/adr/0100 §1.2).
struct VariantPart {
    type_name: String,
    arms: Vec<(HeldCodec, Option<u64>)>,
    alternatives: Alternatives,
    default_index: Option<usize>,
    /// The class template the catch-all is where it holds its tag and its body
    /// as one checked pair ([`default_pair`]), read through `tag()` and
    /// `body()`; `None` where it is the struct of the two, read as its members.
    pair: Option<String>,
}

impl VariantPart {
    fn of(plan: &EncodePlan<'_>, imports: &[ImportContext], struct_name: &str) -> Option<Self> {
        let variant = plan.model.variant.as_ref()?;
        let arms = plan
            .arms
            .iter()
            .map(|arm| {
                let (_, namespace) = held_codec(imports, arm.held());
                (
                    HeldCodec {
                        namespace: namespace.to_string(),
                        alias: arm.held().to_string(),
                    },
                    arm.tag,
                )
            })
            .collect();
        Some(VariantPart {
            type_name: format!("{struct_name}Variant"),
            arms,
            alternatives: Alternatives::of(plan.arms.iter().map(|arm| arm.feature)),
            default_index: variant.arms.iter().position(|arm| arm.is_default),
            pair: super::rust_source::held_default(plan).map(|_| default_pair_type(struct_name)),
        })
    }

    /// The body of arm `i` of the variant `holder`, which holds that arm: the
    /// arm's value, or the body the catch-all holds beside its tag.
    fn arm_body(&self, i: usize, holder: &str) -> String {
        let index = self.index(i);
        match (self.arms[i].1, &self.pair) {
            (Some(_), _) => format!("*std::get_if<{index}>(&{holder})"),
            (None, None) => format!("std::get_if<{index}>(&{holder})->body"),
            (None, Some(_)) => format!("std::get_if<{index}>(&{holder})->body()"),
        }
    }

    /// The tag the catch-all, arm `i` of the variant `holder`, holds.
    fn default_tag(&self, i: usize, holder: &str) -> String {
        let index = self.index(i);
        match &self.pair {
            None => format!("std::get_if<{index}>(&{holder})->tag"),
            Some(_) => format!("std::get_if<{index}>(&{holder})->tag()"),
        }
    }

    /// The place of arm `i` among the alternatives of a build.
    fn index(&self, i: usize) -> String {
        self.alternatives.index(i)
    }

    /// `lines` as a build holds them: inside the guard of arm `i`'s feature
    /// where it has one.
    fn guarded(&self, i: usize, lines: &str) -> String {
        self.alternatives.guarded(i, lines)
    }

    /// The statements that set `_t_body` to the tag of the arm the body read
    /// once as `_r_body` holds: the value the document gives a named arm, and
    /// the tag the catch-all holds.
    fn tag_switch(&self) -> String {
        let mut cases = String::new();
        for (i, (_, tag)) in self.arms.iter().enumerate() {
            let index = self.index(i);
            cases.push_str(&self.guarded(
                i,
                &match tag {
                    Some(tag) => format!("            case {index}: _t_body = {tag}ull; break;\n"),
                    None => format!(
                        "            case {index}: _t_body = static_cast<std::uint64_t>({}); break;\n",
                        self.default_tag(i, "_r_body")
                    ),
                },
            ));
        }
        format!(
            "        std::uint64_t _t_body = 0;\n\
             \x20       switch (_r_body.index()) {{\n\
             {cases}\
             \x20           default: break;\n\
             \x20       }}\n"
        )
    }

    /// The trait, of the codec's namespace, that says whether what a source
    /// presents as the body is a `std::variant` of a source of each arm's codec
    /// in turn, the catch-all one holding its `tag` and its `body`.
    fn traits(&self) -> String {
        let n = self.alternatives.count();
        let mut out = String::new();
        let mut each: Vec<String> = Vec::new();
        for (i, (held, tag)) in self.arms.iter().enumerate() {
            let alt = format!("std::variant_alternative_t<{}, R>", self.index(i));
            match tag {
                Some(_) => each.push(format!("{}::is_source<{alt}>", held.namespace)),
                // The pair (docs/adr/0100 §1.2) of a source of the catch-all's
                // codec, made by the pair's own `make`.
                None if self.pair.is_some() => {
                    out.push_str(&format!(
                        "/// Whether `D` is the catch-all arm of a source's body: the pair of the\n\
                         /// tag it holds and its body, a source of the catch-all's codec.\n\
                         template <class D>\n\
                         struct is_default_arm : std::false_type {{}};\n\
                         template <class B>\n\
                         struct is_default_arm<{}<B>> : {}::is_source<B> {{}};\n\n",
                        self.pair.as_deref().unwrap_or_default(),
                        held.namespace
                    ));
                    each.push(format!("is_default_arm<{alt}>"));
                }
                None => {
                    out.push_str(&format!(
                        "/// Whether `D` is the catch-all arm of a source's body: the tag it holds,\n\
                         /// and its body, a source of the catch-all's codec.\n\
                         template <class D, class = void>\n\
                         struct is_default_arm : std::false_type {{}};\n\
                         template <class D>\n\
                         struct is_default_arm<D, std::void_t<decltype(std::declval<const D&>().tag), decltype(std::declval<const D&>().body)>>\n\
                         \x20   : std::conjunction<std::is_convertible<decltype(std::declval<const D&>().tag), std::uint64_t>,\n\
                         \x20                      {}::is_source<std::decay_t<decltype(std::declval<const D&>().body)>>> {{}};\n\n",
                        held.namespace
                    ));
                    each.push(format!("is_default_arm<{alt}>"));
                }
            }
        }
        out.push_str(&format!(
            "/// Whether `R` is a body a source may present: the arm it holds, of a\n\
             /// `std::variant` of a source of each arm's codec in turn.\n\
             template <class R, class = void>\n\
             struct is_body : std::false_type {{}};\n\
             template <class R>\n\
             struct is_body<R, std::enable_if_t<::SCE::Forge::Detail::IsVariantOf<R, {n}>::value>>\n\
             \x20   : std::conjunction<{}> {{}};\n\n",
            // A list whose first arm a build may lack starts with what every
            // conjunction holds, so no build's list starts with a separator.
            if self.alternatives.any_gated() {
                self.alternatives.joined("std::true_type", ", ", &each)
            } else {
                each.join(", ")
            }
        ));
        out
    }

    /// The value's `tag()`, over the arm it holds in `body`: the tag the arm
    /// declares, or the one the catch-all holds. A variant holds one arm at all
    /// times, so the `0` after the switch is not reached.
    fn tag_accessor(&self, body: &str) -> String {
        let mut cases = String::new();
        for (i, (_, tag)) in self.arms.iter().enumerate() {
            let index = self.index(i);
            cases.push_str(&self.guarded(
                i,
                &match tag {
                    Some(tag) => format!("            case {index}: return {tag};\n"),
                    None => format!(
                        "            case {index}: return static_cast<std::uint8_t>({});\n",
                        self.default_tag(i, body)
                    ),
                },
            ));
        }
        format!(
            "    /// The tag of the arm the value holds: the one the arm declares, or the\n\
             \x20   /// one the catch-all holds. It is the tag the caller writes and hands the\n\
             \x20   /// decode, so a value decoded under a tag answers that tag.\n\
             \x20   [[nodiscard]] std::uint8_t tag() const noexcept {{\n\
             \x20       switch ({body}.index()) {{\n\
             {cases}\
             \x20           default: return 0;\n\
             \x20       }}\n\
             \x20   }}\n"
        )
    }

    /// Whether reading the body of a source `S`, and every read of the arm it
    /// holds as a source of that arm's codec, throws nothing.
    fn nothrow_requirement(&self) -> String {
        let read = "source::body(std::declval<const S&>())";
        let body = format!("std::decay_t<decltype({read})>");
        let mut parts = Vec::new();
        for (i, (held, tag)) in self.arms.iter().enumerate() {
            let alt = format!("std::variant_alternative_t<{}, {body}>", self.index(i));
            parts.push(match tag {
                Some(_) => format!("{}::is_nothrow_source<{alt}>::value", held.namespace),
                None => format!(
                    "{}::is_nothrow_source<std::decay_t<decltype(std::declval<const {alt}&>().body{})>>::value",
                    held.namespace,
                    if self.pair.is_some() { "()" } else { "" }
                ),
            });
        }
        self.alternatives
            .joined(&format!("noexcept({read})"), " && ", &parts)
    }
}

/// A codec a printed value holds as a body (its class is the element's view):
/// the namespace whose `Wire` encodes it over any source of it and whose
/// `is_source` says what one is, and the alias the value imports it as.
struct HeldCodec {
    namespace: String,
    alias: String,
}

/// A gate group (docs/adr/0065 §6 R4b, R4c) a printed value holds as one
/// element. Each arm is a class of the members present under one assignment of
/// the gates. A group of one side is its one arm's class, held while the gates
/// are on that side and not otherwise; a sum is a `std::variant` of its arms'
/// classes, in the plan's order, which a value always holds one of, or holds
/// optionally where the gates allow no arm. A source presents it as the same
/// shape of types that each present an arm's members by name, as the value
/// presents a body, and the encode derives the gates from which arm is there.
struct GroupPart<'p> {
    group: &'p GateGroup,
    /// The name of its accessor, of its reader in `source`, and of its
    /// constructor's parameter.
    name: String,
    /// The type it is held as where it is there: its one arm's class, or the
    /// variant of its arms' classes.
    class: String,
    /// Its arms, in the plan's order.
    arms: Vec<ArmPart<'p>>,
    /// Every member of every arm once, in declaration order, each an integer
    /// or a view of a byte string or a text the encode binds to an optional
    /// local (`_e_<member>`), or a body or a list it keeps as read
    /// (`_r_<member>`), from the arm the value holds where that arm holds it.
    members: Vec<Presented<'p>>,
    /// The class of the codec's value, which names the kinds of entry its
    /// chains' gates ask for.
    struct_name: String,
}

/// One arm of a [`GroupPart`]: the class of the members present while the
/// gates hold the arm's values.
struct ArmPart<'p> {
    arm: &'p GroupArm,
    class: String,
    /// The trait that says whether a type presents each of its members.
    members_trait: String,
    /// Its members, in declaration order.
    members: Vec<Presented<'p>>,
    /// For each member, the value of an enum it starts at where it is one.
    defaults: Vec<Option<String>>,
}

impl<'p> GroupPart<'p> {
    fn of(
        plan: &'p EncodePlan<'_>,
        group: &'p GateGroup,
        l: &LangCtx,
        imports: &[ImportContext],
        struct_name: &str,
    ) -> Self {
        let fields = &plan.model.fields;
        // A list whose entries say the inputs it hands them is held to its law
        // in each arm that holds it, as it is held alone (docs/adr/0065 §6 R8).
        let presented = |id: &str| {
            let field = fields
                .iter()
                .find(|f| f.id == id)
                .expect("a group's member is a field of the codec");
            let element = crate::forge::encode_plan::Element {
                field,
                value: plan.value(field),
                presence: Presence::Gated,
            };
            let law = super::rust_source::law_type(&plan.roles, struct_name, id);
            Presented::of(&element, l, imports, law)
        };
        let mut ids = group.fields();
        ids.sort_by_key(|id| fields.iter().position(|f| f.id == *id));
        let members: Vec<Presented<'p>> = ids.into_iter().map(presented).collect();
        let name = super::rust_source::group_accessor(group);
        let class = super::rust_source::group_type(struct_name, group);
        // Two lists of one count are one member of an arm that holds both
        // (docs/adr/0065 §6 R5), where the first is, held as an `Aligned` of
        // the two as each list is held.
        let aligned = |first: &str, second: &str| {
            let (one, two) = (presented(first), presented(second));
            let namespace = |p: &Presented<'_>| {
                p.list
                    .as_ref()
                    .map(|(held, _)| held.namespace.clone())
                    .expect("two lists of one count are lists")
            };
            Presented {
                field: one.field,
                name: super::rust_source::aligned_name(&one.name, &two.name),
                view: format!("::SCE::Forge::Aligned<{}, {}>", one.view, two.view),
                held: format!("::SCE::Forge::Aligned<{}, {}>", one.held, two.held),
                bytes: false,
                text: false,
                optional: one.optional,
                least: one.least.max(two.least),
                body: None,
                list: None,
                law: None,
                aligned: Some(AlignedLists {
                    first_namespace: namespace(&one),
                    second_namespace: namespace(&two),
                    first: one.name,
                    second: two.name,
                }),
                chain: None,
            }
        };
        // The chain whose memberships are gates of the group is held in each
        // arm as a `Chain` of the kinds the arm says it holds an entry of and
        // none of (docs/adr/0065 §6 R6b), viewed and held as its list is.
        let chained = |id: &str, arm: &GroupArm| {
            let field = fields
                .iter()
                .find(|f| f.id == id)
                .expect("a group's chain is a field of the codec");
            let Value::List { codec, bound, .. } = plan.value(field) else {
                unreachable!("the chain whose memberships are gates is a list")
            };
            let (class, namespace) = held_codec(imports, codec);
            let bounds = bounds_args(&bound);
            let (held_keys, lacked_keys) = group.kinds_in(arm);
            let key = |k: &u64| super::rust_source::key_type(struct_name, id, *k);
            let holds: Vec<String> = held_keys.iter().map(key).collect();
            let lacks: Vec<String> = lacked_keys.iter().map(key).collect();
            let kinds = |keys: &[String]| format!("::SCE::Forge::Kinds<{}>", keys.join(", "));
            let suffix: String = held_keys
                .iter()
                .map(|k| format!("_has_0x{k:x}"))
                .chain(lacked_keys.iter().map(|k| format!("_not_0x{k:x}")))
                .collect();
            let mut p = presented(id);
            let most = bound.most.map_or_else(
                || "::SCE::Forge::kUnbounded".to_string(),
                |most| most.to_string(),
            );
            // Where the one gate on a bare entry holds, the arm holds the
            // other entries and the named entry's place (R6a).
            let placed = group.member_is_bare() && !holds.is_empty();
            let (view, held, trait_name) = if placed {
                (
                    format!(
                        "::SCE::Forge::Placed<::SCE::Forge::Span<const {class}>, {}, {most}>",
                        holds[0]
                    ),
                    format!(
                        "::SCE::Forge::Placed<std::vector<{class}>, {}, {most}>",
                        holds[0]
                    ),
                    format!("is_{}_placed{suffix}", p.name),
                )
            } else {
                (
                    format!(
                        "::SCE::Forge::Chain<::SCE::Forge::Span<const {class}>, {}, {}, {bounds}>",
                        kinds(&holds),
                        kinds(&lacks)
                    ),
                    format!(
                        "::SCE::Forge::Chain<std::vector<{class}>, {}, {}, {bounds}>",
                        kinds(&holds),
                        kinds(&lacks)
                    ),
                    format!("is_{}_chain{suffix}", p.name),
                )
            };
            // An arm that holds no kind of a chain gated itself holds the
            // chain optionally (docs/adr/0065 §6 R6b).
            let optional = super::rust_source::chain_optional_in(group, field, arm);
            (p.view, p.held) = if optional {
                (
                    format!("std::optional<{view}>"),
                    format!("std::optional<{held}>"),
                )
            } else {
                (view.clone(), held)
            };
            p.chain = Some(ChainKinds {
                view,
                optional,
                placed,
                trait_name,
                holds,
                lacks,
                most,
                entry: class.to_string(),
                least: bound.least,
                namespace: namespace.to_string(),
            });
            p
        };
        let arms = group
            .arms
            .iter()
            .map(|arm| {
                let members = arm
                    .fields
                    .iter()
                    .filter(|id| !group.is_second_in(arm, id))
                    .map(|id| match group.second_of(arm, id) {
                        Some(second) => aligned(id, second),
                        None if group.chain() == Some(id.as_str()) => chained(id, arm),
                        None => presented(id),
                    })
                    .collect();
                // A value of an enum starts at the first value its document
                // declares, as an element of one does: a closed set does not
                // hold its carrier's zero unless it declares it.
                let defaults = arm
                    .fields
                    .iter()
                    .filter(|id| !group.is_second_in(arm, id))
                    .map(|id| {
                        fields
                            .iter()
                            .find(|f| f.id == *id)
                            .and_then(|f| match &f.sce_type {
                                SceType::Enum(r) => Some(l.enum_default_expr(&r.alias)),
                                _ => None,
                            })
                    })
                    .collect();
                if group.is_sum() {
                    let arm_name = super::rust_source::group_arm_name(group, arm);
                    ArmPart {
                        arm,
                        class: format!("{class}{arm_name}"),
                        members_trait: format!(
                            "is_{name}_{}_members",
                            filters::to_snake_case(arm_name)
                        ),
                        members,
                        defaults,
                    }
                } else {
                    ArmPart {
                        arm,
                        class: class.clone(),
                        members_trait: format!("is_{name}_members"),
                        members,
                        defaults,
                    }
                }
            })
            .collect();
        GroupPart {
            group,
            name,
            class,
            arms,
            members,
            struct_name: struct_name.to_string(),
        }
    }

    /// The type of the arm `index` of what `held`, the group as a source
    /// presents it or the value holds it where it is there, holds.
    fn arm_type(&self, held: &str, index: usize) -> String {
        if self.group.is_sum() {
            format!("std::variant_alternative_t<{index}, {held}>")
        } else {
            held.to_string()
        }
    }

    /// Each member of an arm that is two lists of one count, with the arm's
    /// index, in the arms' order.
    fn aligned(&self) -> impl Iterator<Item = (usize, &Presented<'p>, &AlignedLists)> {
        self.arms.iter().enumerate().flat_map(|(index, arm)| {
            arm.members
                .iter()
                .filter_map(move |m| m.aligned.as_ref().map(|lists| (index, m, lists)))
        })
    }

    /// What the encode's read of `member`, a body, a list or two lists of one
    /// count, returns, which it keeps (`_r_<member>`) as one type in every arm
    /// that holds it: its read off the first arm that holds it as a member of
    /// its own, or else, for a list an arm holds with the list it shares its
    /// count with, that list as the two the encode kept present it.
    fn kept_read(&self, held: &str, member: &str) -> String {
        if let Some(index) = self
            .arms
            .iter()
            .position(|arm| arm.members.iter().any(|a| a.name == member))
        {
            let read = format!(
                "decltype(source::{member}(std::declval<const {}&>()))",
                self.arm_type(held, index)
            );
            // A chain each arm holds as a type of its own kinds is kept as the
            // list it holds, one type in every arm.
            return if self.holds_chain(member) {
                format!("::SCE::Forge::Detail::InnerRead<{read}>")
            } else {
                read
            };
        }
        let (index, pair, side) = self
            .aligned()
            .find_map(|(index, m, lists)| {
                if lists.first == member {
                    Some((index, &m.name, "first"))
                } else if lists.second == member {
                    Some((index, &m.name, "second"))
                } else {
                    None
                }
            })
            .expect("a member of a group is a member of an arm");
        format!(
            "decltype(std::declval<const std::decay_t<decltype(source::{pair}(std::declval<const {}&>()))>&>().{side}())",
            self.arm_type(held, index)
        )
    }

    /// Whether `member` is the chain whose memberships are gates of the group,
    /// which each arm holds as a `Chain` of its own kinds.
    fn holds_chain(&self, member: &str) -> bool {
        self.arms
            .iter()
            .flat_map(|arm| arm.members.iter())
            .any(|m| m.name == member && m.chain.is_some())
    }

    /// Whether some arm holds `member` as a bare entry's place (docs/adr/0065
    /// §6 R6a), the others and where the named entry stands.
    fn holds_placed(&self, member: &str) -> bool {
        self.arms
            .iter()
            .flat_map(|arm| arm.members.iter())
            .any(|m| m.name == member && m.chain.as_ref().is_some_and(|c| c.placed))
    }

    /// The test, on the chain the decode read, that it holds an entry of the
    /// kind `key`.
    fn decoded_has(&self, l: &LangCtx, chain: &str, key: u64) -> String {
        format!(
            "::SCE::Forge::Detail::first_of_kind<{}>({}).has_value()",
            super::rust_source::key_type(&self.struct_name, chain, key),
            l.codec_field_id(chain)
        )
    }

    /// Whether a value may hold no arm of it, so that it holds it as a
    /// `std::optional`.
    fn optional(&self) -> bool {
        self.group.absent.is_some()
    }

    /// Whether an arm of it holds a byte string, a text, a body or a list,
    /// which it copies or moves in, so that it is made as a value holding
    /// bytes is: neither a constant expression nor free of throwing, and moved
    /// where it is handed on.
    fn holds_bytes(&self) -> bool {
        self.members.iter().any(Presented::owns)
    }

    /// What the value holds it as, and presents it as.
    fn holds(&self) -> String {
        if self.optional() {
            format!("std::optional<{}>", self.class)
        } else {
            self.class.clone()
        }
    }

    /// What a source's read of it is: `R` itself, or the type an optional `R`
    /// holds where it is there.
    fn held_of(&self, read: &str) -> String {
        if self.optional() {
            format!("typename std::decay_t<{read}>::value_type")
        } else {
            format!("std::decay_t<{read}>")
        }
    }

    /// The test, on the gates' locals of the decode, that the gates hold the
    /// values of `arm`: a flag input by its parameter, a one-bit flag of the
    /// codec's own by its carrier.
    fn decode_test(&self, arm: &GroupArm, model: &CodecModel, l: &LangCtx) -> String {
        let tests: Vec<String> = self
            .group
            .gates
            .iter()
            .zip(&arm.values)
            .map(|(gate, value)| {
                let cmp = if *value { "!=" } else { "==" };
                match gate {
                    GateVar::Input(input) => format!(
                        "(({} & 0x01) {cmp} 0)",
                        filters::to_snake_case(input.clone())
                    ),
                    GateVar::Flag { carrier, flag } => {
                        let bit = model
                            .fields
                            .iter()
                            .find(|f| f.id == *carrier)
                            .and_then(|f| f.flags.iter().find(|fl| fl.name == *flag))
                            .map(|fl| fl.bit)
                            .expect("a gate's flag is a flag of the codec's carrier");
                        format!("((({} >> {bit}) & 0x1) {cmp} 0)", l.codec_field_id(carrier))
                    }
                    // A membership holds where the chain the decode read holds an
                    // entry of the kind.
                    GateVar::Member { chain, key, .. } => {
                        let has = self.decoded_has(l, chain, *key);
                        if *value {
                            has
                        } else {
                            format!("!{has}")
                        }
                    }
                }
            })
            .collect();
        tests.join(" && ")
    }

    /// The gates of the group, as the document names them.
    fn label(&self) -> String {
        self.group
            .gates
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(" || ")
    }

    /// The value of the gate `gate` of the group, where `held` is the group as
    /// the value holds it or a source presents it: for a group of one side,
    /// the side its arm gives it while the arm is there and the other side
    /// while it is not; for a sum, the value the arm there gives it, or the
    /// one the gates hold while no arm is.
    fn gate_value(&self, gate: &GateVar, held: &str) -> String {
        let index = self
            .group
            .gates
            .iter()
            .position(|g| g == gate)
            .expect("a gate of the group decides it");
        if let [arm] = self.group.arms.as_slice() {
            let (set, clear) = if arm.values[index] { (1, 0) } else { (0, 1) };
            return format!("static_cast<std::uint8_t>({held}.has_value() ? {set} : {clear})");
        }
        let which = if self.optional() {
            format!("{held}->index()")
        } else {
            format!("{held}.index()")
        };
        let set: Vec<String> = self
            .group
            .arms
            .iter()
            .enumerate()
            .filter(|(_, arm)| arm.values[index])
            .map(|(i, _)| format!("{which} == {i}u"))
            .collect();
        let in_arm = if set.is_empty() {
            "0".to_string()
        } else {
            format!("({}) ? 1 : 0", set.join(" || "))
        };
        match &self.group.absent {
            Some(absent) => format!(
                "static_cast<std::uint8_t>(!{held}.has_value() ? {} : ({in_arm}))",
                u8::from(absent[index])
            ),
            None => format!("static_cast<std::uint8_t>({in_arm})"),
        }
    }

    /// The member whose field is `id`, where the group holds it.
    fn member(&self, id: &str) -> Option<&Presented<'p>> {
        self.members.iter().find(|m| m.field.id == id)
    }

    /// The statements of a member function of the value that answers the
    /// entries, each an `entry`, of the chain `id` off the arm the value holds
    /// ([`entries_read`]): the arm's chain in whichever form it holds it, and
    /// none where the value holds no arm that does. No chain shares its count
    /// with another list, since it ends where an entry says so, so an arm holds
    /// it as a member of its own.
    fn entries_read(&self, id: &str, entry: &str) -> String {
        let name = &self.name;
        let read = |arm: &ArmPart<'_>, held: &str| {
            arm.members.iter().find(|m| m.field.id == id).map(|m| {
                format!(
                    "return ::SCE::Forge::entries_of<{entry}>({held}->{}());",
                    m.name
                )
            })
        };
        let mut out = format!("        const auto& _held = {name}();\n");
        if let [arm] = self.arms.as_slice() {
            let read = read(arm, "_held").expect("the one arm of a group holds its members");
            out.push_str(&format!("        if (_held) {{ {read} }}\n"));
        } else {
            let sum = if self.optional() {
                out.push_str("        if (!_held) { return {}; }\n");
                "&*_held"
            } else {
                "&_held"
            };
            for (i, arm) in self.arms.iter().enumerate() {
                if let Some(read) = read(arm, "_arm") {
                    out.push_str(&format!(
                        "        if (const auto* _arm = std::get_if<{i}>({sum})) {{ {read} }}\n"
                    ));
                }
            }
        }
        out + "        return {};\n"
    }

    /// What `member`, a list an arm of the group holds held to a law, says
    /// through `said` of the list, read off the group a source presents, which
    /// the reader binds as `_r_<group>` (docs/adr/0065 §6 R4b, R8): `said` of
    /// the list where the value holds an arm that holds it, as a member of its
    /// own or with the list it shares its count with (R5), and nothing where it
    /// holds another arm or none. Where it is not `partly` said, every arm
    /// holds the list, and the answer is no `std::optional`.
    fn said_off_arms(&self, member: &str, partly: bool, said: &dyn Fn(&str) -> String) -> String {
        let held = format!("_r_{}", self.name);
        let mut answer = String::from("(");
        for (i, arm) in self.arms.iter().enumerate() {
            // The arm the value holds where it holds this one, and the test
            // that it does.
            let (test, value) = if !self.group.is_sum() {
                (format!("{held}.has_value()"), format!("(*{held})"))
            } else if self.optional() {
                (
                    format!("({held}.has_value() && {held}->index() == {i}u)"),
                    format!("std::get<{i}>(*{held})"),
                )
            } else {
                (
                    format!("{held}.index() == {i}u"),
                    format!("std::get<{i}>({held})"),
                )
            };
            let read = arm.members.iter().find_map(|m| {
                if m.name == member {
                    return Some(format!("source::{member}({value})"));
                }
                let lists = m.aligned.as_ref()?;
                let side = if lists.first == member {
                    "first"
                } else if lists.second == member {
                    "second"
                } else {
                    return None;
                };
                Some(format!("source::{}({value}).{side}()", m.name))
            });
            let Some(read) = read else { continue };
            let start = said(&read);
            if partly {
                answer.push_str(&format!("{test} ? std::optional<std::uint8_t>({start}) : "));
            } else {
                answer.push_str(&format!("{test} ? {start} : "));
            }
        }
        if partly {
            answer.push_str("std::optional<std::uint8_t>{})");
        } else {
            answer.push_str("std::uint8_t{0})");
        }
        answer
    }

    /// When the value holds `arm`, in words: each gate and whether it holds.
    fn condition(&self, arm: &GroupArm) -> String {
        self.group
            .gates
            .iter()
            .zip(&arm.values)
            .map(|(gate, value)| {
                if *value {
                    format!("`{gate}` holds")
                } else {
                    format!("`{gate}` does not hold")
                }
            })
            .collect::<Vec<_>>()
            .join(" and ")
    }

    /// The classes of its arms, each made by its constructor and read by its
    /// accessors as the codec's value is (ADR 0059 §5), and for a sum the
    /// variant of them.
    fn class_text(&self) -> String {
        let label = self.label();
        if let [arm] = self.arms.as_slice() {
            let side = if arm.arm.values.iter().all(|v| *v) {
                "holds"
            } else {
                "does not hold"
            };
            return arm.class_text(&format!(
                "/// The fields `{label}` decides (docs/adr/0065 §6 R4b), present together while\n\
                 /// `{label}` {side}: a value holds all of them or none, and its encode derives the\n\
                 /// gate from which.\n"
            ));
        }
        let mut out = String::new();
        for arm in &self.arms {
            out.push_str(&arm.class_text(&format!(
                "/// The fields `{label}` decides (docs/adr/0065 §6 R4b, R4c) present while {}.\n",
                self.condition(arm.arm)
            )));
        }
        let none = if self.optional() {
            " or none of them"
        } else {
            ""
        };
        out.push_str(&format!(
            "/// The fields `{label}` decides (docs/adr/0065 §6 R4b, R4c): a value holds one\n\
             /// arm{none}, and its encode derives the gates from which.\n\
             using {} = std::variant<{}>;\n\n",
            self.class,
            self.arms
                .iter()
                .map(|arm| arm.class.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ));
        out
    }

    /// The traits, of the codec's namespace, that say whether a type presents
    /// each member of an arm, and whether what a source presents for the group
    /// is the shape the value holds it in of such types: a `std::optional` of
    /// one for a group of one side, a `std::variant` of one for each arm, in
    /// the arms' order, for a sum.
    fn traits(&self) -> String {
        let name = &self.name;
        let label = self.label();
        // What a list among the members is, wherever an arm presents it.
        let mut out: String = self
            .members
            .iter()
            .filter_map(Presented::entries_trait)
            .collect();
        // What two lists of one count are, wherever an arm presents them.
        let mut pairs: Vec<&str> = Vec::new();
        for (_, m, lists) in self.aligned() {
            if pairs.contains(&m.name.as_str()) {
                continue;
            }
            pairs.push(m.name.as_str());
            out.push_str(&format!(
                "/// Whether `R` is what a source may present for `{pair}`, two lists of one\n\
                 /// count (docs/adr/0065 §6 R5): an `Aligned` of a list `is_{first}_list`\n\
                 /// accepts and one `is_{second}_list` accepts.\n\
                 template <class R>\n\
                 struct is_{pair}_aligned : std::false_type {{}};\n\
                 template <class A, class B>\n\
                 struct is_{pair}_aligned<::SCE::Forge::Aligned<A, B>>\n\
                 \x20   : std::conjunction<is_{first}_list<A>, is_{second}_list<B>> {{}};\n\n",
                pair = m.name,
                first = lists.first,
                second = lists.second
            ));
        }
        // What the chain is in each arm, of the kinds the arm says of it.
        let mut chains: Vec<&str> = Vec::new();
        for m in self.arms.iter().flat_map(|arm| arm.members.iter()) {
            let Some(chain) = &m.chain else { continue };
            if chains.contains(&chain.trait_name.as_str()) {
                continue;
            }
            chains.push(chain.trait_name.as_str());
            if chain.placed {
                out.push_str(&format!(
                    "/// Whether `R` is what a source may present for `{member}` where the one gate\n\
                     /// on a bare entry holds (docs/adr/0065 §6 R6a): a `Placed` of the entry's\n\
                     /// kind, held to a bound within the chain's, of any list of the others,\n\
                     /// each a source of the entry codec.\n\
                     template <class R>\n\
                     struct {trait_name} : std::false_type {{}};\n\
                     template <class L, std::size_t Max>\n\
                     struct {trait_name}<::SCE::Forge::Placed<L, {key}, Max>>\n\
                     \x20   : std::conjunction<std::bool_constant<Max <= {most}>,\n\
                     \x20                      {ns}::is_source<::SCE::Forge::Detail::ElementOf<L>>> {{}};\n\n",
                    member = m.name,
                    trait_name = chain.trait_name,
                    key = chain.holds[0],
                    most = chain.most,
                    ns = chain.namespace
                ));
                continue;
            }
            out.push_str(&format!(
                "/// Whether `R` is what a source may present for `{member}` where the chain holds\n\
                 /// an entry of each kind of `{holds}` and of none of `{lacks}`\n\
                 /// (docs/adr/0065 §6 R6b): a `Chain` of those kinds, held to bounds within its\n\
                 /// own, of any list, each entry a source of the entry codec.\n\
                 template <class R>\n\
                 struct {trait_name} : std::false_type {{}};\n\
                 template <class L, std::size_t Max, std::size_t Min>\n\
                 struct {trait_name}<::SCE::Forge::Chain<L, {holds}, {lacks}, Max, Min>>\n\
                 \x20   : std::conjunction<::SCE::Forge::Detail::WithinBounds<{most}, {least}, Max, Min>,\n\
                 \x20                      {ns}::is_source<::SCE::Forge::Detail::ElementOf<L>>> {{}};\n\n",
                member = m.name,
                trait_name = chain.trait_name,
                holds = format!("::SCE::Forge::Kinds<{}>", chain.holds.join(", ")),
                lacks = format!("::SCE::Forge::Kinds<{}>", chain.lacks.join(", ")),
                most = chain.most,
                least = chain.least,
                ns = chain.namespace
            ));
            if chain.optional {
                out.push_str(&format!(
                    "/// Whether `R` is what a source may present for `{member}` where the arm may\n\
                     /// hold no chain: a `std::optional` of a type `{trait_name}` accepts.\n\
                     template <class R>\n\
                     struct {present} : std::false_type {{}};\n\
                     template <class C>\n\
                     struct {present}<std::optional<C>> : {trait_name}<C> {{}};\n\n",
                    member = m.name,
                    trait_name = chain.trait_name,
                    present = chain.presented_trait()
                ));
            }
        }
        for arm in &self.arms {
            out.push_str(&arm.members_traits());
        }
        if let [arm] = self.arms.as_slice() {
            out.push_str(&format!(
                "/// Whether `R` is what a source may present for `{name}`, the fields `{label}`\n\
                 /// decides: a `std::optional` of a type `{trait_name}` accepts.\n\
                 template <class R>\n\
                 struct is_{name}_group : std::false_type {{}};\n\
                 template <class G>\n\
                 struct is_{name}_group<std::optional<G>> : {trait_name}<G> {{}};\n\n",
                trait_name = arm.members_trait
            ));
            return out;
        }
        let params: Vec<String> = (0..self.arms.len())
            .map(|i| format!("class G{i}"))
            .collect();
        let args: Vec<String> = (0..self.arms.len()).map(|i| format!("G{i}")).collect();
        let mut accepts: Vec<String> = self
            .arms
            .iter()
            .enumerate()
            .map(|(i, arm)| format!("{}<G{i}>", arm.members_trait))
            .collect();
        // A body or a list the encode keeps is kept as one type, so every arm
        // that holds it presents it as the type the first one does, as the Rust
        // group holds it as one type parameter in every arm.
        // Two lists of one count that more than one arm holds likewise.
        let kept_names = self
            .members
            .iter()
            .filter(|m| m.kept_as_read())
            .map(|m| m.name.as_str())
            .chain(pairs.iter().copied());
        let mut kept_alike: Vec<String> = Vec::new();
        for name in kept_names {
            let holding: Vec<usize> = self
                .arms
                .iter()
                .enumerate()
                .filter(|(_, arm)| arm.members.iter().any(|a| a.name == name))
                .map(|(i, _)| i)
                .collect();
            // A list one arm holds as a member of its own and another holds
            // with the list it shares its count with is kept as one type too:
            // the type the first arm presents it as, which the list the other
            // arm's two present converts to.
            if let Some(first) = holding.first() {
                for (index, pair, lists) in self.aligned() {
                    let side = if lists.first == name {
                        "first"
                    } else if lists.second == name {
                        "second"
                    } else {
                        continue;
                    };
                    let alike = format!("is_{name}_kept_alike_in_{}", pair.name);
                    let plain = format!("decltype(source::{name}(std::declval<const A&>()))");
                    let held = format!(
                        "decltype(std::declval<const std::decay_t<decltype(source::{}(std::declval<const B&>()))>&>().{side}())",
                        pair.name
                    );
                    if !kept_alike.contains(&alike) {
                        kept_alike.push(alike.clone());
                        out.push_str(&format!(
                            "/// Whether `A` presents `{name}` as the type the two lists of one count\n\
                             /// `B` presents hold it as, which converts to what `A` presents.\n\
                             template <class A, class B, class = void>\n\
                             struct {alike} : std::false_type {{}};\n\
                             template <class A, class B>\n\
                             struct {alike}<A, B, std::void_t<{plain}, {held}>>\n\
                             \x20   : std::conjunction<std::is_same<std::decay_t<{plain}>, std::decay_t<{held}>>,\n\
                             \x20                      std::is_convertible<{held}, {plain}>> {{}};\n\n"
                        ));
                    }
                    accepts.push(format!("{alike}<G{first}, G{index}>"));
                }
            }
            if let [first, rest @ ..] = holding.as_slice() {
                if !rest.is_empty() && self.holds_chain(name) {
                    // A chain each arm holds as a type of its own kinds is kept
                    // as the list it holds: every arm presents that one list.
                    let member = name;
                    let read = |ty: &str| {
                        format!("decltype(source::{member}(std::declval<const {ty}&>()))")
                    };
                    let inner = |ty: &str| format!("::SCE::Forge::Detail::InnerRead<{}>", read(ty));
                    out.push_str(&format!(
                        "/// Whether `A` and `B` both present `{member}` as a chain of one list, kept\n\
                         /// alike.\n\
                         template <class A, class B, class = void>\n\
                         struct is_{member}_read_alike : std::false_type {{}};\n\
                         template <class A, class B>\n\
                         struct is_{member}_read_alike<A, B, std::void_t<{}, {}>>\n\
                         \x20   : std::is_same<{}, {}> {{}};\n\n",
                        inner("A"),
                        inner("B"),
                        inner("A"),
                        inner("B")
                    ));
                } else if !rest.is_empty() {
                    let member = name;
                    let read = |ty: &str| {
                        format!("decltype(source::{member}(std::declval<const {ty}&>()))")
                    };
                    out.push_str(&format!(
                        "/// Whether `A` and `B` both present `{member}`, as one type.\n\
                         template <class A, class B, class = void>\n\
                         struct is_{member}_read_alike : std::false_type {{}};\n\
                         template <class A, class B>\n\
                         struct is_{member}_read_alike<A, B, std::void_t<{}, {}>>\n\
                         \x20   : std::is_same<{}, {}> {{}};\n\n",
                        read("A"),
                        read("B"),
                        read("A"),
                        read("B")
                    ));
                }
                for i in rest {
                    accepts.push(format!("is_{name}_read_alike<G{first}, G{i}>"));
                }
            }
        }
        let variant = format!("std::variant<{}>", args.join(", "));
        let (shape, of) = if self.optional() {
            (
                format!("std::optional<{variant}>"),
                "a `std::optional` of a `std::variant`",
            )
        } else {
            (variant, "a `std::variant`")
        };
        out.push_str(&format!(
            "/// Whether `R` is what a source may present for `{name}`, the fields `{label}`\n\
             /// decides: {of} of a type for each arm, in order, that presents its fields.\n\
             template <class R>\n\
             struct is_{name}_group : std::false_type {{}};\n\
             template <{}>\n\
             struct is_{name}_group<{shape}>\n\
             \x20   : std::conjunction<{}> {{}};\n\n",
            params.join(", "),
            accepts.join(", ")
        ));
        out
    }

    /// What a source's read of it must be.
    fn source_requirement(&self) -> String {
        format!(
            "is_{name}_group<std::decay_t<decltype(source::{name}(std::declval<const S&>()))>>",
            name = self.name
        )
    }

    /// Whether reading it from a source `S`, and each member of each arm off
    /// what that read presents for the arm, throws nothing.
    fn nothrow_requirement(&self) -> String {
        let read = format!("source::{}(std::declval<const S&>())", self.name);
        let held = self.held_of(&format!("decltype({read})"));
        let mut parts = vec![format!("noexcept({read})")];
        let sum = self.group.is_sum();
        for (i, arm) in self.arms.iter().enumerate() {
            let presents = if sum {
                format!("std::variant_alternative_t<{i}, {held}>")
            } else {
                held.clone()
            };
            for m in &arm.members {
                let read = format!("source::{}(std::declval<const {presents}&>())", m.name);
                parts.push(m.member_nothrow(&read));
                // Each of two lists of one count is kept off what the encode
                // kept of the two, as the list it is in every arm.
                if let Some(lists) = &m.aligned {
                    for (list, side) in [(&lists.first, "first"), (&lists.second, "second")] {
                        parts.push(format!(
                            "noexcept(std::declval<::SCE::Forge::Detail::Kept<{}>&>().keep(std::declval<const std::decay_t<decltype({read})>&>().{side}()))",
                            self.kept_read(&held, list)
                        ));
                    }
                }
            }
        }
        parts.join(" && ")
    }

    /// The encode's binding of each member to its local from the arm the value
    /// holds, where it holds one that holds the member: an optional value of
    /// its type (`_e_<member>`), or, for a body or a list, the read kept as
    /// the arms that hold it return it, one type in all of them (`_r_<member>`,
    /// a `::SCE::Forge::Detail::Kept`).
    fn bind_members(&self) -> String {
        let name = &self.name;
        let mut out = format!("        const auto& _r_{name} = source::{name}(src);\n");
        let held = self.held_of(&format!("decltype(_r_{name})"));
        for m in &self.members {
            if m.kept_as_read() {
                out.push_str(&format!(
                    "        ::SCE::Forge::Detail::Kept<{}> _r_{};\n",
                    self.kept_read(&held, &m.name),
                    m.name
                ));
                // Where the named entry of a bare entry's chain stands among
                // the others, where the arm the value holds holds it.
                if self.holds_placed(&m.name) {
                    out.push_str(&format!(
                        "        std::optional<std::size_t> _p_{};\n",
                        m.name
                    ));
                }
            } else {
                out.push_str(&format!(
                    "        std::optional<{}> _e_{};\n",
                    m.view, m.name
                ));
            }
        }
        // Two lists of one count are kept as the arm presents them, and each
        // list read off what is kept, which lives as long as the encode.
        let mut pairs: Vec<&str> = Vec::new();
        for (_, m, _) in self.aligned() {
            if !pairs.contains(&m.name.as_str()) {
                pairs.push(m.name.as_str());
                out.push_str(&format!(
                    "        ::SCE::Forge::Detail::Kept<{}> _r_{};\n",
                    self.kept_read(&held, &m.name),
                    m.name
                ));
            }
        }
        let bind = |indent: &str, from: &str, members: &[Presented<'_>]| {
            members
                .iter()
                .map(|m| {
                    if let Some(lists) = &m.aligned {
                        format!(
                            "{indent}_r_{pair}.keep(source::{pair}({from}));\n\
                             {indent}_r_{first}.keep(_r_{pair}->first());\n\
                             {indent}_r_{second}.keep(_r_{pair}->second());\n",
                            pair = m.name,
                            first = lists.first,
                            second = lists.second
                        )
                    } else if let Some(chain) = &m.chain {
                        // A chain the arm may hold none of is kept where it is
                        // there; the read it is bound to lives through the keep.
                        if chain.optional {
                            format!(
                                "{indent}if (const auto& _c_{member} = source::{member}({from})) {{\n\
                                 {indent}    _r_{member}.keep(_c_{member}->inner());\n\
                                 {indent}}}\n",
                                member = m.name
                            )
                        } else if chain.placed {
                            // A bare entry's place keeps the others and where
                            // the named entry stands among them.
                            format!(
                                "{indent}{{\n\
                                 {indent}    const auto& _c_{member} = source::{member}({from});\n\
                                 {indent}    _r_{member}.keep(_c_{member}.rest());\n\
                                 {indent}    _p_{member} = _c_{member}.place();\n\
                                 {indent}}}\n",
                                member = m.name
                            )
                        } else {
                            format!(
                                "{indent}_r_{member}.keep(source::{member}({from}).inner());\n",
                                member = m.name
                            )
                        }
                    } else if m.kept_as_read() {
                        format!(
                            "{indent}_r_{member}.keep(source::{member}({from}));\n",
                            member = m.name
                        )
                    } else {
                        format!(
                            "{indent}_e_{member} = static_cast<{view}>(source::{member}({from}));\n",
                            member = m.name,
                            view = m.view
                        )
                    }
                })
                .collect::<String>()
        };
        if let [arm] = self.arms.as_slice() {
            out.push_str(&format!("        if (_r_{name}) {{\n"));
            out.push_str(&bind("            ", &format!("*_r_{name}"), &arm.members));
            out.push_str("        }\n");
            return out;
        }
        let (open, variant, indent, close) = if self.optional() {
            (
                format!("        if (_r_{name}) {{\n"),
                format!("&*_r_{name}"),
                "            ",
                "        }\n",
            )
        } else {
            (String::new(), format!("&_r_{name}"), "        ", "")
        };
        out.push_str(&open);
        for (i, arm) in self.arms.iter().enumerate() {
            if arm.members.is_empty() {
                continue;
            }
            out.push_str(&format!(
                "{indent}if (const auto* _a = std::get_if<{i}>({variant})) {{\n"
            ));
            out.push_str(&bind(&format!("{indent}    "), "*_a", &arm.members));
            out.push_str(&format!("{indent}}}\n"));
        }
        out.push_str(close);
        out
    }

    /// The decode's making of the group from the members it read: for a
    /// group of one side, its arm where every member is there; for a sum, the
    /// arm whose values the gates the decode read hold. A byte string, a text
    /// or a list is taken as its bound's view of what was read (`_b_<member>`),
    /// and a body the decode read is moved in; a member the decode reads
    /// whatever the gate holds, such as a length the side without its bytes
    /// states, as it was read.
    fn decoded(&self, model: &CodecModel, l: &LangCtx) -> String {
        let (holds, name) = (self.holds(), &self.name);
        // Two lists of one count are made of the two lists the decode read by
        // the one count, which are then of one count: a frame that read them
        // apart would have held more entries in one of them than the count.
        let pairs_made = |arm: &ArmPart<'_>, indent: &str| {
            arm.members
                .iter()
                .filter_map(|m| m.aligned.as_ref().map(|lists| (m, lists)))
                .map(|(m, lists)| {
                    format!(
                        "{indent}const auto _al_{pair} = {view}::make(*_b_{first}, *_b_{second});\n\
                         {indent}if (!_al_{pair}) {{\n\
                         {indent}    return ::SCE::Forge::CodecError::TooManyElements;\n\
                         {indent}}}\n",
                        pair = m.name,
                        view = m.view,
                        first = lists.first,
                        second = lists.second
                    )
                })
                .chain(
                    arm.members
                        .iter()
                        .filter_map(|m| m.chain.as_ref().map(|chain| (m, chain)))
                        .map(|(m, chain)| {
                            // The chain the decode read, which holds the kinds the
                            // gates it chose the arm by test: the arm's chain, as
                            // its type says; where the arm may hold none, the
                            // chain where the decode read one.
                            if chain.placed {
                                // A bare entry's place: the first entry of the
                                // kind, which the gate the arm was chosen by
                                // found, is the named one, and the others are
                                // held apart from it.
                                format!(
                                    "{indent}std::vector<{entry}> _rest_{name}(_b_{name}->inner().begin(), _b_{name}->inner().end());\n\
                                     {indent}const auto _at_{name} = ::SCE::Forge::Detail::first_of_kind<{key}>(_rest_{name});\n\
                                     {indent}if (!_at_{name}) {{\n\
                                     {indent}    return ::SCE::Forge::CodecError::PresentIfMismatch;\n\
                                     {indent}}}\n\
                                     {indent}_rest_{name}.erase(_rest_{name}.begin() + static_cast<std::ptrdiff_t>(*_at_{name}));\n\
                                     {indent}const auto _ch_{name} = {view}::make(::SCE::Forge::Span<const {entry}>(_rest_{name}.data(), _rest_{name}.size()), *_at_{name});\n\
                                     {indent}if (!_ch_{name}) {{\n\
                                     {indent}    return ::SCE::Forge::CodecError::TooManyElements;\n\
                                     {indent}}}\n",
                                    name = m.name,
                                    view = chain.view,
                                    key = chain.holds[0],
                                    entry = chain.entry
                                )
                            } else if chain.optional {
                                format!(
                                    "{indent}std::optional<{view}> _ch_{name};\n\
                                     {indent}if (_b_{name}) {{\n\
                                     {indent}    _ch_{name} = {view}::make(_b_{name}->inner());\n\
                                     {indent}    if (!_ch_{name}) {{\n\
                                     {indent}        return ::SCE::Forge::CodecError::PresentIfMismatch;\n\
                                     {indent}    }}\n\
                                     {indent}}}\n",
                                    name = m.name,
                                    view = chain.view
                                )
                            } else {
                                format!(
                                    "{indent}const auto _ch_{name} = {view}::make(_b_{name}->inner());\n\
                                     {indent}if (!_ch_{name}) {{\n\
                                     {indent}    return ::SCE::Forge::CodecError::PresentIfMismatch;\n\
                                     {indent}}}\n",
                                    name = m.name,
                                    view = chain.view
                                )
                            }
                        }),
                )
                .collect::<String>()
        };
        // A member read optionally is there where its value is, and two lists
        // of one count where both are.
        let read_optionally = |list: &str| {
            self.members
                .iter()
                .any(|m| m.name == list && m.read_optionally())
        };
        let args = |arm: &ArmPart<'_>| {
            arm.members
                .iter()
                .map(|m| {
                    if m.aligned.is_some() {
                        return format!("*_al_{}", m.name);
                    }
                    if let Some(chain) = &m.chain {
                        return if chain.optional {
                            format!("_ch_{}", m.name)
                        } else {
                            format!("*_ch_{}", m.name)
                        };
                    }
                    let read = if m.read_optionally() {
                        format!("*{}", m.name)
                    } else {
                        m.name.clone()
                    };
                    if m.bytes || m.list.is_some() {
                        format!("*_b_{}", m.name)
                    } else if m.body.is_some() {
                        format!("std::move({read})")
                    } else {
                        read
                    }
                })
                .collect::<Vec<_>>()
        };
        if let [arm] = self.arms.as_slice() {
            let there: Vec<String> = arm
                .members
                .iter()
                .flat_map(|m| match &m.aligned {
                    Some(lists) => vec![lists.first.as_str(), lists.second.as_str()],
                    None => vec![m.name.as_str()],
                })
                .filter(|list| read_optionally(list))
                .map(|list| format!("{list}.has_value()"))
                .collect();
            return format!(
                "        {holds} _g_{name};\n\
                 \x20       if ({there}) {{\n\
                 {pairs}\
                 \x20           _g_{name}.emplace({args});\n\
                 \x20       }}\n",
                there = there.join(" && "),
                pairs = pairs_made(arm, "            "),
                args = args(arm).join(", ")
            );
        }
        // A group with an arm that has no value made by default starts as the
        // arm a value made by default holds, which has one, and is then made
        // the arm the gates hold.
        let made_by_default = self.arms.iter().all(|arm| {
            !arm.members
                .iter()
                .any(|m| m.chain.as_ref().is_some_and(|c| !c.has_default()))
        });
        let mut out = if made_by_default {
            format!("        {holds} _g_{name};\n")
        } else {
            format!("        {holds} _g_{name}{};\n", self.default_init())
        };
        // Side by side, the arm the gates hold leaving them: an `else if` stands
        // within the `if` before it, a level of nesting for each arm that a
        // compiler has to read (docs/adr/0245), and a group has an arm for each
        // way its gates may stand.
        out.push_str("        do {\n");
        for (i, arm) in self.arms.iter().enumerate() {
            let made = if self.optional() {
                let mut all = vec![format!("std::in_place_index<{i}>")];
                all.extend(args(arm));
                format!("_g_{name}.emplace({})", all.join(", "))
            } else {
                format!("_g_{name}.emplace<{i}>({})", args(arm).join(", "))
            };
            out.push_str(&format!(
                "            if ({}) {{\n\
                 {}\
                 \x20               {made};\n\
                 \x20               break;\n\
                 \x20           }}\n",
                self.decode_test(arm.arm, model, l),
                pairs_made(arm, "                ")
            ));
        }
        out.push_str("        } while (false);\n");
        out
    }

    /// The initializer of the group a value made by default holds: none of a
    /// group the value may hold none of, and otherwise the arm present while
    /// no gate holds, where there is one, else the first.
    fn default_init(&self) -> String {
        if self.optional() {
            return "{}".to_string();
        }
        match self
            .group
            .arms
            .iter()
            .position(|arm| arm.values.iter().all(|v| !*v))
        {
            Some(index) if index > 0 => format!("{{std::in_place_index_t<{index}>{{}}}}"),
            _ => "{}".to_string(),
        }
    }
}

impl ArmPart<'_> {
    /// Its class, under the doc comment `doc`.
    fn class_text(&self, doc: &str) -> String {
        let class = &self.class;
        let params: Vec<String> = self
            .members
            .iter()
            .map(|m| format!("{} {}", m.view, m.name))
            .collect();
        // A body is moved in, as the value moves one in.
        let inits: Vec<String> = self
            .members
            .iter()
            .map(|m| {
                if m.body.is_some() {
                    format!("{}(std::move({}))", member(&m.name), m.name)
                } else {
                    format!("{}({})", member(&m.name), m.name)
                }
            })
            .collect();
        let mut out = format!("{doc}class {class} {{\npublic:\n");
        // An arm whose chain holds an entry of some kind has no value made by
        // default: no list of value-made entries holds one. A bare entry's
        // place has one, the named entry alone.
        if !self
            .members
            .iter()
            .any(|m| m.chain.as_ref().is_some_and(|c| !c.has_default()))
        {
            out.push_str(&format!("    {class}() = default;\n"));
        }
        // An arm that holds a byte string, a text, a body or a list copies or
        // moves it in, which may throw and is no constant expression in C++17,
        // as for the value.
        let (constexpr, noexcept) = if self.members.iter().any(Presented::owns) {
            ("", "")
        } else {
            ("constexpr ", " noexcept")
        };
        if !self.members.is_empty() {
            out.push_str(&format!(
                "    /// The value of each field, in declaration order.\n\
                 \x20   {constexpr}{class}({}){noexcept}\n\
                 \x20       : {} {{}}\n",
                params.join(", "),
                inits.join(", ")
            ));
        }
        // A body is presented by reference, as the value presents one; a list
        // or a byte string, as its bound's view of what the arm holds.
        for m in &self.members {
            let constexpr = if m.owns() { "" } else { "constexpr " };
            let view = if m.body.is_some() {
                format!("const {}&", m.view)
            } else {
                m.view.clone()
            };
            out.push_str(&format!(
                "    /// The `{name}` field.\n\
                 \x20   [[nodiscard]] {constexpr}{view} {name}() const noexcept {{ return {held}; }}\n",
                name = m.name,
                held = member(&m.name)
            ));
        }
        if !self.members.is_empty() {
            out.push_str("\nprivate:\n");
            for (m, default) in self.members.iter().zip(&self.defaults) {
                // A chain that holds an entry of some kind has no value made by
                // default, and is made by the arm's constructor alone; a bare
                // entry's place has one. An enum starts at its first value.
                let init = if m.chain.as_ref().is_some_and(|c| !c.has_default()) {
                    String::new()
                } else if let Some(first) = default {
                    format!("{{{first}}}")
                } else {
                    "{}".to_string()
                };
                out.push_str(&format!("    {} {}{init};\n", m.held, member(&m.name)));
            }
        }
        out.push_str("};\n\n");
        out
    }

    /// The trait that says whether a type presents each of its members, each
    /// as [`Presented::member_requirements`] asks.
    fn members_traits(&self) -> String {
        let read =
            |m: &Presented<'_>| format!("decltype(source::{}(std::declval<const G&>()))", m.name);
        let reads: Vec<String> = self.members.iter().map(read).collect();
        let converts: Vec<String> = self
            .members
            .iter()
            .flat_map(|m| m.member_requirements(&read(m)))
            .collect();
        let (class, trait_name) = (&self.class, &self.members_trait);
        if self.members.is_empty() {
            return format!(
                "/// Whether `G` presents every field of `{class}`, which has none.\n\
                 template <class G>\n\
                 struct {trait_name} : std::true_type {{}};\n"
            );
        }
        format!(
            "/// Whether `G` presents every field of `{class}`, each convertible to its type.\n\
             template <class G, class = void>\n\
             struct {trait_name} : std::false_type {{}};\n\
             template <class G>\n\
             struct {trait_name}<G, std::void_t<{}>>\n\
             \x20   : std::conjunction<{}> {{}};\n",
            reads.join(", "),
            converts.join(", ")
        )
    }
}

/// An element of a printed value, or a group of its elements, in the order its
/// fields are declared: the order of its constructor's parameters.
enum Part {
    /// The element at this place among the plan's elements.
    Element(usize),
    /// The group at this place among the plan's groups.
    Group(usize),
}

/// The parts of a value of the codec `plan` in the order their fields are
/// declared: each element where its field is, and each group where its first
/// member is. The value's constructor takes them in this order, the arm a
/// variant holds after them, and a byte case makes the value by it.
fn declared_parts(plan: &EncodePlan<'_>) -> Vec<Part> {
    let fields = &plan.model.fields;
    let position = |id: &str| fields.iter().position(|f| f.id == id);
    let mut parts: Vec<(usize, Part)> = plan
        .elements
        .iter()
        .enumerate()
        .map(|(index, e)| {
            let at = position(e.field.id.as_str()).expect("an element is a field of the codec");
            (at, Part::Element(index))
        })
        .chain(plan.groups().iter().enumerate().map(|(index, group)| {
            let at = group
                .fields()
                .into_iter()
                .filter_map(position)
                .min()
                .expect("a group holds a member");
            (at, Part::Group(index))
        }))
        .collect();
    parts.sort_by_key(|(at, _)| *at);
    parts.into_iter().map(|(_, part)| part).collect()
}

impl<'p> Presented<'p> {
    /// Whether the decode reads it into a `std::optional` local: a field of its
    /// own gate. A member of a group the decode reads whatever the gate holds,
    /// such as a length the side without its bytes states, is read as it is.
    fn read_optionally(&self) -> bool {
        self.field.present_if.is_some()
    }

    /// Whether it is held as what owns what it holds (a byte string, a text, a
    /// body or a list), copied or moved in, so that what holds it is made as a
    /// value holding bytes is: neither a constant expression nor free of
    /// throwing.
    fn owns(&self) -> bool {
        self.bytes || self.body.is_some() || self.list.is_some() || self.aligned.is_some()
    }

    /// Whether the encode keeps it as the source presents it, where it is a
    /// member of a group: a body or a list, which it reads through the codec
    /// it holds rather than converts, or two lists of one count, whose lists
    /// it reads off what it keeps.
    fn kept_as_read(&self) -> bool {
        self.body.is_some() || self.list.is_some() || self.aligned.is_some()
    }

    /// Whether what it is presented as has a value made by default: an absent
    /// one where a gate decides it, and otherwise the fewest elements its
    /// bound admits. A view holds no elements of its own, so a byte string, a
    /// text or a list viewed has one only where its bound admits none
    /// (`Bounded`'s default, sce/forge/bounded.h).
    fn presented_has_default(&self) -> bool {
        self.optional || self.least == 0
    }

    /// What it is presented as: its accessor's type, its constructor's
    /// parameter, and what a source's read of it converts to.
    fn presented(&self) -> String {
        if self.optional {
            format!("std::optional<{}>", self.view)
        } else {
            self.view.clone()
        }
    }

    /// What the value holds it as.
    fn holds(&self) -> String {
        if self.optional {
            format!("std::optional<{}>", self.held)
        } else {
            self.held.clone()
        }
    }

    /// Whether the encode reads it once, into `_e_<name>`, before it writes:
    /// a byte string is viewed within its bound, and an optional value is
    /// tested before it is written, so each is read once and kept.
    fn kept(&self) -> bool {
        self.bytes || self.optional
    }

    /// The local the encode holds it in once read: a body or a list as the
    /// source presents it (`_r_<name>`), anything else as what it is presented
    /// as (`_e_<name>`). For an optional element it is what is tested present.
    fn local(&self) -> String {
        if self.body.is_some() || self.list.is_some() {
            format!("_r_{}", self.name)
        } else {
            format!("_e_{}", self.name)
        }
    }

    /// Whether a source `src` presents it, an element a gate decides: a body
    /// is presented as an optional source of its codec, tested as it is; any
    /// other element as what it is presented as.
    fn source_has_value(&self) -> String {
        if self.body.is_some() {
            format!("source::{}(src).has_value()", self.name)
        } else {
            format!(
                "static_cast<{}>(source::{}(src)).has_value()",
                self.presented(),
                self.name
            )
        }
    }

    /// The statements that read it once off the source `src` into its local
    /// ([`Presented::local`]), where it is read before it is written: a body
    /// or a list kept as the source presents it, and a byte string, a text or
    /// an optional value read and taken as what it is presented as; none for
    /// any other element, which is read where it is written. What a read of
    /// what the value derives from it reads it by too ([`wire_function`]).
    fn read_once(&self) -> String {
        if self.body.is_some() || self.list.is_some() {
            format!(
                "        const auto& _r_{name} = source::{name}(src);\n",
                name = self.name
            )
        } else if self.kept() {
            format!(
                "        const auto& _r_{name} = source::{name}(src);\n\
                 \x20       const {presented} _e_{name} = _r_{name};\n",
                name = self.name,
                presented = self.presented()
            )
        } else {
            String::new()
        }
    }

    /// The trait, of the codec's namespace, that says whether what a source
    /// presents for a body a gate decides is a `std::optional` of a source of
    /// the body's codec; `None` for an element that is no such body.
    fn body_trait(&self) -> Option<String> {
        let held = self.body.as_ref().filter(|_| self.optional)?;
        Some(format!(
            "/// Whether `R` is what a source may present for `{name}`, a body a gate\n\
             /// decides: a `std::optional` of a source of the body's codec.\n\
             template <class R>\n\
             struct is_{name}_body : std::false_type {{}};\n\
             template <class B>\n\
             struct is_{name}_body<std::optional<B>> : {ns}::is_source<B> {{}};\n\n",
            name = self.name,
            ns = held.namespace
        ))
    }

    /// `element` as the value presents it; `law`, for a list whose entries
    /// say inputs it hands them, the type of the law it holds them to.
    fn of(
        element: &crate::forge::encode_plan::Element<'p>,
        l: &LangCtx,
        imports: &[ImportContext],
        law: Option<String>,
    ) -> Self {
        let name = l.codec_field_id(&element.field.id);
        // A gated element, and a number the value states only while its
        // content is absent, which it presents as no value the rest of the
        // time (docs/adr/0058 §1).
        let optional = element.presence.optional();
        match &element.value {
            Value::Body { codec } => {
                let (class, namespace) = held_codec(imports, codec);
                Presented {
                    field: element.field,
                    name,
                    view: class.to_string(),
                    held: class.to_string(),
                    bytes: false,
                    text: false,
                    optional,
                    least: 0,
                    body: Some(HeldCodec {
                        namespace: namespace.to_string(),
                        alias: (*codec).to_string(),
                    }),
                    list: None,
                    law: None,
                    aligned: None,
                    chain: None,
                }
            }
            Value::List { codec, bound, .. } => {
                let (class, namespace) = held_codec(imports, codec);
                let bounds = bounds_args(bound);
                let view = format!("::SCE::Forge::List<{class}, {bounds}>");
                let held = format!("::SCE::Forge::Bounded<std::vector<{class}>, {bounds}>");
                let (view, held) = match &law {
                    Some(law) => (
                        format!("::SCE::Forge::Lawful<{view}, {law}>"),
                        format!("::SCE::Forge::Lawful<{held}, {law}>"),
                    ),
                    None => (view, held),
                };
                Presented {
                    field: element.field,
                    name,
                    view,
                    held,
                    bytes: false,
                    text: false,
                    optional,
                    least: bound.least,
                    body: None,
                    list: Some((
                        HeldCodec {
                            namespace: namespace.to_string(),
                            alias: (*codec).to_string(),
                        },
                        bounds,
                    )),
                    law,
                    aligned: None,
                    chain: None,
                }
            }
            Value::Bytes(bound) | Value::Text(bound) => {
                let text = matches!(element.value, Value::Text(_));
                let bounds = bounds_args(bound);
                let (view, list) = if text {
                    ("Text", "std::string")
                } else {
                    ("Bytes", "std::vector<std::uint8_t>")
                };
                Presented {
                    field: element.field,
                    name,
                    view: format!("::SCE::Forge::{view}<{bounds}>"),
                    held: format!("::SCE::Forge::Bounded<{list}, {bounds}>"),
                    bytes: true,
                    text,
                    optional,
                    least: bound.least,
                    body: None,
                    list: None,
                    law: None,
                    aligned: None,
                    chain: None,
                }
            }
            _ => {
                let ty = l.type_name(&element.field.sce_type).to_string();
                Presented {
                    field: element.field,
                    name,
                    view: ty.clone(),
                    held: ty,
                    bytes: false,
                    text: false,
                    optional,
                    least: 0,
                    body: None,
                    list: None,
                    law: None,
                    aligned: None,
                    chain: None,
                }
            }
        }
    }

    /// The trait, of the codec's namespace, that says whether a list a source
    /// presents for this element lies within its bounds and holds sources of
    /// the entry codec, and for a list a gate decides the one that says it is
    /// a `std::optional` of such a list; `None` for an element that is no list.
    fn list_trait(&self) -> Option<String> {
        let mut out = self.entries_trait()?;
        if self.optional {
            out.push_str(&format!(
                "/// Whether `R` is what a source may present for `{name}`, a list a gate\n\
                 /// decides: a `std::optional` of a list `is_{name}_list` accepts.\n\
                 template <class R>\n\
                 struct is_{name}_present_list : std::false_type {{}};\n\
                 template <class L>\n\
                 struct is_{name}_present_list<std::optional<L>> : is_{name}_list<L> {{}};\n\n",
                name = self.name
            ));
        }
        Some(out)
    }

    /// The trait, of the codec's namespace, that says whether a list a source
    /// presents for this element where it is there (`is_<name>_list`) lies
    /// within its bounds, holds sources of the entry codec and, for a list held
    /// to a law, is held to it; `None` for an element that is no list.
    fn entries_trait(&self) -> Option<String> {
        let (held, bounds) = self.list.as_ref()?;
        let name = &self.name;
        // A list held to a law is a `Lawful` of that law over such a list.
        let entries = if self.law.is_some() {
            format!("is_{name}_bounded")
        } else {
            format!("is_{name}_list")
        };
        let mut out = format!(
            "/// Whether `R` is a list a source may present for `{name}`: held to bounds\n\
             /// within its own, of any type, each entry a source of the entry codec.\n\
             template <class R, class = void>\n\
             struct {entries} : std::false_type {{}};\n\
             template <class R>\n\
             struct {entries}<R, std::enable_if_t<::SCE::Forge::Detail::IsBoundedWithin<R, {bounds}>::value>>\n\
             \x20   : {ns}::is_source<::SCE::Forge::Detail::ElementOf<R>> {{}};\n\n",
            ns = held.namespace
        );
        if let Some(law) = &self.law {
            out.push_str(&format!(
                "/// Whether `R` is a list a source may present for `{name}`: a list\n\
                 /// `{entries}` accepts, held to `{law}` (docs/adr/0065 §6 R8).\n\
                 template <class R>\n\
                 struct is_{name}_list : std::false_type {{}};\n\
                 template <class L>\n\
                 struct is_{name}_list<::SCE::Forge::Lawful<L, {law}>> : {entries}<L> {{}};\n\n"
            ));
        }
        Some(out)
    }

    /// The entries of a list the encode read into its local, as a range: the
    /// list the value holds where a gate leaves it in, read only where it is
    /// tested present.
    fn entries(&self) -> String {
        if self.optional {
            format!("(*_r_{})", self.name)
        } else {
            format!("_r_{}", self.name)
        }
    }

    /// What a source's read of it must be: convertible to what it is
    /// presented as, or, for a body, a source of the codec it holds.
    fn source_requirement(&self) -> String {
        let read = format!("decltype(source::{}(std::declval<const S&>()))", self.name);
        match (&self.body, &self.list) {
            (Some(_), _) if self.optional => format!("is_{}_body<std::decay_t<{read}>>", self.name),
            (Some(held), _) => format!("{}::is_source<std::decay_t<{read}>>", held.namespace),
            (None, Some(_)) if self.optional => {
                format!("is_{}_present_list<std::decay_t<{read}>>", self.name)
            }
            (None, Some(_)) => format!("is_{}_list<std::decay_t<{read}>>", self.name),
            (None, None) => format!("std::is_convertible<{read}, {}>", self.presented()),
        }
    }

    /// Whether reading it from a source `S`, and taking it as what it is
    /// presented as, throws nothing; for a body, whether the read and every
    /// read of the body as a source of its codec throw nothing.
    fn nothrow_requirement(&self) -> String {
        let read = format!("source::{}(std::declval<const S&>())", self.name);
        match (&self.body, &self.list) {
            // An optional body's value is read as a source of the body's codec.
            (Some(held), _) if self.optional => format!(
                "noexcept({read}) && {}::is_nothrow_source<typename std::decay_t<decltype({read})>::value_type>::value",
                held.namespace
            ),
            (Some(held), _) => format!(
                "noexcept({read}) && {}::is_nothrow_source<std::decay_t<decltype({read})>>::value",
                held.namespace
            ),
            // A list's entries are read as sources of the entry codec; an
            // optional list's, off the list it holds.
            (None, Some((held, _))) if self.optional => format!(
                "noexcept({read}) && {}::is_nothrow_source<::SCE::Forge::Detail::ElementOf<typename std::decay_t<decltype({read})>::value_type>>::value",
                held.namespace
            ),
            (None, Some((held, _))) => format!(
                "noexcept({read}) && {}::is_nothrow_source<::SCE::Forge::Detail::ElementOf<std::decay_t<decltype({read})>>>::value",
                held.namespace
            ),
            (None, None) => format!(
                "noexcept(::SCE::Forge::Detail::converts_to<{}>({read}))",
                self.presented()
            ),
        }
    }

    /// What `read`, the type a read of it as a member of a group's arm
    /// returns, must be: a source of the codec of a body, a list
    /// `is_<name>_list` accepts, or what converts to its type. The encode keeps
    /// the view of a byte string or a text past the read, so that read must
    /// present what lives on (`::SCE::Forge::Detail::Lasting`); it keeps a body
    /// or a list as read (`::SCE::Forge::Detail::Kept`).
    fn member_requirements(&self, read: &str) -> Vec<String> {
        if self.aligned.is_some() {
            return vec![format!("is_{}_aligned<std::decay_t<{read}>>", self.name)];
        }
        if let Some(chain) = &self.chain {
            return vec![format!("{}<std::decay_t<{read}>>", chain.presented_trait())];
        }
        match (&self.body, &self.list) {
            (Some(held), _) => vec![format!(
                "{}::is_source<std::decay_t<{read}>>",
                held.namespace
            )],
            (None, Some(_)) => vec![format!("is_{}_list<std::decay_t<{read}>>", self.name)],
            (None, None) => {
                let mut all = vec![format!("std::is_convertible<{read}, {}>", self.view)];
                if self.bytes {
                    all.push(format!("::SCE::Forge::Detail::Lasting<{read}>"));
                }
                all
            }
        }
    }

    /// Whether the encode's read of it as a member of a group's arm, `read`,
    /// and what it does with what the read returns throws nothing: keeping a
    /// body or a list and reading it as sources of its codec, or converting
    /// anything else to its type.
    fn member_nothrow(&self, read: &str) -> String {
        let kept = format!(
            "noexcept(std::declval<::SCE::Forge::Detail::Kept<decltype({read})>&>().keep({read}))"
        );
        // A chain an arm holds is kept as the list it holds, its entries read
        // as sources of its entry codec.
        // An optional one, where it is there.
        if let Some(chain) = &self.chain {
            let list = chain.list_read();
            let inner = if chain.optional {
                format!("({read})->{list}")
            } else {
                format!("{read}.{list}")
            };
            return format!(
                "noexcept(std::declval<::SCE::Forge::Detail::Kept<::SCE::Forge::Detail::InnerRead<decltype({read})>>&>().keep({inner})) && {}::is_nothrow_source<::SCE::Forge::Detail::ElementOf<typename ::SCE::Forge::Detail::ChainOf<std::decay_t<decltype({read})>>::type::list_type>>::value",
                chain.namespace
            );
        }
        // Two lists of one count: each list's entries are read as sources of
        // its entry codec.
        if let Some(lists) = &self.aligned {
            let held = format!("const std::decay_t<decltype({read})>&");
            return format!(
                "{kept} && {}::is_nothrow_source<::SCE::Forge::Detail::ElementOf<std::decay_t<decltype(std::declval<{held}>().first())>>>::value && {}::is_nothrow_source<::SCE::Forge::Detail::ElementOf<std::decay_t<decltype(std::declval<{held}>().second())>>>::value",
                lists.first_namespace, lists.second_namespace
            );
        }
        match (&self.body, &self.list) {
            (Some(held), _) => format!(
                "{kept} && {}::is_nothrow_source<std::decay_t<decltype({read})>>::value",
                held.namespace
            ),
            (None, Some((held, _))) => format!(
                "{kept} && {}::is_nothrow_source<::SCE::Forge::Detail::ElementOf<std::decay_t<decltype({read})>>>::value",
                held.namespace
            ),
            (None, None) => format!(
                "noexcept(::SCE::Forge::Detail::converts_to<{}>({read}))",
                self.view
            ),
        }
    }
}

/// The statements of a member function of the value of `plan`, the class
/// `struct_name`, that answers the entries of its chain `field`, each an
/// `entry`, as a `::SCE::Forge::ChainEntries` (docs/adr/0229, D4): read off the
/// arm of the gate group that holds the chain (docs/adr/0065 §6 R4, R6), or off
/// the chain's own accessor, the runtime's `entries_of` deciding each form
/// either presents it in.
pub(super) fn entries_read(
    plan: &EncodePlan<'_>,
    l: &LangCtx,
    imports: &[ImportContext],
    struct_name: &str,
    field: &CodecField,
    entry: &str,
) -> String {
    let groups = plan.groups();
    match groups.iter().find(|group| group.contains(&field.id)) {
        Some(group) => {
            GroupPart::of(plan, group, l, imports, struct_name).entries_read(&field.id, entry)
        }
        None => format!(
            "        return ::SCE::Forge::entries_of<{entry}>({}());\n",
            l.codec_field_id(&field.id)
        ),
    }
}

/// The C++ text of the codec `plan`, whose class is `struct_name`; the plan is
/// one [`unlowered`] answers `None` for.
pub(super) fn render(
    plan: &EncodePlan<'_>,
    l: &LangCtx,
    imports: &[ImportContext],
    struct_name: &str,
) -> CppSource {
    let elements: Vec<Presented<'_>> = plan
        .elements
        .iter()
        .map(|e| {
            let law = super::rust_source::law_type(&plan.roles, struct_name, &e.field.id);
            Presented::of(e, l, imports, law)
        })
        .collect();
    // Each group of elements one gate decides, held as one element.
    let groups: Vec<GroupPart<'_>> = plan
        .groups()
        .iter()
        .map(|group| GroupPart::of(plan, group, l, imports, struct_name))
        .collect();
    // The elements and the groups in the order their fields are declared.
    let parts = declared_parts(plan);
    let part_name = |part: &Part| match part {
        Part::Element(index) => elements[*index].name.as_str(),
        Part::Group(index) => groups[*index].name.as_str(),
    };
    let mut before = String::new();
    before.push_str(&format!(
        "/// The elements a value of `{struct_name}` presents, each read by name: the\n\
         /// member function where the type has one, otherwise a function the type's own\n\
         /// namespace declares (docs/adr/0081, step 4).\n\
         namespace source {{\n"
    ));
    let variant = VariantPart::of(plan, imports, struct_name);
    // What a source presents, each read by name: every element and group, and
    // the body a variant holds the arm in.
    let mut readers: Vec<&str> = parts.iter().map(part_name).collect();
    if variant.is_some() {
        readers.push("body");
    }
    // What a source presents for a group presents each of its members by name,
    // and an arm that holds two lists of one count presents the two by one.
    let mut reader_names: Vec<&str> = readers.clone();
    for g in &groups {
        let pairs = g.aligned().map(|(_, m, _)| m);
        for m in g.members.iter().chain(pairs) {
            if !reader_names.contains(&m.name.as_str()) {
                reader_names.push(m.name.as_str());
            }
        }
    }
    before.push_str(&source_readers(&reader_names));
    before.push_str("}  // namespace source\n\n");

    let names: Vec<&str> = readers.clone();
    // The kind of entry each gate on a chain's entries asks for, which the
    // chain each arm holds is a `Chain` of (docs/adr/0065 §6 R6b).
    for g in &groups {
        let Some(chain) = g.group.chain() else {
            continue;
        };
        let ns = g
            .members
            .iter()
            .find(|m| m.field.id == chain)
            .and_then(|m| m.list.as_ref())
            .map(|(held, _)| held.namespace.clone())
            .expect("the chain whose memberships are gates is a list of the group");
        for (_, key) in g.group.members() {
            // A bare entry is its identifier alone, which the encode writes
            // where the value holds its place (R6a).
            let (doc, named) = if g.group.member_is_bare() {
                (
                    "which is all of its value (docs/adr/0065 §6 R6a)",
                    named_entry(plan, imports, chain, key),
                )
            } else {
                (
                    "which a value holds where it stands (docs/adr/0065 §6 R6b)",
                    String::new(),
                )
            };
            before.push_str(&format!(
                "/// The kind of entry `{chain}.has(0x{key:X})` names: an entry whose identifier\n\
                 /// is 0x{key:X}, {doc}.\n\
                 struct {key_type} {{\n\
                 \x20   template <class E>\n\
                 \x20   [[nodiscard]] static bool matches(const E& entry) {{\n\
                 \x20       return {identifier} == 0x{key:X}u;\n\
                 \x20   }}\n\
                 {named}\
                 }};\n\n",
                key_type = super::rust_source::key_type(struct_name, chain, key),
                identifier = entry_identifier(plan, l, &ns, chain, "entry")
            ));
        }
    }
    // The laws precede the arms' classes, which hold a list a group holds as a
    // `Lawful` of its law.
    before.push_str(&law_definitions(
        plan,
        imports,
        elements
            .iter()
            .chain(groups.iter().flat_map(|g| g.members.iter())),
        l,
        struct_name,
    ));
    for g in &groups {
        before.push_str(&g.class_text());
    }
    for trait_text in elements
        .iter()
        .filter_map(|e| e.list_trait().or_else(|| e.body_trait()))
    {
        before.push_str(&trait_text);
    }
    for g in &groups {
        before.push_str(&g.traits());
    }
    if let Some(variant) = &variant {
        before.push_str(&variant.traits());
    }
    before.push_str(&format!(
        "/// Whether `S` presents every element of `{struct_name}`, each convertible to\n\
         /// its type (a C++17 trait, ADR 0059 §3).\n\
         template <class S, class = void>\n\
         struct is_source : std::false_type {{}};\n"
    ));
    if names.is_empty() {
        before.push_str("template <class S>\nstruct is_source<S, void> : std::true_type {};\n\n");
    } else {
        let reads: Vec<String> = names
            .iter()
            .map(|n| format!("decltype(source::{n}(std::declval<const S&>()))"))
            .collect();
        let mut converts: Vec<String> = parts
            .iter()
            .map(|part| match part {
                Part::Element(index) => elements[*index].source_requirement(),
                Part::Group(index) => groups[*index].source_requirement(),
            })
            .collect();
        if variant.is_some() {
            converts.push(
                "is_body<std::decay_t<decltype(source::body(std::declval<const S&>()))>>"
                    .to_string(),
            );
        }
        before.push_str(&format!(
            "template <class S>\n\
             struct is_source<S, std::void_t<{}>>\n\
             \x20   : std::conjunction<{}> {{}};\n\n",
            reads.join(", "),
            converts.join(", ")
        ));
    }

    // The encode throws only what a source's reads throw, with the conversion
    // of each to the element's type: the sink's writes throw nothing, and the
    // generated value's accessors are `noexcept`, so its own `encode` is. A
    // type that is no source is not asked, so the encode's `static_assert` is
    // what names its missing elements.
    let nothrow = if names.is_empty() {
        "true".to_string()
    } else {
        parts
            .iter()
            .map(|part| match part {
                Part::Element(index) => elements[*index].nothrow_requirement(),
                Part::Group(index) => groups[*index].nothrow_requirement(),
            })
            .chain(variant.as_ref().map(VariantPart::nothrow_requirement))
            .collect::<Vec<_>>()
            .join(" && ")
    };
    before.push_str(&format!(
        "/// Whether reading every element of a source `S` throws nothing.\n\
         template <class S, class = void>\n\
         struct is_nothrow_source : std::false_type {{}};\n\
         template <class S>\n\
         struct is_nothrow_source<S, std::enable_if_t<is_source<S>::value>>\n\
         \x20   : std::bool_constant<{nothrow}> {{}};\n\n"
    ));
    // The flag inputs the caller hands the encode (docs/adr/0065 §6 R4a), one
    // byte each, named as the template's `encode` names them.
    let input_name = |name: &str| filters::to_snake_case(name.to_string());
    let mut input_params: String = plan
        .given
        .iter()
        .map(|input| format!(", std::uint8_t {}", input_name(&input.name)))
        .collect();
    // The flags a parent may set in place of the ones a value presents, which
    // a chain holding this codec sets on each entry it writes; a caller that
    // sets none passes nothing.
    if !plan.overridable.is_empty() {
        let mut members = String::new();
        for (carrier, def) in &plan.overridable {
            members.push_str(&format!(
                "    /// The `{}` flag of `{}`, where a parent sets it.\n    std::optional<bool> {};\n",
                def.name,
                carrier.id,
                override_member(l, &carrier.id, &def.name)
            ));
        }
        before.push_str(&format!(
            "/// One-bit flags of `{struct_name}` a parent may set in place of the ones a value\n\
             /// presents, such as the flag a chain whose entries are `{struct_name}` ends them\n\
             /// on, which the chain derives from where each entry stands.\n\
             struct Overrides {{\n{members}}};\n\n"
        ));
        input_params.push_str(", const Overrides& overrides = Overrides{}");
    }
    // A codec held here that can refuse a value does so after this codec may
    // have written bytes: the encode then writes into a sink that only counts
    // first (ADR 0058 §3), so the caller's sink is untouched by a refusal.
    let children_refuse = plan
        .totality
        .refusals()
        .iter()
        .any(|r| r.kind == RefusalKind::Child);
    let input_args: String = plan
        .given
        .iter()
        .map(|input| format!(", {}", input_name(&input.name)))
        .chain((!plan.overridable.is_empty()).then(|| ", overrides".to_string()))
        .collect();
    let refuses = if plan.totality.is_total() {
        "It\n\
         /// refuses nothing; what it returns is the sink's own failure, and it\n\
         /// throws only what a read of `src` throws."
    } else {
        "A value\n\
         /// the encoding cannot carry is refused before the first byte is written,\n\
         /// and it throws only what a read of `src` throws."
    };
    let elements_named = if names.is_empty() {
        "none".to_string()
    } else {
        names.join(", ")
    };
    let entry = if children_refuse {
        format!(
            "\x20   template <class S>\n\
             \x20   [[nodiscard]] static std::optional<::SCE::Forge::CodecError> encode_source(const S& src, ::SCE::Forge::SceSink& w{input_params}) noexcept(is_nothrow_source<S>::value) {{\n\
             \x20       static_assert(is_source<S>::value, \"S presents every element of {struct_name}: {elements_named}\");\n\
             \x20       {{\n\
             \x20           ::SCE::Forge::CountingSink _count;\n\
             \x20           if (auto _e = write_source(src, _count{input_args}); _e) return _e;\n\
             \x20       }}\n\
             \x20       return write_source(src, w{input_args});\n\
             \x20   }}\n\n\
             \x20   /// `encode_source` without the count that finds a refusal first.\n\
             \x20   template <class S>\n\
             \x20   [[nodiscard]] static std::optional<::SCE::Forge::CodecError> write_source(const S& src, ::SCE::Forge::SceSink& w{input_params}) noexcept(is_nothrow_source<S>::value) {{\n"
        )
    } else {
        format!(
            "\x20   template <class S>\n\
             \x20   [[nodiscard]] static std::optional<::SCE::Forge::CodecError> encode_source(const S& src, ::SCE::Forge::SceSink& w{input_params}) noexcept(is_nothrow_source<S>::value) {{\n\
             \x20       static_assert(is_source<S>::value, \"S presents every element of {struct_name}: {elements_named}\");\n"
        )
    };
    before.push_str(&format!(
        "/// The encode of `{struct_name}` over any source of it: each element read\n\
         /// through `source`, written as the plan lays it out (docs/adr/0081). {refuses}\n\
         struct Wire {{\n\
         {entry}"
    ));
    if names.is_empty() {
        before.push_str("        (void)src;\n        (void)w;\n");
    }
    // The body a variant holds the arm in is read once, as the source of the
    // arm's codec it presents.
    if variant.is_some() {
        before.push_str("        const auto& _r_body = source::body(src);\n");
    }
    // An input is read where a gate or a held codec needs it, which some
    // layouts never do.
    for input in &plan.given {
        before.push_str(&format!("        (void){};\n", input_name(&input.name)));
    }
    // A byte string is read once and viewed within its bound, and an optional
    // value is read once and tested before it is written: what the read
    // returns lives to the end of the encode, so a view never outlives it. A
    // body is read once, as the source of its codec it is, and kept as read; a
    // list likewise, as the bounded list of entry sources it is.
    for e in &elements {
        before.push_str(&e.read_once());
    }
    // A group is read once, and each of its members bound to an optional local
    // from the arm the value holds where that arm holds it, so each statement
    // that writes a member is the one that writes an optional element.
    for g in &groups {
        before.push_str(&g.bind_members());
    }
    // An element by its field: one the value presents alone, or a member of a
    // group it presents.
    let element = |f: &CodecField| {
        elements
            .iter()
            .chain(groups.iter().flat_map(|g| g.members.iter()))
            .find(|e| e.field.id == f.id)
    };
    let optional = |f: &CodecField| element(f).is_some_and(|e| e.optional);
    // Each input the value says (docs/adr/0065 §6 R4a) that a gate of the
    // codec reads, read off what it holds under the name the gate reads it by,
    // as [`said_input`] reads it for a parent; one no gate reads is left to the
    // parent that asks for it.
    for said in plan.said.iter().filter(|said| said.read) {
        let name = input_name(&said.input.name);
        before.push_str(&format!(
            "        const std::uint8_t {name} = {};\n        (void){name};\n",
            said_input(
                plan,
                imports,
                &elements,
                &groups,
                variant.as_ref(),
                &said.input.name,
                Read::Encode
            )
        ));
    }

    // What the encode derives (docs/adr/0081 §3): a number held whole in a
    // field, as the local `_d_<field>`, and the flags of a carrier, folded into
    // the carrier as `_c_<carrier>`, each bit-range replaced. A number is the
    // count of the bytes it measures as the wire states it, which the bytes'
    // bound keeps within what holds it; where a gate leaves the bytes out, a
    // field gated beside them holds zero and a flag keeps the bits the value
    // presents. A presence flag is set exactly when the field it gates is
    // there, or exactly when it is not for a field gated on the flag's clear
    // state; fields one group holds are there together, so the first says it.
    let mut folds: std::collections::BTreeMap<&str, Vec<Fold>> = std::collections::BTreeMap::new();
    // The carrier a tag that leaves flags out is read from (docs/adr/0100
    // §1.1), by id, and the bits the tag covers, which it replaces first.
    let mut covered: std::collections::BTreeMap<&str, u64> = std::collections::BTreeMap::new();
    let mut encoded: Vec<(&ElementId, &Number<'_>)> = Vec::new();
    for derived in &plan.derivations {
        match (&derived.element, &derived.by) {
            (ElementId::Flag { field, flag }, Derive::Presence(presence)) => {
                if presence.of.len() > 1 && !presence.together {
                    unreachable!("`{}`: {}", derived.element, PRESENCE_TOGETHER);
                }
                let (gated, when_clear) =
                    presence.of.first().expect("a presence flag gates a field");
                let local = element(gated)
                    .expect("a presence flag gates an element the value presents")
                    .local();
                let test = if *when_clear {
                    format!("!{local}.has_value()")
                } else {
                    format!("{local}.has_value()")
                };
                folds.entry(field.as_str()).or_default().push(Fold {
                    flag: flag.clone(),
                    bits: format!("static_cast<std::uint64_t>({test})"),
                    present: None,
                });
            }
            // Counted below, once the carriers its bodies may be handed are as
            // the encode writes them. A number the roles derive from encoded
            // lengths measures nothing else: a document whose declarations of
            // two kinds name one element is refused before a plan is made of
            // it (`validate_codec_elements_derived_once`).
            (element_id, Derive::Number(number))
                if number
                    .measures
                    .iter()
                    .any(|m| matches!(m.of, Measured::Encoded { .. })) =>
            {
                encoded.push((element_id, number));
            }
            (element_id, Derive::Number(number)) => {
                let mut measured: Vec<MeasureText> = Vec::new();
                for measure in &number.measures {
                    let (size, present) = match &measure.of {
                        // The bytes of a byte string or a text, and the entries
                        // of a list, read off what the encode read once.
                        Measured::Bytes { .. } | Measured::Entries { .. } => {
                            content_measure(l, element, measure)
                                .expect("a measure of bytes or of entries is of content")
                        }
                        // The input a body always there says, read off the source
                        // the value presents it by (docs/adr/0065 §6 R4a).
                        // Where a gate leaves the body out, it says nothing: a
                        // field beside it holds zero and a flag keeps its bits.
                        Measured::Says { body, codec, input } => {
                            if imports.iter().any(|import| {
                                import.alias == *codec
                                    && import.codec_partly_says_inputs.contains(input)
                            }) {
                                unreachable!("{}", SAYS_IN_EVERY_VALUE);
                            }
                            let e = element(body)
                                .filter(|e| e.body.is_some())
                                .expect("a body that says an input is a body the value presents");
                            let held = e.body.as_ref().expect("filtered to a body");
                            let says = |source: &str| {
                                format!("{}::input_{}({source})", held.namespace, input_name(input))
                            };
                            let local = e.local();
                            if e.optional {
                                (
                                    format!(
                                        "({local}.has_value() ? {} : std::uint8_t{{0}})",
                                        says(&format!("*{local}"))
                                    ),
                                    Some(format!("{local}.has_value()")),
                                )
                            } else {
                                (says(&local), None)
                            }
                        }
                        // The input the arm the value holds says, read through
                        // the arm's codec off the source the body presents it as
                        // (the catch-all's, off its body); where the value holds
                        // an arm that does not say it, a field beside it holds
                        // zero and a flag keeps the bits the value presents
                        // (docs/adr/0065 §6 R4a).
                        Measured::ArmSays { arms } => {
                            let variant = variant.as_ref().expect(
                                "an input an arm says is said where the codec has a variant",
                            );
                            let local = match element_id {
                                ElementId::Field(id) => format!("_s_{}", l.codec_field_id(id)),
                                ElementId::Flag { field, flag } => format!(
                                    "_s_{}_{}",
                                    l.codec_field_id(field),
                                    filters::to_snake_case(flag.clone())
                                ),
                                ElementId::Variant => {
                                    unreachable!(
                                        "an input an arm says is bound to a field or a flag"
                                    )
                                }
                            };
                            let there = measure.gated.then(|| format!("{local}_there"));
                            let mut cases = String::new();
                            for said in arms {
                                let (held, _) = &variant.arms[said.arm];
                                let index = variant.index(said.arm);
                                let arm = variant.arm_body(said.arm, "_r_body");
                                let mark = there
                                    .as_ref()
                                    .map(|t| format!(" {t} = true;"))
                                    .unwrap_or_default();
                                cases.push_str(&variant.guarded(
                                said.arm,
                                &format!(
                                    "            case {index}: {local} = static_cast<std::size_t>({}::input_{}({arm}));{mark} break;\n",
                                    held.namespace,
                                    input_name(&said.input)
                                ),
                            ));
                            }
                            before.push_str(&format!("        std::size_t {local} = 0;\n"));
                            if let Some(there) = &there {
                                before.push_str(&format!("        bool {there} = false;\n"));
                            }
                            before.push_str(&format!(
                                "        switch (_r_body.index()) {{\n\
                             {cases}\
                             \x20           default: break;\n\
                             \x20       }}\n"
                            ));
                            (local, there)
                        }
                        // A number of encoded lengths is counted below.
                        Measured::Encoded { .. } => {
                            unreachable!("a number of encoded lengths is counted apart")
                        }
                        // The start of the list the value holds, which its law
                        // holds every entry to (docs/adr/0065 §6 R8), kept off the
                        // arm that holds it for a list a group holds; where a gate
                        // leaves the list out, or the value holds an arm that does
                        // not hold it, a field beside it holds zero and a flag keeps
                        // the bits the value presents.
                        Measured::Start { list, input } => {
                            let held = element(list)
                                .filter(|e| e.law.is_some())
                                .expect("a list's start is the start of a list held to a law");
                            let laws = super::rust_source::list_laws(&plan.roles, &list.id);
                            let start = format!("{}.start()", held.entries());
                            let start = if laws.len() == 1 {
                                start
                            } else {
                                let at = laws
                                    .iter()
                                    .position(|law| law.binder.input == *input)
                                    .expect("the list holds the input by its law");
                                format!("std::get<{at}>({start})")
                            };
                            (
                                format!("static_cast<std::size_t>({start})"),
                                held.optional
                                    .then(|| format!("{}.has_value()", held.local())),
                            )
                        }
                    };
                    measured.push(MeasureText {
                        size,
                        present,
                        gated: measure.gated,
                    });
                }
                if let Some(fold) =
                    derive_number(plan, l, element_id, &number.into, &measured, &mut before)
                {
                    let ElementId::Flag { field, .. } = element_id else {
                        unreachable!("{}", NUMBER_INTO_ITS_KIND);
                    };
                    folds.entry(field.as_str()).or_default().push(fold);
                }
            }
            // The tag of the arm the value holds: the value the document gives
            // a named arm, and the tag the catch-all holds. A tag that leaves
            // flags out (docs/adr/0100 §1.1) sets no bit outside those it covers,
            // and each flag it covers is a piece of it: the carrier takes the
            // tag into those bits once, before any flag is folded in, and the
            // bits it leaves out stay the value's or their role's.
            (element_id, Derive::VariantTag) => {
                let variant = variant
                    .as_ref()
                    .expect("a variant's tag is derived only where the codec has one");
                let masked = plan.tag.as_ref().filter(|tag| tag.is_masked());
                if let (ElementId::Flag { field, .. }, Some(tag)) = (element_id, masked) {
                    if *field == tag.field {
                        if let std::collections::btree_map::Entry::Vacant(slot) =
                            covered.entry(field.as_str())
                        {
                            before.push_str(&variant.tag_switch());
                            folds.entry(field.as_str()).or_default();
                            slot.insert(tag.mask);
                        }
                        continue;
                    }
                }
                before.push_str(&variant.tag_switch());
                match element_id {
                    // The catch-all's tag is held in a whole byte, so it is
                    // masked to the flag's bits, which leave the carrier's other
                    // bits as they are.
                    ElementId::Flag { field, flag } => {
                        let width = plan
                            .model
                            .fields
                            .iter()
                            .find(|f| f.id == *field)
                            .and_then(|carrier| carrier.flags.iter().find(|d| d.name == *flag))
                            .map(|def| def.width)
                            .expect("a tag is derived into a flag of a carrier of the codec");
                        let mask = flag_bits(0, width);
                        folds.entry(field.as_str()).or_default().push(Fold {
                            flag: flag.clone(),
                            bits: format!("(_t_body & 0x{mask:X}ull)"),
                            present: None,
                        });
                    }
                    ElementId::Field(id) => {
                        let field = plan
                            .model
                            .fields
                            .iter()
                            .find(|f| f.id == *id)
                            .expect("a tag is derived into a field of the codec");
                        let ty = l.type_name(&field.sce_type);
                        before.push_str(&format!(
                            "        const {ty} _d_{} = static_cast<{ty}>(_t_body);\n",
                            l.codec_field_id(&field.id)
                        ));
                    }
                    ElementId::Variant => unreachable!(
                        "a variant whose caller hands its tag derives none: the caller writes it"
                    ),
                }
            }
            // The tag of the arm each embedded body's variant holds, masked to
            // the flag's bits, the catch-all's the tag it holds, whole where
            // the fold below refuses one past them; nothing where a gate leaves
            // the body out. The arms are in the order the body's
            // variant holds them, the catch-all last. Where every body is one a
            // gate may leave out and none is there, nothing says the flag, and
            // the carrier keeps the bits the value presents (docs/adr/0065 §6
            // R4a), as a decode that read the frame left them. A dispatch at an
            // arm or at the default arm of the codec's own variant whose flag
            // lies outside the tag (docs/adr/0100 §1.2) is derived the same way
            // from the body of that arm, where the value holds it, and says
            // nothing where the value holds another arm.
            (ElementId::Flag { field, flag }, Derive::ParentTag(tag)) => {
                let local = format!(
                    "_p_{}_{}",
                    l.codec_field_id(field),
                    filters::to_snake_case(flag.clone())
                );
                before.push_str(&format!("        std::uint64_t {local} = 0;\n"));
                let mut said: Option<Vec<String>> = Some(Vec::new());
                for term in &tag.terms {
                    let e = element(term.body)
                        .expect("a parent tag is filled by a body the value presents");
                    let held = e
                        .body
                        .as_ref()
                        .expect("a parent tag is filled by an embedded body");
                    let (open, read) = if e.optional {
                        let there = format!("{}.has_value()", e.local());
                        if let Some(said) = said.as_mut() {
                            said.push(there.clone());
                        }
                        (format!("if ({there}) "), format!("*{}", e.local()))
                    } else {
                        said = None;
                        (String::new(), e.local())
                    };
                    before.push_str(&format!(
                        "        {open}{{\n{}        }}\n",
                        body_arm_switch(
                            &local,
                            &read,
                            &held.namespace,
                            &term.arms,
                            term.catch_all,
                            term.held_mask(),
                            "            "
                        )
                    ));
                }
                if let Some(arms) =
                    arm_dispatch_switch(plan, imports, variant.as_ref(), field, flag, &local)
                {
                    before.push_str(&arms.switch);
                    said = match (arms.held, said) {
                        (Some(held), Some(mut there)) => {
                            there.push(held);
                            Some(there)
                        }
                        // Every arm of the variant says the flag, or a body
                        // always there does.
                        _ => None,
                    };
                }
                folds.entry(field.as_str()).or_default().push(Fold {
                    flag: flag.clone(),
                    bits: local,
                    present: said.map(|there| there.join(" || ")),
                });
            }
            // Set by the walk of the chain that holds the entry, not here.
            (ElementId::Flag { .. }, Derive::ChainContinuation) => {}
            // A flag of a disjunction that decides a group: the value the arm
            // the value holds gives it, or the one it has while the value
            // holds no arm (docs/adr/0065 §6 R4c).
            (ElementId::Flag { field, flag }, Derive::ArmFlag { group, gate }) => {
                let g = &groups[*group];
                let value = g.gate_value(&g.group.gates[*gate], &format!("_r_{}", g.name));
                folds.entry(field.as_str()).or_default().push(Fold {
                    flag: flag.clone(),
                    bits: format!("static_cast<std::uint64_t>({value})"),
                    present: None,
                });
            }
            // docs/adr/0100 §3: the one value the document fixes, whatever the
            // source presents. A field fixed whole is the number its frame
            // holds, an enum's as its carrier ([`fixed_field_as_read`]), which
            // the writes below read as they read a derived number.
            (ElementId::Field(id), Derive::Fixed { value }) => {
                let field = plan
                    .model
                    .fields
                    .iter()
                    .find(|f| f.id == *id)
                    .expect("a fixed value is derived into a field of the codec");
                let ty = l.type_name(&fixed_field_as_read(l, field).sce_type);
                before.push_str(&format!(
                    "        const {ty} _d_{} = 0x{value:X};\n",
                    l.codec_field_id(&field.id)
                ));
            }
            // A fixed flag is folded into its carrier over the bits the source
            // presents there, as any derived flag is.
            (ElementId::Flag { field, flag }, Derive::Fixed { value }) => {
                folds.entry(field.as_str()).or_default().push(Fold {
                    flag: flag.clone(),
                    bits: format!("0x{value:X}ull"),
                    present: None,
                });
            }
            _ => unreachable!("`{}`: {}", derived.element, DERIVED_AS_ROLES_SAY),
        }
    }
    // A flag a parent sets in place of the one the value presents (the flag a
    // chain's entries end on), folded last: what the parent says is what the
    // wire holds.
    for (carrier, def) in &plan.overridable {
        let name = override_member(l, &carrier.id, &def.name);
        folds.entry(carrier.id.as_str()).or_default().push(Fold {
            flag: def.name.clone(),
            bits: format!("static_cast<std::uint64_t>(*overrides.{name})"),
            present: Some(format!("overrides.{name}.has_value()")),
        });
    }
    for (carrier_id, flags) in &folds {
        let carrier = plan
            .model
            .fields
            .iter()
            .find(|f| f.id == *carrier_id)
            .expect("a derived flag is a flag of a carrier of the codec");
        let ty = l.type_name(&carrier.sce_type);
        let name = l.codec_field_id(&carrier.id);
        // The carrier as the source presents it, each derived bit-range
        // replaced in turn: one statement a bit-range, under the test that its
        // bytes are there where a gate may leave them out.
        let bits = format!("_f_{name}");
        before.push_str(&format!(
            "        std::uint64_t {bits} = static_cast<std::uint64_t>(source::{name}(src));\n"
        ));
        // The tag the arm names, into the bits it covers: a default arm's tag
        // is held as a number, so only those bits of it are written, and an
        // excepted flag keeps the value's bits or its role's.
        if let Some(mask) = covered.get(carrier_id) {
            before.push_str(&format!(
                "        {bits} = ({bits} & ~0x{mask:X}ull) | (_t_body & 0x{mask:X}ull);\n"
            ));
        }
        for fold in flags {
            let def = carrier
                .flags
                .iter()
                .find(|d| d.name == fold.flag)
                .expect("a derived flag is a flag of its carrier");
            let width_mask = flag_bits(0, def.width);
            let mask = width_mask << def.bit;
            let placed = if def.bit == 0 {
                fold.bits.clone()
            } else {
                format!("({} << {})", fold.bits, def.bit)
            };
            let set = format!("{bits} = ({bits} & ~0x{mask:X}ull) | {placed};");
            // A number the flag's bits cannot hold is no frame; where the
            // grammar bounds it within them, the analysis names no refusal.
            let named = format!("{carrier_id}.{}", fold.flag);
            let set = if plan.totality.refuses(RefusalKind::LengthOutOfRange, &named) {
                let past = format!(
                    "if ({} > 0x{width_mask:X}ull) {}",
                    fold.bits,
                    refusal(plan, RefusalKind::LengthOutOfRange, &named)
                );
                match &fold.present {
                    None => format!("{past}\n        {set}"),
                    Some(_) => format!("{past}\n            {set}"),
                }
            } else {
                set
            };
            before.push_str(&match &fold.present {
                None => format!("        {set}\n"),
                Some(there) => format!("        if ({there}) {{\n            {set}\n        }}\n"),
            });
        }
        before.push_str(&format!(
            "        const {ty} _c_{name} = static_cast<{ty}>({bits});\n"
        ));
    }

    // The value a field is written as: the number the encode derived, the
    // carrier with its derived flags, the present value of an optional element
    // (read only where it is tested present), or what the source presents; a
    // value of an enum, as the enum's carrier. A field the document fixes is
    // the number its local holds, an enum's the carrier already
    // ([`fixed_field_as_read`], docs/adr/0100 §3).
    let read = |f: &CodecField| {
        let name = l.codec_field_id(&f.id);
        let value = if derived_number(plan, &f.id) {
            format!("_d_{name}")
        } else if folds.contains_key(f.id.as_str()) {
            format!("_c_{name}")
        } else if optional(f) {
            format!("(*_e_{name})")
        } else if element(f).is_some() {
            format!("source::{name}(src)")
        } else {
            unreachable!("`{}`: {}", f.id, NO_FIELD_UNPRESENTED)
        };
        l.codec_carrier_expr(&fixed_field_as_read(l, f).sce_type, &value)
    };
    // A text's UTF-8 bytes are `char`s, written as the bytes they are.
    let bytes_write = |f: &CodecField| {
        let name = l.codec_field_id(&f.id);
        let at = if optional(f) { "->" } else { "." };
        let data = if element(f).is_some_and(|e| e.text) {
            format!("reinterpret_cast<const std::uint8_t*>(_e_{name}{at}data())")
        } else {
            format!("_e_{name}{at}data()")
        };
        format!(
            "        if (auto _e = w.write_bytes({data}, _e_{name}{at}size()); _e) return _e;\n"
        )
    };
    // A gate, tested on the carriers as the encode writes them and on the
    // inputs it is handed.
    let gate_test = |f: &CodecField| {
        let gate = f
            .present_if
            .as_ref()
            .expect("a field written where its gate holds is gated");
        let bit = |read: String, mask: u64, negate: bool| {
            format!(
                "((static_cast<std::uint64_t>({read}) & 0x{mask:X}ull) {} 0)",
                if negate { "==" } else { "!=" }
            )
        };
        plan.clauses(gate)
            .iter()
            .map(|clause| match clause {
                Clause::Flag {
                    carrier,
                    bit: at,
                    negate,
                } => bit(read(carrier), 1u64 << at, *negate),
                Clause::Input { name, negate } => bit(input_name(name), 1, *negate),
                // A membership a group's gate is: what the arm the value holds
                // says of it (docs/adr/0065 §6 R6b).
                Clause::Member {
                    held: Some((group, Some(gate))),
                    negate,
                    ..
                } => {
                    let g = &groups[*group];
                    let value = g.gate_value(&g.group.gates[*gate], &format!("_r_{}", g.name));
                    format!("({value} {} 0)", if *negate { "==" } else { "!=" })
                }
                // Any other membership: whether the chain the value holds has
                // an entry of the kind, its entries read as the chain's own
                // walk reads them (docs/adr/0065 §6 R6): the chain the value
                // presents, or the one the arm it holds of the group of the
                // chain's memberships keeps, the others of a bare entry's place
                // (whose named entry is of the group's own kind). A chain a
                // gate leaves out, or an arm does not hold, has none.
                Clause::Member {
                    chain, id, negate, ..
                } => {
                    let walked = element(chain)
                        .expect("a chain whose membership a gate tests is a list the value holds");
                    let (held, _) = walked
                        .list
                        .as_ref()
                        .expect("a chain whose membership a gate tests is a list");
                    let identifier =
                        entry_identifier(plan, l, &held.namespace, &chain.id, "_x");
                    let found = format!(
                        "[&]() {{ for (const auto& _x : {}) {{ if ({identifier} == 0x{id:X}u) return true; }} return false; }}()",
                        walked.entries()
                    );
                    let has = if walked.optional {
                        format!("({}.has_value() && {found})", walked.local())
                    } else {
                        found
                    };
                    if *negate {
                        format!("!{has}")
                    } else {
                        has
                    }
                }
            })
            .collect::<Vec<_>>()
            .join(" || ")
    };
    // What a held codec is handed for each input it takes (docs/adr/0065 §6
    // R4a), in the order it declares them: what a chain supplies its entry
    // from the entry before (`supplied`, the input and the local that holds
    // it), bits of a carrier as the encode writes it, or an input of this
    // codec's own, passed on.
    let handed_supplying = |alias: &str, supplied: &[(String, String)]| -> String {
        plan.handed
            .get(alias)
            .map(|inputs| {
                inputs
                    .iter()
                    .map(|handed| match (
                        supplied.iter().find(|(input, _)| *input == handed.input),
                        &handed.from,
                    ) {
                        (Some((_, local)), _) => format!(", {local}"),
                        (
                            None,
                            Some(HandedFrom::Carrier {
                                carrier,
                                bit,
                                width,
                            }),
                        ) => {
                            let mask = flag_bits(0, *width);
                            format!(
                                ", static_cast<std::uint8_t>((static_cast<std::uint64_t>({}) >> {bit}) & 0x{mask:X}ull)",
                                read(carrier)
                            )
                        }
                        (None, Some(HandedFrom::Input { name })) => {
                            format!(", {}", input_name(name))
                        }
                        (None, None) => {
                            unreachable!("`{}`: {}", handed.input, UNBOUND_ARM_OR_BODY)
                        }
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    let handed = |alias: &str| handed_supplying(alias, &[]);

    // What a value is held to before the first byte is written (docs/adr/0065
    // §2), so a refusal leaves the sink untouched: each input a held codec says,
    // to what this codec hands it from elsewhere, and each gate the encode
    // cannot derive the presence from, to the field it gates. Each refusal is
    // one the totality analysis names.
    let refuse = |kind: RefusalKind, at: &str| refusal(plan, kind, at);
    for check in &plan.input_checks {
        let (_, ns) = held_codec(imports, &check.codec);
        let input = filters::to_snake_case(check.input.clone());
        // Whether `entry` says the input otherwise than `value`; a value that
        // says nothing of it disagrees with nothing (docs/adr/0065 §6 R4e).
        let says_otherwise = |entry: &str, value: &str| {
            let said = format!("{ns}::input_{input}({entry})");
            if check.partly {
                format!("({said}.has_value() && ((*{said} != 0) != {value}))")
            } else {
                format!("(({said} != 0) != {value})")
            }
        };
        let fail = refuse(RefusalKind::PresentIfMismatch, &check.at);
        // A list a gate leaves out holds no entry that could disagree.
        let walked = |list: &CodecField, statements: String| {
            let walked = element(list).expect("a list whose entries are checked is an element");
            if walked.optional {
                format!(
                    "        if ({}.has_value()) {{\n{statements}        }}\n",
                    walked.local()
                )
            } else {
                statements
            }
        };
        let handed = match &check.against {
            Against::Carrier { carrier, bit } => format!(
                "((static_cast<std::uint64_t>({}) >> {bit}) & 1u) != 0",
                read(carrier)
            ),
            Against::Input { name } => format!("{} != 0", input_name(name)),
            // Each entry says whether the entry before is of the kind, which
            // the first entry has none before it to be.
            Against::PreviousEntry { id } => {
                let CheckSite::List { list: chain } = &check.site else {
                    unreachable!("a chain supplies an input from the entry before");
                };
                let entries = element(chain)
                    .expect("a chain whose entries are checked is an element")
                    .entries();
                let kind = entry_identifier(plan, l, ns, &chain.id, "_x");
                before.push_str(&walked(
                    chain,
                    format!(
                        "        {{\n\
                         \x20           bool _prev = false;\n\
                         \x20           for (const auto& _x : {entries}) {{\n\
                         \x20               if ({}) {fail}\n\
                         \x20               _prev = {kind} == 0x{id:X}u;\n\
                         \x20           }}\n\
                         \x20       }}\n",
                        says_otherwise("_x", "_prev")
                    ),
                ));
                continue;
            }
        };
        let test = match &check.site {
            CheckSite::List { list } => {
                let entries = element(list)
                    .expect("a list whose entries are checked is an element")
                    .entries();
                walked(
                    list,
                    format!(
                        "            for (const auto& _x : {entries}) {{\n\
                         \x20               if ({}) {fail}\n\
                         \x20           }}\n",
                        says_otherwise("_x", "_h")
                    ),
                )
            }
            CheckSite::Embed { body } => {
                let held = element(body).expect("a body whose input is checked is an element");
                let local = held.local();
                if held.optional {
                    format!(
                        "            if ({local}.has_value() && {}) {fail}\n",
                        says_otherwise(&format!("*{local}"), "_h")
                    )
                } else {
                    format!("            if ({}) {fail}\n", says_otherwise(&local, "_h"))
                }
            }
            // The arm the value holds, where it is one of the arms whose codec
            // says the input.
            CheckSite::Arm { arms } => {
                let variant = variant
                    .as_ref()
                    .expect("an arm whose input is checked is an arm of the codec's variant");
                let mut cases = String::new();
                for &i in arms {
                    let index = variant.index(i);
                    let arm = variant.arm_body(i, "_r_body");
                    cases.push_str(&variant.guarded(
                        i,
                        &format!(
                            "                case {index}:\n\
                             \x20                   if ({}) {fail}\n\
                             \x20                   break;\n",
                            says_otherwise(&arm, "_h")
                        ),
                    ));
                }
                format!(
                    "            switch (_r_body.index()) {{\n\
                     {cases}\
                     \x20               default: break;\n\
                     \x20           }}\n"
                )
            }
        };
        before.push_str(&format!(
            "        {{\n\
             \x20           const bool _h = {handed};\n\
             {test}\
             \x20       }}\n"
        ));
    }
    for field in &plan.gate_checks {
        let present = element(field)
            .expect("a field whose gate is checked is an element the value presents")
            .local();
        before.push_str(&format!(
            "        if (({}) != {present}.has_value()) {}\n",
            gate_test(field),
            refuse(RefusalKind::PresentIfMismatch, &field.id)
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
        let held = element(field)
            .expect("a body or a list held to where it ends is an element the value presents");
        let (_, ns) = held_codec(imports, &check.codec);
        let fail = refuse(RefusalKind::ReadToEndNotLast, &field.id);
        let follows = match &check.followed {
            Followed::Never => None,
            Followed::Always => Some(None),
            Followed::When(after) => Some(Some(
                after
                    .iter()
                    .map(|&later| match element(later) {
                        Some(e) => format!("{}.has_value()", e.local()),
                        None => gate_test(later),
                    })
                    .collect::<Vec<_>>()
                    .join(" || "),
            )),
        };
        let test = if check.entries {
            let entries = held.entries();
            match &follows {
                // Every entry is followed: by the next, or by what follows
                // the list.
                Some(None) => format!(
                    "            for (const auto& _x : {entries}) {{\n\
                     \x20               if ({ns}::reads_to_end(_x)) {fail}\n\
                     \x20           }}\n"
                ),
                follows => {
                    let followed = match follows {
                        Some(Some(after)) => format!("(_i < _n || {after})"),
                        _ => "_i < _n".to_string(),
                    };
                    format!(
                        "            const std::size_t _n = {entries}.size();\n\
                         \x20           std::size_t _i = 0;\n\
                         \x20           for (const auto& _x : {entries}) {{\n\
                         \x20               ++_i;\n\
                         \x20               if ({followed} && {ns}::reads_to_end(_x)) {fail}\n\
                         \x20           }}\n"
                    )
                }
            }
        } else {
            let body = if held.optional {
                format!("*{}", held.local())
            } else {
                held.local()
            };
            let reads = format!("{ns}::reads_to_end({body})");
            let test = match &follows {
                Some(Some(after)) => format!("({after}) && {reads}"),
                _ => reads,
            };
            format!("            if ({test}) {fail}\n")
        };
        before.push_str(&if held.optional {
            format!(
                "        if ({}.has_value()) {{\n{test}        }}\n",
                held.local()
            )
        } else {
            format!("        {{\n{test}        }}\n")
        });
    }
    // A held codec that can refuse a value returns its refusal through each
    // write of it (`if (auto _e = ...) return _e;`), which the count before the
    // writes finds first (`encode_source`).
    for r in plan.totality.refusals() {
        if r.kind == RefusalKind::Child {
            plan.totality.require(RefusalKind::Child, &r.element);
        }
    }
    // How many bytes each body encodes to, counted by its encode over a sink
    // that keeps none. A body whose encode refuses nothing returns only the
    // count; one that can refuse passes its refusal on, as its write would.
    // A body a gate leaves out is not counted and measures nothing: the number
    // is then what the value states, as a gated field's length is
    // (docs/adr/0058 §1).
    for (element_id, number) in encoded {
        if !matches!(element_id, ElementId::Field(_)) {
            unreachable!("{}", ENCODED_INTO_FIELD);
        }
        let mut measured: Vec<MeasureText> = Vec::new();
        for measure in &number.measures {
            let Measured::Encoded { body, refuses, .. } = &measure.of else {
                unreachable!("a number of encoded lengths measures nothing else");
            };
            let counted =
                element(body).expect("an encoded length measures a body the value presents");
            let held = counted
                .body
                .as_ref()
                .expect("an encoded length measures a body the value presents");
            measured.push(encoded_measure(
                counted,
                &handed(&held.alias),
                *refuses,
                measure,
                &mut before,
            ));
        }
        if derive_number(plan, l, element_id, &number.into, &measured, &mut before).is_some() {
            unreachable!("{}", ENCODED_INTO_FIELD);
        }
    }
    // The test `past` of the value of `field`, under the guard the field is
    // written under.
    let where_written = |field: &CodecField, guard: Guard, past: String| match guard {
        Guard::Always => past,
        Guard::Present => format!(
            "{}.has_value() && {past}",
            element(field)
                .unwrap_or_else(|| unreachable!("`{}`: {}", field.id, PRESENT_IS_HELD))
                .local()
        ),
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
        let past = format!(
            "static_cast<std::uint64_t>({}) > 0x{QUIC_VARINT_MAX:X}ull",
            read(field)
        );
        before.push_str(&format!(
            "        if ({}) {}\n",
            where_written(field, *guard, past),
            refuse(RefusalKind::VarintOutOfRange, &field.id)
        ));
    }
    // Each number the source says of a field of fewer bits than its type, held
    // to them before the first byte (docs/adr/0095, amendment of 2026-12-25):
    // the low bits of a number past them are another's.
    for check in &plan.value_checks {
        let field = check.field;
        let past = past_the_bits(crate::generator::Language::Cpp, check, &read(field));
        before.push_str(&format!(
            "        if ({}) {}\n",
            where_written(field, check.guard, past),
            refuse(check.kind(), &field.id)
        ));
    }
    // The statements of a guarded write, inside the test that guards it.
    let guarded = |test: String, body: String| {
        let mut out = format!("        if ({test}) {{\n");
        for line in body.lines() {
            out.push_str(&format!("    {line}\n"));
        }
        out.push_str("        }\n");
        out
    };
    // A field of a fixed layout, which no gate decides.
    let fixed = |f: &CodecField| {
        if optional(f) {
            unreachable!("`{}`: {}", f.id, FIXED_LAYOUT_UNGATED);
        }
    };
    for write in &plan.program {
        match write {
            // One byte: the or of each field's piece in it (docs/adr/0095 §2),
            // each read in an integer that holds the field's carrier.
            Write::Byte { pieces, .. } => {
                let parts: Vec<String> = pieces
                    .iter()
                    .map(|(f, piece)| {
                        fixed(f);
                        let wide = l.codec_carrier_bits(&f.sce_type).is_some_and(|b| b > 32);
                        let held = format!(
                            "static_cast<std::uint{}_t>({})",
                            if wide { 64 } else { 32 },
                            read(f)
                        );
                        let down = if piece.from == 0 {
                            held
                        } else {
                            format!("({held} >> {})", piece.from)
                        };
                        format!("(({down} & 0x{:X}u) << {})", piece.mask, piece.to)
                    })
                    .collect();
                let byte = if parts.is_empty() {
                    "0".to_string()
                } else {
                    parts.join(" | ")
                };
                before.push_str(&format!(
                    "        if (auto _e = w.write_u8(static_cast<std::uint8_t>({byte})); _e) return _e;\n"
                ));
            }
            Write::Whole(f) => {
                fixed(f);
                before.push_str(&fixed_write(plan, f, &read(f)));
            }
            Write::Tail { field, pad } => {
                fixed(field);
                // A field the layout aligns follows zeros up to its offset.
                if *pad {
                    before.push_str(&format!(
                        "        while (w.position() < {}) {{\n\
                         \x20           if (auto _e = w.write_u8(0); _e) return _e;\n\
                         \x20       }}\n",
                        field.byte_offset
                    ));
                }
                before.push_str(&bytes_write(field));
            }
            // A field in turn; a list among them is walked as its bit size
            // says, `unlowered` having refused every walk it does not lower.
            Write::Streamed { field, guard, list } => {
                let body = match &field.bit_size {
                    // A body, written by its codec's encode over the source the
                    // value read it as, with the inputs that codec is handed.
                    // One a gate decides is written where it is present, as the
                    // source it holds then.
                    BitSize::Embed => {
                        let embedded =
                            element(field).expect("an embedded field is a body the value presents");
                        let held = embedded
                            .body
                            .as_ref()
                            .expect("an embedded field is a body the value presents");
                        let name = l.codec_field_id(&field.id);
                        let read = if embedded.optional {
                            format!("*_r_{name}")
                        } else {
                            format!("_r_{name}")
                        };
                        format!(
                            "        if (auto _e = {}::Wire::encode_source({read}, w{}); _e) return _e;\n",
                            held.namespace,
                            handed(&held.alias)
                        )
                    }
                    // A list, each entry written in turn by its codec's encode
                    // over the source the list holds it as; one a gate decides,
                    // over the list it holds where it is present.
                    BitSize::Repeat { .. } | BitSize::TlvChain { .. } => {
                        if *guard == Guard::Gate {
                            unreachable!("`{}`: {}", field.id, NO_LIST_DERIVED);
                        }
                        let walked = element(field)
                            .filter(|e| e.list.is_some())
                            .expect("a list field is a list the value presents");
                        let (held, _) = walked
                            .list
                            .as_ref()
                            .expect("a list field is a list the value presents");
                        let name = l.codec_field_id(&field.id);
                        let entries = walked.entries();
                        let ends = list.as_ref().and_then(|list| list.ends.as_ref());
                        // The inputs the chain supplies each entry from the
                        // entry before (`<sce:entry-flag-bind>`), which the
                        // entry does not say: set where the entry just written
                        // is of the kind the bind waits for, clear for the
                        // first, as the Rust walk's `_prev_` locals are.
                        let previous: Vec<(String, String, u64)> = list
                            .as_ref()
                            .map(|list| {
                                list.previous
                                    .iter()
                                    .map(|(input, id)| {
                                        (input.clone(), format!("_prev_{}", input_name(input)), *id)
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        let supplied: Vec<(String, String)> = previous
                            .iter()
                            .map(|(input, local, _)| (input.clone(), local.clone()))
                            .collect();
                        let handed_args = handed_supplying(&held.alias, &supplied);
                        let declare = |indent: &str| -> String {
                            previous
                                .iter()
                                .map(|(_, local, _)| format!("{indent}std::uint8_t {local} = 0;\n"))
                                .collect()
                        };
                        // After an entry is written, whether it is of each kind
                        // a bind waits for, its identifier being `identifier`.
                        let update = |indent: &str, identifier: &str| -> String {
                            previous
                                .iter()
                                .map(|(_, local, id)| {
                                    format!(
                                        "{indent}{local} = static_cast<std::uint8_t>({identifier} == 0x{id:X}u);\n"
                                    )
                                })
                                .collect()
                        };
                        // The identifier of the entry `entry` of the chain;
                        // asked only of a chain whose binds wait for a kind.
                        let identifier = |entry: &str| {
                            if previous.is_empty() {
                                String::new()
                            } else {
                                entry_identifier(plan, l, &held.namespace, &field.id, entry)
                            }
                        };
                        // A bare entry's chain is walked as slots: the others in
                        // order, the named entry where the value holds its place
                        // (docs/adr/0065 §6 R6a).
                        let slots = list.as_ref().and_then(|list| list.slots);
                        if let Some(kind) = slots {
                            let key = super::rust_source::key_type(struct_name, &field.id, kind);
                            let (overrides, arg) = match ends {
                                Some((carrier, flag)) => (
                                    format!(
                                        "\x20               {ns}::Overrides _o_{name}{{}};\n\
                                         \x20               _o_{name}.{member} = _i + 1 < _k_{name};\n",
                                        ns = held.namespace,
                                        member = override_member(l, carrier, flag)
                                    ),
                                    format!(", _o_{name}"),
                                ),
                                None => (String::new(), String::new()),
                            };
                            format!(
                                "        {{\n\
                                 {declare}\
                                 \x20           const std::size_t _k_{name} = {entries}.size() + (_p_{name} ? 1u : 0u);\n\
                                 \x20           auto _n_{name} = {entries}.begin();\n\
                                 \x20           for (std::size_t _i = 0; _i < _k_{name}; ++_i) {{\n\
                                 {overrides}\
                                 \x20               if (_p_{name} && *_p_{name} == _i) {{\n\
                                 \x20                   if (auto _e = {ns}::Wire::encode_source({key}::named(), w{handed}{arg}); _e) return _e;\n\
                                 {named_update}\
                                 \x20               }} else {{\n\
                                 \x20                   if (auto _e = {ns}::Wire::encode_source(*_n_{name}, w{handed}{arg}); _e) return _e;\n\
                                 {entry_update}\
                                 \x20                   ++_n_{name};\n\
                                 \x20               }}\n\
                                 \x20           }}\n\
                                 \x20       }}\n",
                                ns = held.namespace,
                                handed = handed_args,
                                declare = declare("            "),
                                // The named entry's identifier is its kind.
                                named_update = update("                    ", &format!("0x{kind:X}u")),
                                entry_update =
                                    update("                    ", &identifier(&format!("(*_n_{name})")))
                            )
                        } else {
                            match ends {
                            // A chain sets on each entry but the last the flag
                            // its entries end on, in place of the one the entry
                            // presents.
                            Some((carrier, flag)) => format!(
                                "        {{\n\
                                 {declare}\
                                 \x20           std::size_t _left_{name} = {entries}.size();\n\
                                 \x20           for (const auto& _x : {entries}) {{\n\
                                 \x20               --_left_{name};\n\
                                 \x20               {ns}::Overrides _o_{name}{{}};\n\
                                 \x20               _o_{name}.{member} = _left_{name} != 0;\n\
                                 \x20               if (auto _e = {ns}::Wire::encode_source(_x, w{handed}, _o_{name}); _e) return _e;\n\
                                 {update}\
                                 \x20           }}\n\
                                 \x20       }}\n",
                                ns = held.namespace,
                                member = override_member(l, carrier, flag),
                                handed = handed_args,
                                declare = declare("            "),
                                update = update("                ", &identifier("_x"))
                            ),
                            None if previous.is_empty() => format!(
                                "        for (const auto& _x : {entries}) {{\n\
                                 \x20           if (auto _e = {}::Wire::encode_source(_x, w{}); _e) return _e;\n\
                                 \x20       }}\n",
                                held.namespace,
                                handed_args
                            ),
                            None => format!(
                                "        {{\n\
                                 {declare}\
                                 \x20           for (const auto& _x : {entries}) {{\n\
                                 \x20               if (auto _e = {ns}::Wire::encode_source(_x, w{handed}); _e) return _e;\n\
                                 {update}\
                                 \x20           }}\n\
                                 \x20       }}\n",
                                ns = held.namespace,
                                handed = handed_args,
                                declare = declare("            "),
                                update = update("                ", &identifier("_x"))
                            ),
                        }
                        }
                    }
                    BitSize::Fixed { .. } => fixed_write(plan, field, &read(field)),
                    BitSize::Tail | BitSize::LengthRef { .. } => bytes_write(field),
                    BitSize::Vle { .. } | BitSize::QuicVarint { .. } => {
                        let varint = Varint::of(&field.bit_size)
                            .filter(|varint| varint.supported())
                            .unwrap_or_else(|| {
                                unreachable!("`{}`: {}", field.id, EVERY_WIDTH_WRITTEN)
                            });
                        format!(
                            "        if (auto _e = w.write_{}(static_cast<std::uint{}_t>({})); _e) return _e;\n",
                            varint.snake(),
                            varint.width_bits,
                            read(field)
                        )
                    }
                };
                before.push_str(&match guard {
                    Guard::Always => body,
                    // Where the value holds it.
                    Guard::Present => guarded(
                        element(field)
                            .unwrap_or_else(|| unreachable!("`{}`: {}", field.id, PRESENT_IS_HELD))
                            .local(),
                        body,
                    ),
                    // Derived whole and gated: where its gate holds, as the
                    // carriers the encode writes say.
                    Guard::Gate => guarded(gate_test(field), body),
                });
            }
            // The arm the value holds, written by its codec's encode over the
            // source the body presents it as; the catch-all, over its body.
            Write::Variant => {
                let variant = variant
                    .as_ref()
                    .expect("a variant's arm is written only where the codec has one");
                let mut cases = String::new();
                for (i, (held, _)) in variant.arms.iter().enumerate() {
                    let index = variant.index(i);
                    let arm = variant.arm_body(i, "_r_body");
                    cases.push_str(&variant.guarded(
                        i,
                        &format!(
                            "            case {index}:\n\
                             \x20               if (auto _e = {}::Wire::encode_source({arm}, w{}); _e) return _e;\n\
                             \x20               break;\n",
                            held.namespace,
                            handed(&held.alias)
                        ),
                    ));
                }
                before.push_str(&format!(
                    "        switch (_r_body.index()) {{\n\
                     {cases}\
                     \x20           default: break;\n\
                     \x20       }}\n"
                ));
            }
        }
    }
    before.push_str("        return std::nullopt;\n    }\n};\n\n");
    // Each input the value says, read off any source of it: what a parent that
    // holds this codec derives the flag it binds to the input from
    // (docs/adr/0065 §6 R4a).
    for said in &plan.said {
        let name = input_name(&said.input.name);
        // A value that can say nothing of the input answers no value then
        // (docs/adr/0065 §6 R4e).
        let (answer, nothing) = if plan.roles.says_input_partly(&said.input.name) {
            (
                "std::optional<std::uint8_t>",
                ", and nothing where the value says nothing of it",
            )
        } else {
            ("std::uint8_t", "")
        };
        // An input the arms say is read off the body, read once; one a list a
        // group holds says, off the group, read once.
        let body = match &plan.roles.inputs[&said.input.name] {
            InputSource::EveryArm { .. } | InputSource::SomeArms { .. } => {
                "    const auto& _r_body = source::body(src);\n".to_string()
            }
            InputSource::List { list, .. } => groups
                .iter()
                .find(|g| g.member(list).is_some())
                .map_or_else(String::new, |g| {
                    format!(
                        "    const auto& _r_{name} = source::{name}(src);\n",
                        name = g.name
                    )
                }),
            _ => String::new(),
        };
        before.push_str(&format!(
            "/// The flag input `{}` a source of `{struct_name}` says, which its encode is not\n\
             /// handed (docs/adr/0065 §6 R4a){nothing}.\n\
             template <class S>\n\
             [[nodiscard]] {answer} input_{name}(const S& src) noexcept(is_nothrow_source<S>::value) {{\n\
             \x20   static_assert(is_source<S>::value, \"S presents every element of {struct_name}\");\n\
             {body}\
             \x20   return {};\n\
             }}\n\n",
            said.input.name,
            said_input(
                plan,
                imports,
                &elements,
                &groups,
                variant.as_ref(),
                &said.input.name,
                Read::Source
            )
        ));
    }
    // Whether a value ends with a read to the end of its frame, read off any
    // source of it: what a parent that holds the value before another read
    // refuses it by (docs/adr/0102, amendment of 2026-12-22).
    before.push_str(&end_function(
        plan,
        &elements,
        variant.as_ref(),
        struct_name,
    ));
    // Each number the encode derives into a field, read off any source as the
    // encode derives it: what a reader of a value, which holds no field for it
    // (docs/adr/0081 §3), reads the number the frame carries by.
    for derived in answered_numbers(plan) {
        before.push_str(&wire_function(
            plan,
            l,
            &elements,
            &groups,
            variant.as_ref(),
            struct_name,
            derived,
        ));
    }

    // A value that holds a byte string copies it in, which may throw and is no
    // constant expression in C++17; a value of integers alone is both.
    // A body is held by value and moved in; the codec it holds may hold bytes,
    // so a value holding a body is made as one holding bytes is.
    // A variant's arm is a codec's value, which may hold bytes, so a value
    // holding one is made as one holding bytes is.
    // A group that holds a byte string or a text is made as a value holding
    // bytes is.
    let holds_bytes = variant.is_some()
        || elements
            .iter()
            .any(|e| e.bytes || e.body.is_some() || e.list.is_some())
        || groups.iter().any(GroupPart::holds_bytes);
    // The constructors, the parameters and the members they fill, which the
    // value that borrows its byte string declares under its own name.
    let mut signature: Option<(String, String)> = None;
    if !names.is_empty() {
        let mut params: Vec<String> = parts
            .iter()
            .map(|part| match part {
                Part::Element(index) => {
                    let e = &elements[*index];
                    format!("{} {}", e.presented(), e.name)
                }
                Part::Group(index) => {
                    let g = &groups[*index];
                    format!("{} {}", g.holds(), g.name)
                }
            })
            .collect();
        let mut inits: Vec<String> = parts
            .iter()
            .map(|part| match part {
                Part::Element(index) => {
                    let e = &elements[*index];
                    if e.body.is_some() {
                        format!("{}(std::move({}))", member(&e.name), e.name)
                    } else {
                        format!("{}({})", member(&e.name), e.name)
                    }
                }
                // A group that holds bytes is moved in, as a body is.
                Part::Group(index) => {
                    let g = &groups[*index];
                    if g.holds_bytes() {
                        format!("{}(std::move({}))", member(&g.name), g.name)
                    } else {
                        format!("{}({})", member(&g.name), g.name)
                    }
                }
            })
            .collect();
        // The arm the value holds comes last, after the fields before it.
        if let Some(variant) = &variant {
            params.push(format!("{} body", variant.type_name));
            inits.push(format!("{}(std::move(body))", member("body")));
        }
        signature = Some((params.join(", "), inits.join(", ")));
    }
    // A value with no value made by default, such as the value that borrows a
    // byte string its bound asks bytes of, declares no default constructor.
    let constructors = |name: &str, by_default: bool| {
        let mut text = if by_default {
            format!("    {name}() = default;\n")
        } else {
            String::new()
        };
        if let Some((params, inits)) = &signature {
            let (constexpr, noexcept) = if holds_bytes {
                ("", "")
            } else {
                ("constexpr ", " noexcept")
            };
            text.push_str(&format!(
                "    /// The value of each element it presents, in declaration order (ADR 0059 §5).\n\
                 \x20   {constexpr}{name}({params}){noexcept}\n\
                 \x20       : {inits} {{}}\n"
            ));
        }
        text
    };
    let mut members = constructors(struct_name, true);
    // Where the accessors start, which the value that borrows its byte string
    // declares as they are.
    let accessors_at = members.len();
    for part in &parts {
        let e = match part {
            Part::Element(index) => &elements[*index],
            // A group is presented by reference, as the value holds it.
            Part::Group(index) => {
                let g = &groups[*index];
                let which = if g.optional() {
                    "where its gate leaves them in"
                } else {
                    "as the arm the value holds"
                };
                let constexpr = if g.holds_bytes() { "" } else { "constexpr " };
                members.push_str(&format!(
                    "    /// The fields `{label}` decides, {which}.\n\
                     \x20   [[nodiscard]] {constexpr}const {holds}& {name}() const noexcept {{ return {held}; }}\n",
                    label = g.label(),
                    holds = g.holds(),
                    name = g.name,
                    held = member(&g.name)
                ));
                continue;
            }
        };
        let name = &e.name;
        let held = member(name);
        // A body is presented by reference: the value holds it whole, as an
        // optional value where a gate decides it.
        if e.body.is_some() {
            let what = if e.optional {
                "the body it holds where a gate leaves it in"
            } else {
                "the body it holds"
            };
            members.push_str(&format!(
                "    /// The `{name}` element, {what}.\n\
                 \x20   [[nodiscard]] const {}& {name}() const noexcept {{ return {held}; }}\n",
                e.holds()
            ));
            continue;
        }
        // A list is viewed within its bound, as the value holds it; one a gate
        // decides, where it is present.
        if e.list.is_some() {
            let (what, body) = if e.optional {
                (
                    "the entries it holds where a gate leaves them in",
                    format!(
                        "if (!{held}) {{ return std::nullopt; }} return {}(*{held});",
                        e.view
                    ),
                )
            } else {
                ("the entries it holds", format!("return {held};"))
            };
            members.push_str(&format!(
                "    /// The `{name}` element, {what}.\n\
                 \x20   [[nodiscard]] {} {name}() const noexcept {{ {body} }}\n",
                e.presented()
            ));
            continue;
        }
        let constexpr = if e.bytes { "" } else { "constexpr " };
        // An optional byte string is viewed where it is present.
        let body = if e.bytes && e.optional {
            format!(
                "if (!{held}) {{ return std::nullopt; }} return {}(*{held});",
                e.view
            )
        } else {
            format!("return {held};")
        };
        let what = if plan.presence(e.field) == Presence::Stated {
            format!("The `{name}` element, where the content it measures is absent.")
        } else if e.optional {
            format!("The `{name}` element, where a gate leaves it in.")
        } else {
            format!("The `{name}` element.")
        };
        members.push_str(&format!(
            "    /// {what}\n\
             \x20   [[nodiscard]] {constexpr}{} {name}() const noexcept {{ {body} }}\n",
            e.presented()
        ));
    }
    if let Some(variant) = &variant {
        members.push_str(&format!(
            "    /// The arm the value holds, each arm's body the value of its codec.\n\
             \x20   [[nodiscard]] const {}& body() const noexcept {{ return {}; }}\n",
            variant.type_name,
            member("body")
        ));
        // A variant whose caller hands its tag has no field that holds it: the
        // value answers the tag of the arm it holds, which is the tag its
        // caller writes and hands the decode of a value of that arm.
        if plan
            .model
            .variant
            .as_ref()
            .is_some_and(|v| v.tag_field.is_none())
        {
            members.push_str(&variant.tag_accessor(&member("body")));
        }
    }

    // A default-made value holds what its declared flag values give its
    // carrier (`<sce:flag value=..>`), which is what lets a variant's marked
    // default arm encode its own wire tag (RFC variant-default-uniformity);
    // a byte string holds the fewest bytes its bound admits, a value of an enum
    // the first value its document declares, and every other element holds its
    // zero.
    let init_of = |e: &Presented<'_>| match &e.field.sce_type {
        // A closed set does not hold its carrier's zero unless it declares it,
        // so a value of an enum starts at the first value its document
        // declares, which every enum has.
        SceType::Enum(r) if !e.optional => format!("{{{}}}", l.enum_default_expr(&r.alias)),
        // The constant of a flag: the value the document fixes it to
        // (docs/adr/0100 §3) or the one its `value=` seeds.
        _ if !e.optional && e.field.flags.iter().any(|fl| fl.constant().is_some()) => {
            cpp_flag_default_init(e.field)
        }
        _ => "{}".to_string(),
    };
    let mut private = String::new();
    if !names.is_empty() {
        private.push_str("\nprivate:\n");
        for part in &parts {
            let e = match part {
                Part::Element(index) => &elements[*index],
                // A group a value made by default holds is none, or the arm
                // present while no gate holds.
                Part::Group(index) => {
                    let g = &groups[*index];
                    private.push_str(&format!(
                        "    {} {}{};\n",
                        g.holds(),
                        member(&g.name),
                        g.default_init()
                    ));
                    continue;
                }
            };
            private.push_str(&format!(
                "    {} {}{};\n",
                e.holds(),
                member(&e.name),
                init_of(e)
            ));
        }
        // A value made by default holds the arm marked `default="true"`, which
        // encodes its own tag; else the first.
        if let Some(variant) = &variant {
            // The arm marked default is never under a feature, but one before
            // it may be, so its place is that of a build.
            let init = match variant.default_index {
                Some(i) => format!("{{std::in_place_index_t<{}>{{}}}}", variant.index(i)),
                None => "{}".to_string(),
            };
            private.push_str(&format!(
                "    {} {}{init};\n",
                variant.type_name,
                member("body")
            ));
        }
    }

    // The decode makes the value by its constructor from the locals it read:
    // a byte string through its bound's one door (where it is present, for one
    // a gate decides), and a derived number read and dropped, since the value
    // derives it. A carrier keeps the flags it was read with.
    let mut decoded = String::new();
    // Each element the value presents alone, with whether the decode read it
    // into a `std::optional`, then each member of a group, which the decode
    // reads into one where its own gate decides it.
    let decoded_parts = || {
        elements.iter().map(|e| (e, e.optional)).chain(
            groups
                .iter()
                .flat_map(|g| g.members.iter())
                .map(|m| (m, m.read_optionally())),
        )
    };
    // A list the decode read is held to its bound by the same door, past which
    // it has too many entries (where it is present, for one a gate decides).
    // A list held to a law is then held to it from the start the frame gave,
    // past which an entry says what its place does not ask of it; one a group
    // holds, before the group is made of it.
    for (e, optional) in decoded_parts().filter(|(e, _)| e.law.is_some()) {
        let (name, view) = (&e.name, &e.view);
        let start = decoded_law_start(plan, l, &e.field.id, view);
        let make = |indent: &str, list: &str, into: &str| {
            format!(
                "{indent}const auto _l_{name} = {view}::list_type::make({list});\n\
                 {indent}if (!_l_{name}) {{\n\
                 {indent}    return ::SCE::Forge::CodecError::TooManyElements;\n\
                 {indent}}}\n\
                 {indent}{into} = {view}::make({start}, *_l_{name});\n\
                 {indent}if (!_b_{name}) {{\n\
                 {indent}    return ::SCE::Forge::CodecError::PresentIfMismatch;\n\
                 {indent}}}\n"
            )
        };
        if optional {
            decoded.push_str(&format!(
                "        std::optional<{view}> _b_{name};\n\
                 \x20       if ({name}) {{\n\
                 {}\
                 \x20       }}\n",
                make("            ", &format!("*{name}"), &format!("_b_{name}"))
            ));
        } else {
            decoded.push_str(&make("        ", name, &format!("const auto _b_{name}")));
        }
    }
    // A list a group holds likewise, where its gate leaves it in, before the
    // group is made of it.
    for (e, optional) in decoded_parts().filter(|(e, _)| e.list.is_some() && e.law.is_none()) {
        let (name, view) = (&e.name, &e.view);
        if optional {
            decoded.push_str(&format!(
                "        std::optional<{view}> _b_{name};\n\
                 \x20       if ({name}) {{\n\
                 \x20           _b_{name} = {view}::make(*{name});\n\
                 \x20           if (!_b_{name}) {{\n\
                 \x20               return ::SCE::Forge::CodecError::TooManyElements;\n\
                 \x20           }}\n\
                 \x20       }}\n"
            ));
        } else {
            decoded.push_str(&format!(
                "        const auto _b_{name} = {view}::make({name});\n\
                 \x20       if (!_b_{name}) {{\n\
                 \x20           return ::SCE::Forge::CodecError::TooManyElements;\n\
                 \x20       }}\n"
            ));
        }
    }
    // A byte string or a text a group holds is held to its bound likewise,
    // where its gate leaves it in, before the group is made of it.
    for (e, optional) in decoded_parts().filter(|(e, _)| e.bytes) {
        let (name, view) = (&e.name, &e.view);
        if optional {
            decoded.push_str(&format!(
                "        std::optional<{view}> _b_{name};\n\
                 \x20       if ({name}) {{\n\
                 \x20           _b_{name} = {view}::make(*{name});\n\
                 \x20           if (!_b_{name}) {{\n\
                 \x20               return ::SCE::Forge::CodecError::LengthOutOfRange;\n\
                 \x20           }}\n\
                 \x20       }}\n"
            ));
        } else {
            decoded.push_str(&format!(
                "        const auto _b_{name} = {view}::make({name});\n\
                 \x20       if (!_b_{name}) {{\n\
                 \x20           return ::SCE::Forge::CodecError::LengthOutOfRange;\n\
                 \x20       }}\n"
            ));
        }
    }
    for field in &plan.model.fields {
        if derived_number(plan, &field.id) {
            decoded.push_str(&format!("        (void){};\n", l.codec_field_id(&field.id)));
        }
    }
    // A group is made of the members the decode read: those one gate leaves
    // in or out together, or those of the arm the gates hold.
    for g in &groups {
        decoded.push_str(&g.decoded(plan.model, l));
    }
    // The value is made of what was read, by position: the codec's own value
    // and the value that borrows its byte string alike.
    let mut made = String::new();
    for part in &parts {
        let e = match part {
            Part::Element(index) => &elements[*index],
            Part::Group(index) => {
                let g = &groups[*index];
                let value = if g.holds_bytes() {
                    format!("std::move(_g_{})", g.name)
                } else {
                    format!("_g_{}", g.name)
                };
                made.push_str(&format!("            /*{name}=*/{value},\n", name = g.name));
                continue;
            }
        };
        let name = &e.name;
        // A number the value states is the one the frame held where none of
        // the content it measures was there, and no value where some was.
        if plan.presence(e.field) == Presence::Stated {
            let absent: Vec<String> = stated_contents(plan, &e.field.id)
                .iter()
                .map(|content| format!("!{}.has_value()", l.codec_field_id(&content.id)))
                .collect();
            made.push_str(&format!(
                "            /*{name}=*/({}) ? std::optional<{ty}>({name}) : std::optional<{ty}>(),\n",
                absent.join(" && "),
                ty = e.view
            ));
            continue;
        }
        let value = match (e.bytes, e.optional) {
            (true, false) => format!("*_b_{name}"),
            (true, true) => format!("_b_{name}"),
            // A body the decode read is moved into the value.
            (false, _) if e.body.is_some() => format!("std::move({name})"),
            // A list is made from the view of the entries the decode read,
            // where a gate leaves them in for one it decides.
            (false, true) if e.list.is_some() => format!("_b_{name}"),
            (false, false) if e.list.is_some() => format!("*_b_{name}"),
            (false, _) => name.clone(),
        };
        made.push_str(&format!("            /*{name}=*/{value},\n"));
    }
    // The arm the decode read is moved in, last.
    if variant.is_some() {
        made.push_str("            /*body=*/std::move(body),\n");
    }
    made.push_str("        };\n");
    // The value that borrows the byte string the codec's decode lends: its
    // constructors and accessors are the value's, its byte string is held as
    // the view, and its decode makes it of the same locals, the byte string's
    // a view of the frame. It has a value made by default only where every
    // view it holds has one; where a bound asks bytes of a view, it is made by
    // its decode or of the views its constructor is handed, and its members
    // take no initializer that no constructor would read.
    let borrowed = plan.model.c11_lent_bytes().map(|_| {
        let name = borrowed_type(struct_name);
        let by_default = elements.iter().all(Presented::presented_has_default);
        let mut private = String::from("\nprivate:\n");
        for part in &parts {
            if let Part::Element(index) = part {
                let e = &elements[*index];
                let init = if by_default {
                    init_of(e)
                } else {
                    String::new()
                };
                private.push_str(&format!(
                    "    {} {}{};\n",
                    e.presented(),
                    member(&e.name),
                    init
                ));
            }
        }
        CppBorrowed {
            members: format!(
                "{}{}",
                constructors(&name, by_default),
                &members[accessors_at..]
            ),
            private,
            decoded: format!("{decoded}        {name} _decoded{{\n{made}"),
            name,
        }
    });
    decoded.push_str(&format!("        {struct_name} _decoded{{\n{made}"));

    // Every refusal the totality analysis names is one the encode writes
    // (docs/adr/0065 §2).
    plan.totality.assert_all_written(struct_name);

    // Each text ends at its last line; the template places it on a line of
    // its own.
    let line = |s: String| s.trim_end_matches('\n').to_string();
    CppSource {
        before: line(before),
        members: line(members),
        private: line(private),
        decoded: line(decoded),
        borrowed: borrowed.map(|b| CppBorrowed {
            members: line(b.members),
            private: line(b.private),
            decoded: line(b.decoded),
            name: b.name,
        }),
    }
}

/// The content the number `id` the value states measures: the gated byte
/// strings, texts, lists and bodies its derivation counts
/// (`codec_totality::stated`).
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

/// One measure of a derived number as the encode reads it.
struct MeasureText {
    /// The number, which is read only where the measure is there.
    size: String,
    /// Where the measure may be absent, the test that it is there.
    present: Option<String>,
    /// Whether the plan says the measure may be absent (`Measure::gated`).
    gated: bool,
}

/// The number `measure` gives where it measures the bytes of a byte string or
/// a text, less or more its `sce:length-arith`, or the entries of a list, read
/// off the local `element` finds the content's ([`Presented::local`]), and,
/// where the content may be absent, the test that it is there; `None` for a
/// measure of anything else. Where a gate leaves the content out, a field
/// beside it holds zero and a flag keeps its bits.
fn content_measure<'a, 'p: 'a>(
    l: &LangCtx,
    element: impl Fn(&CodecField) -> Option<&'a Presented<'p>>,
    measure: &Measure<'_>,
) -> Option<(String, Option<String>)> {
    match &measure.of {
        Measured::Bytes {
            field: bytes,
            offset,
        } => {
            let name = l.codec_field_id(&bytes.id);
            let arith = match offset {
                Offset::None => String::new(),
                Offset::More { by } => format!(" + {by}u"),
                Offset::Less { by, .. } => format!(" - {by}u"),
            };
            // The content is never shorter than what the wire's length takes
            // off ([`LESS_IS_HELD`]).
            if let Offset::Less { held: false, .. } = offset {
                unreachable!("`{}`: {}", bytes.id, LESS_IS_HELD);
            }
            Some(if measure.gated {
                (
                    format!("_e_{name}->size(){arith}"),
                    Some(format!("_e_{name}.has_value()")),
                )
            } else {
                (format!("_e_{name}.size(){arith}"), None)
            })
        }
        // How many entries the list holds, as the source presents it, within
        // its bound.
        Measured::Entries { list } => {
            let counted = element(list)
                .filter(|e| e.list.is_some())
                .expect("a count of entries counts a list the value presents");
            Some(if counted.optional {
                (
                    format!("{}.size()", counted.entries()),
                    Some(format!("{}.has_value()", counted.local())),
                )
            } else {
                (format!("{}.size()", counted.entries()), None)
            })
        }
        _ => None,
    }
}

/// The number `measure`, an encoded length of the body `counted`, gives: the
/// bytes the body's codec encodes it to over a sink that keeps none, handed
/// `handed` (each input it takes, as the call's trailing arguments), counted
/// by the statements written into `out`. A body a gate leaves out is not
/// counted and measures nothing. Where `refusing`, a refusal of the body's
/// encode is passed on, as its write would pass it on; otherwise the count is
/// of what the body's encode wrote before it refused.
fn encoded_measure(
    counted: &Presented<'_>,
    handed: &str,
    refusing: bool,
    measure: &Measure<'_>,
    out: &mut String,
) -> MeasureText {
    let held = counted
        .body
        .as_ref()
        .expect("an encoded length measures a body the value presents");
    let name = &counted.name;
    let call = format!(
        "{}::Wire::encode_source({}, _k_{name}{handed})",
        held.namespace,
        if counted.optional {
            format!("*_r_{name}")
        } else {
            format!("_r_{name}")
        }
    );
    let count = if refusing {
        format!("if (auto _e = {call}; _e) return _e;")
    } else {
        format!("(void){call};")
    };
    out.push_str(&format!("        ::SCE::Forge::CountingSink _k_{name};\n"));
    out.push_str(&if counted.optional {
        format!("        if (_r_{name}) {{\n            {count}\n        }}\n")
    } else {
        format!("        {count}\n")
    });
    MeasureText {
        size: format!("_k_{name}.position()"),
        present: counted
            .optional
            .then(|| format!("{}.has_value()", counted.local())),
        gated: measure.gated,
    }
}

/// `reads_to_end`, of a codec some value of which reads to the end of its
/// frame ([`EncodePlan::last_reads`], docs/adr/0102, amendment of
/// 2026-12-22): whether the value a source presents does, so that a codec that
/// holds it before another read refuses it where it does. The value does
/// where a step that may is there and does; the read after such a step is never
/// there in a value the encode writes, so nothing else is tested. Nothing for a
/// codec no value of which reads to the end.
fn end_function(
    plan: &EncodePlan<'_>,
    elements: &[Presented<'_>],
    variant: Option<&VariantPart>,
    struct_name: &str,
) -> String {
    if plan.last_reads.is_empty() {
        return String::new();
    }
    let mut binds = String::new();
    let mut tests: Vec<String> = Vec::new();
    for step in &plan.last_reads {
        match step {
            // The arm the value holds, whose body reads to the end where its
            // codec's own test says; any other arm does not.
            EndStep::Variant { reading } => {
                let variant =
                    variant.expect("a variant's arm is a step only of a codec that has one");
                binds.push_str("    const auto& _r_body = source::body(src);\n");
                let mut cases = String::new();
                for (i, (held, _)) in variant.arms.iter().enumerate() {
                    if !reading.contains(&held.alias) {
                        continue;
                    }
                    cases.push_str(&variant.guarded(
                        i,
                        &format!(
                            "            case {}:\n\
                             \x20               return {}::reads_to_end({});\n",
                            variant.index(i),
                            held.namespace,
                            variant.arm_body(i, "_r_body")
                        ),
                    ));
                }
                tests.push(format!(
                    "[&]() {{\n\
                     \x20       switch (_r_body.index()) {{\n\
                     {cases}\
                     \x20           default:\n\
                     \x20               return false;\n\
                     \x20       }}\n\
                     \x20   }}()"
                ));
            }
            EndStep::Field { field, read } => {
                let e = elements
                    .iter()
                    .find(|e| e.field.id == field.id)
                    .expect("a step a group does not hold is an element the value presents");
                let local = e.local();
                let held = if e.optional {
                    format!("(*{local})")
                } else {
                    local.clone()
                };
                // What the step reads to the end by where the value holds it:
                // itself, or the body or the last entry its codec answers for.
                let test = match read {
                    EndRead::Never => unreachable!("a step reads to the end in some value"),
                    EndRead::Itself if !e.optional => {
                        tests.push("true".to_string());
                        continue;
                    }
                    // A byte string or a text, read where it is tested.
                    EndRead::Itself if e.list.is_none() => {
                        tests.push(e.source_has_value());
                        continue;
                    }
                    EndRead::Itself => None,
                    EndRead::Body(_) => {
                        let body = e.body.as_ref().expect("a step read as a body is a body");
                        Some(format!("{}::reads_to_end({held})", body.namespace))
                    }
                    // The last entry, as the list's own walk reads its entries.
                    EndRead::LastEntry(_) => {
                        let (entry, _) = e
                            .list
                            .as_ref()
                            .expect("a step read as its last entry is a list");
                        Some(format!(
                            "[&]() {{\n\
                             \x20       bool _t = false;\n\
                             \x20       for (const auto& _x : {held}) {{\n\
                             \x20           _t = {}::reads_to_end(_x);\n\
                             \x20       }}\n\
                             \x20       return _t;\n\
                             \x20   }}()",
                            entry.namespace
                        ))
                    }
                };
                // A body or a list, read once as the source presents it.
                binds.push_str(&format!(
                    "    const auto& {local} = source::{}(src);\n",
                    e.name
                ));
                tests.push(match test {
                    Some(test) if e.optional => format!("({local}.has_value() && {test})"),
                    Some(test) => test,
                    None => format!("{local}.has_value()"),
                });
            }
        }
    }
    format!(
        "/// Whether the frame a source of `{struct_name}` encodes to ends with a read to\n\
         /// the end of the frame, which a codec that holds the value before another\n\
         /// read refuses (docs/adr/0102, amendment of 2026-12-22).\n\
         template <class S>\n\
         [[nodiscard]] bool reads_to_end(const S& src) noexcept(is_nothrow_source<S>::value) {{\n\
         \x20   static_assert(is_source<S>::value, \"S presents every element of {struct_name}\");\n\
         \x20   (void)src;\n\
         {binds}\
         \x20   return {};\n\
         }}\n\n",
        tests.join("\n        || ")
    )
}

/// The statement that returns the refusal of `kind` at `at`, which the totality
/// analysis names (`Totality::require`, docs/adr/0065 §2).
fn refusal(plan: &EncodePlan<'_>, kind: RefusalKind, at: &str) -> String {
    format!("return ::SCE::Forge::{};", plan.totality.require(kind, at))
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
        ElementId::Variant => unreachable!("{}", DERIVED_AS_ROLES_SAY),
    }
}

/// The number `measures` give the derived `element`, as the Rust encode's
/// `combine` gives it (docs/adr/0081 §1), and, where it may not be there, the
/// test that it is, with the statements written into `out` that it needs: the
/// first measure always there fixes it; where every measure may be absent, it
/// is the first one there, and none where none is. Where `refusing`, every
/// other measure there must say the same, or the value is refused as
/// `InconsistentSource`; otherwise the number is the first measure whatever
/// the others say, as a read of a value the encode would refuse answers it.
fn combine(
    plan: &EncodePlan<'_>,
    l: &LangCtx,
    element: &ElementId,
    measures: &[MeasureText],
    refusing: bool,
    out: &mut String,
) -> (String, Option<String>) {
    let named = element.to_string();
    let disagree = || refusal(plan, RefusalKind::InconsistentSource, &named);
    match measures {
        // Nothing measured: zero, as the Rust encode's `combine` holds it.
        [] => ("0".to_string(), None),
        [one] => (one.size.clone(), one.present.clone()),
        _ => {
            let there = |m: &MeasureText| m.present.clone().unwrap_or_else(|| "false".to_string());
            let always: Vec<&MeasureText> = measures.iter().filter(|m| !m.gated).collect();
            let gated: Vec<&MeasureText> = measures.iter().filter(|m| m.gated).collect();
            if let Some((anchor, others)) = always.split_first() {
                if refusing {
                    for other in others {
                        out.push_str(&format!(
                            "        if (static_cast<std::size_t>({}) != static_cast<std::size_t>({})) {}\n",
                            other.size,
                            anchor.size,
                            disagree()
                        ));
                    }
                    for g in &gated {
                        out.push_str(&format!(
                            "        if (({}) && static_cast<std::size_t>({}) != static_cast<std::size_t>({})) {}\n",
                            there(g),
                            g.size,
                            anchor.size,
                            disagree()
                        ));
                    }
                }
                (anchor.size.clone(), None)
            } else {
                let first = format!("_f_{}", derived_local(l, element));
                out.push_str(&format!("        std::optional<std::size_t> {first};\n"));
                // Side by side, the first one there leaving them: an `else if`
                // stands within the `if` before it, a level of nesting for each
                // of them that a compiler has to read (docs/adr/0245).
                out.push_str("        do {\n");
                for g in &gated {
                    out.push_str(&format!(
                        "            if ({}) {{\n                \
                         {first} = static_cast<std::size_t>({});\n                \
                         break;\n            }}\n",
                        there(g),
                        g.size
                    ));
                }
                out.push_str("        } while (false);\n");
                if refusing {
                    for g in gated.iter().skip(1) {
                        out.push_str(&format!(
                            "        if (({}) && static_cast<std::size_t>({}) != *{first}) {}\n",
                            there(g),
                            g.size,
                            disagree()
                        ));
                    }
                }
                (format!("*{first}"), Some(format!("{first}.has_value()")))
            }
        }
    }
}

/// The statements, written into `out`, that make the derived number of
/// `element` from what it measures ([`combine`], refusing measures that
/// disagree as `InconsistentSource`). A field holds it as `_d_<field>`,
/// refused as `LengthOutOfRange` where it may not fit; where nothing it
/// measures is there, the field holds
/// zero, what the group that holds it holds on that side, or what the value
/// states, which must then be what the content says where there is content.
/// A flag's number is answered as the fold of it into its carrier.
fn derive_number(
    plan: &EncodePlan<'_>,
    l: &LangCtx,
    element: &ElementId,
    into: &NumberInto<'_>,
    measures: &[MeasureText],
    out: &mut String,
) -> Option<Fold> {
    let named = element.to_string();
    let disagree = || refusal(plan, RefusalKind::InconsistentSource, &named);
    let (size, present) = combine(plan, l, element, measures, true, out);
    match (element, into) {
        (
            ElementId::Field(_),
            NumberInto::Field {
                field,
                narrow,
                absent,
            },
        ) => {
            let ty = l.type_name(&field.sce_type);
            let name = l.codec_field_id(&field.id);
            // A number past what the field holds is no frame (docs/adr/0065 §5).
            if *narrow == Narrow::Checked {
                let most = largest_held(field)
                    .expect("a length that may not fit its field is held in an integer field");
                let past = format!("static_cast<std::uint64_t>({size}) > 0x{most:X}ull");
                let test = match &present {
                    Some(there) => format!("({there}) && {past}"),
                    None => past,
                };
                out.push_str(&format!(
                    "        if ({test}) {}\n",
                    refusal(plan, RefusalKind::LengthOutOfRange, &named)
                ));
            }
            // Where the content is not, zero, or what the group that holds the
            // field holds on that side, bound from the arm the value holds
            // (zero where it holds none, as the Rust encode reads it), or what
            // the value states.
            let otherwise = match absent {
                Absent::Group | Absent::Stated => format!("_e_{name}.value_or({ty}{{0}})"),
                Absent::Never | Absent::Zero => format!("{ty}{{0}}"),
            };
            let value = match &present {
                None => format!("static_cast<{ty}>({size})"),
                Some(there) => format!("{there} ? static_cast<{ty}>({size}) : {otherwise}"),
            };
            out.push_str(&format!("        const {ty} _d_{name} = {value};\n"));
            // A value that states the number beside content says it twice,
            // and must say what the content does.
            if *absent == Absent::Stated {
                let there = present
                    .as_deref()
                    .expect("a number the value states is free: every measure may be absent");
                out.push_str(&format!(
                    "        if (({there}) && _e_{name}.has_value() && *_e_{name} != _d_{name}) {}\n",
                    disagree()
                ));
            }
            None
        }
        (ElementId::Flag { flag, .. }, NumberInto::Flag) => Some(Fold {
            flag: flag.clone(),
            bits: format!("static_cast<std::uint64_t>({size})"),
            present,
        }),
        _ => unreachable!("{}", NUMBER_INTO_ITS_KIND),
    }
}

/// The bounds of a list, a byte string or a text as the arguments of its
/// `Bounded`: the most it holds, `::SCE::Forge::kUnbounded` where the protocol
/// states none (docs/adr/0077 §7), then the fewest where that is not none.
fn bounds_args(bound: &Bound) -> String {
    let most = bound.most.map_or_else(
        || "::SCE::Forge::kUnbounded".to_string(),
        |most| most.to_string(),
    );
    if bound.least == 0 {
        most
    } else {
        format!("{most}, {}", bound.least)
    }
}

/// The write of the whole fixed field `f`, whose value is `value`, as its bytes
/// in its byte order (docs/adr/0095 §1): one of the sink's widths, or a byte at
/// a time for a width the sink has no write of.
fn fixed_write(plan: &EncodePlan<'_>, f: &CodecField, value: &str) -> String {
    let span =
        BitSpan::of(f, plan.model.default_endian).expect("a fixed write is of a fixed field");
    let side = if matches!(span.endian, Endian::Little) {
        "le"
    } else {
        "be"
    };
    let calls: Vec<String> = match span.bytes {
        1 => vec![format!("w.write_u8(static_cast<std::uint8_t>({value}))")],
        n @ (2 | 4 | 8) => {
            let b = 8 * n;
            vec![format!(
                "w.write_u{b}_{side}(static_cast<std::uint{b}_t>({value}))"
            )]
        }
        _ => (span.byte..span.end())
            .map(|at| {
                let down = 8 * span.rank(at).expect("a byte of the word");
                format!(
                    "w.write_u8(static_cast<std::uint8_t>(static_cast<std::uint64_t>({value}) >> {down}))"
                )
            })
            .collect(),
    };
    calls
        .iter()
        .map(|call| format!("        if (auto _e = {call}; _e) return _e;\n"))
        .collect()
}

#[cfg(test)]
mod tests {
    //! What the C++ printer prints for the forms it lowers, pinned on the
    //! codecs of the resources that hold them. Whether the printed C++
    //! compiles and writes the bytes and refusals the model writes is held by
    //! the catalog's byte cases in the C++ conformance harness, and what no
    //! case can state by its `positional_forms_generated_test`.

    use std::path::{Path, PathBuf};

    use crate::generator::Language;
    use crate::{compile_forge_with_imports, DocumentLabel, ForgeCompileOptions};

    fn resources() -> PathBuf {
        Path::new(crate::PACKAGE_DIR).join("../tests/forge/resources")
    }

    /// Every file the C++ backend generates for the resource `stem`, in one
    /// text.
    fn cpp_of(stem: &str) -> String {
        let dir = resources();
        let text = std::fs::read_to_string(dir.join(format!("{stem}.scxml")))
            .unwrap_or_else(|e| panic!("read {stem}.scxml: {e}"));
        compile_forge_with_imports(
            &text,
            DocumentLabel::symmetric(stem),
            Language::Cpp,
            &dir,
            &ForgeCompileOptions::default(),
        )
        .unwrap_or_else(|e| panic!("{stem} generates C++: {e}"))
        .files
        .into_iter()
        .map(|(_, code)| code)
        .collect::<Vec<_>>()
        .join("\n")
    }

    fn holds(stem: &str, code: &str, fragment: &str) {
        assert!(
            code.contains(fragment),
            "{stem}: the printed C++ holds `{fragment}`:\n{code}"
        );
    }

    /// Two byte strings always there share one length: the first says it, and
    /// the second is held to it before the first byte.
    #[test]
    fn a_length_two_contents_share_is_the_first_and_the_second_is_held_to_it() {
        let stem = "codec_length_shared";
        let code = cpp_of(stem);
        holds(
            stem,
            &code,
            "        if (static_cast<std::size_t>(_e_beta.size()) != \
             static_cast<std::size_t>(_e_alpha.size())) return \
             ::SCE::Forge::CodecError::InconsistentSource;\n",
        );
        holds(
            stem,
            &code,
            "        const uint8_t _d_span_len = static_cast<uint8_t>(_e_alpha.size());\n",
        );
    }

    /// Two gated byte strings share one length, which the value states where
    /// neither is there: the first there says it, the other there is held to
    /// it, and what the value states is held to it where there is content.
    #[test]
    fn a_length_the_value_states_is_derived_from_the_first_content_there() {
        let stem = "codec_length_stated";
        let code = cpp_of(stem);
        holds(
            stem,
            &code,
            "        std::optional<std::size_t> _f_span_len;\n\
             \x20       do {\n\
             \x20           if (_e_alpha.has_value()) {\n\
             \x20               _f_span_len = static_cast<std::size_t>(_e_alpha->size());\n\
             \x20               break;\n\
             \x20           }\n\
             \x20           if (_e_beta.has_value()) {\n\
             \x20               _f_span_len = static_cast<std::size_t>(_e_beta->size());\n\
             \x20               break;\n\
             \x20           }\n\
             \x20       } while (false);\n\
             \x20       if ((_e_beta.has_value()) && static_cast<std::size_t>(_e_beta->size()) \
             != *_f_span_len) return ::SCE::Forge::CodecError::InconsistentSource;\n",
        );
        holds(
            stem,
            &code,
            "        const uint8_t _d_span_len = _f_span_len.has_value() ? \
             static_cast<uint8_t>(*_f_span_len) : _e_span_len.value_or(uint8_t{0});\n\
             \x20       if ((_f_span_len.has_value()) && _e_span_len.has_value() && \
             *_e_span_len != _d_span_len) return ::SCE::Forge::CodecError::InconsistentSource;\n",
        );
        // Presented as no value where content says it, and read so.
        holds(
            stem,
            &code,
            "std::optional<uint8_t> span_len() const noexcept",
        );
        holds(
            stem,
            &code,
            "/*span_len=*/(!alpha.has_value() && !beta.has_value()) ? \
             std::optional<uint8_t>(span_len) : std::optional<uint8_t>(),\n",
        );
    }

    /// An enum a group holds is printed, and the arm made by default starts
    /// it at the first value its document declares.
    #[test]
    fn an_enum_a_group_holds_starts_at_its_first_value() {
        let stem = "codec_group_enum";
        let code = cpp_of(stem);
        assert!(
            code.lines()
                .any(|line| line.contains(" state_{") && line.ends_with("::DefaultSession};")),
            "{stem}: the arm holds `state` from the enum's first value:\n{code}"
        );
        holds(stem, &code, "_e_state = static_cast<");
    }

    /// An input a body always there says in some of its values only is
    /// answered as the body answers it, no value from the arm that does not
    /// read it.
    #[test]
    fn an_input_a_body_says_in_part_is_answered_as_the_body_answers_it() {
        let stem = "codec_some_arms_say_forward";
        let code = cpp_of(stem);
        holds(
            stem,
            &code,
            "[[nodiscard]] std::optional<std::uint8_t> input_n(const S& src)",
        );
        holds(stem, &code, "::input_n(source::body(src));\n");
    }

    /// A chain hands each entry an input the entry does not say, from the
    /// entry before, as it walks the entries.
    #[test]
    fn a_chain_hands_each_entry_what_the_entry_before_was() {
        let stem = "codec_chain_handed";
        let code = cpp_of(stem);
        holds(
            stem,
            &code,
            "        {\n            std::uint8_t _prev_after_marker = 0;\n",
        );
        holds(
            stem,
            &code,
            "::Wire::encode_source(_x, w, _prev_after_marker, _o_entries); _e) return _e;\n\
             \x20               _prev_after_marker = static_cast<std::uint8_t>(",
        );
        holds(stem, &code, " == 0x4u);\n            }\n        }\n");
    }

    /// A list a group holds whose entries say the input it hands them is held
    /// to its law in the arm: the law is defined before the arm's class that
    /// holds the list as a `Lawful` of it, the flag bound to every entry is the
    /// start of the list the arm the value holds keeps, and the decode holds
    /// the list it read to the law from the flag the frame gave.
    #[test]
    fn a_list_a_group_holds_is_held_to_its_law_in_the_arm() {
        let stem = "codec_repeat_flag_group";
        let code = cpp_of(stem);
        let law = "using CodecRepeatFlagGroupEntriesLaw = ";
        let held = "CodecRepeatFlagGroupEntriesLaw> entries_{};\n";
        holds(stem, &code, law);
        holds(stem, &code, held);
        assert!(
            code.find(law) < code.find(held),
            "{stem}: the law is defined before the arm that holds the list:\n{code}"
        );
        holds(
            stem,
            &code,
            "        if (_r_entries.has_value()) {\n\
             \x20           _f_head = (_f_head & ~0x1ull) | \
             static_cast<std::uint64_t>(static_cast<std::size_t>((*_r_entries).start()));\n\
             \x20       }\n",
        );
        holds(
            stem,
            &code,
            "CodecRepeatFlagGroupEntriesLaw>::make((((head >> 0) & 0x1) != 0), *_l_entries);\n",
        );
    }

    /// A list a group holds whose entries say the codec's own input it hands
    /// them says that input by its start, read off the arm the value holds:
    /// the input's own function reads the group once and answers the start of
    /// the list where the value holds the arm that holds it and nothing
    /// otherwise, and the encode is not handed the input.
    #[test]
    fn an_input_a_list_a_group_holds_says_is_read_off_the_arm() {
        let stem = "codec_repeat_flag_forward_group";
        let code = cpp_of(stem);
        holds(
            stem,
            &code,
            "[[nodiscard]] std::optional<std::uint8_t> input_wide(const S& src)",
        );
        holds(
            stem,
            &code,
            "    const auto& _r_head_l = source::head_l(src);\n\
             \x20   return (_r_head_l.index() == 0u ? std::optional<std::uint8_t>(\
             static_cast<std::uint8_t>(source::entries(std::get<0>(_r_head_l)).start())) : \
             std::optional<std::uint8_t>{});\n",
        );
        holds(
            stem,
            &code,
            "encode_source(const S& src, ::SCE::Forge::SceSink& w) noexcept(",
        );
    }

    /// A list a gate decides that shares its count with a list always there,
    /// and whose entries say the flag it hands them, is held to its law in the
    /// `Aligned` of the two the arm holds: the pair's second list is a
    /// `Lawful` of the law, the flag is the start of the list the encode kept
    /// off that arm, and the decode holds the list it read to the law from the
    /// flag the frame gave before it pairs the two.
    #[test]
    fn a_list_held_to_its_law_is_paired_with_the_list_it_shares_its_count_with() {
        let stem = "codec_repeat_flag_aligned_group";
        let code = cpp_of(stem);
        let law = "using CodecRepeatFlagAlignedGroupWeightsLaw = ";
        let pair = "CodecRepeatFlagAlignedGroupWeightsLaw>> links_weights_{};\n";
        holds(stem, &code, law);
        holds(stem, &code, pair);
        assert!(
            code.find(law) < code.find(pair),
            "{stem}: the law is defined before the arm that holds the pair:\n{code}"
        );
        holds(
            stem,
            &code,
            "        if (_r_weights.has_value()) {\n\
             \x20           _f_head = (_f_head & ~0x1ull) | \
             static_cast<std::uint64_t>(static_cast<std::size_t>((*_r_weights).start()));\n\
             \x20       }\n",
        );
        holds(
            stem,
            &code,
            "CodecRepeatFlagAlignedGroupWeightsLaw>::make((((head >> 0) & 0x1) != 0), *_l_weights);\n",
        );
        holds(
            stem,
            &code,
            "CodecRepeatFlagAlignedGroupWeightsLaw>>::make(*_b_links, *_b_weights);\n",
        );
    }

    /// A list always there that shares its count with a list a gate decides,
    /// and whose entries say the flag it hands them, is held to its law in
    /// every arm: as the first list of the `Aligned` the arm where the gate
    /// holds holds, and alone in the other. The flag is the start of the list
    /// the encode kept off whichever arm the value holds, and the decode holds
    /// the list it read to the law from the flag the frame gave before it
    /// pairs the two.
    #[test]
    fn a_list_always_there_held_to_its_law_is_paired_with_a_gated_list() {
        let stem = "codec_repeat_flag_aligned_always";
        let code = cpp_of(stem);
        let law = "using CodecRepeatFlagAlignedAlwaysLinksLaw = ";
        let pair = "CodecRepeatFlagAlignedAlwaysLinksLaw>, ::SCE::Forge::Bounded<std::vector<";
        holds(stem, &code, law);
        holds(stem, &code, pair);
        holds(stem, &code, " links_weights_{};\n");
        assert!(
            code.find(law) < code.find(pair),
            "{stem}: the law is defined before the arm that holds the pair:\n{code}"
        );
        holds(
            stem,
            &code,
            "        if (_r_links.has_value()) {\n\
             \x20           _f_head = (_f_head & ~0x1ull) | \
             static_cast<std::uint64_t>(static_cast<std::size_t>((*_r_links).start()));\n\
             \x20       }\n",
        );
        holds(
            stem,
            &code,
            "CodecRepeatFlagAlignedAlwaysLinksLaw>::make((((head >> 0) & 0x1) != 0), *_l_links);\n",
        );
        holds(stem, &code, "::make(*_b_links, *_b_weights);\n");
    }

    /// A gate on a chain's membership that no group holds is tested on the
    /// entries of the chain the value presents, beside the input it is handed.
    #[test]
    fn a_membership_no_group_holds_is_tested_on_the_chain_s_entries() {
        let stem = "codec_chain_has_input";
        let code = cpp_of(stem);
        holds(
            stem,
            &code,
            "        if (([&]() { for (const auto& _x : _r_entries) { if (",
        );
        holds(
            stem,
            &code,
            " == 0x7u) return true; } return false; }() || \
             ((static_cast<std::uint64_t>(urgent) & 0x1ull) != 0)) != _e_priority.has_value()) \
             return ::SCE::Forge::CodecError::PresentIfMismatch;\n",
        );
    }

    /// The encoded length of a body that can refuse passes the refusal on, and
    /// a one-byte field refuses a length past what it holds.
    #[test]
    fn an_encoded_length_passes_the_body_s_refusal_on_and_is_held_to_its_field() {
        let stem = "codec_encoded_length_checked";
        let code = cpp_of(stem);
        holds(
            stem,
            &code,
            "::Wire::encode_source(_r_inner, _k_inner); _e) return _e;\n",
        );
        holds(
            stem,
            &code,
            "        if (static_cast<std::uint64_t>(_k_inner.position()) > 0xFFull) return \
             ::SCE::Forge::CodecError::LengthOutOfRange;\n\
             \x20       const uint8_t _d_inner_size = static_cast<uint8_t>(_k_inner.position());\n",
        );
    }

    /// A tag that leaves flags out (docs/adr/0100 §1.1) is matched with their
    /// bits cleared, and held so by the default arm; the encode reads the arm's
    /// tag once and writes it into the bits it covers, the excepted flag `Z`
    /// kept the value's or a parent's, and no flag the tag covers set by one.
    #[test]
    fn a_tag_that_leaves_flags_out_is_matched_masked_and_written_into_its_covered_bits() {
        let stem = "codec_variant_tag_except_plain";
        let code = cpp_of(stem);
        holds(
            stem,
            &code,
            "        switch (static_cast<uint8_t>(header & 0x7F)) {\n",
        );
        holds(
            stem,
            &code,
            "/*tag=*/static_cast<uint8_t>(header & 0x7F),\n",
        );
        holds(
            stem,
            &code,
            "        _f_header = (_f_header & ~0x7Full) | (_t_body & 0x7Full);\n",
        );
        assert_eq!(
            code.matches("std::uint64_t _t_body = 0;").count(),
            1,
            "{stem}: the tag is read once for the three flags it covers:\n{code}"
        );
        holds(stem, &code, "    std::optional<bool> header_z;\n");
        assert!(
            !code.contains("std::optional<bool> header_m;"),
            "{stem}: a flag the tag covers is the arm's, and no parent sets it:\n{code}"
        );
    }

    /// A dispatch at an arm and at the default arm outside the tag (docs/adr/0100
    /// §1.2) hands the body the bits of its flag on decode, and the encode fills
    /// the flag from the arm the body holds, read as an embed's body is, only
    /// where the value holds an arm that dispatches it. The tag the body's
    /// default arm holds is taken whole and refused where the flag has no bits
    /// for it, before the first byte.
    #[test]
    fn a_dispatch_at_an_arm_outside_the_tag_is_derived_from_the_body_s_arm() {
        let stem = "codec_variant_dispatch_at_arm";
        let code = cpp_of(stem);
        let body = "::SCE::Generated::CodecVariantTagExceptByEnc";
        holds(
            stem,
            &code,
            &format!(
                "{body}::CodecVariantTagExceptByEnc::decode(cursor, \
                 static_cast<std::uint8_t>((header >> 4) & 0x3));\n"
            ),
        );
        holds(stem, &code, "        bool _p_header_enc_said = false;\n");
        holds(
            stem,
            &code,
            &format!(
                "            case 1: {{\n\
                 \x20               const auto& _v = {body}::source::body(*std::get_if<1>(&_r_body));\n"
            ),
        );
        holds(
            stem,
            &code,
            &format!(
                "            case 2: {{\n\
                 \x20               const auto& _v = {body}::source::body(std::get_if<2>(&_r_body)->body);\n"
            ),
        );
        holds(
            stem,
            &code,
            "                    case 3: _p_header_enc |= static_cast<std::uint64_t>(std::get_if<3>(&_v)->tag); break;\n",
        );
        holds(stem, &code, "                _p_header_enc_said = true;\n");
        holds(
            stem,
            &code,
            "        if (_p_header_enc_said) {\n            \
             if (_p_header_enc > 0x3ull) return ::SCE::Forge::CodecError::LengthOutOfRange;\n            \
             _f_header = (_f_header & ~0x30ull) | (_p_header_enc << 4);\n        }\n",
        );
    }

    /// A dispatch inside the tag (docs/adr/0100 §1.2): a known arm holds the one
    /// inner arm the tag names, decoded and written as that arm's codec, and the
    /// default arm is the pair of its tag and its body, made by `make`, which
    /// refuses a tag an arm names or one with an excepted bit and a body whose
    /// arm the tag's bits do not name; the decode makes the pair it read.
    #[test]
    fn a_dispatch_inside_the_tag_holds_the_inner_arm_and_the_checked_pair() {
        let stem = "codec_variant_tag_except";
        let code = cpp_of(stem);
        let pair = "CodecVariantTagExceptDefaultArm<::SCE::Generated::CodecVariantTagExceptByEnc::CodecVariantTagExceptByEnc>";
        holds(
            stem,
            &code,
            "            case 4: {\n                auto _arm = \
             ::SCE::Generated::CodecVariantTagExceptUnit::CodecVariantTagExceptUnit::decode(cursor);\n",
        );
        holds(
            stem,
            &code,
            "template <class B>\nclass CodecVariantTagExceptDefaultArm {\n",
        );
        holds(
            stem,
            &code,
            "    [[nodiscard]] static std::optional<CodecVariantTagExceptDefaultArm> make(uint8_t tag, B body) {\n\
             \x20       if ((static_cast<std::uint64_t>(tag) & 0x80ull) != 0) return std::nullopt;\n\
             \x20       switch (tag) {\n\
             \x20           case 0x4:\n\
             \x20           case 0x21:\n\
             \x20           case 0x33:\n\
             \x20           case 0x42:\n\
             \x20               return std::nullopt;\n",
        );
        holds(
            stem,
            &code,
            "        if (_named != ((static_cast<std::uint64_t>(tag) >> 5) & 0x3ull)) return std::nullopt;\n",
        );
        holds(stem, &code, &format!("    {pair}\n>;\n"));
        holds(
            stem,
            &code,
            &format!(
                "                body = {pair}(static_cast<uint8_t>(header & 0x7F), std::move(*_arm));\n"
            ),
        );
        holds(
            stem,
            &code,
            "::decode(cursor, static_cast<std::uint8_t>((header >> 5) & 0x3));\n",
        );
        holds(
            stem,
            &code,
            "            case 4: _t_body = static_cast<std::uint64_t>(std::get_if<4>(&_r_body)->tag()); break;\n",
        );
        holds(
            stem,
            &code,
            "struct is_default_arm<CodecVariantTagExceptDefaultArm<B>> : \
             ::SCE::Generated::CodecVariantTagExceptByEnc::is_source<B> {};\n",
        );
        holds(
            stem,
            &code,
            "::Wire::encode_source(std::get_if<4>(&_r_body)->body(), w); _e) return _e;\n",
        );
    }
}
