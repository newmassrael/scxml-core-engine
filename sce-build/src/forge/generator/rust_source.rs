// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The Rust source interface of a codec (docs/adr/0058, docs/adr/0232,
//! docs/adr/0171 amendment of 2026-12-17): `{Codec}Source`, the trait a value
//! implements to say what it presents, `{Codec}Parts`, a value of it held in
//! the types a caller already has, and the one write of every form.
//!
//! A codec's grammar is an interface. What a value of it says — its *presented*
//! elements, in [`codec_roles`](crate::forge::codec_roles) — is a method each;
//! what the encoding determines from those (a length, a count, the flag a gated
//! field is announced by) is not a method but computed by the encode, as the
//! encoding rules of ASN.1 compute a length and never take it from the value.
//! Where the build prints the codec, `{Codec}Source` is the trait every form is
//! written through: a consumer's type implements it as the codec's own value,
//! view and parts do, and `{Codec}Wire::write_printed` reads each accessor
//! where the value lies, one function for each type it is handed, so no parts
//! value is built between a value and its wire. Where the build reads the codec
//! by its table, the table writes the layout of the codec's own forms, sealed
//! behind the hidden `{Codec}Form` (docs/adr/0180, D5), and a consumer's value
//! reaches it by filling the parts (`{Codec}Parts::of`), the layout it reads.
//!
//! Every statement here is the Rust statement the codec's own `encode` writes for
//! the same wire, with its reads made through the accessors and its derived
//! elements computed in a prologue, before the first byte: so an encode that
//! refuses a value refuses it with the sink untouched.

use super::*;
use crate::forge::codec_constraints::{
    fixed_flag_bits, flag_bits, DispatchBits, UseSite, ValueRule,
};
use crate::forge::codec_end::{EndRead, EndStep, Followed};
use crate::forge::codec_roles::{
    BindSite, CodecRoles, ElementId, GateGroup, GateVar, GroupArm, InputCheck, InputSource,
    InputValue,
};
use crate::forge::codec_totality::{self, child_alias, RefusalKind};
use crate::forge::encode_plan::ArmDispatch;
use crate::forge::encode_plan::{
    self, written_when, Absent, Against, ArmInput, Automaton, CheckSite, Clause, Derive, Element,
    EncodePlan, EntryId, Guard, HandedFrom, Law, ListWrite, Measured, Narrow, Number, NumberInto,
    Offset, ParentTag, PresenceFlag, Value, Write,
};
use crate::forge::shared_bodies::{self, SharedItem};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};

pub(super) mod cbor;
pub(super) mod content_line;

/// Why a codec has no source interface (yet): the shape it holds is one the
/// interface does not cover. Scaffolding for the order the shapes land in; the
/// interface covers every codec when the last of them has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Unsupported(pub(super) String);

fn no<T>(why: impl Into<String>) -> Result<T, Unsupported> {
    Err(Unsupported(why.into()))
}

/// What the interface of one codec is made from.
pub(super) struct Input<'a> {
    pub(super) m: &'a CodecModel,
    pub(super) imports: &'a [ImportContext],
    pub(super) l: &'a LangCtx,
    /// `to_pascal_case(m.name)`: the builder's name.
    pub(super) struct_name: &'a str,
    /// `<'a>` when the builder carries a lifetime, otherwise nothing.
    pub(super) struct_lifetime: &'a str,
    /// The lifetime of the codec's own view (`<'a>` or nothing), or `None` when
    /// it has none: views were not asked for, or the view is the builder.
    pub(super) view_lifetime: Option<&'a str>,
    /// Whether the codec has an owned form: it holds a borrowed field.
    pub(super) owned: bool,
    /// Whether the functions that write are always inlined into their callers
    /// (`generate --inline-encode`): the nine small functions of a frame become
    /// one, for the instructions and the call overhead they cost, at the price of
    /// text. Off, the output is as it was.
    pub(super) inline_encode: bool,
    /// Where the codec's entry points stand ([`ReadSite::Entry`] or
    /// [`ReadSite::Cold`]), which its printed write stands at too: a cold body
    /// writes each field through the runtime's field forms out of line, as it
    /// reads each (docs/adr/0173 decision 3).
    pub(super) site: ReadSite,
    /// Whether the build reads and writes the codec by its table: every form
    /// of its value is then written by the table, and no printed body of it
    /// is printed (docs/adr/0180, D5).
    pub(super) table_route: bool,
    /// Where [`Self::table_route`] holds, each refusal the table's write makes,
    /// by its kind and the element the totality analysis names it at
    /// (`rust_table::Layout::refusals`): the encode the interface records as
    /// written. Empty otherwise.
    pub(super) table_refusals: &'a [(RefusalKind, String)],
    /// Whether the codec's head is written by the one body of the heads of the
    /// codecs of the set written alike with it (docs/adr/0225, D5), a function
    /// of the set's module of shared bodies (docs/adr/0225, D6): `false` for a
    /// codec whose head is its own.
    pub(super) head_shared: bool,
    /// The sites of the set that write the codec (docs/adr/0219, amendment of
    /// 2026-12-13), which place the function its printed write is.
    pub(super) write_sites: u32,
    /// The crossing of the codec's variant (docs/adr/0072, amendment of
    /// 2026-12-15), whose alternative every form of the value holds an arm the
    /// build crosses in; `None` where no build crosses an arm of it.
    pub(super) crossing: Option<&'a crossing::Crossing>,
}

/// The attribute of the function that holds a codec's printed write, written
/// from `sites` sites of its set (docs/adr/0219, amendment of 2026-12-13):
/// inlined where the build asks every write inlined (`--inline-encode`); out
/// of line where two sites or more write the codec and its body is larger than
/// its call (`call_sized` false), so the body is one function, for each type of
/// sink and of form it is handed, that every site calls; and none otherwise,
/// which leaves a body one site writes, or one no larger than its call, to the
/// compiler, which copies a body of one caller with no copy left over.
pub(super) fn body_write_attribute(
    inline_encode: bool,
    sites: u32,
    call_sized: bool,
) -> &'static str {
    if inline_encode {
        "\x20   #[inline(always)]\n"
    } else if sites >= 2 && !call_sized {
        "\x20   #[inline(never)]\n"
    } else {
        ""
    }
}

/// Whether the writes `m`, whose imports are `imports`, makes before its
/// variant's body are printed as a function of their own (docs/adr/0126) that
/// names nothing of `m` but the fields it is handed, so that the codecs of its
/// set whose heads are one shape may write them by one body (docs/adr/0225,
/// D5): a codec that has a source interface, prints its head apart
/// ([`EncodePlan::envelope`]), has no flag a parent sets, whose type is its
/// own (`{Codec}Overrides`), and holds no list
/// held to a law or chain placed by identity, whose types are named after it.
/// Where its build reads it by its table, nothing of it is printed, which its
/// generation answers.
pub(crate) fn head_written_apart(m: &CodecModel, imports: &[ImportContext]) -> bool {
    let has_source = |alias: &str| {
        imports
            .iter()
            .any(|i| i.alias == alias && i.kind == "codec" && i.codec_has_source)
    };
    if check(m, &has_source).is_err() {
        return false;
    }
    let encode = EncodePlan::of(m, imports);
    encode.envelope().is_some()
        && encode.overridable.is_empty()
        && m.fields.iter().all(|field| {
            placed_admission(field).is_none() && list_laws(&encode.roles, &field.id).is_empty()
        })
}

/// What a function of a codec that writes into the sink `sink` returns, with
/// the bound it needs (docs/adr/0065 §4): the sink's error alone for a codec
/// whose encode is total, and `CodecError`, which the sink's error joins, for
/// one that can refuse.
pub(super) fn write_result(may_fail: bool, sink: &str) -> String {
    if may_fail {
        format!("Result<(), CodecError> where CodecError: From<{sink}::Error>")
    } else {
        format!("Result<(), {sink}::Error>")
    }
}

/// `count_source`: the bytes a codec's `write_source` writes for `src`, run into
/// a sink that only counts. A codec whose encode is total counts with nothing to
/// handle; one that can refuse returns the refusal.
///
/// It is a function of its own, and the count is never run inline in a function
/// that writes into the caller's sink `K`, because such a function of a codec
/// that can refuse carries the bound `CodecError: From<K::Error>`, and Rust then
/// selects that bound for the count's `CodecError: From<Infallible>` too, which
/// it cannot satisfy. `params` and `args` are the codec's flag inputs as
/// declared and as passed on.
pub(super) fn count_function(trait_name: &str, params: &str, args: &str, may_fail: bool) -> String {
    count_function_of(
        "count_source",
        "write_source",
        trait_name,
        params,
        args,
        may_fail,
    )
}

/// [`count_function`] by the names it has: `name`, the count of what the
/// writer `writer` of the same impl writes for `src`.
fn count_function_of(
    name: &str,
    writer: &str,
    trait_name: &str,
    params: &str,
    args: &str,
    may_fail: bool,
) -> String {
    let (ret, run, out) = counted(&format!("Self::{writer}(src, &mut _c{args})"), may_fail);
    format!(
        "\x20   /// The bytes [`Self::{writer}`] writes for `src`, counted with\n\
         \x20   /// nothing written.\n\
         \x20   #[doc(hidden)]\n\
         \x20   pub fn {name}<S: {trait_name} + ?Sized>(src: &S{params}) -> {ret} {{\n\
         \x20       let mut _c = ::sce_forge_runtime::codec::CountSink::new();\n\
         \x20       {run}\n\
         \x20       {out}\n\
         \x20   }}\n"
    )
}

/// What a count of the bytes `write` writes into the counting sink `_c` returns,
/// the statement that runs it and the answer, as [`count_function`] has them:
/// `write` is the call of a writer with `&mut _c` for its sink, and a codec that
/// can refuse passes the refusal on.
fn counted(write: &str, may_fail: bool) -> (&'static str, String, &'static str) {
    if may_fail {
        (
            "Result<usize, CodecError>",
            format!("{write}?;"),
            "Ok(_c.len())",
        )
    } else {
        ("usize", format!("let Ok(()) = {write};"), "_c.len()")
    }
}

/// The type the default arm of the codec `struct_name` holds its tag in, which
/// admits no tag the encode could not write ([`codec_totality::UnknownTag`]).
/// The codec's template defines it beside the variant, from the context
/// `render_codec` gives it under the same name.
/// The type of the default arm's value of the codec `struct_name` where it is
/// the pair of its tag and its body ([`held_default`]).
pub(super) fn default_arm_type(struct_name: &str) -> String {
    format!("{struct_name}DefaultArm")
}

/// The dispatch at the default arm of `plan`'s codec whose flag lies inside the
/// variant's tag (`DispatchBits::Held`, docs/adr/0100 §1.2): the default arm's
/// value is then the pair of its tag and its body, built by one checked
/// constructor ([`default_pair_item`]). `None` where the default arm holds its
/// tag beside a body it is not checked against.
pub(super) fn held_default<'p, 'm>(plan: &'p EncodePlan<'m>) -> Option<&'p ArmDispatch<'m>> {
    plan.arm_dispatches
        .iter()
        .find(|d| d.site == UseSite::Default && d.bits == DispatchBits::Held)
}

/// The item that defines the default arm's pair of the codec `struct_name`
/// ([`held_default`]): private fields, read by `tag` and `body`, built by
/// `new`, which refuses a body whose arm is not the one the bits of the tag
/// name. The forms of the codec build it from what a read or another form of
/// the value already holds, inside this module.
///
/// The tag of the arm the body holds is compared whole, not masked to the
/// flag's bits as a carrier takes it ([`rust_tag_bits`]): a catch-all that holds
/// a tag past those bits is not the arm they name, and a mask would say it is.
/// It is the byte its caller hands it, as every body's is that a flag inside the
/// tag dispatches, so no tag of the codec is narrower: the two are compared in
/// the codec's type.
pub(super) fn default_pair_item(
    plan: &EncodePlan<'_>,
    imports: &[ImportContext],
    struct_name: &str,
) -> Option<String> {
    let dispatch = held_default(plan)?;
    let import = imports.iter().find(|i| i.alias == dispatch.codec)?;
    let pair = default_arm_type(struct_name);
    let unknown = unknown_tag_type(struct_name);
    let body_source = format!("{}::{}Form", import.module, import.type_name);
    let body_wire = format!("{}::{}", import.module, wire_name(&import.type_name));
    let flag = dispatch.flag;
    let own_ty = rust_type(&codec_totality::tag_type(plan.model));
    let held_ty = rust_type(&body_tag(import));
    let mask = format!("0x{:X}", flag_bits(0, flag.width));
    let named = rust_bit_extract("tag.get()", flag.bit, flag.width, &mask, own_ty, own_ty);
    let said = rust_widened(&format!("{body_wire}::tag_of(&body)"), held_ty, own_ty);
    let derives = crate::rust_derive_policy::RustDeriveCategory::CodecVariantEnum.derives_attr();
    Some(format!(
        "/// The default arm of `{struct_name}`: a tag no arm names and the body it\n\
         /// holds, whose arm is chosen by the bits of `{carrier}.{flag_name}` inside the\n\
         /// tag (docs/adr/0100 §1.2). A pair is built by [`Self::new`], which\n\
         /// refuses a body whose arm is not the one those bits name, so no value\n\
         /// holds a tag and a body that disagree.\n\
         #[allow(dead_code)]\n\
         {derives}\n\
         #[derive(Copy)]\n\
         pub struct {pair}<B> {{\n\
         \x20   tag: {unknown},\n\
         \x20   body: B,\n\
         }}\n\n\
         #[allow(dead_code)]\n\
         impl<B> {pair}<B> {{\n\
         \x20   /// The tag the arm holds.\n\
         \x20   pub const fn tag(&self) -> {unknown} {{\n\
         \x20       self.tag\n\
         \x20   }}\n\n\
         \x20   /// The body the arm holds.\n\
         \x20   pub const fn body(&self) -> &B {{\n\
         \x20       &self.body\n\
         \x20   }}\n\n\
         \x20   /// The body, the pair given up.\n\
         \x20   pub fn into_body(self) -> B {{\n\
         \x20       self.body\n\
         \x20   }}\n\
         }}\n\n\
         #[allow(dead_code)]\n\
         impl<B: {body_source}> {pair}<B> {{\n\
         \x20   /// `tag` and `body` as the default arm's value, or `None` where the arm\n\
         \x20   /// `body` holds is not the one the bits of `tag` name.\n\
         \x20   pub fn new(tag: {unknown}, body: B) -> Option<Self> {{\n\
         \x20       if {said} == {named} {{\n\
         \x20           Some(Self {{ tag, body }})\n\
         \x20       }} else {{\n\
         \x20           None\n\
         \x20       }}\n\
         \x20   }}\n\
         }}\n",
        carrier = dispatch.carrier.id,
        flag_name = flag.name,
    ))
}

/// The least value of a codec's parts, `{Codec}Parts::VACANT`, as the build
/// decides it (docs/adr/0180, amendment of 2026-12-13): every number zero,
/// every element a gate decides absent, every list, byte string and text
/// empty, each body its own least value, and an arm whose body has one. A
/// constant, made with no check left to run: the build decided each fact a
/// constructor would check, so a writer that stages its parts in places no
/// read reads fills them with no call. `None` where the codec's encode can
/// refuse a value, or where a member of its parts has no value the build can
/// state as a constant: an enumerated number, a group of fields, a list or a
/// byte string of a fewest above none, a list its entries say an input of
/// by a law, a chain placed by identity, or a body or an arm whose own parts
/// have none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Vacant {
    /// Each member of the parts, by the place of its field in the model, and
    /// what it holds.
    members: Vec<(usize, VacantMember)>,
    /// The arm of the variant the value holds, where the codec has one.
    arm: Option<VacantArm>,
}

/// What a member of [`Vacant`] holds.
#[derive(Debug, Clone, PartialEq, Eq)]
enum VacantMember {
    /// A number or a flag: the literal of its zero.
    Zero(&'static str),
    /// No value: an element a gate decides, or a number the value states only
    /// while its content is absent.
    Absent,
    /// A list, a byte string or a text of nothing.
    Empty,
    /// The embedded body's own least value.
    Body,
}

/// The arm of the variant [`Vacant`] holds.
#[derive(Debug, Clone, PartialEq, Eq)]
struct VacantArm {
    /// Its place among the arms of the codec's encode plan.
    index: usize,
    /// Its tag: a known arm's own, or the one the default arm holds.
    tag: u64,
}

impl Vacant {
    /// The tag of the arm the value holds, where the codec has a variant: what
    /// a parent whose default arm holds this codec's parts matches the bits
    /// of its own tag against.
    pub(super) fn arm_tag(&self) -> Option<u64> {
        self.arm.as_ref().map(|arm| arm.tag)
    }
}

/// [`Vacant`] of `m`, whose imports are `imports`.
pub(super) fn vacant(m: &CodecModel, imports: &[ImportContext]) -> Option<Vacant> {
    if m.encoding != CodecEncoding::Positional {
        return None;
    }
    vacant_of(m, imports, &EncodePlan::of(m, imports))
}

/// The least value of the parts of the codec imported as `alias`, as its own
/// generation decides it.
fn import_vacant(imports: &[ImportContext], alias: &str) -> Option<VacantParts> {
    imports
        .iter()
        .find(|i| i.alias == alias && i.kind == "codec")
        .and_then(|i| i.codec_parts_vacant)
}

/// [`vacant`] by the codec's encode plan `encode`.
fn vacant_of(m: &CodecModel, imports: &[ImportContext], encode: &EncodePlan<'_>) -> Option<Vacant> {
    if !encode.totality.is_total() || !encode.roles.groups.is_empty() {
        return None;
    }
    let mut members = Vec::new();
    for (place, field) in m.fields.iter().enumerate() {
        if !encode.presents_alone(field) {
            continue;
        }
        if placed_admission(field).is_some() {
            return None;
        }
        let member = if field.present_if.is_some()
            || codec_totality::stated(m, &encode.roles, field)
        {
            VacantMember::Absent
        } else {
            match encode.value(field) {
                Value::Scalar(SceType::Bool) => VacantMember::Zero("false"),
                Value::Scalar(SceType::Float32 | SceType::Float64) => VacantMember::Zero("0.0"),
                Value::Scalar(
                    SceType::Uint8
                    | SceType::Uint16
                    | SceType::Uint32
                    | SceType::Uint64
                    | SceType::Int8
                    | SceType::Int16
                    | SceType::Int32
                    | SceType::Int64,
                ) => VacantMember::Zero("0"),
                Value::Bytes(bound) | Value::Text(bound) if bound.least == 0 => VacantMember::Empty,
                Value::List { bound, law, .. } if bound.least == 0 && law.is_none() => {
                    VacantMember::Empty
                }
                Value::Body { codec } => {
                    import_vacant(imports, codec)?;
                    VacantMember::Body
                }
                _ => return None,
            }
        };
        members.push((place, member));
    }
    let arm = match m.variant {
        Some(_) => Some(vacant_arm(m, imports, encode)?),
        None => None,
    };
    Some(Vacant { members, arm })
}

/// The arm [`Vacant`] of `m` holds: the arm a value made by default holds,
/// where its body has a least value; else the first known arm whose body has
/// one; else the default arm, holding the least tag it admits, and where the
/// bits of its tag choose its body's arm (docs/adr/0100 §1.2), the least of
/// those whose bits name the arm the body's least value holds. An arm a build
/// feature compiles in is never it, so the value is one in every build.
fn vacant_arm(
    m: &CodecModel,
    imports: &[ImportContext],
    encode: &EncodePlan<'_>,
) -> Option<VacantArm> {
    let known: Vec<(usize, u64, bool)> = encode
        .arms
        .iter()
        .enumerate()
        .filter(|(_, arm)| arm.feature.is_none())
        .filter(|(_, arm)| import_vacant(imports, arm.held()).is_some())
        .filter_map(|(index, arm)| arm.tag.map(|tag| (index, tag, arm.by_default)))
        .collect();
    if let Some(&(index, tag, _)) = known
        .iter()
        .find(|(_, _, by_default)| *by_default)
        .or_else(|| known.first())
    {
        return Some(VacantArm { index, tag });
    }
    // A catch-all a build may leave out is not one either (docs/adr/0072).
    let index = encode
        .arms
        .iter()
        .position(|arm| arm.tag.is_none() && arm.feature.is_none())?;
    let body = import_vacant(imports, encode.arms[index].held())?;
    let unknown = codec_totality::unknown_tag(m)?;
    let except = crate::forge::codec_constraints::TagPartition::of(m)
        .filter(crate::forge::codec_constraints::TagPartition::is_masked)
        .map_or(0, |partition| partition.excepted_bits());
    let named = match held_default(encode) {
        Some(dispatch) => {
            let flag = dispatch.flag;
            let mask = flag_bits(0, flag.width);
            Some((flag.bit, mask, body.arm_tag?))
        }
        None => None,
    };
    let tag = (0..=unknown.max().min(VACANT_TAGS_SEARCHED)).find(|&tag| {
        unknown.admits(tag)
            && tag & except == 0
            && named.is_none_or(|(bit, mask, arm)| (tag >> bit) & mask == arm)
    })?;
    Some(VacantArm { index, tag })
}

/// The tags [`vacant_arm`] tries for a default arm, from none up: a tag of a
/// default arm whose least admitted tag lies past them holds no least value.
const VACANT_TAGS_SEARCHED: u64 = 0xFFFF;

pub(super) fn unknown_tag_type(struct_name: &str) -> String {
    format!("{struct_name}UnknownTag")
}

/// The parameter a codec's `write_envelope` holds the field read by `accessor`
/// in (docs/adr/0126): beside the codec's own locals, each of which starts with
/// an underscore and a letter of its kind.
fn envelope_param(accessor: &str) -> String {
    format!("_s_{accessor}")
}

/// The parameter the one body of the heads of a set written alike holds the
/// field at `place` among the codec's in (docs/adr/0225, D5): named by the
/// place, so the text is one whatever each codec names its fields.
fn positional_param(place: usize) -> String {
    format!("_s{place}")
}

/// The attribute of a function that writes, for [`Input::inline_encode`].
pub(super) fn write_attribute(inline_encode: bool) -> &'static str {
    if inline_encode {
        "\x20   #[inline(always)]\n"
    } else {
        ""
    }
}

/// Where a codec's Rust types are, as a conformance harness names them: the
/// path of its module and the name its types are named after.
#[derive(Clone, Debug)]
pub(crate) struct CodecPath {
    /// The module, as the harness reaches it (`fixtures::codec_x`).
    pub module: String,
    /// The name of its types (`CodecX`, of `CodecXParts` and `CodecXSource`).
    pub type_name: String,
    /// Whether the codec has a variant, whose source trait then presents the
    /// arm alone and the trait of its envelope its fields (docs/adr/0171).
    pub variant: bool,
}

impl CodecPath {
    fn parts(&self) -> String {
        format!("{}::{}Parts", self.module, self.type_name)
    }

    /// The form trait, which presents the arm of a variant (`body`).
    fn form(&self) -> String {
        format!("{}::{}Form", self.module, self.type_name)
    }

    /// The trait the accessors of the codec's fields are declared by
    /// ([`fields_trait_name`]).
    fn fields_source(&self) -> String {
        format!(
            "{}::{}",
            self.module,
            fields_trait_name(&self.type_name, self.variant)
        )
    }
}

/// The name of the trait that declares the accessors of the fields of the
/// forms of the codec whose types are named `type_name`, which a call of one by
/// the trait's path names: `{Codec}EnvelopeForm` for a codec with a variant,
/// whose `{Codec}Form` then declares the arm alone (docs/adr/0171), and
/// `{Codec}Form` otherwise (docs/adr/0180, D5). The one rule of every such
/// call the printer writes, of the codec itself, of a codec it holds and of a
/// harness's.
fn fields_trait_name(type_name: &str, variant: bool) -> String {
    format!("{type_name}{}Form", if variant { "Envelope" } else { "" })
}

/// What a held codec is read with: its plan, its path and the codecs it holds in
/// turn, answered with the text of its case or why there is none.
pub(crate) type ReadHeld<'r> =
    dyn FnMut(&EncodePlan<'_>, &CodecPath, &mut dyn HeldCodecs) -> Result<String, String> + 'r;

/// What a byte case needs of the codecs a codec holds: each read as its holder
/// was, with the names the harness gives it; and of the enums its fields are
/// values of.
pub(crate) trait HeldCodecs {
    /// Answers `read` of the plan of the codec imported as `alias`, its path,
    /// and the codecs it holds in turn.
    fn read(&mut self, alias: &str, read: &mut ReadHeld<'_>) -> Result<String, String>;

    /// The enum the codec imports as `alias`, which a field of it is a value
    /// of, with the path the Rust harness reaches its type by.
    fn held_enum(&self, alias: &str) -> Result<HeldEnum, String>;
}

/// An enum a codec imports, as a byte case names a value of it (docs/adr/0081
/// §5): by the variant it holds.
pub(crate) struct HeldEnum {
    /// The name its document gives it, unconverted: what each language names
    /// its type and its variants after.
    pub name: String,
    /// The path the Rust harness reaches its type by.
    pub rust_type: String,
    /// The variants it declares, in order, each as its document spells it.
    pub variants: Vec<String>,
}

/// The variant of the enum imported as `alias` that a source states a value of
/// it by (docs/adr/0081 §5): the name its document declares, so a case states
/// a value of the enum and not a number a language's type may not hold. Every
/// printer's case reads an enum here.
pub(super) fn enum_variant<'s>(
    held: &dyn HeldCodecs,
    alias: &str,
    json: &'s serde_json::Value,
) -> Result<(HeldEnum, &'s str), String> {
    let held_enum = held.held_enum(alias)?;
    let variant = json.as_str().ok_or_else(|| {
        format!(
            "a value of the enum `{}` is the name of a variant it declares",
            held_enum.name
        )
    })?;
    if !held_enum.variants.iter().any(|v| v == variant) {
        return Err(format!(
            "`{variant}` is no variant of the enum `{}`",
            held_enum.name
        ));
    }
    Ok((held_enum, variant))
}

/// A byte case of a Rust harness (docs/adr/0081 §5): the value a case states as
/// the codec's interface presents it, spelled as a literal of the codec's
/// ready-made source, `{Codec}Parts`, after the bindings of the bodies and
/// entries it holds; and, for each element, an expression that holds when a
/// decode of the bytes presents what the literal does.
pub(crate) struct SourceCase {
    /// `let` statements the literal reads, in order.
    pub bindings: Vec<String>,
    /// The `{Codec}Parts` value.
    pub literal: String,
    /// Each element by its id, with a `bool` expression over `decoded` and
    /// `parts` that holds when the two present the same; each flag input the
    /// value says, with one that holds when it says the input the case is
    /// handed; and the tag a caller hands, with one that holds when both
    /// answer it.
    pub checks: Vec<(String, String)>,
    /// The arguments of `decode` after the cursor: the flag inputs the decode
    /// is handed, in the order the codec declares them, then the tag where its
    /// variant takes its tag from its caller ([`case_tag`]).
    pub inputs: Vec<String>,
    /// The flag inputs the encode is handed, those the value does not say
    /// (docs/adr/0065 §6 R4a), in the order the codec declares them, as
    /// arguments of its parts' `encode`.
    pub encode_inputs: Vec<String>,
}

/// The byte case of `source`, a value of the codec `plan` at `path`, its parent
/// handing it `inputs` (`{"name": 0 | 1}`, or `null` for a codec that takes
/// none) and its caller `tag` (a number for a variant with no tag of its own,
/// `null` for any other codec). A shape the literal does not spell yet is
/// refused by name, and so is a source that states an element the value does
/// not present or leaves out one it does, inputs that are not the codec's, and
/// a tag that is not the one of the arm the source holds.
pub(crate) fn source_case(
    plan: &EncodePlan<'_>,
    path: &CodecPath,
    source: &serde_json::Value,
    inputs: &serde_json::Value,
    tag: &serde_json::Value,
    held: &mut dyn HeldCodecs,
) -> Result<SourceCase, String> {
    let mut bindings = Vec::new();
    let literal = parts_literal(plan, path, source, held, &mut bindings)?;
    let HandedInputs {
        args: mut inputs,
        given: encode_inputs,
        said,
    } = handed_inputs(plan, path, inputs)?;
    let tag = case_tag(plan, source, tag)?;
    let mut fresh = 0;
    let mut checks: Vec<(String, String)> = plan
        .elements
        .iter()
        .map(|element| {
            let holds = element_equal(element, path, "&decoded", "&parts", held, &mut fresh)?;
            Ok((element.field.id.clone(), holds))
        })
        .collect::<Result<_, String>>()?;
    for group in plan.groups() {
        checks.push((
            gates_label(group),
            group_equal(plan, group, path, "&decoded", "&parts", held, &mut fresh)?,
        ));
    }
    if plan.model.variant.is_some() {
        checks.push((
            VARIANT_MEMBER.to_string(),
            variant_equal(plan, path, "&decoded", "&parts", held, &mut fresh)?,
        ));
    }
    checks.extend(said);
    if let Some(tag) = tag {
        // The decode takes the tag after the flag inputs, and the value made
        // and the value decoded under it both answer it: it is what a caller
        // writes for the arm the value holds.
        inputs.push(tag.to_string());
        let tag_of = format!("{}::{}::tag_of", path.module, wire_name(&path.type_name));
        checks.push((
            CALLER_TAG_LABEL.to_string(),
            format!("{tag_of}(&parts) == {tag} && {tag_of}(&decoded) == {tag}"),
        ));
    }
    Ok(SourceCase {
        bindings,
        literal,
        checks,
        inputs,
        encode_inputs,
    })
}

/// The label of the check that a value answers the tag its caller hands.
pub(super) const CALLER_TAG_LABEL: &str = "caller tag";

/// The tag a case hands the decode of the codec `plan` (`SCE_FORGE.md`, the
/// tag of a caller-tag variant's value): for a variant with no tag of its own,
/// the number the case states as `tag`, which is the tag of the arm its
/// `source` holds, a known arm's the document's and the default arm's the one
/// it keeps, so the decode reads back the arm the value holds; `None` for any
/// other codec, whose case states none. Every printer's case reads the tag
/// here.
pub(super) fn case_tag(
    plan: &EncodePlan<'_>,
    source: &serde_json::Value,
    tag: &serde_json::Value,
) -> Result<Option<u64>, String> {
    let caller_tag = plan
        .model
        .variant
        .as_ref()
        .is_some_and(|v| v.tag_field.is_none());
    if !caller_tag {
        return if tag.is_null() {
            Ok(None)
        } else {
            Err(
                "the case states a `tag`, and the codec's variant takes none from its caller"
                    .to_string(),
            )
        };
    }
    let stated = tag.as_u64().ok_or_else(|| {
        "a case of a variant whose caller hands its tag states `tag`, the tag of the arm its \
         source holds"
            .to_string()
    })?;
    let arm = source
        .get(VARIANT_MEMBER)
        .ok_or_else(|| format!("the source states no `{VARIANT_MEMBER}`, the variant's arm"))?;
    let (chosen, _) = variant_choice(plan, arm)?;
    let held = chosen
        .default_tag
        .or(plan.arms[chosen.index].tag)
        .ok_or_else(|| format!("the arm `{}` names no tag", chosen.codec))?;
    if stated != held {
        return Err(format!(
            "the case hands the tag {stated}, and its source holds the arm `{}` of the tag {held}",
            chosen.codec
        ));
    }
    Ok(Some(stated))
}

/// The flag inputs a byte case hands its codec.
struct HandedInputs {
    /// `decode`'s arguments, in the order the codec declares the inputs.
    args: Vec<String>,
    /// The arguments of the parts' `encode`: each input the value does not
    /// say, in the order the codec declares them.
    given: Vec<String>,
    /// For each input the value says, its label and an expression that holds
    /// when `parts` says the one the case hands.
    said: Vec<(String, String)>,
}

/// The flag inputs a case hands the codec `plan` (`{"name": 0 | 1}`, or `null`
/// for a codec that takes none), each with the value the case hands it and
/// whether its encode is handed it too, in the order the codec declares them:
/// the decode is handed each, and the encode each one the value does not say
/// (docs/adr/0065 §6 R4a), which it takes as an argument as the decode does.
/// Every printer's case reads its inputs here.
pub(super) fn case_inputs<'p>(
    plan: &EncodePlan<'p>,
    inputs: &serde_json::Value,
) -> Result<Vec<(&'p FlagInput, u64, bool)>, String> {
    let model: &'p CodecModel = plan.model;
    let declared = &model.flag_inputs;
    let object = match inputs {
        serde_json::Value::Null if declared.is_empty() => return Ok(Vec::new()),
        serde_json::Value::Object(object) => object,
        _ => return Err("a case of a codec that takes flag inputs states `inputs`".to_string()),
    };
    if let Some(extra) = object
        .keys()
        .find(|key| !declared.iter().any(|i| &i.name == *key))
    {
        return Err(format!("`{extra}` is no flag input of the codec"));
    }
    declared
        .iter()
        .map(|input| {
            let given = plan.given.iter().any(|g| g.name == input.name);
            object
                .get(&input.name)
                .and_then(serde_json::Value::as_u64)
                .filter(|v| *v <= 1)
                .map(|value| (input, value, given))
                .ok_or_else(|| format!("the case hands `{}` as 0 or 1", input.name))
        })
        .collect()
}

/// The flag inputs a case hands the codec at `path` ([`HandedInputs`]), as
/// [`case_inputs`] reads them.
fn handed_inputs(
    plan: &EncodePlan<'_>,
    path: &CodecPath,
    inputs: &serde_json::Value,
) -> Result<HandedInputs, String> {
    let mut args = Vec::new();
    let mut given = Vec::new();
    let mut said = Vec::new();
    for (input, value, to_encode) in case_inputs(plan, inputs)? {
        args.push(value.to_string());
        // An input the value does not say is the encode's argument, and the
        // value has nothing to be held to.
        if to_encode {
            given.push(value.to_string());
            continue;
        }
        let says = format!(
            "{}::{}Wire::input_{}(&parts)",
            path.module,
            path.type_name,
            filters::to_snake_case(input.name.clone())
        );
        // The bool itself, or its negation: a comparison with a literal `true`
        // or `false` is what clippy's `bool_comparison` refuses in the harness.
        let not = if value == 1 { "" } else { "!" };
        let holds = if plan.roles.says_input_partly(&input.name) {
            format!("{says}.is_none_or(|said| {not}said)")
        } else {
            format!("{not}{says}")
        };
        said.push((format!("flag input {}", input.name), holds));
    }
    Ok(HandedInputs { args, given, said })
}

/// Refuse what a literal does not spell yet: the shapes every printer's case
/// refuses alike, since no case of the catalog states one (docs/adr/0081 §5).
pub(super) fn spelled(plan: &EncodePlan<'_>) -> Result<(), String> {
    // A peeked byte's tag is the arm's own first byte, which the arm's value
    // states, and a tag the caller hands is the arm's, which the case hands the
    // decode ([`case_tag`]): either literal is the one of a variant whose tag is
    // derived. An arm under a build feature is not spelled; the plan has arms
    // only where the codec has a variant.
    if let Some(arm) = plan.arms.iter().find(|arm| arm.feature.is_some()) {
        return Err(format!(
            "the arm `{}` is compiled under a feature, which a literal does not spell yet",
            arm.codec
        ));
    }
    // docs/adr/0180, amendment of 2026-12-18: the parts of a chain that writes
    // its kept identities from fields of their own hold those fields beside
    // the chain, which no case states.
    if let Some(chain) = plan.model.fields.iter().find(|f| tail_of(f).is_some()) {
        return Err(format!(
            "the chain `{}` writes its kept identities from fields of their own, which a \
             literal does not spell yet",
            chain.id
        ));
    }
    Ok(())
}

/// The members `source` states of a value of the codec `plan` (docs/adr/0081
/// §5): a JSON object, each member an element the value presents, a group of
/// them by its gates, or the variant's arm. A shape the literal does not spell
/// yet is refused first ([`spelled`]). Every printer's case reads a value here.
pub(super) fn source_members<'s>(
    plan: &EncodePlan<'_>,
    source: &'s serde_json::Value,
) -> Result<&'s serde_json::Map<String, serde_json::Value>, String> {
    spelled(plan)?;
    let object = source
        .as_object()
        .ok_or_else(|| "a source is a JSON object".to_string())?;
    if let Some(extra) = object.keys().find(|key| {
        !plan.elements.iter().any(|e| &e.field.id == *key)
            && !plan.groups().iter().any(|g| &gates_label(g) == *key)
            && !(plan.model.variant.is_some() && *key == VARIANT_MEMBER)
    }) {
        return Err(format!(
            "the source states `{extra}`, which the value does not present"
        ));
    }
    Ok(object)
}

/// The `{Codec}Parts` literal of `source`, binding each body and list it holds
/// first, in `bindings`: a temporary in a call's argument lives only to the end
/// of its statement, so a list of entries is a named array.
fn parts_literal(
    plan: &EncodePlan<'_>,
    path: &CodecPath,
    source: &serde_json::Value,
    held: &mut dyn HeldCodecs,
    bindings: &mut Vec<String>,
) -> Result<String, String> {
    let object = source_members(plan, source)?;
    let mut members = Vec::new();
    for group in plan.groups() {
        let label = gates_label(group);
        let value = object
            .get(&label)
            .ok_or_else(|| format!("the source states no `{label}`"))?;
        let spelled = group_literal(plan, path, group, value, held, bindings)
            .map_err(|e| format!("`{label}`: {e}"))?;
        members.push(format!("{}: {spelled}", group_accessor(group)));
    }
    if plan.model.variant.is_some() {
        let value = object
            .get(VARIANT_MEMBER)
            .ok_or_else(|| format!("the source states no `{VARIANT_MEMBER}`, the variant's arm"))?;
        let spelled = variant_literal(plan, path, value, held, bindings)
            .map_err(|e| format!("`{VARIANT_MEMBER}`: {e}"))?;
        members.push(format!("{VARIANT_MEMBER}: {spelled}"));
    }
    for element in &plan.elements {
        let id = &element.field.id;
        let value = object
            .get(id)
            .ok_or_else(|| format!("the source states no `{id}`"))?;
        // A member the value may hold none of is the runtime's `Maybe`, as
        // the parts hold it (docs/adr/0180, D2); a chain placed by identity
        // is its places, which hold none where the chain is not there
        // (docs/adr/0199, D7).
        let spelled = if let (Some(admission), Value::List { codec, .. }) =
            (placed_admission(element.field), &element.value)
        {
            placed_literal(path, element.field, admission, codec, value, held, bindings)
                .map_err(|e| format!("`{id}`: {e}"))?
        } else if value.is_null() {
            if !element.presence.optional() {
                return Err(format!(
                    "`{id}` is always there, and the source states none"
                ));
            }
            format!("{RUNTIME_CODEC}::Maybe::none()")
        } else {
            let one = literal_value(&element.value, value, held, bindings)
                .map_err(|e| format!("`{id}`: {e}"))?;
            if element.presence.optional() {
                format!("{RUNTIME_CODEC}::Maybe::some({one})")
            } else {
                one
            }
        };
        members.push(format!("{}: {spelled}", filters::to_snake_case(id.clone())));
    }
    Ok(format!("{} {{ {} }}", path.parts(), members.join(", ")))
}

/// The places of a chain placed by identity (docs/adr/0199, D7) as a source
/// states them (ADR 0081 §5): `null`, no entry, or an object holding a member
/// for each identity the chain knows, by its `keep`, its entry or `null`, and
/// `forwarded`, the entries forwarded unread; spelled as the
/// `{Codec}{Chain}Placed` the parts hold, each entry its codec's parts.
fn placed_literal(
    path: &CodecPath,
    field: &CodecField,
    admission: &TlvAdmission,
    codec: &str,
    json: &serde_json::Value,
    held: &mut dyn HeldCodecs,
    bindings: &mut Vec<String>,
) -> Result<String, String> {
    let ty = format!(
        "{}::{}",
        path.module,
        placed_type(&path.type_name, &field.id)
    );
    if json.is_null() {
        return Ok(format!("{ty}::default()"));
    }
    let object = json.as_object().ok_or_else(|| {
        "a chain placed by identity is a JSON object of its places and `forwarded`, or `null`"
            .to_string()
    })?;
    let forwarded_member = crate::forge::parser::PLACED_FORWARDED;
    let mut members = Vec::new();
    let mut named = vec![forwarded_member.to_string()];
    for known in &admission.known {
        let Some(member) = placed_member(known) else {
            continue;
        };
        let entry = object.get(&member).unwrap_or(&serde_json::Value::Null);
        let spelled = if entry.is_null() {
            format!("{RUNTIME_CODEC}::Maybe::none()")
        } else {
            let literal = held
                .read(codec, &mut |plan, path, held| {
                    parts_literal(plan, path, entry, held, bindings)
                })
                .map_err(|e| format!("`{member}`: {e}"))?;
            format!("{RUNTIME_CODEC}::Maybe::some({literal})")
        };
        members.push(format!("{member}: {spelled}"));
        named.push(member);
    }
    if let Some(extra) = object.keys().find(|key| !named.contains(key)) {
        return Err(format!("the chain has no place `{extra}`"));
    }
    let forwarded = match object.get(forwarded_member) {
        None | Some(serde_json::Value::Null) => format!("{RUNTIME_CODEC}::Bounded::empty()"),
        Some(entries) => {
            let array = entries_binding(codec, entries, held, bindings)?;
            format!(
                "{RUNTIME_CODEC}::Bounded::new({RUNTIME_CODEC}::FrameSlice::new(&{array}[..]))\
                 .expect(\"the case forwards no more entries than the chain's bound leaves\")"
            )
        }
    };
    members.push(format!("{forwarded_member}: {forwarded}"));
    Ok(format!("{ty} {{ {} }}", members.join(", ")))
}

/// The member a source states a variant's arm by, and the accessor of it
/// (docs/adr/0058 §1, `fn body(&self)`).
pub(super) const VARIANT_MEMBER: &str = crate::scxml_identifier::VARIANT_MEMBER;

/// The arm of a variant a source states (ADR 0081 §5).
pub(super) struct ChosenArm<'p> {
    /// Its place among the plan's arms.
    pub(super) index: usize,
    /// The import alias of its codec.
    pub(super) codec: &'p str,
    /// The import alias of the codec its body is a value of: `codec`, or the
    /// one inner arm's codec a known arm holds where its body's tag is the
    /// arm's own (docs/adr/0100 §1.2, [`encode_plan::Arm::held`]).
    pub(super) held: String,
    /// For the default arm, the tag it holds; `None` for a known arm.
    pub(super) default_tag: Option<u64>,
}

/// The arm of the variant of `plan` a source states as `{"arm": alias, "body":
/// ..}` for a known arm or `{"tag": n, "body": ..}` for the default arm (ADR
/// 0081 §5), and the body it holds. Every printer's case reads a variant here.
pub(super) fn variant_choice<'p, 's>(
    plan: &EncodePlan<'p>,
    json: &'s serde_json::Value,
) -> Result<(ChosenArm<'p>, &'s serde_json::Value), String> {
    let object = json
        .as_object()
        .ok_or_else(|| "a variant is a JSON object".to_string())?;
    let body = object
        .get("body")
        .ok_or_else(|| "a variant states `body`, the arm's value".to_string())?;
    let (index, default_tag) = match (object.get("arm"), object.get("tag"), object.len()) {
        (Some(alias), None, 2) => {
            let alias = alias
                .as_str()
                .ok_or_else(|| "`arm` is the alias of the arm's codec".to_string())?;
            let index = plan
                .arms
                .iter()
                .position(|a| a.codec == alias && a.tag.is_some())
                .ok_or_else(|| format!("no known arm holds `{alias}`"))?;
            (index, None)
        }
        (None, Some(tag), 2) => {
            let tag = tag
                .as_u64()
                .ok_or_else(|| "`tag` is the number the default arm holds".to_string())?;
            let index = plan
                .arms
                .iter()
                .position(|a| a.tag.is_none())
                .ok_or_else(|| "the variant has no default arm".to_string())?;
            (index, Some(tag))
        }
        _ => return Err("a variant states `arm` or `tag`, and `body`".to_string()),
    };
    let chosen = ChosenArm {
        index,
        codec: plan.arms[index].codec,
        held: plan.arms[index].held().to_string(),
        default_tag,
    };
    Ok((chosen, body))
}

/// The arm of the variant a source states, as [`variant_choice`] reads it: the
/// `{Codec}PartsBody` arm holding the body in place, bound first, and for the
/// default arm the tag it holds.
fn variant_literal(
    plan: &EncodePlan<'_>,
    path: &CodecPath,
    json: &serde_json::Value,
    held: &mut dyn HeldCodecs,
    bindings: &mut Vec<String>,
) -> Result<String, String> {
    let (arm, body) = variant_choice(plan, json)?;
    let enum_type = format!("{}::{}PartsBody", path.module, path.type_name);
    let literal = held.read(&arm.held, &mut |plan, path, held| {
        parts_literal(plan, path, body, held, bindings)
    })?;
    let name = bind(bindings, None, literal);
    Ok(match arm.default_tag {
        None => format!("{enum_type}::{}({name})", variant_arm_name(Some(arm.codec))),
        Some(tag) if held_default(plan).is_some() => format!(
            "{enum_type}::Default({module}::{pair}::new({module}::{unknown}::new({tag}).expect(\
             \"the case's tag is no arm's\"), {name}).expect(\"the case's body holds the arm \
             its tag names\"))",
            module = path.module,
            pair = default_arm_type(&path.type_name),
            unknown = unknown_tag_type(&path.type_name)
        ),
        Some(tag) => format!(
            "{enum_type}::Default {{ tag: {}::{}::new({tag}).expect(\"the case's tag is no \
             arm's\"), body: {name} }}",
            path.module,
            unknown_tag_type(&path.type_name)
        ),
    })
}

/// A `bool` expression that holds when `a` and `b`, references to two sources
/// of the codec `plan` at `path`, hold the same arm of its variant with the
/// same body, and for the default arm the same tag.
fn variant_equal(
    plan: &EncodePlan<'_>,
    path: &CodecPath,
    a: &str,
    b: &str,
    held: &mut dyn HeldCodecs,
    fresh: &mut usize,
) -> Result<String, String> {
    let source = format!("{}::{}VariantForm", path.module, path.type_name);
    let mut arms = Vec::new();
    for arm in &plan.arms {
        *fresh += 1;
        let (x, y) = (format!("a{fresh}"), format!("b{fresh}"));
        let same = {
            let (x, y) = (x.clone(), y.clone());
            held.read(arm.held(), &mut |plan, path, held| {
                body_equal(plan, path, &x, &y, held, fresh)
            })?
        };
        // A body of no element binds nothing it reads.
        let (x, y) = if same == "true" {
            ("_".to_string(), "_".to_string())
        } else {
            (x, y)
        };
        arms.push(match arm.tag {
            Some(_) => {
                let name = variant_arm_name(Some(arm.codec));
                format!("({source}::{name}({x}), {source}::{name}({y})) => {same}")
            }
            // A pair's fields are its own module's: it is read through its
            // accessors (docs/adr/0100 §1.2).
            None if held_default(plan).is_some() => {
                let same = if same == "true" {
                    same
                } else {
                    format!("{{ let ({x}, {y}) = (*pa{fresh}.body(), *pb{fresh}.body()); {same} }}")
                };
                format!(
                    "({source}::Default(pa{fresh}), {source}::Default(pb{fresh})) => \
                     pa{fresh}.tag() == pb{fresh}.tag() && {same}"
                )
            }
            None => format!(
                "({source}::Default {{ tag: ta{fresh}, body: {x} }}, \
                 {source}::Default {{ tag: tb{fresh}, body: {y} }}) => ta{fresh} == tb{fresh} && {same}"
            ),
        });
    }
    if arms.len() > 1 {
        arms.push("_ => false".to_string());
    }
    Ok(format!(
        "match ({src}::{VARIANT_MEMBER}({a}), {src}::{VARIANT_MEMBER}({b})) {{ {} }}",
        arms.join(", "),
        src = path.form()
    ))
}

/// The arm of a gate group a source states (ADR 0081 §5).
pub(super) struct ChosenGroupArm<'g, 's> {
    /// Its place among the group's arms.
    pub(super) index: usize,
    /// The arm.
    pub(super) arm: &'g GroupArm,
    /// The members the source states of it, by id, beside `arm`.
    pub(super) members: &'s serde_json::Map<String, serde_json::Value>,
}

/// The arm of the gate group `group` a source states as `{"arm": i, ..}`, its
/// members by id, or `None` where it states `null`, for a group the value may
/// hold no arm of (ADR 0081 §5). Every printer's case reads a group here.
pub(super) fn group_choice<'g, 's>(
    group: &'g GateGroup,
    json: &'s serde_json::Value,
) -> Result<Option<ChosenGroupArm<'g, 's>>, String> {
    if json.is_null() {
        return if group.absent.is_some() {
            Ok(None)
        } else {
            Err("the value holds an arm of it always".to_string())
        };
    }
    let object = json
        .as_object()
        .ok_or_else(|| "a group is a JSON object or `null`".to_string())?;
    let index = object
        .get("arm")
        .and_then(serde_json::Value::as_u64)
        .and_then(|i| usize::try_from(i).ok())
        .filter(|i| *i < group.arms.len())
        .ok_or_else(|| "a group states `arm`, the index of one of its arms".to_string())?;
    let arm = &group.arms[index];
    if let Some(extra) = object
        .keys()
        .find(|key| *key != "arm" && !arm.fields.contains(key))
    {
        return Err(format!("the arm holds no `{extra}`"));
    }
    Ok(Some(ChosenGroupArm {
        index,
        arm,
        members: object,
    }))
}

/// The value of the gate group `group` a source states, as [`group_choice`]
/// reads it: the group's type, its arm for a group of several, each member as
/// the arm holds it, and `Option` for a group a value may hold none of.
fn group_literal(
    plan: &EncodePlan<'_>,
    path: &CodecPath,
    group: &GateGroup,
    json: &serde_json::Value,
    held: &mut dyn HeldCodecs,
    bindings: &mut Vec<String>,
) -> Result<String, String> {
    let Some(ChosenGroupArm {
        arm,
        members: object,
        ..
    }) = group_choice(group, json)?
    else {
        return Ok("None".to_string());
    };
    let mut members = Vec::new();
    let mut spell = |id: &str, bindings: &mut Vec<String>| -> Result<String, String> {
        let field = plan
            .model
            .fields
            .iter()
            .find(|f| f.id == id)
            .ok_or_else(|| format!("the codec has no field `{id}`"))?;
        let value = object
            .get(id)
            .ok_or_else(|| format!("the arm states no `{id}`"))?;
        if holds_chain(group, field) {
            let chain = ChainInArm { group, arm, field };
            chain_literal(plan, &chain, value, held, bindings)
        } else {
            literal_value(&plan.value(field), value, held, bindings)
        }
        .map_err(|e| format!("`{id}`: {e}"))
    };
    for id in &arm.fields {
        // Two lists of one count are one element of the arm (docs/adr/0065 §6
        // R5): the first holds the second, each stated by its own id.
        if group.is_second_in(arm, id) {
            continue;
        }
        let snake = filters::to_snake_case(id.clone());
        match group.second_of(arm, id) {
            Some(second) => {
                let (first_list, second_list) = (spell(id, bindings)?, spell(second, bindings)?);
                members.push(format!(
                    "{}: {RUNTIME_CODEC}::Aligned::new({first_list}, {second_list}).expect(\"the \
                     case's lists are of one count\")",
                    aligned_name(&snake, &filters::to_snake_case(second.to_string()))
                ));
            }
            None => members.push(format!("{snake}: {}", spell(id, bindings)?)),
        }
    }
    let ty = format!("{}::{}", path.module, group_type(&path.type_name, group));
    let value = if group.is_sum() {
        format!(
            "{ty}::{} {{ {} }}",
            group_arm_name(group, arm),
            members.join(", ")
        )
    } else {
        format!("{ty} {{ {} }}", members.join(", "))
    };
    Ok(if group.absent.is_some() {
        format!("Some({value})")
    } else {
        value
    })
}

/// A name for the next binding of a byte case.
fn bind(bindings: &mut Vec<String>, ty: Option<String>, value: String) -> String {
    let name = format!("held_{}", bindings.len());
    bindings.push(match ty {
        Some(ty) => format!("let {name}: {ty} = {value};"),
        None => format!("let {name} = {value};"),
    });
    name
}

/// The binding of an array of the entries `json` states, each a `{Codec}Parts`
/// of the codec imported as `codec`: a list's, or a chain's an arm of a group
/// of its kinds holds.
fn entries_binding(
    codec: &str,
    json: &serde_json::Value,
    held: &mut dyn HeldCodecs,
    bindings: &mut Vec<String>,
) -> Result<String, String> {
    let rows = entry_rows(json)?;
    let mut entries = Vec::new();
    let mut parts = String::new();
    for (i, row) in rows.iter().enumerate() {
        entries.push(
            held.read(codec, &mut |plan, path, held| {
                parts = path.parts();
                parts_literal(plan, path, row, held, bindings)
            })
            .map_err(|e| format!("entry {i}: {e}"))?,
        );
    }
    if rows.is_empty() {
        held.read(codec, &mut |_, path, _| {
            parts = path.parts();
            Ok(String::new())
        })?;
    }
    Ok(bind(
        bindings,
        Some(format!("[{parts}; {}]", entries.len())),
        format!("[{}]", entries.join(", ")),
    ))
}

/// The entries a source states of a list or a chain (ADR 0081 §5): a JSON
/// array, each entry a value of the entry codec.
pub(super) fn entry_rows(json: &serde_json::Value) -> Result<&[serde_json::Value], String> {
    json.as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| "a list is a JSON array".to_string())
}

/// A chain as an arm of a group of its kinds holds it (docs/adr/0065 §6 R6).
pub(super) struct ChainInArm<'g> {
    pub(super) group: &'g GateGroup,
    pub(super) arm: &'g GroupArm,
    pub(super) field: &'g CodecField,
}

impl ChainInArm<'_> {
    /// Whether the arm holds the chain as a bare entry's place among the
    /// others (R6a).
    pub(super) fn placed(&self) -> bool {
        self.group.member_is_bare() && !self.group.kinds_in(self.arm).0.is_empty()
    }

    /// Whether the arm may hold no chain: it is gated, and the arm holds no
    /// kind.
    pub(super) fn optional(&self) -> bool {
        chain_optional_in(self.group, self.field, self.arm)
    }
}

/// The chain of a bare entry's arm a source states as `{"rest": [..], "place":
/// n}` (ADR 0081 §5): the other entries, and the bare entry's place among
/// them.
pub(super) fn placed_parts(json: &serde_json::Value) -> Result<(&serde_json::Value, u64), String> {
    let object = json
        .as_object()
        .filter(|o| o.len() == 2)
        .ok_or_else(|| "a bare entry's chain is `{\"rest\": [..], \"place\": n}`".to_string())?;
    let place = object
        .get("place")
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| "`place` is the index of the bare entry".to_string())?;
    let rest = object
        .get("rest")
        .ok_or_else(|| "`rest` holds the other entries".to_string())?;
    Ok((rest, place))
}

/// The chain as an arm of a group of its kinds holds it (ADR 0081 §5): where
/// the arm holds a bare entry, the others and the entry's place, `{"rest":
/// [..], "place": n}`, as a `Placed`; otherwise the entries whole as a
/// `Chain`, `null` where the arm may hold none. The runtime's constructor
/// checks the kinds the arm sets and clears.
fn chain_literal(
    plan: &EncodePlan<'_>,
    chain: &ChainInArm<'_>,
    json: &serde_json::Value,
    held: &mut dyn HeldCodecs,
    bindings: &mut Vec<String>,
) -> Result<String, String> {
    let Value::List { codec, .. } = plan.value(chain.field) else {
        return Err(format!("`{}` is no chain", chain.field.id));
    };
    if chain.placed() {
        let (rest, place) = placed_parts(json)?;
        let name = entries_binding(codec, rest, held, bindings)?;
        return Ok(format!(
            "{RUNTIME_CODEC}::Placed::new(&{name}[..], {place}).expect(\"the case's place is \
             the first of its kind\")"
        ));
    }
    let optional = chain.optional();
    if json.is_null() {
        return if optional {
            Ok("None".to_string())
        } else {
            Err("the arm holds the chain always".to_string())
        };
    }
    let name = entries_binding(codec, json, held, bindings)?;
    let chain = format!(
        "{RUNTIME_CODEC}::Chain::new(&{name}[..]).expect(\"the case's chain holds the arm's kinds\")"
    );
    Ok(if optional {
        format!("Some({chain})")
    } else {
        chain
    })
}

/// A `bool` expression that holds when `x` and `y`, the chain as two sources
/// present it in its arm, are the same: the place of a bare entry and the
/// others, or the entries whole, or both absent.
fn chain_same(
    plan: &EncodePlan<'_>,
    chain: &ChainInArm<'_>,
    x: &str,
    y: &str,
    held: &mut dyn HeldCodecs,
    fresh: &mut usize,
) -> Result<String, String> {
    let (rx, ry) = (format!("{x}_rest"), format!("{y}_rest"));
    let entries = value_same(&plan.value(chain.field), &rx, &ry, held, fresh)?;
    if chain.placed() {
        return Ok(format!(
            "{{ let (({rx}, {x}_at), ({ry}, {y}_at)) = ({x}.into_parts(), {y}.into_parts()); \
             {x}_at == {y}_at && {entries} }}"
        ));
    }
    let whole = format!("{{ let ({rx}, {ry}) = ({x}.into_inner(), {y}.into_inner()); {entries} }}");
    Ok(if chain.optional() {
        format!("match ({x}, {y}) {{ (Some({x}), Some({y})) => {whole}, (None, None) => true, _ => false }}")
    } else {
        whole
    })
}

/// One value of the abstract type `value`, as a Rust expression of the type the
/// parts hold it in (docs/adr/0180, D5): a body in place, a list a run of its
/// entries' parts, a byte string a run of its one slice, a text a run of its
/// one text.
fn literal_value(
    value: &Value<'_>,
    json: &serde_json::Value,
    held: &mut dyn HeldCodecs,
    bindings: &mut Vec<String>,
) -> Result<String, String> {
    let bounded = |inner: String| {
        format!("{RUNTIME_CODEC}::Bounded::new({inner}).expect(\"the case is within its bound\")")
    };
    match value {
        Value::Body { codec } => {
            let body = held.read(codec, &mut |plan, path, held| {
                parts_literal(plan, path, json, held, bindings)
            })?;
            Ok(bind(bindings, None, body))
        }
        Value::List { codec, law, .. } if !law.is_none() => {
            // The runtime's constructor runs the law over the entries.
            let (start, entries) = lawful_parts(json)?;
            let start = law_start_literal(law, start)?;
            let array = entries_binding(codec, entries, held, bindings)?;
            Ok(format!(
                "{RUNTIME_CODEC}::Lawful::new({start}, {}).expect(\"the case's entries follow \
                 their law\")",
                bounded(format!("{RUNTIME_CODEC}::FrameSlice::new(&{array}[..])"))
            ))
        }
        Value::List { codec, .. } => {
            let array = entries_binding(codec, json, held, bindings)?;
            Ok(bounded(format!(
                "{RUNTIME_CODEC}::FrameSlice::new(&{array}[..])"
            )))
        }
        Value::Scalar(SceType::Bool) => json
            .as_bool()
            .map(|b| b.to_string())
            .ok_or_else(|| "a boolean is `true` or `false`".to_string()),
        Value::Scalar(
            SceType::Uint8
            | SceType::Uint16
            | SceType::Uint32
            | SceType::Uint64
            | SceType::Int8
            | SceType::Int16
            | SceType::Int32
            | SceType::Int64,
        ) => integer_value(json).map(|n| n.to_string()),
        // A byte string is a run of slices (docs/adr/0171, decision 7), here
        // the one slice of the literal, bound first; a text is the run of the
        // texts it is gathered from (docs/adr/0180, amendment of 2026-12-17),
        // here the one text of the literal, bound first as well.
        Value::Bytes(_) => {
            let bytes: Vec<String> = byte_values(json)?.iter().map(u8::to_string).collect();
            let slice = bind(
                bindings,
                None,
                format!(
                    "{}(&[{}][..])",
                    super::rust_frame_lend(false),
                    bytes.join(", ")
                ),
            );
            Ok(bounded(format!("{RUNTIME_CODEC}::FrameRun::one(&{slice})")))
        }
        Value::Text(_) => {
            let text = json
                .as_str()
                .ok_or_else(|| "text is a JSON string".to_string())?;
            let piece = bind(
                bindings,
                None,
                format!("{}({text:?})", super::rust_frame_lend(true)),
            );
            Ok(bounded(format!(
                "{RUNTIME_CODEC}::FrameTextRun::one(&{piece})"
            )))
        }
        // The variant the value holds, by the path the harness reaches the
        // enum's type by.
        Value::Scalar(SceType::Enum(enum_ref)) => {
            let (held_enum, variant) = enum_variant(held, &enum_ref.alias, json)?;
            Ok(crate::forge::enum_naming::variant_ref(
                crate::generator::Language::Rust,
                &held_enum.rust_type,
                &held_enum.name,
                variant,
            ))
        }
        Value::Scalar(_) => Err("a float is not spelled as a literal yet".to_string()),
    }
}

/// An integer a source states (ADR 0081 §5): a JSON integer, of either sign.
pub(super) fn integer_value(json: &serde_json::Value) -> Result<i128, String> {
    json.as_u64()
        .map(i128::from)
        .or_else(|| json.as_i64().map(i128::from))
        .ok_or_else(|| "an integer is a JSON integer".to_string())
}

/// The bytes a source states (ADR 0081 §5): an array of numbers, each a byte.
pub(super) fn byte_values(json: &serde_json::Value) -> Result<Vec<u8>, String> {
    json.as_array()
        .ok_or_else(|| "bytes are an array of numbers".to_string())?
        .iter()
        .map(|b| {
            b.as_u64()
                .and_then(|b| u8::try_from(b).ok())
                .ok_or_else(|| "a byte is a number in 0..=255".to_string())
        })
        .collect()
}

/// A list held to a law (docs/adr/0065 §6 R8) as a source states it, `{"start":
/// {input: 0|1}, "entries": [..]}`: its start and its entries.
pub(super) fn lawful_parts(
    json: &serde_json::Value,
) -> Result<(&serde_json::Value, &serde_json::Value), String> {
    let object = json
        .as_object()
        .filter(|o| o.len() == 2)
        .ok_or_else(|| "a list held to a law is `{\"start\": .., \"entries\": ..}`".to_string())?;
    let start = object
        .get("start")
        .ok_or_else(|| "the list states no `start`".to_string())?;
    let entries = object
        .get("entries")
        .ok_or_else(|| "the list states no `entries`".to_string())?;
    Ok((start, entries))
}

/// The start of a list's law a source states, `{input: 0|1}` (docs/adr/0065 §6
/// R8): for each input in the law's order, the bit the value gives a Uniform
/// input, and `None` for an input the entry before decides, whose start is
/// fixed.
pub(super) fn law_start_bits(
    law: &Law,
    json: &serde_json::Value,
) -> Result<Vec<Option<bool>>, String> {
    let object = json.as_object().ok_or_else(|| {
        "a law's start is a JSON object, one bit for each input it gives".to_string()
    })?;
    let given: Vec<&str> = law
        .inputs
        .iter()
        .filter(|i| matches!(i.automaton, Automaton::Uniform))
        .map(|i| i.input.as_str())
        .collect();
    if let Some(extra) = object.keys().find(|k| !given.contains(&k.as_str())) {
        return Err(format!(
            "the start gives `{extra}`, which the law takes from no start"
        ));
    }
    law.inputs
        .iter()
        .map(|i| match i.automaton {
            Automaton::Uniform => object
                .get(&i.input)
                .and_then(serde_json::Value::as_u64)
                .filter(|v| *v <= 1)
                .map(|v| Some(v == 1))
                .ok_or_else(|| format!("the start gives `{}` as 0 or 1", i.input)),
            Automaton::AfterKey { .. } => Ok(None),
        })
        .collect()
}

/// The start of a list's law as a byte case's literal (docs/adr/0065 §6 R8),
/// from the bits [`law_start_bits`] reads: for each input in the law's order,
/// the bool the value gives a Uniform input and `()` for an input the entry
/// before decides; a tuple where the law runs more than one. ([`law_start`] is
/// the other direction: the value one input starts from, read off a lawful
/// list.)
fn law_start_literal(law: &Law, json: &serde_json::Value) -> Result<String, String> {
    let parts: Vec<String> = law_start_bits(law, json)?
        .into_iter()
        .map(|bit| bit.map_or_else(|| "()".to_string(), |b| b.to_string()))
        .collect();
    Ok(match parts.as_slice() {
        [one] => one.clone(),
        many => format!("({})", many.join(", ")),
    })
}

/// A `bool` expression that holds when `x` and `y`, two walks of the entries
/// of the codec imported as `codec`, hold the same entries in order.
fn entries_same(
    codec: &str,
    x: &str,
    y: &str,
    held: &mut dyn HeldCodecs,
    fresh: &mut usize,
) -> Result<String, String> {
    let (ea, eb) = (format!("{x}_entry"), format!("{y}_entry"));
    let entry = {
        let (ea, eb) = (format!("&{ea}"), format!("&{eb}"));
        held.read(codec, &mut |plan, path, held| {
            body_equal(plan, path, &ea, &eb, held, fresh)
        })?
    };
    // An entry of no element binds nothing it reads.
    let (ea, eb) = if entry == "true" {
        ("_".to_string(), "_".to_string())
    } else {
        (ea, eb)
    };
    Ok(format!(
        "{{ let (mut {x}, mut {y}) = ({x}, {y}); loop {{ match ({x}.next(), {y}.next()) {{ \
         (Some({ea}), Some({eb})) => {{ let same = {entry}; if !same {{ break false; }} }}, \
         (None, None) => break true, _ => break false }} }} }}"
    ))
}

/// A `bool` expression that holds when `x` and `y`, two values of the abstract
/// type `value` as a source presents them, are the same: a body's elements
/// each, a list's entries each in order and a lawful list's start, any other
/// value whole.
fn value_same(
    value: &Value<'_>,
    x: &str,
    y: &str,
    held: &mut dyn HeldCodecs,
    fresh: &mut usize,
) -> Result<String, String> {
    match value {
        Value::Body { codec } => held.read(codec, &mut |plan, path, held| {
            body_equal(plan, path, x, y, held, fresh)
        }),
        Value::List { codec, law, .. } if !law.is_none() => {
            let (lx, ly) = (format!("{x}_list"), format!("{y}_list"));
            let entries = entries_same(codec, &lx, &ly, held, fresh)?;
            // A law whose every input the entry before decides starts from
            // `()`: there is no start to compare.
            let started = law
                .inputs
                .iter()
                .any(|i| matches!(i.automaton, Automaton::Uniform));
            Ok(if started {
                format!(
                    "{{ let (({x}_start, {lx}), ({y}_start, {ly})) = ({x}.into_parts(), \
                     {y}.into_parts()); {x}_start == {y}_start && {entries} }}"
                )
            } else {
                format!(
                    "{{ let ((_, {lx}), (_, {ly})) = ({x}.into_parts(), {y}.into_parts()); \
                     {entries} }}"
                )
            })
        }
        Value::List { codec, .. } => entries_same(codec, x, y, held, fresh),
        // Two runs of slices hold the same bytes however each is cut
        // (docs/adr/0171, decision 7): the bytes are compared, not the slices.
        // A text is such a run too, of the pieces it is gathered from
        // (docs/adr/0180, amendment of 2026-12-17).
        Value::Bytes(_) | Value::Text(_) => Ok(format!("{x}.same_bytes(&{y})")),
        _ => Ok(format!("{x} == {y}")),
    }
}

/// `checks`, each a `bool` expression, as one that holds when every one does:
/// Rust and C++ join them alike.
pub(super) fn all_of(checks: &[String]) -> String {
    // Parenthesised only where they are joined: alone, a check is a block, a
    // `match`, a call or a comparison that needs none.
    match checks {
        [] => "true".to_string(),
        [one] => one.clone(),
        many => many
            .iter()
            .map(|c| format!("({c})"))
            .collect::<Vec<_>>()
            .join(" && "),
    }
}

/// A `bool` expression that holds when the values `a` and `b` of the codec at
/// `path`, references to two sources, present the same `element`: its value,
/// or for a body each element of it and for a list each entry in order.
fn element_equal(
    element: &Element<'_>,
    path: &CodecPath,
    a: &str,
    b: &str,
    held: &mut dyn HeldCodecs,
    fresh: &mut usize,
) -> Result<String, String> {
    let accessor = filters::to_snake_case(element.field.id.clone());
    let read = |v: &str| format!("{}::{accessor}({v})", path.fields_source());
    let (left, right) = (read(a), read(b));
    if !matches!(
        element.value,
        Value::Body { .. } | Value::List { .. } | Value::Bytes(_) | Value::Text(_)
    ) {
        return Ok(format!("{left} == {right}"));
    }
    *fresh += 1;
    let (x, y) = (format!("a{fresh}"), format!("b{fresh}"));
    let same = value_same(&element.value, &x, &y, held, fresh)?;
    // A body of no element binds nothing it reads.
    let (x, y) = if same == "true" {
        ("_".to_string(), "_".to_string())
    } else {
        (x, y)
    };
    Ok(if element.presence.optional() {
        format!(
            "match ({left}, {right}) {{ (Some({x}), Some({y})) => {same}, (None, None) => true, _ => false }}"
        )
    } else {
        format!("{{ let ({x}, {y}) = ({left}, {right}); {same} }}")
    })
}

/// A `bool` expression that holds when `a` and `b`, references to two sources
/// of the codec `plan` at `path`, hold the same arm of `group`, or none of it,
/// with the same members: each compared as an element is, so a body or a list
/// the arm holds compares by its elements or entries.
fn group_equal(
    plan: &EncodePlan<'_>,
    group: &GateGroup,
    path: &CodecPath,
    a: &str,
    b: &str,
    held: &mut dyn HeldCodecs,
    fresh: &mut usize,
) -> Result<String, String> {
    let ty = format!("{}::{}", path.module, group_type(&path.type_name, group));
    let held_in = |pattern: String| {
        if group.absent.is_some() {
            format!("Some({pattern})")
        } else {
            pattern
        }
    };
    let mut arms = Vec::new();
    for arm in &group.arms {
        let (mut xs, mut ys, mut same) = (Vec::new(), Vec::new(), Vec::new());
        let field_of = |id: &str| {
            plan.model
                .fields
                .iter()
                .find(|f| f.id == id)
                .ok_or_else(|| format!("the codec has no field `{id}`"))
        };
        for id in &arm.fields {
            // The second of two lists of one count is held by the first (R5).
            if group.is_second_in(arm, id) {
                continue;
            }
            let field = field_of(id)?;
            *fresh += 1;
            let (x, y) = (format!("a{fresh}"), format!("b{fresh}"));
            let mut member = filters::to_snake_case(id.clone());
            let one = if holds_chain(group, field) {
                let chain = ChainInArm { group, arm, field };
                chain_same(plan, &chain, &x, &y, held, fresh)?
            } else if let Some(second) = group.second_of(arm, id) {
                // Both lists, each compared as a list is.
                member = aligned_name(&member, &filters::to_snake_case(second.to_string()));
                let (xa, xb, ya, yb) = (
                    format!("{x}_a"),
                    format!("{x}_b"),
                    format!("{y}_a"),
                    format!("{y}_b"),
                );
                let first = value_same(&plan.value(field), &xa, &ya, held, fresh)?;
                let second = value_same(&plan.value(field_of(second)?), &xb, &yb, held, fresh)?;
                format!(
                    "{{ let (({xa}, {xb}), ({ya}, {yb})) = ({x}.into_parts(), {y}.into_parts()); {} }}",
                    all_of(&[first, second])
                )
            } else {
                value_same(&plan.value(field), &x, &y, held, fresh)?
            };
            // A body of no element binds nothing it reads.
            if one == "true" {
                xs.push(format!("{member}: _"));
                ys.push(format!("{member}: _"));
            } else {
                xs.push(format!("{member}: {x}"));
                ys.push(format!("{member}: {y}"));
                same.push(one);
            }
        }
        let arm_path = if group.is_sum() {
            format!("{ty}::{}", group_arm_name(group, arm))
        } else {
            ty.clone()
        };
        arms.push(format!(
            "({}, {}) => {}",
            held_in(format!("{arm_path} {{ {} }}", xs.join(", "))),
            held_in(format!("{arm_path} {{ {} }}", ys.join(", "))),
            all_of(&same)
        ));
    }
    if group.absent.is_some() {
        arms.push("(None, None) => true".to_string());
    }
    if arms.len() > 1 {
        arms.push("_ => false".to_string());
    }
    let accessor = group_accessor(group);
    Ok(format!(
        "match ({src}::{accessor}({a}), {src}::{accessor}({b})) {{ {} }}",
        arms.join(", "),
        src = path.fields_source()
    ))
}

/// A `bool` expression that holds when `a` and `b`, references to two values
/// of the codec `plan` at `path`, present the same elements.
fn body_equal(
    plan: &EncodePlan<'_>,
    path: &CodecPath,
    a: &str,
    b: &str,
    held: &mut dyn HeldCodecs,
    fresh: &mut usize,
) -> Result<String, String> {
    spelled(plan)?;
    let mut checks = plan
        .elements
        .iter()
        .map(|element| element_equal(element, path, a, b, held, fresh))
        .collect::<Result<Vec<_>, _>>()?;
    for group in plan.groups() {
        checks.push(group_equal(plan, group, path, a, b, held, fresh)?);
    }
    if plan.model.variant.is_some() {
        checks.push(variant_equal(plan, path, a, b, held, fresh)?);
    }
    Ok(all_of(&checks))
}

/// The source interface of a codec as a codec file holds it, with what the
/// rest of the file writes the codec's forms by (docs/adr/0180, D5).
pub(super) struct Rendered {
    /// The text: the form trait, the source trait, the parts and the wire.
    pub(super) text: String,
    /// `, over: &{Codec}Overrides` where a parent may set a flag of the codec,
    /// the parameter the owned form's write by its profile takes; empty
    /// otherwise.
    pub(super) write_over_param: String,
    /// `, over` where [`Self::write_over_param`] is a parameter; empty
    /// otherwise.
    pub(super) write_over_arg: String,
    /// The table's write of `value` into `w`, with the flags a parent sets
    /// over the parameter `over` where the codec has any
    /// ([`Plan::table_write`]), which the owned form's write by its profile
    /// is where the build reads the codec by its table.
    pub(super) table_write: String,
    /// The type of each field the parts hold, by its name, as the table of
    /// the parts states its place; a field the encode derives is not among
    /// them.
    pub(super) parts_places: BTreeMap<String, String>,
    /// The function of the set's module of shared bodies the codec's head is
    /// written by, where it is one (docs/adr/0225, D5 and D6), which the codec
    /// calls and hands up; it carries no `use` line of its own.
    pub(super) shared: Option<SharedItem>,
}

/// The source interface of a codec, as the text a codec file holds, or why the
/// codec has none yet.
pub(super) fn render(input: &Input<'_>) -> Result<Rendered, Unsupported> {
    let plan = Plan::of(input)?;
    let text = plan.text()?;
    plan.encode.totality.assert_all_written(&input.m.name);
    let (_, write_over_param, write_over_arg) = plan.write_names();
    Ok(Rendered {
        text,
        write_over_param,
        write_over_arg: write_over_arg.to_string(),
        table_write: plan.table_write("value"),
        parts_places: plan.parts_places(),
        shared: plan.shared_head.take(),
    })
}

/// The functions of the inherent impls of `ty` in `text`, by name: each `fn`
/// item of each block `impl {ty} {` as the printer writes one, its items four
/// columns in and its brace closed at the start of a line. A trait's impl for
/// `ty` is not among them: its functions are the trait's.
fn inherent_functions(text: &str, ty: &str) -> Vec<String> {
    let head = format!("impl {ty} {{");
    let mut inside = false;
    let mut functions = Vec::new();
    for line in text.lines() {
        if line == head {
            inside = true;
        } else if line == "}" {
            inside = false;
        } else if inside {
            let Some(rest) = line
                .strip_prefix("    pub fn ")
                .or_else(|| line.strip_prefix("    fn "))
            else {
                continue;
            };
            let end = rest
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .unwrap_or(rest.len());
            functions.push(rest[..end].to_string());
        }
    }
    functions
}

/// The type a codec named `name` is written through: `{name}Wire`, which holds
/// no value and takes no profile, so its functions compile whatever profiles
/// the codec's fields can be held by (docs/adr/0077 §7).
pub(crate) fn wire_name(name: &str) -> String {
    format!("{name}Wire")
}

/// The link from a codec's `write_source` to the counted-source witness
/// (docs/adr/0061): `{Codec}::measure`, and the impl of `SourceWrite` that lets
/// `Measured::write_into` run the codec's own skeleton into a window. It states
/// no wire rule; the one statement is `write_source`. `lt` is the codec's
/// lifetime parameter (`<'a>` or nothing). A codec that takes a flag from its
/// parent is written only through that parent and has no measure.
///
/// A codec whose encode is total states the sink's error as its own
/// (`type Error<E> = E`), so its measure, whose count cannot refuse, returns the
/// witness with no `Result` (docs/adr/0065 §4); one that can refuse states
/// `CodecError`.
pub(super) fn measure_impl(
    name: &str,
    lt: &str,
    trait_name: &str,
    inline_encode: bool,
    may_fail: bool,
) -> String {
    measure_impl_of(
        name,
        lt,
        trait_name,
        ("encode_form", "Self::write_source"),
        None,
        inline_encode,
        may_fail,
    )
}

/// [`measure_impl`] of a codec whose encode is `entry` and whose write
/// without its guard is the function `write`, called with the source and
/// the sink: a positional codec's is the write of its form
/// (docs/adr/0180, D5). `size`, where there is one, is the function that
/// answers the size of the frame for the source without writing it
/// (docs/adr/0200), which `measure` then runs in place of the write into a
/// sink that counts.
fn measure_impl_of(
    name: &str,
    lt: &str,
    trait_name: &str,
    (entry, write): (&str, &str),
    size: Option<&str>,
    inline_encode: bool,
    may_fail: bool,
) -> String {
    let generics = match lt.strip_prefix('<').and_then(|s| s.strip_suffix('>')) {
        Some(lifetime) => format!("<{lifetime}, S: {trait_name} + ?Sized>"),
        None => format!("<S: {trait_name} + ?Sized>"),
    };
    // The window is written through the sink that asks to be inlined when the
    // codec's writes are, so that the whole write can fold into the caller.
    let (inline, sink) = if inline_encode {
        (write_attribute(true), "WindowSink")
    } else {
        ("", "SliceSink")
    };
    // The trait's own `write_window` goes through `SliceSink`; a codec whose
    // writes fold into the caller says the window sink that does the same, by
    // way of the inherent function of that name (which an inherent call
    // resolves to before the trait's).
    let window_choice = if inline_encode {
        format!(
            "\n{inline}\
             \x20   fn write_window(src: &S, window: &mut [u8]) -> Result<usize, CodecError> {{\n\
             \x20       Self::write_window(src, window)\n\
             \x20   }}\n"
        )
    } else {
        String::new()
    };
    let (error, write_error) = if may_fail {
        ("CodecError", "CodecError")
    } else {
        ("E", "K::Error")
    };
    let size_choice = match size {
        Some(size) => {
            let answer = if may_fail {
                format!("{size}(src)")
            } else {
                format!("Ok({size}(src))")
            };
            format!(
                "\n\x20   #[inline]\n\
                 \x20   fn size(src: &S) -> Result<usize, Self::Error<::core::convert::Infallible>> {{\n\
                 \x20       {answer}\n\
                 \x20   }}\n"
            )
        }
        None => String::new(),
    };
    let measure = if may_fail {
        format!(
            "\x20   /// The size of the frame [`Self::{entry}`] writes for `src`, found\n\
             \x20   /// with nothing written, or the refusal that encode would give. The result\n\
             \x20   /// writes the frame into a window of exactly that size and cannot fail.\n\
             {inline}\
             \x20   pub fn measure<S: {trait_name} + ?Sized>(src: &S) -> Result<::sce_forge_runtime::codec::Measured<'_, Self, S>, CodecError> {{\n\
             \x20       ::sce_forge_runtime::codec::measure(src)\n\
             \x20   }}\n\n"
        )
    } else {
        format!(
            "\x20   /// The size of the frame [`Self::{entry}`] writes for `src`, found\n\
             \x20   /// with nothing written: the encode refuses no value, so neither does\n\
             \x20   /// this. The result writes the frame into a window of exactly that size\n\
             \x20   /// and cannot fail.\n\
             {inline}\
             \x20   pub fn measure<S: {trait_name} + ?Sized>(src: &S) -> ::sce_forge_runtime::codec::Measured<'_, Self, S> {{\n\
             \x20       let Ok(measured) = ::sce_forge_runtime::codec::measure(src);\n\
             \x20       measured\n\
             \x20   }}\n\n"
        )
    };
    format!(
        "impl{generics} ::sce_forge_runtime::codec::SourceWrite<S> for {name}{lt} {{\n\
         \x20   type Error<E> = {error};\n\n\
         {inline}\
         \x20   fn write<K: SceSink>(src: &S, w: &mut K) -> Result<(), {write_error}> where CodecError: From<K::Error> {{\n\
         \x20       {write}(src, w)\n\
         \x20   }}\n\
         {window_choice}\
         {size_choice}\
         }}\n\n\
         #[allow(dead_code)]\n\
         impl{lt} {name}{lt} {{\n\
         {measure}\
         \x20   /// Write `src` into `window` in one pass and return the bytes it is, for a\n\
         \x20   /// window as large as the caller can spare. On an error the window holds a\n\
         \x20   /// prefix to discard; see [`::sce_forge_runtime::codec::write_window`].\n\
         {inline}\
         \x20   pub fn write_window<S: {trait_name} + ?Sized>(src: &S, window: &mut [u8]) -> Result<usize, CodecError> {{\n\
         \x20       let mut sink = ::sce_forge_runtime::codec::{sink}::new(window);\n\
         \x20       {write}(src, &mut sink)?;\n\
         \x20       Ok(sink.position())\n\
         \x20   }}\n\
         }}\n"
    )
}

/// A representation of a codec's value: the builder a sender fills, the view of
/// a decoded frame, or the owned form that outlives it. Each says what it holds
/// through the same trait.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Form {
    Builder,
    View,
    Owned,
}

impl Form {
    /// What follows the codec's name in the name of its variant enum.
    fn variant_suffix(self) -> &'static str {
        match self {
            Form::Builder => "Variant",
            Form::View => "ViewVariant",
            Form::Owned => "OwnedVariant",
        }
    }
}

/// One arm of a codec's variant.
struct Arm {
    /// The import alias of the arm, which names its entry and its variant.
    alias: String,
    /// The import alias of the codec that is its body: the arm's own, or for a
    /// known arm whose body's tag is the arm's own, the codec of the one arm of
    /// the body that tag names (docs/adr/0100 §1.2).
    held: String,
    /// The enum variant that holds it: the body codec's name, or `Default`.
    variant_name: String,
    /// The type parameter of `{Codec}Body` that is the source of its body.
    generic: String,
    child: Child,
    /// The tag that names it; `None` for the default arm.
    value: Option<u64>,
    /// The build feature it is compiled under (docs/adr/0072); `None` for an
    /// arm every build holds, the default arm among them.
    feature: Option<String>,
}

impl Arm {
    /// The line of `#[cfg]` that compiles an item of this arm only where its
    /// feature is on, indented by `indent`; nothing for an arm every build
    /// holds.
    fn cfg_line(&self, indent: &str) -> String {
        match &self.feature {
            Some(feature) => format!("{indent}{}\n", rust_feature_cfg(feature)),
            None => String::new(),
        }
    }

    /// The same `#[cfg]` written in front of an item on its line.
    fn cfg_prefix(&self) -> String {
        match &self.feature {
            Some(feature) => format!("{} ", rust_feature_cfg(feature)),
            None => String::new(),
        }
    }
}

/// One set of the build features a variant's arms name, and the `#[cfg]`
/// predicate that holds in exactly the builds with those features on and the
/// rest off (docs/adr/0072).
struct World {
    /// `#[cfg(..)]`, or `None` when no arm names a feature and every build is
    /// the one world.
    cfg: Option<String>,
    /// The features on in this world.
    on: std::collections::BTreeSet<String>,
}

impl World {
    /// Whether `arm` is compiled in this world.
    fn holds(&self, arm: &Arm) -> bool {
        match &arm.feature {
            Some(feature) => self.on.contains(feature),
            None => true,
        }
    }
}

/// The imported codec a list or an embedded body holds.
struct Child {
    /// The type the codec's wire is written through, `{Codec}Wire`, by its
    /// path.
    type_name: String,
    /// The path of the sealed trait of its forms (`{Codec}Form`), whose
    /// `write_form` writes a form the parent holds of it (docs/adr/0180, D5).
    trait_path: String,
    /// The path of the trait its fields are read through by path: the trait
    /// of its envelope's forms (`{Codec}EnvelopeForm`) where it has a variant,
    /// whose form trait then declares the arm alone (docs/adr/0171), and its
    /// form trait otherwise.
    fields_trait_path: String,
    /// The path of its overrides (`{Codec}Overrides`), which a chain of the
    /// codec's entries sets the end flag through.
    overrides_path: String,
    /// The path of its borrowed source (`{Codec}Parts`) with the lifetime it
    /// takes, as a field of a parent's parts names it.
    parts_type: String,
    /// The type of the tag it holds, which its `tag_of` answers ([`body_tag`]).
    tag: SceType,
}

/// The type of the tag the codec `import` imports holds, a byte for one whose
/// caller supplies it: what its `tag_of` answers, and what the tag its default
/// arm keeps and the one of an arm a build crosses present.
fn body_tag(import: &ImportContext) -> SceType {
    import
        .codec_variant
        .as_ref()
        .map_or(SceType::Uint8, |variant| {
            codec_totality::variant_tag_type(variant, &import.codec_fields)
        })
}

/// An identity a chain writes from a field of its own (`tail="list|none"`,
/// docs/adr/0180, amendment of 2026-12-18), as the printer writes it: the
/// header of its entry, then its body by the codec that body is.
struct KeptWrite {
    /// The chain's id.
    chain: String,
    /// The accessor of the form trait and the member of the parts the field is
    /// read through: its `keep`.
    member: String,
    /// The identity as the document spells it.
    identity: String,
    /// The bytes of the identifier carrier of its entry, in wire order, each
    /// with the bit of it the flag that says another entry follows is, where
    /// that flag is in it.
    header: Vec<(u8, Option<u32>)>,
    /// The import alias of the codec its body is written by.
    alias: String,
    /// The flag-inputs of that codec the chain hands it, each clear: a kept
    /// field follows no entry a `<sce:entry-flag-bind>` waits for.
    supplied: Vec<String>,
    /// The flag-inputs that codec says which the chain hands only after the
    /// entry a bind waits for, each with whether it says it in some values
    /// only: a body that says one set is refused.
    clear: Vec<(String, bool)>,
}

/// The import the body of `kept`, an identity the chain whose entry codec is
/// `entry` writes from a field of its own, is written by among `imports`: the
/// codec its `body` names, else the codec of the arm of the entry codec's
/// variant its bits select, which the generation imports beside the
/// document's own imports where the document does not.
fn kept_body_import<'i>(
    entry: &ImportContext,
    kept: &crate::forge::generator::KeptInField<'_>,
    imports: &'i [ImportContext],
) -> Option<&'i ImportContext> {
    match (&kept.known.body, kept.arm) {
        (Some(alias), _) => imports
            .iter()
            .find(|i| &i.alias == alias && i.kind == "codec"),
        (None, crate::forge::generator::IdentityArm::Selected(tag)) => {
            let arm = entry
                .codec_arm_documents
                .iter()
                .find(|arm| arm.value == tag)?;
            imports
                .iter()
                .find(|i| i.kind == "codec" && i.document_name == arm.document_name)
        }
        (None, _) => None,
    }
}

/// Whether the parts of the body of some identity the chain `chain` writes
/// from a field of its own borrow from the caller, `imports` saying which do.
fn kept_bodies_borrow(chain: &CodecField, imports: &[ImportContext]) -> bool {
    let Some(entry) =
        child_alias(chain).and_then(|alias| imports.iter().find(|i| i.alias == alias))
    else {
        return false;
    };
    let Some((_, kept)) = crate::forge::generator::kept_in_fields(
        chain,
        &entry.codec_fields,
        entry.codec_variant.as_ref(),
    ) else {
        return false;
    };
    kept.iter().any(|kept| {
        kept_body_import(entry, kept, imports).is_some_and(|body| body.codec_parts_lifetime)
    })
}

/// [`KeptWrite`] of each identity a chain of the codec `input` names writes
/// from a field of its own, in the order of the chains and of the identities
/// each states, or why the printer has no such write.
fn kept_writes(input: &Input<'_>, encode: &EncodePlan<'_>) -> Result<Vec<KeptWrite>, Unsupported> {
    let mut out = Vec::new();
    for chain in input.m.fields.iter().filter(|f| tail_of(f).is_some()) {
        let refuse = |why: String| {
            no(format!(
                "the chain `{}` writes its kept identities from fields of their own, and {why}",
                chain.id
            ))
        };
        let BitSize::TlvChain {
            terminate_on: TlvTerminateStrategy::EntryFlag { flag_name },
            entry_binds,
            ..
        } = &chain.bit_size
        else {
            return refuse("it is not ended by an entry flag".to_string());
        };
        if input.m.source.is_in_place() {
            return refuse(
                "the codec reads a consumer's value where it lies (sce:source=\"in-place\")"
                    .to_string(),
            );
        }
        if encode.roles.group_of(&chain.id).is_some() {
            return refuse("a group its gate decides holds it".to_string());
        }
        let Some(entry) =
            child_alias(chain).and_then(|alias| input.imports.iter().find(|i| i.alias == alias))
        else {
            return refuse("its entry codec is not imported".to_string());
        };
        let Some((spans, kept)) = crate::forge::generator::kept_in_fields(
            chain,
            &entry.codec_fields,
            entry.codec_variant.as_ref(),
        ) else {
            return refuse(format!(
                "its admission reads no entry of '{}'",
                entry.document_name
            ));
        };
        let Some(width) = spans.body_at else {
            return refuse(format!(
                "its identifier carrier `{}` is not the first field of '{}', of whole bytes",
                spans.carrier, entry.document_name
            ));
        };
        let carrier = entry
            .codec_fields
            .iter()
            .find(|f| f.id == spans.carrier)
            .expect("the admission's carrier is a field of the entry codec");
        let Some(end) = carrier
            .flags
            .iter()
            .find(|flag| &flag.name == flag_name && flag.width == 1)
        else {
            return refuse(format!(
                "the flag `{flag_name}` that ends it is no one-bit flag of its identifier carrier \
                 `{}`",
                carrier.id
            ));
        };
        let identity_bits = spans.id_mask.checked_shl(spans.id_shift).unwrap_or(0);
        let follows = 1u64.checked_shl(end.bit).unwrap_or(0);
        if let Some(other) = carrier.flags.iter().find(|flag| {
            crate::forge::codec_constraints::flag_bits(flag.bit, flag.width)
                & !(identity_bits | follows)
                != 0
        }) {
            return refuse(format!(
                "the flag `{}` of its identifier carrier is neither a bit of the identity nor \
                 the flag that ends the chain, so no field of its own says it",
                other.name
            ));
        }
        let endian = match (width, entry.codec_model.as_ref()) {
            (1, _) => Endian::Big,
            (_, Some(model)) => match carrier.effective_endian(model.default_endian) {
                Endian::Native => {
                    return refuse(format!(
                        "its identifier carrier `{}` is of the native byte order",
                        carrier.id
                    ));
                }
                endian => endian,
            },
            (_, None) => {
                return refuse(format!(
                    "the byte order of its identifier carrier `{}` is not known here",
                    carrier.id
                ));
            }
        };
        if let Some(most) = encode_plan::list_bound(chain, &input.m.fields).most {
            let fields = kept.len() as u64;
            if fields > most || (tail_of(chain) == Some(TlvTail::List) && fields == most) {
                return refuse(format!(
                    "it writes {fields} of them from fields of their own, which leaves no entry of \
                     its max-depth ({most}) for its list"
                ));
            }
        }
        let binds: Vec<&str> = entry_binds.iter().map(|b| b.input.as_str()).collect();
        for kept in &kept {
            let identity = crate::source_literal::as_written(
                &kept.known.id_text,
                format!("{:#x}", kept.known.id),
            );
            let Some(body) = kept_body_import(entry, kept, input.imports) else {
                return refuse(format!(
                    "the identity `{identity}` names no codec its body is written by (`body`), \
                     and its bits select no arm of the variant of '{}'",
                    entry.document_name
                ));
            };
            if kept.known.body.is_none() && entry.codec_fields.len() != 1 {
                return refuse(format!(
                    "'{}' holds fields beside its identifier carrier and its variant, which the \
                     field of the identity `{identity}` holds none of",
                    entry.document_name
                ));
            }
            if !body.codec_has_source {
                return refuse(format!(
                    "the codec '{}' the body of the identity `{identity}` is written by has no \
                     source interface",
                    body.document_name
                ));
            }
            let forwarded: Vec<crate::forge::generator::ForwardedInput> =
                match (&kept.known.body, kept.arm) {
                    (None, crate::forge::generator::IdentityArm::Selected(tag)) => entry
                        .codec_arm_documents
                        .iter()
                        .find(|arm| arm.value == tag)
                        .map(|arm| arm.forwarded.clone())
                        .unwrap_or_default(),
                    _ => Vec::new(),
                };
            let supplied: Vec<String> = forwarded
                .iter()
                .filter(|f| !f.said && binds.contains(&f.from.as_str()))
                .map(|f| f.input.clone())
                .collect();
            if let Some(handed) = encode
                .handed
                .get(&body.alias)
                .and_then(|handed| handed.iter().find(|h| !supplied.contains(&h.input)))
            {
                return refuse(format!(
                    "the codec '{}' the body of the identity `{identity}` is written by takes \
                     the input `{}`, which no <sce:entry-flag-bind> of the chain hands it",
                    body.document_name, handed.input
                ));
            }
            let clear = forwarded
                .iter()
                .filter(|f| f.said && binds.contains(&f.from.as_str()))
                .map(|f| {
                    let partly = body.codec_partly_says_inputs.iter().any(|s| s == &f.input);
                    (f.input.clone(), partly)
                })
                .collect();
            let header = (0..width)
                .map(|place| {
                    let shift = match endian {
                        Endian::Little => 8 * place,
                        _ => 8 * (width - 1 - place),
                    };
                    let byte = (kept.header.checked_shr(shift).unwrap_or(0) & 0xFF) as u8;
                    let flag = (shift..shift + 8)
                        .contains(&end.bit)
                        .then(|| end.bit - shift);
                    (byte, flag)
                })
                .collect();
            out.push(KeptWrite {
                chain: chain.id.clone(),
                member: codec_field_local_name(
                    kept.known.keep.as_deref().unwrap_or_default(),
                    crate::generator::Language::Rust,
                ),
                identity,
                header,
                alias: body.alias.clone(),
                supplied,
                clear,
            });
        }
    }
    // A gate on which identities such a chain holds, an input the codec says
    // by the start of its list or a flag bound to an input its entries say
    // reads the list alone, which no longer holds the kept identities.
    for field in input.m.fields.iter().filter(|f| f.present_if.is_some()) {
        let gate = field.present_if.as_ref().expect("filtered on its gate");
        for clause in encode.clauses(gate) {
            if let Clause::Member { chain, .. } = clause {
                if tail_of(chain).is_some() {
                    return no(format!(
                        "the gate of `{}` reads which identities the chain `{}` holds, which \
                         writes its kept identities from fields of their own",
                        field.id, chain.id
                    ));
                }
            }
        }
    }
    for (input_name, source) in &encode.roles.inputs {
        if let InputSource::List { list, .. } = source {
            if input
                .m
                .fields
                .iter()
                .any(|f| &f.id == list && tail_of(f).is_some())
            {
                return no(format!(
                    "the codec says `{input_name}` by the start of the chain `{list}`, which \
                     writes its kept identities from fields of their own"
                ));
            }
        }
    }
    for (_, by) in encode.roles.derived() {
        for derivation in by {
            let crate::forge::codec_roles::Derivation::BoundInput { binders } = derivation else {
                continue;
            };
            for binder in binders {
                if let BindSite::List { field } = &binder.site {
                    if input
                        .m
                        .fields
                        .iter()
                        .any(|f| &f.id == field && tail_of(f).is_some())
                    {
                        return no(format!(
                            "a flag is bound to the input `{}` the entries of the chain \
                             `{field}` say, which writes its kept identities from fields of \
                             their own",
                            binder.input
                        ));
                    }
                }
            }
        }
    }
    Ok(out)
}

/// The Rust printer of a codec's encode plan (docs/adr/0081 §2): the plan, and
/// what the printer spells it with.
struct Plan<'a> {
    input: &'a Input<'a>,
    /// The encode plan, which decides what every backend's encode shares: the
    /// roles, the totality (every refusal written here must be in it) and the
    /// interface.
    encode: EncodePlan<'a>,
    /// `{Struct}Source`.
    trait_name: String,
    /// While the writes before a variant's body are printed as a function of
    /// their own (`write_envelope`, docs/adr/0126), the accessors of the fields
    /// they read, each of which is then a parameter of that function and not a
    /// read of the source. `None` while the source is read.
    envelope_reads: RefCell<Option<BTreeSet<String>>>,
    /// While the head is printed as the one body of the heads of a set written
    /// alike (docs/adr/0225, D5), each parameter is named by the place of its
    /// field among the codec's (`_s{place}`) and not by the field, so that two
    /// codecs of one shape whose fields are named apart print one text.
    positional: Cell<bool>,
    /// Whether a refusal was named while [`Plan::envelope_reads`] was set: the
    /// head can refuse, by its own write or by a codec it holds, and its
    /// function returns `CodecError`.
    head_refuses: Cell<bool>,
    /// The function of the set's module of shared bodies the head is written
    /// by, where [`Plan::write_shaped`] printed it (docs/adr/0225, D6).
    shared_head: RefCell<Option<SharedItem>>,
    /// While the entry of one arm of the variant is printed (`write_{arm}`,
    /// docs/adr/0171), that arm, by its place among [`Plan::arms`]: each read
    /// of which arm the value holds is then a fact of the entry, printed as
    /// its value, and the arm's body is the entry's parameter `body`. `None`
    /// while the arm is read off the source.
    fixed_arm: Cell<Option<usize>>,
    /// Whether the entry of the default arm printed while [`Plan::fixed_arm`]
    /// is set read the tag it is handed (its parameter `tag`), so that one
    /// that writes no tag of its own still takes it.
    fixed_tag_read: Cell<bool>,
    /// While the size of the codec is printed (`size_of`, docs/adr/0200): each
    /// write is then the width it adds to `_n`, and each codec the value holds
    /// is its own `size_of`, so the size is the sum of the fields' widths and
    /// no write is run to find it.
    sizing: Cell<bool>,
    /// Each identity a chain writes from a field of its own (docs/adr/0180,
    /// amendment of 2026-12-18), in the order the encode writes them.
    kept: Vec<KeptWrite>,
}

/// Whether `m` has a source interface, given whether each codec it imports has
/// one. Shared by the codec's own generation and by the enrichment of a parent
/// that imports it, so the two cannot disagree on which codecs the interface
/// covers.
pub(crate) fn supported_with(
    m: &CodecModel,
    mut import_has_source: impl FnMut(&str) -> bool,
) -> bool {
    // The answer for each codec the model holds, asked once and before the
    // check, which cannot take a closure that borrows its caller's walk.
    let known: std::collections::BTreeMap<&str, bool> = child_aliases(m)
        .into_iter()
        .map(|alias| (alias, import_has_source(alias)))
        .collect();
    check(m, &|alias| known.get(alias).copied().unwrap_or(false)).is_ok()
}

// ── groups (docs/adr/0065 §6 R4b, R4c) ───────────────────────────────
// The names a group goes by, read by the source interface here and by the
// forms the generator renders, so the two spell a group alike.

/// The word a chain's membership of the kind `key` goes by in a name
/// (docs/adr/0065 §6 R6a): `has_0x12`.
fn member_word(key: u64) -> String {
    format!("has_0x{key:x}")
}

/// The gates of a group as words of a name: the input, the carrier and its
/// flag, or the chain and the kind it is asked for; several flags of one
/// carrier as the carrier and the flags, each joined by `or`. A group of a
/// chain's memberships is the chain, the kinds, then the other gates
/// (docs/adr/0065 §6 R6b): its gates are decided together, not joined.
fn gate_words(group: &GateGroup) -> String {
    if let Some(chain) = group.chain() {
        let mut words = vec![chain.to_string()];
        words.extend(group.gates.iter().map(|g| match g {
            GateVar::Input(name) => name.clone(),
            GateVar::Flag { carrier, flag } => format!("{carrier}_{flag}"),
            GateVar::Member { key, .. } => member_word(*key),
        }));
        return words.join("_");
    }
    let flag_of = |gate: &GateVar| match gate {
        GateVar::Input(name) => name.clone(),
        GateVar::Flag { flag, .. } => flag.clone(),
        GateVar::Member { key, .. } => member_word(*key),
    };
    let carriers: BTreeSet<&str> = group
        .gates
        .iter()
        .filter_map(|g| match g {
            GateVar::Flag { carrier, .. } => Some(carrier.as_str()),
            GateVar::Input(_) | GateVar::Member { .. } => None,
        })
        .collect();
    let one_carrier = carriers.len() == 1
        && group
            .gates
            .iter()
            .all(|g| matches!(g, GateVar::Flag { .. }));
    if one_carrier {
        let carrier = carriers.into_iter().next().expect("one carrier");
        let flags: Vec<String> = group.gates.iter().map(flag_of).collect();
        format!("{carrier}_{}", flags.join("_or_"))
    } else {
        group
            .gates
            .iter()
            .map(|g| match g {
                GateVar::Input(name) => name.clone(),
                GateVar::Flag { carrier, flag } => format!("{carrier}_{flag}"),
                GateVar::Member { chain, key, .. } => format!("{chain}_{}", member_word(*key)),
            })
            .collect::<Vec<_>>()
            .join("_or_")
    }
}

/// The accessor of a group, and the field each form holds it in.
pub(crate) fn group_accessor(group: &GateGroup) -> String {
    filters::to_snake_case(gate_words(group))
}

/// `words` as a Rust type or variant name, each word in Pascal case: a flag
/// the document spells in capitals (`CURRENT`) is a word (`Current`), not an
/// acronym.
fn pascal_words(words: &str) -> String {
    words
        .split('_')
        .filter(|w| !w.is_empty())
        .map(|w| filters::to_rust_variant(w.to_string()))
        .collect()
}

/// The type a group of the codec `codec` is held as: an enum of its arms, or a
/// struct of its one arm, named after the gates; a struct of the arm present
/// while one gate does not hold says so in its name.
pub(crate) fn group_type(codec: &str, group: &GateGroup) -> String {
    let pascal = pascal_words(&gate_words(group));
    match group.arms.as_slice() {
        // A sum whose other arm this build leaves out (docs/adr/0201) keeps
        // the name it has in the build that holds both.
        [arm] if arm.values == [false] && !group.is_sum() => format!("{codec}Not{pascal}"),
        _ => format!("{codec}{pascal}"),
    }
}

/// The type that names the kind of entry `key` the chain `chain` of the codec
/// `codec` is asked for (docs/adr/0065 §6 R6a): the codec, the chain and the
/// kind, and `Key`, the name a group of that one membership has with `Key`.
pub(crate) fn key_type(codec: &str, chain: &str, key: u64) -> String {
    format!(
        "{codec}{}Key",
        pascal_words(&format!("{chain}_{}", member_word(key)))
    )
}

/// The inputs the entries of the list `field` say by the list's law
/// (docs/adr/0065 §6 R8), in the order its law type holds them.
pub(crate) fn list_laws<'r>(roles: &'r CodecRoles, field: &str) -> Vec<&'r InputCheck> {
    roles
        .list_laws
        .iter()
        .filter(|law| matches!(&law.binder.site, BindSite::List { field: f } if f == field))
        .collect()
}

/// The type that reads the input `input` off an entry of the list `list` of
/// the codec `codec` (docs/adr/0065 §6 R8): the codec, the list and the input.
pub(crate) fn says_type(codec: &str, list: &str, input: &str) -> String {
    format!("{codec}{}", pascal_words(&format!("{list}_{input}")))
}

/// The name of the law the list `field` of the codec `codec` holds its entries
/// to, or `None` where they say no input it hands them (docs/adr/0065 §6 R8):
/// `{Codec}{List}Law`, which the codec defines as [`law_definition`] says. Every
/// form names the law by it.
pub(crate) fn law_type(roles: &CodecRoles, codec: &str, field: &str) -> Option<String> {
    law_name(codec, field, &encode_plan::list_law(roles, field))
}

/// The name of `law`, the law of the list `field` of the codec `codec`
/// ([`law_type`]).
fn law_name(codec: &str, field: &str, law: &Law) -> Option<String> {
    (!law.is_none()).then(|| format!("{codec}{}Law", pascal_words(field)))
}

/// What the law of the list `field` of the codec `codec` is, or `None` where it
/// has none ([`law_text`]).
pub(crate) fn law_definition(roles: &CodecRoles, codec: &str, field: &str) -> Option<String> {
    law_text(codec, field, &encode_plan::list_law(roles, field))
}

/// `law`, the law of the list `field` of the codec `codec`, as the runtime's
/// automata: one for each input, several run together as a tuple; `None` where
/// it has none.
fn law_text(codec: &str, field: &str, law: &Law) -> Option<String> {
    let laws: Vec<String> = law
        .inputs
        .iter()
        .map(|input| {
            let says = says_type(codec, field, &input.input);
            match input.automaton {
                Automaton::AfterKey { id } => format!(
                    "{RUNTIME_CODEC}::AfterKey<{says}, {}>",
                    key_type(codec, field, id)
                ),
                Automaton::Uniform => format!("{RUNTIME_CODEC}::Uniform<{says}>"),
            }
        })
        .collect();
    match laws.as_slice() {
        [] => None,
        [law] => Some(law.clone()),
        laws => Some(format!("({})", laws.join(", "))),
    }
}

/// `list`, the type a form holds the list `field` of the codec `codec` in,
/// held to the list's law where it has one (docs/adr/0065 §6 R8).
pub(crate) fn lawful_list(roles: &CodecRoles, codec: &str, field: &str, list: String) -> String {
    lawful(codec, field, &encode_plan::list_law(roles, field), list)
}

/// `list` held to `law`, the law of the list `field` of the codec `codec`,
/// where it has one ([`lawful_list`]).
fn lawful(codec: &str, field: &str, law: &Law, list: String) -> String {
    match law_name(codec, field, law) {
        Some(law) => format!("{RUNTIME_CODEC}::Lawful<{list}, {law}>"),
        None => list,
    }
}

/// The value of the input `input` that the list `field`, held to its law as the
/// expression `list`, starts from (docs/adr/0065 §6 R8).
pub(crate) fn law_start(roles: &CodecRoles, field: &str, input: &str, list: &str) -> String {
    let laws = list_laws(roles, field);
    let at = laws
        .iter()
        .position(|law| law.binder.input == input)
        .expect("the list holds the input by its law");
    if laws.len() == 1 {
        format!("{list}.start()")
    } else {
        format!("{list}.start().{at}")
    }
}

/// The start a decode gives the list `field`, from `value`, the expression
/// for each input the list hands its entries (docs/adr/0065 §6 R8): `()` for
/// an input a chain supplies from the entry before, whose start is fixed.
pub(crate) fn law_start_of(
    roles: &CodecRoles,
    field: &str,
    value: impl Fn(&InputCheck) -> String,
) -> String {
    let starts: Vec<String> = list_laws(roles, field)
        .iter()
        .map(|law| match law.against {
            InputValue::PreviousEntry { .. } => "()".to_string(),
            _ => value(law),
        })
        .collect();
    match starts.as_slice() {
        [start] => start.clone(),
        starts => format!("({},)", starts.join(", ")),
    }
}

/// The name an arm holds two lists of one count under (docs/adr/0065 §6 R5): the
/// two lists' names.
pub(crate) fn aligned_name(first: &str, second: &str) -> String {
    format!("{first}_{second}")
}

/// Whether `field` is the chain whose memberships are gates of `group`.
pub(crate) fn holds_chain(group: &GateGroup, field: &CodecField) -> bool {
    group.chain() == Some(field.id.as_str())
}

/// Whether the chain `field` of a group of its memberships may be absent in
/// `arm`: the chain is itself gated, and the arm holds no kind of entry, which
/// an absent chain holds none of either.
pub(crate) fn chain_optional_in(group: &GateGroup, field: &CodecField, arm: &GroupArm) -> bool {
    field.present_if.is_some() && group.kinds_in(arm).0.is_empty()
}

/// The type the chain `field` of a group of its memberships has in `arm`, held
/// as `list` (docs/adr/0065 §6 R6a, R6b): the chain whole with an entry of each
/// kind the arm sets and of none it clears, as an `Option` where it may be
/// absent; where the one gate on a bare entry holds, the others and the named
/// entry's place. Every arm holds the one list. `codec` is the type name of the
/// codec that holds the chain, and `fields` its field list.
pub(crate) fn chain_arm_type(
    codec: &str,
    fields: &[CodecField],
    group: &GateGroup,
    field: &CodecField,
    arm: &GroupArm,
    list: &str,
) -> String {
    let (held, not) = group.kinds_in(arm);
    if group.member_is_bare() && !held.is_empty() {
        return format!(
            "{RUNTIME_CODEC}::Placed<{list}, {}, {}>",
            key_type(codec, &field.id, held[0]),
            super::rust_bound_most(codec_totality::list_bound(field, fields))
        );
    }
    let kinds = |keys: &[u64]| match keys {
        [] => "()".to_string(),
        [key] => format!("({},)", key_type(codec, &field.id, *key)),
        keys => format!(
            "({})",
            keys.iter()
                .map(|key| key_type(codec, &field.id, *key))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    };
    let chain = format!(
        "{RUNTIME_CODEC}::Chain<{list}, {}, {}, {}>",
        kinds(&held),
        kinds(&not),
        super::rust_list_bound_args(field, fields)
    );
    if chain_optional_in(group, field, arm) {
        format!("Option<{chain}>")
    } else {
        chain
    }
}

/// The name of an arm of a group: for one gate, the flag (`Not` before it for
/// the arm present while it does not hold); for several, the flags the arm
/// holds set, or `Neither` where it holds none. The type names the carrier
/// already, so an arm names the flags alone.
pub(crate) fn group_arm_name(group: &GateGroup, arm: &GroupArm) -> String {
    let flag_of = |gate: &GateVar| match gate {
        GateVar::Input(name) => pascal_words(name),
        GateVar::Flag { flag, .. } => pascal_words(flag),
        GateVar::Member { key, .. } => pascal_words(&member_word(*key)),
    };
    if let ([gate], [value]) = (group.gates.as_slice(), arm.values.as_slice()) {
        return if *value {
            flag_of(gate)
        } else {
            format!("Not{}", flag_of(gate))
        };
    }
    let set: String = group
        .gates
        .iter()
        .zip(&arm.values)
        .filter(|(_, v)| **v)
        .map(|(g, _)| flag_of(g))
        .collect();
    if set.is_empty() {
        "Neither".to_string()
    } else {
        set
    }
}

/// The gates of a group as the document spells their disjunction: the member a
/// source states the group by (docs/adr/0081 §5).
pub(super) fn gates_label(group: &GateGroup) -> String {
    group
        .gates
        .iter()
        .map(GateVar::to_string)
        .collect::<Vec<_>>()
        .join(" || ")
}

/// When the value holds `arm`, in words: each gate and whether it holds.
fn arm_condition(group: &GateGroup, values: &[bool]) -> String {
    group
        .gates
        .iter()
        .zip(values)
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

/// `lines` of a size (docs/adr/0200) with the widths that stand next to each
/// other in one block added into one: the `_n += 1;` of each byte of a fixed
/// field is one `_n += 4;`. A line of another indent, or any other statement,
/// stands between two blocks or two statements, and keeps them apart.
fn merge_widths(lines: Vec<String>) -> Vec<String> {
    let width = |line: &str| -> Option<(usize, u64)> {
        let statement = line.trim_start();
        let bytes = statement
            .strip_prefix("_n += ")?
            .strip_suffix(';')?
            .parse::<u64>()
            .ok()?;
        Some((line.len() - statement.len(), bytes))
    };
    let mut out: Vec<String> = Vec::new();
    for line in lines {
        let here = width(&line);
        let before = out.last().and_then(|last| width(last.as_str()));
        match (here, before) {
            (Some((indent, bytes)), Some((at, sum))) if indent == at => {
                if let Some(last) = out.last_mut() {
                    *last = format!("{}_n += {};", " ".repeat(indent), sum + bytes);
                }
            }
            _ => out.push(line),
        }
    }
    out
}

/// Whether `text` names the local `name`: an identifier of its own, not a
/// member after a `.`. A `..` before it ends a range (`0..n`), which names
/// the local as any other operand does.
fn mentions(text: &str, name: &str) -> bool {
    let ident = |c: char| c.is_ascii_alphanumeric() || c == '_';
    !name.is_empty()
        && text.match_indices(name).any(|(at, _)| {
            let head = &text[..at];
            let member = head.ends_with('.') && !head.ends_with("..");
            let joined = head
                .chars()
                .next_back()
                .is_some_and(|c| ident(c) || c == '#');
            let after = text[at + name.len()..].chars().next();
            !member && !joined && !after.is_some_and(ident)
        })
}

/// Whether `field`'s type differs between the forms of a value, so that a
/// group holding it takes it as a type parameter.
pub(crate) fn member_varies(field: &CodecField) -> bool {
    field.is_repeat()
        || field.is_tlv_chain()
        || field.is_embed()
        || matches!(field.sce_type, SceType::Bytes | SceType::String)
}

/// Whether the parts of a codec (`{Codec}Parts`) carry a lifetime: they hold
/// text, bytes, a list or an embedded body, each of which they borrow from the
/// caller, or the parts of an arm that do, which they hold in place
/// (docs/adr/0180, D5). A codec of scalars alone holds everything by value.
/// `imports` are the codec's own, each saying whether its parts borrow.
pub(crate) fn parts_has_lifetime(m: &CodecModel, imports: &[ImportContext]) -> bool {
    fields_borrow(m, imports) || body_borrows(m, imports)
}

/// Whether the arm of a codec's variant its parts hold (`{Codec}PartsBody`)
/// carries a lifetime: an arm's parts, held in place, borrow from the caller.
/// The arms are the codec's encode plan's, each by the codec it holds.
fn body_borrows(m: &CodecModel, imports: &[ImportContext]) -> bool {
    // An arm a build crosses is held as the bytes of the frame, lent
    // (docs/adr/0072, amendment of 2026-12-15).
    m.variant.is_some()
        && m.encoding == CodecEncoding::Positional
        && (m.variant.as_ref().is_some_and(CodecVariant::crosses_any)
            || EncodePlan::of(m, imports).arms.iter().any(|arm| {
                imports
                    .iter()
                    .any(|i| i.alias == arm.held() && i.codec_parts_lifetime)
            }))
}

/// The type a codec's parts hold the chain `chain` of the codec whose types
/// are named `codec` in, where its parts are placed by identity
/// (`{Codec}{Chain}Placed`, docs/adr/0199, D7): the one name of it its
/// generation and a harness's literal spell.
pub(crate) fn placed_type(codec: &str, chain: &str) -> String {
    format!(
        "{codec}{}Placed",
        filters::to_pascal_case(chain.to_string())
    )
}

/// The trait a consumer's type implements to present the chain `chain` of the
/// codec whose types are named `codec` by identity, where the codec's writer
/// reads its value where it lies (`{Codec}{Chain}Source`, docs/adr/0232).
pub(crate) fn placed_source_type(codec: &str, chain: &str) -> String {
    format!(
        "{codec}{}Source",
        filters::to_pascal_case(chain.to_string())
    )
}

/// The method of a placed chain's source (`{Codec}{Chain}Source`) that walks
/// its entries in the order the encode writes them (docs/adr/0232), which no
/// identity is kept in.
const PLACED_WALK: &str = "entries";

/// The admission of `field` where it is a chain whose parts are placed by
/// identity (docs/adr/0199, D7), and `None` for every other field.
pub(crate) fn placed_admission(field: &CodecField) -> Option<&TlvAdmission> {
    match &field.bit_size {
        BitSize::TlvChain {
            admission: Some(admission),
            ..
        } if admission.place_by_identity => Some(admission),
        _ => None,
    }
}

/// What the parts of the codec hold of `field` beside the identities it keeps,
/// where it is a chain that writes them from fields of their own
/// (`tail="list|none"`, docs/adr/0180, amendment of 2026-12-18), and `None` for
/// every other field.
pub(crate) fn tail_of(field: &CodecField) -> Option<TlvTail> {
    match &field.bit_size {
        BitSize::TlvChain {
            admission: Some(admission),
            ..
        } => admission.tail,
        _ => None,
    }
}

/// The member of a chain's placed parts that holds the entry of the identity
/// `known`: the field its view keeps the entry in (docs/adr/0180, D6), every
/// identity of a placed chain naming one.
fn placed_member(known: &TlvKnown) -> Option<String> {
    known
        .keep
        .as_deref()
        .map(|keep| codec_field_local_name(keep, crate::generator::Language::Rust))
}

/// The type of the parts of the codec `import` names, as its parent's parts,
/// a row of a table or a field names it: `{Codec}Parts<'a>` where they borrow,
/// `{Codec}Parts` otherwise. A parent's parts borrow for `'a` wherever a part
/// of them does.
pub(crate) fn parts_type_of(import: &ImportContext) -> String {
    format!(
        "{}Parts{}",
        import.type_name,
        if import.codec_parts_lifetime {
            "<'a>"
        } else {
            ""
        }
    )
}

/// The type of the arm of `m`'s variant its parts hold, as a row of the
/// parts' table names it: `{Codec}PartsBody<'a>` where an arm's parts borrow.
pub(crate) fn parts_body_type(m: &CodecModel, imports: &[ImportContext]) -> String {
    format!(
        "{}PartsBody{}",
        filters::to_pascal_case(m.name.clone()),
        if body_borrows(m, imports) { "<'a>" } else { "" }
    )
}

/// Whether the fields of a codec beside its variant are borrowed from the
/// caller in its parts: text, bytes, a list, or an embedded body or a body a
/// chain writes from a field of its own whose own parts borrow (`imports` say
/// which do). The parts of its envelope
/// (`{Codec}EnvelopeParts`, docs/adr/0171), which hold those fields alone,
/// carry a lifetime exactly then.
fn fields_borrow(m: &CodecModel, imports: &[ImportContext]) -> bool {
    m.fields.iter().any(|f| {
        // docs/adr/0180, amendment of 2026-12-18: a chain whose parts hold no
        // list borrows where the body of an identity it writes from a field of
        // its own does.
        if tail_of(f) == Some(TlvTail::Unlisted) {
            return kept_bodies_borrow(f, imports);
        }
        if f.is_embed() {
            return child_alias(f).is_some_and(|alias| {
                imports
                    .iter()
                    .any(|i| i.alias == alias && i.codec_parts_lifetime)
            });
        }
        f.is_repeat() || f.is_tlv_chain() || matches!(f.sce_type, SceType::Bytes | SceType::String)
    })
}

/// `<'a>` where `borrows`, otherwise nothing: the generics of a type of the
/// parts that borrows from the caller.
fn lifetime_if(borrows: bool) -> &'static str {
    if borrows {
        "<'a>"
    } else {
        ""
    }
}

/// The lifetime `lt` ([`lifetime_if`]) as a type names it where it is elided.
fn anon(lt: &str) -> &'static str {
    if lt.is_empty() {
        ""
    } else {
        "<'_>"
    }
}

/// `ty`, a type of the parts that borrows for `'a`, with the lifetime elided:
/// as an accessor's return type names it, borrowed from its receiver.
fn elided(ty: &str) -> String {
    ty.replace("'a", "'_")
}

/// The impl of the runtime's `__private::Form` for `ty` under `generics`: the
/// mark that the type is a form of a codec's own, which seals the codec's
/// form trait (docs/adr/0180, D5).
fn form_marker(generics: &str, ty: &str) -> String {
    format!("impl{generics} ::sce_forge_runtime::__private::Form for {ty} {{}}\n\n")
}

/// The shapes the interface covers.
fn check(m: &CodecModel, import_has_source: &dyn Fn(&str) -> bool) -> Result<(), Unsupported> {
    if m.encoding != CodecEncoding::Positional {
        return no("a codec of another encoding writes its own encode");
    }
    for alias in child_aliases(m) {
        if !import_has_source(alias) {
            return no(format!(
                "the codec `{alias}` it holds has no source interface"
            ));
        }
    }
    Ok(())
}

/// Every import alias of a codec a model holds: in a list, an embedded body or
/// an arm of its variant.
fn child_aliases(m: &CodecModel) -> Vec<&str> {
    let mut aliases: Vec<&str> = m.fields.iter().filter_map(child_alias).collect();
    if let Some(variant) = &m.variant {
        aliases.extend(
            variant
                .arms
                .iter()
                .chain(variant.default_arm.iter())
                .map(|arm| arm.body_alias.as_str()),
        );
    }
    aliases
}

impl<'a> Plan<'a> {
    fn of(input: &'a Input<'a>) -> Result<Self, Unsupported> {
        let has_source = |alias: &str| {
            input
                .imports
                .iter()
                .any(|i| i.alias == alias && i.kind == "codec" && i.codec_has_source)
        };
        check(input.m, &has_source)?;
        // docs/adr/0232, D5: a codec that states `sce:source="in-place"` is
        // read where it lies in every build, so every codec it holds states it
        // too: one a build may read by its table would have the consumer build
        // that codec's parts after all.
        if input.m.source.is_in_place() {
            for alias in child_aliases(input.m) {
                let read_in_place = input.imports.iter().any(|i| {
                    i.alias == alias
                        && i.codec_model
                            .as_ref()
                            .is_some_and(|held| held.source.is_in_place())
                });
                if !read_in_place {
                    return no(format!(
                        "it reads a consumer's value where it lies (sce:source=\"in-place\"), \
                         and the codec `{alias}` it holds reads its parts; every codec a codec \
                         read where it lies holds is read where it lies"
                    ));
                }
            }
        }
        // docs/adr/0232: the source of a chain placed by identity walks its
        // entries by `entries`, beside an accessor for each identity it
        // knows, so no identity is kept under that name where the build
        // prints the codec ([`Plan::in_place`]).
        if !input.table_route {
            for field in &input.m.fields {
                let Some(admission) = placed_admission(field) else {
                    continue;
                };
                if admission
                    .known
                    .iter()
                    .any(|known| placed_member(known).as_deref() == Some(PLACED_WALK))
                {
                    return no(format!(
                        "the chain `{}` keeps an identity in `{PLACED_WALK}`, the walk of the \
                         entries of a chain read where it lies",
                        field.id
                    ));
                }
            }
        }
        let encode = EncodePlan::of(input.m, input.imports);
        // docs/adr/0199, D7: a chain placed by identity is a member of the
        // parts of its own, so no group of fields holds it and no law its
        // entries say an input by reads it.
        for field in input
            .m
            .fields
            .iter()
            .filter(|f| placed_admission(f).is_some())
        {
            if encode.roles.group_of(&field.id).is_some() {
                return no(format!(
                    "the chain `{}` places its parts by identity, and a group its gate decides \
                     holds it",
                    field.id
                ));
            }
            if matches!(encode.value(field), Value::List { law, .. } if !law.is_none()) {
                return no(format!(
                    "the chain `{}` places its parts by identity, and its entries say an input \
                     by a law",
                    field.id
                ));
            }
        }
        let kept = kept_writes(input, &encode)?;
        Ok(Plan {
            input,
            encode,
            trait_name: format!("{}Form", input.struct_name),
            envelope_reads: RefCell::new(None),
            positional: Cell::new(false),
            head_refuses: Cell::new(false),
            shared_head: RefCell::new(None),
            fixed_arm: Cell::new(None),
            fixed_tag_read: Cell::new(false),
            sizing: Cell::new(false),
            kept,
        })
    }

    /// Whether the encode can refuse a value (docs/adr/0065): it then returns
    /// `CodecError`, which the sink's error joins, and otherwise the sink's
    /// error alone.
    fn may_fail(&self) -> bool {
        !self.encode.totality.is_total()
    }

    /// The error the encode returns where it refuses at `element` with `kind`,
    /// which the totality analysis must name ([`codec_totality::Totality::require`]).
    fn refuse(&self, kind: RefusalKind, element: &str) -> String {
        if self.envelope_reads.borrow().is_some() {
            self.head_refuses.set(true);
        }
        self.encode.totality.require(kind, element)
    }

    /// Whether the codec imported as `alias` can refuse a value.
    fn child_may_fail(&self, alias: &str) -> bool {
        self.input
            .imports
            .iter()
            .any(|i| i.alias == alias && i.kind == "codec" && i.codec_source_can_refuse)
    }

    /// The `?` that passes on what a codec written at `element` (the import
    /// `alias`) returns: its refusal, recorded as written, when it can refuse,
    /// and its sink's error otherwise.
    fn child_write(&self, alias: &str, element: &str) -> &'static str {
        if self.child_may_fail(alias) {
            self.refuse(RefusalKind::Child, element);
        }
        "?"
    }

    /// What a function that writes into the sink `sink` returns, with the bound
    /// it needs: the sink's error alone for a total encode, and `CodecError`,
    /// which the sink's error joins, for one that can refuse.
    fn write_result(&self, sink: &str) -> String {
        write_result(self.may_fail(), sink)
    }

    /// The imported codec a list or an embedded body holds, as the type it is
    /// written through and the trait it is read through.
    fn child(&self, field: &CodecField) -> Option<Child> {
        self.child_of(child_alias(field)?)
    }

    /// The imported codec named by `alias`.
    fn child_of(&self, alias: &str) -> Option<Child> {
        let import = self.input.imports.iter().find(|i| i.alias == alias)?;
        Some(Child {
            type_name: format!("{}::{}", import.module, wire_name(&import.type_name)),
            trait_path: format!("{}::{}Form", import.module, import.type_name),
            fields_trait_path: format!(
                "{}::{}",
                import.module,
                fields_trait_name(&import.type_name, import.codec_variant.is_some())
            ),
            overrides_path: format!("{}::{}Overrides", import.module, import.type_name),
            parts_type: format!("{}::{}", import.module, parts_type_of(import)),
            tag: body_tag(import),
        })
    }

    /// The flags of this codec a parent may set in place of the ones a value
    /// presents: a one-bit flag of a carrier that the codec presents. A
    /// chain derives the flag that says an entry is not the last, and the entry
    /// it writes cannot present that flag, as it cannot know where it stands.
    fn overridable(&self) -> Vec<(&CodecField, &FlagDef)> {
        self.encode.overridable.clone()
    }

    /// The member of the entry codec's overrides that sets the flag a chain ends
    /// on, for a chain that ends on its entries' flag.
    fn chain_end_flag(&self, list: &ListWrite) -> Option<String> {
        list.ends
            .as_ref()
            .map(|(carrier, flag)| self.override_member_of(carrier, flag))
    }

    /// The name of the member of `{Codec}Overrides` that sets `flag` of `carrier`.
    fn override_member(&self, carrier: &CodecField, flag: &str) -> String {
        self.override_member_of(&carrier.id, flag)
    }

    /// The name of the member of the overrides of a codec that sets `flag` of its
    /// carrier `carrier`.
    fn override_member_of(&self, carrier: &str, flag: &str) -> String {
        format!(
            "{}_{}",
            self.l().codec_field_id(carrier),
            filters::to_snake_case(flag.to_string())
        )
    }

    fn overrides_name(&self) -> String {
        format!("{}Overrides", self.name())
    }

    fn overrides_definition(&self) -> String {
        let overridable = self.overridable();
        if overridable.is_empty() {
            return String::new();
        }
        let members: String = overridable
            .iter()
            .map(|(carrier, def)| {
                format!(
                    "    /// The `{flag}` flag of `{carrier}`, when a parent sets it.\n    pub {member}: Option<bool>,\n",
                    flag = def.name,
                    carrier = carrier.id,
                    member = self.override_member(carrier, &def.name),
                )
            })
            .collect();
        // One constructor for each flag: the chain sets one and leaves the rest,
        // which a struct literal says only with an update that clippy refuses
        // for a struct of one member.
        let setters: String = overridable
            .iter()
            .map(|(carrier, def)| {
                let member = self.override_member(carrier, &def.name);
                format!(
                    "    /// Sets `{flag}` of `{carrier}` and nothing else.\n    #[allow(clippy::needless_update)]\n    pub fn {member}(value: bool) -> Self {{\n        Self {{ {member}: Some(value), ..Self::default() }}\n    }}\n",
                    flag = def.name,
                    carrier = carrier.id,
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        format!(
            "/// Flags of `{name}` a parent sets in place of the ones a value presents:\n\
             /// the end flag of a chain whose entries are `{name}`, which the chain\n\
             /// derives from where an entry stands.\n\
             #[doc(hidden)]\n\
             #[derive(Debug, Default, Clone, Copy)]\n\
             pub struct {overrides} {{\n{members}}}\n\n\
             #[allow(dead_code)]\n\
             impl {overrides} {{\n{setters}}}\n\n",
            name = self.name(),
            overrides = self.overrides_name(),
        )
    }

    /// Whether a codec the value holds (in a list, an embedded body or a
    /// variant) can refuse it: a refusal that comes from inside one has to be
    /// found before the first byte is written. A codec whose children cannot
    /// refuse has nothing to find, and skips the pass that looks. That is all
    /// the refusal analysis decides: what a caller sees is a `Result` for every
    /// codec.
    fn children_can_refuse(&self) -> bool {
        child_aliases(self.m())
            .into_iter()
            .chain(self.kept.iter().map(|kept| kept.alias.as_str()))
            .any(|alias| {
                self.input
                    .imports
                    .iter()
                    .any(|i| i.alias == alias && i.codec_source_can_refuse)
            })
    }

    // ── flag-inputs ──────────────────────────────────────────────────

    /// The parameter a flag-input is passed as.
    fn input_name(input: &FlagInput) -> String {
        filters::to_snake_case(input.name.clone())
    }

    /// The flag-inputs the encode is handed: those the value does not say
    /// (docs/adr/0065 §6 R4a).
    fn given_inputs(&self) -> impl Iterator<Item = &FlagInput> {
        self.encode.given.iter().copied()
    }

    /// `, n: u8` for each flag-input the encode takes from its parent: a bit of
    /// the parent's own header that gates a field here, which the value does
    /// not say.
    fn input_params(&self) -> String {
        self.given_inputs()
            .map(|input| format!(", {}: u8", Self::input_name(input)))
            .collect()
    }

    /// `, n` for each flag-input the encode takes, passed on.
    fn input_args(&self) -> String {
        self.given_inputs()
            .map(|input| format!(", {}", Self::input_name(input)))
            .collect()
    }

    /// The truth of the flag-input `name` the value says, as an expression
    /// over `value` (a reference to a source of this codec).
    fn said_input(&self, name: &str, value: &str) -> String {
        match &self.encode.roles.inputs[name] {
            InputSource::Gate { field, when_clear } => {
                let field = self
                    .m()
                    .fields
                    .iter()
                    .find(|f| &f.id == field)
                    .expect("an input is said by a field of the codec");
                let present = format!(
                    "{}::{}({value}).is_some()",
                    self.fields_trait(),
                    self.accessor(field)
                );
                if *when_clear {
                    format!("!{present}")
                } else {
                    present
                }
            }
            InputSource::Forward {
                embed,
                alias,
                input,
                partly: _,
            } => {
                let field = self
                    .m()
                    .fields
                    .iter()
                    .find(|f| &f.id == embed)
                    .expect("an input is said by a body of the codec");
                let child = self
                    .child_of(alias)
                    .expect("`check` found the codec a body holds");
                format!(
                    "{}::input_{}({}::{}({value}))",
                    child.type_name,
                    filters::to_snake_case(input.clone()),
                    self.fields_trait(),
                    self.accessor(field)
                )
            }
            InputSource::Group => {
                let group = self
                    .encode
                    .roles
                    .group_of_gate(&GateVar::Input(name.to_string()))
                    .expect("an input a group says has its group");
                let held = format!(
                    "{}::{}({value})",
                    self.fields_trait(),
                    self.group_accessor(group)
                );
                self.gate_value(group, 0, &held)
            }
            InputSource::EveryArm { arms } => {
                // In the entry of an arm the arm is the entry's, and its body
                // the entry's own (docs/adr/0171).
                if let Some((_, arm)) = self.fixed() {
                    return format!(
                        "{}::input_{}(body)",
                        arm.child.type_name,
                        filters::to_snake_case(arms[&arm.alias].clone())
                    );
                }
                let said: Vec<String> = self
                    .arms()
                    .iter()
                    .map(|arm| {
                        format!(
                            "{}{} => {}::input_{}(_b),",
                            arm.cfg_prefix(),
                            self.arm_pattern(arm),
                            arm.child.type_name,
                            filters::to_snake_case(arms[&arm.alias].clone())
                        )
                    })
                    .collect();
                format!(
                    "match {}::body({value}) {{ {} }}",
                    self.trait_name,
                    said.join(" ")
                )
            }
            InputSource::SomeArms { arms } => {
                if let Some((_, arm)) = self.fixed() {
                    let Some(input) = arms.get(&arm.alias) else {
                        return "None".to_string();
                    };
                    let read = format!(
                        "{}::input_{}(body)",
                        arm.child.type_name,
                        filters::to_snake_case(input.clone())
                    );
                    return if self.child_says_input_partly(&arm.alias, input) {
                        read
                    } else {
                        format!("Some({read})")
                    };
                }
                let all_arms = self.arms();
                let mut said: Vec<String> = all_arms
                    .iter()
                    .filter(|arm| arms.contains_key(&arm.alias))
                    .map(|arm| {
                        let input = &arms[&arm.alias];
                        let read = format!(
                            "{}::input_{}(_b)",
                            arm.child.type_name,
                            filters::to_snake_case(input.clone())
                        );
                        let said = if self.child_says_input_partly(&arm.alias, input) {
                            read
                        } else {
                            format!("Some({read})")
                        };
                        format!("{}{} => {said},", arm.cfg_prefix(), self.arm_pattern(arm))
                    })
                    .collect();
                // An arm a build crosses says no input.
                if said.len() < all_arms.len() || self.input.crossing.is_some() {
                    said.push("_ => None,".to_string());
                }
                format!(
                    "match {}::body({value}) {{ {} }}",
                    self.trait_name,
                    said.join(" ")
                )
            }
            InputSource::List {
                list,
                input,
                partly,
                ..
            } => {
                // A list a group holds has no accessor of its own: it is read
                // off the arm the value holds (docs/adr/0065 §6 R4b).
                if let Some(group) = self.encode.roles.group_of(list) {
                    return self.grouped_start(group, list, input, *partly, value);
                }
                let field = self
                    .m()
                    .fields
                    .iter()
                    .find(|f| &f.id == list)
                    .expect("an input is said by a list of the codec");
                let read = format!("{}::{}({value})", self.fields_trait(), self.accessor(field));
                if *partly {
                    format!(
                        "{read}.map(|_l| {})",
                        law_start(&self.encode.roles, list, input, "_l")
                    )
                } else {
                    law_start(&self.encode.roles, list, input, &read)
                }
            }
        }
    }

    /// The start of the list `list`, a member of `group` held to the law its
    /// entries say the input `input` by, as an expression over `value` (a
    /// reference to a source of this codec), read off the arm of the group the
    /// value holds (docs/adr/0065 §6 R4b, R8): where an arm holds the list, as
    /// an element of its own or with the list it shares its count with (R5),
    /// the start of it; where the value holds another arm or none, nothing,
    /// which `partly` says it may.
    fn grouped_start(
        &self,
        group: &GateGroup,
        list: &str,
        input: &str,
        partly: bool,
        value: &str,
    ) -> String {
        let held = format!(
            "{}::{}({value})",
            self.fields_trait(),
            self.group_accessor(group)
        );
        let said = |start: String| {
            if partly {
                format!("Some({start})")
            } else {
                start
            }
        };
        // Each arm that holds the list, with the name it holds it under and
        // the read of the list off what it holds there, `_l`.
        let holding: Vec<(&GroupArm, String, &str)> = group
            .arms
            .iter()
            .filter_map(|arm| {
                self.arm_held(group, arm).find_map(|f| {
                    let second = self.second_of(group, arm, f);
                    let read = if f.id == list {
                        if second.is_some() {
                            "_l.first()"
                        } else {
                            "_l"
                        }
                    } else if second.is_some_and(|s| s.id == list) {
                        "_l.second()"
                    } else {
                        return None;
                    };
                    Some((arm, self.held_name(group, arm, f), read))
                })
            })
            .collect();
        let start = |read: &str| law_start(&self.encode.roles, list, input, read);
        let pattern = |arm: &GroupArm, name: &str| {
            format!("{} {{ {name}: _l, .. }}", self.arm_path(group, arm))
        };
        // A group of one arm the value holds or not: the start of the list it
        // holds, mapped through the `Option`.
        if let ([(arm, name, read)], false) = (holding.as_slice(), group.is_sum()) {
            let (pattern, start) = (pattern(arm, name), start(read));
            return if group.absent.is_some() {
                format!("{held}.map(|{pattern}| {start})")
            } else {
                format!("{{ let {pattern} = {held}; {} }}", said(start))
            };
        }
        let mut cases: Vec<String> = holding
            .iter()
            .map(|(arm, name, read)| {
                format!(
                    "{} => {},",
                    Self::held(group, &pattern(arm, name)),
                    said(start(read))
                )
            })
            .collect();
        if holding.len() < group.arms.len() || group.absent.is_some() {
            cases.push("_ => None,".to_string());
        }
        format!("match {held} {{ {} }}", cases.join(" "))
    }

    /// Whether the list `field` is held to the law of its entries' inputs
    /// (docs/adr/0065 §6 R8).
    fn lawful(&self, field: &CodecField) -> bool {
        !list_laws(&self.encode.roles, &field.id).is_empty()
    }

    /// The call a source makes on the list `field` it holds for the walk it
    /// returns: `walk()` for a list held to its law, which keeps the law, and
    /// `iter()` for any other; their `list_` forms on a profile's list (`owned`).
    fn walk_of(&self, field: &CodecField, owned: bool) -> &'static str {
        match (self.lawful(field), owned) {
            (true, true) => "list_walk()",
            (true, false) => "walk()",
            (false, true) => "list_iter()",
            (false, false) => "iter()",
        }
    }

    /// The law of each list held to one, by its name, and the types that read
    /// each input the entries of the list say off an entry (docs/adr/0065 §6
    /// R8): one for each list and input, over every form of the entry, through
    /// its source.
    fn law_definitions(&self) -> String {
        let mut out = String::new();
        let mut named: BTreeSet<&str> = BTreeSet::new();
        for law in &self.encode.roles.list_laws {
            let BindSite::List { field } = &law.binder.site else {
                continue;
            };
            if !named.insert(field) {
                continue;
            }
            let (Some(name), Some(definition)) = (
                law_type(&self.encode.roles, self.name(), field),
                law_definition(&self.encode.roles, self.name(), field),
            ) else {
                continue;
            };
            out.push_str(&format!(
                "/// The law the entries of `{field}` follow in the inputs they say, which\n\
                 /// the list holds them to (docs/adr/0065 §6 R8).\n\
                 #[allow(dead_code)]\n\
                 pub type {name} = {definition};\n\n"
            ));
            let list = self
                .m()
                .fields
                .iter()
                .find(|f| &f.id == field)
                .expect("a list law names a list of the codec");
            out.push_str(
                &super::rust_lawful_list_definition(
                    &self.encode.roles,
                    self.m(),
                    list,
                    self.input.imports,
                    self.l(),
                )
                .expect("the owned form resolved the list's entry")
                .expect("a list with a law has a type at a profile"),
            );
        }
        let mut keys: BTreeSet<String> = BTreeSet::new();
        for law in &self.encode.roles.list_laws {
            let BindSite::List { field } = &law.binder.site else {
                continue;
            };
            let child = self
                .child_of(&law.binder.alias)
                .expect("`check` found the codec a list holds");
            let says = says_type(self.name(), field, &law.binder.input);
            let given = match &law.against {
                InputValue::Carrier { carrier, flag } => format!("`{carrier}.{flag}`"),
                InputValue::Input { name } => format!("the input `{name}`"),
                InputValue::PreviousEntry { id } => {
                    format!("whether the entry before has the identifier 0x{id:X}")
                }
            };
            // An entry that says the input in some of its values only answers
            // `None` from the others, which disagrees with no state (R8b).
            let read = format!(
                "{}::input_{}(entry)",
                child.type_name,
                filters::to_snake_case(law.binder.input.clone())
            );
            let said = if self.child_says_input_partly(&law.binder.alias, &law.binder.input) {
                read
            } else {
                format!("Some({read})")
            };
            out.push_str(&format!(
                "/// The input `{input}` each entry of `{field}` says, which the list hands\n\
                 /// every entry as {given} and holds to its law (docs/adr/0065 §6 R8).\n\
                 #[allow(dead_code)]\n\
                 #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]\n\
                 pub struct {says};\n\n\
                 impl<E: {trait_path} + ?Sized> {RUNTIME_CODEC}::Says<E> for {says} {{\n\
                 \x20   fn says(entry: &E) -> Option<bool> {{\n\
                 \x20       {said}\n\
                 \x20   }}\n\
                 }}\n\n",
                input = law.binder.input,
                trait_path = child.trait_path,
            ));
            // One kind for each identifier the chain's binds wait for.
            if let InputValue::PreviousEntry { id } = &law.against {
                if keys.insert(key_type(self.name(), field, *id)) {
                    out.push_str(&self.law_key(field, &child.trait_path, *id));
                }
            }
        }
        out
    }

    /// The kind of entry an input a chain supplies from the entry before waits
    /// for (docs/adr/0065 §6 R8b): an entry whose identifier is `id`, read off
    /// every form of the entry through its source, as a gate's kind is (R6).
    fn law_key(&self, chain_id: &str, entry_trait: &str, id: u64) -> String {
        let chain = self
            .m()
            .fields
            .iter()
            .find(|f| f.id == chain_id)
            .expect("a list law names a chain of the codec");
        let key_ty = key_type(self.name(), chain_id, id);
        let test = format!("{} == {id}u64", self.entry_identifier(chain, "entry"));
        format!(
            "/// The kind of entry the entry after which `{chain_id}` supplies its input\n\
             /// set: an entry whose identifier is 0x{id:X} (docs/adr/0065 §6 R8b).\n\
             #[allow(dead_code)]\n\
             #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]\n\
             pub struct {key_ty};\n\n\
             impl<E: {entry_trait} + ?Sized> {RUNTIME_CODEC}::Key<E> for {key_ty} {{\n\
             \x20   fn matches(entry: &E) -> bool {{\n\
             \x20       {test}\n\
             \x20   }}\n\
             }}\n\n"
        )
    }

    /// The arm whose entry is printed ([`Plan::fixed_arm`]), by its place among
    /// [`Self::arms`], and the arm; `None` while the arm is read off the source.
    fn fixed(&self) -> Option<(usize, Arm)> {
        let index = self.fixed_arm.get()?;
        let arm = self
            .arms()
            .into_iter()
            .nth(index)
            .expect("the arm an entry writes is an arm of the variant");
        Some((index, arm))
    }

    /// `{Codec}EnvelopeForm`: the sealed trait of the fields of a form of a
    /// codec with a variant beside its arm (docs/adr/0171, docs/adr/0180 D5).
    fn envelope_trait(&self) -> String {
        format!("{}EnvelopeForm", self.name())
    }

    /// The trait that declares the accessors of the codec's fields, which a
    /// read of a field by the trait's path names: the envelope's
    /// ([`Self::envelope_trait`]) where the codec has a variant, whose form
    /// trait then declares the arm alone, and the form trait otherwise.
    fn fields_trait(&self) -> String {
        fields_trait_name(self.name(), self.m().variant.is_some())
    }

    /// The pattern that binds `_b` to the body of `arm` in the value of the
    /// variant.
    fn arm_pattern(&self, arm: &Arm) -> String {
        let enum_name = self.body_enum();
        if arm.value.is_some() {
            format!("{enum_name}::{}(_b)", arm.variant_name)
        } else {
            self.default_of(&enum_name, "body: _b, ..")
        }
    }

    /// The type of the default arm's value where it is a checked pair
    /// ([`held_default`]); `None` where it holds its tag beside its body.
    fn default_pair(&self) -> Option<String> {
        held_default(&self.encode).map(|_| default_arm_type(self.name()))
    }

    /// The default arm of the enum `enum_name` with the fields `fields`, a
    /// pattern or an expression: `Default { tag, body }`, or the pair holding
    /// them where the default arm's value is one, which this module may write.
    fn default_of(&self, enum_name: &str, fields: &str) -> String {
        match self.default_pair() {
            Some(pair) => format!("{enum_name}::Default({pair} {{ {fields} }})"),
            None => format!("{enum_name}::Default {{ {fields} }}"),
        }
    }

    /// The type of the alternative that holds an arm a build crosses
    /// (docs/adr/0072, amendment of 2026-12-15), its bytes lent for the
    /// lifetime `'life`; `None` where no build crosses an arm.
    fn crossed_lent(&self, life: &str) -> Option<String> {
        let crossing = self.input.crossing?;
        let tag = self.l().type_name(&self.tag_type()).to_string();
        Some(rust_crossed_lent(&tag, crossing, life))
    }

    /// The arm of a match on a value of the enum `enum_name` that binds `_c`
    /// to the crossed arm it holds and makes `expr` of it, a line; nothing
    /// where no build crosses an arm.
    fn crossed_arm(&self, enum_name: &str, expr: &str) -> String {
        if self.input.crossing.is_none() {
            return String::new();
        }
        format!("            {enum_name}::{RUST_CROSSED}(_c) => {expr},\n")
    }

    /// `input_{i}`: each flag-input the value says, read off a source
    /// (docs/adr/0065 §6 R4a). A parent derives a flag it binds to the input
    /// from it, and holds a value it hands the input from elsewhere to it.
    fn input_functions(&self) -> String {
        let mut out = String::new();
        for said in &self.encode.said {
            let input = said.input;
            let by = match &self.encode.roles.inputs[&input.name] {
                InputSource::Gate {
                    field,
                    when_clear: false,
                } => format!("set exactly when `{field}` is present"),
                InputSource::Gate {
                    field,
                    when_clear: true,
                } => format!("set exactly when `{field}` is absent"),
                InputSource::Forward { embed, input, .. } => {
                    format!("the input `{input}` that the body `{embed}` says")
                }
                InputSource::Group => {
                    format!(
                        "set exactly when the value holds the side of `{}` present while it holds",
                        input.name
                    )
                }
                InputSource::EveryArm { .. } => "the input the arm it holds says".to_string(),
                InputSource::SomeArms { .. } => {
                    "the input the arm it holds says, and `None` from an arm that does not read \
                     it"
                    .to_string()
                }
                InputSource::List { list, partly, .. } => {
                    let start = format!("the start of `{list}`, which every entry of it says");
                    if *partly && self.encode.roles.group_of(list).is_some() {
                        format!(
                            "{start}, read off the arm the value holds, and `None` where it holds \
                             an arm that does not hold the list, or none"
                        )
                    } else if *partly {
                        format!("{start}, and `None` while the list is absent")
                    } else {
                        start
                    }
                }
            };
            let answer = if self.encode.roles.says_input_partly(&input.name) {
                "Option<bool>"
            } else {
                "bool"
            };
            let expr = self.said_input(&input.name, "src");
            // A build that leaves out the one arm the input is set in says it
            // clear whatever the value holds (docs/adr/0201), and reads
            // nothing of `src`.
            let src = if expr.contains("src") { "src" } else { "_src" };
            out.push_str(&format!(
                "\x20   /// The flag-input `{name}` that `src` says: {by}.\n\
                 \x20   /// A parent hands the decode this bit and derives it from here for the\n\
                 \x20   /// encode.\n\
                 \x20   pub fn input_{snake}<S: {trait_name} + ?Sized>({src}: &S) -> {answer} {{\n\
                 \x20       {expr}\n\
                 \x20   }}\n\n",
                name = input.name,
                snake = Self::input_name(input),
                trait_name = self.trait_name,
            ));
        }
        out
    }

    /// Hold the input a held codec says to the value the parent hands it from
    /// elsewhere ([`crate::forge::codec_roles::InputCheck`]), in the prologue, so a refusal
    /// leaves the sink untouched.
    fn input_check(
        &self,
        check: &encode_plan::InputCheck<'_>,
        derived: &Derived,
        lines: &mut Vec<String>,
    ) {
        // The entry of an arm checks what that arm says and nothing of an arm
        // that holds no such input (docs/adr/0171).
        let unheld = matches!(
            (&check.site, self.fixed()),
            (CheckSite::Arm { arms: held }, Some((index, _))) if !held.contains(&index)
        );
        if unheld {
            return;
        }
        let child = self.child_of_plan(&check.codec);
        // Whether `entry` says the input otherwise than `value`. A value that says
        // nothing of it disagrees with nothing (docs/adr/0065 §6 R4e).
        let says_otherwise = |entry: &str, value: &str| {
            let read = format!(
                "{}::input_{}({entry})",
                child.type_name,
                filters::to_snake_case(check.input.clone())
            );
            if check.partly {
                format!("{read}.is_some_and(|_s| _s != {value})")
            } else {
                format!("{read} != {value}")
            }
        };
        let refuse = self.refuse(RefusalKind::PresentIfMismatch, &check.at);
        let handed = match &check.against {
            Against::Carrier { carrier, bit } => {
                format!(
                    "({} & 0x{:X}) != 0",
                    self.read(carrier, derived),
                    1u64 << bit
                )
            }
            Against::Input { name } => format!("{} != 0", filters::to_snake_case(name.clone())),
            Against::PreviousEntry { id } => {
                let CheckSite::List { list: chain } = &check.site else {
                    unreachable!("a chain supplies an input from the entry before");
                };
                let walk = [
                    format!("    if {} {{", says_otherwise("&_e", "_prev")),
                    format!("        return Err({refuse});"),
                    "    }".to_string(),
                    format!(
                        "    _prev = {} == {id}u64;",
                        self.entry_identifier(chain, "&_e")
                    ),
                    "}".to_string(),
                ];
                lines.push("{".to_string());
                lines.push("    let mut _prev: bool = false;".to_string());
                let read = self.read_src(chain);
                let entries = if self.read_optional(chain) {
                    format!("{read}.into_iter().flatten()")
                } else {
                    read
                };
                lines.push(format!("    for _e in {entries} {{"));
                lines.extend(walk.iter().map(|line| format!("    {line}")));
                lines.push("}".to_string());
                return;
            }
        };
        let differs = match &check.site {
            CheckSite::List { list } => {
                let read = self.read_src(list);
                let differs = says_otherwise("&_e", "_h");
                if self.read_optional(list) {
                    format!("{read}.is_some_and(|mut _l| _l.any(|_e| {differs}))")
                } else {
                    format!("{read}.any(|_e| {differs})")
                }
            }
            CheckSite::Embed { body } => {
                let read = self.read_src(body);
                if body.present_if.is_some() {
                    format!("{read}.is_some_and(|_b| {})", says_otherwise("_b", "_h"))
                } else {
                    says_otherwise(&read, "_h")
                }
            }
            CheckSite::Arm { .. } if self.fixed().is_some() => says_otherwise("body", "_h"),
            CheckSite::Arm { arms: held } => {
                let all = self.arms();
                let mut arms: Vec<String> = held
                    .iter()
                    .map(|&index| {
                        let arm = &all[index];
                        format!(
                            "{}{} => {},",
                            arm.cfg_prefix(),
                            self.arm_pattern(arm),
                            says_otherwise("_b", "_h")
                        )
                    })
                    .collect();
                arms.push("_ => false,".to_string());
                format!("match src.body() {{ {} }}", arms.join(" "))
            }
        };
        lines.push(format!(
            "{{\n    let _h: bool = {handed};\n    if {differs} {{\n        return Err({refuse});\n    }}\n}}"
        ));
    }

    /// Whether the import `alias` says its input `input` in some of its values
    /// only, so that reading it answers an `Option`.
    fn child_says_input_partly(&self, alias: &str, input: &str) -> bool {
        self.input
            .imports
            .iter()
            .any(|i| i.alias == alias && i.codec_partly_says_inputs.iter().any(|s| s == input))
    }

    /// The arguments a parent passes the codec `alias`, one for each flag-input
    /// it takes, in the order it declares them: the bits of the parent's own
    /// carrier that the import binds, or the parent's own input passed on.
    fn thread_args(&self, alias: &str, derived: &Derived) -> String {
        self.thread_args_supplying(alias, derived, &|_| None)
    }

    /// [`Self::thread_args`] for a caller that supplies some inputs itself: a
    /// chain passes the entry it writes an input of its own making, in place of
    /// the one the import binds.
    fn thread_args_supplying(
        &self,
        alias: &str,
        derived: &Derived,
        supplied: &dyn Fn(&str) -> Option<String>,
    ) -> String {
        self.thread_arg_list(alias, derived, supplied)
            .iter()
            .map(|arg| format!(", {arg}"))
            .collect()
    }

    /// The inputs [`Self::thread_args_supplying`] passes, one expression each,
    /// every one a `u8` as the import's writer takes it.
    fn thread_arg_list(
        &self,
        alias: &str,
        derived: &Derived,
        supplied: &dyn Fn(&str) -> Option<String>,
    ) -> Vec<String> {
        let Some(handed) = self.encode.handed.get(alias) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for handed in handed {
            if let Some(arg) = supplied(&handed.input) {
                out.push(arg);
                continue;
            }
            match &handed.from {
                // Nothing the parent binds: a caller supplies it, or no one does.
                None => continue,
                Some(HandedFrom::Carrier {
                    carrier,
                    bit,
                    width,
                }) => {
                    let mask = flag_bits(0, *width);
                    let read = self.read(carrier, derived);
                    let bits = format!("{} & 0x{mask:X}", shr(&read, *bit));
                    // The body takes a `u8`, and the carrier is read in its
                    // type, however few of its bits a frame holds.
                    if matches!(carrier.sce_type, SceType::Uint8) {
                        out.push(bits);
                    } else {
                        out.push(format!("({bits}) as u8"));
                    }
                }
                Some(HandedFrom::Input { name }) => {
                    out.push(filters::to_snake_case(name.clone()));
                }
            }
        }
        out
    }

    // ── gates that are checked ───────────────────────────────────────

    /// The test a gate states, over what the source presents and what the
    /// codec is passed: each clause reads a bit, and the clauses are joined
    /// as the author joined them.
    fn gate_test(&self, gate: &PresentIfPredicate, derived: &Derived) -> String {
        let bit = |read: String, mask: u64, negate: bool| {
            let op = if negate { "==" } else { "!=" };
            format!("({read} & 0x{mask:X}) {op} 0")
        };
        self.encode
            .clauses(gate)
            .iter()
            .map(|clause| match clause {
                // The chain holds an entry of the identifier, as the entries the
                // source lists say.
                Clause::Member {
                    chain,
                    id,
                    negate,
                    held,
                } => {
                    let has = self.chain_has(chain, *id, *held);
                    if *negate {
                        format!("!{has}")
                    } else {
                        has
                    }
                }
                Clause::Input { name, negate } => {
                    bit(filters::to_snake_case(name.clone()), 1, *negate)
                }
                Clause::Flag {
                    carrier,
                    bit: at,
                    negate,
                } => bit(self.read(carrier, derived), 1u64 << at, *negate),
            })
            .collect::<Vec<_>>()
            .join(" || ")
    }

    /// The identifier of the entry `entry` (an expression that is a reference
    /// to the entry's source) of the chain `chain`, as a `u64`: the flag or
    /// field the chain's `entry-id` names, read through the entry codec's trait,
    /// less the flags it leaves out.
    fn entry_identifier(&self, chain: &CodecField, entry: &str) -> String {
        let identifier = self
            .encode
            .entry_ids
            .get(&chain.id)
            .expect("a chain-membership clause names a chain that declares entry-id");
        let entry_trait = self
            .child(chain)
            .expect("a chain imports its entry codec")
            .fields_trait_path;
        let entry_codec = child_alias(chain)
            .and_then(|alias| self.input.imports.iter().find(|i| i.alias == alias))
            .expect("a chain imports its entry codec");
        let whole = |field: &str| {
            let of = entry_codec
                .codec_fields
                .iter()
                .find(|f| f.id == field)
                .expect("an entry is identified by a field of its codec");
            rust_widened(
                &format!("{entry_trait}::{}({entry})", self.l().codec_field_id(field)),
                rust_type(&of.sce_type),
                "u64",
            )
        };
        match identifier {
            // A flag of 64 bits is its carrier: a mask of every bit is what
            // clippy::identity_op refuses.
            EntryId::Flag {
                carrier,
                mask: u64::MAX,
                ..
            } => whole(carrier),
            EntryId::Flag { carrier, bit, mask } => {
                format!("({} & 0x{mask:X})", shr(&whole(carrier), *bit))
            }
            EntryId::Whole {
                field,
                mask: Some(mask),
            } => format!("({} & 0x{mask:X})", whole(field)),
            EntryId::Whole { field, mask: None } => whole(field),
        }
    }

    /// "The chain `chain` holds an entry of the kind `value`", where `held` is
    /// the group that holds its memberships and the member the kind is.
    fn chain_has(
        &self,
        chain: &CodecField,
        value: u64,
        held: Option<(usize, Option<usize>)>,
    ) -> String {
        // A chain whose memberships a group holds: the gate on one of the
        // group's kinds is the arm the value holds, and any other kind is
        // looked for in its walk (docs/adr/0065 §6 R6). A bare entry's chain is
        // walked as slots, whose named entry has the group's key; one with
        // content is walked as the chain it is, its entries read as any chain's.
        let membership = held.map(|(group, _)| &self.encode.groups()[group]);
        if let (Some(group), Some((_, Some(index)))) = (membership, held) {
            let held = format!("src.{}()", self.group_accessor(group));
            return self.gate_value(group, index, &held);
        }
        let found = if membership.is_some_and(GateGroup::member_is_bare) {
            format!(
                "match &_e {{ {RUNTIME_CODEC}::Slot::Entry(_n) => {} == {value}u64, {RUNTIME_CODEC}::Slot::Named => false }}",
                self.entry_identifier(chain, "_n")
            )
        } else {
            format!("{} == {value}u64", self.entry_identifier(chain, "&_e"))
        };
        let read = self.read_src(chain);
        let held = membership.is_some();
        // A chain that is gated off holds no entry, and one a group holds is
        // read from the arm, where it may be absent.
        if chain.present_if.is_some() || held {
            format!("{read}.is_some_and(|mut _l| _l.any(|_e| {found}))")
        } else {
            format!("{read}.any(|_e| {found})")
        }
    }

    /// Each gate the codec cannot derive the presence from, held to the source:
    /// the field is present exactly when the gate says, or the value is not one
    /// frame can carry. Made in the prologue, so nothing is written first.
    fn gate_checks(&self, derived: &Derived, lines: &mut Vec<String>) {
        for check in &self.encode.input_checks {
            self.input_check(check, derived, lines);
        }
        self.kept_checks(lines);
        for field in &self.encode.gate_checks {
            let Some(gate) = &field.present_if else {
                continue;
            };
            lines.push(format!(
                "if ({}) != {} {{\n    return Err({});\n}}",
                self.gate_test(gate, derived),
                self.presence_operand(field),
                self.refuse(RefusalKind::PresentIfMismatch, &field.id),
            ));
        }
    }

    /// Each 64-bit `quic-varint` of `program` whose value the source says,
    /// held to the sixty-two bits its encoding carries (docs/adr/0198 D5), where
    /// the write of it is made: the value it writes, under the guard it is
    /// written under. Made in the prologue, so nothing is written first.
    fn varint_checks(&self, program: &[Write<'_>], derived: &Derived, lines: &mut Vec<String>) {
        for write in program {
            let Write::Streamed { field, guard, .. } = write else {
                continue;
            };
            if !self
                .encode
                .totality
                .refuses(RefusalKind::VarintOutOfRange, &field.id)
            {
                continue;
            }
            let refuse = self.refuse(RefusalKind::VarintOutOfRange, &field.id);
            let past = |value: &str| format!("{value} > {RUNTIME_CODEC}::QUIC_VARINT_MAX");
            lines.push(match guard {
                Guard::Present => format!(
                    "if let Some(_v) = {} {{
    if {} {{
        return Err({refuse});
    }}
}}",
                    self.read_src(field),
                    past("_v")
                ),
                Guard::Gate => {
                    let gate = field.present_if.as_ref().expect("a gated field has a gate");
                    format!(
                        "if {} && {} {{
    return Err({refuse});
}}",
                        self.gate_test(gate, derived),
                        past(&self.carrier_read(field, derived))
                    )
                }
                Guard::Always => format!(
                    "if {} {{
    return Err({refuse});
}}",
                    past(&self.carrier_read(field, derived))
                ),
            });
        }
    }

    /// Each value `program` writes that the encode holds to what its field
    /// carries ([`EncodePlan::value_checks`]), before the first byte is written:
    /// a number outside its range, or a byte string of no byte that is not
    /// zero, is a value no frame of the codec holds, refused with the error the
    /// decode of such a frame gives, by the test that decode makes
    /// ([`rust_rule_broken`]). A field the value may not hold
    /// ([`Self::read_optional`]) is held where it does, and a number the value
    /// states where what the field measures is absent, where it is written. A
    /// flag set is held with the flags the encode derives folded in, which are
    /// of the bits the field has, and an enum by the number it stands for.
    fn value_checks(&self, program: &[Write<'_>], derived: &Derived, lines: &mut Vec<String>) {
        for check in &self.encode.value_checks {
            let field = check.field;
            let Some(guard) = written_when(program, &field.id) else {
                continue;
            };
            // A byte string is tested as the run of its bytes.
            let value = |v: &str| match check.rule {
                ValueRule::Range(_) => self.carrier(field, v),
                ValueRule::NonZero => format!("{v}.inner()"),
            };
            let test = |v: &str| {
                rust_rule_broken(&check.rule, check.number.as_ref(), &value(v))
                    .expect("a check holds a value to an end its type has values past")
            };
            // A field derived is read off its local, gated or not.
            let read = self.read(field, derived);
            let broken = match guard {
                Guard::Gate => {
                    let gate = field.present_if.as_ref().expect("a gated field has a gate");
                    format!("({}) && {}", self.gate_test(gate, derived), test(&read))
                }
                Guard::Always | Guard::Present if self.read_optional(field) => {
                    format!("{}.is_some_and(|_v| {})", self.read_src(field), test("_v"))
                }
                Guard::Always | Guard::Present => test(&read),
            };
            lines.push(format!(
                "if {broken} {{
    return Err({});
}}",
                self.refuse(check.kind(), &field.id)
            ));
        }
    }

    /// Each value a codec the value holds reads to the end of the frame with
    /// where another read follows it in the value, refused before the first
    /// byte is written ([`EncodePlan::end_checks`], docs/adr/0102, amendment
    /// of 2026-12-22): an entry of a list or a chain but its last, the last
    /// too where a read follows the list, and a body a read follows. Its
    /// decode would read the octets after it as its own.
    fn end_checks(&self, program: &[Write<'_>], derived: &Derived, lines: &mut Vec<String>) {
        for check in &self.encode.end_checks {
            let field = check.field;
            let child = self
                .child(field)
                .expect("`check` found the codec a list or a body holds");
            let refuse = self.refuse(RefusalKind::ReadToEndNotLast, &field.id);
            // What follows the element: nothing, a read every value holds, or
            // the gated fields after it where the value holds one.
            let follows = match &check.followed {
                Followed::Never => None,
                Followed::Always => Some(None),
                Followed::When(after) => Some(Some(
                    after
                        .iter()
                        .map(|later| self.end_presence(later, derived))
                        .collect::<Vec<_>>()
                        .join(" || "),
                )),
            };
            let reads = |entry: &str| format!("{}::reads_to_end({entry})", child.type_name);
            let optional = self.read_optional(field);
            let read = self.read_src(field);
            let held = if optional {
                "_x".to_string()
            } else {
                read.clone()
            };
            let refused = format!("    return Err({refuse});");
            let mut body: Vec<String> = Vec::new();
            if check.entries {
                let list = list_write_of(program, field);
                let entry = self.end_entry_reads(field, list, &reads);
                match &follows {
                    // Every entry is followed: by the next, or by what follows
                    // the list.
                    Some(None) => {
                        body.push(format!("if {}.any(|_e| {entry}) {{", end_walk(&held, list)));
                    }
                    follows => {
                        let followed = match follows {
                            Some(Some(after)) => format!("(_i + 1 < _n || {after})"),
                            _ => "_i + 1 < _n".to_string(),
                        };
                        body.push(format!("let _l = {held};"));
                        body.push("let _n = _l.len();".to_string());
                        body.push(format!(
                            "if {}.enumerate().any(|(_i, _e)| {followed} && {entry}) {{",
                            end_walk("_l", list)
                        ));
                    }
                }
            } else {
                let test = match &follows {
                    Some(Some(after)) => format!("({after}) && {}", reads(&held)),
                    _ => reads(&held),
                };
                body.push(format!("if {test} {{"));
            }
            body.push(refused);
            body.push("}".to_string());
            if optional {
                lines.push(format!("if let Some(_x) = {read} {{"));
                lines.extend(body.into_iter().map(|line| format!("    {line}")));
                lines.push("}".to_string());
            } else {
                lines.push("{".to_string());
                lines.extend(body.into_iter().map(|line| format!("    {line}")));
                lines.push("}".to_string());
            }
        }
    }

    /// Whether the value holds `field`, a gated field read after a body or a
    /// list that may read to the end ([`Self::end_checks`]): the presence the
    /// value presents, or the gate of a field the encode derives.
    fn end_presence(&self, field: &CodecField, derived: &Derived) -> String {
        if self.has_accessor(field) || self.encode.roles.group_of(&field.id).is_some() {
            self.presence_operand(field)
        } else {
            let gate = field
                .present_if
                .as_ref()
                .expect("what follows a read to the end in some values is gated");
            format!("({})", self.gate_test(gate, derived))
        }
    }

    /// Whether the entry `_e` of the list `field` reads to the end of the
    /// frame, `reads` the test of a value of its codec: a slot of a chain
    /// walked as slots is the entry it holds, or the named one.
    fn end_entry_reads(
        &self,
        field: &CodecField,
        list: &ListWrite,
        reads: &dyn Fn(&str) -> String,
    ) -> String {
        match list.slots {
            Some(key) => format!(
                "match _e {{ {RUNTIME_CODEC}::Slot::Entry(_s) => {}, {RUNTIME_CODEC}::Slot::Named => {} }}",
                reads("&_s"),
                reads(&format!("&{}::named()", key_type(self.name(), &field.id, key)))
            ),
            None => reads("&_e"),
        }
    }

    /// [`Self::end_function`] after the functions before it, apart from them
    /// by a blank line; nothing where it is nothing.
    fn end_functions(&self) -> String {
        let end = self.end_function();
        if end.is_empty() {
            end
        } else {
            format!("\n{end}")
        }
    }

    /// `reads_to_end`, where some value of the codec reads to the end of its
    /// frame ([`EncodePlan::last_reads`], docs/adr/0102, amendment of
    /// 2026-12-22): a parent that holds a value of the codec before another
    /// read refuses it where it does. The value does where a read of it that
    /// may is there and does; nothing else is tested, as the read after such
    /// a read is never there in a value the encode writes. Nothing for a
    /// codec no value of which reads to the end.
    fn end_function(&self) -> String {
        if self.encode.last_reads.is_empty() {
            return String::new();
        }
        let form = &self.trait_name;
        let mut lines: Vec<String> = Vec::new();
        let grouped = self.encode.last_reads.iter().any(|step| match step {
            EndStep::Field { field, .. } => self.encode.roles.group_of(&field.id).is_some(),
            EndStep::Variant { .. } => false,
        });
        if grouped {
            self.group_bindings(&mut lines);
        }
        let tests: Vec<String> = self
            .encode
            .last_reads
            .iter()
            .map(|step| match step {
                EndStep::Field { field, read } => self.end_step(field, read),
                EndStep::Variant { reading } => self.end_variant(reading),
            })
            .collect();
        lines.push(tests.join("\n    || "));
        let body = indent(&lines, 8);
        format!(
            "\x20   /// Whether the frame [`Self::encode_form`] writes for `src` ends with a\n\
             \x20   /// read to the end of the frame, which a codec that holds the value\n\
             \x20   /// before another read refuses (docs/adr/0102, amendment of\n\
             \x20   /// 2026-12-22).\n\
             \x20   #[allow(unused_variables)]\n\
             \x20   pub fn reads_to_end<S: {form} + ?Sized>(src: &S) -> bool {{\n\
             {body}\
             \x20   }}\n"
        )
    }

    /// The test that the step `field`, read as `read` says, is there and
    /// reads to the end of the frame ([`Self::end_function`]).
    fn end_step(&self, field: &CodecField, read: &EndRead) -> String {
        let value = self.read_src(field);
        let optional = self.read_optional(field);
        let held = if optional {
            "_x".to_string()
        } else {
            value.clone()
        };
        let test = match read {
            EndRead::Never => return "false".to_string(),
            EndRead::Itself if optional => return format!("{value}.is_some()"),
            EndRead::Itself => return "true".to_string(),
            EndRead::Body(alias) => {
                let child = self
                    .child_of(alias)
                    .expect("`check` found the codec a body holds");
                format!("{}::reads_to_end({held})", child.type_name)
            }
            EndRead::LastEntry(alias) => {
                let child = self
                    .child_of(alias)
                    .expect("`check` found the codec a list holds");
                let list = list_write_of(&self.encode.program, field);
                let reads = |entry: &str| format!("{}::reads_to_end({entry})", child.type_name);
                format!(
                    "{}.fold(false, |_, _e| {})",
                    end_walk(&held, list),
                    self.end_entry_reads(field, list, &reads)
                )
            }
        };
        if optional {
            format!("match {value} {{ Some(_x) => {test}, None => false }}")
        } else {
            test
        }
    }

    /// The test that the arm of the variant the value holds reads to the end
    /// of the frame: the body of an arm of a codec in `reading`, by import
    /// alias, does where its own test says; any other arm, and an arm the build
    /// crossed, does not ([`Self::end_function`]).
    fn end_variant(&self, reading: &[String]) -> String {
        let mut arms = vec!["match src.body() {".to_string()];
        for arm in self.arms() {
            if let Some(feature) = &arm.feature {
                arms.push(format!("    {}", rust_feature_cfg(feature)));
            }
            let test = if reading.contains(&arm.held) {
                format!("{}::reads_to_end(_b)", arm.child.type_name)
            } else {
                "false".to_string()
            };
            arms.push(format!("    {} => {test},", self.arm_pattern(&arm)));
        }
        if self.input.crossing.is_some() {
            arms.push(format!(
                "    {}::{RUST_CROSSED}(_c) => false,",
                self.body_enum()
            ));
        }
        arms.push("}".to_string());
        arms.join("\n")
    }

    fn m(&self) -> &CodecModel {
        self.input.m
    }

    /// Whether the codec's writer reads a consumer's value where it lies
    /// (docs/adr/0232, D2 to D4): its form trait is then the source trait a
    /// consumer's type implements, unsealed, and no form is read into the
    /// parts before it is written. It is every codec the build prints
    /// (docs/adr/0171, amendment of 2026-12-17); a codec the build reads by its
    /// table is written from the layout of its own forms, which a consumer's
    /// type does not state, and a codec that states `sce:source="in-place"`
    /// is never one (`rust_table::lower`).
    fn in_place(&self) -> bool {
        !self.input.table_route
    }

    /// [`form_marker`] of `ty` under `generics`, where the codec's form
    /// trait is sealed; nothing where a consumer's type implements it
    /// (docs/adr/0232), whose forms need no mark.
    fn marked(&self, generics: &str, ty: &str) -> String {
        if self.in_place() {
            String::new()
        } else {
            form_marker(generics, ty)
        }
    }

    fn l(&self) -> &LangCtx {
        self.input.l
    }

    fn name(&self) -> &str {
        self.input.struct_name
    }

    fn lt(&self) -> &str {
        self.input.struct_lifetime
    }

    /// The accessor a field is read through.
    fn accessor(&self, field: &CodecField) -> String {
        self.l().codec_field_id(&field.id)
    }

    /// What the encode reads `field` as: the source's accessor, or, for an
    /// element of a group (docs/adr/0065 §6 R4b), the local the encode bound
    /// it to from the group, which is `None` on the side the value does not
    /// hold. A list is an iterator, so each read takes a copy of it.
    fn read_src(&self, field: &CodecField) -> String {
        if self.encode.roles.group_of(&field.id).is_some() {
            let local = self.member_local(field);
            if field.is_repeat() || field.is_tlv_chain() {
                format!("{local}.clone()")
            } else {
                local
            }
        } else {
            self.source_read(field)
        }
    }

    /// The read of `field`, a field the source presents by an accessor of its
    /// own: the accessor, or, while the writes before a variant's body are
    /// printed apart, the parameter that holds what it returned (docs/adr/0126).
    /// A list is an iterator, so each read of the parameter takes a copy of it,
    /// as each call of the accessor makes a new one.
    fn source_read(&self, field: &CodecField) -> String {
        let accessor = self.accessor(field);
        let mut reads = self.envelope_reads.borrow_mut();
        let Some(reads) = reads.as_mut() else {
            return format!("src.{accessor}()");
        };
        let param = if self.positional.get() {
            positional_param(self.place(field))
        } else {
            envelope_param(&accessor)
        };
        reads.insert(accessor);
        if field.is_repeat() || field.is_tlv_chain() {
            format!("{param}.clone()")
        } else {
            param
        }
    }

    /// The identities the chain `chain` writes from fields of their own
    /// ([`KeptWrite`]), in the order the encode writes them.
    fn kept_of<'k>(&'k self, chain: &'k CodecField) -> impl Iterator<Item = &'k KeptWrite> + 'k {
        self.kept.iter().filter(move |kept| kept.chain == chain.id)
    }

    /// The read of the field `kept` is written from: its accessor, or, while
    /// the writes before a variant's body are printed apart, the parameter
    /// that holds what it returned (docs/adr/0126), as [`Self::source_read`]
    /// reads a field.
    fn kept_read(&self, kept: &KeptWrite) -> String {
        let mut reads = self.envelope_reads.borrow_mut();
        let Some(reads) = reads.as_mut() else {
            return format!("src.{}()", kept.member);
        };
        reads.insert(kept.member.clone());
        envelope_param(&kept.member)
    }

    /// The type the accessor of the field `kept` is written from returns: its
    /// body by reference, or none.
    fn kept_accessor_type(&self, kept: &KeptWrite) -> String {
        format!(
            "Option<&impl {}>",
            self.child_of_plan(&kept.alias).trait_path
        )
    }

    /// The impls of the accessors of the fields identities are written from
    /// (docs/adr/0180, amendment of 2026-12-18), each read by `read`.
    fn kept_items(&self, read: impl Fn(&KeptWrite) -> String) -> String {
        self.kept
            .iter()
            .map(|kept| {
                format!(
                    "    fn {member}(&self) -> {ty} {{\n        {read}\n    }}\n",
                    member = kept.member,
                    ty = self.kept_accessor_type(kept),
                    read = read(kept),
                )
            })
            .collect()
    }

    /// The declarations of [`Self::kept_items`] in the form trait.
    fn kept_declarations(&self) -> String {
        self.kept
            .iter()
            .map(|kept| {
                format!(
                    "    /// The entry of the identity `{identity}` of the chain `{chain}`, written\n\
                     \x20   /// before its list from a field of its own (docs/adr/0180, amendment\n\
                     \x20   /// of 2026-12-18): its body, or none.\n\
                     \x20   fn {member}(&self) -> {ty};\n",
                    identity = kept.identity,
                    chain = kept.chain,
                    member = kept.member,
                    ty = self.kept_accessor_type(kept),
                )
            })
            .collect()
    }

    /// Whether the value holds `field`: a chain that writes identities from
    /// fields of their own is there where its list or one of them holds an
    /// entry (docs/adr/0180, amendment of 2026-12-18).
    fn presence(&self, field: &CodecField) -> String {
        self.presence_terms(field).join(" || ")
    }

    /// [`Self::presence`] as the operand of an operator: in parentheses where
    /// it is a disjunction.
    fn presence_operand(&self, field: &CodecField) -> String {
        let terms = self.presence_terms(field);
        match terms.as_slice() {
            [one] => one.clone(),
            _ => format!("({})", terms.join(" || ")),
        }
    }

    /// The tests [`Self::presence`] joins: the read of `field`, then each
    /// field an identity the chain `field` keeps is written from.
    fn presence_terms(&self, field: &CodecField) -> Vec<String> {
        let mut terms = vec![format!("{}.is_some()", self.read_src(field))];
        terms.extend(
            self.kept_of(field)
                .map(|kept| format!("{}.is_some()", self.kept_read(kept))),
        );
        terms
    }

    /// Whether the encode reads `field` as an `Option` ([`Self::read_src`]):
    /// a gate decides it, or a group holds it, whose binding is `None` on an
    /// arm that does not hold it, whether or not the field is gated itself. A
    /// list always there that shares its count with a list a gate decides is
    /// such a member (docs/adr/0065 §6 R5): every arm holds it, and it is
    /// still read off the arm the value holds.
    fn read_optional(&self, field: &CodecField) -> bool {
        field.present_if.is_some() || self.encode.roles.group_of(&field.id).is_some()
    }

    /// The local a group's element is bound to in the encode.
    fn member_local(&self, field: &CodecField) -> String {
        format!("_m_{}", self.accessor(field))
    }

    /// The accessor and the field a form holds a group under.
    fn group_accessor(&self, group: &GateGroup) -> String {
        group_accessor(group)
    }

    fn group_type(&self, group: &GateGroup) -> String {
        group_type(self.name(), group)
    }

    /// The path an arm of a group is built and matched by: the enum's variant,
    /// or the struct of a group of one arm.
    fn arm_path(&self, group: &GateGroup, arm: &GroupArm) -> String {
        let ty = self.group_type(group);
        if group.is_sum() {
            format!("{ty}::{}", group_arm_name(group, arm))
        } else {
            ty
        }
    }

    /// `pattern` as what a form holds: inside `Some` for a group a value may
    /// hold no arm of.
    fn held(group: &GateGroup, pattern: &str) -> String {
        if group.absent.is_some() {
            format!("Some({pattern})")
        } else {
            pattern.to_string()
        }
    }

    fn group_fields<'s>(&'s self, ids: &'s [String]) -> impl Iterator<Item = &'s CodecField> {
        ids.iter()
            .filter_map(|id| self.m().fields.iter().find(|f| &f.id == id))
    }

    /// The list `field` shares its count with in `arm`, when the arm holds the
    /// two as one (docs/adr/0065 §6 R5).
    fn second_of<'s>(
        &'s self,
        group: &GateGroup,
        arm: &GroupArm,
        field: &CodecField,
    ) -> Option<&'s CodecField> {
        let second = group.second_of(arm, &field.id)?;
        self.m().fields.iter().find(|f| f.id == second)
    }

    /// The elements of `arm` as a form holds them: its fields, less a list held
    /// with the list it shares its count with.
    fn arm_held<'s>(
        &'s self,
        group: &'s GateGroup,
        arm: &'s GroupArm,
    ) -> impl Iterator<Item = &'s CodecField> {
        self.group_fields(&arm.fields)
            .filter(|f| !group.is_second_in(arm, &f.id))
    }

    /// The name `field`, an element of `arm` ([`Self::arm_held`]), goes by there.
    fn held_name(&self, group: &GateGroup, arm: &GroupArm, field: &CodecField) -> String {
        match self.second_of(group, arm, field) {
            Some(second) => aligned_name(&self.accessor(field), &self.accessor(second)),
            None => self.accessor(field),
        }
    }

    /// The group's elements, each once.
    fn group_members(&self, group: &GateGroup) -> Vec<&CodecField> {
        group
            .fields()
            .into_iter()
            .filter_map(|id| self.m().fields.iter().find(|f| f.id == id))
            .collect()
    }

    /// The value of the gate `index` of `group` while the value holds what
    /// `held` (an expression of what the source presents of the group) holds:
    /// the value the arm gives it, or the one it has with no arm.
    fn gate_value(&self, group: &GateGroup, index: usize, held: &str) -> String {
        let absent = group.absent.as_ref().map(|a| a[index]);
        let arms_with = |value: bool| -> Vec<&GroupArm> {
            group
                .arms
                .iter()
                .filter(|a| a.values[index] == value)
                .collect()
        };
        let pattern = |arms: &[&GroupArm]| {
            arms.iter()
                .map(|a| format!("{} {{ .. }}", self.arm_path(group, a)))
                .collect::<Vec<_>>()
                .join(" | ")
        };
        // Name the arms the gate holds in, or, where it holds with no arm too,
        // the ones it does not.
        let (arms, negate) = if absent == Some(true) {
            (arms_with(false), true)
        } else {
            (arms_with(true), false)
        };
        if arms.is_empty() {
            return negate.to_string();
        }
        let test = match (group.is_sum(), group.absent.is_some()) {
            (true, true) => format!("matches!({held}, Some({}))", pattern(&arms)),
            (true, false) => format!("matches!({held}, {})", pattern(&arms)),
            // A group of one arm, which the value holds or not.
            (false, _) if negate => return format!("{held}.is_none()"),
            (false, _) => return format!("{held}.is_some()"),
        };
        if negate {
            format!("!{test}")
        } else {
            test
        }
    }

    fn member_varies(field: &CodecField) -> bool {
        member_varies(field)
    }

    /// The type parameter of a group that is `field`'s type.
    fn member_param(field: &CodecField) -> String {
        filters::to_pascal_case(field.id.clone())
    }

    /// `group_type` with each varying element's type as `ty` says it, the
    /// group held in one form.
    fn group_type_in(&self, group: &GateGroup, ty: &dyn Fn(&CodecField) -> String) -> String {
        let args: Vec<String> = self
            .group_members(group)
            .into_iter()
            .filter(|f| Self::member_varies(f))
            .map(ty)
            .collect();
        if args.is_empty() {
            self.group_type(group)
        } else {
            format!("{}<{}>", self.group_type(group), args.join(", "))
        }
    }

    /// `group_type_in` wrapped as a form holds it: as it is, or as an `Option`
    /// for a group a value may hold no arm of.
    fn group_held_in(&self, group: &GateGroup, ty: &dyn Fn(&CodecField) -> String) -> String {
        let inner = self.group_type_in(group, ty);
        if group.absent.is_some() {
            format!("Option<{inner}>")
        } else {
            inner
        }
    }

    /// `group_held_in` with a group whose elements vary named once for the
    /// form `form` holds it in, `{Group}{form}`, as the owned form is named
    /// `{Group}Owned<S>`: the form's field reads as one type and not as the
    /// whole instantiation (`clippy::type_complexity`). The definition of the
    /// name, if the group has one, and the type the form's field holds.
    fn group_named_in(
        &self,
        group: &GateGroup,
        form: &str,
        ty: &dyn Fn(&CodecField) -> String,
    ) -> (Option<String>, String) {
        let args: Vec<String> = self
            .group_members(group)
            .into_iter()
            .filter(|f| Self::member_varies(f))
            .map(ty)
            .collect();
        if args.is_empty() {
            return (None, self.group_held_in(group, ty));
        }
        let group_ty = self.group_type(group);
        let alias = format!("{group_ty}{form}");
        let lt = if args.iter().any(|a| a.contains("'a")) {
            "<'a>"
        } else {
            ""
        };
        let definition = format!(
            "/// The group `{group_ty}` as `{name}{form}` holds it.\n\
             #[allow(dead_code)]\n\
             pub type {alias}{lt} = {group_ty}<{}>;\n\n",
            args.join(", "),
            name = self.name(),
        );
        let named = format!("{alias}{lt}");
        let held = if group.absent.is_some() {
            format!("Option<{named}>")
        } else {
            named
        };
        (Some(definition), held)
    }

    /// The type of an element of a group while it is there: what the source
    /// presents (`value_type`), a stated length as its number.
    fn member_value_type(&self, field: &CodecField) -> String {
        self.value_type(field)
    }

    /// The definition of each group's type.
    fn group_definitions(&self) -> String {
        let mut out = String::new();
        for group in &self.encode.roles.groups {
            let members: Vec<&CodecField> = self.group_members(group);
            let params: Vec<String> = members
                .iter()
                .filter(|f| Self::member_varies(f))
                .map(|f| Self::member_param(f))
                .collect();
            let generics = if params.is_empty() {
                String::new()
            } else {
                format!("<{}>", params.join(", "))
            };
            // The chain of the memberships is the one list in every arm, refined
            // as the arm says (docs/adr/0065 §6 R6a).
            let member_ty = |f: &CodecField, arm: &GroupArm| {
                if holds_chain(group, f) {
                    chain_arm_type(
                        self.name(),
                        &self.m().fields,
                        group,
                        f,
                        arm,
                        &Self::member_param(f),
                    )
                } else if Self::member_varies(f) {
                    Self::member_param(f)
                } else {
                    self.l().type_name(&f.sce_type).to_string()
                }
            };
            let fields_of = |arm: &GroupArm, indent: &str| -> String {
                self.arm_held(group, arm)
                    .map(|f| {
                        // Two lists of one count are one element of the arm
                        // (docs/adr/0065 §6 R5).
                        let (what, ty) = match self.second_of(group, arm, f) {
                            Some(second) => (
                                format!("`{}` and `{}` lists, of one count", f.id, second.id),
                                format!(
                                    "{RUNTIME_CODEC}::Aligned<{}, {}>",
                                    member_ty(f, arm),
                                    member_ty(second, arm)
                                ),
                            ),
                            None => (format!("`{}` field", f.id), member_ty(f, arm)),
                        };
                        format!(
                            "{indent}/// The {what}.\n{indent}{vis}{acc}: {ty},\n",
                            vis = if indent.len() == 4 { "pub " } else { "" },
                            acc = self.held_name(group, arm, f),
                        )
                    })
                    .collect()
            };
            let name = self.group_type(group);
            let gates = group
                .gates
                .iter()
                .map(|g| format!("`{g}`"))
                .collect::<Vec<_>>()
                .join(", ");
            let none = match &group.absent {
                Some(values) => format!(
                    " A value holds no arm while {}.",
                    arm_condition(group, values)
                ),
                None => String::new(),
            };
            if group.is_sum() {
                let mut arms = String::new();
                for arm in &group.arms {
                    arms.push_str(&format!(
                        "    /// While {}.\n    {} {{\n{}    }},\n",
                        arm_condition(group, &arm.values),
                        group_arm_name(group, arm),
                        fields_of(arm, "        "),
                    ));
                }
                out.push_str(&format!(
                    "/// The fields {gates} decide (docs/adr/0065 §6 R4b, R4c): a value holds the\n\
                     /// ones of one arm, and `{codec}` derives the gates from which.{none}\n\
                     #[allow(dead_code)]\n\
                     #[derive(Debug, Clone, Copy, PartialEq)]\n\
                     pub enum {name}{generics} {{\n{arms}}}\n\n",
                    codec = self.name(),
                ));
                // A form holds a group a value always holds an arm of as it is,
                // and starts it at the arm where every gate is clear.
                let always_present_chain = group
                    .chain()
                    .and_then(|chain| self.m().fields.iter().find(|f| f.id == chain))
                    .filter(|chain| chain.present_if.is_none());
                if group.absent.is_none() {
                    out.push_str(&match always_present_chain {
                        // A chain that is always present holds one entry or
                        // more, and its default the default entries, whose
                        // kinds say the arm (docs/adr/0065 §6 R6b).
                        Some(chain) if !group.member_is_bare() => {
                            self.chain_default(group, chain, &name, &generics, &params)
                        }
                        // The one gate on a bare entry starts where it holds,
                        // with the named entry alone (R6a).
                        Some(chain) => self.arm_default(
                            group,
                            &group.arms[0],
                            &name,
                            &generics,
                            &params,
                            Some(chain),
                        ),
                        None => self.arm_default(
                            group,
                            group
                                .arms
                                .iter()
                                .find(|a| a.values.iter().all(|v| !v))
                                .unwrap_or(&group.arms[0]),
                            &name,
                            &generics,
                            &params,
                            None,
                        ),
                    });
                }
                if let Some(chain) = group.chain() {
                    for (_, key) in group.members() {
                        out.push_str(&self.membership_key(group, chain, key));
                    }
                }
            } else {
                let arm = &group.arms[0];
                out.push_str(&format!(
                    "/// The fields {gates} decide (docs/adr/0065 §6 R4b), present together\n\
                     /// while {condition}: a value holds all of them or none, and `{codec}`\n\
                     /// derives the gate from which.\n\
                     #[allow(dead_code)]\n\
                     #[derive(Debug, Clone, Copy, PartialEq)]\n\
                     pub struct {name}{generics} {{\n{fields}}}\n\n",
                    condition = arm_condition(group, &arm.values),
                    codec = self.name(),
                    fields = fields_of(arm, "    "),
                ));
            }
        }
        out
    }

    /// The `Default` of the group `group`, the type `name` with `generics`
    /// (the parameters `params`): the arm `arm`, each field at its type's
    /// default. `bare_chain` is the chain the one gate on a bare entry holds
    /// where it holds, whose default is the named entry alone (docs/adr/0065 §6
    /// R6a).
    fn arm_default(
        &self,
        group: &GateGroup,
        arm: &GroupArm,
        name: &str,
        generics: &str,
        params: &[String],
        bare_chain: Option<&CodecField>,
    ) -> String {
        let default_params = params
            .iter()
            .map(|p| match bare_chain {
                Some(chain) if *p == Self::member_param(chain) => {
                    format!("{p}: Default + {RUNTIME_CODEC}::Entries")
                }
                _ => format!("{p}: Default"),
            })
            .collect::<Vec<_>>()
            .join(", ");
        let default_fields: String = self
            .arm_held(group, arm)
            .map(|f| format!("{}: Default::default(), ", self.held_name(group, arm, f)))
            .collect();
        format!(
            "impl{default_generics} Default for {name}{generics} {{\n\
             \x20   /// The arm held while {condition}, each field at its type's default.\n\
             \x20   fn default() -> Self {{\n\
             \x20       Self::{arm_name} {{ {default_fields}}}\n\
             \x20   }}\n\
             }}\n\n",
            default_generics = if params.is_empty() {
                String::new()
            } else {
                format!("<{default_params}>")
            },
            condition = arm_condition(group, &arm.values),
            arm_name = group_arm_name(group, arm),
        )
    }

    /// The `Default` of the group `group` of the memberships of `chain`, which
    /// is always present (docs/adr/0065 §6 R6b), the type `name` with
    /// `generics` (the parameters `params`): the chain's own default, one entry
    /// or more, in the arm its entries' kinds select among those where every
    /// other gate is clear, each field at its type's default. The kinds of the
    /// default entries are the entry codec's to say (a variant's default arm
    /// can set the identifier), so they are asked of the entries as a decode
    /// asks them, and the arm found is the one whose refinement they satisfy.
    fn chain_default(
        &self,
        group: &GateGroup,
        chain: &CodecField,
        name: &str,
        generics: &str,
        params: &[String],
    ) -> String {
        let list = Self::member_param(chain);
        let bounded = format!(
            "{RUNTIME_CODEC}::Bounded<{list}, {}>",
            super::rust_list_bound_args(chain, &self.m().fields)
        );
        let keys: Vec<String> = group
            .members()
            .map(|(_, key)| key_type(self.name(), &chain.id, key))
            .collect();
        let default_params = params
            .iter()
            .map(|p| {
                if *p == list {
                    p.clone()
                } else {
                    format!("{p}: Default")
                }
            })
            .collect::<Vec<_>>()
            .join(", ");
        let of_kinds: String = keys
            .iter()
            .map(|k| format!(" + {RUNTIME_CODEC}::OfKind<{k}>"))
            .collect();
        let tests = keys
            .iter()
            .map(|k| {
                format!("<{list} as {RUNTIME_CODEC}::OfKind<{k}>>::first_of_kind(&_list).is_some()")
            })
            .collect::<Vec<_>>()
            .join(", ");
        let others_clear = |arm: &&GroupArm| {
            group
                .gates
                .iter()
                .zip(&arm.values)
                .all(|(gate, value)| matches!(gate, GateVar::Member { .. }) || !value)
        };
        let cases: String = group
            .arms
            .iter()
            .filter(others_clear)
            .map(|arm| {
                let values = group
                    .members()
                    .map(|(index, _)| arm.values[index].to_string())
                    .collect::<Vec<_>>()
                    .join(", ");
                let fields = self
                    .group_fields(&arm.fields)
                    .map(|f| {
                        if holds_chain(group, f) {
                            format!(
                                "{}: {RUNTIME_CODEC}::Chain::new(_list).expect(\"the default entries are of the kinds found\")",
                                self.accessor(f)
                            )
                        } else {
                            format!("{}: Default::default()", self.accessor(f))
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                format!(
                    "            ({values},) => Self::{} {{ {fields} }},\n",
                    group_arm_name(group, arm)
                )
            })
            .collect();
        format!(
            "impl<{default_params}> Default for {name}{generics}\n\
             where\n\
             \x20   {bounded}: Default,\n\
             \x20   {list}: {RUNTIME_CODEC}::Entries{of_kinds},\n\
             {{\n\
             \x20   /// The chain's default, in the arm its entries' kinds select with every\n\
             \x20   /// other gate clear, each field at its type's default.\n\
             \x20   fn default() -> Self {{\n\
             \x20       let _list = <{bounded} as Default>::default().into_inner();\n\
             \x20       match ({tests},) {{\n{cases}        }}\n\
             \x20   }}\n\
             }}\n\n"
        )
    }

    /// The type that names the kind of entry the membership `group` of the
    /// chain `chain_id` asks for (`key`), with the entry of the kind, whose
    /// identifier is all of its value (docs/adr/0065 §6 R6a): the kind is read
    /// off every form of the entry through its source, as a gate reads it, and
    /// the entry is the decoded entry that holds the identifier and the arm it
    /// selects, which presents nothing.
    fn membership_key(&self, group: &GateGroup, chain_id: &str, key: u64) -> String {
        if !group.member_is_bare() {
            return self.membership_kind(group, chain_id, key);
        }
        let chain = self
            .m()
            .fields
            .iter()
            .find(|f| f.id == chain_id)
            .expect("a membership names a chain of the codec");
        let import = self
            .input
            .imports
            .iter()
            .find(|i| Some(i.alias.as_str()) == child_alias(chain))
            .expect("a chain imports its entry codec");
        let key_ty = key_type(self.name(), chain_id, key);
        let entry_ty = format!("{}::{}", import.module, import.type_name);
        let lifetime = if import.codec_is_borrowed {
            "<'static>"
        } else {
            ""
        };
        // A bare entry is its carrier and, where it has one, the arm of its
        // variant the identifier's tag bits select (`named_entry_is_bare`).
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
                format!(
                    ", body: {}::{}Variant::{}(Default::default())",
                    import.module,
                    import.type_name,
                    variant_arm_name(Some(arm.body_alias.as_str()))
                )
            }
        };
        format!(
            "{}#[allow(dead_code)]\n\
             impl {key_ty} {{\n\
             \x20   /// The entry of the kind: its identifier, and nothing else to say.\n\
             \x20   pub fn named() -> {entry_ty}{lifetime} {{\n\
             \x20       {entry_ty} {{ {carrier}: 0x{key:X}{body} }}\n\
             \x20   }}\n\
             }}\n\n",
            self.membership_kind(group, chain_id, key),
            carrier = self.l().codec_field_id(&carrier.id),
        )
    }

    /// The type that names the kind of entry the membership `group` of the
    /// chain `chain_id` asks for (`key`), read off every form of the entry
    /// through its source as a gate reads it (docs/adr/0065 §6 R6).
    fn membership_kind(&self, group: &GateGroup, chain_id: &str, key: u64) -> String {
        let chain = self
            .m()
            .fields
            .iter()
            .find(|f| f.id == chain_id)
            .expect("a membership names a chain of the codec");
        let import = self
            .input
            .imports
            .iter()
            .find(|i| Some(i.alias.as_str()) == child_alias(chain))
            .expect("a chain imports its entry codec");
        let key_ty = key_type(self.name(), chain_id, key);
        let entry_trait = format!("{}::{}Form", import.module, import.type_name);
        let test = format!("{} == {key}u64", self.entry_identifier(chain, "entry"));
        // The kind's place among the kinds a view's scan of the chain notes
        // (docs/adr/0180, D6), the order its gates' locals are read in.
        let noted = chain_has_values(&self.m().fields, chain_id)
            .iter()
            .position(|value| *value == key)
            .expect("a membership's kind is one a gate on its chain asks for");
        let what = if group.member_is_bare() {
            "which is all of its value (docs/adr/0065 §6 R6a)"
        } else {
            "which a value holds where it stands (docs/adr/0065 §6 R6b)"
        };
        format!(
            "/// The kind of entry `{chain_id}.has(0x{key:X})` names: an entry whose identifier is\n\
             /// 0x{key:X}, {what}.\n\
             #[allow(dead_code)]\n\
             #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]\n\
             pub struct {key_ty};\n\n\
             impl<E: {entry_trait}> {RUNTIME_CODEC}::Key<E> for {key_ty} {{\n\
             \x20   fn matches(entry: &E) -> bool {{\n\
             \x20       {test}\n\
             \x20   }}\n\
             }}\n\n\
             impl {RUNTIME_CODEC}::NotedKey for {key_ty} {{\n\
             \x20   const AT: usize = {noted};\n\
             }}\n\n"
        )
    }

    /// How the form `form` (`None` for the parts) reads the chain of the group
    /// `group` of its memberships in `arm`, `r` being a reference to it: the
    /// refined chain as its walk, the refinement kept (docs/adr/0065 §6 R6a).
    fn chain_member_read(
        &self,
        form: Option<Form>,
        group: &GateGroup,
        field: &CodecField,
        arm: &GroupArm,
        r: &str,
    ) -> String {
        let walk = if form == Some(Form::Owned) {
            "list_iter()"
        } else {
            "iter()"
        };
        if !chain_optional_in(group, field, arm) {
            format!("{r}.{walk}")
        } else {
            format!("{r}.as_ref().map(|_e| _e.{walk})")
        }
    }

    /// How the form `form` (`None` for the parts) reads an element of a group
    /// it holds, `r` being a reference to the element, as the source presents
    /// it: a list's entries with their count, a body lent, text and bytes as
    /// slices, a scalar copied.
    fn member_read(&self, form: Option<Form>, field: &CodecField, r: &str) -> String {
        let storage = RUNTIME_CODEC;
        if field.is_embed() {
            return r.to_string();
        }
        if field.is_repeat() || field.is_tlv_chain() {
            let lawful = self.lawful(field);
            return match form {
                Some(Form::Builder) if codec_totality::list_least(field) == 0 && !lawful => {
                    format!("{storage}::BoundedIter::from({r})")
                }
                Some(Form::Owned) => format!("{r}.{}", self.walk_of(field, true)),
                _ => format!("{r}.{}", self.walk_of(field, false)),
            };
        }
        match (form, &field.sce_type) {
            (Some(Form::Owned), SceType::Bytes | SceType::String) => self.owned_text_read(field, r),
            _ => format!("*{r}"),
        }
    }

    /// How the owned form reads its `bytes` or `string` field `field` held at
    /// `place`: through the `Bounded` around its container, which lends the
    /// bytes with their bounds and checks nothing (docs/adr/0077 §3), a field
    /// with no bound at `{ usize::MAX }` (§7).
    fn owned_text_read(&self, field: &CodecField, place: &str) -> String {
        if field.is_string() {
            format!("{place}.as_text()")
        } else {
            format!("{place}.as_bytes()")
        }
    }

    /// [`Self::owned_text_read`] as the path of a function of a reference to
    /// the container, for an `Option` the owned form holds a gated field in.
    fn owned_text_read_fn(&self, field: &CodecField) -> String {
        let storage = RUNTIME_CODEC;
        if field.is_string() {
            format!("{storage}::Bounded::as_text")
        } else {
            format!("{storage}::Bounded::as_bytes")
        }
    }

    /// The body of a form's accessor of `group`: the group it holds, each
    /// element read as the source presents it. A group of scalars alone is
    /// the same in every form and is copied whole.
    fn group_read(&self, group: &GateGroup, form: Option<Form>) -> String {
        let accessor = self.group_accessor(group);
        if !self
            .group_members(group)
            .iter()
            .any(|f| Self::member_varies(f))
        {
            return format!("self.{accessor}");
        }
        // Each arm as the pattern that takes it apart and the arm built from
        // its elements read.
        let arms: Vec<(String, String)> = group
            .arms
            .iter()
            .map(|arm| {
                let fields: Vec<&CodecField> = self.arm_held(group, arm).collect();
                let names = fields
                    .iter()
                    .map(|f| self.held_name(group, arm, f))
                    .collect::<Vec<_>>()
                    .join(", ");
                let reads = fields
                    .iter()
                    .map(|f| {
                        let accessor = self.held_name(group, arm, f);
                        let read = if holds_chain(group, f) {
                            self.chain_member_read(form, group, f, arm, &accessor)
                        } else if let Some(second) = self.second_of(group, arm, f) {
                            // Each list read as the form reads a list, the two
                            // walks of the one count they were held to.
                            format!(
                                "{RUNTIME_CODEC}::Aligned::new({}, {}).expect(\"a walk keeps its list's count\")",
                                self.member_read(form, f, &format!("{accessor}.first()")),
                                self.member_read(form, second, &format!("{accessor}.second()")),
                            )
                        } else {
                            self.member_read(form, f, &accessor)
                        };
                        shorthand(&accessor, &read)
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                let path = self.arm_path(group, arm);
                (
                    format!("{path} {{ {names} }}"),
                    format!("{path} {{ {reads} }}"),
                )
            })
            .collect();
        if !group.is_sum() {
            let (pattern, value) = &arms[0];
            return format!("self.{accessor}.as_ref().map(|{pattern}| {value})");
        }
        let arms: String = arms
            .iter()
            .map(|(pattern, value)| format!("            {pattern} => {value},\n"))
            .collect();
        if group.absent.is_some() {
            format!("self.{accessor}.as_ref().map(|_g| match _g {{\n{arms}        }})")
        } else {
            format!("match &self.{accessor} {{\n{arms}        }}")
        }
    }

    /// The accessor of each group in the source trait, the group with each
    /// element as the source presents it.
    fn group_accessor_type(&self, group: &GateGroup) -> String {
        self.group_held_in(group, &|f| {
            // The chain of the memberships as the one walk every arm refines
            // (docs/adr/0065 §6 R6a).
            match (holds_chain(group, f), self.child(f)) {
                (true, Some(child)) => list_walk_type(
                    &child.trait_path,
                    &super::rust_bound_most(codec_totality::list_bound(f, &self.m().fields)),
                ),
                _ => self.member_value_type(f),
            }
        })
    }

    /// The statement that binds each element of the groups to its local, as
    /// the side the value holds says: `Some` on that side, `None` on the
    /// other.
    fn group_bindings(&self, lines: &mut Vec<String>) {
        for group in &self.encode.roles.groups {
            let accessor = self.group_accessor(group);
            let all: Vec<&CodecField> = self.group_members(group);
            // A group whose every arm holds every element (a disjunction's)
            // binds each element where any arm holds it.
            let uniform = group
                .arms
                .iter()
                .all(|arm| all.iter().all(|f| arm.fields.contains(&f.id)));
            let names = |arm: &GroupArm| {
                self.arm_held(group, arm)
                    .map(|f| self.held_name(group, arm, f))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            // A chain's memberships hold the chain in each arm with the arm's
            // refinement, so their arms bind apart (docs/adr/0065 §6 R6a).
            if uniform && all.len() == 1 && group.chain().is_none() {
                let member = self.accessor(all[0]);
                let patterns = group
                    .arms
                    .iter()
                    .map(|arm| format!("{} {{ {member} }}", self.arm_path(group, arm)))
                    .collect::<Vec<_>>()
                    .join(" | ");
                let local = self.member_local(all[0]);
                lines.push(if group.absent.is_some() {
                    format!(
                        "let {local} = src.{accessor}().map(|_g| match _g {{\n    {patterns} => {member},\n}});"
                    )
                } else {
                    format!("let {local} = Some(match src.{accessor}() {{\n    {patterns} => {member},\n}});")
                });
                continue;
            }
            let locals = all
                .iter()
                .map(|f| self.member_local(f))
                .collect::<Vec<_>>()
                .join(", ");
            // The chain of a membership is bound as its walk, each entry and
            // the named one at its place, whichever arm holds it.
            let tuple = |arm: &GroupArm| {
                all.iter()
                    .map(|f| {
                        let acc = self.accessor(f);
                        if !arm.fields.contains(&f.id) {
                            "None".to_string()
                        } else if !holds_chain(group, f) {
                            format!("Some({acc})")
                        } else {
                            // A bare entry's chain is walked as slots, the named
                            // entry at its place; one with content is walked as
                            // the chain it is (R6b).
                            let walk = if group.member_is_bare() {
                                "slots()"
                            } else {
                                "into_inner()"
                            };
                            if !chain_optional_in(group, f, arm) {
                                format!("Some({acc}.{walk})")
                            } else {
                                format!("{acc}.map(|_e| _e.{walk})")
                            }
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let mut arms: Vec<String> = group
                .arms
                .iter()
                .map(|arm| {
                    let pattern = format!("{} {{ {} }}", self.arm_path(group, arm), names(arm));
                    // Two lists of one count are taken apart here, each written
                    // as a list is (docs/adr/0065 §6 R5).
                    let parts = self.arm_held(group, arm).find_map(|f| {
                        let second = self.second_of(group, arm, f)?;
                        Some(format!(
                            "let ({}, {}) = {}.into_parts(); ",
                            self.accessor(f),
                            self.accessor(second),
                            self.held_name(group, arm, f)
                        ))
                    });
                    match parts {
                        Some(parts) => format!(
                            "    {} => {{ {parts}({}) }}",
                            Self::held(group, &pattern),
                            tuple(arm)
                        ),
                        None => format!("    {} => ({}),", Self::held(group, &pattern), tuple(arm)),
                    }
                })
                .collect();
            if group.absent.is_some() {
                arms.push(format!(
                    "    None => ({}),",
                    vec!["None"; all.len()].join(", ")
                ));
            }
            lines.push(format!(
                "let ({locals}) = match src.{accessor}() {{\n{}\n}};",
                arms.join("\n")
            ));
        }
    }

    /// A flag of a disjunction that decides a group (docs/adr/0065 §6 R4c): the
    /// value the arm the value holds gives it, or the one it has with no arm.
    fn derive_arm_flag(
        &self,
        id: &ElementId,
        group: usize,
        index: usize,
        lines: &mut Vec<String>,
        derived: &mut Derived,
    ) {
        let ElementId::Flag { field, flag } = id else {
            unreachable!("a disjunction's gate is a flag of a carrier");
        };
        let group = &self.encode.groups()[group];
        let local = self.local("_d_", id);
        let held = format!("src.{}()", self.group_accessor(group));
        lines.push(format!(
            "let {local}: bool = {};",
            self.gate_value(group, index, &held)
        ));
        derived
            .flags
            .entry(field.clone())
            .or_default()
            .push(DerivedFlag {
                flag: flag.clone(),
                value: local,
                ty: "bool".to_string(),
                kind: FlagValue::Bool,
            });
    }

    /// The local that holds the value of a derived element, named after it.
    fn local(&self, prefix: &str, id: &ElementId) -> String {
        let name = match id {
            ElementId::Field(field) => self.l().codec_field_id(field),
            ElementId::Flag { field, flag } => format!(
                "{}_{}",
                self.l().codec_field_id(field),
                filters::to_snake_case(flag.clone())
            ),
            ElementId::Variant => "variant".to_string(),
        };
        format!("{prefix}{name}")
    }

    /// The local that holds a carrier with its derived flags folded in.
    fn carrier_local(&self, field: &CodecField) -> String {
        format!("_c_{}", self.l().codec_field_id(&field.id))
    }

    /// The fields whose size the element `id` is derived from, when it is a
    /// length or a count ([`codec_totality::measured`]).
    fn measured(&self, id: &ElementId) -> Vec<&CodecField> {
        codec_totality::measured(self.m(), &self.encode.roles, id)
    }

    /// Whether a source states `field` when its content is absent: derived only
    /// while the fields it measures are there ([`codec_totality::stated`]).
    fn stated(&self, field: &CodecField) -> bool {
        codec_totality::stated(self.m(), &self.encode.roles, field)
    }

    /// The condition, in a form that holds its fields as members, under which all
    /// the content `field` measures is absent.
    fn absent_content(&self, field: &CodecField) -> String {
        self.measured(&ElementId::Field(field.id.clone()))
            .into_iter()
            .map(|f| format!("self.{}.is_none()", self.accessor(f)))
            .collect::<Vec<_>>()
            .join(" && ")
    }

    /// The type an accessor returns for the value of `field` when it is
    /// present: a scalar by value, bytes and text by reference.
    fn value_type(&self, field: &CodecField) -> String {
        match self.encode.value(field) {
            // An embedded body is read by reference.
            Value::Body { codec } => format!("&impl {}", self.child_of_plan(codec).trait_path),
            // A list as the entries it holds in order, with their count, within
            // its bound (docs/adr/0065 §6 R2): any iterator over values that say
            // an entry, held to its law where its entries say an input it hands
            // them (§6 R8).
            Value::List { codec, bound, law } => lawful(
                self.name(),
                &field.id,
                &law,
                list_walk_type(
                    &self.child_of_plan(codec).trait_path,
                    &super::rust_bound_args(bound),
                ),
            ),
            // Within the field's bound (docs/adr/0077 §3), counted in bytes: the
            // run of slices the bytes lie in (docs/adr/0171, decision 7), and
            // for a text the run of the texts it is gathered from, whose bytes
            // are UTF-8 (docs/adr/0180, amendment of 2026-12-17).
            Value::Bytes(bound) => format!(
                "{RUNTIME_CODEC}::Bounded<impl {RUNTIME_CODEC}::ByteRun, {}>",
                super::rust_bound_args(bound)
            ),
            Value::Text(bound) => format!(
                "{RUNTIME_CODEC}::Bounded<impl {RUNTIME_CODEC}::TextRun, {}>",
                super::rust_bound_args(bound)
            ),
            Value::Scalar(ty) => self.l().type_name(ty).to_string(),
        }
    }

    /// The imported codec the plan names by `alias`, which the codec holds: the
    /// check of [`Plan::of`] found every codec a list or body names.
    fn child_of_plan(&self, alias: &str) -> Child {
        self.child_of(alias)
            .expect("the plan names a codec the codec imports")
    }

    fn accessor_type(&self, field: &CodecField) -> String {
        let value = self.value_type(field);
        // A gated field may be absent; an element stated only while its content
        // is absent is absent the rest of the time.
        if self.encode.presence(field).optional() {
            format!("Option<{value}>")
        } else {
            value
        }
    }

    // ── the interface ────────────────────────────────────────────────

    // ── the variant ──────────────────────────────────────────────────

    /// `{Codec}VariantForm`: the arm a form of the codec's value holds, as its
    /// form trait says it.
    fn body_enum(&self) -> String {
        format!("{}VariantForm", self.name())
    }

    /// The arms of the variant: those it enumerates, then the default.
    fn arms(&self) -> Vec<Arm> {
        self.encode
            .arms
            .iter()
            .enumerate()
            .map(|(i, arm)| {
                let known = arm.tag.is_some();
                Arm {
                    alias: arm.codec.to_string(),
                    held: arm.held().to_string(),
                    variant_name: variant_arm_name(arm.tag.map(|_| arm.codec)),
                    generic: if known {
                        format!("A{i}")
                    } else {
                        "D".to_string()
                    },
                    child: self.child_of_plan(arm.held()),
                    value: arm.tag,
                    feature: arm.feature.map(str::to_string),
                }
            })
            .collect()
    }

    /// The builds the variant's arms tell apart (docs/adr/0072): one for each
    /// set of the features its arms name, or the single build when they name
    /// none. An item whose text names the arms a build holds — the type of the
    /// accessor, whose type parameters are one per arm — is written once per
    /// world, under that world's `#[cfg]`.
    fn worlds(&self) -> Vec<World> {
        let features: Vec<String> = self
            .arms()
            .into_iter()
            .filter_map(|arm| arm.feature)
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        if features.is_empty() {
            return vec![World {
                cfg: None,
                on: std::collections::BTreeSet::new(),
            }];
        }
        (0..1usize << features.len())
            .map(|mask| {
                let on: std::collections::BTreeSet<String> = features
                    .iter()
                    .enumerate()
                    .filter(|&(i, _)| (mask >> i) & 1 == 1)
                    .map(|(_, f)| f.clone())
                    .collect();
                let terms: Vec<String> = features
                    .iter()
                    .map(|f| {
                        if on.contains(f) {
                            format!("feature = \"{f}\"")
                        } else {
                            format!("not(feature = \"{f}\")")
                        }
                    })
                    .collect();
                let predicate = match terms.as_slice() {
                    [one] => one.clone(),
                    _ => format!("all({})", terms.join(", ")),
                };
                World {
                    cfg: Some(format!("#[cfg({predicate})]")),
                    on,
                }
            })
            .collect()
    }

    /// `render(ty)` for the accessor type of the variant in each world, each
    /// under its `#[cfg]` line indented by `indent`.
    fn per_world(&self, indent: &str, render: impl Fn(&str) -> String) -> String {
        let mut out = String::new();
        for world in self.worlds() {
            if let Some(cfg) = &world.cfg {
                out.push_str(&format!("{indent}{cfg}\n"));
            }
            out.push_str(&render(&self.variant_type(&world)));
        }
        out
    }

    /// The type a tag takes: its carrier's, or the narrowest unsigned type that
    /// holds the bit-range it is read from.
    fn tag_type(&self) -> SceType {
        codec_totality::tag_type(self.m())
    }

    fn unknown_tag_type(&self) -> String {
        unknown_tag_type(self.name())
    }

    /// What the accessor of the variant returns in `world`: the enum, with the
    /// source of the body of each arm the world holds as a type of its own.
    fn variant_type(&self, world: &World) -> String {
        let args: Vec<String> = self
            .arms()
            .iter()
            .filter(|arm| world.holds(arm))
            .map(|arm| format!("impl {}", arm.child.trait_path))
            .collect();
        format!("{}<'_, {}>", self.body_enum(), args.join(", "))
    }

    fn body_enum_definition(&self) -> String {
        let arms = self.arms();
        if arms.is_empty() {
            return String::new();
        }
        // A type parameter of an arm under a build feature is declared under
        // it too, as an unused one is an error (E0392).
        let generics: Vec<String> = arms
            .iter()
            .map(|arm| format!("{}{}: ?Sized", arm.cfg_prefix(), arm.generic))
            .collect();
        let tag = self.unknown_tag_type();
        let mut variants = String::new();
        for arm in &arms {
            variants.push_str(&arm.cfg_line("    "));
            if arm.value.is_some() {
                variants.push_str(&format!("    {}(&'s {}),\n", arm.variant_name, arm.generic));
            } else if let Some(pair) = self.default_pair() {
                variants.push_str(&format!("    Default({pair}<&'s {}>),\n", arm.generic));
            } else {
                variants.push_str(&format!(
                    "    Default {{ tag: {tag}, body: &'s {} }},\n",
                    arm.generic
                ));
            }
        }
        if let Some(ty) = self.crossed_lent("s") {
            variants.push_str(&format!(
                "    /// An arm this build crosses: its tag and the bytes of its body.\n    {RUST_CROSSED}({ty}),\n"
            ));
        }
        // The tag of each arm: the one table the encode writes from and a caller
        // reads a value's tag from. A type's arguments take no `#[cfg]`, so the
        // impl is written once for each build the arms tell apart, with the
        // arms that build holds (docs/adr/0072).
        let ty = self.l().type_name(&self.tag_type()).to_string();
        let mut tag_impls = String::new();
        for world in self.worlds() {
            let held: Vec<&Arm> = arms.iter().filter(|arm| world.holds(arm)).collect();
            let mut tags = String::new();
            for arm in &held {
                // Each item of a gated arm carries its feature, inside a build's
                // impl as everywhere else (docs/adr/0072).
                tags.push_str(&arm.cfg_line("            "));
                match arm.value {
                    Some(value) => tags.push_str(&format!(
                        "            Self::{}(_) => {value},\n",
                        arm.variant_name
                    )),
                    None => tags.push_str(&format!(
                        "            {} => tag.get(),\n",
                        self.default_of("Self", "tag, ..")
                    )),
                }
            }
            if self.input.crossing.is_some() {
                tags.push_str(&format!(
                    "            Self::{RUST_CROSSED}(_c) => _c.tag(),\n"
                ));
            }
            let params: Vec<String> = held
                .iter()
                .map(|arm| format!("{}: ?Sized", arm.generic))
                .collect();
            let args: Vec<&str> = held.iter().map(|arm| arm.generic.as_str()).collect();
            if let Some(cfg) = &world.cfg {
                tag_impls.push_str(&format!("{cfg}\n"));
            }
            tag_impls.push_str(&format!(
                "impl<'s, {params}> {enum_name}<'s, {args}> {{\n\
                 \x20   /// The tag of the arm this is: the value the document gives a known\n\
                 \x20   /// arm, and the tag a default arm holds. It is the tag the encode\n\
                 \x20   /// writes, or the one a caller hands the decode for a variant whose\n\
                 \x20   /// wire form carries none.\n\
                 \x20   pub fn tag(&self) -> {ty} {{\n\
                 \x20       match self {{\n{tags}\x20       }}\n\
                 \x20   }}\n\
                 }}\n\n",
                params = params.join(", "),
                args = args.join(", "),
                enum_name = self.body_enum(),
            ));
        }
        format!(
            "/// The arm of `{name}`'s variant a value holds, each arm's body as the\n\
             /// source it says. The tag is not among them: `{name}` derives it from\n\
             /// the arm, as it derives a length, and a default arm presents the tag\n\
             /// it could not name.\n\
             // A default arm's tag is read by the codec that embeds this one and\n\
             // derives its own carrier bits from the arm, which not every build uses.\n\
             #[allow(dead_code)]\n\
             pub enum {enum_name}<'s, {generics}> {{\n{variants}}}\n\n\
             {tag_impls}",
            name = self.name(),
            enum_name = self.body_enum(),
            generics = generics.join(", "),
        )
    }

    /// `tag_of`: the tag of the arm a value holds, read through the interface,
    /// so every form of the value (the builder, the parts, the owned form, the
    /// view) answers from the one table.
    fn tag_of_function(&self) -> String {
        if self.arms().is_empty() {
            return String::new();
        }
        format!(
            "\x20   /// The tag of the arm `src` holds ([`{body}::tag`]).\n\
             \x20   pub fn tag_of<S: {trait_name} + ?Sized>(src: &S) -> {ty} {{\n\
             \x20       src.body().tag()\n\
             \x20   }}\n\n",
            body = self.body_enum(),
            trait_name = self.trait_name,
            ty = self.l().type_name(&self.tag_type()),
        )
    }

    // ── the forms and the parts (docs/adr/0180, D5) ────────────────────

    fn parts_name(&self) -> String {
        format!("{}Parts", self.name())
    }

    fn parts_body_name(&self) -> String {
        format!("{}PartsBody", self.name())
    }

    /// `<'a>` when the parts borrow from the caller, otherwise nothing.
    fn parts_lt(&self) -> &'static str {
        lifetime_if(parts_has_lifetime(self.m(), self.input.imports))
    }

    /// `<'a>` when the arm of the variant the parts hold borrows from the caller
    /// ([`body_borrows`]), otherwise nothing.
    fn body_lt(&self) -> &'static str {
        lifetime_if(body_borrows(self.m(), self.input.imports))
    }

    /// `{Codec}Source`: what a consumer's type implements to say a value.
    fn source_name(&self) -> String {
        format!("{}Source", self.name())
    }

    /// `{Codec}EnvelopeSource`: the fields beside the arm of a codec with a
    /// variant, which its source extends by the arm (docs/adr/0171).
    fn envelope_source_name(&self) -> String {
        format!("{}EnvelopeSource", self.name())
    }

    /// Whether a value may hold no `field`: a gate decides it, or it is a
    /// number the value states only while its content is absent.
    fn optional(&self, field: &CodecField) -> bool {
        field.present_if.is_some() || self.stated(field)
    }

    /// The type a field of the parts holds: what the accessor says, in the
    /// type a caller already has, borrowed for the life of the parts. A body
    /// is its own parts, in place; a list is a slice of its entries' parts
    /// within its bound (docs/adr/0065 §6 R2); a byte string is a run of
    /// slices within its bound in bytes (docs/adr/0171, decision 7, which
    /// docs/adr/0180, D5 carries into the table form); a text is the run of
    /// the texts it is gathered from, within its bound in bytes, on their sum
    /// (docs/adr/0077 §3; docs/adr/0180, amendment of 2026-12-17).
    fn parts_value_type(&self, field: &CodecField) -> String {
        if placed_admission(field).is_some() {
            return format!("{}<'a>", placed_type(self.name(), &field.id));
        }
        if let Some(child) = self.child(field) {
            return if field.is_embed() {
                child.parts_type
            } else {
                lawful_list(
                    &self.encode.roles,
                    self.name(),
                    &field.id,
                    format!(
                        "{RUNTIME_CODEC}::Bounded<{RUNTIME_CODEC}::FrameSlice<'a, {}>, {}>",
                        child.parts_type,
                        self.parts_list_bound_args(field)
                    ),
                )
            };
        }
        match &field.sce_type {
            SceType::Bytes | SceType::String => super::rust_run_type(field, &self.m().fields, "'a"),
            other => self.l().type_name(other).to_string(),
        }
    }

    /// The bound of the list `field` as its parts hold it, as the const
    /// arguments of a runtime list type: the list's own, less, for a chain that
    /// writes identities from fields of their own, those fields, which its
    /// parts hold beside it (docs/adr/0180, amendment of 2026-12-18).
    fn parts_list_bound_args(&self, field: &CodecField) -> String {
        let mut bound = encode_plan::list_bound(field, &self.m().fields);
        if tail_of(field).is_some() {
            let fields = self.kept_of(field).count() as u64;
            bound.most = bound.most.map(|most| most.saturating_sub(fields));
        }
        super::rust_bound_args(bound)
    }

    /// The read of the chain `field` by its parts, where it writes
    /// identities from fields of their own (docs/adr/0180, amendment of
    /// 2026-12-18): the entries after them, under the chain's own bound, which
    /// is no smaller than theirs; none where the parts hold no list.
    fn tail_read(&self, field: &CodecField, tail: TlvTail) -> String {
        let bound = encode_plan::list_bound(field, &self.m().fields);
        match tail {
            TlvTail::Unlisted => {
                let entry = self
                    .child(field)
                    .expect("a chain imports its entry codec")
                    .parts_type
                    .replace("'a", "'static");
                let law = match self.encode.value(field) {
                    Value::List { law, .. } => law,
                    _ => Law::default(),
                };
                let walk = lawful(
                    self.name(),
                    &field.id,
                    &law,
                    format!(
                        "{RUNTIME_CODEC}::BoundedIter<::core::iter::Empty<&'static {entry}>, {}>",
                        super::rust_bound_args(bound)
                    ),
                );
                format!("None::<{walk}>")
            }
            TlvTail::List => {
                let accessor = self.accessor(field);
                let walk = self.walk_of(field, false);
                let widen = bound
                    .most
                    .map(|most| format!(".widened::<{most}>()"))
                    .unwrap_or_default();
                if self.optional(field) {
                    format!("self.{accessor}.as_option().map(|_l| _l.{walk}{widen})")
                } else {
                    format!("self.{accessor}.{walk}{widen}")
                }
            }
        }
    }

    /// The type of the parts' member of `field`: its value, in the runtime's
    /// `Maybe` where a value may hold none, as a table states such a place
    /// (docs/adr/0180, D2).
    fn parts_field_type(&self, field: &CodecField) -> String {
        let value = self.parts_value_type(field);
        // A chain placed by identity is there where its parts place an entry
        // (docs/adr/0199, D7), so they hold no flag of it.
        if self.optional(field) && placed_admission(field).is_none() {
            format!("{RUNTIME_CODEC}::Maybe<{value}>")
        } else {
            value
        }
    }

    /// The type the accessor of `field` returns in the source of a codec read
    /// by its table: the parts' type, borrowed from the source, an `Option`
    /// where a value may hold none. No such codec holds a chain placed by
    /// identity (`rust_table::lower`).
    fn source_accessor_type(&self, field: &CodecField) -> String {
        let value = elided(&self.parts_value_type(field));
        if self.optional(field) {
            format!("Option<{value}>")
        } else {
            value
        }
    }

    /// The type of the parts' member of `group`, and the alias that names it
    /// where it has one: each element as the parts hold it, and the chain of
    /// the memberships as the slice every arm refines.
    fn group_parts(&self, group: &GateGroup) -> (Option<String>, String) {
        self.group_named_in(
            group,
            "Parts",
            &|f| match (holds_chain(group, f), self.child(f)) {
                (true, Some(child)) => format!("&'a [{}]", child.parts_type),
                _ => self.parts_value_type(f),
            },
        )
    }

    /// The type of each field the parts hold, by the name the parts give it,
    /// as the table of the parts states its place (docs/adr/0180, D5); a field
    /// the encode derives is not among them.
    fn parts_places(&self) -> BTreeMap<String, String> {
        self.m()
            .fields
            .iter()
            .filter(|field| self.has_accessor(field))
            .map(|field| (self.accessor(field), self.parts_value_type(field)))
            .collect()
    }

    /// `{Codec}Parts` and, for a codec with a variant, `{Codec}PartsBody` and
    /// `{Codec}EnvelopeParts`: a value held in the types a caller already has,
    /// laid out (`#[repr(C)]`) for the table that is the only reader of them in
    /// a build that writes the codec by its table (docs/adr/0180, D5). Nothing
    /// is copied into them and they reserve no room for a list's capacity, so
    /// the stack an encode needs is the entries the caller holds (ADR 0058 §4).
    fn parts_definition(&self) -> String {
        let mut members = String::new();
        for field in &self.m().fields {
            if !self.has_accessor(field) {
                continue;
            }
            // docs/adr/0180, amendment of 2026-12-18: the body of each identity
            // the chain writes from a field of its own, before the chain's list,
            // which the parts hold only under `tail="list"`.
            for kept in self.kept_of(field) {
                members.push_str(&format!(
                    "    /// The body of the entry of the identity `{identity}` of `{chain}`, written\n    \
                     /// before its list, or none.\n    pub {member}: {RUNTIME_CODEC}::Maybe<{body}>,\n",
                    identity = kept.identity,
                    chain = kept.chain,
                    member = kept.member,
                    body = self.child_of_plan(&kept.alias).parts_type,
                ));
            }
            if tail_of(field) == Some(TlvTail::Unlisted) {
                continue;
            }
            members.push_str(&format!(
                "    /// The `{id}` field.\n    pub {accessor}: {ty},\n",
                id = field.id,
                accessor = self.accessor(field),
                ty = self.parts_field_type(field),
            ));
        }
        let mut out = self.placed_definitions();
        for group in &self.encode.roles.groups {
            let (alias, ty) = self.group_parts(group);
            if let Some(alias) = alias {
                out.push_str(&alias);
            }
            members.push_str(&format!(
                "    /// The fields `{gate}` decides, held together (docs/adr/0065 §6 R4).\n    pub {accessor}: {ty},\n",
                gate = gates_label(group),
                accessor = self.group_accessor(group),
            ));
        }
        // The fields beside the arm, which the parts of the envelope hold
        // (docs/adr/0171): every member written before the arm's.
        let envelope_end = members.len();
        if self.m().variant.is_some() {
            members.push_str(&format!(
                "    /// The arm of the variant this value holds.\n    pub body: {}{},\n",
                self.parts_body_name(),
                self.body_lt()
            ));
            out.push_str(&self.parts_body_definition());
        }
        // docs/adr/0232: where a consumer's value is read where it lies, the
        // parts are one form of it among others, and nothing is read into them.
        let way_in = if self.in_place() {
            "/// each byte string a run of slices. It is one form of the value, written\n\
             /// by the codec's source trait as a consumer's own value is\n\
             /// (docs/adr/0232).\n"
        } else {
            "/// each byte string a run of slices. A consumer's value is read into it\n\
             /// by [`Self::of`], the one way it reaches the encode.\n"
        };
        out.push_str(&format!(
            "/// A value of `{name}` held in the types a caller already has, which the\n\
             /// encode alone reads (docs/adr/0180, D5): each list a slice of its\n\
             /// entries' parts within its bound, each body its own parts in place and\n\
             {way_in}\
             #[allow(dead_code)]\n\
             #[repr(C)]\n\
             #[derive(Debug, Clone)]\n\
             pub struct {parts}{lt} {{\n{members}}}\n\n",
            name = self.name(),
            parts = self.parts_name(),
            lt = self.parts_lt(),
        ));
        if self.m().variant.is_some() {
            out.push_str(&format!(
                "/// The fields of [`{parts}`] beside the arm of the variant, in the same\n\
                 /// types: what the entry of an arm is handed with that arm's body\n\
                 /// (docs/adr/0171).\n\
                 #[allow(dead_code)]\n\
                 #[repr(C)]\n\
                 #[derive(Debug, Clone)]\n\
                 pub struct {envelope_parts}{lt} {{\n{envelope_members}}}\n\n",
                envelope_members = &members[..envelope_end],
                parts = self.parts_name(),
                envelope_parts = self.envelope_parts_name(),
                lt = self.envelope_parts_lt(),
            ));
        }
        out
    }

    /// `{Codec}{Chain}Placed` of each chain whose parts are placed by identity
    /// (docs/adr/0199, D7): a `Maybe` of the entry's parts for each identity
    /// the chain knows, named by its `keep` and in the order the document
    /// states them, which is the order the encode writes them in, and
    /// `forwarded`, the entries the sender forwards unread, at most as many as
    /// the chain's bound leaves past the places; its `Default`, no entry; and
    /// `entries`, the walk the encode writes, whose count it sets each entry's
    /// flag that ends the chain by.
    fn placed_definitions(&self) -> String {
        let mut out = String::new();
        for field in &self.m().fields {
            let (Some(admission), Some(child)) = (placed_admission(field), self.child(field))
            else {
                continue;
            };
            let name = placed_type(self.name(), &field.id);
            let entry = &child.parts_type;
            let bound = encode_plan::list_bound(field, &self.m().fields);
            let places = admission.known.len();
            let forwarded =
                super::rust_bound_most(bound.most.map(|most| most.saturating_sub(places as u64)));
            let most = super::rust_bound_most(bound.most);
            let mut members = String::new();
            let mut nothing = String::new();
            for known in &admission.known {
                let Some(member) = placed_member(known) else {
                    continue;
                };
                let id =
                    crate::source_literal::as_written(&known.id_text, format!("{:#x}", known.id));
                members.push_str(&format!(
                    "    /// The entry of the identity `{id}`, whole, its identity included.
                         pub {member}: {RUNTIME_CODEC}::Maybe<{entry}>,
"
                ));
                nothing.push_str(&format!(
                    "            {member}: {RUNTIME_CODEC}::Maybe::none(),
"
                ));
            }
            let forwarded_member = crate::forge::parser::PLACED_FORWARDED;
            // docs/adr/0232, D4: the chain is a source of its own, which the
            // placed parts are one implementation of, and their walk is the
            // trait's. No table writes such a chain, so its codec is printed.
            let walk = self.placed_source(field, &name, &child, &forwarded, &most);
            out.push_str(&format!(
                "/// The entries of the chain `{chain}` of `{codec}` as its parts place them
                 /// (docs/adr/0199, D7): the entry of each identity the chain knows in a
                 /// place of its own, in the order the encode writes them, then the
                 /// entries the sender forwards unread. Each entry is given whole, its
                 /// identity included. The encode writes the placed entries, then the
                 /// forwarded ones, and sets the flag that ends the chain by each entry's
                 /// place.
                 #[allow(dead_code)]
                 #[derive(Debug, Clone)]
                 pub struct {name}<'a> {{
                 {members}                     /// The entries the sender forwards unread, written after the placed ones.
                     pub {forwarded_member}: {RUNTIME_CODEC}::Bounded<{RUNTIME_CODEC}::FrameSlice<'a, {entry}>, {forwarded}>,
                 }}

                 impl<'a> Default for {name}<'a> {{
                     /// No entry placed and none forwarded.
                     fn default() -> Self {{
                         Self {{
                 {nothing}                             {forwarded_member}: {RUNTIME_CODEC}::Bounded::empty(),
                         }}
                     }}
                 }}

                 {walk}",
                chain = field.id,
                codec = self.name(),
            ));
        }
        out
    }

    /// `{Codec}{Chain}Source` of the chain `field` of a codec read where it lies,
    /// whose parts are placed by identity (docs/adr/0232), and its impl for the
    /// placed parts `name` (`{Codec}{Chain}Placed`), whose entries are of the
    /// codec `child`. The trait has an accessor for each identity the chain
    /// knows, named by its `keep` and in the order the document states them,
    /// that returns the entry of that identity or none, and `forwarded`, at
    /// most `forwarded` entries the sender forwards unread, each entry as the
    /// source presents it (`Entry`, one form of the entry's codec for every
    /// place, since the chain is one walk of the one codec its entries are);
    /// and it provides `entries`, the walk of at most `most` entries the
    /// codec's source presents the chain as, the places that hold an entry and
    /// then the forwarded ones, the one walk the runtime makes of any source of
    /// a placed chain (`placed_walk`). A consumer's type that holds the
    /// entries by their identities implements it and builds no list; the
    /// placed parts are one implementation of it among others.
    fn placed_source(
        &self,
        field: &CodecField,
        name: &str,
        child: &Child,
        forwarded: &str,
        most: &str,
    ) -> String {
        let Some(admission) = placed_admission(field) else {
            return String::new();
        };
        let source = placed_source_type(self.name(), &field.id);
        let entry_trait = &child.trait_path;
        let entry = &child.parts_type;
        let mut accessors = String::new();
        let mut placed = String::new();
        let mut known = Vec::new();
        for place in &admission.known {
            let Some(member) = placed_member(place) else {
                continue;
            };
            let id = crate::source_literal::as_written(&place.id_text, format!("{:#x}", place.id));
            accessors.push_str(&format!(
                "    /// The entry of the identity `{id}`, whole, its identity included, or\n\
                 \x20   /// none.\n\
                 \x20   fn {member}(&self) -> Option<Self::Entry<'_>>;\n\n"
            ));
            placed.push_str(&format!(
                "    fn {member}(&self) -> Option<Self::Entry<'_>> {{\n\
                 \x20       self.{member}.as_option()\n\
                 \x20   }}\n\n"
            ));
            known.push(format!("self.{member}()"));
        }
        let forwarded_member = crate::forge::parser::PLACED_FORWARDED;
        let walk_type = |bound: &str| {
            format!(
                "{RUNTIME_CODEC}::BoundedIter<impl ExactSizeIterator<Item = Self::Entry<'_>> + Clone, {bound}>"
            )
        };
        format!(
            "/// The entries of the chain `{chain}` of `{codec}` by identity\n\
             /// (docs/adr/0232): the entry of each identity the chain knows, or none,\n\
             /// in the order the encode writes them, and the entries the sender\n\
             /// forwards unread. A consumer's type that holds the entries by their\n\
             /// identities implements it and presents the chain by [`Self::{PLACED_WALK}`];\n\
             /// [`{name}`] is one implementation of it. The encode writes the placed\n\
             /// entries, then the forwarded ones, and sets the flag that ends the\n\
             /// chain by each entry's place.\n\
             pub trait {source} {{\n\
             \x20   /// An entry of the chain as this source presents it: one form of the\n\
             \x20   /// entry's codec for every identity, the chain being one walk of it.\n\
             \x20   type Entry<'s>: {entry_trait} + Clone\n\
             \x20   where\n\
             \x20       Self: 's;\n\n\
             {accessors}\
             \x20   /// The entries the sender forwards unread, written after the placed\n\
             \x20   /// ones.\n\
             \x20   fn {forwarded_member}(&self) -> {forwarded_walk};\n\n\
             \x20   /// The entries in the order the encode writes them, with their count:\n\
             \x20   /// the walk a source of `{codec}` presents the chain as.\n\
             \x20   fn {PLACED_WALK}(&self) -> {walk} {{\n\
             \x20       {RUNTIME_CODEC}::placed_walk([{known}], self.{forwarded_member}())\n\
             \x20   }}\n\
             }}\n\n\
             impl<'a> {source} for {name}<'a> {{\n\
             \x20   type Entry<'s>\n\
             \x20       = &'s {entry}\n\
             \x20   where\n\
             \x20       Self: 's;\n\n\
             {placed}\
             \x20   fn {forwarded_member}(&self) -> {forwarded_walk} {{\n\
             \x20       self.{forwarded_member}.iter()\n\
             \x20   }}\n\
             }}\n\n",
            chain = field.id,
            codec = self.name(),
            forwarded_walk = walk_type(forwarded),
            walk = walk_type(most),
            known = known.join(", "),
        )
    }

    /// `{Codec}PartsBody`: the arm of the variant the parts hold, its body in
    /// place as the body's own parts, laid out as a table reads an enum
    /// (docs/adr/0180, D4): `#[repr(C, u8)]`, each arm's discriminant its place
    /// among the arms, the default arm last.
    fn parts_body_definition(&self) -> String {
        let tag = self.unknown_tag_type();
        let mut arms = String::new();
        for (index, arm) in self.arms().iter().enumerate() {
            arms.push_str(&arm.cfg_line("    "));
            let body = &arm.child.parts_type;
            if arm.value.is_some() {
                arms.push_str(&format!("    {}({body}) = {index},\n", arm.variant_name));
            } else if let Some(pair) = self.default_pair() {
                arms.push_str(&format!(
                    "    /// The tag the grammar could not name, and the body it holds.\n    Default({pair}<{body}>) = {index},\n"
                ));
            } else {
                arms.push_str(&format!(
                    "    /// The tag the grammar could not name, and the body it holds.\n    Default {{ tag: {tag}, body: {body} }} = {index},\n"
                ));
            }
        }
        if let Some(ty) = self.crossed_lent("a") {
            arms.push_str(&format!(
                "    /// An arm this build crosses: its tag and the bytes of its body.\n    {RUST_CROSSED}({ty}) = {},\n",
                self.arms().len()
            ));
        }
        format!(
            "/// The arm of `{name}`'s variant that [`{parts}`] holds, its body in place.\n\
             // The arms hold bodies of different sizes in place, as the value's enum\n\
             // does, which a table reads by its layout.\n\
             #[allow(dead_code, clippy::large_enum_variant)]\n\
             #[repr(C, u8)]\n\
             #[derive(Debug, Clone)]\n\
             pub enum {body}{lt} {{\n{arms}}}\n\n",
            name = self.name(),
            parts = self.parts_name(),
            body = self.parts_body_name(),
            lt = self.body_lt(),
        )
    }

    /// `{Codec}EnvelopeParts`: the parts of the fields of a codec with a variant
    /// beside its arm (docs/adr/0171).
    fn envelope_parts_name(&self) -> String {
        format!("{}EnvelopeParts", self.name())
    }

    /// `<'a>` when the parts of the envelope borrow from the caller, otherwise
    /// nothing: the parts' own lifetime, less what the variant alone borrows.
    fn envelope_parts_lt(&self) -> &'static str {
        lifetime_if(fields_borrow(self.m(), self.input.imports))
    }

    /// The read of `field` by the form that holds it as the parts do: a body
    /// lent, a list walked, anything else copied; one a value may hold none
    /// of out of the runtime's `Maybe`, lent as an `Option`.
    fn parts_read(&self, field: &CodecField) -> String {
        if let Some(tail) = tail_of(field) {
            return self.tail_read(field, tail);
        }
        let accessor = self.accessor(field);
        let optional = self.optional(field);
        // docs/adr/0199, D7: the placed entries in the order the encode writes
        // them, there where they are one at least.
        if placed_admission(field).is_some() {
            // docs/adr/0232, D4: the walk of the chain's source, which the
            // placed parts implement.
            let walk = format!(
                "{}::{PLACED_WALK}(&self.{accessor})",
                placed_source_type(self.name(), &field.id)
            );
            return if optional {
                let least = encode_plan::list_bound(field, &self.m().fields).least;
                format!("{walk}.present::<{least}>()")
            } else {
                walk
            };
        }
        if field.is_embed() {
            return if optional {
                format!("self.{accessor}.as_option()")
            } else {
                format!("&self.{accessor}")
            };
        }
        if self.child(field).is_some() {
            let walk = self.walk_of(field, false);
            return if optional {
                format!("self.{accessor}.as_option().map(|_l| _l.{walk})")
            } else {
                format!("self.{accessor}.{walk}")
            };
        }
        if optional {
            format!("self.{accessor}.as_option().copied()")
        } else {
            format!("self.{accessor}")
        }
    }

    /// The impls of the form trait for the parts and the parts of the
    /// envelope, each marked as a form of the codec's own.
    fn parts_impl(&self) -> String {
        let mut items = String::new();
        for group in &self.encode.roles.groups {
            items.push_str(&format!(
                "    fn {accessor}(&self) -> {ty} {{\n        {read}\n    }}\n",
                accessor = self.group_accessor(group),
                ty = self.group_accessor_type(group),
                read = self.group_read(group, None),
            ));
        }
        for field in &self.m().fields {
            if !self.has_accessor(field) {
                continue;
            }
            items.push_str(&format!(
                "    fn {accessor}(&self) -> {ty} {{\n        {read}\n    }}\n",
                accessor = self.accessor(field),
                ty = self.accessor_type(field),
                read = self.parts_read(field),
            ));
        }
        items.push_str(&self.kept_items(|kept| format!("self.{}.as_option()", kept.member)));
        let lt = self.parts_lt();
        let parts = self.parts_name();
        let writes = self.form_writes(None);
        let marker = self.marked(lt, &format!("{parts}{lt}"));
        if self.m().variant.is_none() {
            return format!(
                "{marker}impl{lt} {trait_name} for {parts}{lt} {{\n{items}{writes}}}\n\n",
                trait_name = self.trait_name,
            );
        }
        let enum_name = self.body_enum();
        let parts_body = self.parts_body_name();
        let mut arms = String::new();
        for arm in self.arms() {
            arms.push_str(&arm.cfg_line("            "));
            if arm.value.is_some() {
                arms.push_str(&format!(
                    "            {parts_body}::{name}(_b) => {enum_name}::{name}(_b),\n",
                    name = arm.variant_name,
                ));
            } else {
                arms.push_str(&format!(
                    "            {} => {},\n",
                    self.default_of(&parts_body, "tag, body"),
                    self.default_of(&enum_name, "tag: *tag, body"),
                ));
            }
        }
        arms.push_str(&self.crossed_arm(
            &parts_body,
            &format!("{enum_name}::{RUST_CROSSED}(_c.lend())"),
        ));
        let body = self.per_world("    ", |ty| {
            format!(
                "    fn body(&self) -> {ty} {{\n        match &self.body {{\n{arms}        }}\n    }}\n"
            )
        });
        // The fields read as the parts of the envelope hold them too, in the
        // same types (docs/adr/0171).
        let elt = self.envelope_parts_lt();
        let envelope_parts = self.envelope_parts_name();
        format!(
            "{marker}{envelope_marker}\
             impl{lt} {envelope} for {parts}{lt} {{\n{items}}}\n\n\
             impl{lt} {trait_name} for {parts}{lt} {{\n{body}{writes}}}\n\n\
             impl{elt} {envelope} for {envelope_parts}{elt} {{\n{items}}}\n\n",
            envelope_marker = self.marked(elt, &format!("{envelope_parts}{elt}")),
            envelope = self.envelope_trait(),
            trait_name = self.trait_name,
        )
    }

    /// `{Codec}Parts::encode`, and, where the build reads the codec by its
    /// table, `{Codec}Parts::of`, the one way a consumer's value reaches that
    /// table; for such a codec with a variant, `{Codec}EnvelopeParts::of` too.
    fn parts_of_definition(&self) -> String {
        let fields: Vec<String> = self
            .m()
            .fields
            .iter()
            .filter(|field| self.has_accessor(field))
            .map(|field| {
                let accessor = self.accessor(field);
                let into = if self.optional(field) { ".into()" } else { "" };
                format!("            {accessor}: src.{accessor}(){into},\n")
            })
            .chain(self.encode.roles.groups.iter().map(|group| {
                let accessor = self.group_accessor(group);
                format!("            {accessor}: src.{accessor}(),\n")
            }))
            .collect();
        let variant = self.m().variant.is_some();
        let members = if variant {
            format!("{}            body: src.body(),\n", fields.concat())
        } else {
            fields.concat()
        };
        let of = |source: &str, lt: &str, members: &str| {
            let held = if lt.is_empty() { "&S" } else { "&'a S" };
            // A codec that presents nothing reads nothing off its source.
            let src = if members.is_empty() { "_src" } else { "src" };
            format!(
                "\x20   /// The parts of what `src` says, each accessor of [`{source}`] read\n\
                 \x20   /// once: the one way a consumer's value reaches the encode\n\
                 \x20   /// (docs/adr/0180, D5).\n\
                 \x20   pub fn of<S: {source} + ?Sized>({src}: {held}) -> Self {{\n\
                 \x20       Self {{\n{members}\x20       }}\n\
                 \x20   }}\n"
            )
        };
        let lt = self.parts_lt();
        // docs/adr/0232: a consumer's value reaches the writer where it lies,
        // so the parts are one form of the value and nothing is read into them.
        let parts_of = if self.in_place() {
            String::new()
        } else {
            format!("{}\n", of(&self.source_name(), lt, &members))
        };
        let mut out = format!(
            "#[allow(dead_code)]\n\
             impl{lt} {parts}{lt} {{\n\
             {parts_of}\
             \x20   /// Encode the parts into the caller-owned sink: the bytes the codec's\n\
             \x20   /// `encode` writes for the value they hold, by the form the build gives\n\
             \x20   /// the codec.\n\
             \x20   pub fn encode<K: SceSink>(&self, w: &mut K{params}) -> {result} {{\n\
             \x20       {wire}::encode_form(self, w{args})\n\
             \x20   }}\n\
             }}\n\n",
            parts = self.parts_name(),
            params = self.input_params(),
            result = self.write_result("K"),
            wire = wire_name(self.name()),
            args = self.input_args(),
        );
        if variant && !self.in_place() {
            let elt = self.envelope_parts_lt();
            out.push_str(&format!(
                "#[allow(dead_code)]\n\
                 impl{elt} {envelope_parts}{elt} {{\n{of}}}\n\n",
                of = of(&self.envelope_source_name(), elt, &fields.concat()),
                envelope_parts = self.envelope_parts_name(),
            ));
        }
        out
    }

    /// `{Codec}Parts::VACANT`, the least value of the parts ([`Vacant`]),
    /// where the build decides one; nothing otherwise.
    fn vacant_definition(&self) -> String {
        let Some(vacant) = vacant_of(self.m(), self.input.imports, &self.encode) else {
            return String::new();
        };
        let mut members = String::new();
        // docs/adr/0180, amendment of 2026-12-18: no identity written from a
        // field of its own, and no list where the parts hold none.
        for kept in &self.kept {
            members.push_str(&format!(
                "\x20       {}: {RUNTIME_CODEC}::Maybe::none(),\n",
                kept.member
            ));
        }
        for (place, member) in &vacant.members {
            let field = &self.m().fields[*place];
            if tail_of(field) == Some(TlvTail::Unlisted) {
                continue;
            }
            let value = match member {
                VacantMember::Zero(literal) => (*literal).to_string(),
                VacantMember::Absent => format!("{RUNTIME_CODEC}::Maybe::none()"),
                VacantMember::Empty => format!("<{}>::empty()", self.parts_value_type(field)),
                VacantMember::Body => format!("<{}>::VACANT", self.parts_value_type(field)),
            };
            members.push_str(&format!("\x20       {}: {value},\n", self.accessor(field)));
        }
        if let Some(chosen) = &vacant.arm {
            let arms = self.arms();
            let arm = &arms[chosen.index];
            let body = format!("<{}>::VACANT", arm.child.parts_type);
            let parts_body = self.parts_body_name();
            let value = if arm.value.is_some() {
                format!("{parts_body}::{}({body})", arm.variant_name)
            } else {
                // The tag is made by the check every tag of the arm is made
                // by, run where the constant is: a tag the arm does not admit
                // stops the build, never a run.
                let tag = format!(
                    "match {unknown}::new({tag}) {{ Some(_t) => _t, None => panic!(\"a tag no arm names\") }}",
                    unknown = self.unknown_tag_type(),
                    tag = chosen.tag,
                );
                self.default_of(&parts_body, &format!("tag: {tag}, body: {body}"))
            };
            members.push_str(&format!("\x20       body: {value},\n"));
        }
        let lt = self.parts_lt();
        format!(
            "#[allow(dead_code)]\n\
             impl{lt} {parts}{lt} {{\n\
             \x20   /// The least value of `{name}`'s parts: every number zero, every\n\
             \x20   /// element a gate decides absent, every list, byte string and text\n\
             \x20   /// empty, each body its own least value and the arm of the variant\n\
             \x20   /// whose body has one (docs/adr/0180, amendment of 2026-12-13). A\n\
             \x20   /// constant, which a writer fills a place no read reads with, as a\n\
             \x20   /// slot of a list it stages: the build decided each fact a\n\
             \x20   /// constructor of it would check.\n\
             \x20   pub const VACANT: Self = Self {{\n{members}\x20   }};\n\
             }}\n\n",
            name = self.name(),
            parts = self.parts_name(),
        )
    }

    fn text(&self) -> Result<String, Unsupported> {
        let mut out = String::new();
        out.push_str(&self.law_definitions());
        out.push_str(&self.group_definitions());
        out.push_str(&self.body_enum_definition());
        out.push_str(&self.overrides_definition());
        out.push_str(&self.form_definition());
        out.push_str(&self.reference_impl());
        out.push_str(&self.source_definition());
        out.push_str(&self.parts_definition());
        out.push_str(&self.parts_impl());
        out.push_str(&self.parts_of_definition());
        out.push_str(&self.vacant_definition());
        out.push_str(&self.impls());
        out.push_str(&self.encode_impl()?);
        Ok(out)
    }

    /// Whether the source presents `field` by an accessor of its own: it is
    /// presented or stated, and no group holds it.
    fn has_accessor(&self, field: &CodecField) -> bool {
        self.encode.presents_alone(field)
    }

    /// The names a form writes by: `write_form_in` with the flags a parent sets
    /// where the codec has any ([`Self::overridable`]), and `write_form`
    /// otherwise; the parameter of those flags and its argument.
    fn write_names(&self) -> (&'static str, String, &'static str) {
        if self.overridable().is_empty() {
            ("write_form", String::new(), "")
        } else {
            (
                "write_form_in",
                format!(", over: &{}", self.overrides_name()),
                ", over",
            )
        }
    }

    /// The write methods the form trait declares (docs/adr/0180, D5): the
    /// write of the value by the form the build gives the codec, with the
    /// flags a parent sets where it has any, provided where the codec is read
    /// where it lies ([`Self::provided_write_items`]). The codec's encode
    /// writes every form by `write_form`. A parent measures a body it holds by
    /// the `size_of` of the body's wire (`measure_encoded`, docs/adr/0200), so
    /// the trait carries no count of its own.
    fn form_write_items(&self) -> String {
        let params = self.input_params();
        let args = self.input_args();
        let result = self.write_result("K");
        if self.in_place() {
            return self.provided_write_items();
        }
        let doc =
            "\x20   /// Write the value into `w` by the form the build gives the codec: its\n\
                   \x20   /// printed body, or its table. A parent writes a value it holds\n\
                   \x20   /// through this, whatever form the value is in.\n";
        if self.overridable().is_empty() {
            format!(
                "{doc}\x20   fn write_form<K: SceSink>(&self, w: &mut K{params}) -> {result};\n"
            )
        } else {
            let overrides = self.overrides_name();
            format!(
                "\x20   /// [`Self::write_form`] with the flags a parent sets in place of the\n\
                 \x20   /// ones the value holds.\n\
                 \x20   fn write_form_in<K: SceSink>(&self, w: &mut K{params}, over: &{overrides}) -> {result};\n\n\
                 {doc}\
                 \x20   #[inline]\n\
                 \x20   fn write_form<K: SceSink>(&self, w: &mut K{params}) -> {result} {{\n\
                 \x20       self.write_form_in(w{args}, &{overrides}::default())\n\
                 \x20   }}\n"
            )
        }
    }

    /// The write methods the source trait of a codec read where it lies
    /// provides (docs/adr/0232): its printed body, `{Codec}Wire::write_printed`
    /// (`write_printed_in` with the flags a parent sets), which reads the
    /// value's accessors where it lies. Every type that implements the trait,
    /// a consumer's and the codec's own forms alike, is written by it, so no
    /// impl prints a write. Hidden: a consumer's type implements the accessors
    /// alone.
    fn provided_write_items(&self) -> String {
        let params = self.input_params();
        let args = self.input_args();
        let result = self.write_result("K");
        let wire = wire_name(self.name());
        let doc = "\x20   /// Write the value into `w` by the codec's printed body, which reads\n\
                   \x20   /// each accessor where the value lies. A parent writes a value it\n\
                   \x20   /// holds through this, whatever type holds it.\n";
        if self.overridable().is_empty() {
            return format!(
                "{doc}\
                 \x20   #[doc(hidden)]\n\
                 \x20   #[inline]\n\
                 \x20   fn write_form<K: SceSink>(&self, w: &mut K{params}) -> {result} {{\n\
                 \x20       {wire}::write_printed(self, w{args})\n\
                 \x20   }}\n"
            );
        }
        let overrides = self.overrides_name();
        format!(
            "\x20   /// [`Self::write_form`] with the flags a parent sets in place of the\n\
             \x20   /// ones the value holds.\n\
             \x20   #[doc(hidden)]\n\
             \x20   #[inline]\n\
             \x20   fn write_form_in<K: SceSink>(&self, w: &mut K{params}, over: &{overrides}) -> {result} {{\n\
             \x20       {wire}::write_printed_in(self, w{args}, over)\n\
             \x20   }}\n\n\
             {doc}\
             \x20   #[doc(hidden)]\n\
             \x20   #[inline]\n\
             \x20   fn write_form<K: SceSink>(&self, w: &mut K{params}) -> {result} {{\n\
             \x20       self.write_form_in(w{args}, &{overrides}::default())\n\
             \x20   }}\n"
        )
    }

    /// The write methods of the impl of the form trait for `form` (`None` for
    /// the parts): by the codec's table where the build reads it by one
    /// (docs/adr/0180, D5), the owned value's through its profile's
    /// `{Codec}Write`, which states the profile to the table. Where the build
    /// prints the codec, no impl writes: the source trait provides the one
    /// write (docs/adr/0232).
    fn form_writes(&self, form: Option<Form>) -> String {
        if self.in_place() {
            return String::new();
        }
        let params = self.input_params();
        let args = self.input_args();
        let result = self.write_result("K");
        let (name, over_param, over_arg) = self.write_names();
        let body = if form == Some(Form::Owned) {
            format!(
                "<S as {}Write>::write_by_form(self, w{args}{over_arg})",
                self.name()
            )
        } else {
            self.table_write("self")
        };
        // docs/adr/0180, D8: a write by the codec's table is one call of the
        // runtime's entry point, inlined wherever it is called.
        format!(
            "\x20   #[inline(always)]\n\
             \x20   fn {name}<K: SceSink>(&self, w: &mut K{params}{over_param}) -> {result} {{\n\
             \x20       {body}\n\
             \x20   }}\n"
        )
    }

    /// The runtime's write of `value` into `w` by the codec's table: the one
    /// that answers the sink's error alone for a codec whose encode is total
    /// (docs/adr/0065), handed the flags a parent sets where the codec has any
    /// ([`Self::table_set`]).
    fn table_write(&self, value: &str) -> String {
        let total = if self.may_fail() { "" } else { "_total" };
        if self.overridable().is_empty() {
            format!("::sce_forge_runtime::table::write{total}({value}, w)")
        } else {
            format!(
                "::sce_forge_runtime::table::write{total}_setting({value}, w, {})",
                self.table_set()
            )
        }
    }

    /// The flags a parent sets, as the table's write is handed them: each one
    /// the parameter `over` sets, on the row of its carrier, by the bits of
    /// the carrier's number it is (docs/adr/0065 §6 R7). The profile's
    /// `{Codec}Write`, printed in the codec's module, hands its table the same.
    fn table_set(&self) -> String {
        let flags: Vec<String> = self
            .overridable()
            .iter()
            .map(|(carrier, def)| {
                let row = self
                    .m()
                    .fields
                    .iter()
                    .position(|f| f.id == carrier.id)
                    .expect("a flag's carrier is a field of its codec");
                let bits = flag_bits(def.bit, def.width);
                format!(
                    "over.{member}.map(|set| ::sce_forge_runtime::table::SetFlag {{ row: {row}, flag: 0x{bits:X}, set }})",
                    member = self.override_member(carrier, &def.name)
                )
            })
            .collect();
        format!("&[{}]", flags.join(", "))
    }

    /// `{Codec}Form`: the trait every form of the codec's own value is read
    /// and written through (docs/adr/0180, D5), sealed by the runtime's
    /// `__private::Form`. For a codec with a variant the fields beside the arm
    /// are a trait of their own, which an arm's entry reads them through
    /// (docs/adr/0171).
    fn form_definition(&self) -> String {
        let mut items = String::new();
        for element in &self.encode.elements {
            let field = element.field;
            items.push_str(&format!(
                "    /// The `{id}` field.\n    fn {accessor}(&self) -> {ty};\n",
                id = field.id,
                accessor = self.accessor(field),
                ty = self.accessor_type(field),
            ));
        }
        for group in &self.encode.roles.groups {
            items.push_str(&format!(
                "    /// The fields `{gate}` decides, held together (docs/adr/0065 §6 R4).\n    fn {accessor}(&self) -> {ty};\n",
                gate = gates_label(group),
                accessor = self.group_accessor(group),
                ty = self.group_accessor_type(group),
            ));
        }
        items.push_str(&self.kept_declarations());
        let writes = self.form_write_items();
        if self.in_place() {
            return self.source_trait_definition(&items, &writes);
        }
        let head = "// ── Form (docs/adr/0180, D5) ─────────────────────────────────────────\n";
        let sealed = format!(
            "/// Sealed: the codec's own unit alone implements it, for its value, its view\n\
             /// and its parts, so no writer is generic over a consumer's type; a\n\
             /// consumer's value reaches the encode through [`{source}`], by filling the\n\
             /// parts ([`{parts}::of`]).\n\
             #[doc(hidden)]\n",
            source = self.source_name(),
            parts = self.parts_name(),
        );
        if self.m().variant.is_none() {
            return format!(
                "{head}\
                 /// The forms of `{name}` its printed body writes, each read through these\n\
                 /// accessors and written by the form the build gives the codec. A length,\n\
                 /// a count or the flag a gated field is announced by is not among them;\n\
                 /// the encode computes those from what is.\n\
                 {sealed}\
                 pub trait {trait_name}: ::sce_forge_runtime::__private::Form {{\n{items}\n{writes}}}\n\n",
                name = self.name(),
                trait_name = self.trait_name,
            );
        }
        let body = self.per_world("    ", |ty| {
            format!(
                "    /// The arm of the variant this value holds.\n    fn body(&self) -> {ty};\n"
            )
        });
        format!(
            "{head}\
             /// What a form of `{name}` says beside the arm of its variant: its presented\n\
             /// fields, which the entry of an arm (`{name}Wire::encode_{{arm}}`) reads\n\
             /// apart from the arm's body (docs/adr/0171).\n\
             {sealed}\
             pub trait {envelope}: ::sce_forge_runtime::__private::Form {{\n{items}}}\n\n\
             /// The forms of `{name}` its printed body writes: their fields\n\
             /// ([`{envelope}`]) and the arm of the variant each holds, written by the\n\
             /// form the build gives the codec.\n\
             {sealed}\
             pub trait {trait_name}: {envelope} {{\n{body}\n{writes}}}\n\n",
            name = self.name(),
            trait_name = self.trait_name,
            envelope = self.envelope_trait(),
        )
    }

    /// `impl<T: {Trait} + ?Sized> {Trait} for &T`, which lets a list of
    /// references, or a reference to a value, stand for the value.
    fn reference_impl(&self) -> String {
        let mut items = String::new();
        for field in &self.m().fields {
            if !self.has_accessor(field) {
                continue;
            }
            let accessor = self.accessor(field);
            items.push_str(&format!(
                "    fn {accessor}(&self) -> {ty} {{\n        (**self).{accessor}()\n    }}\n",
                ty = self.accessor_type(field),
            ));
        }
        for group in &self.encode.roles.groups {
            let accessor = self.group_accessor(group);
            items.push_str(&format!(
                "    fn {accessor}(&self) -> {ty} {{\n        (**self).{accessor}()\n    }}\n",
                ty = self.group_accessor_type(group),
            ));
        }
        items.push_str(&self.kept_items(|kept| format!("(**self).{}()", kept.member)));
        let params = self.input_params();
        let args = self.input_args();
        let result = self.write_result("K");
        let (name, over_param, over_arg) = self.write_names();
        let writes = format!(
            "    #[inline]\n    fn {name}<K: SceSink>(&self, w: &mut K{params}{over_param}) -> {result} {{\n        (**self).{name}(w{args}{over_arg})\n    }}\n"
        );
        if self.m().variant.is_none() {
            return format!(
                "impl<T: {trait_name} + ?Sized> {trait_name} for &T {{\n{items}{writes}}}\n\n",
                trait_name = self.trait_name,
            );
        }
        let body = self.per_world("    ", |ty| {
            format!("    fn body(&self) -> {ty} {{\n        (**self).body()\n    }}\n")
        });
        format!(
            "impl<T: {envelope} + ?Sized> {envelope} for &T {{\n{items}}}\n\n\
             impl<T: {trait_name} + ?Sized> {trait_name} for &T {{\n{body}{writes}}}\n\n",
            trait_name = self.trait_name,
            envelope = self.envelope_trait(),
        )
    }

    /// `{Codec}Source` (and `{Codec}EnvelopeSource`) of a codec whose writer
    /// reads a consumer's value where it lies (docs/adr/0232): the trait every
    /// form of the codec's value is written through, unsealed, which a
    /// consumer's type implements as the codec's own value, view and parts do.
    /// Its accessors are `items`, as [`Self::form_definition`] prints them,
    /// and its writes `writes` ([`Self::form_write_items`]), each provided.
    /// `{Codec}Form` (and `{Codec}EnvelopeForm`) is its other name, hidden,
    /// which every write of the codec and of a codec that holds it names, so
    /// the one writer is printed whichever the codec's source is.
    fn source_trait_definition(&self, items: &str, writes: &str) -> String {
        let head = "// ── Source (docs/adr/0232) ───────────────────────────────────────────\n";
        let source = self.source_name();
        let trait_name = &self.trait_name;
        let read = "/// The codec's writer reads each accessor once where the value lies and\n\
                    /// builds no parts (docs/adr/0232). A consumer's type implements it, as\n\
                    /// the codec's own value, view and parts do. A length, a count or the\n\
                    /// flag a gated field is announced by is not among them; the encode\n\
                    /// computes those from what is.\n";
        if self.m().variant.is_none() {
            return format!(
                "{head}\
                 /// What a value of `{name}` says: its presented fields.\n\
                 {read}\
                 pub trait {source} {{\n{items}\n{writes}}}\n\n\
                 #[doc(hidden)]\n\
                 pub use self::{source} as {trait_name};\n\n",
                name = self.name(),
            );
        }
        let body = self.per_world("    ", |ty| {
            format!(
                "    /// The arm of the variant this value holds.\n    fn body(&self) -> {ty};\n"
            )
        });
        format!(
            "{head}\
             /// What a value of `{name}` says beside the arm of its variant: its\n\
             /// presented fields, which the entry of an arm (`{name}Wire::encode_{{arm}}`)\n\
             /// reads apart from the arm's body (docs/adr/0171).\n\
             {read}\
             pub trait {envelope_source} {{\n{items}}}\n\n\
             /// What a value of `{name}` says: its presented fields\n\
             /// ([`{envelope_source}`]) and the arm of its variant it holds, each\n\
             /// arm's body a source of the arm's codec.\n\
             pub trait {source}: {envelope_source} {{\n{body}\n{writes}}}\n\n\
             #[doc(hidden)]\n\
             pub use self::{envelope_source} as {envelope};\n\n\
             #[doc(hidden)]\n\
             pub use self::{source} as {trait_name};\n\n",
            name = self.name(),
            envelope_source = self.envelope_source_name(),
            envelope = self.envelope_trait(),
        )
    }

    /// `{Codec}Source` (and `{Codec}EnvelopeSource` for a codec with a variant):
    /// what a consumer's type implements to say a value, each field in the
    /// type its parts hold it in, so a value is read into the parts by one
    /// call of each accessor (`{Codec}Parts::of`) and is written by no other
    /// way (docs/adr/0180, D5).
    fn source_definition(&self) -> String {
        // docs/adr/0232: the form trait is the source trait a consumer's type
        // implements ([`Self::source_trait_definition`]).
        if self.in_place() {
            return String::new();
        }
        let mut items = String::new();
        for field in &self.m().fields {
            if !self.has_accessor(field) {
                continue;
            }
            items.push_str(&format!(
                "    /// The `{id}` field.\n    fn {accessor}(&self) -> {ty};\n",
                id = field.id,
                accessor = self.accessor(field),
                ty = self.source_accessor_type(field),
            ));
        }
        for group in &self.encode.roles.groups {
            items.push_str(&format!(
                "    /// The fields `{gate}` decides, held together (docs/adr/0065 §6 R4).\n    fn {accessor}(&self) -> {ty};\n",
                gate = gates_label(group),
                accessor = self.group_accessor(group),
                ty = elided(&self.group_parts(group).1),
            ));
        }
        let head = "// ── Source (ADR 0058) ────────────────────────────────────────────────\n";
        let way_in = format!(
            "/// A consumer's type implements it, and its value reaches the encode through\n\
             /// the parts it fills ([`{parts}::of`]), the one way in. A length, a count or\n\
             /// the flag a gated field is announced by is not among them; the encode\n\
             /// computes those from what is.\n",
            parts = self.parts_name(),
        );
        if self.m().variant.is_none() {
            return format!(
                "{head}\
                 /// What a value of `{name}` says: its presented fields, each in the type\n\
                 /// its parts hold it in.\n\
                 {way_in}\
                 pub trait {source} {{\n{items}}}\n\n",
                name = self.name(),
                source = self.source_name(),
            );
        }
        format!(
            "{head}\
             /// What a value of `{name}` says beside the arm of its variant: its presented\n\
             /// fields, each in the type its parts hold it in.\n\
             {way_in}\
             pub trait {envelope} {{\n{items}}}\n\n\
             /// What a value of `{name}` says: its presented fields ([`{envelope}`]) and\n\
             /// the arm of its variant it holds, as its parts hold it.\n\
             pub trait {source}: {envelope} {{\n\
             \x20   /// The arm of the variant this value holds.\n\
             \x20   fn body(&self) -> {body}{lt};\n\
             }}\n\n",
            name = self.name(),
            source = self.source_name(),
            envelope = self.envelope_source_name(),
            body = self.parts_body_name(),
            lt = anon(self.body_lt()),
        )
    }

    /// Every form of the codec's own value that says what it holds: the value
    /// and its view. A codec that has a storage profile holds its value at any
    /// of them, which one impl answers for, the eager form among them; any
    /// other holds it plainly.
    fn impls(&self) -> String {
        let mut out = self.impl_for(if self.input.owned {
            Form::Owned
        } else {
            Form::Builder
        });
        if self.input.view_lifetime.is_some() {
            out.push_str(&self.impl_for(Form::View));
        }
        out
    }

    /// The `impl` of the form trait for one form of the codec, marked as a
    /// form of the codec's own. The owned form is one at every profile whose
    /// `{Codec}Write` says how it is written, which holds every child it
    /// holds to its own.
    fn impl_for(&self, form: Form) -> String {
        let storage = RUNTIME_CODEC;
        let mut items = String::new();
        for group in &self.encode.roles.groups {
            items.push_str(&format!(
                "    fn {accessor}(&self) -> {ty} {{\n        {read}\n    }}\n",
                accessor = self.group_accessor(group),
                ty = self.group_accessor_type(group),
                read = self.group_read(group, Some(form)),
            ));
        }
        for field in &self.m().fields {
            if !self.has_accessor(field) {
                continue;
            }
            let accessor = self.accessor(field);
            let gated = field.present_if.is_some();
            // What a gated field is read through: every form holds it in the
            // runtime's `Maybe`, whose presence a codec's table states
            // (docs/adr/0180, D2), lent as an `Option` of a reference.
            let lend = "as_option";
            // A list or an embedded body is lent, a scalar copied or reborrowed.
            // An owned form holds its text, bytes and lists in the storage
            // profile's containers, which it reads through their traits.
            let read = if self.stated(field) {
                // The number the wire holds beside content that is not there.
                format!(
                    "if {} {{ Some(self.{accessor}) }} else {{ None }}",
                    self.absent_content(field)
                )
            } else if field.is_embed() {
                if gated {
                    format!("self.{accessor}.{lend}()")
                } else {
                    format!("&self.{accessor}")
                }
            } else if self.child(field).is_some() {
                // A list's entries with their count (docs/adr/0065 §6 R2). The
                // builder's inline list is sized to the bound, which its type
                // proves; the view and the owned form hold a `Bounded`, the owned
                // one around its profile's list, read as a slice. A builder's
                // list of one entry or more is a `Bounded` too (R7).
                // A list held to its law is walked through it (docs/adr/0065 §6 R8).
                let builder_holds_bounded =
                    codec_totality::list_least(field) > 0 || self.lawful(field);
                let owned = self.walk_of(field, true);
                let walk = self.walk_of(field, false);
                match (form, gated) {
                    (Form::Builder, true) if !builder_holds_bounded => {
                        format!("self.{accessor}.{lend}().map({storage}::BoundedIter::from)")
                    }
                    (Form::Builder, false) if !builder_holds_bounded => {
                        format!("{storage}::BoundedIter::from(&self.{accessor})")
                    }
                    (Form::Owned, true) => {
                        format!("self.{accessor}.{lend}().map(|_l| _l.{owned})")
                    }
                    (Form::Owned, false) => format!("self.{accessor}.{owned}"),
                    (_, true) => format!("self.{accessor}.{lend}().map(|_l| _l.{walk})"),
                    (_, false) => format!("self.{accessor}.{walk}"),
                }
            } else if form == Form::Owned
                && matches!(field.sce_type, SceType::Bytes | SceType::String)
            {
                if gated {
                    format!(
                        "self.{accessor}.{lend}().map({})",
                        self.owned_text_read_fn(field)
                    )
                } else {
                    self.owned_text_read(field, &format!("self.{accessor}"))
                }
            } else if gated {
                // A scalar is copied out of the `Maybe` that holds it.
                format!("self.{accessor}.{lend}().copied()")
            } else {
                format!("self.{accessor}")
            };
            items.push_str(&format!(
                "    fn {accessor}(&self) -> {ty} {{\n        {read}\n    }}\n",
                ty = self.accessor_type(field),
            ));
        }
        // A form that holds the chain as its list holds every entry in it, and
        // no field of its own (docs/adr/0180, amendment of 2026-12-18).
        items.push_str(&self.kept_items(|kept| {
            format!(
                "None::<&{}>",
                self.child_of_plan(&kept.alias)
                    .parts_type
                    .replace("'a", "'static")
            )
        }));
        let body = if self.m().variant.is_some() {
            // The arm the value holds, each body lent.
            let enum_name = self.body_enum();
            let variant = format!("{}{}", self.name(), form.variant_suffix());
            let mut arms = String::new();
            for arm in self.arms() {
                arms.push_str(&arm.cfg_line("            "));
                if arm.value.is_some() {
                    arms.push_str(&format!(
                        "            {variant}::{name}(_b) => {enum_name}::{name}(_b),\n",
                        name = arm.variant_name,
                    ));
                } else {
                    arms.push_str(&format!(
                        "            {} => {},\n",
                        self.default_of(&variant, "tag, body"),
                        self.default_of(&enum_name, "tag: *tag, body"),
                    ));
                }
            }
            arms.push_str(
                &self.crossed_arm(&variant, &format!("{enum_name}::{RUST_CROSSED}(_c.lend())")),
            );
            self.per_world("    ", |ty| {
                format!(
                    "    fn body(&self) -> {ty} {{\n        match &self.body {{\n{arms}        }}\n    }}\n"
                )
            })
        } else {
            String::new()
        };
        let writes = self.form_writes(Some(form));
        let name = self.name();
        // The generics of each impl and the type they are for.
        let (generics, ty) = match form {
            Form::Builder => (self.lt().to_string(), format!("{name}{}", self.lt())),
            Form::View => {
                let lt = self.input.view_lifetime.unwrap_or_default();
                (lt.to_string(), format!("{name}View{lt}"))
            }
            Form::Owned => (format!("<S: {name}Write>"), format!("{name}Owned<S>")),
        };
        let marker = self.marked(&generics, &ty);
        if self.m().variant.is_none() {
            return format!(
                "{marker}impl{generics} {trait_name} for {ty} {{\n{items}{writes}}}\n\n",
                trait_name = self.trait_name,
            );
        }
        // The fields in the envelope's impl and the arm in the form's
        // (docs/adr/0171).
        format!(
            "{marker}impl{generics} {envelope} for {ty} {{\n{items}}}\n\n\
             impl{generics} {trait_name} for {ty} {{\n{body}{writes}}}\n\n",
            envelope = self.envelope_trait(),
            trait_name = self.trait_name,
        )
    }

    // ── the encode ───────────────────────────────────────────────────

    fn encode_impl(&self) -> Result<String, Unsupported> {
        let params = self.input_params();
        let args = self.input_args();
        let form = &self.trait_name;
        let wire = wire_name(self.name());
        let measure = if self.given_inputs().next().is_none() {
            let write = format!("<S as {form}>::write_form");
            format!(
                "\n{}",
                measure_impl_of(
                    &wire,
                    "",
                    form,
                    ("encode_form", write.as_str()),
                    Some("Self::size_of"),
                    self.input.inline_encode,
                    self.may_fail(),
                )
            )
        } else {
            String::new()
        };
        // Where the build reads the codec by its table, every form of its
        // value is written by the table (`{Codec}Form::write_form`), and no
        // printed writer is printed (docs/adr/0180, D5): the table's one write
        // counts the value before it writes, and makes every refusal in that
        // count, so a refused value leaves the caller's sink as it was. Where
        // it prints the codec, the one printed body writes every form, after a
        // count that finds a refusal from inside a codec it holds before the
        // first byte is written into the caller's sink: both forms keep the one
        // contract by the same order, a count, then the write.
        let (encode, writes, head) = if self.input.table_route {
            // Each refusal the table's write makes is the encode's, recorded
            // as written as the printed body records each it writes.
            for (kind, element) in self.input.table_refusals {
                self.refuse(*kind, element);
            }
            (
                format!("\x20       src.write_form(w{args})\n"),
                format!("{}{}", self.size_functions(), self.end_functions()),
                None,
            )
        } else {
            // A codec whose writes before its variant's body are read off its
            // fields alone prints them as a function of their own
            // (docs/adr/0126).
            let (body, envelope, head) = match self.envelope_at() {
                Some(at) => {
                    let (body, function, call) = self.write_apart(at);
                    (body, function, Some(call))
                }
                None => (self.write_body(), String::new(), None),
            };
            // A refusal from inside a codec the value holds is found by the size,
            // which makes every refusal the write makes (docs/adr/0200).
            let guard = if self.children_can_refuse() {
                format!("\x20       Self::size_of(src{args})?;\n")
            } else {
                String::new()
            };
            (
                format!("{guard}\x20       Self::write_printed(src, w{args})\n"),
                format!(
                    "{}{envelope}\n{}{}",
                    self.write_functions(&body),
                    self.size_functions(),
                    self.end_functions()
                ),
                head,
            )
        };
        let refused = if self.may_fail() {
            "\x20   /// `src` holds, and a value the encoding cannot carry is refused\n\
             \x20   /// before the first byte is written.\n"
        } else {
            "\x20   /// `src` holds. Every value `src` can hold has a frame, so the\n\
             \x20   /// only error is the sink's (docs/adr/0065).\n"
        };
        let inputs = self.input_functions();
        let tag_of = self.tag_of_function();
        let result = self.write_result("K");
        // docs/adr/0180, D8: the encode of a codec its table writes is one
        // call of its form's write, inlined wherever it is called.
        let encode_attr = if self.input.table_route {
            "\x20   #[inline(always)]\n"
        } else {
            ""
        };
        let assemble = |entries: &str| {
            format!(
            "/// The codec `{name}` itself: what writes a form of its value (its value,\n\
             /// its view or its parts, [`{parts}`]), holding no value and naming no\n\
             /// storage profile. A parent and every form write through it, so a\n\
             /// profile that cannot hold some field is never asked for here\n\
             /// (docs/adr/0077 §7).\n\
             #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]\n\
             pub struct {wire};\n\n\
             #[allow(dead_code)]\n\
             impl {wire} {{\n\
             \x20   /// Encode the value `src` holds into the caller-owned sink: the bytes\n\
             \x20   /// `{name}::encode` writes for it. A length, a count or a gate flag is\n\
             \x20   /// computed from what\n\
             {refused}\
             {encode_attr}\
             \x20   pub fn encode_form<S: {form} + ?Sized, K: SceSink>(src: &S, w: &mut K{params}) -> {result} {{\n\
             {encode}\
             \x20   }}\n\n\
             {inputs}\
             {tag_of}\
             {writes}\
             {entries}\
             }}\n\
             {measure}",
            name = self.name(),
            parts = self.parts_name(),
        )
        };
        // The entries of the arms join the functions the codec writes on its
        // wire, whose names they must not take (docs/adr/0171).
        let own = inherent_functions(&assemble(""), &wire);
        let entries = self.arm_entries(head.as_deref(), own)?;
        Ok(assemble(&entries))
    }

    /// `size_of` (docs/adr/0200): the bytes `encode_form` writes for
    /// `src`, found without writing them, and the refusal the encode would give
    /// where it can refuse one. Public, so a caller reserves the exact window,
    /// and what a parent measures a body it holds by, and what the encode's
    /// guard and `sce_forge_runtime::codec::measure` run.
    ///
    /// It is the program the write runs with each write replaced by the width
    /// it adds (`Plan::sizing`): a fixed field its bytes, a VLE the runtime's one
    /// `vle_width` out of line, a byte string or a text its length, and a codec
    /// the value holds its own `size_of`. A codec every write of which has a
    /// width the plan states is that constant. A codec the build writes by its
    /// table has no printed program: its size is its table's write run into a
    /// sink that counts, which walks the one walker of every table and copies no
    /// writer (docs/adr/0180, D5).
    ///
    /// The size takes what the write takes. A codec with flags a parent sets
    /// ([`Self::overridable`]) has `size_of_in`, the size of
    /// `write_printed_in` with those flags, and `size_of` is that with none
    /// set, as `write_printed` is: the prologue the two share folds the flags
    /// into the carrier, and a gate test of the size reads the carrier the
    /// write reads.
    fn size_functions(&self) -> String {
        let form = &self.trait_name;
        let params = self.input_params();
        let args = self.input_args();
        let may_fail = self.may_fail();
        let ret = if may_fail {
            "Result<usize, CodecError>"
        } else {
            "usize"
        };
        let overrides = self.overrides_name();
        let overridden = !self.overridable().is_empty();
        let (sized, over_param) = if overridden {
            ("size_of_in", format!(", over: &{overrides}"))
        } else {
            ("size_of", String::new())
        };
        let doc = "\x20   /// The bytes [`Self::encode_form`] writes for `src`, found without\n\
                   \x20   /// writing them: the sum of the widths of its fields, each codec it\n\
                   \x20   /// holds by its own `size_of` (docs/adr/0200).\n";
        // Where a parent sets a flag, `size_of` is the size with none set and
        // the function the body is printed in is `size_of_in`.
        let (head, own_doc) = if overridden {
            (
                format!(
                    "{doc}\
                     \x20   #[inline]\n\
                     \x20   pub fn size_of<S: {form} + ?Sized>(src: &S{params}) -> {ret} {{\n\
                     \x20       Self::size_of_in(src{args}, &{overrides}::default())\n\
                     \x20   }}\n\n"
                ),
                "\x20   /// [`Self::size_of`] with the flags a parent sets in place of the\n\
                 \x20   /// ones `src` holds, the size of `write_printed_in`.\n",
            )
        } else {
            (String::new(), doc)
        };
        if self.input.table_route {
            let (_, run, out) = counted(
                &if overridden {
                    format!("src.write_form_in(&mut _c{args}, over)")
                } else {
                    format!("src.write_form(&mut _c{args})")
                },
                may_fail,
            );
            return format!(
                "{head}{own_doc}\
                 \x20   pub fn {sized}<S: {form} + ?Sized>(src: &S{params}{over_param}) -> {ret} {{\n\
                 \x20       let mut _c = ::sce_forge_runtime::codec::CountSink::new();\n\
                 \x20       {run}\n\
                 \x20       {out}\n\
                 \x20   }}\n"
            );
        }
        if let Some(bytes) = self.constant_size() {
            // Nothing a value holds moves a width, and no flag a parent sets
            // does: the size is the constant, and a parent that holds the codec
            // folds it.
            let mut used = vec!["let _ = src;".to_string()];
            used.extend(
                self.given_inputs()
                    .map(|input| format!("let _ = {};", Self::input_name(input))),
            );
            if overridden {
                used.push("let _ = over;".to_string());
            }
            let used: String = used.iter().map(|l| format!("\x20       {l}\n")).collect();
            let inline = write_attribute(self.input.inline_encode);
            return format!(
                "{head}{own_doc}\
                 {inline}\
                 \x20   pub fn {sized}<S: {form} + ?Sized>(src: &S{params}{over_param}) -> {ret} {{\n\
                 {used}\
                 \x20       {bytes}\n\
                 \x20   }}\n"
            );
        }
        let body = indent(&self.size_lines(&self.encode.program), 8);
        let inline = write_attribute(self.input.inline_encode);
        // A value the write reads for its bytes alone (a carrier's bits, an
        // input it states) is read by the prologue the size shares with the
        // write, and the size reads it no further: the carrier's bits are
        // folded, the flags a parent sets among them, and read where a gate
        // test reads them.
        let allow = "\x20   #[allow(unused_variables, unused_assignments)]\n";
        format!(
            "{head}{own_doc}\
             {inline}\
             {allow}\
             \x20   pub fn {sized}<S: {form} + ?Sized>(src: &S{params}{over_param}) -> {ret} {{\n\
             {body}\
             \x20   }}\n"
        )
    }

    /// The statements of a size of `program` (docs/adr/0200): the prologue the
    /// write runs, each write as the width it adds to `_n`, and the answer.
    fn size_lines(&self, program: &[Write<'_>]) -> Vec<String> {
        self.sizing.set(true);
        let mut written: Vec<String> = Vec::new();
        self.write_wire(program, &mut written);
        self.sizing.set(false);
        let written = merge_widths(written);
        let answer = |n: &str| {
            if self.may_fail() {
                format!("Ok({n})")
            } else {
                n.to_string()
            }
        };
        if self.m().fields.is_empty() && self.m().variant.is_none() {
            let mut lines = written;
            lines.push(answer("0"));
            return lines;
        }
        let mut lines = vec!["let mut _n: usize = 0;".to_string()];
        lines.extend(written);
        lines.push(answer("_n"));
        lines
    }

    /// The size of the codec where every write of its program has a width
    /// the plan states, and its encode refuses nothing: a fixed field, a byte of
    /// a positional frame, a whole fixed field. `None` where one width depends
    /// on what a value holds, or the encode can refuse a value, whose refusals
    /// the size then finds.
    fn constant_size(&self) -> Option<u64> {
        if self.may_fail() {
            return None;
        }
        let mut bytes = 0u64;
        for write in &self.encode.program {
            bytes += match write {
                Write::Byte { .. } => 1,
                Write::Whole(field) => u64::from(
                    crate::forge::bit_layout::BitSpan::of(field, self.m().default_endian)?.bytes,
                ),
                Write::Streamed {
                    field,
                    guard: Guard::Always,
                    list: None,
                } => match field.bit_size {
                    BitSize::Fixed { bits } => u64::from(bits.div_ceil(8)),
                    _ => return None,
                },
                _ => return None,
            };
        }
        Some(bytes)
    }

    /// `write_printed`: the printed body, without the guard a parent has
    /// already made. A codec with flags a parent may set also has
    /// `write_printed_in`, which takes them, and `write_printed` is that with
    /// none set. Each form of the codec's own value is written by it where the
    /// build prints the codec ([`Self::form_writes`]).
    fn write_functions(&self, body: &str) -> String {
        let form = &self.trait_name;
        let params = self.input_params();
        let args = self.input_args();
        let inline = write_attribute(self.input.inline_encode);
        let result = self.write_result("K");
        // docs/adr/0219, amendment of 2026-12-13: the function that holds the
        // body is placed by the sites of the set that write the codec.
        let body_mark = self.body_write_mark();
        if self.overridable().is_empty() {
            return format!(
                "\x20   /// [`Self::encode_form`] without the guard a parent has already made.\n\
                 \x20   #[doc(hidden)]\n\
                 {body_mark}\
                 \x20   pub fn write_printed<S: {form} + ?Sized, K: SceSink>(src: &S, w: &mut K{params}) -> {result} {{\n\
                 {body}\
                 \x20   }}\n"
            );
        }
        let overrides = self.overrides_name();
        format!(
            "\x20   /// [`Self::encode_form`] without the guard a parent has already made.\n\
             \x20   #[doc(hidden)]\n\
             {inline}\
             \x20   pub fn write_printed<S: {form} + ?Sized, K: SceSink>(src: &S, w: &mut K{params}) -> {result} {{\n\
             \x20       Self::write_printed_in(src, w{args}, &{overrides}::default())\n\
             \x20   }}\n\n\
             \x20   /// [`Self::write_printed`] with the flags a parent sets in place of the\n\
             \x20   /// ones `src` holds.\n\
             \x20   #[doc(hidden)]\n\
             {body_mark}\
             \x20   pub fn write_printed_in<S: {form} + ?Sized, K: SceSink>(src: &S, w: &mut K{params}, over: &{overrides}) -> {result} {{\n\
             {body}\
             \x20   }}\n"
        )
    }

    /// The parts of a value whose arm is `arm`, as the entry of an arm of a
    /// codec read by its table makes them (docs/adr/0171): the fields of
    /// `src`, the parts of the envelope, beside the arm's body `body`, its
    /// parts, each held in place. A field held in place is cloned; a field the
    /// parts copy is copied. A default arm's tag is the local `tag`.
    fn parts_of_arm(&self, arm: &Arm) -> String {
        let fields: String = self
            .m()
            .fields
            .iter()
            .filter(|field| self.has_accessor(field))
            .map(|field| {
                let accessor = self.accessor(field);
                if field.is_embed() || self.optional(field) {
                    format!("{accessor}: src.{accessor}.clone(), ")
                } else {
                    format!("{accessor}: src.{accessor}, ")
                }
            })
            .chain(self.encode.roles.groups.iter().map(|group| {
                let accessor = self.group_accessor(group);
                format!("{accessor}: src.{accessor}.clone(), ")
            }))
            .collect();
        let parts_body = self.parts_body_name();
        let held = match arm.value {
            Some(_) => format!("{parts_body}::{}(body.clone())", arm.variant_name),
            None => self.default_of(&parts_body, "tag, body: body.clone()"),
        };
        format!("{} {{ {fields}body: {held} }}", self.parts_name())
    }

    /// The statements of `write_printed`: the derived values, then the wire.
    fn write_body(&self) -> String {
        let mut lines: Vec<String> = Vec::new();
        self.write_wire(&self.encode.program, &mut lines);
        // A codec whose every element the document fixes (docs/adr/0100 §3)
        // writes its frame from the document alone, and still takes the source
        // every encode is handed.
        if !mentions(&lines.join("\n"), "src") {
            lines.insert(0, "let _ = src;".to_string());
        }
        indent(&lines, 8)
    }

    /// The derived values, then the writes of `program`, then the success: the
    /// whole encode, or the writes before a variant's body that
    /// [`Self::write_apart`] prints as a function of their own.
    fn write_wire(&self, program: &[Write<'_>], lines: &mut Vec<String>) {
        // Each group's elements, as the side the value holds says them
        // (docs/adr/0065 §6 R4b).
        self.group_bindings(lines);
        // An input the value says is read off it, under the name a gate reads
        // it by; a codec that does not test it has nothing to read
        // (docs/adr/0065 §6 R4a).
        for said in self.encode.said.iter().filter(|said| said.read) {
            lines.push(format!(
                "let {}: u8 = u8::from({});",
                Self::input_name(said.input),
                self.said_input(&said.input.name, "src")
            ));
        }
        let derived = self.derivations(lines);
        self.gate_checks(&derived, lines);
        self.varint_checks(program, &derived, lines);
        self.value_checks(program, &derived, lines);
        self.end_checks(program, &derived, lines);
        for input in self.given_inputs() {
            // A codec that does not test its input still takes it.
            lines.push(format!("let _ = {};", Self::input_name(input)));
        }
        if self.m().fields.is_empty() && self.m().variant.is_none() {
            // An empty body: the surrounding wire-protocol header alone marks the
            // codec, and nothing is read or written.
            if self.sizing.get() {
                lines.push("let _ = src;".to_string());
                return;
            }
            lines.push("let _ = (src, w);".to_string());
            lines.push("Ok(())".to_string());
            return;
        }
        for write in program {
            match write {
                Write::Byte { pieces, .. } => self.byte(pieces, &derived, lines),
                Write::Whole(field) => self.whole(field, &derived, lines),
                Write::Tail { field, pad } => {
                    if *pad && self.sizing.get() {
                        // The zeros fill the frame up to the field's offset, as a
                        // write that starts its sink does.
                        lines.push(format!("_n = _n.max({});", field.byte_offset));
                    } else if *pad {
                        lines.push(format!(
                            "while w.position() < {} {{\n    {}\n}}",
                            field.byte_offset,
                            self.put_u8("0")
                        ));
                    }
                    let value = self.read(field, &derived);
                    lines.extend(self.byte_run_write(&value));
                }
                Write::Streamed { field, guard, list } => {
                    self.streamed(field, *guard, list.as_ref(), &derived, lines)
                }
                Write::Variant => self.write_variant(&derived, lines),
            }
        }
        // A size is answered by the function that prints it (`size_lines`).
        if !self.sizing.get() {
            lines.push("Ok(())".to_string());
        }
    }

    /// The place of the variant's body in the program where the writes before
    /// it are printed as a function of their own ([`EncodePlan::envelope`],
    /// docs/adr/0126).
    fn envelope_at(&self) -> Option<usize> {
        self.encode.envelope()
    }

    /// The statements of `write_printed` (`write_printed_in` where a parent
    /// may set a flag) of a codec whose writes before its variant's body, `at`
    /// in the program, are read off its fields alone, and the function they are
    /// printed as, `write_envelope` (docs/adr/0126).
    ///
    /// `write_printed` is copied for each form of value it is handed: written
    /// whole, each copy holds every write of the frame's head, the same
    /// instructions for every arm a parent's values hold. Here it reads each
    /// field the head reads once, hands what the accessor returned to
    /// `write_envelope`, whose type parameters are the types of those fields
    /// and not the value's, and writes the body of the arm it holds. Values
    /// whose fields are of one type, whatever arm each holds, share one copy of
    /// the head. A list is handed as the iterator its accessor returns, and each
    /// read takes a copy of it ([`Self::source_read`]). It costs a call and its
    /// arguments for each frame; inlined where the build asks every write
    /// inlined (`--inline-encode`), it costs nothing and shares nothing.
    ///
    /// Returns the statements, the function, and its call, which the entry of
    /// each arm makes before that arm's body (docs/adr/0171).
    fn write_apart(&self, at: usize) -> (String, String, String) {
        if self.input.head_shared && self.overridable().is_empty() {
            return self.write_shaped(at);
        }
        *self.envelope_reads.borrow_mut() = Some(BTreeSet::new());
        let mut head: Vec<String> = Vec::new();
        self.write_wire(&self.encode.program[..at], &mut head);
        let reads = self.envelope_reads.take().unwrap_or_default();
        let fields: Vec<&CodecField> = self
            .m()
            .fields
            .iter()
            .filter(|field| reads.contains(&self.accessor(field)))
            .collect();
        // docs/adr/0180, amendment of 2026-12-18: each field an identity is
        // written from that the head reads, after the codec's fields.
        let kept: Vec<&KeptWrite> = self
            .kept
            .iter()
            .filter(|kept| reads.contains(&kept.member))
            .collect();
        let params: String = fields
            .iter()
            .map(|field| {
                format!(
                    "{}: {}, ",
                    envelope_param(&self.accessor(field)),
                    self.accessor_type(field)
                )
            })
            .chain(kept.iter().map(|kept| {
                format!(
                    "{}: {}, ",
                    envelope_param(&kept.member),
                    self.kept_accessor_type(kept)
                )
            }))
            .collect();
        let args: String = fields
            .iter()
            .map(|field| format!("src.{}(), ", self.accessor(field)))
            .chain(kept.iter().map(|kept| format!("src.{}(), ", kept.member)))
            .collect();
        let overridden = !self.overridable().is_empty();
        let (writer, over_param, over_arg) = if overridden {
            (
                "write_printed_in",
                format!(", over: &{}", self.overrides_name()),
                ", over",
            )
        } else {
            ("write_printed", String::new(), "")
        };
        let input_args = self.input_args();
        let call = format!("Self::write_envelope({args}w{input_args}{over_arg})?;");
        let mut lines = vec![call.clone()];
        // Nothing an arm is handed is derived (`EncodePlan::envelope`), so the
        // body reads no local of the head.
        self.write_variant(&Derived::default(), &mut lines);
        lines.push("Ok(())".to_string());
        // Every field the head reads is a parameter, beside the sink, the flag
        // inputs and the flags a parent sets; clippy counts past seven.
        let arity =
            fields.len() + kept.len() + 1 + self.given_inputs().count() + usize::from(overridden);
        let allow = if arity > 7 {
            "\x20   #[allow(clippy::too_many_arguments)]\n"
        } else {
            ""
        };
        let mark = if self.input.inline_encode {
            "#[inline(always)]"
        } else {
            "#[inline(never)]"
        };
        let input_params = self.input_params();
        let result = self.write_result("K");
        let body = indent(&head, 8);
        let function = format!(
            "\n\
             \x20   /// The writes [`Self::{writer}`] makes before the body of the arm\n\
             \x20   /// `src` holds, over the fields they read, each handed in as `src`\n\
             \x20   /// returned it: one copy for the values whose fields have these types,\n\
             \x20   /// whatever arm each holds (docs/adr/0126).\n\
             {allow}\
             \x20   {mark}\n\
             \x20   fn write_envelope<K: SceSink>({params}w: &mut K{input_params}{over_param}) -> {result} {{\n\
             {body}\
             \x20   }}\n"
        );
        (indent(&lines, 8), function, call)
    }

    /// [`Self::write_apart`] of a codec whose head is written alike with the
    /// heads of others of its set (docs/adr/0225, D5): the head printed with
    /// each parameter named by its field's place, so the text is one for every
    /// codec of the shape, as a function of the set's module of shared bodies
    /// (docs/adr/0225, D6), `write_shaped_<digest>`, named by the digest of its
    /// text in snake case. Each codec of the shape calls it with its own fields
    /// and hands it up ([`Plan::shared_head`]), and the module prints it once,
    /// so no codec's build needs another codec's module. A codec whose head
    /// would print otherwise names a function of another name, which its own
    /// generation hands up.
    ///
    /// The function returns what the head itself can refuse: the sink's error
    /// alone where nothing in it refuses, whatever the arms after it can, so
    /// that it is one whatever arms each codec holds.
    fn write_shaped(&self, at: usize) -> (String, String, String) {
        *self.envelope_reads.borrow_mut() = Some(BTreeSet::new());
        self.positional.set(true);
        self.head_refuses.set(false);
        let mut head: Vec<String> = Vec::new();
        self.write_wire(&self.encode.program[..at], &mut head);
        self.positional.set(false);
        let reads = self.envelope_reads.take().unwrap_or_default();
        let fields: Vec<(usize, &CodecField)> = self
            .m()
            .fields
            .iter()
            .enumerate()
            .filter(|(_, field)| reads.contains(&self.accessor(field)))
            .collect();
        let params: String = fields
            .iter()
            .map(|(place, field)| {
                format!(
                    "{}: {}, ",
                    positional_param(*place),
                    self.accessor_type(field)
                )
            })
            .collect();
        let args: String = fields
            .iter()
            .map(|(_, field)| format!("src.{}(), ", self.accessor(field)))
            .collect();
        let input_params = self.input_params();
        let input_args = self.input_args();
        let result = write_result(self.head_refuses.get(), "K");
        let body = indent(&head, 4);
        let signature = format!("<K: SceSink>({params}w: &mut K{input_params}) -> {result}");
        let name = shared_bodies::head_function_name(&shared_bodies::digest(&format!(
            "{signature}\n{body}"
        )));
        let call = format!("{}({args}w{input_args})?;", shared_bodies::path_of(&name));
        let mut lines = vec![call.clone()];
        self.write_variant(&Derived::default(), &mut lines);
        lines.push("Ok(())".to_string());
        let arity = fields.len() + 1 + self.given_inputs().count();
        let allow = if arity > 7 {
            "#[allow(clippy::too_many_arguments)]\n"
        } else {
            ""
        };
        // The module of shared bodies is compiled whatever codec of the set a
        // build compiles beside it, so a build that compiles none that calls
        // this function holds it unused.
        let text = format!(
            "/// The writes before the body of the arm a value holds of every codec of\n\
             /// the set whose head is alike but for the names of its fields, its arms\n\
             /// and the defaults of its flags, over the fields they read, each handed\n\
             /// in as its value returned it: one body for them all (docs/adr/0225, D5\n\
             /// and D6), out of line as a body written from two sites or more is\n\
             /// (docs/adr/0126).\n\
             #[allow(dead_code)]\n\
             {allow}\
             #[inline(never)]\n\
             pub(super) fn {name}{signature} {{\n\
             {body}\
             }}\n"
        );
        *self.shared_head.borrow_mut() = Some(SharedItem::function(name, text));
        (indent(&lines, 8), String::new(), call)
    }

    /// The place of `field` among the codec's fields, which names its parameter
    /// in a head written alike with others (docs/adr/0225, D5).
    fn place(&self, field: &CodecField) -> usize {
        self.m()
            .fields
            .iter()
            .position(|f| f.id == field.id)
            .expect("a field the head reads is a field of the codec")
    }

    /// Whether the codec's printed write is no larger than its call
    /// (docs/adr/0219, amendment of 2026-12-13): one write of a fixed width,
    /// nothing derived before it and no input handed in. A call costs its
    /// arguments, the call and the test of the `Result` it answers, which is
    /// what such a write costs in place.
    fn call_sized(&self) -> bool {
        let program = &self.encode.program;
        program.len() == 1
            && matches!(program[0], Write::Whole(_) | Write::Byte { .. })
            && self.encode.derivations.is_empty()
            && self.given_inputs().next().is_none()
    }

    /// [`body_write_attribute`] of this codec's printed write.
    fn body_write_mark(&self) -> &'static str {
        body_write_attribute(
            self.input.inline_encode,
            self.input.write_sites,
            self.call_sized(),
        )
    }

    /// The suffix: the body of the arm the value holds, or, in the entry of an
    /// arm (docs/adr/0171), the entry's body, written by that arm's codec
    /// alone.
    fn write_variant(&self, derived: &Derived, lines: &mut Vec<String>) {
        if self.sizing.get() {
            self.size_variant(derived, lines);
            return;
        }
        if let Some((_, arm)) = self.fixed() {
            lines.push(format!(
                "{}::write_form(body, w{}){};",
                arm.child.trait_path,
                self.thread_args(&arm.alias, derived),
                self.child_write(&arm.held, &arm.alias),
            ));
            return;
        }
        lines.push("match src.body() {".to_string());
        for arm in self.arms() {
            let pattern = self.arm_pattern(&arm);
            // An arm under a build feature is written in every rendering, its
            // refusal recorded as any arm's (docs/adr/0065), and compiled where
            // the feature is on (docs/adr/0072).
            if let Some(feature) = &arm.feature {
                lines.push(format!("    {}", rust_feature_cfg(feature)));
            }
            lines.push(format!(
                "    {pattern} => {}::write_form(_b, w{}){},",
                arm.child.trait_path,
                self.thread_args(&arm.alias, derived),
                self.child_write(&arm.held, &arm.alias),
            ));
        }
        // An arm the build crossed is written as the bytes it was read as
        // (docs/adr/0072, amendment of 2026-12-15).
        if self.input.crossing.is_some() {
            lines.push(format!(
                "    {}::{RUST_CROSSED}(_c) => {{ {} }}",
                self.body_enum(),
                self.byte_run_write("_c.body()").join(" ")
            ));
        }
        lines.push("}".to_string());
    }

    /// The size of the suffix [`Self::write_variant`] writes (docs/adr/0200):
    /// the `size_of` of the arm's codec over the body the value holds, under
    /// the arm's `#[cfg]` where it has one (docs/adr/0072).
    fn size_variant(&self, derived: &Derived, lines: &mut Vec<String>) {
        if let Some((_, arm)) = self.fixed() {
            lines.push(format!(
                "_n += {}::size_of(body{}){};",
                arm.child.type_name,
                self.thread_args(&arm.alias, derived),
                self.size_pass(&arm.held, &arm.alias),
            ));
            return;
        }
        lines.push("_n += match src.body() {".to_string());
        for arm in self.arms() {
            if let Some(feature) = &arm.feature {
                lines.push(format!("    {}", rust_feature_cfg(feature)));
            }
            lines.push(format!(
                "    {} => {}::size_of(_b{}){},",
                self.arm_pattern(&arm),
                arm.child.type_name,
                self.thread_args(&arm.alias, derived),
                self.size_pass(&arm.held, &arm.alias),
            ));
        }
        if self.input.crossing.is_some() {
            lines.push(format!(
                "    {}::{RUST_CROSSED}(_c) => _c.body().len(),",
                self.body_enum()
            ));
        }
        lines.push("};".to_string());
    }

    /// What passes on the size of a codec held at `element` (the import
    /// `alias`): its refusal, recorded as written, where its encode can refuse,
    /// and nothing where its size is a number.
    fn size_pass(&self, alias: &str, element: &str) -> &'static str {
        if self.child_may_fail(alias) {
            self.refuse(RefusalKind::Child, element);
            "?"
        } else {
            ""
        }
    }

    /// The entries of the arms of the variant (docs/adr/0171): for each arm,
    /// `encode_{arm}`, `write_{arm}` (with `write_{arm}_in` where a parent may
    /// set a flag) and `count_{arm}`, which write a value whose arm the sender
    /// knows: the parts of its fields beside the arm (`{Codec}EnvelopeParts`)
    /// and the parts of the body of that arm. Each is the codec's encode with
    /// the arm fixed, so it reaches no other arm's codec; where the build reads
    /// the codec by its table, it is `encode_{arm}` alone, the table's write of
    /// the parts. `head` is the call of `write_envelope` where the writes
    /// before the body are printed apart ([`Self::write_apart`]): the head every
    /// entry and `write_printed` share.
    ///
    /// `own` is every function the codec's wire has beside the entries, as the
    /// printer wrote them. An entry whose name is one of those, or another
    /// arm's entry, is refused, naming the arm whose import alias to rename:
    /// one impl cannot hold two functions of one name.
    fn arm_entries(&self, head: Option<&str>, own: Vec<String>) -> Result<String, Unsupported> {
        let wire = wire_name(self.name());
        // Each name the wire has, and what has it.
        let mut named: BTreeMap<String, String> = own
            .into_iter()
            .map(|function| {
                let what = format!("`{wire}::{function}`");
                (function, what)
            })
            .collect();
        let mut out = String::new();
        for (index, arm) in self.arms().iter().enumerate() {
            let entry = self.arm_entry(index, arm, head);
            let whose = match arm.value {
                Some(_) => format!("the arm imported as `{}`", arm.alias),
                None => "the default arm".to_string(),
            };
            for function in inherent_functions(&format!("impl {wire} {{\n{entry}}}\n"), &wire) {
                let what = format!("an entry of {whose}");
                if let Some(other) = named.insert(function.clone(), what) {
                    return no(format!(
                        "codec '{}': the entry `{function}` of {whose} is named as {other} \
                         (docs/adr/0171), and one impl holds one function of a name; rename \
                         the import alias of the arm",
                        self.m().name
                    ));
                }
            }
            out.push_str(&entry);
        }
        Ok(out)
    }

    /// The entry of the arm `arm`, at `index` among [`Self::arms`]
    /// ([`Self::arm_entries`]). It is named by the arm's import alias, and the
    /// default arm's by `default`; the default arm's entry is handed the tag
    /// it writes. An arm under a build feature has its entry under it too
    /// (docs/adr/0072). It is handed a source of the envelope and a source of
    /// the arm's codec, of any type, and reads each where it lies
    /// (docs/adr/0232). Where the build reads the codec by its table, it is
    /// handed the parts of the two, the layout the table reads, and is the
    /// table's write of the parts it makes of them (docs/adr/0180, D5).
    fn arm_entry(&self, index: usize, arm: &Arm, head: Option<&str>) -> String {
        let (name, which, tag_param, tag_arg) = match arm.value {
            Some(_) => (
                filters::to_snake_case(arm.alias.clone()),
                format!(
                    "the arm `{}::{}`,",
                    self.parts_body_name(),
                    arm.variant_name
                ),
                String::new(),
                "",
            ),
            None => (
                "default".to_string(),
                "the default arm, whose tag is `tag`,".to_string(),
                format!(", tag: {}", self.unknown_tag_type()),
                ", tag",
            ),
        };
        // docs/adr/0232: where the codec reads a consumer's value where it
        // lies, the entry reads the fields beside the arm and the arm's body
        // where they lie too, each a source of its codec: a function for each
        // pair of types it is handed, as the codec's write is for each type.
        let (envelope, child, generics, counted) = if self.in_place() {
            let generics = format!(
                "S: {} + ?Sized, B: {} + ?Sized",
                self.envelope_trait(),
                arm.child.trait_path
            );
            (
                "S".to_string(),
                "B".to_string(),
                format!("{generics}, "),
                format!("<{generics}>"),
            )
        } else {
            (
                format!(
                    "{}{}",
                    self.envelope_parts_name(),
                    anon(self.envelope_parts_lt())
                ),
                elided(&arm.child.parts_type),
                String::new(),
                String::new(),
            )
        };
        let params = self.input_params();
        let args = self.input_args();
        let result = self.write_result("K");
        let cfg = arm.cfg_line("    ");
        let inline = write_attribute(self.input.inline_encode);
        // The default arm whose value is a checked pair (docs/adr/0100 §1.2) is
        // handed the pair, so its entry cannot be handed a tag and a body that
        // disagree; it reads the two off it.
        let pair = arm.value.map_or_else(|| self.default_pair(), |_| None);
        let (which, taken, passed) = match &pair {
            Some(pair) => (
                "the default arm, whose tag and body are the pair `default`,".to_string(),
                format!("src: &{envelope}, default: {pair}<&{child}>"),
                "src, default".to_string(),
            ),
            None => (
                which,
                format!("src: &{envelope}{tag_param}, body: &{child}"),
                format!("src{tag_arg}, body"),
            ),
        };
        let overridden = !self.overridable().is_empty();
        let table = self.input.table_route;
        // The codec's encode with the arm fixed: the table's write of the parts
        // made with the arm's body, the head's call and the arm's body, or the
        // whole program, in which every read of the arm is the arm's
        // (docs/adr/0171).
        let mut lines: Vec<String> = Vec::new();
        self.fixed_tag_read.set(false);
        if table {
            // The parts hold a default arm's tag.
            lines.push(format!(
                "::sce_forge_runtime::table::{}(&{}, w)",
                if self.may_fail() {
                    "write"
                } else {
                    "write_total"
                },
                self.parts_of_arm(arm)
            ));
            self.fixed_tag_read.set(true);
        } else {
            self.fixed_arm.set(Some(index));
            match head {
                Some(call) => {
                    lines.push(call.to_string());
                    self.write_variant(&Derived::default(), &mut lines);
                    lines.push("Ok(())".to_string());
                }
                None => self.write_wire(&self.encode.program, &mut lines),
            }
            self.fixed_arm.set(None);
        }
        // A parameter the arm's write reads nothing of is still taken, as an
        // input the codec does not test is.
        let mut statements: Vec<String> = Vec::new();
        if pair.is_some() {
            statements.push("let (tag, body) = (default.tag(), *default.body());".to_string());
        }
        if !mentions(&lines.join("\n"), "src") {
            statements.push("let _ = src;".to_string());
        }
        if arm.value.is_none() && !self.fixed_tag_read.get() {
            statements.push("let _ = tag;".to_string());
        }
        statements.extend(lines);
        let statements = indent(&statements, 8);
        // clippy counts the parameters past seven.
        let inputs = self.given_inputs().count() + usize::from(arm.value.is_none());
        let allow = |arity: usize| {
            if arity > 7 {
                "\x20   #[allow(clippy::too_many_arguments)]\n"
            } else {
                ""
            }
        };
        let doc = format!(
            "\x20   /// Encode the fields `src` holds beside the arm and `body`, the body of\n\
             \x20   /// {which} into the caller-owned sink: the bytes\n\
             \x20   /// [`Self::encode_form`] writes for a value that holds that arm,\n\
             \x20   /// written by this arm's entry, which reaches no other arm's codec\n\
             \x20   /// (docs/adr/0171).\n"
        );
        if table {
            // docs/adr/0180, D8: the arm's write by the codec's table is one
            // call of the runtime's entry point, inlined wherever it is called.
            return format!(
                "\n\
                 {doc}\
                 \x20   #[inline(always)]\n\
                 {allow_encode}\
                 {cfg}\
                 \x20   pub fn encode_{name}<K: SceSink>({taken}, w: &mut K{params}) -> {result} {{\n\
                 {statements}\
                 \x20   }}\n",
                allow_encode = allow(3 + inputs),
            );
        }
        let guard = if self.children_can_refuse() {
            format!("\x20       Self::count_{name}({passed}{args})?;\n")
        } else {
            String::new()
        };
        let write = if overridden {
            format!(
                "\x20   /// [`Self::encode_{name}`] without the guard a parent has already made.\n\
                 \x20   #[doc(hidden)]\n\
                 {inline}\
                 {allow_write}\
                 {cfg}\
                 \x20   pub fn write_{name}<{generics}K: SceSink>({taken}, w: &mut K{params}) -> {result} {{\n\
                 \x20       Self::write_{name}_in({passed}, w{args}, &{overrides}::default())\n\
                 \x20   }}\n\n\
                 \x20   /// [`Self::write_{name}`] with the flags a parent sets in place of the\n\
                 \x20   /// ones `src` holds.\n\
                 \x20   #[doc(hidden)]\n\
                 {inline}\
                 {allow_in}\
                 {cfg}\
                 \x20   pub fn write_{name}_in<{generics}K: SceSink>({taken}, w: &mut K{params}, over: &{overrides}) -> {result} {{\n\
                 {statements}\
                 \x20   }}\n",
                allow_write = allow(3 + inputs),
                allow_in = allow(4 + inputs),
                overrides = self.overrides_name(),
            )
        } else {
            format!(
                "\x20   /// [`Self::encode_{name}`] without the guard a parent has already made.\n\
                 \x20   #[doc(hidden)]\n\
                 {inline}\
                 {allow_write}\
                 {cfg}\
                 \x20   pub fn write_{name}<{generics}K: SceSink>({taken}, w: &mut K{params}) -> {result} {{\n\
                 {statements}\
                 \x20   }}\n",
                allow_write = allow(3 + inputs),
            )
        };
        let ret = if self.may_fail() {
            "Result<usize, CodecError>"
        } else {
            "usize"
        };
        let sized = indent(&self.arm_size_statements(index, arm, pair.is_some()), 8);
        format!(
            "\n\
             {doc}\
             {allow_encode}\
             {cfg}\
             \x20   pub fn encode_{name}<{generics}K: SceSink>({taken}, w: &mut K{params}) -> {result} {{\n\
             {guard}\
             \x20       Self::write_{name}({passed}, w{args})\n\
             \x20   }}\n\n\
             {write}\n\
             \x20   /// The bytes [`Self::write_{name}`] writes for `src` and `body`,\n\
             \x20   /// found without writing them: the sum of their widths\n\
             \x20   /// (docs/adr/0200).\n\
             \x20   #[allow(unused_variables, unused_assignments)]\n\
             \x20   #[doc(hidden)]\n\
             {allow_count}\
             {cfg}\
             \x20   pub fn count_{name}{counted}({taken}{params}) -> {ret} {{\n\
             {sized}\
             \x20   }}\n",
            allow_encode = allow(3 + inputs),
            allow_count = allow(2 + inputs),
        )
    }

    /// The statements of `count_{arm}` of the arm `arm`, at `index` among
    /// [`Self::arms`] (docs/adr/0200): the size of the codec's program with
    /// the arm fixed, as the entry's write writes it. `pair` says the default
    /// arm is handed as its checked pair. The entry's write sets no flag a
    /// parent sets ([`Self::overridable`]), so the size is found with none set,
    /// as `size_of` finds it.
    fn arm_size_statements(&self, index: usize, arm: &Arm, pair: bool) -> Vec<String> {
        self.fixed_tag_read.set(false);
        let overridden = !self.overridable().is_empty();
        // Every read of the arm is the entry's, the whole program sized, the
        // writes before the body among them.
        self.fixed_arm.set(Some(index));
        let lines = self.size_lines(&self.encode.program);
        self.fixed_arm.set(None);
        let mut statements: Vec<String> = Vec::new();
        if pair {
            statements.push("let (tag, body) = (default.tag(), *default.body());".to_string());
        }
        if !mentions(&lines.join("\n"), "src") {
            statements.push("let _ = src;".to_string());
        }
        if arm.value.is_none() && !self.fixed_tag_read.get() {
            statements.push("let _ = tag;".to_string());
        }
        if overridden {
            statements.push(format!("let over = &{}::default();", self.overrides_name()));
        }
        statements.extend(lines);
        statements
    }

    /// The bits of a carrier that an embedded variant's active arm fills: the
    /// arm's value, read from the embedded body's source. A gated body that is
    /// absent fills none. Where every body that fills the bits is gated, the
    /// bits are a number there may be none of: with no body there, the carrier
    /// keeps the bits the source presents, as a decode that read them left them
    /// (docs/adr/0065 §6 R4a).
    fn derive_parent_tag(
        &self,
        id: &ElementId,
        planned: &ParentTag<'_>,
        lines: &mut Vec<String>,
        derived: &mut Derived,
    ) {
        let ElementId::Flag { field, flag } = id else {
            unreachable!("a parent tag fills a flag of a carrier");
        };
        let ty = self.l().type_name(&planned.carrier.sce_type).to_string();
        let local = self.local("_d_", id);
        // No body is always there to say the bits.
        let unsaid = planned
            .terms
            .iter()
            .all(|term| term.body.present_if.is_some());
        let mut terms: Vec<String> = Vec::new();
        for term in &planned.terms {
            let import = self
                .input
                .imports
                .iter()
                .find(|i| i.alias == term.codec)
                .expect("the plan names an embedded codec the codec imports");
            let embed = term.body;
            // The bits of the tag a body holds that the flag takes, or the
            // tag whole where the encode refuses one past them
            // ([`Derived::close`]).
            let held = |tag: &str| {
                rust_tag_bits(
                    tag,
                    term.held_mask().map_or(u64::BITS, u64::count_ones),
                    &body_tag(import),
                    &planned.carrier.sce_type,
                )
            };
            let enum_path = format!("{}::{}VariantForm", import.module, import.type_name);
            // An arm the embedded codec compiles under a build feature has no
            // variant in a build without it, so its arm here is compiled under
            // the same feature (docs/adr/0072).
            let mut arms: Vec<String> = term
                .arms
                .iter()
                .map(|arm| {
                    format!(
                        "{}{enum_path}::{}(_) => {}",
                        arm.feature
                            .as_deref()
                            .map(|f| format!("{} ", rust_feature_cfg(f)))
                            .unwrap_or_default(),
                        variant_arm_name(Some(arm.codec.as_str())),
                        arm.tag
                    )
                })
                .collect();
            // A catch-all arm presents the tag it could not name, and that is
            // what the carrier holds.
            if term.catch_all {
                arms.push(format!(
                    "{}{enum_path}::Default {{ tag, .. }} => {}",
                    term.catch_all_feature
                        .as_deref()
                        .map(|f| format!("{} ", rust_feature_cfg(f)))
                        .unwrap_or_default(),
                    held("tag.get()"),
                ));
            }
            // So does an arm a build of the body crosses (docs/adr/0072,
            // amendment of 2026-12-15).
            if term.crosses {
                arms.push(format!(
                    "{enum_path}::{RUST_CROSSED}(_c) => {}",
                    held("_c.tag()")
                ));
            }
            let read = self.read_src(embed);
            let arms = arms.join(", ");
            // The embedded body's source is read through its trait by path: the
            // trait is not imported here.
            let body_of = format!("{}::{}Form::body", import.module, import.type_name);
            terms.push(if unsaid {
                format!("{read}.map(|_x| match {body_of}(_x) {{ {arms} }})")
            } else if embed.present_if.is_some() {
                format!(
                    "match {read} {{ Some(_x) => match {body_of}(_x) {{ {arms} }}, None => 0 }}"
                )
            } else {
                format!("match {body_of}({read}) {{ {arms} }}")
            });
        }
        // A dispatch at an arm or at the default arm whose flag lies outside the
        // tag (docs/adr/0100 §1.2) fills the flag from the arm its body holds
        // where the value holds that arm, and nothing where it holds another,
        // so with one the flag is a number only some values say.
        let arm_term = self.arm_dispatch_term(field, flag);
        let optional = unsaid || arm_term.is_some();
        if optional && !unsaid {
            terms = terms
                .into_iter()
                .map(|term| format!("Some({term})"))
                .collect();
        }
        terms.extend(arm_term);
        let kind = if optional {
            // The bodies there, joined bit by bit; none where none is there.
            let joined = match terms.split_first() {
                Some((first, [])) => first.clone(),
                Some((first, rest)) => {
                    let mut chained = format!("{first}.into_iter()");
                    for term in rest {
                        chained.push_str(&format!(".chain({term})"));
                    }
                    format!("{chained}.reduce(|_a, _b| _a | _b)")
                }
                None => unreachable!("a parent tag is filled by at least one body"),
            };
            lines.push(format!("let {local}: Option<{ty}> = {joined};"));
            FlagValue::Optional
        } else {
            lines.push(format!("let {local}: {ty} = {};", terms.join(" | ")));
            FlagValue::Number
        };
        derived
            .flags
            .entry(field.clone())
            .or_default()
            .push(DerivedFlag {
                flag: flag.clone(),
                value: local,
                ty,
                kind,
            });
    }

    /// The tag the active arm names, which the encode writes where the codec
    /// holds it. A default arm names none, so it presents the tag it holds.
    ///
    /// In the entry of an arm (docs/adr/0171) the tag is the arm's own: the
    /// value the document gives a known arm, and the tag the default arm's
    /// entry is handed.
    fn derive_variant_tag(&self, id: &ElementId, lines: &mut Vec<String>, derived: &mut Derived) {
        // A flag a tag that leaves flags out covers (docs/adr/0100 §1.1) is a
        // piece of the tag, which no tag sets outside the bits it covers: the
        // carrier takes the whole tag into those bits once, for every covered
        // flag, and the bits it leaves out stay the source's or their role's.
        let covered = match (id, self.encode.tag.as_ref()) {
            (ElementId::Flag { field, .. }, Some(tag))
                if tag.is_masked() && *field == tag.field =>
            {
                Some((field.clone(), tag.mask))
            }
            _ => None,
        };
        if let Some((carrier, mask)) = covered {
            if !derived.tags.contains_key(&carrier) {
                let local = self.local("_d_", &ElementId::Field(carrier.clone()));
                let ty = self.l().type_name(&self.tag_type()).to_string();
                lines.push(format!("let {local}: {ty} = {};", self.arm_tag()));
                derived.flags.entry(carrier.clone()).or_default();
                derived.tags.insert(carrier, (local, mask));
            }
            return;
        }
        let ty = self.l().type_name(&self.tag_type()).to_string();
        let local = self.local("_d_", id);
        lines.push(format!("let {local}: {ty} = {};", self.arm_tag()));
        match id {
            ElementId::Field(name) => {
                derived.fields.insert(name.clone(), local);
            }
            ElementId::Flag { field, flag } => {
                derived
                    .flags
                    .entry(field.clone())
                    .or_default()
                    .push(DerivedFlag {
                        flag: flag.clone(),
                        value: local,
                        ty,
                        kind: FlagValue::Number,
                    });
            }
            ElementId::Variant => unreachable!("a tag is not the variant"),
        }
    }

    /// The bits of the flag `flag` of `field` that a dispatch at an arm or at
    /// the default arm fills from the arm its body holds, where the flag lies
    /// outside the variant's tag (`DispatchBits::Derived`, docs/adr/0100 §1.2):
    /// an expression of `Option<ty>`, the tag of the body's arm masked to the
    /// flag's width, or whole where the encode refuses one past it
    /// ([`ArmDispatch::held_mask`]), where the value holds such an arm and
    /// `None` where it holds another; `None` where no arm dispatches the flag.
    /// Read from the plan's `arm_dispatches` alone.
    fn arm_dispatch_term(&self, field: &str, flag: &str) -> Option<String> {
        let sites: Vec<&ArmDispatch<'_>> = self
            .encode
            .arm_dispatches
            .iter()
            .filter(|d| d.carrier.id == field && d.flag.name == flag)
            .filter(|d| d.bits == DispatchBits::Derived)
            .collect();
        if sites.is_empty() {
            return None;
        }
        // The bits of the tag of the body's arm that the flag takes, where
        // `arm` dispatches the flag.
        let bits = |arm: &Arm, body: &str| -> Option<String> {
            let site = sites.iter().find(|d| match d.site {
                UseSite::Arm { tag } => arm.value == Some(tag),
                UseSite::Default => arm.value.is_none(),
                UseSite::Embed { .. } => false,
            })?;
            let tag = format!("{}::tag_of({body})", arm.child.type_name);
            let width = site.held_mask().map_or(u64::BITS, u64::count_ones);
            Some(format!(
                "Some({})",
                rust_tag_bits(&tag, width, &arm.child.tag, &site.carrier.sce_type)
            ))
        };
        // In the entry of an arm (docs/adr/0171) the arm is the entry's, and
        // its body the entry's own.
        if let Some((_, arm)) = self.fixed() {
            return Some(bits(&arm, "body").unwrap_or_else(|| "None".to_string()));
        }
        let arms = self.arms();
        let mut cases: Vec<String> = arms
            .iter()
            .filter_map(|arm| {
                let bits = bits(arm, "_b")?;
                Some(format!(
                    "{}{} => {bits}",
                    arm.cfg_prefix(),
                    self.arm_pattern(arm),
                ))
            })
            .collect();
        // An arm a build crosses holds no body to dispatch.
        if cases.len() < arms.len() || self.input.crossing.is_some() {
            cases.push("_ => None".to_string());
        }
        Some(format!("match src.body() {{ {} }}", cases.join(", ")))
    }

    /// The tag the active arm names: read off the source, or, in the entry of
    /// one arm (docs/adr/0171), the arm's own value, or the tag the default
    /// arm's entry is handed.
    fn arm_tag(&self) -> String {
        match self.fixed() {
            None => "src.body().tag()".to_string(),
            Some((_, arm)) => match arm.value {
                Some(value) => value.to_string(),
                None => {
                    self.fixed_tag_read.set(true);
                    "tag.get()".to_string()
                }
            },
        }
    }

    // ── derived values ───────────────────────────────────────────────

    /// The prologue: each derived element's value, computed and checked before
    /// anything is written. Returns the expression each element is read as.
    fn derivations(&self, lines: &mut Vec<String>) -> Derived {
        let mut derived = Derived::default();
        // A carrier a parent may set a flag of is read as a local, folded below.
        for (carrier, _) in self.overridable() {
            derived.flags.entry(carrier.id.clone()).or_default();
        }
        self.count_lists(lines);
        for planned in &self.encode.derivations {
            let id = &planned.element;
            match &planned.by {
                Derive::Number(number) => self.derive_number(id, number, lines, &mut derived),
                Derive::VariantTag => self.derive_variant_tag(id, lines, &mut derived),
                Derive::ParentTag(tag) => self.derive_parent_tag(id, tag, lines, &mut derived),
                Derive::Presence(presence) => {
                    self.derive_presence(id, presence, lines, &mut derived)
                }
                Derive::ArmFlag { group, gate } => {
                    self.derive_arm_flag(id, *group, *gate, lines, &mut derived)
                }
                // The end flag of a chain is the entries' to set, as each is
                // written (`streamed`), and no value of this codec's own.
                Derive::ChainContinuation => {}
                Derive::Fixed { value } => self.derive_fixed(id, *value, lines, &mut derived),
            }
        }
        derived.close(self, lines);
        derived
    }

    /// The one value the document fixes the element `id` to (docs/adr/0100
    /// §3), which the encode writes whatever a source would present. A field
    /// fixed whole is a local of the integer its bytes spell, which each write
    /// of the field reads in place of an accessor no form has
    /// ([`Self::carrier`]). A fixed flag marks its carrier as one folded:
    /// [`Derived::close`] then sets the bits of all the carrier's fixed flags
    /// at once.
    fn derive_fixed(
        &self,
        id: &ElementId,
        value: u64,
        lines: &mut Vec<String>,
        derived: &mut Derived,
    ) {
        match id {
            ElementId::Field(name) => {
                let field = self
                    .m()
                    .fields
                    .iter()
                    .find(|f| &f.id == name)
                    .expect("a fixed field is a field of the codec");
                let local = self.local("_d_", id);
                lines.push(format!(
                    "let {local}: {} = 0x{value:X};",
                    self.wire_integer(field)
                ));
                derived.fields.insert(name.clone(), local);
            }
            ElementId::Flag { field, .. } => {
                derived.flags.entry(field.clone()).or_default();
            }
            ElementId::Variant => unreachable!("the document fixes a field or a flag"),
        }
    }

    /// The integer the bytes of `field`, a field of a number, spell: its own
    /// type, or the carrier of the enum it is typed by.
    fn wire_integer(&self, field: &CodecField) -> String {
        match &field.sce_type {
            SceType::Enum(r) => self
                .l()
                .enum_carrier_type(&r.alias)
                .expect("an enum that types a codec's field declares its carrier"),
            other => self.l().type_name(other).into_owned(),
        }
    }

    /// The expression for the number of bytes `field` holds, 0 when it is
    /// absent.
    fn byte_count(&self, field: &CodecField) -> String {
        let read = self.read_src(field);
        if field.present_if.is_some() {
            format!("{read}.map_or(0, |_v| _v.len())")
        } else {
            format!("{read}.len()")
        }
    }

    /// The local that holds `measure` of the number held in `local`, computed
    /// into `lines` (0 while the content is absent), with the test that its
    /// content is there where it may not be.
    fn measure(
        &self,
        measure: &encode_plan::Measure<'_>,
        local: &str,
        derived: &Derived,
        lines: &mut Vec<String>,
    ) -> Option<Measure> {
        let number = format!("_n{local}_{}", measure.at);
        Some(match &measure.of {
            Measured::Bytes { field, offset } => self.measure_bytes(field, *offset, number, lines),
            Measured::Entries { list } => Measure {
                number: self.count_local(list),
                present: self.presence_test(list),
            },
            Measured::Encoded {
                body,
                codec,
                refuses,
            } => self.measure_encoded(body, codec, *refuses, derived, lines),
            Measured::Says { body, codec, input } => {
                let read = self.read_src(body);
                if body.present_if.is_some() {
                    lines.push(format!(
                        "let {number}: usize = {read}.map_or(0, |_b| {});",
                        self.says(codec, input, "_b")
                    ));
                    Measure {
                        number,
                        present: Some(format!("{read}.is_some()")),
                    }
                } else {
                    lines.push(format!(
                        "let {number}: usize = {};",
                        self.says(codec, input, &read)
                    ));
                    Measure {
                        number,
                        present: None,
                    }
                }
            }
            // A list hands every entry the flag, which its law holds them to:
            // the flag is the list's start, empty or not (docs/adr/0065 §6 R8).
            // A list a group holds is read off the arm the value holds, as an
            // `Option` even where every arm holds it (R5); the flag is then
            // derived whatever the arm, as the plan has it, and the measure is
            // there exactly where a gate of the list's own leaves it in.
            Measured::Start { list, input } => {
                let read = self.read_src(list);
                let start = |l: &str| {
                    format!(
                        "usize::from({})",
                        law_start(&self.encode.roles, &list.id, input, l)
                    )
                };
                if self.read_optional(list) {
                    lines.push(format!(
                        "let {number}: usize = {read}.map_or(0, |_l| {});",
                        start("_l")
                    ));
                    Measure {
                        number,
                        present: self.presence_test(list),
                    }
                } else {
                    lines.push(format!("let {number}: usize = {};", start(&read)));
                    Measure {
                        number,
                        present: None,
                    }
                }
            }
            Measured::ArmSays { arms } => {
                return self.measure_arms(arms, measure.gated, local, lines);
            }
        })
    }

    /// `usize::from` of the input `input` that `body`, a value of the codec
    /// imported as `codec`, says (docs/adr/0065 §6 R4a).
    fn says(&self, codec: &str, input: &str, body: &str) -> String {
        format!(
            "usize::from({}::input_{}({body}))",
            self.child_of_plan(codec).type_name,
            filters::to_snake_case(input.to_string())
        )
    }

    /// The input the arm of the variant the value holds says, where it holds one
    /// of `said` (docs/adr/0065 §6 R4a): one match says both whether an arm that
    /// says it is there and what it says. An arm under a build feature carries
    /// its `#[cfg]`, which an alternative of `matches!` cannot.
    ///
    /// In the entry of an arm (docs/adr/0171) the arm is known: one that says
    /// the input measures it always, read off the entry's body, and one that
    /// does not measures nothing, `None`.
    fn measure_arms(
        &self,
        said: &[ArmInput],
        gated: bool,
        local: &str,
        lines: &mut Vec<String>,
    ) -> Option<Measure> {
        if let Some((index, _)) = self.fixed() {
            let s = said.iter().find(|s| s.arm == index)?;
            let number = format!("_n{local}_arm");
            lines.push(format!(
                "let {number}: usize = {};",
                self.says(&s.codec, &s.input, "body")
            ));
            return Some(Measure {
                number,
                present: None,
            });
        }
        // An arm a build crosses says no input: its body takes none.
        let gated = gated || self.input.crossing.is_some();
        let arms = self.arms();
        let arm_lines = |wrap: &dyn Fn(String) -> String| -> Vec<String> {
            said.iter()
                .map(|s| {
                    let arm = &arms[s.arm];
                    format!(
                        "    {}{} => {},",
                        arm.cfg_prefix(),
                        self.arm_pattern(arm),
                        wrap(self.says(&s.codec, &s.input, "_b"))
                    )
                })
                .collect()
        };
        if !gated {
            // Every arm says it: the value always does.
            let number = format!("_n{local}_arm");
            lines.push(format!(
                "let {number}: usize = match src.body() {{\n{}\n}};",
                arm_lines(&|v| v).join("\n")
            ));
            Some(Measure {
                number,
                present: None,
            })
        } else {
            let said = format!("_o{local}_arm");
            lines.push(format!(
                "let {said}: Option<usize> = match src.body() {{\n{}\n    _ => None,\n}};",
                arm_lines(&|v| format!("Some({v})")).join("\n")
            ));
            Some(Measure {
                number: format!("{said}.unwrap_or(0)"),
                present: Some(format!("{said}.is_some()")),
            })
        }
    }

    /// How many bytes `field` holds, as the wire's length of it (`offset`), in
    /// the local `number`.
    fn measure_bytes(
        &self,
        field: &CodecField,
        offset: Offset,
        number: String,
        lines: &mut Vec<String>,
    ) -> Measure {
        // A length plus a constant cannot pass `usize`, since a slice is at most
        // `isize::MAX` bytes.
        let measure = |count: &str| match offset {
            Offset::None => count.to_string(),
            Offset::Less { by, held: true } => format!("{count} - {by}"),
            Offset::Less { by, held: false } => format!(
                "{count}.checked_sub({by}).ok_or({})?",
                self.refuse(RefusalKind::LengthOutOfRange, &field.id)
            ),
            Offset::More { by } => format!("{count} + {by}"),
        };
        // A field gated off has no content to measure, so its length is the
        // wire's zero and not the arithmetic of an empty field.
        let value = if field.present_if.is_some() {
            format!(
                "match {} {{\n    Some(_v) => {},\n    None => 0,\n}}",
                self.read_src(field),
                measure("_v.len()")
            )
        } else {
            measure(&self.byte_count(field))
        };
        lines.push(format!("let {number}: usize = {value};"));
        Measure {
            number,
            present: self.presence_test(field),
        }
    }

    /// The test that `field` is there, for a field that may not be.
    fn presence_test(&self, field: &CodecField) -> Option<String> {
        field
            .present_if
            .is_some()
            .then(|| format!("{}.is_some()", self.read_src(field)))
    }

    /// The local that holds how many entries the list `field` holds.
    fn count_local(&self, field: &CodecField) -> String {
        format!("_k_{}", self.accessor(field))
    }

    /// Each list's entry count, as its source counted it. The source's type holds
    /// no more entries than the list's bound (docs/adr/0065 §6 R2), so the count
    /// is not checked here and no list is refused.
    fn count_lists(&self, lines: &mut Vec<String>) {
        for field in &self.m().fields {
            if field.is_repeat() || field.is_tlv_chain() {
                lines.push(self.count_line(field));
            }
        }
    }

    /// The statement that counts the entries of the list `field` into its
    /// local ([`Self::count_local`]), as its source counts them.
    fn count_line(&self, field: &CodecField) -> String {
        let read = self.read_src(field);
        // A group's element is read from the arm the value holds, where it
        // may be absent whether or not it is itself gated (`read_src`).
        let count = if self.read_optional(field) {
            format!("{read}.map_or(0, |_l| _l.len())")
        } else {
            format!("{read}.len()")
        };
        format!("let {}: usize = {count};", self.count_local(field))
    }

    /// How many bytes the embedded `body`, of the codec imported as `codec`,
    /// encodes to: the body's `size_of`, the sum of its fields' widths, which
    /// is the length its own encode writes and is found without writing it
    /// (docs/adr/0200). A body a gate
    /// leaves out measures nothing, and the number is then what the value
    /// states, as a gated field's length is (docs/adr/0058 §1).
    fn measure_encoded(
        &self,
        body: &CodecField,
        codec: &str,
        refuses: bool,
        derived: &Derived,
        lines: &mut Vec<String>,
    ) -> Measure {
        let child = self.child_of_plan(codec);
        let size = format!("_s_{}", self.accessor(body));
        let inputs = self.thread_arg_list(codec, derived, &|_| None);
        let args: String = inputs.iter().map(|arg| format!(", {arg}")).collect();
        // A body that can refuse passes its refusal on, as its write would; the
        // size of one that cannot is a number.
        let pass = if refuses {
            self.child_write(codec, &body.id)
        } else {
            ""
        };
        let count = format!("{}::size_of(_v{args}){pass}", child.type_name);
        let read = self.read_src(body);
        lines.push(if body.present_if.is_some() {
            format!(
                "let {size}: usize = match {read} {{\n    Some(_v) => {count},\n    None => 0,\n}};"
            )
        } else {
            format!("let {size}: usize = {{\n    let _v = {read};\n    {count}\n}};")
        });
        Measure {
            number: size,
            present: self.presence_test(body),
        }
    }

    /// The derived number `n`, a `usize`, as the type of the field `field`
    /// (the element `element`) it is written into, as the plan says
    /// (docs/adr/0065 §5). A checked one is held to what the field carries
    /// ([`codec_totality::largest_held`]), not to its type alone: a 64-bit
    /// `quic-varint` within the sixty-two bits its encoding carries, and a field
    /// of fewer bits than its type within those.
    fn narrow_number(&self, element: &str, field: &CodecField, narrow: Narrow, n: &str) -> String {
        let rust = self.l().type_name(&field.sce_type);
        match narrow {
            Narrow::Checked => {
                let refuse = self.refuse(RefusalKind::LengthOutOfRange, element);
                match codec_totality::largest_held_below_type(field) {
                    Some(_) if field.varint_narrower_than_type() => format!(
                        "{RUNTIME_CODEC}::quic_varint_of({RUNTIME_CODEC}::widen_usize({n})).ok_or({refuse})?"
                    ),
                    Some(most) => format!(
                        "{rust}::try_from({n}).ok().filter(|_m| *_m <= 0x{most:X}).ok_or({refuse})?"
                    ),
                    None => format!("{rust}::try_from({n}).map_err(|_| {refuse})?"),
                }
            }
            Narrow::Widened => format!("::sce_forge_runtime::codec::widen_usize({n})"),
            Narrow::Cast => format!("{n} as {rust}"),
        }
    }

    /// The element `id` holds the derived number `planned` (docs/adr/0081 §1):
    /// what is always there fixes it, and anything that is there beside it says
    /// the same or there is no frame that says both. When all that is measured
    /// may be absent, the number is derived while some of it is there, and the
    /// plan says what the element holds when none is.
    fn derive_number(
        &self,
        id: &ElementId,
        planned: &Number<'_>,
        lines: &mut Vec<String>,
        derived: &mut Derived,
    ) {
        let local = self.local("_d_", id);
        let measures: Vec<Measure> = planned
            .measures
            .iter()
            .filter_map(|measure| self.measure(measure, &local, derived, lines))
            .collect();
        // The entry of an arm that says none of what measures the number has
        // none of it there (docs/adr/0171).
        if measures.is_empty() && !planned.measures.is_empty() {
            self.unmeasured(&local, &planned.into, lines, derived);
            return;
        }
        self.combine(id, &local, measures, &planned.into, lines, derived);
    }

    /// The number held in `local` where nothing that measures it is there,
    /// which goes `into` a field or a flag: what the encode makes of a number
    /// none of whose content is there, here known before the encode runs, in
    /// the entry of an arm that says none of it (docs/adr/0171). A field holds
    /// zero, or what its group or its source states on that side; a flag is
    /// left as the source presents it.
    fn unmeasured(
        &self,
        local: &str,
        into: &NumberInto<'_>,
        lines: &mut Vec<String>,
        derived: &mut Derived,
    ) {
        let NumberInto::Field { field, absent, .. } = into else {
            return;
        };
        let ty = self.l().type_name(&field.sce_type);
        let value = match absent {
            Absent::Never => unreachable!("the plan says what a free number's field holds"),
            Absent::Zero => "0".to_string(),
            Absent::Group | Absent::Stated => {
                format!("{}.unwrap_or_default()", self.read_src(field))
            }
        };
        lines.push(format!("let {local}: {ty} = {value};"));
        derived.fields.insert(field.id.clone(), local.to_string());
    }

    /// The element `id`, held in `local`, holds the number the `measures` say,
    /// which goes `into` it: the first measure always there fixes it, and every
    /// other one there says the same; where all may be absent, it is the first
    /// one there.
    fn combine(
        &self,
        id: &ElementId,
        local: &str,
        measures: Vec<Measure>,
        into: &NumberInto<'_>,
        lines: &mut Vec<String>,
        derived: &mut Derived,
    ) {
        let element = id.to_string();
        let disagree = || {
            format!(
                "{{\n    return Err({});\n}}",
                self.refuse(RefusalKind::InconsistentSource, &element)
            )
        };
        let always: Vec<&Measure> = measures.iter().filter(|m| m.present.is_none()).collect();
        let gated: Vec<&Measure> = measures.iter().filter(|m| m.present.is_some()).collect();
        // The number, as an expression of a `usize`, or the local that holds an
        // `Option<usize>` of it when there may be none to measure.
        let mut free: Option<String> = None;
        let mut number = "0usize".to_string();
        if let Some(anchor) = always.first() {
            for other in &always[1..] {
                lines.push(format!(
                    "if {} != {} {}",
                    other.number,
                    anchor.number,
                    disagree()
                ));
            }
            for g in &gated {
                lines.push(format!(
                    "if {} && {} != {} {}",
                    g.present.as_deref().unwrap_or("false"),
                    g.number,
                    anchor.number,
                    disagree()
                ));
            }
            number = anchor.number.clone();
        } else if !gated.is_empty() {
            let one = format!("_f{local}");
            let mut chain = String::new();
            for g in &gated {
                chain.push_str(&format!(
                    "if {} {{ Some({}) }} else ",
                    g.present.as_deref().unwrap_or("false"),
                    g.number
                ));
            }
            lines.push(format!("let {one}: Option<usize> = {chain}{{ None }};"));
            for g in &gated[1..] {
                lines.push(format!(
                    "if {} && Some({}) != {one} {}",
                    g.present.as_deref().unwrap_or("false"),
                    g.number,
                    disagree()
                ));
            }
            free = Some(one);
        }
        match (into, id) {
            (
                NumberInto::Field {
                    field,
                    narrow,
                    absent,
                },
                _,
            ) => {
                let ty = self.l().type_name(&field.sce_type);
                let narrow = |n: &str| self.narrow_number(&element, field, *narrow, n);
                match (&free, absent) {
                    (None, _) => lines.push(format!("let {local}: {ty} = {};", narrow(&number))),
                    (Some(_), Absent::Never) => {
                        unreachable!("the plan says what a free number's field holds")
                    }
                    // Gated beside its content, it is written only where there
                    // is content, and then the content says it.
                    (Some(one), Absent::Zero) => lines.push(format!(
                        "let {local}: {ty} = {};",
                        narrow(&format!("{one}.unwrap_or(0)"))
                    )),
                    // Derived while there is content, and what the group holds
                    // on the side where there is not (docs/adr/0065 §6 R4b):
                    // the two sides are apart, so it is never said twice.
                    (Some(one), Absent::Group) => {
                        lines.push(format!(
                            "let {local}: {ty} = match {one} {{\n    Some(_n) => {},\n    None => {}.unwrap_or_default(),\n}};",
                            narrow("_n"),
                            self.read_src(field),
                        ));
                    }
                    // Derived while there is content, and what the source states
                    // while there is not; a source that states a number beside
                    // content says it twice and must say the same.
                    (Some(one), Absent::Stated) => {
                        let read = self.read_src(field);
                        lines.push(format!(
                            "let {local}: {ty} = match {one} {{\n    Some(_n) => {{\n        let _d = {};\n        if {read}.is_some_and(|_s| _s != _d) {{\n            return Err({});\n        }}\n        _d\n    }}\n    None => {read}.unwrap_or_default(),\n}};",
                            narrow("_n"),
                            self.refuse(RefusalKind::InconsistentSource, &element),
                        ));
                    }
                }
                derived.fields.insert(field.id.clone(), local.to_string());
            }
            (NumberInto::Flag, ElementId::Flag { field, flag }) => {
                // With none of it there, the carrier keeps the bits the source
                // presents.
                let (value, kind) = match free {
                    Some(one) => (one, FlagValue::Optional),
                    None => (number, FlagValue::Number),
                };
                derived
                    .flags
                    .entry(field.clone())
                    .or_default()
                    .push(DerivedFlag {
                        flag: flag.clone(),
                        value,
                        ty: "usize".to_string(),
                        kind,
                    });
            }
            (NumberInto::Flag, _) => unreachable!("a number goes into a flag it names"),
        }
    }

    fn derive_presence(
        &self,
        id: &ElementId,
        planned: &PresenceFlag<'_>,
        lines: &mut Vec<String>,
        derived: &mut Derived,
    ) {
        let ElementId::Flag { field, flag } = id else {
            unreachable!("a gate flag is a flag of a carrier");
        };
        let mut presences: Vec<String> = Vec::new();
        for (index, (gated_field, when_clear)) in planned.of.iter().enumerate() {
            // The flag is set exactly when the field is present, or exactly when
            // it is absent for a field gated on `!flag`.
            let local = format!("{}_{index}", self.local("_p_", id));
            lines.push(format!(
                "let {local}: bool = {};",
                if *when_clear {
                    format!("!{}", self.presence_operand(gated_field))
                } else {
                    self.presence(gated_field)
                }
            ));
            presences.push(local);
        }
        // Fields one group holds are present together (docs/adr/0065 §6 R4b):
        // the first says the flag and the rest cannot disagree with it.
        if planned.together {
            presences.truncate(1);
        }
        for pair in presences.windows(2) {
            lines.push(format!(
                "if {} != {} {{\n    return Err({});\n}}",
                pair[0],
                pair[1],
                self.refuse(RefusalKind::InconsistentSource, &id.to_string()),
            ));
        }
        derived
            .flags
            .entry(field.clone())
            .or_default()
            .push(DerivedFlag {
                flag: flag.clone(),
                value: presences
                    .first()
                    .cloned()
                    .unwrap_or_else(|| "false".to_string()),
                ty: "bool".to_string(),
                kind: FlagValue::Bool,
            });
    }

    // ── reading a field ──────────────────────────────────────────────

    /// The expression a field is read as: what the source presents, or what the
    /// encode derived for it.
    fn read(&self, field: &CodecField, derived: &Derived) -> String {
        if let Some(local) = derived.fields.get(&field.id) {
            return local.clone();
        }
        if derived.flags.contains_key(&field.id) {
            return self.carrier_local(field);
        }
        self.read_src(field)
    }

    /// `expr` as the carrier the wire holds: an enum goes out as its
    /// underlying value. A field the document fixes is read as that number
    /// already ([`Self::derive_fixed`]).
    fn carrier(&self, field: &CodecField, expr: &str) -> String {
        if field.fixed.is_some() {
            return expr.to_string();
        }
        self.l().codec_carrier_expr(&field.sce_type, expr)
    }

    // ── the wire: positional layout ──────────────────────────────────

    /// One byte of a positional frame: the or of each field's piece in it, a
    /// zero where no field has one (docs/adr/0095 §2). A piece of a field wider
    /// than a byte is narrowed to one before it moves within the byte.
    fn byte(
        &self,
        pieces: &[(&CodecField, crate::forge::bit_layout::Piece)],
        derived: &Derived,
        lines: &mut Vec<String>,
    ) {
        let parts: Vec<String> = pieces
            .iter()
            .map(|(field, piece)| {
                let value = self.carrier(field, &self.read(field, derived));
                let narrow = self.l().codec_carrier_bits(&field.sce_type) == Some(8);
                // Drop the `>> 0` and `<< 0` no-ops (clippy::identity_op).
                let down = if piece.from == 0 {
                    value
                } else {
                    format!("({value} >> {})", piece.from)
                };
                let masked = format!("{down} & 0x{:02X}", piece.mask);
                let bits = if narrow {
                    masked
                } else {
                    format!("({masked}) as u8")
                };
                (bits, piece.to)
            })
            .map(|(bits, to)| match (pieces.len(), to) {
                (1, 0) => bits,
                (1, to) => format!("({bits}) << {to}"),
                (_, 0) => format!("({bits})"),
                (_, to) => format!("(({bits}) << {to})"),
            })
            .collect();
        if parts.is_empty() {
            lines.push(self.put_u8("0"));
        } else {
            lines.push(self.put_u8(&parts.join(" | ")));
        }
    }

    /// A whole field that shares none of its bytes: its value, as its bytes in
    /// its byte order.
    fn whole(&self, field: &CodecField, derived: &Derived, lines: &mut Vec<String>) {
        let value = self.carrier(field, &self.read(field, derived));
        let span = crate::forge::bit_layout::BitSpan::of(field, self.m().default_endian)
            .expect("a whole write is of a fixed field");
        let carrier = IntCarrier::held(self.l().codec_int_carrier(&field.sce_type), span.bytes);
        if span.bytes == 1 {
            lines.push(self.put_u8(&rust_byte_written(&value, carrier)));
            return;
        }
        for e in encode_multibyte_unified(
            &value,
            span.bytes,
            span.endian,
            crate::generator::Language::Rust,
            carrier,
        ) {
            lines.push(self.put_u8(&e));
        }
    }

    // ── the wire: streamed layout ────────────────────────────────────

    fn streamed(
        &self,
        field: &CodecField,
        guard: Guard,
        list: Option<&ListWrite>,
        derived: &Derived,
        lines: &mut Vec<String>,
    ) {
        // docs/adr/0180, amendment of 2026-12-18: the identities the chain
        // writes from fields of their own, before its list.
        self.kept_entries(field, derived, lines);
        // A field derived whole whose gate is its own is written where it is
        // present: the gate flag is derived from the field it gates, and a length
        // field that is itself gated is announced by the same flag.
        let value = if guard == Guard::Present {
            "_v".to_string()
        } else {
            self.carrier_read(field, derived)
        };
        let mut body: Vec<String> = Vec::new();
        match &field.bit_size {
            BitSize::Fixed { bits } => {
                let n = bits.div_ceil(8);
                let endian = field.effective_endian(self.m().default_endian);
                let source = self.carrier(field, &value);
                let carrier = IntCarrier::held(self.l().codec_int_carrier(&field.sce_type), n);
                if n == 1 {
                    body.push(self.put_u8(&rust_byte_written(&source, carrier)));
                } else {
                    for e in encode_multibyte_unified(
                        &source,
                        n,
                        endian,
                        crate::generator::Language::Rust,
                        carrier,
                    ) {
                        body.push(self.put_u8(&e));
                    }
                }
            }
            BitSize::Tail | BitSize::LengthRef { .. } => {
                body.extend(self.byte_run_write(&value));
            }
            BitSize::Vle { width_bits } => {
                body.push(self.put_vle(&value, *width_bits));
            }
            BitSize::QuicVarint { width_bits } => {
                body.push(self.put_quic_varint(&value, *width_bits));
            }
            BitSize::Repeat { .. } | BitSize::TlvChain { .. } => {
                let list = list.expect("the plan walks a list it writes");
                let child = self
                    .child(field)
                    .expect("`check` found the codec a list holds");
                // The inputs of the entry codec that the chain supplies: one
                // value for each entry, 1 when the entry just written has the
                // identifier the bind waits for, and 0 for the first.
                let binds: Vec<(String, String, u64)> = list
                    .previous
                    .iter()
                    .map(|(input, previous)| {
                        (
                            input.clone(),
                            format!("_prev_{}", filters::to_snake_case(input.clone())),
                            *previous,
                        )
                    })
                    .collect();
                for (_, local, _) in &binds {
                    body.push(format!("let mut {local}: u8 = 0;"));
                }
                let supplied = |name: &str| {
                    binds
                        .iter()
                        .find(|(input, _, _)| input == name)
                        .map(|(_, local, _)| local.clone())
                };
                let args = child_alias(field)
                    .map(|alias| self.thread_args_supplying(alias, derived, &supplied))
                    .unwrap_or_default();
                let updates: Vec<String> = binds
                    .iter()
                    .map(|(_, local, previous)| {
                        format!(
                            "    {local} = u8::from({} == {previous}u64);",
                            self.entry_identifier(field, "&_e")
                        )
                    })
                    .collect();
                // A chain whose membership a group holds is walked as slots:
                // each entry written as it is, and the named one, whose
                // identifier is all of it, written from the kind's entry. The
                // identifier the named entry has is the key, which a bind of
                // the entry after it reads.
                let named_updates = |key: u64| -> Vec<String> {
                    binds
                        .iter()
                        .map(|(_, local, previous)| {
                            format!("{local} = u8::from({key}u64 == {previous}u64);")
                        })
                        .collect()
                };
                if self.sizing.get() {
                    // Each entry's size, the inputs the chain hands the next one
                    // updated as the write updates them. An entry the write
                    // hands the flag that says another follows is sized with
                    // that flag set as the write sets it, by the entry's
                    // `size_of_in`, so a width the flag decides is the one the
                    // write writes.
                    let pass = self.size_pass(child_alias(field).unwrap_or_default(), &field.id);
                    let ends = self.chain_end_flag(list).map(|member| {
                        format!(
                            ", &{}::{member}(_i + 1 < {})",
                            child.overrides_path,
                            self.count_local(field)
                        )
                    });
                    let (by, over) = match &ends {
                        Some(over) => ("size_of_in", over.as_str()),
                        None => ("size_of", ""),
                    };
                    let size = |entry: &str| {
                        format!(
                            "_n += {}::{by}({entry}{args}{over}){pass};",
                            child.type_name
                        )
                    };
                    match list.slots {
                        Some(key) => {
                            let named =
                                format!("&{}::named()", key_type(self.name(), &field.id, key));
                            body.push(if ends.is_some() {
                                format!("for (_i, _s) in {value}.enumerate() {{")
                            } else {
                                format!("for _s in {value} {{")
                            });
                            body.push("    match _s {".to_string());
                            body.push(format!("        {RUNTIME_CODEC}::Slot::Entry(_e) => {{"));
                            body.push(format!("            {}", size("&_e")));
                            body.extend(updates.iter().map(|u| format!("        {u}")));
                            body.push("        }".to_string());
                            body.push(format!("        {RUNTIME_CODEC}::Slot::Named => {{"));
                            body.push(format!("            {}", size(&named)));
                            body.extend(
                                named_updates(key)
                                    .iter()
                                    .map(|u| format!("            {u}")),
                            );
                            body.push("        }".to_string());
                            body.push("    }".to_string());
                            body.push("}".to_string());
                        }
                        None => {
                            // A list held to its law is walked through it
                            // where the write walks it so.
                            body.push(match &ends {
                                Some(_) if list.lawful => {
                                    format!("for (_i, _e) in {value}.into_iter().enumerate() {{")
                                }
                                Some(_) => format!("for (_i, _e) in {value}.enumerate() {{"),
                                None => format!("for _e in {value} {{"),
                            });
                            body.push(format!("    {}", size("&_e")));
                            body.extend(updates);
                            body.push("}".to_string());
                        }
                    }
                } else if let Some(key) = list.slots {
                    let pass = self.child_write(child_alias(field).unwrap_or_default(), &field.id);
                    let named = format!("{}::named()", key_type(self.name(), &field.id, key));
                    let named_updates = named_updates(key);
                    let (head, overrides) = match self.chain_end_flag(list) {
                        Some(member) => (
                            format!("for (_i, _s) in {value}.enumerate() {{"),
                            format!(
                                ", &{}::{member}(_i + 1 < {})",
                                child.overrides_path,
                                self.count_local(field)
                            ),
                        ),
                        None => (format!("for _s in {value} {{"), String::new()),
                    };
                    let write = if overrides.is_empty() {
                        "write_form"
                    } else {
                        "write_form_in"
                    };
                    body.push(head);
                    body.push("    match _s {".to_string());
                    body.push(format!("        {RUNTIME_CODEC}::Slot::Entry(_e) => {{"));
                    body.push(format!(
                        "            {}::{write}(&_e, w{args}{overrides}){pass};",
                        child.trait_path
                    ));
                    body.extend(updates.iter().map(|u| format!("        {u}")));
                    body.push("        }".to_string());
                    body.push(format!("        {RUNTIME_CODEC}::Slot::Named => {{"));
                    body.push(format!(
                        "            {}::{write}(&{named}, w{args}{overrides}){pass};",
                        child.trait_path
                    ));
                    body.extend(named_updates.iter().map(|u| format!("            {u}")));
                    body.push("        }".to_string());
                    body.push("    }".to_string());
                    body.push("}".to_string());
                } else {
                    let pass = self.child_write(child_alias(field).unwrap_or_default(), &field.id);
                    match self.chain_end_flag(list) {
                        // Every entry but the last says another follows: the flag is
                        // derived from where the entry stands, and set as it is
                        // written.
                        Some(member) => {
                            let count = self.count_local(field);
                            // A list held to its law is walked through it, which
                            // holds each entry to the law again (docs/adr/0065 §6 R8).
                            let walk = if list.lawful {
                                format!("{value}.into_iter()")
                            } else {
                                value.clone()
                            };
                            body.push(format!("for (_i, _e) in {walk}.enumerate() {{"));
                            body.push(format!(
                            "    {}::write_form_in(&_e, w{args}, &{}::{member}(_i + 1 < {count})){pass};",
                            child.trait_path, child.overrides_path
                        ));
                        }
                        None => {
                            body.push(format!("for _e in {value} {{"));
                            body.push(format!(
                                "    {}::write_form(&_e, w{args}){pass};",
                                child.trait_path
                            ));
                        }
                    }
                    body.extend(updates);
                    body.push("}".to_string());
                }
            }
            BitSize::Embed => {
                let child = self
                    .child(field)
                    .expect("`check` found the codec a body holds");
                let args = child_alias(field)
                    .map(|alias| self.thread_args(alias, derived))
                    .unwrap_or_default();
                if self.sizing.get() {
                    body.push(format!(
                        "_n += {}::size_of({value}{args}){};",
                        child.type_name,
                        self.size_pass(child_alias(field).unwrap_or_default(), &field.id)
                    ));
                } else {
                    body.push(format!(
                        "{}::write_form({value}, w{args}){};",
                        child.trait_path,
                        self.child_write(child_alias(field).unwrap_or_default(), &field.id)
                    ));
                }
            }
        }
        match guard {
            Guard::Present => {
                lines.push(format!("if let Some(_v) = {} {{", self.read_src(field)));
                lines.extend(body.into_iter().map(|line| format!("    {line}")));
                lines.push("}".to_string());
            }
            // Derived whole and gated: written where the field it gates is
            // present is the gate's business, and this field's gate is one flag
            // of a carrier, read as the codec reads it.
            Guard::Gate => lines.extend(self.guarded_by_flag(field, body, derived)),
            Guard::Always => lines.extend(body),
        }
    }

    /// The entries of the identities the chain `chain` writes from fields of
    /// their own (docs/adr/0180, amendment of 2026-12-18), each where its
    /// field holds a body: the header of its identity, the flag that says
    /// another entry follows set where a later field holds one or the list
    /// holds any, then the body by its codec; or, sizing, the width of each.
    fn kept_entries(&self, chain: &CodecField, derived: &Derived, lines: &mut Vec<String>) {
        let kept: Vec<&KeptWrite> = self.kept_of(chain).collect();
        for (place, entry) in kept.iter().enumerate() {
            let follows = kept[place + 1..]
                .iter()
                .map(|later| format!("{}.is_some()", self.kept_read(later)))
                .chain(std::iter::once(format!("{} > 0", self.count_local(chain))))
                .collect::<Vec<_>>()
                .join(" || ");
            let body = self.child_of_plan(&entry.alias);
            let args = self.thread_args_supplying(&entry.alias, derived, &|input| {
                entry
                    .supplied
                    .iter()
                    .any(|supplied| supplied == input)
                    .then(|| "0".to_string())
            });
            lines.push(format!("if let Some(_b) = {} {{", self.kept_read(entry)));
            for (byte, flag) in &entry.header {
                let written = match flag {
                    None => format!("0x{byte:02X}"),
                    Some(bit) => {
                        let set = match bit {
                            0 => format!("u8::from({follows})"),
                            bit => format!("(u8::from({follows}) << {bit})"),
                        };
                        match byte {
                            0 => set,
                            byte => format!("0x{byte:02X} | {set}"),
                        }
                    }
                };
                lines.push(format!("    {}", self.put_u8(&written)));
            }
            if self.sizing.get() {
                lines.push(format!(
                    "    _n += {}::size_of(_b{args}){};",
                    body.type_name,
                    self.size_pass(&entry.alias, &chain.id)
                ));
            } else {
                lines.push(format!(
                    "    {}::write_form(_b, w{args}){};",
                    body.trait_path,
                    self.child_write(&entry.alias, &chain.id)
                ));
            }
            lines.push("}".to_string());
        }
    }

    /// Each input the body of an identity a chain writes from a field of its
    /// own says that the chain hands only after the entry a bind waits for,
    /// held clear (docs/adr/0180, amendment of 2026-12-18): no entry is written
    /// before such a field, so a body that says one set has no frame. Made in
    /// the prologue, so nothing is written first.
    fn kept_checks(&self, lines: &mut Vec<String>) {
        for entry in &self.kept {
            for (input, partly) in &entry.clear {
                let says = format!(
                    "{}::input_{}",
                    self.child_of_plan(&entry.alias).type_name,
                    filters::to_snake_case(input.clone())
                );
                // A body that says the input in every value is held by the
                // function that reads it (clippy::redundant_closure).
                let set = if *partly {
                    format!("|_b| {says}(_b) == Some(true)")
                } else {
                    says
                };
                lines.push(format!(
                    "if {}.is_some_and({set}) {{\n    return Err({});\n}}",
                    self.kept_read(entry),
                    self.refuse(RefusalKind::PresentIfMismatch, &entry.chain)
                ));
            }
        }
    }

    /// A derived field that is itself gated: written when its gate flag is set,
    /// as the gate flag the codec computes says.
    fn guarded_by_flag(
        &self,
        field: &CodecField,
        body: Vec<String>,
        derived: &Derived,
    ) -> Vec<String> {
        let gate = field.present_if.as_ref().expect("a gated field has a gate");
        let mut out = vec![format!("if {} {{", self.gate_test(gate, derived))];
        out.extend(body.into_iter().map(|line| format!("    {line}")));
        out.push("}".to_string());
        out
    }

    fn carrier_read(&self, field: &CodecField, derived: &Derived) -> String {
        self.read(field, derived)
    }

    /// The statements that write a bytes or text value `value`, its bounds
    /// having been the source's to keep (docs/adr/0077 §3), or, sizing, add
    /// its length: the run of slices its source presents, one write for each
    /// slice (docs/adr/0171, decision 7), which is one write for the one slice
    /// a `Bytes` holds. A text is such a run, of the UTF-8 bytes of the texts
    /// it is gathered from (docs/adr/0180, amendment of 2026-12-17), so it is
    /// written by these statements too and its length is the sum of theirs.
    /// A cold body writes the run through the runtime's write of a run out of
    /// line (docs/adr/0173 decision 3), which takes the run as the walk of its
    /// slices, so one copy writes a run laid out and a run its sender walks
    /// (docs/adr/0204).
    fn byte_run_write(&self, value: &str) -> Vec<String> {
        if self.sizing.get() {
            return vec![format!("_n += {value}.len();")];
        }
        match self.input.site {
            ReadSite::Cold => vec![format!("{RUNTIME_COLD}::put_run(w, {value}.inner())?;")],
            ReadSite::Entry | ReadSite::Hot => vec![format!("{value}.write_to(w)?;")],
        }
    }

    /// The statement that writes the byte `byte` into the sink `w`: through the
    /// runtime's write out of line in a cold body (docs/adr/0173 decision 3),
    /// and by the sink's own write at every other.
    fn put_u8(&self, byte: &str) -> String {
        if self.sizing.get() {
            return "_n += 1;".to_string();
        }
        match self.input.site {
            ReadSite::Cold => format!("{RUNTIME_COLD}::put_u8(w, {byte})?;"),
            ReadSite::Entry | ReadSite::Hot => format!("w.write_u8({byte})?;"),
        }
    }

    /// The statement that writes `value`, a `vle_u<width_bits>` field, into the
    /// sink `w`: through the runtime's write out of line in a cold body, at the
    /// field's width (docs/adr/0173 decision 3), and by the sink's own write of
    /// that width at every other.
    fn put_vle(&self, value: &str, width_bits: u32) -> String {
        if self.sizing.get() {
            // One width function out of line for every codec (docs/adr/0200).
            let wide = rust_widened(value, &format!("u{width_bits}"), "u64");
            return format!("_n += {RUNTIME_CODEC}::vle_width({wide}, {width_bits});");
        }
        match self.input.site {
            ReadSite::Cold => {
                let wide = rust_widened(value, &format!("u{width_bits}"), "u64");
                format!("{RUNTIME_COLD}::put_vle(w, {wide}, {width_bits})?;")
            }
            ReadSite::Entry | ReadSite::Hot => format!("w.write_vle_u{width_bits}({value})?;"),
        }
    }

    /// The statement that writes `value`, a `quic-varint` field of
    /// `width_bits`, into the sink `w` (docs/adr/0198): through the runtime's
    /// write out of line in a cold body, and by the sink's own write at every
    /// other, `SceSink::write_quic_varint_inner` of the value widened. The
    /// write of each width is `SceSinkExt`'s, the same call, which a codec does
    /// not name, so no codec brings that trait into scope. A 64-bit value is held
    /// to the sixty-two bits the encoding carries before the first byte
    /// ([`Self::varint_checks`]).
    fn put_quic_varint(&self, value: &str, width_bits: u32) -> String {
        let wide = rust_widened(value, &format!("u{width_bits}"), "u64");
        if self.sizing.get() {
            return format!("_n += {RUNTIME_CODEC}::quic_varint_len({wide});");
        }
        match self.input.site {
            ReadSite::Cold => format!("{RUNTIME_COLD}::put_quic_varint(w, {wide})?;"),
            ReadSite::Entry | ReadSite::Hot => format!("w.write_quic_varint_inner({wide})?;"),
        }
    }
}

/// What the prologue computed: the value of each derived element.
#[derive(Default)]
struct Derived {
    /// Fields derived whole, by id: the local that holds the value.
    fields: std::collections::BTreeMap<String, String>,
    /// Flags of a carrier that are derived, by carrier id. The carrier's value
    /// is the one its source presents, with those bit-ranges replaced.
    flags: std::collections::BTreeMap<String, Vec<DerivedFlag>>,
    /// The carrier a tag that leaves flags out is read from (docs/adr/0100
    /// §1.1), by id: the local that holds the arm's tag and the bits the tag
    /// covers, which the tag replaces before any flag is folded in.
    tags: std::collections::BTreeMap<String, (String, u64)>,
}

struct DerivedFlag {
    flag: String,
    /// A local that holds the number (`Number`) or the truth (`Bool`).
    value: String,
    /// The Rust type of that local, so that a conversion to the carrier's type
    /// is written only where the two differ.
    ty: String,
    kind: FlagValue,
}

enum FlagValue {
    Number,
    Bool,
    /// A number there may be none of, a local of `Option`: a length of
    /// content a gate may leave out, or the tag of gated bodies. The carrier
    /// keeps the bits the source presents when there is not.
    Optional,
}

/// What a derived number is measured from: the local that holds the measure (0
/// while the content is absent), and, for content that may be absent, the test
/// that it is there.
struct Measure {
    number: String,
    present: Option<String>,
}

impl Derived {
    /// Fold the derived flags of each carrier into the carrier's value, which
    /// the wire then reads as `_c_<carrier>`. Emitted after the flags' values
    /// exist and before the first write.
    fn close(&self, plan: &Plan<'_>, lines: &mut Vec<String>) {
        for (carrier_id, flags) in &self.flags {
            let carrier = plan
                .m()
                .fields
                .iter()
                .find(|f| &f.id == carrier_id)
                .expect("a derived flag belongs to a carrier of the codec");
            let ty = plan.l().type_name(&carrier.sce_type);
            // The bits the document fixes hold its values, whatever the source
            // presents in them (docs/adr/0100 §3): all the carrier's fixed
            // flags at once, which no other derivation reaches
            // (`CodecRoles::fixed_and_derived`).
            let fixed = fixed_flag_bits(carrier);
            let every_bit = flag_bits(0, carrier.sce_type.int_bit_width().unwrap_or(64));
            // A carrier whose every bit the document fixes is that number
            // alone, and nothing of it is read off the source.
            let fixed_whole = fixed.filter(|bits| bits.mask == every_bit);
            // The carrier as the source presents it, each derived bit-range
            // replaced in turn. `compound` is whether `value` needs parentheses
            // to be the left operand of the next `&`.
            let mut value = match fixed_whole {
                Some(bits) => format!("0x{:X}", bits.value),
                None => plan.source_read(carrier),
            };
            let mut compound = false;
            // The tag sets no bit outside those it covers, so it is or-ed in
            // whole where they are cleared.
            if let Some((tag, mask)) = self.tags.get(carrier_id) {
                value = format!("({value} & !0x{mask:X}) | {tag}");
                compound = true;
            }
            // Bits fixed to zero are cleared with nothing or-ed in (clippy's
            // `identity_op`).
            if let Some(bits) = fixed.filter(|_| fixed_whole.is_none()) {
                let kept = if compound {
                    format!("({value})")
                } else {
                    value
                };
                value = if bits.value == 0 {
                    format!("{kept} & !0x{:X}", bits.mask)
                } else {
                    format!("({kept} & !0x{:X}) | 0x{:X}", bits.mask, bits.value)
                };
                compound = true;
            }
            // Flags that are a number only while there is content to measure.
            let mut optional: Vec<(&DerivedFlag, &FlagDef)> = Vec::new();
            for derived in flags {
                let def = carrier
                    .flags
                    .iter()
                    .find(|d| d.name == derived.flag)
                    .expect("a derived flag is a flag of its carrier");
                let width_mask = flag_bits(0, def.width);
                let mask = width_mask << def.bit;
                let element = format!("{carrier_id}.{}", derived.flag);
                let bits = match derived.kind {
                    FlagValue::Optional => {
                        optional.push((derived, def));
                        continue;
                    }
                    FlagValue::Bool => format!("{ty}::from({})", derived.value),
                    FlagValue::Number => {
                        // A number the flag's bit-range cannot hold is not a
                        // frame. Where the grammar bounds it within the bits (a
                        // known arm's tag, a parent's tag of a body that holds
                        // none past them, a count held to its list's bound),
                        // there is nothing to check.
                        if plan
                            .encode
                            .totality
                            .refuses(RefusalKind::LengthOutOfRange, &element)
                        {
                            lines.push(format!(
                                "if {} > 0x{width_mask:X} {{\n    return Err({});\n}}",
                                derived.value,
                                plan.refuse(RefusalKind::LengthOutOfRange, &element)
                            ));
                        }
                        if derived.ty == ty {
                            // Already the carrier's type: a conversion to it
                            // is the identity.
                            derived.value.clone()
                        } else {
                            // Within the bit-range, so within the carrier's
                            // type: the conversion keeps the value.
                            let narrowed = format!(
                                "_v_{}_{}",
                                plan.l().codec_field_id(&carrier.id),
                                filters::to_snake_case(derived.flag.clone())
                            );
                            lines
                                .push(format!("let {narrowed}: {ty} = {} as {ty};", derived.value));
                            narrowed
                        }
                    }
                };
                // Drop the `<< 0` no-op for a flag at bit 0.
                let placed = if def.bit == 0 {
                    bits
                } else {
                    format!("({bits} << {})", def.bit)
                };
                // A flag that is its whole carrier leaves no bit to keep
                // (clippy::erasing_op refuses the mask of none).
                value = if mask == every_bit {
                    placed
                } else if compound {
                    format!("(({value}) & !0x{mask:X}) | {placed}")
                } else {
                    format!("({value} & !0x{mask:X}) | {placed}")
                };
                compound = true;
            }
            // The flags a parent sets replace the bits the source presents.
            let sets: Vec<&FlagDef> = plan
                .overridable()
                .into_iter()
                .filter(|(c, _)| c.id == carrier.id)
                .map(|(_, def)| def)
                .collect();
            let local = plan.carrier_local(carrier);
            let binding = if sets.is_empty() && optional.is_empty() {
                "let"
            } else {
                "let mut"
            };
            lines.push(format!("{binding} {local}: {ty} = {value};"));
            for (derived, def) in optional {
                let width_mask = flag_bits(0, def.width);
                let element = format!("{carrier_id}.{}", derived.flag);
                // Within the bit-range, so within the carrier's type; a number
                // of the carrier's type already is.
                let placed = if derived.ty == ty {
                    shl("_n", def.bit)
                } else {
                    shl(&format!("(_n as {ty})"), def.bit)
                };
                let check = if plan
                    .encode
                    .totality
                    .refuses(RefusalKind::LengthOutOfRange, &element)
                {
                    format!(
                        "    if _n > 0x{width_mask:X} {{\n        return Err({});\n    }}\n",
                        plan.refuse(RefusalKind::LengthOutOfRange, &element)
                    )
                } else {
                    String::new()
                };
                let mask = width_mask << def.bit;
                let set = if mask != every_bit {
                    format!("({local} & !0x{mask:X}) | {placed}")
                } else if derived.ty == ty {
                    "_n".to_string()
                } else {
                    format!("_n as {ty}")
                };
                lines.push(format!(
                    "if let Some(_n) = {} {{\n{check}    {local} = {set};\n}}",
                    derived.value,
                ));
            }
            for def in sets {
                lines.push(format!(
                    "if let Some(_o) = over.{member} {{\n    {local} = ({local} & !0x{mask:X}) | {placed};\n}}",
                    member = plan.override_member(carrier, &def.name),
                    mask = 1u64 << def.bit,
                    placed = shl(&format!("{ty}::from(_o)"), def.bit),
                ));
            }
        }
    }
}

/// The runs `runs` of the tags the arms name, ascending, as runs of the domain
/// of a tag that leaves the bits `except` out (docs/adr/0100 §1.1): two runs with
/// no tag of the domain between them are one, the form the runtime's
/// `TagSpace::masked` takes its runs in. With `except` 0 it is `runs`.
pub(super) fn domain_runs(runs: &[(u64, u64)], except: u64) -> Vec<(u64, u64)> {
    let mut out: Vec<(u64, u64)> = Vec::new();
    for &(first, last) in runs {
        match out.last_mut() {
            Some(before) if next_in_domain(before.1, except).is_none_or(|tag| tag >= first) => {
                before.1 = last;
            }
            _ => out.push((first, last)),
        }
    }
    out
}

/// The least tag past `after` that sets no bit of `except`, or `None` where
/// every one does: each step clears the highest excepted bit set, with the bits
/// below it, and carries into the bit above.
fn next_in_domain(after: u64, except: u64) -> Option<u64> {
    let mut tag = after.checked_add(1)?;
    while tag & except != 0 {
        let high = 63 - (tag & except).leading_zeros();
        let through = if high == 63 {
            u64::MAX
        } else {
            (2u64 << high) - 1
        };
        tag = (tag | through).checked_add(1)?;
    }
    Some(tag)
}

/// `value` shifted right by `bit`, with no shift at bit 0 (a shift by nothing is
/// an operation clippy refuses in generated code).
fn shr(value: &str, bit: u32) -> String {
    if bit == 0 {
        value.to_string()
    } else {
        format!("({value} >> {bit})")
    }
}

/// `value` shifted left by `bit`, with no shift at bit 0.
fn shl(value: &str, bit: u32) -> String {
    if bit == 0 {
        value.to_string()
    } else {
        format!("({value} << {bit})")
    }
}

/// The type a source's accessor returns for a list whose entries say
/// `entry_trait`, within the bound `bound` (its `MAX`, or its `MAX, MIN`): the
/// runtime's `BoundedIter` over a walk that counts its own entries
/// (`ExactSizeIterator`), so the count a codec writes before the entries is the
/// length of the walk it then writes, and the walk holds no count beside it
/// that the entries could disagree with. A source whose entries are not
/// counted by their own walk presents them through `BoundedIter::counting`.
fn list_walk_type(entry_trait: &str, bound: &str) -> String {
    format!(
        "{RUNTIME_CODEC}::BoundedIter<impl ExactSizeIterator<Item = impl {entry_trait}> + Clone, {bound}>"
    )
}

/// The write of the list `field` in `program`, which the plan walks.
fn list_write_of<'p>(program: &'p [Write<'_>], field: &CodecField) -> &'p ListWrite {
    program
        .iter()
        .find_map(|write| match write {
            Write::Streamed {
                field: written,
                list: Some(list),
                ..
            } if written.id == field.id => Some(list),
            _ => None,
        })
        .expect("the plan writes a list it holds")
}

/// The iterator over the entries of the list `l`, written as `list` says: a
/// list held to its law is walked through it, as its write walks it.
fn end_walk(l: &str, list: &ListWrite) -> String {
    if list.lawful {
        format!("{l}.into_iter()")
    } else {
        l.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::{body_write_attribute, domain_runs, list_walk_type, mentions};

    /// A codec's printed write is out of line where two sites or more of its
    /// set write it and its body is larger than its call; it carries no
    /// attribute where one site writes it, or where its body is no larger than
    /// its call; and a build that asks every write inlined inlines it whatever
    /// its sites (docs/adr/0219, amendment of 2026-12-13).
    #[test]
    fn a_body_write_is_placed_by_its_sites_and_its_size() {
        let never = "\x20   #[inline(never)]\n";
        let always = "\x20   #[inline(always)]\n";
        assert_eq!(body_write_attribute(false, 2, false), never);
        assert_eq!(body_write_attribute(false, 5, false), never);
        assert_eq!(body_write_attribute(false, 1, false), "");
        assert_eq!(body_write_attribute(false, 0, false), "");
        assert_eq!(body_write_attribute(false, 2, true), "");
        assert_eq!(body_write_attribute(true, 2, false), always);
        assert_eq!(body_write_attribute(true, 1, true), always);
    }

    /// A list's walk is typed as one that counts its own entries, so the
    /// length a codec writes before the entries is read from the walk it
    /// writes: no source can hand a walk whose count stands beside it.
    #[test]
    fn a_list_is_presented_as_a_walk_that_counts_its_own_entries() {
        assert_eq!(
            list_walk_type("super::entry::EntryForm", "{ usize::MAX }, 1"),
            "::sce_forge_runtime::codec::BoundedIter<impl ExactSizeIterator<Item = impl \
             super::entry::EntryForm> + Clone, { usize::MAX }, 1>"
        );
    }

    /// A local is named where it stands alone, not as a member or a part of
    /// another name.
    #[test]
    fn a_local_is_named_where_it_stands_alone() {
        assert!(mentions("_out.header = header;", "header"));
        assert!(!mentions("_out.header = 0;", "header"));
        assert!(!mentions("let _n = len;", "n"));
        assert!(mentions("read(cursor, n)", "n"));
        assert!(mentions("for _ in 0..n {", "n"));
        assert!(mentions("for _ in 0..=n {", "n"));
        assert!(!mentions("for _ in 0.._out.n {", "n"));
    }

    #[test]
    fn runs_with_no_tag_of_the_domain_between_them_are_one_run() {
        // Bit 7 left out: 0x7F and 0x100 are neighbours in the domain.
        assert_eq!(
            domain_runs(&[(0x7E, 0x7F), (0x100, 0x100), (0x102, 0x102)], 0x80),
            vec![(0x7E, 0x100), (0x102, 0x102)]
        );
        // Nothing left out: the runs as the arms name them.
        assert_eq!(domain_runs(&[(0, 2), (4, 4)], 0), vec![(0, 2), (4, 4)]);
        // The last tag of the domain ends the runs.
        assert_eq!(
            domain_runs(&[(0x21, 0x21), (0x7F, 0x7F)], 0x80),
            vec![(0x21, 0x21), (0x7F, 0x7F)]
        );
    }
}
