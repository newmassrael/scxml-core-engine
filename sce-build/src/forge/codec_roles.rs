// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Which element of a codec a value presents, and which the encoding derives
//! (docs/adr/0058 §1).
//!
//! An element of a codec is either **presented** — information the value carries
//! that nothing else on the wire determines — or **derived** — determined by what
//! is presented. The rule is by declaration and not by appearance: an element is
//! derived only where the codec declares the derivation, and the declarations are
//! the ones a decoder reads to walk a frame:
//!
//! - a length field named by `sce:length-field` is the length of the bytes or
//!   string that points at it ([`Derivation::LengthOf`]);
//! - a count field named by `<sce:repeat count=>` is the length of its list
//!   ([`Derivation::CountOf`]);
//! - a field named by `sce:length-from` on an embedded body is that body's
//!   encoded length ([`Derivation::EncodedLengthOf`]);
//! - the tag of an own-field `<sce:variant>` is the active arm's
//!   ([`Derivation::VariantTag`]), and so is each flag of the field that the
//!   tag covers: a gate on one is a [`Check`] of the field against the tag;
//! - the bit-range of a carrier named by `<sce:variant-dispatch flag=>` on an
//!   import is filled from the embedded variant's active arm
//!   ([`Derivation::ParentTag`]);
//! - the flag a `<sce:tlv-chain terminate-on="entry-flag">` ends on is set on
//!   every entry but the last ([`Derivation::ChainContinuation`]);
//! - the flag a field is gated on (`sce:present-if="carrier.flag"`) is set
//!   exactly when the field is present ([`Derivation::PresenceOf`]), for the
//!   gated fields a source presents: a gated field that is itself derived (the
//!   length of a gated payload, gated by the same flag) follows the flag and says
//!   nothing back. A gate of any other form (a disjunction, a flag-input, a
//!   chain's membership) names no one flag to set, so it is a [`Check`] the
//!   measure holds a source to;
//! - a field or a flag the document fixes (`sce:fixed`, `fixed`) holds the one
//!   value its declaration states ([`Derivation::Fixed`], docs/adr/0100 §3),
//!   derived from the declaration alone.
//!
//! Everything else is presented, a header flag bit among it: a flag that says
//! something the content does not (a header bit that marks an interest as a
//! subscription to tokens or not) is a thing a value can say.
//!
//! This is the one place the classification is written. The generator's
//! decoder reads the same declarations, and the encoder that derives from them
//! (ADR 0058, step 2) reads this module and not the model a second time.
//! [`CodecRoles::table`] renders it as the table a consumer reads to see which
//! of the values it sets by hand would move.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::forge::codec_constraints::{
    body_uses, fixed_values, flag_bits, DispatchBits, TagPartition, UseSite,
};
use crate::forge::codec_totality::{child_alias, variant_tag_type};
use crate::forge::generator::ImportContext;
use crate::forge::model::{
    BitSize, CodecEncoding, CodecField, CodecModel, CodecVariant, CountRef, EmbedDispatch,
    FlagBind, FlagBindSource, FlagDef, PresentIfAtom, PresentIfPredicate, PresentIfScope,
    TlvEntryId, TlvTerminateStrategy,
};

/// One element of a codec, as the table names it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum ElementId {
    /// A field of the codec.
    Field(String),
    /// A named bit-range of a field (`field.flag`).
    Flag { field: String, flag: String },
    /// The arm of the codec's `<sce:variant>`, whole.
    Variant,
}

impl ElementId {
    /// The element a reference names: `field` or the dotted `field.flag`.
    fn of_reference(reference: &str) -> ElementId {
        match reference.split_once('.') {
            Some((field, flag)) => ElementId::Flag {
                field: field.trim().to_string(),
                flag: flag.trim().to_string(),
            },
            None => ElementId::Field(reference.trim().to_string()),
        }
    }

    /// The element as a refusal names it: `the field 'start'`, or
    /// `the flag 'header.mid'`.
    pub fn label(&self) -> String {
        match self {
            ElementId::Field(_) => format!("the field '{self}'"),
            ElementId::Flag { .. } => format!("the flag '{self}'"),
            ElementId::Variant => "the variant".to_string(),
        }
    }
}

impl fmt::Display for ElementId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ElementId::Field(field) => f.write_str(field),
            ElementId::Flag { field, flag } => write!(f, "{field}.{flag}"),
            ElementId::Variant => f.write_str("<variant>"),
        }
    }
}

/// The bytes or string that a length element is the length of, and what the
/// declaration adds to it (`sce:length-arith`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Measured {
    pub field: String,
    pub arith: i32,
}

/// How the encoding determines a derived element.
///
/// Several declarations of one kind may name one element: a count shared by two
/// lists, a length shared by two fields. They are one derivation with several
/// sources, and the sources must then agree in size — a check the encoder's
/// measure makes, not a second derivation ([`Derivation::sources`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Derivation {
    /// The length of `contents`, bytes or string fields that name this element
    /// in `sce:length-field`, each less its `sce:length-arith`.
    LengthOf { contents: Vec<Measured> },
    /// The number of entries of `lists`, `<sce:repeat count=>` fields.
    CountOf { lists: Vec<String> },
    /// The encoded length of `bodies`, embedded codecs that name this element
    /// in `sce:length-from`.
    EncodedLengthOf { bodies: Vec<String> },
    /// The tag of the active arm. `default_arm_presents` is true where the
    /// codec has a `<sce:default>` arm: that arm keeps the tag it could not
    /// name, so the arm presents it. A tag read off a whole field derives the
    /// field and each flag of it, and one that leaves flags out
    /// (`tag-except`, docs/adr/0100 §1.1) the flags it covers.
    VariantTag { default_arm_presents: bool },
    /// The bit-range filled from the active arm of the variants embedded as
    /// `embeds`, which the import declares with `<sce:variant-dispatch>`: an
    /// embedded field by its id, or an arm of the codec's own variant whose
    /// import declares it (docs/adr/0100 §1.2), `<arm 0x..>` or `<default>`.
    ParentTag { embeds: Vec<String> },
    /// The flag of each entry of `chains`, set on every entry but the last: the
    /// flag the chain ends on (`terminate-on="entry-flag"`).
    ChainContinuation { chains: Vec<String> },
    /// The flag that gates `gated`: set exactly when each of them is present
    /// (clear exactly when it is, for a field gated on `!flag`). A flag and the
    /// presence it announces are one fact, kept by the value in the presence and
    /// by the encoding in the flag. Only a gate of the one-flag form is
    /// derived; any other is a [`Check`].
    PresenceOf { gated: Vec<Gated> },
    /// The flag a parent binds to a flag-input of the codecs `binders` hold,
    /// each of which says the input itself (docs/adr/0065 §6 R4a): the input
    /// the body or the arm says. Where none of them is there, the carrier
    /// keeps the bit the value presents.
    BoundInput { binders: Vec<Binder> },
    /// A flag of the disjunction `gates`, which decides a group
    /// (docs/adr/0065 §6 R4c): the value the arm the value holds gives it, or
    /// the one it has while the value holds no arm.
    ArmOf { gates: Vec<GateVar> },
    /// The one value the document fixes the element to (`sce:fixed` on a
    /// field, `fixed` on a flag; docs/adr/0100 §3): derived from the
    /// declaration alone, so nothing the value says reaches it.
    Fixed { value: u64 },
}

/// A body or an arm whose codec says a flag-input the parent binds to one of
/// its flags.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binder {
    /// The import alias of the codec.
    pub alias: String,
    /// The codec's input the flag is bound to.
    pub input: String,
    pub site: BindSite,
}

/// Where the parent holds a codec it binds an input of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BindSite {
    /// An embedded body, the field `field`.
    Embed { field: String },
    /// A list or a chain, the field `field`: one bound value for every entry.
    List { field: String },
    /// The arms of the variant whose body is the codec.
    Arm,
}

impl BindSite {
    /// The element a refusal at this site names: the field, or the alias of
    /// the arm's codec.
    pub fn element<'a>(&'a self, alias: &'a str) -> &'a str {
        match self {
            BindSite::Embed { field } | BindSite::List { field } => field,
            BindSite::Arm => alias,
        }
    }
}

/// How the encode of a codec knows one of its flag-inputs, when the value says
/// it (docs/adr/0065 §6 R4a). The decode is handed every input by the parent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputSource {
    /// The one presented field gated on the input alone: the input is set
    /// exactly when the field is present (absent, for a field gated on
    /// `!input`).
    Gate { field: String, when_clear: bool },
    /// The one embedded body, always there, that the codec hands the input on
    /// to as the input `input` of the codec imported as `alias`, which says it.
    Forward {
        embed: String,
        alias: String,
        input: String,
        /// The body says it in some of its values only (§6 R4e), so this codec
        /// does too.
        partly: bool,
    },
    /// The group the input decides ([`GateGroup`]): the input is set exactly
    /// when the value holds the group's side present while it holds.
    Group,
    /// The variant, every arm of which the codec hands the input on to and
    /// says it (docs/adr/0065 §6 R4d): a value holds one arm, so one thing says
    /// the input in any value. `arms` maps the alias of each arm's codec to the
    /// input of it that is bound.
    EveryArm { arms: BTreeMap<String, String> },
    /// The variant, some arm of which the codec hands the input on to, the
    /// others not reading it (docs/adr/0065 §6 R4e): an arm that says it says it,
    /// and a value in any other arm has no bit the input could change, so nothing
    /// is left for the codec to be handed. `arms` is as above.
    SomeArms { arms: BTreeMap<String, String> },
    /// The one list the codec hands the input on to, every entry of which says
    /// it (docs/adr/0065 §6 R8): the list's start is the input, empty or not.
    /// The list `list` holds entries of the codec imported as `alias`, whose
    /// input `input` is bound; a gated list says nothing while it is absent.
    List {
        list: String,
        alias: String,
        input: String,
        partly: bool,
    },
}

impl InputSource {
    /// Whether a value can say nothing of the input, so that reading it off a
    /// source answers an `Option` (docs/adr/0065 §6 R4e).
    pub fn is_partial(&self) -> bool {
        matches!(
            self,
            InputSource::SomeArms { .. }
                | InputSource::Forward { partly: true, .. }
                | InputSource::List { partly: true, .. }
        )
    }
}

/// What a gate reads: a flag-input of the codec, a one-bit flag of one of its
/// own carriers, or whether a chain of it holds an entry of a kind
/// (docs/adr/0065 §6 R6), `bare` where the kind's identifier is all an entry of
/// it is, so that the codec derives the entry and the value holds its place.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum GateVar {
    Input(String),
    Flag { carrier: String, flag: String },
    Member { chain: String, key: u64, bare: bool },
}

impl fmt::Display for GateVar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GateVar::Input(name) => f.write_str(name),
            GateVar::Flag { carrier, flag } => write!(f, "{carrier}.{flag}"),
            GateVar::Member { chain, key, .. } => write!(f, "{chain}.has(0x{key:X})"),
        }
    }
}

/// The elements a value presents together because the same gates decide them
/// (docs/adr/0065 §6 R4b, R4c): a sum of arms, each the elements present under
/// one assignment of the gates, and possibly no arm at all. A value holds one
/// arm, or none where `absent` says the gates allow that, and the gates are
/// derived from which.
///
/// One flag that gates elements on both of its values makes two arms, one for
/// each value. One that gates elements on one value makes one arm, which the
/// value holds or not. A disjunction makes an arm for each assignment that
/// satisfies it, each holding every element it gates, and no arm under the one
/// that does not. A length stated while its content is absent is in the arm
/// where the content is not. A gate with one element keeps the element as it
/// is; a group has two elements or more, or more than one arm.
///
/// The gates on a chain's entries, and the flags joined with them, make an arm
/// for every assignment of them (R6), each holding the chain refined by the
/// memberships it sets and clears, so a value always holds one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateGroup {
    /// The flags that decide the group, in the order its gate names them.
    pub gates: Vec<GateVar>,
    /// The arms, in the order a type of the group lists them.
    pub arms: Vec<GroupArm>,
    /// The values of the gates while the value holds no arm, when it may hold
    /// none.
    pub absent: Option<Vec<bool>>,
    /// The list always present and the list one gate decides, when they share
    /// one count (docs/adr/0065 §6 R5): the first is in every arm, and an arm
    /// that holds the second holds both as one value of one count.
    pub aligned: Option<(String, String)>,
    /// The values of the gates that select an arm this build leaves out
    /// (docs/adr/0201): the arm whose fields name a build feature, in the
    /// build without it. A type of the group still lists it as a choice the
    /// value may not make, and the decode refuses a frame whose gates hold
    /// these values. Empty in every other build.
    pub unbuilt: Vec<Vec<bool>>,
}

/// One arm of a [`GateGroup`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupArm {
    /// The value of each gate while the value holds the arm, in the order of
    /// [`GateGroup::gates`].
    pub values: Vec<bool>,
    /// The elements present in it, in declaration order.
    pub fields: Vec<String>,
}

impl GateGroup {
    /// Whether the group has more than one arm, so that a value says which.
    /// An arm this build leaves out ([`GateGroup::unbuilt`]) is one: the
    /// group is the same choice in every build, with fewer arms built.
    pub fn is_sum(&self) -> bool {
        self.arms.len() + self.unbuilt.len() > 1
    }

    /// The list `field` shares its count with in `arm`, when `field` is the
    /// first of the two lists of one count and the arm holds the second
    /// (docs/adr/0065 §6 R5).
    pub fn second_of(&self, arm: &GroupArm, field: &str) -> Option<&str> {
        self.aligned
            .as_ref()
            .filter(|(first, second)| first == field && arm.fields.contains(second))
            .map(|(_, second)| second.as_str())
    }

    /// Whether `field` is the second of the two lists of one count in `arm`,
    /// held with the first ([`GateGroup::second_of`]).
    pub fn is_second_in(&self, arm: &GroupArm, field: &str) -> bool {
        self.aligned
            .as_ref()
            .is_some_and(|(_, second)| second == field && arm.fields.iter().any(|f| f == field))
    }

    /// The chain whose memberships are gates of the group, when some are
    /// (docs/adr/0065 §6 R6a, R6b). Such a group holds the chain in each arm,
    /// refined by the memberships the arm sets and clears.
    pub fn chain(&self) -> Option<&str> {
        self.gates.iter().find_map(|gate| match gate {
            GateVar::Member { chain, .. } => Some(chain.as_str()),
            _ => None,
        })
    }

    /// The memberships among the group's gates, each as its place among them
    /// and the kind of entry it asks for, in the order of [`GateGroup::gates`].
    pub fn members(&self) -> impl Iterator<Item = (usize, u64)> + '_ {
        self.gates
            .iter()
            .enumerate()
            .filter_map(|(index, gate)| match gate {
                GateVar::Member { key, .. } => Some((index, *key)),
                _ => None,
            })
    }

    /// The kinds of entry the chain holds an entry of in `arm`, and those it
    /// holds none of, each in the order of [`GateGroup::gates`].
    pub fn kinds_in(&self, arm: &GroupArm) -> (Vec<u64>, Vec<u64>) {
        let (held, not): (Vec<_>, Vec<_>) =
            self.members().partition(|(index, _)| arm.values[*index]);
        (
            held.into_iter().map(|(_, key)| key).collect(),
            not.into_iter().map(|(_, key)| key).collect(),
        )
    }

    /// Whether the group's one gate is a chain's membership of a bare entry
    /// (docs/adr/0065 §6 R6a), whose arm where it holds holds the entry's
    /// place, not the entry. A bare entry among other gates is held where it
    /// stands, as an entry with content is (R6b): one place says where the
    /// first entry of one kind is, and the chain whole says it of every kind.
    pub fn member_is_bare(&self) -> bool {
        matches!(self.gates.as_slice(), [GateVar::Member { bare: true, .. }])
    }

    /// The arms a type of the group may start in, which is what its default
    /// makes; `fields` are the codec's. None where the group may be absent:
    /// it starts as that.
    ///
    /// A chain of the memberships that is always present starts as the entries
    /// of its own default, whose kinds say the arm, among those where every
    /// other gate is clear (docs/adr/0065 §6 R6b), or in the arm that holds the
    /// entry where the one gate asks for a bare one (R6a). Any other group
    /// starts where every gate is clear, or in its first arm where this build
    /// leaves that one out.
    pub fn default_arms(&self, fields: &[CodecField]) -> Vec<&GroupArm> {
        if self.absent.is_some() {
            return Vec::new();
        }
        let chain_is_there = self.chain().is_some_and(|chain| {
            fields
                .iter()
                .any(|f| f.id == chain && f.present_if.is_none())
        });
        if chain_is_there && !self.member_is_bare() {
            return self
                .arms
                .iter()
                .filter(|arm| {
                    self.gates
                        .iter()
                        .zip(&arm.values)
                        .all(|(gate, value)| matches!(gate, GateVar::Member { .. }) || !value)
                })
                .collect();
        }
        let clear = self.arms.iter().find(|arm| arm.values.iter().all(|v| !v));
        clear
            .filter(|_| !chain_is_there)
            .or(self.arms.first())
            .into_iter()
            .collect()
    }

    /// Whether `field` is one of the group's elements.
    pub fn contains(&self, field: &str) -> bool {
        self.arms
            .iter()
            .any(|a| a.fields.iter().any(|f| f == field))
    }

    /// The group's elements, each once, in the order the arms first name them.
    pub fn fields(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        for arm in &self.arms {
            for field in &arm.fields {
                if !out.contains(&field.as_str()) {
                    out.push(field);
                }
            }
        }
        out
    }

    /// The group of one gate made of the elements present while it holds and
    /// those present while it does not.
    fn of_one(gate: GateVar, set: Vec<String>, clear: Vec<String>) -> GateGroup {
        let arm = |value: bool, fields: Vec<String>| GroupArm {
            values: vec![value],
            fields,
        };
        let (arms, absent) = match (set.is_empty(), clear.is_empty()) {
            (false, false) => (vec![arm(true, set), arm(false, clear)], None),
            (false, true) => (vec![arm(true, set)], Some(vec![false])),
            _ => (vec![arm(false, clear)], Some(vec![true])),
        };
        GateGroup {
            gates: vec![gate],
            arms,
            absent,
            aligned: None,
            unbuilt: Vec::new(),
        }
    }
}

/// A flag-input of a held codec that the codec says itself, while the parent
/// hands it a value from elsewhere: a flag bound to every entry of a list, an
/// input the parent is given, an input a chain supplies from the entry before.
/// The encode holds each to the input the codec says (docs/adr/0065 §6 R4a).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputCheck {
    pub binder: Binder,
    pub against: InputValue,
}

/// The value a parent hands a held codec's flag-input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputValue {
    /// A flag of the parent's own carrier, as the value presents it.
    Carrier { carrier: String, flag: String },
    /// The parent's own flag-input.
    Input { name: String },
    /// 1 for an entry whose entry before has the identifier `id`, 0 for every
    /// other entry and the first (`<sce:entry-flag-bind>`).
    PreviousEntry { id: u64 },
}

impl fmt::Display for InputValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            InputValue::Carrier { carrier, flag } => write!(f, "`{carrier}.{flag}`"),
            InputValue::Input { name } => write!(f, "the input `{name}`"),
            InputValue::PreviousEntry { id } => {
                write!(f, "whether the entry before has the identifier 0x{id:X}")
            }
        }
    }
}

/// What the import of a codec declares of the parent's flags, apart from what
/// the codec it names says of itself.
#[derive(Debug, Clone, Default)]
pub struct ImportDeclares {
    /// The flags and inputs it hands the codec (`<sce:flag-bind>`).
    pub flag_binds: Vec<FlagBind>,
    /// The flag of the parent, `carrier.flag`, the arm of the codec's variant
    /// is chosen by and derives (`<sce:variant-dispatch>`).
    pub dispatch: Option<String>,
}

impl ImportDeclares {
    /// What an import element declares: its `<sce:flag-bind>` children and its
    /// `<sce:variant-dispatch>`.
    pub fn of(flag_binds: &[FlagBind], dispatch: Option<&EmbedDispatch>) -> Self {
        Self {
            flag_binds: flag_binds.to_vec(),
            dispatch: dispatch.map(|dispatch| dispatch.flag_source.clone()),
        }
    }
}

/// What the roles of a codec's elements depend on in the codecs it imports:
/// what each import declares, and what the codec it names says.
///
/// Every element an import derives is read through this one trait, by a caller
/// that holds resolved imports ([`Contexts`]) and by one that holds documents
/// alone, so both read the same roles. An import a reader does not know is a
/// line of [`CodecRoles::unresolved`] and no silence.
pub trait InputImports {
    /// What the import `alias` declares, or `None` where the reader knows no
    /// import of that alias.
    fn declared(&mut self, alias: &str) -> Option<ImportDeclares>;
    /// Whether the codec imported as `alias` says its input `input` itself
    /// ([`CodecRoles::inputs`]).
    fn says_input(&mut self, alias: &str, input: &str) -> bool;
    /// Whether it says `input` in some of its values only
    /// ([`InputSource::is_partial`]).
    fn says_input_partly(&mut self, alias: &str, input: &str) -> bool;
    /// What the codec imported as `alias` is made of ([`EntryShape`]), or
    /// `None` when it is no codec this one can read.
    fn entry_shape(&mut self, alias: &str) -> Option<EntryShape>;
}

/// What a codec held as a chain's entry is made of: enough to tell whether the
/// entry a gate on the chain names holds anything but its identifier
/// ([`named_entry_is_bare`], docs/adr/0065 §6 R6).
#[derive(Debug, Clone, Default)]
pub struct EntryShape {
    /// The codec's fields.
    pub fields: Vec<CodecField>,
    /// The codec's variant, when it has one.
    pub variant: Option<CodecVariant>,
    /// The values of the variant's arms whose body codec presents nothing: no
    /// field and no variant of its own.
    pub empty_arm_tags: Vec<u64>,
    /// Each arm of the variant with the document of its body and the inputs
    /// the codec hands it, which a chain that writes the identities it keeps
    /// from fields of their own writes each such body by (docs/adr/0180,
    /// amendment of 2026-12-18).
    pub arms: Vec<crate::forge::generator::ArmDocument>,
}

/// Whether the identifier `id` of a chain's entries can hold the key `key`: a
/// key wider than the flag or field it is read from, or with a bit the
/// identifier leaves out, names no entry, and a gate on it is refused where the
/// import is resolved rather than held as a group (docs/adr/0065 §6 R6).
pub fn named_key_fits(shape: &EntryShape, id: &TlvEntryId, key: u64) -> bool {
    let ones = |width: u32| flag_bits(0, width);
    match &id.carrier {
        Some(carrier) => shape
            .fields
            .iter()
            .find(|f| &f.id == carrier)
            .and_then(|f| f.flags.iter().find(|d| d.name == id.name))
            .is_some_and(|flag| key & !ones(flag.width) == 0),
        None => {
            let Some(field) = shape.fields.iter().find(|f| f.id == id.name) else {
                return false;
            };
            let BitSize::Fixed { bits } = field.bit_size else {
                return false;
            };
            let left_out = field
                .flags
                .iter()
                .filter(|f| id.except.contains(&f.name))
                .fold(0u64, |mask, f| {
                    mask | ones(f.width).checked_shl(f.bit).unwrap_or(0)
                });
            key & !ones(bits) == 0 && key & left_out == 0
        }
    }
}

/// Whether the entry of the kind `key`, told apart by the identifier `id` of a
/// chain that ends on the flag `chain_flag`, holds nothing but its identifier,
/// so that the identifier is all its value is (docs/adr/0065 §6 R6, R6a).
///
/// That is so when the identifier is a whole flags carrier, the flags it leaves
/// out are the one the chain writes by an entry's place, the carrier is the
/// entry's one field, and the entry has no variant or one whose tag is a flag
/// the identifier holds and whose arm for the key's tag presents nothing. An
/// identifier that is one flag of the carrier, or a field beside others, leaves
/// the rest of the entry to its content.
pub fn named_entry_is_bare(
    shape: &EntryShape,
    id: &TlvEntryId,
    chain_flag: Option<&str>,
    key: u64,
) -> bool {
    if id.carrier.is_some() || shape.fields.len() != 1 {
        return false;
    }
    let carrier = &shape.fields[0];
    if carrier.id != id.name || carrier.flags.is_empty() {
        return false;
    }
    if !id.except.iter().all(|e| Some(e.as_str()) == chain_flag) {
        return false;
    }
    if !named_key_fits(shape, id, key) {
        return false;
    }
    let Some(variant) = &shape.variant else {
        return true;
    };
    let Some(tag_flag) = variant
        .tag_flag
        .as_deref()
        .filter(|_| variant.tag_field.as_deref() == Some(carrier.id.as_str()))
        .filter(|t| !id.except.iter().any(|e| e == t))
        .and_then(|t| carrier.flags.iter().find(|f| f.name == t))
    else {
        return false;
    };
    let width = tag_flag.width;
    let mask = flag_bits(0, width);
    let tag = key.checked_shr(tag_flag.bit).unwrap_or(0) & mask;
    variant
        .arms
        .iter()
        .any(|arm| arm.value == tag && shape.empty_arm_tags.contains(&arm.value))
}

/// The memberships of `model`'s chains a clause of a gate asks for, each chain
/// and key whose identifier holds the key (`named_key_fits`), with whether the
/// named entry holds nothing but its identifier ([`named_entry_is_bare`]). Each
/// is an atom of the groups of its chain ([`membership_groups`], docs/adr/0065
/// §6 R6a, R6b).
fn memberships(model: &CodecModel, inputs: &mut dyn InputImports) -> BTreeMap<(String, u64), bool> {
    let mut held = BTreeMap::new();
    let clauses = model
        .fields
        .iter()
        .flat_map(|field| field.present_if.iter().flat_map(PresentIfPredicate::atoms));
    for gate in clauses {
        let (PresentIfScope::Chain, Some(key)) = (gate.scope, gate.entry_id) else {
            continue;
        };
        let Some(chain) = model.fields.iter().find(|c| c.id == gate.field_id) else {
            continue;
        };
        let BitSize::TlvChain {
            entry_id: Some(id),
            terminate_on,
            ..
        } = &chain.bit_size
        else {
            continue;
        };
        let Some(alias) = chain.tlv_chain_body_alias.as_deref() else {
            continue;
        };
        let chain_flag = match terminate_on {
            TlvTerminateStrategy::EntryFlag { flag_name } => Some(flag_name.as_str()),
            TlvTerminateStrategy::ExhaustOrDepth => None,
        };
        let Some(shape) = inputs.entry_shape(alias) else {
            continue;
        };
        if !named_key_fits(&shape, id, key) {
            continue;
        }
        let bare = named_entry_is_bare(&shape, id, chain_flag, key);
        held.insert((chain.id.clone(), key), bare);
    }
    held
}

/// The imports a codec's generation resolved, each with the inputs it says
/// ([`ImportContext::codec_says_inputs`]).
pub struct Contexts<'a>(pub &'a [ImportContext]);

impl InputImports for Contexts<'_> {
    fn declared(&mut self, alias: &str) -> Option<ImportDeclares> {
        self.0
            .iter()
            .find(|i| i.alias == alias)
            .map(|i| ImportDeclares::of(&i.flag_binds, i.embed_dispatch.as_ref()))
    }

    fn says_input(&mut self, alias: &str, input: &str) -> bool {
        self.0
            .iter()
            .any(|i| i.alias == alias && i.codec_says_inputs.iter().any(|s| s == input))
    }

    fn says_input_partly(&mut self, alias: &str, input: &str) -> bool {
        self.0
            .iter()
            .any(|i| i.alias == alias && i.codec_partly_says_inputs.iter().any(|s| s == input))
    }

    fn entry_shape(&mut self, alias: &str) -> Option<EntryShape> {
        self.0
            .iter()
            .find(|i| i.alias == alias && i.kind == "codec")
            .map(|i| EntryShape {
                fields: i.codec_fields.clone(),
                variant: i.codec_variant.clone(),
                empty_arm_tags: i.codec_empty_arms.iter().map(|arm| arm.value).collect(),
                arms: i.codec_arm_documents.clone(),
            })
    }
}

/// A field a flag gates, and whether the gate is `!flag`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gated {
    pub field: String,
    /// The field is present when the flag is clear.
    pub when_clear: bool,
}

/// A relation between presented elements that the encoder's measure holds a
/// source to, because the codec cannot derive one side of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    /// The gated field.
    pub field: String,
    /// The gate as the codec states it (`a.X || b.Y`, `ext.has(0x1)`, a bare
    /// flag-input name): the field is present exactly when it holds.
    pub gate: String,
    /// The flag-input the gate is, when it is one input alone (`I` or `!I`).
    pub input: Option<String>,
}

/// A part of a codec's value that says a derived element while the value holds
/// it, and that a value may leave out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sayer {
    /// The field of this id, which a gate leaves out of some values.
    Field(String),
    /// The arm of the codec's variant whose body is read by this alias.
    Arm(String),
    /// The default arm of the codec's variant.
    DefaultArm,
}

/// The values of a codec in which the encoding determines a derived element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Determined {
    /// Every value.
    Always,
    /// The values that hold one of these. In any other the frame still carries
    /// the element while nothing in the value says it, and the encode writes the
    /// bits the value presents (docs/adr/0058 §1, docs/adr/0065 §6 R4a): there
    /// the element is the value's to say.
    WhileHeld(Vec<Sayer>),
}

impl Derivation {
    /// The parts of a value of `model` this derivation reads, where a value may
    /// hold none of them; `None` where every value holds one.
    fn sayers(&self, model: &CodecModel) -> Option<Vec<Sayer>> {
        // The fields a value may leave out, unless one of them is always there.
        // A field absent only where the value would hold an arm the build leaves
        // out (docs/adr/0201) is in every value the build holds.
        let fields = |ids: Vec<&str>| -> Option<Vec<Sayer>> {
            model
                .fields
                .iter()
                .filter(|field| ids.contains(&field.id.as_str()))
                .map(|field| {
                    field
                        .present_if
                        .as_ref()
                        .filter(|gate| !model.absent_only_unbuilt(gate))
                        .map(|_| Sayer::Field(field.id.clone()))
                })
                .collect()
        };
        // The arms `says` picks, unless every arm of the variant is one: a value
        // holds one arm.
        let arms = |says: &dyn Fn(&UseSite, &str) -> bool| -> Option<Vec<Sayer>> {
            let mut said = Vec::new();
            let mut every = model.variant.is_some();
            for (site, alias, sayer) in model.variant.iter().flat_map(|variant| {
                variant
                    .arms
                    .iter()
                    .map(|arm| {
                        (
                            UseSite::Arm { tag: arm.value },
                            &arm.body_alias,
                            Sayer::Arm(arm.body_alias.clone()),
                        )
                    })
                    .chain(
                        variant
                            .default_arm
                            .iter()
                            .map(|arm| (UseSite::Default, &arm.body_alias, Sayer::DefaultArm)),
                    )
            }) {
                if says(&site, alias.as_str()) {
                    said.push(sayer);
                } else {
                    every = false;
                }
            }
            (!every).then_some(said)
        };
        match self {
            Derivation::LengthOf { contents } => {
                fields(contents.iter().map(|c| c.field.as_str()).collect())
            }
            Derivation::CountOf { lists } => fields(lists.iter().map(String::as_str).collect()),
            Derivation::EncodedLengthOf { bodies } => {
                fields(bodies.iter().map(String::as_str).collect())
            }
            // A value holds one arm, and its tag is the arm's.
            Derivation::VariantTag { .. } => None,
            Derivation::ParentTag { embeds } => {
                let mut said = fields(embeds.iter().map(String::as_str).collect())?;
                said.extend(arms(&|site, _| embeds.contains(&site.label()))?);
                Some(said)
            }
            // The chain writes it on each entry it holds.
            Derivation::ChainContinuation { .. } => None,
            // A gated field that is absent says the flag as one that is there does.
            Derivation::PresenceOf { .. } => None,
            Derivation::BoundInput { binders } => {
                let mut said = fields(
                    binders
                        .iter()
                        .filter_map(|binder| match &binder.site {
                            BindSite::Embed { field } | BindSite::List { field } => {
                                Some(field.as_str())
                            }
                            BindSite::Arm => None,
                        })
                        .collect(),
                )?;
                said.extend(arms(&|_, alias| {
                    binders
                        .iter()
                        .any(|binder| binder.site == BindSite::Arm && binder.alias == alias)
                })?);
                Some(said)
            }
            // The arm of the group the value holds, the absent one among them.
            Derivation::ArmOf { .. } => None,
            Derivation::Fixed { .. } => None,
        }
    }

    /// How many fields this element is derived from. More than one is a
    /// derivation the sources must agree on.
    pub fn sources(&self) -> usize {
        match self {
            Derivation::LengthOf { contents } => contents.len(),
            Derivation::CountOf { lists } => lists.len(),
            Derivation::EncodedLengthOf { bodies } => bodies.len(),
            Derivation::ParentTag { embeds } => embeds.len(),
            Derivation::ChainContinuation { chains } => chains.len(),
            Derivation::PresenceOf { gated } => gated.len(),
            Derivation::VariantTag { .. } | Derivation::ArmOf { .. } => 1,
            // The declaration is the source: no field of the value is.
            Derivation::Fixed { .. } => 0,
            // The arms of one variant are one source: one of them is there.
            Derivation::BoundInput { binders } => {
                let embeds = binders
                    .iter()
                    .filter(|b| !matches!(b.site, BindSite::Arm))
                    .count();
                embeds + usize::from(binders.iter().any(|b| matches!(b.site, BindSite::Arm)))
            }
        }
    }

    /// The declaration that derives the element, as a refusal names it beside
    /// another that states the element too
    /// (`codec/constraint-on-derived-element`): what it derives the element
    /// from, and the attribute or element that says so.
    pub fn declared_by(&self) -> String {
        fn quoted<'a>(names: impl Iterator<Item = &'a str>) -> String {
            names
                .map(|name| format!("'{name}'"))
                .collect::<Vec<_>>()
                .join(", ")
        }
        match self {
            Derivation::LengthOf { contents } => format!(
                "the length of {} (sce:length-field)",
                quoted(contents.iter().map(|c| c.field.as_str()))
            ),
            Derivation::CountOf { lists } => format!(
                "the count of {} (count=)",
                quoted(lists.iter().map(String::as_str))
            ),
            Derivation::EncodedLengthOf { bodies } => format!(
                "the encoded length of {} (sce:length-from)",
                quoted(bodies.iter().map(String::as_str))
            ),
            Derivation::VariantTag { .. } => "the tag of the codec's variant".to_string(),
            Derivation::ParentTag { embeds } => format!(
                "the dispatch of {} (<sce:variant-dispatch>)",
                quoted(embeds.iter().map(String::as_str))
            ),
            Derivation::ChainContinuation { chains } => format!(
                "the end of the chain {} (entry-flag-name)",
                quoted(chains.iter().map(String::as_str))
            ),
            Derivation::PresenceOf { gated } => format!(
                "the presence of {} (sce:present-if)",
                quoted(gated.iter().map(|g| g.field.as_str()))
            ),
            Derivation::BoundInput { binders } => format!(
                "the input {} says (<sce:flag-bind>)",
                quoted(binders.iter().map(|b| b.site.element(&b.alias)))
            ),
            Derivation::ArmOf { gates } => {
                format!("the gate {} (sce:present-if)", spell_gates(gates))
            }
            Derivation::Fixed { value } => format!("the fixed value {value:#x}"),
        }
    }

    /// Whether two derivations are of one kind (and so one derivation).
    fn same_kind(&self, other: &Derivation) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }

    /// Fold `other`, of the same kind, into this.
    fn absorb(&mut self, other: Derivation) {
        match (self, other) {
            (Derivation::LengthOf { contents }, Derivation::LengthOf { contents: more }) => {
                contents.extend(more)
            }
            (Derivation::CountOf { lists }, Derivation::CountOf { lists: more }) => {
                lists.extend(more)
            }
            (
                Derivation::EncodedLengthOf { bodies },
                Derivation::EncodedLengthOf { bodies: more },
            ) => bodies.extend(more),
            (Derivation::ParentTag { embeds }, Derivation::ParentTag { embeds: more }) => {
                embeds.extend(more)
            }
            (
                Derivation::ChainContinuation { chains },
                Derivation::ChainContinuation { chains: more },
            ) => chains.extend(more),
            (Derivation::PresenceOf { gated }, Derivation::PresenceOf { gated: more }) => {
                gated.extend(more)
            }
            (Derivation::BoundInput { binders }, Derivation::BoundInput { binders: more }) => {
                binders.extend(more)
            }
            // One tag per codec: a second is the same declaration read twice.
            (Derivation::VariantTag { .. }, Derivation::VariantTag { .. }) => {}
            // A flag is read by one disjunction.
            (Derivation::ArmOf { .. }, Derivation::ArmOf { .. }) => {}
            // One attribute fixes an element: a second is the same one read
            // twice.
            (Derivation::Fixed { .. }, Derivation::Fixed { .. }) => {}
            _ => unreachable!("absorb is called for derivations of one kind"),
        }
    }
}

impl fmt::Display for Derivation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names = |names: &[String]| names.join(", ");
        match self {
            Derivation::LengthOf { contents } => {
                let each: Vec<String> = contents
                    .iter()
                    .map(|m| match m.arith {
                        0 => m.field.clone(),
                        arith => format!("{} {arith:+}", m.field),
                    })
                    .collect();
                write!(f, "length-of({})", each.join(", "))
            }
            Derivation::CountOf { lists } => write!(f, "count-of({})", names(lists)),
            Derivation::EncodedLengthOf { bodies } => {
                write!(f, "encoded-length-of({})", names(bodies))
            }
            Derivation::VariantTag {
                default_arm_presents: true,
            } => f.write_str("variant-tag (the default arm presents its own)"),
            Derivation::VariantTag { .. } => f.write_str("variant-tag"),
            Derivation::ParentTag { embeds } => write!(f, "parent-tag({})", names(embeds)),
            Derivation::ChainContinuation { chains } => {
                write!(f, "chain-continuation({})", names(chains))
            }
            Derivation::PresenceOf { gated } => {
                let each: Vec<String> = gated
                    .iter()
                    .map(|g| match g.when_clear {
                        false => format!("presence-of({})", g.field),
                        true => format!("absence-of({})", g.field),
                    })
                    .collect();
                f.write_str(&each.join(", "))
            }
            Derivation::BoundInput { binders } => {
                let each: Vec<String> = binders
                    .iter()
                    .map(|b| format!("{}.{}", b.site.element(&b.alias), b.input))
                    .collect();
                write!(f, "input-of({})", each.join(", "))
            }
            Derivation::ArmOf { gates } => write!(f, "arm-of({})", spell_gates(gates)),
            Derivation::Fixed { value } => write!(f, "fixed({value:#x})"),
        }?;
        if self.sources() > 1 {
            f.write_str(" [the sources agree in size]")?;
        }
        Ok(())
    }
}

/// What an element is to a source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Role {
    /// The value says it.
    Presented,
    /// The encoding determines it. More than one derivation is an element
    /// declarations of different kinds claim, which no encoder can serve:
    /// [`CodecRoles::ambiguous`].
    Derived(Vec<Derivation>),
}

/// One row of the table: an element and its role.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub id: ElementId,
    pub role: Role,
}

/// A codec's elements, each with its role.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecRoles {
    pub codec: String,
    /// How the codec lays its fields on the wire: only a positional codec has
    /// anything to derive.
    pub encoding: CodecEncoding,
    pub rows: Vec<Row>,
    /// The gates the codec cannot derive a flag from (a disjunction, a
    /// flag-input, a chain's membership): the measure holds a source to them.
    /// A gate a said input or a disjunction's group decides stays here for an
    /// encode that holds neither; `source_checks` leaves it out.
    pub checks: Vec<Check>,
    /// The flag-inputs the value says, by name, and what says each
    /// (docs/adr/0065 §6 R4a). The encode of a source takes the others.
    pub inputs: BTreeMap<String, InputSource>,
    /// The inputs of held codecs that a codec says while the parent hands it a
    /// value from elsewhere: each a relation the encode holds a source to.
    pub input_checks: Vec<InputCheck>,
    /// The inputs the entries of a list say while the parent hands every entry
    /// one value, which the list holds as its law (docs/adr/0065 §6 R8): the
    /// value is the list's start, and nothing is left for the encode to hold.
    /// Each names the list by its site.
    pub list_laws: Vec<InputCheck>,
    /// The elements one gate decides, which a value presents together
    /// (docs/adr/0065 §6 R4b).
    pub groups: Vec<GateGroup>,
    /// Each body whose arm fills a flag of this codec and whose
    /// `<sce:default>` arm may hold a tag past the flag's bits, which the
    /// encode refuses at the flag (docs/adr/0100 §1.2).
    pub tags_past_flag: Vec<TagPastFlag>,
    /// What the classification could not place: a derivation that names an
    /// element the codec does not have, and an import the codec holds a body or
    /// entries by that the reader does not know, or whose document it could not
    /// read, so that what it derives is missing here. A codec the parser
    /// accepted, read with its imports, has none.
    pub unresolved: Vec<String>,
}

impl CodecRoles {
    /// The gates a source is held to: the checks, less those on an input the
    /// value says, which the encode derives instead, and those of a field no
    /// value presents: a length or a count is there exactly where what it
    /// measures is, which its gate, one of the same meaning, is held to. Every
    /// check holds for an encode that is handed its inputs, as another
    /// backend's is.
    pub fn source_checks(&self) -> impl Iterator<Item = &Check> {
        self.checks.iter().filter(|check| {
            let field = ElementId::Field(check.field.clone());
            if matches!(self.role_of(&field), Some(Role::Derived(_))) {
                return false;
            }
            check
                .input
                .as_ref()
                .is_none_or(|input| !self.inputs.contains_key(input))
                // A field of a disjunction's group is held with the arm that
                // says its flags (docs/adr/0065 §6 R4c), and one of a chain's
                // memberships with the arm that says the chain (R6a, R6b).
                && !self
                    .group_of(&check.field)
                    .is_some_and(|group| group.gates.len() > 1 || group.chain().is_some())
        })
    }

    /// Whether the value says the flag-input `name`.
    pub fn says_input(&self, name: &str) -> bool {
        self.inputs.contains_key(name)
    }

    /// Whether the value says the flag-input `name` in some of its values only.
    pub fn says_input_partly(&self, name: &str) -> bool {
        self.inputs.get(name).is_some_and(InputSource::is_partial)
    }

    /// The group `field` is an element of.
    pub fn group_of(&self, field: &str) -> Option<&GateGroup> {
        self.groups.iter().find(|g| g.contains(field))
    }

    /// Whether `list` says the count it shares through the list a group holds
    /// it with, so that it is no second source of the number (docs/adr/0065 §6
    /// R5).
    pub fn counted_with_another(&self, list: &str) -> bool {
        self.groups
            .iter()
            .filter_map(|g| g.aligned.as_ref())
            .any(|(_, second)| second == list)
    }

    /// The group the gate `gate` decides.
    pub fn group_of_gate(&self, gate: &GateVar) -> Option<&GateGroup> {
        self.groups
            .iter()
            .find(|g| g.gates.len() == 1 && &g.gates[0] == gate)
    }

    /// The role of an element, `None` when the codec has no such element.
    pub fn role_of(&self, id: &ElementId) -> Option<&Role> {
        self.rows.iter().find(|r| &r.id == id).map(|r| &r.role)
    }

    /// The values of `model`, the codec these roles are of, in which the
    /// encoding determines the element `id`; `None` for one the value presents.
    pub fn determined(&self, model: &CodecModel, id: &ElementId) -> Option<Determined> {
        let Some(Role::Derived(by)) = self.role_of(id) else {
            return None;
        };
        let mut held = Vec::new();
        for derivation in by {
            match derivation.sayers(model) {
                None => return Some(Determined::Always),
                Some(sayers) => held.extend(sayers),
            }
        }
        if held.is_empty() {
            return Some(Determined::Always);
        }
        Some(Determined::WhileHeld(held))
    }

    /// The derived elements, in table order.
    pub fn derived(&self) -> impl Iterator<Item = (&ElementId, &[Derivation])> {
        self.rows.iter().filter_map(|row| match &row.role {
            Role::Derived(by) => Some((&row.id, by.as_slice())),
            Role::Presented => None,
        })
    }

    /// What derives the carrier of the flag `id` whole, a length or a count
    /// the carrier is or the tag of the variant: the encode writes every bit of
    /// the carrier from it, the flag's among them. Nothing for a flag of a
    /// carrier the value or its flags one by one say, and for an element that
    /// is no flag.
    fn carrier_by(&self, id: &ElementId) -> &[Derivation] {
        match id {
            ElementId::Flag { field, .. } => match self.role_of(&ElementId::Field(field.clone())) {
                Some(Role::Derived(by)) => by,
                Some(Role::Presented) | None => &[],
            },
            ElementId::Field(_) | ElementId::Variant => &[],
        }
    }

    /// The elements that declarations of different kinds derive, each with the
    /// first two of them: one no encoder can serve, since it cannot take its
    /// value from both. A flag derived by itself in a carrier another
    /// declaration derives whole is one, the carrier's named first. A codec
    /// that has one is refused for every language, in one place
    /// (`generator::validate_codec_elements_derived_once`), so no plan is made
    /// of it.
    pub fn ambiguous(&self) -> Vec<(&ElementId, [&Derivation; 2])> {
        self.derived()
            .filter_map(|(id, by)| match by {
                [first, second, ..] => Some((id, [first, second])),
                // Each flag of a tag that is its field whole has the tag itself.
                [own] => self
                    .carrier_by(id)
                    .iter()
                    .find(|whole| {
                        !matches!(
                            (whole, own),
                            (Derivation::VariantTag { .. }, Derivation::VariantTag { .. })
                        )
                    })
                    .map(|whole| (id, [whole, own])),
                [] => None,
            })
            .collect()
    }

    /// The flags of `model` whose bits no value presents, each with its carrier
    /// and what states them: a declaration that derives the carrier whole, a
    /// length, a count or the variant's tag, or a tag that leaves flags out and
    /// covers this one (docs/adr/0100 §1.1). A flag that is the tag itself, or a
    /// length itself, is not one: the value presents the carrier, and with it
    /// the bits the encode writes over.
    pub fn covered_flags<'m>(
        &self,
        model: &'m CodecModel,
    ) -> Vec<(&'m CodecField, &'m FlagDef, &Derivation)> {
        let tag = TagPartition::of(model);
        let flags = model
            .fields
            .iter()
            .flat_map(|carrier| carrier.flags.iter().map(move |flag| (carrier, flag)));
        flags
            .filter_map(|(carrier, flag)| {
                let id = ElementId::Flag {
                    field: carrier.id.clone(),
                    flag: flag.name.clone(),
                };
                let of_the_tag = tag
                    .as_ref()
                    .is_some_and(|tag| tag.field == carrier.id && tag.covers(flag));
                let own = match self.role_of(&id) {
                    Some(Role::Derived(by)) if of_the_tag => by
                        .iter()
                        .find(|by| matches!(by, Derivation::VariantTag { .. })),
                    Some(Role::Derived(_) | Role::Presented) | None => None,
                };
                let by = self.carrier_by(&id).first().or(own)?;
                Some((carrier, flag, by))
            })
            .collect()
    }

    /// The elements the document fixes that a declaration of another kind
    /// derives too (docs/adr/0100 §3), each with that other derivation: a
    /// length or count field, a variant's tag or a flag it covers, a
    /// dispatched flag. An element one declaration derives is stated by no
    /// other, so a codec that holds one is refused
    /// (`codec/constraint-on-derived-element`).
    pub fn fixed_and_derived(&self) -> Vec<(&ElementId, &Derivation)> {
        fn other(by: &[Derivation]) -> Option<&Derivation> {
            by.iter().find(|d| !matches!(d, Derivation::Fixed { .. }))
        }
        self.derived()
            .filter(|(_, by)| by.iter().any(|d| matches!(d, Derivation::Fixed { .. })))
            .filter_map(|(id, by)| {
                // What derives the element itself, or, of a flag, the carrier
                // it is a flag of whole. Each flag of a tag has the tag itself.
                other(by)
                    .or_else(|| other(self.carrier_by(id)))
                    .map(|second| (id, second))
            })
            .collect()
    }

    /// The elements derived from more than one field, each of which the
    /// encoder's measure holds to one size (a count shared by two lists).
    pub fn shared(&self) -> Vec<&ElementId> {
        self.derived()
            .filter(|(_, by)| by.iter().any(|d| d.sources() > 1))
            .map(|(id, _)| id)
            .collect()
    }

    /// The table a consumer reads: one line per element, presented or derived,
    /// in declaration order.
    pub fn table(&self) -> String {
        let width = self
            .rows
            .iter()
            .map(|r| r.id.to_string().len())
            .max()
            .unwrap_or(0);
        let mut out = format!("codec {}\n", self.codec);
        if self.rows.is_empty() {
            out.push_str("  (no elements)\n");
        }
        for row in &self.rows {
            let id = row.id.to_string();
            match &row.role {
                Role::Presented => out.push_str(&format!("  {id:<width$}  presented\n")),
                Role::Derived(by) => {
                    let by: Vec<String> = by.iter().map(Derivation::to_string).collect();
                    out.push_str(&format!("  {id:<width$}  derived  {}\n", by.join(" AND ")));
                }
            }
        }
        for check in self.source_checks() {
            out.push_str(&format!(
                "  check  `{}` is present exactly when {}\n",
                check.field, check.gate
            ));
        }
        for (name, source) in &self.inputs {
            let by = match source {
                InputSource::Gate {
                    field,
                    when_clear: false,
                } => format!("presence-of({field})"),
                InputSource::Gate {
                    field,
                    when_clear: true,
                } => format!("absence-of({field})"),
                InputSource::Forward { embed, input, .. } => format!("input-of({embed}.{input})"),
                InputSource::Group => format!("side-of(group {name})"),
                InputSource::EveryArm { .. } => "input-of(every arm)".to_string(),
                InputSource::SomeArms { .. } => "input-of(the arms that read it)".to_string(),
                InputSource::List { list, input, .. } => format!("start-of({list}.{input})"),
            };
            out.push_str(&format!("  input  {name}  said by the value  {by}\n"));
        }
        for group in &self.groups {
            let value = |values: &[bool]| {
                values
                    .iter()
                    .map(|v| if *v { "1" } else { "0" })
                    .collect::<String>()
            };
            let mut arms: Vec<String> = group
                .arms
                .iter()
                .map(|arm| format!("{} ({})", value(&arm.values), arm.fields.join(", ")))
                .collect();
            if let Some(absent) = &group.absent {
                arms.push(format!("{} (none)", value(absent)));
            }
            for unbuilt in &group.unbuilt {
                arms.push(format!("{} (not built)", value(unbuilt)));
            }
            if let Some((first, second)) = &group.aligned {
                arms.push(format!("one count ({first}, {second})"));
            }
            out.push_str(&format!(
                "  group  {}  {}\n",
                spell_gates(&group.gates),
                arms.join("  ")
            ));
        }
        for check in &self.input_checks {
            out.push_str(&format!(
                "  check  `{}` says its input `{}` as {} does\n",
                check.binder.site.element(&check.binder.alias),
                check.binder.input,
                check.against
            ));
        }
        for reference in &self.unresolved {
            out.push_str(&format!("  UNRESOLVED  {reference}\n"));
        }
        out
    }
}

/// The gates of a group as the table spells them: a disjunction's joined by
/// `||` (docs/adr/0065 §6 R4c), the atoms of a chain's memberships, decided
/// together and joined by no operator, listed (R6b).
fn spell_gates(gates: &[GateVar]) -> String {
    let each: Vec<String> = gates.iter().map(GateVar::to_string).collect();
    if gates.iter().any(|g| matches!(g, GateVar::Member { .. })) {
        each.join(", ")
    } else {
        each.join(" || ")
    }
}

/// The gate `predicate` states, as the codec spells it.
fn describe_gate(predicate: &PresentIfPredicate) -> String {
    predicate.to_string()
}

/// Classify the elements of `model`. `imports` is the codec's resolved import
/// list ([`ImportContext`]), which the parent-tag carriers and the inputs of
/// held codecs are read from; a codec that imports nothing takes `&[]`, and
/// one that holds a codec the list does not name says so
/// ([`CodecRoles::unresolved`]).
pub fn classify(model: &CodecModel, imports: &[ImportContext]) -> CodecRoles {
    classify_with(model, &mut Contexts(imports))
}

/// [`classify`], with everything the codec's imports declare and the codecs
/// they name say read from `inputs`: a reader that has no resolved imports
/// reads them from the documents, and both read the same roles.
pub fn classify_with(model: &CodecModel, inputs: &mut dyn InputImports) -> CodecRoles {
    let mut unresolved: Vec<String> = Vec::new();
    let mut rows: Vec<Row> = Vec::new();
    let mut checks: Vec<Check> = Vec::new();
    let mut derivations: BTreeMap<ElementId, Vec<Derivation>> = BTreeMap::new();
    // Declarations of one kind that name one element are one derivation with
    // several sources; those of different kinds stay apart, and the codec is
    // refused for them ([`CodecRoles::ambiguous`]).
    let mut derive = |id: ElementId, by: Derivation| {
        let all = derivations.entry(id).or_default();
        match all.iter_mut().find(|known| known.same_kind(&by)) {
            Some(known) => known.absorb(by),
            None => all.push(by),
        }
    };

    match model.encoding {
        CodecEncoding::Positional => {}
        // The heads, keys, folding and escapes of these encodings are computed by
        // the encoding rules and appear in no value: every entry is presented.
        CodecEncoding::Cbor => {
            return flat(model, model.cbor_entries.iter().map(|e| e.id.as_str()));
        }
        CodecEncoding::ContentLine => {
            let entries = model.content_line.iter().flat_map(|c| c.entries.iter());
            return flat(model, entries.map(|e| e.id.as_str()));
        }
        // A text a grammar reads has no field of its own: its value is the
        // record of its type (docs/adr/0163, D3), which no row of a frame holds.
        CodecEncoding::Grammar => return flat(model, std::iter::empty()),
    }

    // The tag of a variant read off a whole field, whose flags it covers are the
    // arm's: each of them, or those it does not leave out (`tag-except`,
    // docs/adr/0100 §1.1).
    let field_tag = TagPartition::of(model);

    for field in &model.fields {
        rows.push(Row {
            id: ElementId::Field(field.id.clone()),
            role: Role::Presented,
        });
        for flag in &field.flags {
            rows.push(Row {
                id: ElementId::Flag {
                    field: field.id.clone(),
                    flag: flag.name.clone(),
                },
                role: Role::Presented,
            });
        }
        // A field gated on one flag of a carrier of this codec is present
        // exactly when the flag is set: the flag is the presence announced.
        // Any other gate (a disjunction, a flag-input the caller supplies, a
        // chain's membership) names no one flag this codec could set, so it is
        // a relation the measure checks. So is a gate on a flag wider than one
        // bit: presence says whether it is zero, not which value it holds.
        if let Some(gate) = &field.present_if {
            // The one-flag form `c.f` or `!c.f` (docs/adr/0100 §1.3); any
            // other formula is a check, or an arm of a group (R4c) below.
            let literal = gate.as_literal();
            let derived = literal.filter(|test| {
                let gated_flag = model
                    .fields
                    .iter()
                    .find(|c| c.id == test.field_id)
                    .and_then(|c| c.flags.iter().find(|d| d.name == test.flag_name));
                let one_bit = gated_flag.is_none_or(|d| d.width == 1);
                // A flag inside a tag read off its field is the arm's
                // (docs/adr/0100 §1.1): a gate on it is a check of the gate
                // against the tag, not a second derivation of the flag.
                let in_tag = field_tag.as_ref().is_some_and(|tag| {
                    tag.field == test.field_id && gated_flag.is_some_and(|d| tag.covers(d))
                });
                test.scope == PresentIfScope::Local && one_bit && !in_tag
            });
            if let Some(test) = derived {
                derive(
                    ElementId::Flag {
                        field: test.field_id.clone(),
                        flag: test.flag_name.clone(),
                    },
                    Derivation::PresenceOf {
                        gated: vec![Gated {
                            field: field.id.clone(),
                            when_clear: test.negate,
                        }],
                    },
                );
            } else {
                checks.push(Check {
                    field: field.id.clone(),
                    gate: describe_gate(gate),
                    input: literal
                        .filter(|test| test.scope == PresentIfScope::Input)
                        .map(|test| test.flag_name.clone()),
                });
            }
        }
        match &field.bit_size {
            BitSize::LengthRef { length_field } => {
                derive(
                    ElementId::of_reference(length_field),
                    Derivation::LengthOf {
                        contents: vec![Measured {
                            field: field.id.clone(),
                            arith: field.length_arith.unwrap_or(0),
                        }],
                    },
                );
            }
            BitSize::Repeat {
                count_ref: CountRef::LengthField(count),
            } => derive(
                ElementId::of_reference(count),
                Derivation::CountOf {
                    lists: vec![field.id.clone()],
                },
            ),
            BitSize::Embed => {
                if let Some(length) = &field.embed_length_from {
                    derive(
                        ElementId::of_reference(length),
                        Derivation::EncodedLengthOf {
                            bodies: vec![field.id.clone()],
                        },
                    );
                }
            }
            BitSize::TlvChain {
                terminate_on: TlvTerminateStrategy::EntryFlag { flag_name },
                ..
            } => {
                // The flag is the entry codec's, set by the chain: it is an
                // element of this codec only as the chain's.
                let id = ElementId::Flag {
                    field: field.id.clone(),
                    flag: flag_name.clone(),
                };
                rows.push(Row {
                    id: id.clone(),
                    role: Role::Presented,
                });
                derive(
                    id,
                    Derivation::ChainContinuation {
                        chains: vec![field.id.clone()],
                    },
                );
            }
            _ => {}
        }
    }

    if let Some(variant) = &model.variant {
        rows.push(Row {
            id: ElementId::Variant,
            role: Role::Presented,
        });
        // A peek-byte variant has no tag of its own: the byte stays on the cursor
        // for the arm's body to read as its own header. A caller-tag variant has
        // none either; the caller supplies it.
        // A tag that leaves flags out is not the whole field: the field is
        // presented, the flags the tag covers are derived below and the ones it
        // leaves out keep their roles (docs/adr/0100 §1.1).
        let leaves_flags_out = field_tag.as_ref().is_some_and(TagPartition::is_masked);
        if variant.peek_byte.is_none() && !leaves_flags_out {
            if let Some(tag) = &variant.tag_field {
                let id = match &variant.tag_flag {
                    Some(flag) => ElementId::Flag {
                        field: tag.clone(),
                        flag: flag.clone(),
                    },
                    None => ElementId::Field(tag.clone()),
                };
                derive(
                    id,
                    Derivation::VariantTag {
                        default_arm_presents: variant.default_arm.is_some(),
                    },
                );
            }
        }
        // A tag read off its field derives the flags it covers from the arm,
        // each as the tag; the flags it leaves out keep their roles
        // (docs/adr/0100 §1.1).
        if let Some(tag) = &field_tag {
            let carrier = model.fields.iter().find(|f| f.id == tag.field);
            for flag in carrier.map(|c| tag.covered(c)).unwrap_or_default() {
                derive(
                    ElementId::Flag {
                        field: tag.field.clone(),
                        flag: flag.name.clone(),
                    },
                    Derivation::VariantTag {
                        default_arm_presents: variant.default_arm.is_some(),
                    },
                );
            }
        }
    }

    // An element the document fixes is derived from its declaration alone
    // (docs/adr/0100 §3), the one reading of which is `fixed_values`. A
    // declaration of another kind that derives it too leaves it ambiguous,
    // which the validators refuse before any encode is planned
    // ([`CodecRoles::fixed_and_derived`]).
    for fixed in fixed_values(model) {
        derive(fixed.element(), Derivation::Fixed { value: fixed.value });
    }

    let mut tags_past_flag: Vec<TagPastFlag> = Vec::new();
    for parent in parent_tags(model, inputs, &mut unresolved) {
        let flag = ElementId::Flag {
            field: parent.carrier,
            flag: parent.flag.name,
        };
        if parent.past_flag {
            tags_past_flag.push(TagPastFlag {
                flag: flag.clone(),
                site: parent.site.clone(),
                alias: parent.alias,
            });
        }
        derive(
            flag,
            Derivation::ParentTag {
                embeds: vec![parent.site.label()],
            },
        );
    }

    // A flag of this codec bound to an input that the codec of a body or an
    // arm says is derived from it, as a parent tag is. A list hands its one
    // bound value to every entry, which the list holds as its law and its start
    // says (docs/adr/0065 §6 R8), entries that say nothing of it included (R8b).
    // A body that says it in some of its values only is checked instead, as is a
    // chain whose memberships an arm refines: the flag is the value's where it
    // says nothing.
    let held = held_codecs(model, inputs, &mut unresolved);
    let members = memberships(model, inputs);
    let lawful = |field: &str| !members.keys().any(|(chain, _)| chain == field);
    let mut input_checks: Vec<InputCheck> = Vec::new();
    let mut list_laws: Vec<InputCheck> = Vec::new();
    for held_codec in &held {
        for bind in &held_codec.binds {
            let FlagBindSource::Carrier { carrier, flag } = &bind.source else {
                continue;
            };
            if !held_codec.says(&bind.input) {
                continue;
            }
            for site in &held_codec.sites {
                let binder = Binder {
                    alias: held_codec.alias.clone(),
                    input: bind.input.clone(),
                    site: site.clone(),
                };
                let against = InputValue::Carrier {
                    carrier: carrier.clone(),
                    flag: flag.clone(),
                };
                let partly = held_codec.says_partly(&bind.input);
                let derived = match site {
                    BindSite::Embed { .. } | BindSite::Arm => !partly,
                    BindSite::List { field } => lawful(field),
                };
                if !derived {
                    input_checks.push(InputCheck { binder, against });
                    continue;
                }
                if matches!(site, BindSite::List { .. }) {
                    list_laws.push(InputCheck {
                        binder: binder.clone(),
                        against,
                    });
                }
                derive(
                    ElementId::Flag {
                        field: carrier.clone(),
                        flag: flag.clone(),
                    },
                    Derivation::BoundInput {
                        binders: vec![binder],
                    },
                )
            }
        }
    }

    // A field derived whole is announced by the flag it is gated on, and says
    // nothing back: its presence follows the flag, so it cannot be what the flag
    // is derived from. The flag is derived from the gated fields that are
    // presented; a flag that gates none is presented.
    let derived_whole: BTreeSet<String> = derivations
        .iter()
        .filter_map(|(id, by)| match id {
            ElementId::Field(field) if !by.is_empty() => Some(field.clone()),
            _ => None,
        })
        .collect();
    checks.retain(|check| !derived_whole.contains(&check.field));
    derivations.retain(|_, by| {
        for derivation in by.iter_mut() {
            if let Derivation::PresenceOf { gated } = derivation {
                gated.retain(|g| !derived_whole.contains(&g.field));
            }
        }
        by.retain(|d| !matches!(d, Derivation::PresenceOf { gated } if gated.is_empty()));
        !by.is_empty()
    });

    // A flag a declaration of another kind derives is not also the input a
    // held codec says: the codec is held to the flag instead.
    for (id, by) in derivations.iter_mut() {
        if by.len() < 2 {
            continue;
        }
        let ElementId::Flag { field, flag } = id else {
            continue;
        };
        by.retain(|d| match d {
            Derivation::BoundInput { binders } => {
                // A list held to the flag has no law of its own: its entries are
                // checked against the flag the other declaration gives it.
                list_laws.retain(|law| !binders.contains(&law.binder));
                input_checks.extend(binders.iter().map(|binder| InputCheck {
                    binder: binder.clone(),
                    against: InputValue::Carrier {
                        carrier: field.clone(),
                        flag: flag.clone(),
                    },
                }));
                false
            }
            _ => true,
        });
    }

    for (id, by) in derivations {
        match rows.iter_mut().find(|row| row.id == id) {
            Some(row) => row.role = Role::Derived(by),
            None => unresolved.push(format!(
                "{} names `{id}`, which the codec does not have",
                by.iter()
                    .map(Derivation::to_string)
                    .collect::<Vec<_>>()
                    .join(" AND ")
            )),
        }
    }
    // The groups read what is derived (a stated length is one), so they and
    // what depends on them are found once the roles are.
    let mut roles = CodecRoles {
        codec: model.name.clone(),
        encoding: model.encoding,
        rows,
        checks,
        inputs: BTreeMap::new(),
        input_checks: Vec::new(),
        list_laws: Vec::new(),
        groups: Vec::new(),
        tags_past_flag,
        unresolved,
    };
    roles.groups = gate_groups(model, &roles, &derived_whole, &members);
    // The flags of a disjunction that decides a group are derived from the arm
    // the value holds (docs/adr/0065 §6 R4c).
    for group in roles.groups.iter().filter(|g| g.gates.len() > 1) {
        for gate in &group.gates {
            let GateVar::Flag { carrier, flag } = gate else {
                continue;
            };
            let id = ElementId::Flag {
                field: carrier.clone(),
                flag: flag.clone(),
            };
            if let Some(row) = roles.rows.iter_mut().find(|row| row.id == id) {
                row.role = Role::Derived(vec![Derivation::ArmOf {
                    gates: group.gates.clone(),
                }]);
            }
        }
    }
    let inputs_said = said_inputs(model, &held, &derived_whole, &roles.groups, &lawful);
    for held_codec in &held {
        // An input of this codec handed on: checked where the value says it
        // otherwise than the body it is handed to. A list that says it holds it
        // as its law (docs/adr/0065 §6 R8).
        for bind in &held_codec.binds {
            let FlagBindSource::Input { name } = &bind.source else {
                continue;
            };
            if !held_codec.says(&bind.input) {
                continue;
            }
            for site in &held_codec.sites {
                let derived_from_it = match (inputs_said.get(name), site) {
                    (Some(InputSource::Forward { embed, .. }), BindSite::Embed { field }) => {
                        embed == field
                    }
                    (
                        Some(InputSource::EveryArm { .. } | InputSource::SomeArms { .. }),
                        BindSite::Arm,
                    ) => true,
                    (Some(InputSource::List { list, .. }), BindSite::List { field }) => {
                        list == field
                    }
                    _ => false,
                };
                let check = InputCheck {
                    binder: Binder {
                        alias: held_codec.alias.clone(),
                        input: bind.input.clone(),
                        site: site.clone(),
                    },
                    against: InputValue::Input { name: name.clone() },
                };
                match site {
                    BindSite::List { .. } if derived_from_it => list_laws.push(check),
                    _ if derived_from_it => {}
                    _ => input_checks.push(check),
                }
            }
        }
    }
    // An input a chain supplies from the entry before, which the entry says: the
    // chain holds it as its law (docs/adr/0065 §6 R8b), and a chain whose
    // memberships an arm refines is checked instead.
    for field in &model.fields {
        let BitSize::TlvChain { entry_binds, .. } = &field.bit_size else {
            continue;
        };
        let Some(held_codec) = held
            .iter()
            .find(|h| Some(h.alias.as_str()) == child_alias(field))
        else {
            continue;
        };
        for bind in entry_binds {
            if held_codec.says(&bind.input) {
                let law = InputCheck {
                    binder: Binder {
                        alias: held_codec.alias.clone(),
                        input: bind.input.clone(),
                        site: BindSite::List {
                            field: field.id.clone(),
                        },
                    },
                    against: InputValue::PreviousEntry {
                        id: bind.previous_entry_id,
                    },
                };
                if lawful(&field.id) {
                    list_laws.push(law);
                } else {
                    input_checks.push(law);
                }
            }
        }
    }

    roles.inputs = inputs_said;
    roles.input_checks = input_checks;
    roles.list_laws = list_laws;
    roles
}

/// The groups of `model` (docs/adr/0065 §6 R4b, R4c): the presented fields
/// each gate of one flag decides, by its value, with a stated length where its
/// content is absent; and the presented fields one disjunction of the codec's
/// own flags decides, an arm for each assignment that satisfies it. A gate of
/// one flag that decides one element makes no group.
fn gate_groups(
    model: &CodecModel,
    roles: &CodecRoles,
    derived_whole: &BTreeSet<String>,
    held: &BTreeMap<(String, u64), bool>,
) -> Vec<GateGroup> {
    // The gates on a chain's entries and what they reach are decided together
    // (docs/adr/0065 §6 R6), so the gates of one flag and the disjunctions
    // decide the rest.
    let members = membership_groups(model, roles, derived_whole, held);
    let joined: BTreeSet<String> = members
        .iter()
        .flat_map(|g| g.fields().into_iter().map(str::to_string))
        .collect();
    // The fields one flag decides, by its value: present while it holds, and
    // while it does not.
    let mut sides: Vec<(GateVar, Vec<String>, Vec<String>)> = Vec::new();
    for field in &model.fields {
        let Some(gate) = &field.present_if else {
            continue;
        };
        if derived_whole.contains(&field.id) || joined.contains(&field.id) {
            continue;
        }
        let Some(test) = gate.as_literal() else {
            continue;
        };
        let Some(var) =
            gate_var(model, &test, held).filter(|var| !matches!(var, GateVar::Member { .. }))
        else {
            continue;
        };
        let index = match sides.iter().position(|(g, _, _)| *g == var) {
            Some(index) => index,
            None => {
                sides.push((var, Vec::new(), Vec::new()));
                sides.len() - 1
            }
        };
        if test.negate {
            sides[index].2.push(field.id.clone());
        } else {
            sides[index].1.push(field.id.clone());
        }
    }
    // A length stated while its content is absent is on the other side from
    // all of its content.
    let side_of = |sides: &[(GateVar, Vec<String>, Vec<String>)], field: &str| {
        sides
            .iter()
            .enumerate()
            .find_map(|(index, (_, set, clear))| {
                if set.iter().any(|f| f == field) {
                    Some((index, true))
                } else if clear.iter().any(|f| f == field) {
                    Some((index, false))
                } else {
                    None
                }
            })
    };
    let stated: Vec<(String, usize, bool)> = model
        .fields
        .iter()
        .filter(|f| crate::forge::codec_totality::stated(model, roles, f))
        .filter_map(|f| {
            let measured = crate::forge::codec_totality::measured(
                model,
                roles,
                &ElementId::Field(f.id.clone()),
            );
            let (index, side) = side_of(&sides, &measured.first()?.id)?;
            measured
                .iter()
                .all(|m| side_of(&sides, &m.id) == Some((index, side)))
                .then(|| (f.id.clone(), index, !side))
        })
        .collect();
    for (field, index, side) in stated {
        if side {
            sides[index].1.push(field);
        } else {
            sides[index].2.push(field);
        }
    }
    // A list one gate decides that shares its count with a list always present
    // is on the side where the gate holds with that list, which is on both
    // sides: the count is the one list's, and the other has no count of its own
    // to disagree with it (docs/adr/0065 §6 R5).
    let mut aligned: Vec<(usize, String, String)> = Vec::new();
    for (index, (_, set, clear)) in sides.iter_mut().enumerate() {
        let shared = set
            .iter()
            .chain(clear.iter())
            .find_map(|gated| Some((gated.clone(), one_count_list(model, gated)?)));
        if let Some((second, first)) = shared {
            set.insert(0, first.clone());
            clear.insert(0, first.clone());
            aligned.push((index, first, second));
        }
    }
    // The value of a gate that selects an arm this build leaves out
    // (docs/adr/0201). The gate keeps its group however few elements the arm
    // the build holds has: the value still says which arm it holds, and the
    // decode refuses the one left out.
    let unbuilt_value = |gate: &GateVar| {
        model.unbuilt.iter().find_map(|arm| {
            let test = arm.gate.as_literal()?;
            (gate_var(model, &test, held).as_ref() == Some(gate)).then_some(!test.negate)
        })
    };
    let mut groups: Vec<GateGroup> = sides
        .into_iter()
        .enumerate()
        .filter(|(_, (gate, set, clear))| {
            set.len() + clear.len() >= 2 || unbuilt_value(gate).is_some()
        })
        .map(|(index, (gate, set, clear))| {
            let unbuilt = unbuilt_value(&gate);
            let group = GateGroup {
                aligned: aligned
                    .iter()
                    .find(|(side, _, _)| *side == index)
                    .map(|(_, first, second)| (first.clone(), second.clone())),
                ..GateGroup::of_one(gate, set, clear)
            };
            match unbuilt {
                // The value holds the arm the build keeps wherever it holds
                // none of the arm left out, so it holds one in every frame
                // the decode takes.
                Some(value) => GateGroup {
                    absent: None,
                    unbuilt: vec![vec![value]],
                    ..group
                },
                None => group,
            }
        })
        .collect();
    groups.extend(members);
    groups.extend(disjunction_groups(model, roles, derived_whole, held));
    groups
}

/// The list always present that the gated list `gated` shares its count with,
/// when they are the only two lists of that count (docs/adr/0065 §6 R5). Three
/// lists of one count, or two that are both gated, stay as they are: the one
/// number is then a check.
fn one_count_list(model: &CodecModel, gated: &str) -> Option<String> {
    let count_of = |f: &CodecField| match &f.bit_size {
        BitSize::Repeat {
            count_ref: CountRef::LengthField(count),
        } => Some(count.clone()),
        _ => None,
    };
    let list = model.fields.iter().find(|f| f.id == gated)?;
    let count = count_of(list)?;
    let sharing: Vec<&CodecField> = model
        .fields
        .iter()
        .filter(|f| count_of(f).as_ref() == Some(&count))
        .collect();
    match sharing.as_slice() {
        [first, second] if first.present_if.is_none() && second.id == list.id => {
            Some(first.id.clone())
        }
        _ => None,
    }
}

/// The atoms the gate `gate` reads, each with whether its clause is negated, in
/// the order its clauses name them, and whether every clause reads one
/// ([`gate_var`]). A formula that is no disjunction of clauses (docs/adr/0100
/// §1.3) is read as its atoms, each unnegated, and is never whole: a group of
/// a chain's memberships is decided by clauses, and a formula that reads one
/// of its atoms leaves the fields they reach to the checks.
fn gate_atoms(
    model: &CodecModel,
    gate: &PresentIfPredicate,
    held: &BTreeMap<(String, u64), bool>,
) -> (Vec<(GateVar, bool)>, bool) {
    let Some(clauses) = gate.clauses() else {
        let atoms = gate
            .atoms()
            .into_iter()
            .filter_map(|atom| gate_var(model, atom, held))
            .map(|var| (var, false))
            .collect();
        return (atoms, false);
    };
    let mut atoms = Vec::new();
    let mut whole = true;
    for clause in clauses {
        match gate_var(model, &clause, held) {
            Some(var) => atoms.push((var, clause.negate)),
            None => whole = false,
        }
    }
    (atoms, whole)
}

/// Whether the gate made of `clauses` holds under `values`, the value of each
/// of `gates`.
fn gate_holds(clauses: &[(GateVar, bool)], gates: &[GateVar], values: &[bool]) -> bool {
    clauses.iter().any(|(var, negate)| {
        let at = gates
            .iter()
            .position(|g| g == var)
            .expect("a clause reads a gate of its group");
        values[at] != *negate
    })
}

/// The most atoms a group of a chain's memberships is made of: a value holds one
/// arm for each assignment of them, 256 at this bound, and the runtime's sets of
/// kinds (`Kinds`) go up to this many.
const MOST_GROUP_ATOMS: usize = 8;

/// The groups of the gates on `model`'s chains' entries (docs/adr/0065 §6 R6a,
/// R6b). The fields a gate on a chain's entries decides are present by the
/// value of the gates their own gates read: the chain's memberships, and the
/// one-bit flags of the codec's own carriers a gate joins with one (`a.has(k)
/// || h.W`). Each such flag reaches the fields of every gate that reads it, and
/// each membership the chain of every other, so the atoms of one chain are the
/// least set closed under both, and the fields are those whose gates read one.
///
/// They make one group with an arm for each assignment of the atoms, each
/// holding the chain, refined by the memberships it sets and clears, and the
/// fields whose gates hold under it, with a stated length where its content is
/// absent; the flags are derived from the arm (R4c). Every arm holds the chain,
/// so a value always holds one. The arms are listed by how many atoms they set,
/// the most first, then in the order the gates name the atoms, so the arm where
/// one membership holds comes before the one where it does not.
///
/// The atoms of one group are of one chain, and at most [`MOST_GROUP_ATOMS`]; a
/// gate that reads two chains' entries, an input, or a flag something else
/// derives, or more atoms than that, leaves every field the atoms reach to the
/// checks.
fn membership_groups(
    model: &CodecModel,
    roles: &CodecRoles,
    derived_whole: &BTreeSet<String>,
    held: &BTreeMap<(String, u64), bool>,
) -> Vec<GateGroup> {
    // Each presented gated field with the atoms its gate reads, and whether it
    // reads nothing else.
    type Atoms = Vec<(GateVar, bool)>;
    let gated: Vec<(&CodecField, Atoms, bool)> = model
        .fields
        .iter()
        .filter(|f| !derived_whole.contains(&f.id))
        .filter_map(|f| {
            let (atoms, whole) = gate_atoms(model, f.present_if.as_ref()?, held);
            Some((f, atoms, whole))
        })
        .collect();
    let mut groups = Vec::new();
    for chain in &model.fields {
        let of_chain =
            |var: &GateVar| matches!(var, GateVar::Member { chain: c, .. } if *c == chain.id);
        // The least set of atoms closed under the gates that read one, from
        // the chain's memberships, in the order the gates first name them.
        let mut atoms: Vec<GateVar> = Vec::new();
        for (_, read, _) in &gated {
            for (var, _) in read {
                if of_chain(var) && !atoms.contains(var) {
                    atoms.push(var.clone());
                }
            }
        }
        if atoms.is_empty() {
            continue;
        }
        loop {
            let reached: Vec<GateVar> = gated
                .iter()
                .filter(|(_, read, _)| read.iter().any(|(v, _)| atoms.contains(v)))
                .flat_map(|(_, read, _)| read.iter().map(|(v, _)| v.clone()))
                .filter(|v| !atoms.contains(v))
                .collect();
            if reached.is_empty() {
                break;
            }
            for var in reached {
                if !atoms.contains(&var) {
                    atoms.push(var);
                }
            }
        }
        let reached: Vec<&(&CodecField, Atoms, bool)> = gated
            .iter()
            .filter(|(_, read, _)| read.iter().any(|(v, _)| atoms.contains(v)))
            .collect();
        let decidable = atoms.len() <= MOST_GROUP_ATOMS
            && reached.iter().all(|(_, _, whole)| *whole)
            && atoms.iter().all(|var| match var {
                GateVar::Member { .. } => of_chain(var),
                GateVar::Flag { carrier, flag } => matches!(
                    roles.role_of(&ElementId::Flag {
                        field: carrier.clone(),
                        flag: flag.clone(),
                    }),
                    Some(Role::Presented)
                ),
                GateVar::Input(_) => false,
            });
        if !decidable {
            continue;
        }
        // The memberships first, then the flags, each in the order the gates
        // name them.
        let (mut gates, flags): (Vec<GateVar>, Vec<GateVar>) = atoms
            .into_iter()
            .partition(|var| matches!(var, GateVar::Member { .. }));
        gates.extend(flags);
        // A stated length is present where all of its content is absent, the
        // content being under one gate.
        let stated: Vec<(&str, &Atoms)> = model
            .fields
            .iter()
            .filter(|f| f.present_if.is_none())
            .filter(|f| crate::forge::codec_totality::stated(model, roles, f))
            .filter_map(|f| {
                let measured = crate::forge::codec_totality::measured(
                    model,
                    roles,
                    &ElementId::Field(f.id.clone()),
                );
                let gate_of = |id: &str| {
                    reached
                        .iter()
                        .find(|(g, _, _)| g.id == id)
                        .map(|(_, read, _)| read)
                };
                let first = gate_of(&measured.first()?.id)?;
                measured
                    .iter()
                    .all(|m| gate_of(&m.id) == Some(first))
                    .then_some((f.id.as_str(), first))
            })
            .collect();
        let k = gates.len();
        let mut assignments: Vec<Vec<bool>> = (0..1usize << k)
            .map(|mask| (0..k).map(|i| (mask >> (k - 1 - i)) & 1 == 1).collect())
            .collect();
        assignments.sort_by_key(|values: &Vec<bool>| {
            (
                std::cmp::Reverse(values.iter().filter(|v| **v).count()),
                values.iter().map(|v| !v).collect::<Vec<bool>>(),
            )
        });
        let arms = assignments
            .into_iter()
            .map(|values| {
                let fields = model
                    .fields
                    .iter()
                    .filter(|f| {
                        f.id == chain.id
                            || reached.iter().any(|(g, read, _)| {
                                g.id == f.id && gate_holds(read, &gates, &values)
                            })
                            || stated
                                .iter()
                                .any(|(id, read)| *id == f.id && !gate_holds(read, &gates, &values))
                    })
                    .map(|f| f.id.clone())
                    .collect();
                GroupArm { values, fields }
            })
            .collect();
        groups.push(GateGroup {
            gates,
            arms,
            absent: None,
            aligned: None,
            unbuilt: Vec::new(),
        });
    }
    groups
}

/// The groups of the formulas of `model` (docs/adr/0065 §6 R4c, widened by
/// docs/adr/0100 §1.3 from a disjunction to any formula): a gate that is not
/// one clause, whose atoms are each a one-bit flag of the codec's own carrier,
/// two or more, that no other gate reads and nothing else derives, and that
/// compares nothing. The fields under one such gate are present together, so
/// they are one group with an arm for each assignment of the flags that
/// satisfies it, each named after the flags it holds set. A gate that one
/// assignment falsifies, a disjunction among them, holds no arm under that
/// assignment (`absent`); a gate more than one assignment falsifies has an arm
/// of no field for each of those too, since the value then says which of them
/// the flags hold, as a frame the decode took does. Any other formula stays a
/// check.
fn disjunction_groups(
    model: &CodecModel,
    roles: &CodecRoles,
    derived_whole: &BTreeSet<String>,
    held: &BTreeMap<(String, u64), bool>,
) -> Vec<GateGroup> {
    // Each formula as the flags it reads, in the order it first names them,
    // and the assignments of them it holds under, with the fields it gates.
    type Formula = (Vec<GateVar>, Vec<bool>);
    let mut gates: Vec<(Formula, Vec<String>)> = Vec::new();
    let mut flags_read: Vec<GateVar> = Vec::new();
    for field in &model.fields {
        let Some(gate) = &field.present_if else {
            continue;
        };
        let mut vars: Vec<GateVar> = Vec::new();
        let mut every_atom_a_flag = gate.comparisons().is_empty();
        let mut repeated = false;
        for atom in gate.truth_atoms() {
            match gate_var(model, atom, held) {
                Some(var @ GateVar::Flag { .. }) => {
                    if vars.contains(&var) {
                        repeated = true;
                    } else {
                        vars.push(var);
                    }
                }
                Some(var) => {
                    every_atom_a_flag = false;
                    flags_read.push(var);
                }
                None => every_atom_a_flag = false,
            }
        }
        flags_read.extend(vars.iter().cloned());
        // A clause list that names a flag twice stays a check, as it did
        // before the formula (docs/adr/0100 §1.3); a formula of other shape
        // may name one in more than one place.
        let distinct = !(repeated && gate.is_clause_list());
        if gate.as_literal().is_some()
            || vars.len() < 2
            || !every_atom_a_flag
            || !distinct
            || derived_whole.contains(&field.id)
        {
            continue;
        }
        let table = assignments(vars.len())
            .map(|values| {
                gate.holds(&mut |atom| {
                    let at = vars.iter().position(|var| match var {
                        GateVar::Flag { carrier, flag } => {
                            *carrier == atom.field_id && *flag == atom.flag_name
                        }
                        _ => false,
                    });
                    u64::from(at.is_some_and(|at| values[at]))
                })
            })
            .collect();
        let formula = (vars, table);
        match gates.iter_mut().find(|(f, _)| *f == formula) {
            Some((_, fields)) => fields.push(field.id.clone()),
            None => gates.push((formula, vec![field.id.clone()])),
        }
    }
    gates
        .into_iter()
        .filter(|((vars, _), fields)| {
            vars.iter().all(|var| {
                // Read by the fields under this gate alone (once each), and
                // derived by nothing else.
                let GateVar::Flag { carrier, flag } = var else {
                    return false;
                };
                flags_read.iter().filter(|r| *r == var).count() == fields.len()
                    && matches!(
                        roles.role_of(&ElementId::Flag {
                            field: carrier.clone(),
                            flag: flag.clone(),
                        }),
                        Some(Role::Presented)
                    )
            })
        })
        .map(|((vars, table), fields)| {
            let k = vars.len();
            // The arms by how many flags they hold set, then in the order the
            // gate names its flags.
            let order = |values: &Vec<bool>| {
                (
                    values.iter().filter(|v| **v).count(),
                    values.iter().map(|v| !v).collect::<Vec<bool>>(),
                )
            };
            let (mut holding, mut failing): (Vec<Vec<bool>>, Vec<Vec<bool>>) =
                assignments(k).partition(|values| table[index_of(values)]);
            holding.sort_by_key(order);
            failing.sort_by_key(order);
            let mut arms: Vec<GroupArm> = holding
                .into_iter()
                .map(|values| GroupArm {
                    values,
                    fields: fields.clone(),
                })
                .collect();
            let absent = if failing.len() == 1 {
                failing.pop()
            } else {
                arms.extend(failing.into_iter().map(|values| GroupArm {
                    values,
                    fields: Vec::new(),
                }));
                None
            };
            GateGroup {
                gates: vars,
                arms,
                absent,
                aligned: None,
                unbuilt: Vec::new(),
            }
        })
        .collect()
}

/// Every assignment of `k` flags, the first flag the most significant, in the
/// order of the number they spell ([`index_of`] reads it back).
fn assignments(k: usize) -> impl Iterator<Item = Vec<bool>> {
    (0..1usize << k).map(move |mask| (0..k).map(|i| (mask >> (k - 1 - i)) & 1 == 1).collect())
}

/// The place of `values` among [`assignments`] of as many flags.
fn index_of(values: &[bool]) -> usize {
    values
        .iter()
        .fold(0usize, |index, value| (index << 1) | usize::from(*value))
}

/// The flag an atom of a gate reads: a flag-input one bit wide, a one-bit
/// flag of a carrier of the codec, or a membership of a chain a group may
/// hold. Any other atom decides no group.
fn gate_var(
    model: &CodecModel,
    gate: &PresentIfAtom,
    held: &BTreeMap<(String, u64), bool>,
) -> Option<GateVar> {
    match gate.scope {
        PresentIfScope::Chain => gate.entry_id.and_then(|key| {
            held.get(&(gate.field_id.clone(), key))
                .map(|bare| GateVar::Member {
                    chain: gate.field_id.clone(),
                    key,
                    bare: *bare,
                })
        }),
        PresentIfScope::Input => model
            .flag_inputs
            .iter()
            .any(|i| i.name == gate.flag_name && i.width == 1)
            .then(|| GateVar::Input(gate.flag_name.clone())),
        PresentIfScope::Local => model
            .fields
            .iter()
            .find(|c| c.id == gate.field_id)
            .and_then(|c| c.flags.iter().find(|d| d.name == gate.flag_name))
            .filter(|d| d.width == 1)
            .map(|_| GateVar::Flag {
                carrier: gate.field_id.clone(),
                flag: gate.flag_name.clone(),
            }),
    }
}

/// A flag of a codec that the arm of a body it holds fills (docs/adr/0100
/// §1.2): one use of an import that declares `<sce:variant-dispatch>`.
#[derive(Debug, Clone)]
pub struct ParentTagUse {
    /// Where the body is held: an embedded field, or an arm or the default arm
    /// of the codec's own variant.
    pub site: UseSite,
    /// The import alias of the body's codec.
    pub alias: String,
    /// The field that carries the flag.
    pub carrier: String,
    /// The flag the arm's tag fills.
    pub flag: FlagDef,
    /// Whether the body may hold a tag past the flag's bits
    /// ([`holds_tag_past`]).
    pub past_flag: bool,
}

/// A body whose arm fills a flag of the codec that holds it, and whose
/// `<sce:default>` arm may hold a tag the flag has no bits for
/// ([`holds_tag_past`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagPastFlag {
    /// The flag the arm's tag fills.
    pub flag: ElementId,
    /// Where the body is held.
    pub site: UseSite,
    /// The import alias of the body's codec.
    pub alias: String,
}

/// Whether a body of the variant `body` may hold a tag the flag `flag`, which
/// the codec that holds it writes the tag into, has no bits for. A
/// `<sce:default>` arm holds any tag no arm names of the byte its caller hands
/// the body, and a flag of fewer bits carries none of those past it: masked to
/// the flag, such a tag would be written as another arm's (docs/adr/0100 §1.2).
/// A named arm's tag lies inside the flag, which the validator holds it to. A
/// body that reads a tag of its own says its arm in its own bytes, and no decode
/// chooses the arm by the flag beside it.
///
/// The one statement of it: the totality analysis names the refusal by it
/// (docs/adr/0065 §2), and the encode plan writes the tag whole by it.
fn holds_tag_past(body: &CodecVariant, flag: &FlagDef) -> bool {
    body.tag_field.is_none()
        && body.default_arm.is_some()
        && variant_tag_type(body, &[])
            .int_bit_width()
            .is_some_and(|bits| flag.width.max(1) < bits)
}

/// Every flag of `model` the arm of a body it holds fills, one for each use of
/// an import that declares a dispatch, in the order of the uses ([`body_uses`]):
/// the one walk the roles and every backend's encode read them by.
///
/// A dispatched flag inside the codec's own variant tag, at an arm or the
/// default arm, is the tag's and not the body's ([`DispatchBits`]), and is none
/// of them. Nor is a use whose carrier, flag or arms the validator refuses. An
/// import that declares a dispatch and whose body `inputs` cannot read is a line
/// of `unresolved`; one it does not know is [`held_codecs`]' to say.
pub(crate) fn parent_tags(
    model: &CodecModel,
    inputs: &mut dyn InputImports,
    unresolved: &mut Vec<String>,
) -> Vec<ParentTagUse> {
    let dispatches: BTreeMap<String, String> = body_uses(model, &|_| None)
        .into_iter()
        .filter_map(|body| {
            let dispatch = inputs.declared(&body.alias)?.dispatch?;
            Some((body.alias, dispatch))
        })
        .collect();
    let partition = TagPartition::of(model);
    let mut found = Vec::new();
    for body in body_uses(model, &|alias| dispatches.get(alias).cloned()) {
        let Some((carrier, flag)) = body.dispatch else {
            // Either a body with no variant or one whose caller picks the arm.
            continue;
        };
        let Some(flag) = model
            .fields
            .iter()
            .find(|field| field.id == carrier)
            .and_then(|field| field.flags.iter().find(|held| held.name == flag))
        else {
            continue;
        };
        let inside_tag = partition
            .as_ref()
            .and_then(|tag| tag.dispatch_bits(&body.site, &carrier, flag))
            .is_some_and(|bits| bits != DispatchBits::Derived);
        if inside_tag {
            continue;
        }
        let Some(shape) = inputs.entry_shape(&body.alias) else {
            unresolved.push(format!(
                "`{carrier}.{}` is dispatched on by the import `{}` at `{}`, whose codec could \
                 not be read",
                flag.name,
                body.alias,
                body.site.label()
            ));
            continue;
        };
        let Some(variant) = shape.variant.filter(|variant| !variant.arms.is_empty()) else {
            continue;
        };
        found.push(ParentTagUse {
            site: body.site,
            alias: body.alias,
            past_flag: holds_tag_past(&variant, flag),
            flag: flag.clone(),
            carrier,
        });
    }
    found
}

/// A codec this one holds, with what its binds need.
struct HeldCodec {
    alias: String,
    /// Where this codec holds it: once for each field, and once for all the
    /// arms of the variant.
    sites: Vec<BindSite>,
    binds: Vec<FlagBind>,
    /// The inputs it says, among those it is bound or supplied.
    said: Vec<String>,
    /// Those of them it says in some of its values only.
    partly: Vec<String>,
}

impl HeldCodec {
    fn says(&self, input: &str) -> bool {
        self.said.iter().any(|s| s == input)
    }

    fn says_partly(&self, input: &str) -> bool {
        self.partly.iter().any(|s| s == input)
    }
}

/// The codecs `model` holds in a field or an arm, in declaration order. One
/// whose import `inputs` does not know is a line of `unresolved`: what the
/// import derives is then in none of the roles.
fn held_codecs(
    model: &CodecModel,
    inputs: &mut dyn InputImports,
    unresolved: &mut Vec<String>,
) -> Vec<HeldCodec> {
    let mut held: Vec<HeldCodec> = Vec::new();
    let mut add = |alias: &str, site: BindSite| match held.iter_mut().find(|h| h.alias == alias) {
        Some(h) => {
            if !(site == BindSite::Arm && h.sites.contains(&BindSite::Arm)) {
                h.sites.push(site);
            }
        }
        None => held.push(HeldCodec {
            alias: alias.to_string(),
            sites: vec![site],
            binds: Vec::new(),
            said: Vec::new(),
            partly: Vec::new(),
        }),
    };
    for field in &model.fields {
        let Some(alias) = child_alias(field) else {
            continue;
        };
        let site = if field.is_embed() {
            BindSite::Embed {
                field: field.id.clone(),
            }
        } else {
            BindSite::List {
                field: field.id.clone(),
            }
        };
        add(alias, site);
    }
    if let Some(variant) = &model.variant {
        for arm in variant.arms.iter().chain(variant.default_arm.iter()) {
            add(&arm.body_alias, BindSite::Arm);
        }
    }
    for h in &mut held {
        match inputs.declared(&h.alias) {
            Some(declares) => h.binds = declares.flag_binds,
            None => unresolved.push(format!(
                "`{}` holds the codec `{}`, which no known import names: what the import \
                 derives is not read",
                h.sites[0].element(&h.alias),
                h.alias
            )),
        }
        let mut asked: Vec<String> = h.binds.iter().map(|b| b.input.clone()).collect();
        for field in &model.fields {
            if let BitSize::TlvChain { entry_binds, .. } = &field.bit_size {
                if child_alias(field) == Some(h.alias.as_str()) {
                    asked.extend(entry_binds.iter().map(|b| b.input.clone()));
                }
            }
        }
        h.said = asked
            .into_iter()
            .filter(|input| inputs.says_input(&h.alias, input))
            .collect();
        h.partly = h
            .said
            .iter()
            .filter(|input| inputs.says_input_partly(&h.alias, input))
            .cloned()
            .collect();
    }
    held
}

/// The flag-inputs of `model` its value says (docs/adr/0065 §6 R4a): those
/// exactly one thing says, a presented field gated on the input alone, the
/// group of the fields it decides (§6 R4b), the one body, always there, it is
/// handed on to, whose codec says it, the variant, every arm of which it is
/// handed on to and whose codec says it (§6 R4d), or the one list it is handed
/// on to, whose law holds it (§6 R8; `lawful` says which list can). A length or
/// a count gated with its content is derived whole and says nothing.
fn said_inputs(
    model: &CodecModel,
    held: &[HeldCodec],
    derived_whole: &BTreeSet<String>,
    groups: &[GateGroup],
    lawful: &dyn Fn(&str) -> bool,
) -> BTreeMap<String, InputSource> {
    let mut said = BTreeMap::new();
    for input in model.flag_inputs.iter().filter(|i| i.width == 1) {
        let mut gates: Vec<(&str, bool)> = Vec::new();
        let mut in_other_gate = false;
        for field in &model.fields {
            let Some(gate) = &field.present_if else {
                continue;
            };
            if !gate_names_input(gate, &input.name) {
                continue;
            }
            if let Some(test) = gate
                .as_literal()
                .filter(|test| test.scope == PresentIfScope::Input)
            {
                if !derived_whole.contains(&field.id) {
                    gates.push((&field.id, test.negate));
                }
            } else {
                in_other_gate = true;
            }
        }
        let forwards: Vec<(&HeldCodec, &FlagBind)> = held
            .iter()
            .flat_map(|h| h.binds.iter().map(move |b| (h, b)))
            .filter(
                |(_, b)| matches!(&b.source, FlagBindSource::Input { name } if name == &input.name),
            )
            .collect();
        let group = groups
            .iter()
            .find(|g| g.gates == [GateVar::Input(input.name.clone())]);
        let source = match (gates.as_slice(), forwards.as_slice(), in_other_gate) {
            (gated, [], false)
                if group.is_some_and(|g| gated.iter().all(|(f, _)| g.contains(f))) =>
            {
                Some(InputSource::Group)
            }
            ([(field, when_clear)], [], false) => Some(InputSource::Gate {
                field: field.to_string(),
                when_clear: *when_clear,
            }),
            ([], forwards, false) if every_arm_says(model, forwards) => {
                Some(InputSource::EveryArm {
                    arms: bound_arms(forwards),
                })
            }
            ([], forwards, false) if some_arm_says(model, forwards) => {
                Some(InputSource::SomeArms {
                    arms: bound_arms(forwards),
                })
            }
            ([], [(h, bind)], false) if h.says(&bind.input) => match h.sites.as_slice() {
                [BindSite::Embed { field }]
                    if model
                        .fields
                        .iter()
                        .any(|f| &f.id == field && f.present_if.is_none()) =>
                {
                    Some(InputSource::Forward {
                        embed: field.clone(),
                        alias: h.alias.clone(),
                        input: bind.input.clone(),
                        partly: h.says_partly(&bind.input),
                    })
                }
                [BindSite::List { field }] if lawful(field) => Some(InputSource::List {
                    list: field.clone(),
                    alias: h.alias.clone(),
                    input: bind.input.clone(),
                    partly: model
                        .fields
                        .iter()
                        .any(|f| &f.id == field && f.present_if.is_some()),
                }),
                _ => None,
            },
            _ => None,
        };
        if let Some(source) = source {
            said.insert(input.name.clone(), source);
        }
    }
    said
}

/// Whether `forwards`, the binds that hand one input on, say it through the
/// variant of `model` alone: each is held in arms and nowhere else, and says the
/// one input it is bound.
fn arms_alone_say(model: &CodecModel, forwards: &[(&HeldCodec, &FlagBind)]) -> bool {
    let one_bind_each = forwards
        .iter()
        .map(|(h, _)| h.alias.as_str())
        .collect::<BTreeSet<_>>()
        .len()
        == forwards.len();
    model.variant.is_some()
        && !forwards.is_empty()
        && one_bind_each
        && forwards
            .iter()
            .all(|(h, bind)| h.sites == [BindSite::Arm] && h.says(&bind.input))
}

/// Whether every value of `model` says the input `forwards` hand on: every arm,
/// the default among them, is the codec of one of them and says it in all its
/// values. A value holds one arm, so one thing says the input in any value.
fn every_arm_says(model: &CodecModel, forwards: &[(&HeldCodec, &FlagBind)]) -> bool {
    let Some(variant) = &model.variant else {
        return false;
    };
    arms_alone_say(model, forwards)
        && forwards.iter().all(|(h, bind)| !h.says_partly(&bind.input))
        && variant
            .arms
            .iter()
            .chain(variant.default_arm.iter())
            .all(|arm| forwards.iter().any(|(h, _)| h.alias == arm.body_alias))
}

/// Whether the arms of `model` say the input `forwards` hand on and the others do
/// not read it. An arm that is not handed an input has no bit it could change, so
/// no value leaves a parent anything to hand.
fn some_arm_says(model: &CodecModel, forwards: &[(&HeldCodec, &FlagBind)]) -> bool {
    arms_alone_say(model, forwards)
}

/// The input each arm's codec is bound, by the alias it is imported as.
fn bound_arms(forwards: &[(&HeldCodec, &FlagBind)]) -> BTreeMap<String, String> {
    forwards
        .iter()
        .map(|(h, bind)| (h.alias.clone(), bind.input.clone()))
        .collect()
}

/// Whether an atom of `gate` reads the flag-input `name`.
fn gate_names_input(gate: &PresentIfPredicate, name: &str) -> bool {
    gate.atoms()
        .into_iter()
        .any(|atom| atom.scope == PresentIfScope::Input && atom.flag_name == name)
}

/// The roles of a codec whose every entry is presented.
fn flat<'a>(model: &CodecModel, ids: impl Iterator<Item = &'a str>) -> CodecRoles {
    CodecRoles {
        codec: model.name.clone(),
        encoding: model.encoding,
        rows: ids
            .map(|id| Row {
                id: ElementId::Field(id.to_string()),
                role: Role::Presented,
            })
            .collect(),
        checks: Vec::new(),
        inputs: BTreeMap::new(),
        input_checks: Vec::new(),
        list_laws: Vec::new(),
        groups: Vec::new(),
        tags_past_flag: Vec::new(),
        unresolved: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    /// Every codec document under `dir`, by path.
    fn codec_documents_under(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).expect("a directory of the repository") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                codec_documents_under(&path, out);
            } else if path.extension().is_some_and(|ext| ext == "scxml")
                && std::fs::read_to_string(&path)
                    .is_ok_and(|text| text.contains("sce:kind=\"codec\""))
            {
                out.push(path);
            }
        }
    }

    /// The codec at `path` as its document writes it, with its imports.
    fn read_document(path: &Path) -> (CodecModel, Vec<crate::forge::model::ForgeImport>) {
        let loaded = crate::load_forge_source(path, &[]).expect("the document loads");
        let text = path.to_string_lossy();
        let parsed = crate::forge::parser::parse_forge_with_imports(
            loaded.text(),
            crate::DocumentLabel::for_input_path(&text),
        )
        .expect("the document parses")
        .expect("a forge document");
        let crate::forge::model::ForgeDocument::Codec(model) = parsed.document else {
            panic!("{text} is a codec document");
        };
        (model, parsed.imports)
    }

    /// The roles a generation's resolved imports give and the ones the
    /// documents alone give are one, for every element, check and group of
    /// every codec of the fixtures: a caller that holds documents reads what
    /// the encode is printed by.
    #[test]
    fn a_codec_s_roles_are_one_whether_read_from_imports_or_from_documents() {
        let manifest = Path::new(crate::PACKAGE_DIR);
        let mut paths = Vec::new();
        for root in [
            "../tests/forge/resources",
            "../tests/forge/conformance",
            "tests/fixtures",
        ] {
            codec_documents_under(&manifest.join(root), &mut paths);
        }
        paths.sort();
        let mut compared = 0;
        let mut dispatched = 0;
        let mut bound = 0;
        let mut apart: Vec<String> = Vec::new();
        for path in &paths {
            // A document a rule refuses is generated by no caller, so it has no
            // roles to compare.
            let Ok(Some(from_imports)) =
                crate::codec_roles_file(path, &[], &crate::ForgeCompileOptions::default())
            else {
                continue;
            };
            let (model, imports) = read_document(path);
            let dir = path.parent().expect("a document stands in a directory");
            let from_documents = crate::codec_roles_of_document(&model, &imports, dir);
            compared += 1;
            let derives = |by: fn(&Derivation) -> bool| {
                from_imports.derived().any(|(_, from)| from.iter().any(by))
            };
            dispatched += usize::from(derives(|d| matches!(d, Derivation::ParentTag { .. })));
            bound += usize::from(derives(|d| matches!(d, Derivation::BoundInput { .. })));
            if from_documents != from_imports {
                apart.push(format!(
                    "{}\nfrom its imports: {from_imports:#?}\nfrom the documents: {from_documents:#?}",
                    path.display()
                ));
            }
        }
        eprintln!("{compared} codecs compared, {dispatched} dispatching, {bound} binding");
        assert!(apart.is_empty(), "{}", apart.join("\n"));
        assert!(
            compared >= 150 && dispatched >= 5 && bound >= 5,
            "{compared} codecs compared, {dispatched} of a flag a body's arm fills and {bound} \
             of a flag bound to an input: a root was not read"
        );
    }

    /// A caller that hands no import context for a codec that holds a body is
    /// told so: the import is a line of `unresolved`, by its alias.
    #[test]
    fn an_import_no_context_is_given_for_is_named_unresolved() {
        let path = Path::new(crate::PACKAGE_DIR)
            .join("../tests/forge/resources/codec_source_parent_tag.scxml");
        let (model, imports) = read_document(&path);
        let flag = ElementId::Flag {
            field: "hdr".to_string(),
            flag: "kind".to_string(),
        };
        let blind = classify(&model, &[]);
        assert_eq!(blind.role_of(&flag), Some(&Role::Presented));
        assert!(
            blind
                .unresolved
                .iter()
                .any(|line| line.contains("codec_source_leaf")),
            "{:?}",
            blind.unresolved
        );
        let dir = path.parent().expect("a directory");
        let read = crate::codec_roles_of_document(&model, &imports, dir);
        assert!(read.unresolved.is_empty(), "{:?}", read.unresolved);
        assert_eq!(read.determined(&model, &flag), Some(Determined::Always));
    }

    /// A length of gated content is the value's to state where the content is
    /// absent, and is said by the content where it is there (docs/adr/0058 §1);
    /// a field the encoding derives from nothing is the value's in every value.
    #[test]
    fn a_length_of_gated_content_is_determined_while_the_content_is_there() {
        let path = Path::new(crate::PACKAGE_DIR)
            .join("../tests/forge/resources/codec_length_stated.scxml");
        let (model, imports) = read_document(&path);
        let dir = path.parent().expect("a directory");
        let roles = crate::codec_roles_of_document(&model, &imports, dir);
        let stated: Vec<(ElementId, Vec<Sayer>)> = roles
            .rows
            .iter()
            .filter_map(|row| match roles.determined(&model, &row.id) {
                Some(Determined::WhileHeld(sayers)) => Some((row.id.clone(), sayers)),
                Some(Determined::Always) | None => None,
            })
            .collect();
        assert_eq!(
            stated,
            [(
                ElementId::Field("span_len".to_string()),
                vec![
                    Sayer::Field("alpha".to_string()),
                    Sayer::Field("beta".to_string())
                ]
            )]
        );
    }

    /// The Zenoh extension entry: a header whose identifier is the whole byte
    /// but its continuation flag `Z`, and a variant on the header's `enc` bits
    /// whose unit arm (0) has a body that presents nothing.
    fn ext_entry() -> EntryShape {
        let label = crate::DocumentLabel {
            identifier: "codec_zenoh_ext_entry",
            diagnostic_label: ".scxml-fixture",
        };
        let xml = include_str!("../../../tests/forge/resources/codec_zenoh_ext_entry.scxml");
        let model = match crate::forge::parser::parse_forge(xml, label) {
            Ok(Some(crate::forge::model::ForgeDocument::Codec(m))) => m,
            _ => panic!("the extension entry is a codec document"),
        };
        EntryShape {
            fields: model.fields,
            variant: model.variant,
            empty_arm_tags: vec![0],
            arms: Vec::new(),
        }
    }

    fn whole_header_but_z() -> TlvEntryId {
        TlvEntryId {
            carrier: None,
            name: "header".to_string(),
            except: vec!["Z".to_string()],
        }
    }

    #[test]
    fn an_entry_whose_identifier_selects_an_empty_arm_is_bare() {
        // 0x12: identifier 2, mandatory, the unit encoding.
        assert!(named_entry_is_bare(
            &ext_entry(),
            &whole_header_but_z(),
            Some("Z"),
            0x12
        ));
    }

    #[test]
    fn an_entry_whose_identifier_selects_an_arm_with_a_body_has_content() {
        // 0x32: the same identifier and the zint encoding, whose body is a number.
        assert!(!named_entry_is_bare(
            &ext_entry(),
            &whole_header_but_z(),
            Some("Z"),
            0x32
        ));
    }

    #[test]
    fn an_identifier_that_leaves_out_what_the_chain_does_not_write_has_content() {
        // A flag left out that is not the one ending the chain is the value's.
        assert!(!named_entry_is_bare(
            &ext_entry(),
            &whole_header_but_z(),
            None,
            0x12
        ));
        // An identifier that is one flag of the header leaves the rest to the entry.
        let ext_id = TlvEntryId {
            carrier: Some("header".to_string()),
            name: "ext_id".to_string(),
            except: Vec::new(),
        };
        assert!(!named_entry_is_bare(&ext_entry(), &ext_id, Some("Z"), 0x2));
    }
}
