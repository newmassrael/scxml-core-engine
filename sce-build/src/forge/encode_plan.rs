// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The encode plan of a codec (docs/adr/0081 §1): what every backend's encode
//! of the codec shares, decided once, with none of any backend's spelling.
//!
//! The plan is built from the model, its roles ([`codec_roles`]) and its
//! totality ([`codec_totality`]). A backend is a printer of the plan
//! (docs/adr/0081 §2): it spells what the plan holds and decides none of it.
//! This module therefore names no type of a target language, and imports no
//! generator context that spells one.
//!
//! The plan holds, so far:
//!
//! - the interface: the elements a value presents, each with its abstract type,
//!   the refinement its type carries (docs/adr/0065 §6 R1, R2, R8), and whether
//!   it may be absent (docs/adr/0058 §1);
//! - the arms of the codec's variant;
//! - the derivations: each derived element and how the encode computes it
//!   ([`Derive`]), a number by what it measures and how it goes into the
//!   element that holds it, and a fixed value by the declaration alone
//!   (docs/adr/0100 §3);
//! - of a CBOR map, the tree over the type of each entry ([`CborShape`]) and
//!   every order its maps are written in (docs/adr/0101, section 5.1).

use crate::forge::bit_layout::{self, Piece, Slot};
use crate::forge::codec_constraints::{
    body_uses, flag_bits, held_values, DispatchBits, TagPartition, UseSite, ValueRule,
};
use crate::forge::codec_end::{self, EndCheck, EndStep};
use crate::forge::codec_roles::{
    self, BindSite, CodecRoles, Derivation, ElementId, GateGroup, InputValue, Role,
};
use crate::forge::codec_totality::{self, Imports as _, RefusalKind, Totality};
use crate::forge::import_context::ImportContext;

use crate::forge::model::{
    BitSize, CborEntry, CodecEncoding, CodecField, CodecModel, ContentLineEntry, ContentLineModel,
    FlagBindSource, FlagDef, FlagInput, PresentIfAtom, PresentIfPredicate, PresentIfScope, SceType,
    TlvTerminateStrategy, ValueRange,
};
use crate::forge::value_type::{DecimalType, TypeEnv, ValueType};
use std::collections::BTreeMap;

/// The encode plan of a codec, by the encoding it declares (docs/adr/0081 §1):
/// each encoding derives and writes by rules of its own, and a printer prints
/// the one the codec has.
pub enum CodecPlan<'m> {
    /// Fields at byte and bit positions, or streamed in turn. The largest plan,
    /// held apart so that the others are not its size.
    Positional(Box<EncodePlan<'m>>),
    /// One CBOR map.
    Cbor(CborPlan<'m>),
    /// One component of content lines.
    ContentLine(ContentLinePlan<'m>),
    /// A text read and printed by a grammar (docs/adr/0163): its plan is the
    /// grammar's own ([`crate::forge::grammar::plan`]), and what is shared here
    /// is where its printer refuses a value (D4).
    Grammar(Totality),
}

impl<'m> CodecPlan<'m> {
    /// The plan of the codec `model`, given what its imports are.
    pub fn of(model: &'m CodecModel, imports: &[ImportContext]) -> Self {
        match model.encoding {
            CodecEncoding::Positional => {
                CodecPlan::Positional(Box::new(EncodePlan::of(model, imports)))
            }
            CodecEncoding::Cbor => CodecPlan::Cbor(CborPlan::of(model, imports)),
            CodecEncoding::ContentLine => CodecPlan::ContentLine(ContentLinePlan::of(model)),
            CodecEncoding::Grammar => CodecPlan::Grammar(codec_totality::analyse(
                model,
                &mut codec_totality::Resolved(imports),
            )),
        }
    }

    /// Where the encode can refuse a value.
    pub fn totality(&self) -> &Totality {
        match self {
            CodecPlan::Positional(plan) => &plan.totality,
            CodecPlan::Cbor(plan) => &plan.totality,
            CodecPlan::ContentLine(plan) => &plan.totality,
            CodecPlan::Grammar(totality) => totality,
        }
    }
}

/// The encode plan of one positional codec.
pub struct EncodePlan<'m> {
    /// The codec the plan is of.
    pub model: &'m CodecModel,
    /// What each element of the codec is: presented, or derived and from what.
    pub roles: CodecRoles,
    /// Where the encode can refuse a value, the one statement of it.
    pub totality: Totality,
    /// The elements a value presents by an accessor of its own, in declaration
    /// order. A field a gate group holds is presented by its group
    /// ([`EncodePlan::groups`]).
    pub elements: Vec<Element<'m>>,
    /// The arms of the codec's variant: those it names, in order, then the
    /// default. None where it has no variant.
    pub arms: Vec<Arm<'m>>,
    /// Each derived element and how the encode computes it, in the order of
    /// the roles, each derivation of an element apart.
    pub derivations: Vec<Derived<'m>>,
    /// The flag inputs the encode is handed: those the value does not say
    /// (docs/adr/0065 §6 R4a), in declaration order.
    pub given: Vec<&'m FlagInput>,
    /// The flag inputs the value says, in declaration order.
    pub said: Vec<Said<'m>>,
    /// For each codec the value holds, by its import alias, what the codec is
    /// handed for each flag input it takes and does not say itself, in the
    /// order it declares them.
    pub handed: BTreeMap<String, Vec<Handed<'m>>>,
    /// For each codec the codec imports, by its import alias, the codec's own
    /// name: the name of the document the import reads, which the symbols the
    /// held codec declares are spelled from, where the alias is a name of the
    /// importer alone ([`EncodePlan::codec_name`]).
    pub codec_names: BTreeMap<String, String>,
    /// Each input a held codec says that the parent also hands it from
    /// elsewhere, which the encode holds the codec to before it writes
    /// (docs/adr/0065 §6 R4a), in the order of the roles.
    pub input_checks: Vec<InputCheck<'m>>,
    /// Each gated field whose presence the encode cannot derive from its gate,
    /// which the encode holds to the gate before it writes, in the order of
    /// the roles.
    pub gate_checks: Vec<&'m CodecField>,
    /// How each chain that declares `entry-id` identifies its entries, by the
    /// chain's id.
    pub entry_ids: BTreeMap<String, EntryId>,
    /// The flags a parent may set in place of the ones the value presents: a
    /// one-bit flag the value presents of a carrier it presents. A chain sets
    /// the flag its entries end on this way, as an entry cannot know where it
    /// stands.
    pub overridable: Vec<(&'m CodecField, &'m FlagDef)>,
    /// Each value the encode holds to what its field carries before it writes a
    /// byte (docs/adr/0100 §6; docs/adr/0095, amendment of 2026-12-25), in the
    /// order of the fields.
    pub value_checks: Vec<ValueCheck<'m>>,
    /// The writes of the encode, in wire order.
    pub program: Vec<Write<'m>>,
    /// The tag of the codec's variant where it is a whole field of its own
    /// (docs/adr/0100 §1.1): the discriminant's mask with the `tag-except`
    /// flags cleared, its domain, the named arms and the tags the default arm
    /// is admitted with, and which flags of the carrier the tag covers. `None`
    /// for a codec with no such variant.
    pub tag: Option<TagPartition>,
    /// Each dispatch at an arm or at the `<sce:default>` arm of the codec's
    /// variant (docs/adr/0100 §1.2), in the order of the arms: the flag its
    /// import's `<sce:variant-dispatch>` names and how the encode comes by its
    /// bits. A dispatch at an embed is a [`Derive::ParentTag`] as it always was.
    pub arm_dispatches: Vec<ArmDispatch<'m>>,
    /// Each element whose value may read to the end of the frame where another
    /// read follows it, which the encode holds to reading to no end there
    /// before it writes a byte ([`codec_end::end_checks`], docs/adr/0102,
    /// amendment of 2026-12-22): a list's or a chain's entries but its last,
    /// and the element itself where a read follows it.
    pub end_checks: Vec<EndCheck<'m>>,
    /// The test that a value of the codec reads to the end of its frame, from
    /// its last read back ([`codec_end::last_reads`]), which a codec that
    /// holds it asks; empty where no value of it does.
    pub last_reads: Vec<EndStep<'m>>,
}

/// A dispatch at an arm or at the `<sce:default>` arm of the codec's variant
/// (docs/adr/0100 §1.2): the body of the arm is a variant whose tag its caller
/// supplies, and the caller supplies the bits of `flag` of `carrier`.
pub struct ArmDispatch<'m> {
    /// The arm, or the default arm.
    pub site: UseSite,
    /// The import alias of the arm's codec, the dispatched body.
    pub codec: String,
    /// The carrier the dispatched flag is a flag of.
    pub carrier: &'m CodecField,
    /// The dispatched flag; the decode hands the body `(carrier >> bit) & mask`.
    pub flag: &'m FlagDef,
    /// How the encode comes by the flag's bits: derived from the arm the body
    /// holds where the flag lies outside the tag ([`DispatchBits::Derived`]),
    /// the arm's own tag where it lies inside a known arm's tag
    /// ([`DispatchBits::Known`], the body's arm known at build), or the tag
    /// the default arm holds ([`DispatchBits::Held`], the value the pair of the
    /// tag and the body, the body's arm held to the one the tag's bits name).
    pub bits: DispatchBits,
    /// Each arm of the body's variant and its tag masked to the flag's width,
    /// what a derived flag takes from the arm the body holds. An arm of a body
    /// whose tag its caller supplies has no bit past the flag's, which the
    /// validator refuses, so its masked tag is its whole one: what names it
    /// where the bits are the tag's. Only a body that reads a tag of its own,
    /// beside a derived flag, has an arm the mask takes bits from.
    pub arms: Vec<TagArm>,
    /// Whether the body's variant has a `<sce:default>` arm, which takes the
    /// value no arm names.
    pub catch_all: bool,
    /// The build feature that arm is compiled under (docs/adr/0072).
    pub catch_all_feature: Option<String>,
    /// Whether a build of the body crosses an arm (docs/adr/0072, amendment of
    /// 2026-12-15), whose value holds the tag its frame named: the flag's bits
    /// of the arm the body holds, as of any other.
    pub crosses: bool,
    /// Whether the body may hold a tag past the flag's bits
    /// ([`codec_roles::TagPastFlag`]).
    pub past_flag: bool,
}

impl ArmDispatch<'_> {
    /// The bits a derived flag takes of the tag the body holds
    /// ([`held_mask`]).
    pub fn held_mask(&self) -> Option<u64> {
        held_mask(flag_bits(0, self.flag.width), self.past_flag)
    }

    /// The arm of the body a tag's bits `value` choose: its import alias, or
    /// `None` where no arm names it and the body's `<sce:default>` takes it.
    pub fn body_arm(&self, value: u64) -> Option<&str> {
        self.arms
            .iter()
            .find(|arm| arm.tag == value)
            .map(|arm| arm.codec.as_str())
    }
}

/// One write of the encode.
pub enum Write<'m> {
    /// A whole fixed field of a positional layout that shares none of its
    /// bytes, written as one value of its bytes in its byte order
    /// (docs/adr/0095 §2).
    Whole(&'m CodecField),
    /// Byte `at` of a positional layout: the or of the piece of each fixed
    /// field with bits in it, zero where no field has (docs/adr/0095 §2).
    Byte {
        /// The byte of the frame.
        at: u32,
        /// Each field with bits in the byte, and its piece, in declaration
        /// order.
        pieces: Vec<(&'m CodecField, Piece)>,
    },
    /// A variable-length field of a positional layout, after zeros up to its
    /// byte offset where the layout aligns its fields (`pad`).
    Tail {
        /// The field.
        field: &'m CodecField,
        /// Whether zeros fill the frame up to the field's offset first.
        pad: bool,
    },
    /// A field of a streamed layout, in turn.
    Streamed {
        /// The field.
        field: &'m CodecField,
        /// When it is written.
        guard: Guard,
        /// How a list or a chain is walked; `None` for any other field.
        list: Option<ListWrite>,
    },
    /// The body of the arm of the variant the value holds.
    Variant,
}

/// When a field of a streamed layout is written.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Guard {
    /// Always.
    Always,
    /// Where the value holds it: it is gated, or read from the arm of a group
    /// (a chain of memberships, docs/adr/0065 §6 R6a, or a list whose count
    /// another shares, R5), and presented.
    Present,
    /// Where its gate holds: it is gated and derived whole, as the gate flag
    /// the encode derived says.
    Gate,
}

/// When `program` writes the field `id`, or `None` where it does not: the whole
/// encode, or the writes before a variant's body that a printer prints apart.
/// A field of a positional layout is written in every frame.
pub fn written_when(program: &[Write<'_>], id: &str) -> Option<Guard> {
    program.iter().find_map(|write| match write {
        Write::Whole(field) | Write::Tail { field, .. } => {
            (field.id == id).then_some(Guard::Always)
        }
        Write::Byte { pieces, .. } => pieces
            .iter()
            .any(|(field, _)| field.id == id)
            .then_some(Guard::Always),
        Write::Streamed { field, guard, .. } => (field.id == id).then_some(*guard),
        Write::Variant => None,
    })
}

/// A value the encode holds to what its field carries before it writes a byte
/// ([`crate::forge::codec_constraints::held_values`]): a number to a range, by
/// what the document states and by the bits of the field, or a byte string to
/// one with a byte that is not zero.
pub struct ValueCheck<'m> {
    /// The field, whose value the source says: it presents it, or states it
    /// where what the field measures is absent.
    pub field: &'m CodecField,
    /// What the value is held to.
    pub rule: ValueRule,
    /// The integer a range is of: the field's type, or the carrier of its enum.
    /// `None` for a byte string.
    pub number: Option<SceType>,
    /// Whether the bits of the field state an end of the range, and not the
    /// document alone.
    pub by_bits: bool,
    /// When the field is written, the value held to the rule there alone.
    pub guard: Guard,
}

impl ValueCheck<'_> {
    /// The refusal of a value outside the rule.
    pub fn kind(&self) -> RefusalKind {
        match self.rule {
            ValueRule::Range(_) => RefusalKind::ValueOutOfRange,
            ValueRule::NonZero => RefusalKind::BytesAllZero,
        }
    }

    /// The range a number is held to and the integer it is of, or `None` for
    /// the rule of a byte string.
    pub fn range(&self) -> Option<(&ValueRange, &SceType)> {
        match (&self.rule, &self.number) {
            (ValueRule::Range(range), Some(number)) => Some((range, number)),
            (ValueRule::Range(_), None) | (ValueRule::NonZero, _) => None,
        }
    }
}

/// The values the encode of `model` holds to what their fields carry: each
/// [`held_values`] names whose refusal the totality analysis does, as an
/// encode refuses only what a value says.
fn value_checks<'m>(
    model: &'m CodecModel,
    totality: &Totality,
    program: &[Write<'m>],
    imports: &[ImportContext],
) -> Vec<ValueCheck<'m>> {
    let scope = &mut codec_totality::Resolved(imports);
    held_values(model, &mut |alias| {
        scope.type_scope().enums.get(alias).cloned()
    })
    .into_iter()
    .filter_map(|held| {
        let field = model.fields.iter().find(|f| f.id == held.field)?;
        let check = ValueCheck {
            field,
            rule: held.rule,
            number: held.number,
            by_bits: held.by_bits,
            guard: written_when(program, &field.id)?,
        };
        totality.refuses(check.kind(), &field.id).then_some(check)
    })
    .collect()
}

/// How the encode walks a list or a chain as it writes it.
pub struct ListWrite {
    /// The inputs the entry codec is handed from the entry before: for each,
    /// the input and the kind of entry that sets it (0 for the first entry).
    pub previous: Vec<(String, u64)>,
    /// Where a group holds the chain's membership of a bare entry (docs/adr/0065
    /// §6 R6b), the kind of the named entry, which is written from the kind's
    /// key and whose identifier is that kind.
    pub slots: Option<u64>,
    /// Where the chain ends on its entries' flag, the entry codec's carrier and
    /// flag, set on every entry but the last.
    pub ends: Option<(String, String)>,
    /// Whether the list is held to its law and walked through it, which holds
    /// each entry to the law again (docs/adr/0065 §6 R8).
    pub lawful: bool,
}

/// An input a held codec says, held to what the parent hands it from
/// elsewhere: a value whose codec says otherwise has no frame, and the encode
/// refuses it with [`RefusalKind::PresentIfMismatch`] at [`InputCheck::at`].
pub struct InputCheck<'m> {
    /// The import alias of the held codec.
    pub codec: String,
    /// Its input.
    pub input: String,
    /// Whether the codec says the input in some of its values only, and a
    /// value that says nothing of it disagrees with nothing (§6 R4e).
    pub partly: bool,
    /// The element the refusal names: the field, or the alias of an arm's
    /// codec.
    pub at: String,
    /// Where the parent holds the codec.
    pub site: CheckSite<'m>,
    /// What the parent hands it.
    pub against: Against<'m>,
}

/// Where a parent holds a codec whose input it checks.
pub enum CheckSite<'m> {
    /// Every entry of the list `list`.
    List {
        /// The list.
        list: &'m CodecField,
    },
    /// The embedded body `body`.
    Embed {
        /// The body.
        body: &'m CodecField,
    },
    /// The arms of the variant whose codec it is, by their places among
    /// [`EncodePlan::arms`].
    Arm {
        /// The arms.
        arms: Vec<usize>,
    },
}

/// What a parent hands a held codec for an input it checks.
pub enum Against<'m> {
    /// The bit `bit` of the carrier `carrier`, as the encode writes it.
    Carrier {
        /// The carrier.
        carrier: &'m CodecField,
        /// The bit.
        bit: u32,
    },
    /// The parent's own flag input `name`.
    Input {
        /// The input.
        name: String,
    },
    /// Whether the entry before, in the chain [`CheckSite::List`] names, is of
    /// the kind `id` (false for the first entry).
    PreviousEntry {
        /// The kind.
        id: u64,
    },
}

/// How a chain identifies an entry, read off the entry's source as a `u64`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum EntryId {
    /// The bits `mask` at `bit` of the entry's carrier `carrier`.
    Flag {
        /// The entry codec's carrier.
        carrier: String,
        /// The lowest bit.
        bit: u32,
        /// The bits, below the lowest.
        mask: u64,
    },
    /// The entry's field `field`, less the flags `mask` leaves out
    /// (`entry-id-except`).
    Whole {
        /// The entry codec's field.
        field: String,
        /// The bits kept, where some are left out.
        mask: Option<u64>,
    },
}

/// One clause of a gate, the clauses of a gate joined by "or".
pub enum Clause<'m> {
    /// The bit `bit` of the carrier `carrier` is set (clear where `negate`).
    Flag {
        /// The carrier.
        carrier: &'m CodecField,
        /// The bit.
        bit: u32,
        /// Whether the clause holds where the bit is clear.
        negate: bool,
    },
    /// The flag input `name` is set (clear where `negate`).
    Input {
        /// The input.
        name: String,
        /// Whether the clause holds where the input is clear.
        negate: bool,
    },
    /// The chain `chain` holds an entry of the kind `id` (none where `negate`).
    Member {
        /// The chain.
        chain: &'m CodecField,
        /// The kind.
        id: u64,
        /// Whether the clause holds where the chain holds none.
        negate: bool,
        /// Where a group holds the chain's memberships (docs/adr/0065 §6 R6),
        /// the group, by its place among [`EncodePlan::groups`], and the member
        /// of it this kind is, where it is one: the clause is then what the arm
        /// the value holds says.
        held: Option<(usize, Option<usize>)>,
    },
}

/// A flag input the value says (docs/adr/0065 §6 R4a).
pub struct Said<'m> {
    /// The input.
    pub input: &'m FlagInput,
    /// Whether a gate or a check of the codec reads it, so that the encode
    /// computes it before them.
    pub read: bool,
}

/// What a held codec is handed for one of its flag inputs.
pub struct Handed<'m> {
    /// The input of the held codec.
    pub input: String,
    /// What the parent hands it, or `None` where the parent binds nothing to it
    /// and a caller that writes the codec supplies it itself (a chain hands each
    /// entry what the entry before it was).
    pub from: Option<HandedFrom<'m>>,
}

/// What a parent hands a held codec for a flag input.
pub enum HandedFrom<'m> {
    /// The bits `width` wide at `bit` of the carrier `carrier`, as the encode
    /// writes it.
    Carrier {
        /// The carrier.
        carrier: &'m CodecField,
        /// The lowest bit.
        bit: u32,
        /// How many bits.
        width: u32,
    },
    /// The parent's own flag input `name`, passed on.
    Input {
        /// The parent's input.
        name: String,
    },
}

/// A derived element and one derivation of it.
pub struct Derived<'m> {
    /// The element.
    pub element: ElementId,
    /// How the encode computes it.
    pub by: Derive<'m>,
}

/// How the encode computes a derived element.
pub enum Derive<'m> {
    /// A number: a length, a count or an encoded length, or a flag bound to an
    /// input the codecs the value holds say (docs/adr/0065 §6 R4a, R8).
    Number(Number<'m>),
    /// The tag of the arm of the codec's variant the value holds; a default
    /// arm presents the tag it keeps.
    VariantTag,
    /// The bits of a carrier the arm of an embedded variant fills.
    ParentTag(ParentTag<'m>),
    /// A flag set exactly when the fields it gates are present.
    Presence(PresenceFlag<'m>),
    /// A flag of a disjunction that decides a group (docs/adr/0065 §6 R4c):
    /// what the arm of the group the value holds gives it.
    ArmFlag {
        /// The group, by its place among [`EncodePlan::groups`].
        group: usize,
        /// The flag, by its place among the group's gates.
        gate: usize,
    },
    /// The flag a chain's entry is closed by, which the chain sets on each
    /// entry as it writes it, and which is no value of this codec's own.
    ChainContinuation,
    /// The one value the document fixes the element to (docs/adr/0100 §3):
    /// the encode writes it, whatever the value holds, and the decode holds a
    /// frame to it. No form of the value has a member of the element.
    Fixed {
        /// The value, which fits the element's width.
        value: u64,
    },
}

/// One arm of the codec's variant.
pub struct Arm<'m> {
    /// The import alias of the arm's codec.
    pub codec: &'m str,
    /// The tag the arm is chosen by, or `None` for the default arm, which
    /// keeps the tag no arm names.
    pub tag: Option<u64>,
    /// The build feature the arm is compiled under (docs/adr/0072).
    pub feature: Option<&'m str>,
    /// Whether a build without the feature crosses the arm (docs/adr/0072,
    /// amendment of 2026-12-15): reads past its body by its framing and holds
    /// the tag and the bytes, which the encode writes as they are.
    pub crosses: bool,
    /// Whether a value made by default holds this arm: the arm marked
    /// `default="true"`, else the first arm the variant names, else the
    /// default arm. Exactly one arm of a variant is it.
    pub by_default: bool,
    /// The import alias of the codec the arm holds, where it is not `codec`:
    /// a known arm whose body's tag is chosen by bits inside the variant's own
    /// tag (`DispatchBits::Known`, docs/adr/0100 §1.2) holds the one arm of
    /// the body those bits name, the codec the importer imports beside its
    /// own imports for it. `None` where the arm holds `codec`.
    pub inner: Option<String>,
}

impl Arm<'_> {
    /// The import alias of the codec the arm holds: [`Self::inner`], else
    /// [`Self::codec`].
    pub fn held(&self) -> &str {
        self.inner.as_deref().unwrap_or(self.codec)
    }
}

/// The bits of the carrier `carrier` that the arms of embedded variants fill,
/// each body's arm masked to the bits: the terms are joined bit by bit.
pub struct ParentTag<'m> {
    /// The carrier.
    pub carrier: &'m CodecField,
    /// One for each embedded body whose arm fills the bits.
    pub terms: Vec<TagTerm<'m>>,
}

/// The bits the arm of the embedded body `body` fills: the tag of each arm,
/// masked to the bits, and nothing where a gated body is absent.
pub struct TagTerm<'m> {
    /// The embedded body.
    pub body: &'m CodecField,
    /// The import alias of its codec.
    pub codec: String,
    /// The bits the tag is masked to.
    pub mask: u64,
    /// Each arm of the body's variant and its masked tag.
    pub arms: Vec<TagArm>,
    /// Whether the body's variant has a default arm, which fills the bits with
    /// the tag it keeps, masked.
    pub catch_all: bool,
    /// The build feature the default arm is compiled under (docs/adr/0072).
    pub catch_all_feature: Option<String>,
    /// Whether a build of the body crosses an arm (docs/adr/0072, amendment of
    /// 2026-12-15), which fills the bits with the tag it holds, masked.
    pub crosses: bool,
    /// Whether the body may hold a tag past the bits
    /// ([`codec_roles::TagPastFlag`]).
    pub past_flag: bool,
}

impl TagTerm<'_> {
    /// The bits taken of the tag the body holds ([`held_mask`]).
    pub fn held_mask(&self) -> Option<u64> {
        held_mask(self.mask, self.past_flag)
    }
}

/// The bits `mask` a flag takes of the tag a body's arm holds, or `None` where
/// that tag goes whole into the number the encode tests: where it may be past
/// the flag, the encode refuses it at the flag
/// ([`RefusalKind::LengthOutOfRange`]), and a mask would hide what it is
/// refused for and write it as another arm's tag (docs/adr/0100 §1.2).
fn held_mask(mask: u64, past_flag: bool) -> Option<u64> {
    (!past_flag).then_some(mask)
}

/// One arm of an embedded variant and the bits it fills.
pub struct TagArm {
    /// The import alias the embedded codec names the arm's body by.
    pub codec: String,
    /// The arm's tag, masked to the bits.
    pub tag: u64,
    /// The build feature the arm is compiled under (docs/adr/0072).
    pub feature: Option<String>,
}

/// A flag set exactly when the fields it gates are present (or absent, for a
/// field gated on the flag's clear state). Fields that disagree have no frame,
/// and the encode refuses them with [`RefusalKind::InconsistentSource`], unless
/// one group holds them all and they cannot disagree.
pub struct PresenceFlag<'m> {
    /// Each gated field, and whether it is present when the flag is clear.
    pub of: Vec<(&'m CodecField, bool)>,
    /// Whether one group holds every field, so the first says the flag.
    pub together: bool,
}

/// A derived number (docs/adr/0058 §1): what it measures, and how it goes into
/// the element that holds it.
///
/// The number is what is measured. Every measure that is there says the same
/// number, or no frame says them all, and the encode refuses the value with
/// [`RefusalKind::InconsistentSource`]. A measure always there fixes the number;
/// where every measure may be absent, the number is the first one there, and
/// [`NumberInto`] says what the element holds when none is.
pub struct Number<'m> {
    /// What it measures, in the order the declarations name it.
    pub measures: Vec<Measure<'m>>,
    /// Where the number goes.
    pub into: NumberInto<'m>,
}

impl Number<'_> {
    /// Whether some measure is always there, which then fixes the number.
    pub fn fixed(&self) -> bool {
        self.measures.iter().any(|m| !m.gated)
    }

    /// Whether every measure may be absent, and one is there at times: the
    /// number is then the first one there, and there may be none.
    pub fn free(&self) -> bool {
        !self.fixed() && !self.measures.is_empty()
    }
}

/// One thing a derived number measures.
pub struct Measure<'m> {
    /// What it is.
    pub of: Measured<'m>,
    /// Whether it may be absent, and the number is then not its.
    pub gated: bool,
    /// The place of the declaration that names it among those of the
    /// derivation, which a printer may name what it computes by.
    pub at: usize,
}

/// What a derived number measures.
pub enum Measured<'m> {
    /// How many bytes the bytes or text `field` holds, less what its
    /// `sce:length-arith` adds (`offset`).
    Bytes {
        /// The bytes or text.
        field: &'m CodecField,
        /// How the wire's number differs from the count of bytes.
        offset: Offset,
    },
    /// How many entries the list `list` holds.
    Entries {
        /// The list.
        list: &'m CodecField,
    },
    /// How many bytes the embedded body `body` encodes to, the codec imported
    /// as `codec`. A body a gate leaves out has no frame to measure, so the
    /// measure is there only where the body is, as a gated field's length is
    /// (docs/adr/0058 §1).
    Encoded {
        /// The embedded body.
        body: &'m CodecField,
        /// The import alias of its codec.
        codec: &'m str,
        /// Whether the body's encode can refuse a value, whose refusal the
        /// count then passes on.
        refuses: bool,
    },
    /// The input `input` the embedded body `body` says, of the codec imported
    /// as `codec` (docs/adr/0065 §6 R4a): 0 or 1.
    Says {
        /// The embedded body.
        body: &'m CodecField,
        /// The import alias of its codec.
        codec: String,
        /// The input.
        input: String,
    },
    /// The value of the input `input` the list `list` hands every entry and
    /// holds them to by its law: the list's start (docs/adr/0065 §6 R8).
    Start {
        /// The list.
        list: &'m CodecField,
        /// The input.
        input: String,
    },
    /// The input the arm of the variant the value holds says, where it holds
    /// one of `arms` (docs/adr/0065 §6 R4a). The measure is always there when
    /// every arm says it.
    ArmSays {
        /// Each arm that says it, in the order the declarations name them.
        arms: Vec<ArmInput>,
    },
}

/// An arm of the codec's variant and the input of its codec it says.
pub struct ArmInput {
    /// The arm, by its place among [`EncodePlan::arms`].
    pub arm: usize,
    /// The import alias of the arm's codec.
    pub codec: String,
    /// The input.
    pub input: String,
}

/// How the wire's length differs from the count of bytes it measures: the wire
/// holds `count - arith` (`sce:length-arith`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Offset {
    /// The wire holds the count.
    None,
    /// The wire holds the count less `by`. Where the content's type holds at
    /// least `by` bytes (`held`, docs/adr/0077 §3) that is never negative;
    /// otherwise a count below `by` is refused with
    /// [`RefusalKind::LengthOutOfRange`] at the content.
    Less {
        /// What is taken off.
        by: u32,
        /// Whether the content's type holds at least `by` bytes.
        held: bool,
    },
    /// The wire holds the count plus `by`.
    More {
        /// What is added.
        by: u32,
    },
}

/// Where a derived number goes.
pub enum NumberInto<'m> {
    /// Into the field `field`.
    Field {
        /// The field.
        field: &'m CodecField,
        /// How the number becomes a value of the field's type.
        narrow: Narrow,
        /// What the field holds where nothing it measures is there.
        absent: Absent,
    },
    /// Into a flag of a carrier, which keeps the bits the value presents where
    /// the number is free ([`Number::free`]) and nothing it measures is there.
    Flag,
}

/// How a derived number becomes a value of the type of the field it goes into
/// (docs/adr/0065 §5).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Narrow {
    /// The number may not fit: one that does not is refused with
    /// [`RefusalKind::LengthOutOfRange`] at the field.
    Checked,
    /// The field is 64 bits wide, which holds every number.
    Widened,
    /// The number's bound fits the field, so nothing is checked.
    Cast,
}

/// What a field that holds a derived number holds where nothing it measures is
/// there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Absent {
    /// Something it measures is always there ([`Number::fixed`]), or it
    /// measures nothing and holds zero.
    Never,
    /// Zero: the field is gated beside its content and written only where
    /// there is content.
    Zero,
    /// What the group that holds the field holds on the side where its content
    /// is not (docs/adr/0065 §6 R4b).
    Group,
    /// What the value states (docs/adr/0058 §1, [`Presence::Stated`]). A value
    /// that states it where there is content must state the derived number.
    Stated,
}

/// One element a value presents by an accessor of its own.
pub struct Element<'m> {
    /// The field it is.
    pub field: &'m CodecField,
    /// What it holds where it is present.
    pub value: Value<'m>,
    /// Whether it may be absent.
    pub presence: Presence,
}

/// What an element holds where it is present: its abstract type, with the
/// refinement the type carries.
pub enum Value<'m> {
    /// An integer, a flag set or an enum, by its declared type.
    Scalar(&'m SceType),
    /// Bytes, held to their bound (docs/adr/0077 §3, docs/adr/0065 §6 R1).
    Bytes(Bound),
    /// Text, held to its bound (docs/adr/0077 §3, docs/adr/0065 §6 R1).
    Text(Bound),
    /// The body of the codec imported as `codec`, embedded in place.
    Body {
        /// The import alias of the codec.
        codec: &'m str,
    },
    /// A list or a chain of entries of the codec imported as `codec`, held to
    /// its bound (docs/adr/0065 §6 R2, R7) and to its law (§6 R8).
    List {
        /// The import alias of the entries' codec.
        codec: &'m str,
        /// How many entries it holds.
        bound: Bound,
        /// The law its entries follow; empty where they say no input the list
        /// hands them.
        law: Law,
    },
}

/// Whether an element may be absent (docs/adr/0058 §1).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Presence {
    /// It is always there.
    Always,
    /// A gate decides it (`sce:present-if`).
    Gated,
    /// A length or count of gated content, stated by the value only while all
    /// the content it measures is absent and derived the rest of the time.
    Stated,
}

impl Presence {
    /// Whether an accessor of the element answers `None` at times.
    pub fn optional(self) -> bool {
        !matches!(self, Presence::Always)
    }
}

/// How many bytes, characters or entries an element holds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Bound {
    /// The fewest.
    pub least: u64,
    /// The most, or `None` where the protocol states none (docs/adr/0077 §7).
    pub most: Option<u64>,
    /// The limit the build that compiles the tree fixes the most at, where it
    /// does (docs/adr/0222): `most` is then the largest value the build may
    /// give it, and a type that holds the bound names the limit's constant.
    pub late: Option<crate::forge::model::LateLimit>,
}

/// The law the entries of a list follow (docs/adr/0065 §6 R8): an automaton for
/// each input the list hands its entries and they say, run together.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Law {
    /// One automaton for each input, in the order the law holds them.
    pub inputs: Vec<LawInput>,
}

impl Law {
    /// Whether the list has no law: its entries say no input it hands them.
    pub fn is_none(&self) -> bool {
        self.inputs.is_empty()
    }
}

/// The automaton over one input of a list's law.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LawInput {
    /// The input of the entries' codec.
    pub input: String,
    /// How the entries say it.
    pub automaton: Automaton,
}

/// How the entries of a list say one input (docs/adr/0065 §6 R8).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Automaton {
    /// Every entry says the one value the list hands all of them, its start.
    Uniform,
    /// Each entry says whether the entry before it is of the kind `id`.
    AfterKey {
        /// The identifier of the kind.
        id: u64,
    },
}

impl<'m> EncodePlan<'m> {
    /// The plan of the positional codec `model`, given what its imports are.
    pub fn of(model: &'m CodecModel, imports: &[ImportContext]) -> Self {
        let roles = codec_roles::classify(model, imports);
        let totality = codec_totality::analyse(model, &mut codec_totality::Resolved(imports));
        let elements = model
            .fields
            .iter()
            .filter(|field| presented_alone(model, &roles, field))
            .map(|field| Element {
                field,
                value: value(model, &roles, field),
                presence: presence(model, &roles, field),
            })
            .collect();
        let arms = arms(model);
        let derivations = derivations(model, &roles, &totality, &arms, imports);
        let given = model
            .flag_inputs
            .iter()
            .filter(|input| !roles.says_input(&input.name))
            .collect();
        let said = model
            .flag_inputs
            .iter()
            .filter(|input| roles.says_input(&input.name))
            .map(|input| Said {
                input,
                read: input_read(model, &roles, &input.name),
            })
            .collect();
        let handed = handed(model, imports);
        let codec_names = imports
            .iter()
            .filter(|import| import.kind == "codec")
            .map(|import| (import.alias.clone(), import.document_name.clone()))
            .collect();
        let input_checks = input_checks(model, &roles, &arms, imports);
        let gate_checks = roles
            .source_checks()
            .filter_map(|check| model.fields.iter().find(|f| f.id == check.field))
            .filter(|field| field.present_if.is_some())
            .collect();
        let entry_ids = entry_ids(model, imports);
        let overridable = overridable(model, &roles);
        let program = program(model, &roles, imports);
        let value_checks = value_checks(model, &totality, &program, imports);
        let tag = TagPartition::of(model);
        let arm_dispatches = arm_dispatches(model, tag.as_ref(), &roles, imports);
        let end_checks = codec_end::end_checks(model, &mut codec_totality::Resolved(imports));
        let mut last_reads = codec_end::last_reads(model, &mut codec_totality::Resolved(imports));
        // docs/adr/0100 §1.2: a known arm whose body's tag is its own holds the
        // body's one arm that tag names.
        let mut arms = arms;
        for arm in &mut arms {
            arm.inner = known_inner(arm, &arm_dispatches, imports);
        }
        // An arm that holds the one arm of its body its tag names reads to the
        // end where the codec of that arm does, so the arms that may are named
        // by the codec each holds.
        for step in &mut last_reads {
            if let EndStep::Variant { reading } = step {
                *reading = held_reading_to_end(&arms, imports);
            }
        }
        EncodePlan {
            model,
            roles,
            totality,
            elements,
            arms,
            derivations,
            given,
            said,
            handed,
            codec_names,
            input_checks,
            gate_checks,
            entry_ids,
            overridable,
            value_checks,
            program,
            tag,
            arm_dispatches,
            end_checks,
            last_reads,
        }
    }

    /// Whether the encode walks the list `list` as slots: the others in order,
    /// the named entry where the value holds its place (docs/adr/0065 §6 R6a).
    pub fn walks_as_slots(&self, list: &CodecField) -> bool {
        self.program.iter().any(|write| {
            matches!(write, Write::Streamed { field, list: Some(walk), .. }
                if field.id == list.id && walk.slots.is_some())
        })
    }

    /// The name of the codec the codec imports as `alias`
    /// ([`EncodePlan::codec_names`]): what a printer spells a symbol the held
    /// codec declares from, whatever alias the import gives it. An alias no
    /// codec import names has no document behind it and is its own name: a codec
    /// that holds one is refused where the held codec's type is resolved.
    pub fn codec_name<'a>(&'a self, alias: &'a str) -> &'a str {
        self.codec_names.get(alias).map_or(alias, String::as_str)
    }

    /// The codecs the codec imports that a text printed from the plan names
    /// nowhere: each the codec of known arms that each hold one inner arm of
    /// it, chosen by the arm's own tag (docs/adr/0100 §1.2), that no other
    /// arm, no embedded body and no list holds. Go refuses an import its file
    /// does not use, and Rust warns of one, so neither imports them.
    pub fn unheld_imports(&self) -> std::collections::BTreeSet<String> {
        let held_elsewhere = |alias: &str| {
            self.arms.iter().any(|arm| arm.held() == alias)
                || self
                    .model
                    .fields
                    .iter()
                    .any(|field| codec_totality::child_alias(field) == Some(alias))
        };
        self.arms
            .iter()
            .filter(|arm| arm.inner.is_some())
            .map(|arm| arm.codec)
            .filter(|&alias| !held_elsewhere(alias))
            .map(str::to_string)
            .collect()
    }

    /// The gate groups of the codec (docs/adr/0065 §6 R4): each holds the
    /// fields its gates decide, and a value presents them together.
    pub fn groups(&self) -> &[GateGroup] {
        &self.roles.groups
    }

    /// What `field` holds where it is present, whether a value presents it by
    /// an accessor of its own or as a member of a group.
    pub fn value<'f>(&self, field: &'f CodecField) -> Value<'f> {
        value(self.model, &self.roles, field)
    }

    /// Whether `field` may be absent.
    pub fn presence(&self, field: &CodecField) -> Presence {
        presence(self.model, &self.roles, field)
    }

    /// Whether a value presents `field` by an accessor of its own.
    pub fn presents_alone(&self, field: &CodecField) -> bool {
        presented_alone(self.model, &self.roles, field)
    }

    /// The place in [`Self::program`] of the body of the arm the value holds,
    /// where everything written before it is read off the value's fields alone
    /// (docs/adr/0126): the body is the last write and not the first, and
    /// nothing derived, checked or written before it, nor anything an arm is
    /// handed, reads which arm the value holds. A printer whose encode is copied
    /// for each type of value writes those writes once, over the fields, apart
    /// from the body.
    ///
    /// `None` where the codec has no variant, writes nothing before its body or
    /// something after it, or reads the arm before the body: a tag or a flag an
    /// arm says held in a field, a group, an input the value says read by a
    /// gate, a check of an arm, or bits of a carrier an arm is handed.
    pub fn envelope(&self) -> Option<usize> {
        let at = self
            .program
            .iter()
            .position(|write| matches!(write, Write::Variant))?;
        if at == 0 || at + 1 != self.program.len() {
            return None;
        }
        let derives_from_arm = self.derivations.iter().any(|derived| match &derived.by {
            Derive::VariantTag | Derive::ArmFlag { .. } => true,
            Derive::Number(number) => number
                .measures
                .iter()
                .any(|measure| matches!(measure.of, Measured::ArmSays { .. })),
            Derive::ParentTag(_)
            | Derive::Presence(_)
            | Derive::ChainContinuation
            | Derive::Fixed { .. } => false,
        });
        let checks_an_arm = self
            .input_checks
            .iter()
            .any(|check| matches!(check.site, CheckSite::Arm { .. }));
        let hands_an_arm_bits = self.arms.iter().any(|arm| {
            self.handed.get(arm.codec).is_some_and(|handed| {
                handed
                    .iter()
                    .any(|h| matches!(h.from, Some(HandedFrom::Carrier { .. })))
            })
        });
        let reads_arm = derives_from_arm
            || checks_an_arm
            || hands_an_arm_bits
            || !self.roles.groups.is_empty()
            || self.said.iter().any(|said| said.read);
        (!reads_arm).then_some(at)
    }

    /// The clauses of the gate `gate`, a gate of this codec, in the order its
    /// author joined them.
    ///
    /// A formula that is no disjunction of clauses (docs/adr/0100 §1.3) is
    /// read as the atoms it reads, each an unnegated clause, a comparison's
    /// operand among them: what such a gate reads, which a reader of the plan
    /// asks of every gate, and not what it tests. No printer prints one, each
    /// refusing a codec that holds one by name before it prints
    /// (`codec_construct_refusal`).
    ///
    /// # Panics
    ///
    /// Where a clause names a carrier, a flag or a chain the codec does not
    /// hold, which the parser refuses.
    pub fn clauses(&self, gate: &PresentIfPredicate) -> Vec<Clause<'m>> {
        let literals: Vec<(&PresentIfAtom, bool)> = match gate.clauses() {
            Some(clauses) => clauses.iter().map(|p| (p.atom, p.negate)).collect(),
            None => gate.atoms().into_iter().map(|atom| (atom, false)).collect(),
        };
        literals
            .into_iter()
            .map(|(p, negate)| self.clause(p, negate))
            .collect()
    }

    /// The clause that tests `p`, negated where `negate` is.
    fn clause(&self, p: &PresentIfAtom, negate: bool) -> Clause<'m> {
        let field = |id: &str| self.model.fields.iter().find(|f| f.id == id);
        match p.scope {
            PresentIfScope::Chain => {
                let chain = field(&p.field_id).expect("the parser found the chain a gate reads");
                let id = p.entry_id.expect("a chain clause names an identifier");
                let held = self
                    .roles
                    .groups
                    .iter()
                    .position(|g| g.contains(&chain.id))
                    .filter(|&g| self.roles.groups[g].chain() == Some(chain.id.as_str()))
                    .map(|g| {
                        let member = self.roles.groups[g]
                            .members()
                            .find(|(_, key)| *key == id)
                            .map(|(index, _)| index);
                        (g, member)
                    });
                Clause::Member {
                    chain,
                    id,
                    negate,
                    held,
                }
            }
            PresentIfScope::Input => Clause::Input {
                name: p.flag_name.clone(),
                negate,
            },
            PresentIfScope::Local => {
                let carrier =
                    field(&p.field_id).expect("the parser found the carrier a gate reads");
                let def = carrier
                    .flags
                    .iter()
                    .find(|d| d.name == p.flag_name)
                    .expect("the parser found the flag a gate reads");
                Clause::Flag {
                    carrier,
                    bit: def.bit,
                    negate,
                }
            }
        }
    }
}

/// Whether a value presents `field` by an accessor of its own: it is presented
/// or stated, and no group holds it.
fn presented_alone(model: &CodecModel, roles: &CodecRoles, field: &CodecField) -> bool {
    (codec_totality::presented(roles, field) || codec_totality::stated(model, roles, field))
        && roles.group_of(&field.id).is_none()
}

fn presence(model: &CodecModel, roles: &CodecRoles, field: &CodecField) -> Presence {
    if field.present_if.is_some() {
        Presence::Gated
    } else if codec_totality::stated(model, roles, field) {
        Presence::Stated
    } else {
        Presence::Always
    }
}

fn value<'f>(model: &CodecModel, roles: &CodecRoles, field: &'f CodecField) -> Value<'f> {
    if let Some(codec) = codec_totality::child_alias(field) {
        return if field.is_embed() {
            Value::Body { codec }
        } else {
            Value::List {
                codec,
                bound: list_bound(field, &model.fields),
                law: list_law(roles, &field.id),
            }
        };
    }
    match &field.sce_type {
        SceType::Bytes => Value::Bytes(byte_bound(field, &model.fields)),
        SceType::String => Value::Text(byte_bound(field, &model.fields)),
        other => Value::Scalar(other),
    }
}

/// The bound of the `bytes` or `string` field `field` ([`codec_totality::byte_bound`]).
///
/// # Panics
///
/// Where `field` holds no length: a codec's bytes and text are a tail or a
/// length-ref field, which have bounds.
pub fn byte_bound(field: &CodecField, fields: &[CodecField]) -> Bound {
    let bound = codec_totality::byte_bound(field, fields)
        .expect("a codec's byte string or text is a tail or length-ref field, which has bounds");
    Bound {
        least: bound.min,
        most: bound.max,
        late: bound.late,
    }
}

/// The bound of the list `field` ([`codec_totality::list_bound`],
/// [`codec_totality::list_least`]).
pub fn list_bound(field: &CodecField, fields: &[CodecField]) -> Bound {
    Bound {
        least: codec_totality::list_least(field),
        most: codec_totality::list_bound(field, fields),
        late: None,
    }
}

/// Each derived element of `model` and how the encode computes it, in the order
/// of the roles.
fn derivations<'m>(
    model: &'m CodecModel,
    roles: &CodecRoles,
    totality: &Totality,
    arms: &[Arm<'m>],
    imports: &[ImportContext],
) -> Vec<Derived<'m>> {
    let field = |id: &str| model.fields.iter().find(|f| f.id == id);
    // The tag a variant reads off a whole field, no flag left out: the field
    // takes it, and every flag of the field with it.
    let whole_tag = TagPartition::of(model).filter(|tag| !tag.is_masked());
    let mut out = Vec::new();
    for (element, by) in roles.derived() {
        for derivation in by {
            let measured = |measures: Vec<Measure<'m>>| {
                Derive::Number(number(model, roles, totality, element, measures))
            };
            let by = match derivation {
                Derivation::LengthOf { contents } => measured(
                    contents
                        .iter()
                        .enumerate()
                        .filter_map(|(at, content)| {
                            let field = field(&content.field)?;
                            Some(Measure {
                                of: Measured::Bytes {
                                    field,
                                    offset: offset(field, &model.fields, content.arith),
                                },
                                gated: field.present_if.is_some(),
                                at,
                            })
                        })
                        .collect(),
                ),
                // A list held with another is of its count already
                // (docs/adr/0065 §6 R5).
                Derivation::CountOf { lists } => measured(
                    lists
                        .iter()
                        .enumerate()
                        .filter(|(_, list)| !roles.counted_with_another(list))
                        .filter_map(|(at, list)| Some((at, field(list)?)))
                        .map(|(at, list)| Measure {
                            of: Measured::Entries { list },
                            gated: list.present_if.is_some(),
                            at,
                        })
                        .collect(),
                ),
                Derivation::EncodedLengthOf { bodies } => measured(
                    bodies
                        .iter()
                        .enumerate()
                        .filter_map(|(at, body)| Some((at, field(body)?)))
                        .map(|(at, body)| {
                            let codec = codec_totality::child_alias(body)
                                .expect("a body whose length is derived holds a codec");
                            Measure {
                                of: Measured::Encoded {
                                    body,
                                    codec,
                                    refuses: imports.iter().any(|i| {
                                        i.alias == codec
                                            && i.kind == "codec"
                                            && i.codec_source_can_refuse
                                    }),
                                },
                                gated: body.present_if.is_some(),
                                at,
                            }
                        })
                        .collect(),
                ),
                Derivation::BoundInput { binders } => measured(bound_input(model, binders, arms)),
                Derivation::VariantTag { .. } => match (element, &whole_tag) {
                    (ElementId::Flag { field, .. }, Some(tag)) if *field == tag.field => continue,
                    _ => Derive::VariantTag,
                },
                Derivation::ParentTag { .. } => match parent_tag(model, roles, imports, element) {
                    Some(tag) => Derive::ParentTag(tag),
                    // A carrier the codec does not hold has no bits to fill.
                    None => continue,
                },
                Derivation::PresenceOf { gated } => Derive::Presence(PresenceFlag {
                    of: gated
                        .iter()
                        .filter_map(|g| Some((field(&g.field)?, g.when_clear)))
                        .collect(),
                    // Fields one group holds are present together
                    // (docs/adr/0065 §6 R4b).
                    together: gated
                        .first()
                        .and_then(|g| roles.group_of(&g.field))
                        .is_some_and(|group| gated.iter().all(|g| group.contains(&g.field))),
                }),
                Derivation::ArmOf { gates } => arm_flag(roles, element, gates),
                Derivation::ChainContinuation { .. } => Derive::ChainContinuation,
                Derivation::Fixed { value } => Derive::Fixed { value: *value },
            };
            out.push(Derived {
                element: element.clone(),
                by,
            });
        }
    }
    out
}

/// What a flag bound to an input of the codecs the value holds measures
/// (docs/adr/0065 §6 R4a, R8): the input each embedded body says, the start of
/// each list that hands it to its entries, and the input the arm the value
/// holds says, where one that binds it is held.
fn bound_input<'m>(
    model: &'m CodecModel,
    binders: &[codec_roles::Binder],
    arms: &[Arm<'m>],
) -> Vec<Measure<'m>> {
    let site = |id: &str| {
        model
            .fields
            .iter()
            .find(|f| f.id == id)
            .expect("a bind site is a field of the codec")
    };
    let mut measures = Vec::new();
    let mut said = Vec::new();
    for (at, binder) in binders.iter().enumerate() {
        match &binder.site {
            BindSite::Embed { field } => {
                let body = site(field);
                measures.push(Measure {
                    of: Measured::Says {
                        body,
                        codec: binder.alias.clone(),
                        input: binder.input.clone(),
                    },
                    gated: body.present_if.is_some(),
                    at,
                });
            }
            BindSite::Arm => {
                for (arm, _) in arms
                    .iter()
                    .enumerate()
                    .filter(|(_, arm)| arm.codec == binder.alias)
                {
                    said.push(ArmInput {
                        arm,
                        codec: binder.alias.clone(),
                        input: binder.input.clone(),
                    });
                }
            }
            BindSite::List { field } => {
                let list = site(field);
                measures.push(Measure {
                    of: Measured::Start {
                        list,
                        input: binder.input.clone(),
                    },
                    gated: list.present_if.is_some(),
                    at,
                });
            }
        }
    }
    // The arms are one measure, there when the value holds one that says it:
    // always, where every arm does.
    if !said.is_empty() {
        let every = said.len() == arms.len();
        measures.push(Measure {
            of: Measured::ArmSays { arms: said },
            gated: !every,
            at: binders.len(),
        });
    }
    measures
}

/// Each dispatch at an arm or at the default arm of `model`'s variant
/// ([`EncodePlan::arm_dispatches`]), read from every use of an import
/// ([`body_uses`]) and the tag's partition ([`TagPartition::dispatch_bits`]).
/// A use whose carrier or flag does not resolve was refused by the validator
/// first, and has none.
fn arm_dispatches<'m>(
    model: &'m CodecModel,
    tag: Option<&TagPartition>,
    roles: &CodecRoles,
    imports: &[ImportContext],
) -> Vec<ArmDispatch<'m>> {
    let uses = body_uses(model, &|alias| {
        imports
            .iter()
            .find(|i| i.alias == alias)
            .and_then(|i| i.embed_dispatch.as_ref())
            .map(|d| d.flag_source.clone())
    });
    uses.into_iter()
        .filter(|u| u.site.is_arm())
        .filter_map(|u| {
            let (carrier_name, flag_name) = u.dispatch?;
            let import = imports.iter().find(|i| i.alias == u.alias)?;
            let carrier = model.fields.iter().find(|f| f.id == carrier_name)?;
            let flag = carrier.flags.iter().find(|f| f.name == flag_name)?;
            let bits = tag
                .and_then(|t| t.dispatch_bits(&u.site, &carrier_name, flag))
                .unwrap_or(DispatchBits::Derived);
            let mask = crate::forge::codec_constraints::flag_bits(0, flag.width);
            let arms = import
                .codec_variant_arms_for_inversion
                .iter()
                .flatten()
                .map(|arm| TagArm {
                    codec: arm.body_alias.clone(),
                    tag: arm.value & mask,
                    feature: arm.feature.clone(),
                })
                .collect();
            Some(ArmDispatch {
                past_flag: past_flag(roles, &u.site),
                site: u.site,
                codec: u.alias,
                carrier,
                flag,
                bits,
                arms,
                catch_all: import.codec_variant_has_catch_all,
                catch_all_feature: import.codec_variant_catch_all_feature.clone(),
                crosses: import.codec_variant_crosses,
            })
        })
        .collect()
}

/// The import alias of the codec the known arm `arm` holds where a dispatch at
/// it lies inside the variant's tag (`DispatchBits::Known`, docs/adr/0100
/// §1.2): the arm of its body the tag's bits name, the body's default arm where
/// none does, by the document of its body
/// ([`crate::forge::import_context::ImportContext::codec_arm_documents`]), found among `imports` by that
/// document. `None` for every other arm, and where the importer does not hold
/// that codec, which then refuses the document as the validator does.
fn known_inner(
    arm: &Arm<'_>,
    dispatches: &[ArmDispatch<'_>],
    imports: &[ImportContext],
) -> Option<String> {
    let tag = arm.tag?;
    let dispatch = dispatches.iter().find(|d| d.site == UseSite::Arm { tag })?;
    let DispatchBits::Known { value } = &dispatch.bits else {
        return None;
    };
    let body = imports.iter().find(|i| i.alias == arm.codec)?;
    let documents = &body.codec_arm_documents;
    let document = documents
        .iter()
        .find(|d| d.value == Some(*value))
        .or_else(|| documents.iter().find(|d| d.value.is_none()))?;
    imports
        .iter()
        .find(|i| i.document_name == document.document_name)
        .map(|i| i.alias.clone())
}

/// Whether the body held at `site` may hold a tag past the bits of the flag its
/// arm fills ([`codec_roles::TagPastFlag`]): never where the flag is the tag's
/// own, inside it, which the roles hold no such body of.
fn past_flag(roles: &CodecRoles, site: &UseSite) -> bool {
    roles.tags_past_flag.iter().any(|tag| tag.site == *site)
}

/// The bits of the carrier flag `element` that the arms of embedded variants
/// fill, or `None` where the codec holds no such carrier.
fn parent_tag<'m>(
    model: &'m CodecModel,
    roles: &CodecRoles,
    imports: &[ImportContext],
    element: &ElementId,
) -> Option<ParentTag<'m>> {
    let ElementId::Flag { field, flag } = element else {
        unreachable!("a parent tag fills a flag of a carrier");
    };
    let carrier = model.fields.iter().find(|f| &f.id == field)?;
    let terms = crate::forge::parent_tag::collect_parent_tag_derivations(model, imports)
        .into_iter()
        .filter(|d| &d.carrier_field_id == field && &d.carrier_flag == flag)
        .filter_map(|d| {
            let import = imports.iter().find(|i| i.alias == d.embed_alias)?;
            // A dispatch at an arm of the codec's own variant has no embedded
            // body to read the arm from; it is the plan's `arm_dispatches`.
            let crate::forge::codec_constraints::UseSite::Embed { field, .. } = &d.site else {
                return None;
            };
            let body = model.fields.iter().find(|f| &f.id == field)?;
            let mask: u64 = flag_bits(0, d.width);
            Some(TagTerm {
                body,
                mask,
                arms: d
                    .arms
                    .iter()
                    .map(|arm| TagArm {
                        codec: arm.body_alias.clone(),
                        tag: arm.value & mask,
                        feature: arm.feature.clone(),
                    })
                    .collect(),
                past_flag: past_flag(roles, &d.site),
                // A catch-all arm presents the tag it could not name, and that
                // is what the carrier holds.
                catch_all: import.codec_variant_has_catch_all,
                catch_all_feature: import.codec_variant_catch_all_feature.clone(),
                crosses: import.codec_variant_crosses,
                codec: d.embed_alias,
            })
        })
        .collect();
    Some(ParentTag { carrier, terms })
}

/// The flag `element` of the disjunction `gates` that decides a group
/// (docs/adr/0065 §6 R4c).
fn arm_flag<'m>(
    roles: &CodecRoles,
    element: &ElementId,
    gates: &[codec_roles::GateVar],
) -> Derive<'m> {
    let ElementId::Flag { field, flag } = element else {
        unreachable!("a disjunction's gate is a flag of a carrier");
    };
    let group = roles
        .groups
        .iter()
        .position(|g| g.gates == gates)
        .expect("a flag derived from an arm has its group");
    let gate = roles.groups[group]
        .gates
        .iter()
        .position(|g| {
            matches!(g, codec_roles::GateVar::Flag { carrier, flag: f } if carrier == field && f == flag)
        })
        .expect("the flag is one of the group's gates");
    Derive::ArmFlag { group, gate }
}

/// Whether a gate of a field the value does not present whole, or a check of
/// an input a held codec says, reads the flag input `name`.
fn input_read(model: &CodecModel, roles: &CodecRoles, name: &str) -> bool {
    let gated = model.fields.iter().any(|f| {
        !codec_totality::presented(roles, f)
            && f.present_if.as_ref().is_some_and(|gate| {
                gate.atoms()
                    .into_iter()
                    .any(|p| p.scope == PresentIfScope::Input && p.flag_name == name)
            })
    });
    gated
        || roles
            .input_checks
            .iter()
            .any(|c| matches!(&c.against, InputValue::Input { name: n } if n == name))
}

/// What each codec `model` imports is handed for each flag input it takes and
/// does not say itself.
fn handed<'m>(
    model: &'m CodecModel,
    imports: &[ImportContext],
) -> BTreeMap<String, Vec<Handed<'m>>> {
    imports
        .iter()
        .map(|import| {
            let handed = import
                .codec_flag_inputs
                .iter()
                // An input the codec says is not handed to it.
                .filter(|input| !import.codec_says_inputs.iter().any(|s| s == &input.name))
                .map(|input| Handed {
                    input: input.name.clone(),
                    from: import
                        .flag_binds
                        .iter()
                        .find(|b| b.input == input.name)
                        .and_then(|bind| match &bind.source {
                            FlagBindSource::Carrier { carrier, flag } => {
                                let carrier = model
                                    .fields
                                    .iter()
                                    .find(|f| f.is_flags_carrier() && &f.id == carrier)?;
                                let def = carrier.flags.iter().find(|d| &d.name == flag)?;
                                Some(HandedFrom::Carrier {
                                    carrier,
                                    bit: def.bit,
                                    width: def.width.max(1),
                                })
                            }
                            FlagBindSource::Input { name } => {
                                Some(HandedFrom::Input { name: name.clone() })
                            }
                        }),
                })
                .collect();
            (import.alias.clone(), handed)
        })
        .collect()
}

/// Each input a held codec says that the parent also hands it from elsewhere
/// ([`codec_roles::InputCheck`]).
fn input_checks<'m>(
    model: &'m CodecModel,
    roles: &CodecRoles,
    arms: &[Arm<'m>],
    imports: &[ImportContext],
) -> Vec<InputCheck<'m>> {
    let field = |id: &str| {
        model
            .fields
            .iter()
            .find(|f| f.id == id)
            .expect("a bind site is a field of the codec")
    };
    roles
        .input_checks
        .iter()
        .map(|check| {
            let binder = &check.binder;
            let site = match &binder.site {
                BindSite::List { field: id } => CheckSite::List { list: field(id) },
                BindSite::Embed { field: id } => CheckSite::Embed { body: field(id) },
                BindSite::Arm => CheckSite::Arm {
                    arms: arms
                        .iter()
                        .enumerate()
                        .filter(|(_, arm)| arm.codec == binder.alias)
                        .map(|(index, _)| index)
                        .collect(),
                },
            };
            let against = match &check.against {
                InputValue::Carrier { carrier, flag } => {
                    let carrier = field(carrier);
                    let def = carrier
                        .flags
                        .iter()
                        .find(|d| &d.name == flag)
                        .expect("the parser found the flag a bind names");
                    Against::Carrier {
                        carrier,
                        bit: def.bit,
                    }
                }
                InputValue::Input { name } => Against::Input { name: name.clone() },
                InputValue::PreviousEntry { id } => Against::PreviousEntry { id: *id },
            };
            InputCheck {
                codec: binder.alias.clone(),
                input: binder.input.clone(),
                partly: imports.iter().any(|i| {
                    i.alias == binder.alias
                        && i.codec_partly_says_inputs
                            .iter()
                            .any(|s| s == &binder.input)
                }),
                at: binder.site.element(&binder.alias).to_string(),
                site,
                against,
            }
        })
        .collect()
}

/// How each chain of `model` that declares `entry-id` identifies its entries.
fn entry_ids(model: &CodecModel, imports: &[ImportContext]) -> BTreeMap<String, EntryId> {
    let masks = crate::forge::chain_admission::chain_identifier_masks(model, imports);
    model
        .fields
        .iter()
        .filter_map(|chain| {
            let BitSize::TlvChain {
                entry_id: Some(identifier),
                ..
            } = &chain.bit_size
            else {
                return None;
            };
            let alias = codec_totality::child_alias(chain)?;
            let import = imports.iter().find(|i| i.alias == alias)?;
            let id = match &identifier.carrier {
                Some(carrier_id) => {
                    let carrier = import.codec_fields.iter().find(|f| &f.id == carrier_id)?;
                    let def = carrier.flags.iter().find(|d| d.name == identifier.name)?;
                    EntryId::Flag {
                        carrier: carrier.id.clone(),
                        bit: def.bit,
                        mask: flag_bits(0, def.width),
                    }
                }
                None => EntryId::Whole {
                    field: identifier.name.clone(),
                    mask: masks.get(&chain.id).copied(),
                },
            };
            Some((chain.id.clone(), id))
        })
        .collect()
}

/// The one-bit flags the value presents of the carriers it presents, whatever
/// form the carrier's number is written in: a chain's entries may end on a flag
/// of a `vle` or a `quic-varint` as on one of a fixed size ([`ListWrite::ends`]).
fn overridable<'m>(
    model: &'m CodecModel,
    roles: &CodecRoles,
) -> Vec<(&'m CodecField, &'m FlagDef)> {
    let mut out = Vec::new();
    for carrier in &model.fields {
        if !codec_totality::presented(roles, carrier) {
            continue;
        }
        for def in &carrier.flags {
            let id = ElementId::Flag {
                field: carrier.id.clone(),
                flag: def.name.clone(),
            };
            if def.width == 1 && matches!(roles.role_of(&id), Some(Role::Presented)) {
                out.push((carrier, def));
            }
        }
    }
    out
}

/// The writes of the encode of `model`, in wire order: a positional layout's
/// fixed bytes (docs/adr/0095 §2), then its variable-length fields; or a
/// streamed layout's fields in turn; then the variant's arm.
fn program<'m>(
    model: &'m CodecModel,
    roles: &CodecRoles,
    imports: &[ImportContext],
) -> Vec<Write<'m>> {
    let mut out = Vec::new();
    if model.positional_layout_is_valid() {
        for slot in bit_layout::slots(&model.fields, model.default_endian) {
            out.push(match slot {
                Slot::Whole(field) => Write::Whole(field),
                Slot::Byte { at, pieces } => Write::Byte { at, pieces },
            });
        }
        for field in model.fields.iter().filter(|f| f.is_variable_length()) {
            out.push(Write::Tail {
                field,
                pad: model.has_dma_aligned_fields(),
            });
        }
    } else {
        for field in &model.fields {
            out.push(Write::Streamed {
                field,
                guard: guard(roles, field),
                list: (field.is_repeat() || field.is_tlv_chain())
                    .then(|| list_write(roles, field, imports)),
            });
        }
    }
    if model.variant.is_some() {
        out.push(Write::Variant);
    }
    out
}

/// When the field `field` of a streamed layout is written.
fn guard(roles: &CodecRoles, field: &CodecField) -> Guard {
    let group = roles.group_of(&field.id);
    // The chain of the memberships is read from the arm the value holds, as an
    // `Option` of its walk whether or not it is itself gated (docs/adr/0065 §6
    // R6a), and so is the list a count is shared with, which every arm holds (R5).
    let membership = group.is_some_and(|g| g.chain() == Some(field.id.as_str()));
    let aligned = group.is_some_and(|g| g.aligned.as_ref().is_some_and(|(f, _)| *f == field.id));
    let gated = field.present_if.is_some() || membership || aligned;
    match (gated, codec_totality::presented(roles, field)) {
        (true, true) => Guard::Present,
        (true, false) => Guard::Gate,
        (false, _) => Guard::Always,
    }
}

/// How the encode walks the list or chain `field` as it writes it.
fn list_write(roles: &CodecRoles, field: &CodecField, imports: &[ImportContext]) -> ListWrite {
    let import = codec_totality::child_alias(field)
        .and_then(|alias| imports.iter().find(|i| i.alias == alias));
    let says = |input: &str| import.is_some_and(|i| i.codec_says_inputs.iter().any(|s| s == input));
    let (previous, ends) = match &field.bit_size {
        BitSize::TlvChain {
            entry_binds,
            terminate_on,
            ..
        } => (
            // An input the entry says is checked in the prologue and not handed
            // to it (docs/adr/0065 §6 R4a).
            entry_binds
                .iter()
                .filter(|bind| !says(&bind.input))
                .map(|bind| (bind.input.clone(), bind.previous_entry_id))
                .collect(),
            match terminate_on {
                TlvTerminateStrategy::EntryFlag { flag_name } => import
                    .and_then(|i| {
                        i.codec_fields
                            .iter()
                            .find(|f| f.flags.iter().any(|d| &d.name == flag_name))
                    })
                    .map(|carrier| (carrier.id.clone(), flag_name.clone())),
                _ => None,
            },
        ),
        _ => (Vec::new(), None),
    };
    let slots = roles
        .group_of(&field.id)
        .filter(|g| g.chain() == Some(field.id.as_str()) && g.member_is_bare())
        .map(|g| {
            g.members()
                .next()
                .expect("the one gate on a bare entry is a membership")
                .1
        });
    ListWrite {
        previous,
        slots,
        ends,
        lawful: !list_law(roles, &field.id).is_none(),
    }
}

/// The import aliases of the codecs `arms` hold ([`Arm::held`]) some value
/// of which reads to the end of its frame, each once, in the order of the
/// arms (docs/adr/0102, amendment of 2026-12-22).
fn held_reading_to_end(arms: &[Arm<'_>], imports: &[ImportContext]) -> Vec<String> {
    use codec_end::EndImports;
    let mut resolved = codec_totality::Resolved(imports);
    let mut reading: Vec<String> = Vec::new();
    for arm in arms {
        let held = arm.held();
        if !reading.iter().any(|r| r == held) && resolved.codec_may_read_to_end(held) {
            reading.push(held.to_string());
        }
    }
    reading
}

/// The arms of the variant of `model`: those it names, in order, then the
/// default. A value made by default holds the arm marked `default="true"`,
/// else the first arm named, else the default arm.
fn arms(model: &CodecModel) -> Vec<Arm<'_>> {
    let Some(variant) = &model.variant else {
        return Vec::new();
    };
    let marked = variant.arms.iter().position(|arm| arm.is_default);
    let chosen = marked.or((!variant.arms.is_empty()).then_some(0));
    let mut arms: Vec<Arm<'_>> = variant
        .arms
        .iter()
        .enumerate()
        .map(|(at, arm)| Arm {
            codec: &arm.body_alias,
            tag: Some(arm.value),
            feature: arm.feature.as_deref(),
            crosses: arm.crosses,
            by_default: chosen == Some(at),
            inner: None,
        })
        .collect();
    if let Some(default) = &variant.default_arm {
        arms.push(Arm {
            codec: &default.body_alias,
            tag: None,
            feature: default.feature.as_deref(),
            crosses: default.crosses,
            by_default: chosen.is_none(),
            inner: None,
        });
    }
    arms
}

/// The derived number of `element` that `measures` say.
fn number<'m>(
    model: &'m CodecModel,
    roles: &CodecRoles,
    totality: &Totality,
    element: &ElementId,
    measures: Vec<Measure<'m>>,
) -> Number<'m> {
    let mut number = Number {
        measures,
        into: NumberInto::Flag,
    };
    number.into = match element {
        ElementId::Field(name) => {
            let field = model
                .fields
                .iter()
                .find(|f| &f.id == name)
                .expect("a derived field is a field of the codec");
            let narrow = if totality.refuses(RefusalKind::LengthOutOfRange, &element.to_string()) {
                Narrow::Checked
            } else if field.sce_type == SceType::Uint64 {
                Narrow::Widened
            } else {
                Narrow::Cast
            };
            let absent = if !number.free() {
                Absent::Never
            } else if !codec_totality::stated(model, roles, field) {
                Absent::Zero
            } else if roles.group_of(&field.id).is_some() {
                Absent::Group
            } else {
                Absent::Stated
            };
            NumberInto::Field {
                field,
                narrow,
                absent,
            }
        }
        ElementId::Flag { .. } => NumberInto::Flag,
        ElementId::Variant => unreachable!("a length or a count is not the variant"),
    };
    number
}

/// How the wire's length of the content `field` differs from its count of
/// bytes, for an `sce:length-arith` of `arith`.
fn offset(field: &CodecField, fields: &[CodecField], arith: i32) -> Offset {
    match arith {
        0 => Offset::None,
        arith if arith > 0 => Offset::Less {
            by: arith.unsigned_abs(),
            held: codec_totality::held_to_offset(field, fields, arith),
        },
        arith => Offset::More {
            by: arith.unsigned_abs(),
        },
    }
}

/// The law the entries of the list `field` follow (docs/adr/0065 §6 R8), read
/// off the roles: an input bound at the list and checked against a carrier or
/// a parent's input is [`Automaton::Uniform`], one checked against the entry
/// before is [`Automaton::AfterKey`].
pub fn list_law(roles: &CodecRoles, field: &str) -> Law {
    Law {
        inputs: roles
            .list_laws
            .iter()
            .filter(|law| matches!(&law.binder.site, BindSite::List { field: f } if f == field))
            .map(|law| LawInput {
                input: law.binder.input.clone(),
                automaton: match &law.against {
                    InputValue::PreviousEntry { id } => Automaton::AfterKey { id: *id },
                    InputValue::Carrier { .. } | InputValue::Input { .. } => Automaton::Uniform,
                },
            })
            .collect(),
    }
}

/// The encode plan of a CBOR codec (SCE_FORGE.md §4.6.1, docs/adr/0081 §1):
/// a tree over the type of each entry (docs/adr/0101, section 5.1).
///
/// A CBOR map derives nothing a value says: the number of entries in the map
/// head is what the encoding counts. Every entry is presented, required or
/// not, and the entries are written in ascending key order with the shortest
/// heads (RFC 8949 §4.2.1). What an entry holds is the shape of its type
/// ([`CborShape`]), each enum, record and union it names read in the codec's
/// imports, so every order the encode writes in is decided here, once: the
/// entries' ([`CborPlan::by_key`]) and each record's fields'
/// ([`CborRecord::by_key`]). A printer walks the plan and sorts nothing.
pub struct CborPlan<'m> {
    /// The codec the plan is of.
    pub model: &'m CodecModel,
    /// Where the encode can refuse a value, read from the shapes of the
    /// entries ([`codec_totality`]).
    pub totality: Totality,
    /// Each entry, in declaration order.
    pub entries: Vec<CborItem<'m>>,
    /// The entries' places among [`CborPlan::entries`] in the order the encode
    /// writes them: ascending key ([`entry_key_order`]).
    pub by_key: Vec<usize>,
}

/// One entry of a CBOR map.
pub struct CborItem<'m> {
    /// The entry.
    pub entry: &'m CborEntry,
    /// Whether every value holds it; the map head counts the others only where
    /// they are there, and an absent one is written by leaving its key out
    /// (docs/adr/0101, section 2.2).
    pub required: bool,
    /// What a present value of it is: the shape of its type outside an
    /// `optional<…>`.
    pub value: CborShape,
}

/// What a value of a CBOR codec's entry is, as the encode writes it
/// (docs/adr/0101, sections 2.1 and 5.1): the shape of its type, each enum,
/// record and union it names resolved. A printer that does not lower a shape
/// yet refuses the codec by name before it prints it
/// ([`crate::forge::cbor_codec::refusal`], docs/adr/0101 section 5.4).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CborShape {
    /// An integer of `bits` bits: major type 0, and major type 1 below zero.
    Int {
        /// 8, 16, 32 or 64.
        bits: u32,
        /// Whether it holds numbers below zero.
        signed: bool,
    },
    /// A float, written in the shortest of half, single and double precision
    /// that holds it exactly.
    Float {
        /// 32 or 64.
        bits: u32,
    },
    /// A decimal, written as the decimal fraction `4([-S, c])` of its
    /// coefficient `c` (docs/adr/0162, D8), on a lane that serves one
    /// ([`crate::forge::cbor_codec::decimal_unserved`]).
    Decimal(DecimalType),
    /// A boolean.
    Bool,
    /// A text of at most `max` UTF-8 bytes (docs/adr/0077 §3).
    Text {
        /// The bound its type states.
        max: u32,
    },
    /// A byte string of at most `max` bytes; of exactly `max` where `exact`,
    /// which only a codec's entry states, by `sce:length` (docs/adr/0101,
    /// section 1.2).
    Bytes {
        /// The bound its type states.
        max: u32,
        /// Whether its length is `max` and no other.
        exact: bool,
    },
    /// A value of an enum, written as the integer of its declared number.
    Enum(CborEnum),
    /// A record, written as a map of its present fields, each keyed by its id.
    Record(CborRecord),
    /// A union, written as a map of one entry keyed by its case's variant name.
    Union(CborUnion),
    /// A list of `min` to `max` elements, written as a definite-length array
    /// of its elements in their order.
    List {
        /// What each element is.
        elem: Box<CborShape>,
        /// The most elements it holds.
        max: u32,
        /// Its lower count (docs/adr/0086, section 15); 0 where it states none.
        min: u32,
    },
    /// A list's element that may be absent, written as `null` where it is
    /// (docs/adr/0101, section 2.1). An entry or a record's field that may be
    /// absent is written by leaving its key out, which its item or field says
    /// ([`CborItem::required`], [`CborField::optional`]): the grammar holds an
    /// `optional<…>` nowhere else.
    Nullable(Box<CborShape>),
    /// A part of the type the plan cannot say: an enum, a record or a union
    /// the codec's imports do not resolve, a record or a union that holds
    /// itself, a text or a byte string with no bound, or a map or a set,
    /// which has no CBOR wire form. The compile refuses each before any
    /// printer reads the plan (the import check,
    /// [`crate::forge::cbor_codec::unheld_value`], docs/adr/0101
    /// section 1.3, docs/adr/0108 D7 for a codec entry that holds a map);
    /// the plan names what it met.
    Unresolved {
        /// The alias, or the type, as the document spells it.
        what: String,
    },
}

impl CborShape {
    /// The shape of a value of `ty`, each enum, record and union it names read
    /// in `env`. An `optional<T>` read here is a list's element
    /// ([`CborShape::Nullable`]); an entry or a field that may be absent is
    /// asked of its element.
    pub fn of(ty: &ValueType, env: &dyn TypeEnv) -> Self {
        shape_of(ty, env, &mut Vec::new())
    }

    /// The record each element of this list is, the shape docs/adr/0085
    /// Landing order step 3a lowers; `None` for any other shape.
    pub fn listed_record(&self) -> Option<&CborRecord> {
        match self {
            CborShape::List { elem, .. } => match &**elem {
                CborShape::Record(record) => Some(record),
                _ => None,
            },
            _ => None,
        }
    }
}

/// The enum a CBOR value is of.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CborEnum {
    /// The alias that names the enum where it stands.
    pub alias: String,
    /// The name of its document (its `<scxml name>`), which its unit is named
    /// by on every backend: what a value of the enum is named by where the
    /// alias of the document that names it is not in scope, as in a record of
    /// another document.
    pub name: String,
    /// The integer type its numbers are (`sce:underlying-type`).
    pub carrier: SceType,
    /// Whether a number no variant declares is refused
    /// (`sce:strict-variants`).
    pub closed: bool,
}

/// A record a CBOR value holds: a map of its present fields, each keyed by its
/// id as a text string (docs/adr/0101, section 2.1).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CborRecord {
    /// The alias that names the record where it stands.
    pub alias: String,
    /// The name of its event schema's document (its `<scxml name>`), which
    /// tells one record from another whatever alias names it.
    pub name: String,
    /// Its fields, in the schema's order.
    pub fields: Vec<CborField>,
    /// The fields' places among [`CborRecord::fields`] in the order the map
    /// writes them ([`text_key_order`]).
    pub by_key: Vec<usize>,
}

impl CborRecord {
    /// Its fields in the order its map writes them.
    pub fn fields_by_key(&self) -> impl Iterator<Item = &CborField> + '_ {
        self.by_key.iter().map(|&at| &self.fields[at])
    }
}

/// A field of a record a CBOR value holds.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CborField {
    /// The field's id, the text its key is.
    pub id: String,
    /// Its type, as the schema declares it.
    pub ty: ValueType,
    /// Whether it may be absent: an `optional<…>` field, whose key is left
    /// out where it is.
    pub optional: bool,
    /// What a present value of it is.
    pub shape: CborShape,
    /// The deterministic CBOR of the value a map that lacks the field's key
    /// reads in its place, read by the reader of the field's own value
    /// ([`lacked_value`]): the field's `sce:default`, or the empty list, for a
    /// field a revision of its schema after the first added
    /// (docs/adr/0044). `None` where a map that lacks the key is refused, a
    /// field of the first revision that is not optional, and for an optional
    /// field, which a missing key leaves absent.
    pub default: Option<Vec<u8>>,
}

/// A union a CBOR value holds: a map of one entry, keyed by its case's variant
/// name as a text string, whose value is the case's record or the empty map
/// (docs/adr/0101, section 2.1).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CborUnion {
    /// The alias that names the union where it stands.
    pub alias: String,
    /// The name of its document.
    pub name: String,
    /// The name of the document of its tag's enum, whose variants name the
    /// cases in the type the union's unit declares: the constant a C11 value's
    /// tag holds for each case. The alias itself where the union's scope holds
    /// no document of it, as a scope built by hand may not.
    pub tag_enum: String,
    /// Its cases, in the declaration order of its tag's enum.
    pub cases: Vec<CborCase>,
}

/// A case of a union a CBOR value holds.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CborCase {
    /// The name of the tag's variant, the text its key is.
    pub variant: String,
    /// The number the variant declares, which the generated type's tag holds.
    pub number: i128,
    /// The record it holds, or `None` for a case that holds none, written as
    /// the empty map.
    pub record: Option<CborRecord>,
}

/// The order a map whose keys are the texts `ids` writes them in: by the bytes
/// of each key's encoding (RFC 8949 §4.2.1). A text's head grows with its
/// length, so a shorter id comes first, and ids of one length are in the order
/// of their bytes. The one rule a record's map is written by.
pub fn text_key_order<'a>(ids: impl IntoIterator<Item = &'a str>) -> Vec<usize> {
    let ids: Vec<&'a str> = ids.into_iter().collect();
    let mut order: Vec<usize> = (0..ids.len()).collect();
    order.sort_by_key(|&at| (ids[at].len(), ids[at].as_bytes()));
    order
}

/// The order the codec's own map writes `entries` in: ascending key. Each key
/// is an unsigned integer below 24, whose encoding is the one byte of its head,
/// so this is the order of their encodings (docs/adr/0101, section 2.2).
pub fn entry_key_order(entries: &[CborEntry]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..entries.len()).collect();
    order.sort_by_key(|&at| entries[at].key);
    order
}

/// Each entry of the CBOR codec `model`, in declaration order, the shape of
/// its present type read in `env`: what [`CborPlan::entries`] holds, and what
/// the totality analysis reads ([`codec_totality`]).
pub fn cbor_items<'m>(model: &'m CodecModel, env: &dyn TypeEnv) -> Vec<CborItem<'m>> {
    model
        .cbor_entries
        .iter()
        .map(|entry| {
            let mut value = CborShape::of(entry.present_type(), env);
            // An exact length is the entry's own (docs/adr/0101, section 1.2).
            if let (CborShape::Bytes { exact, .. }, Some(_)) = (&mut value, entry.length) {
                *exact = true;
            }
            CborItem {
                entry,
                required: entry.is_required(),
                value,
            }
        })
        .collect()
}

/// [`CborShape::of`], `records` holding each record and union on the way by its
/// key ([`TypeEnv::record_key`]), so that one that holds itself is met once.
fn shape_of(ty: &ValueType, env: &dyn TypeEnv, records: &mut Vec<String>) -> CborShape {
    match ty {
        ValueType::Scalar(t) => scalar_shape(t, env),
        ValueType::Text { max } | ValueType::Regexp { max } => CborShape::Text { max: max.max },
        ValueType::Bytes { max } => CborShape::Bytes {
            max: max.max,
            exact: false,
        },
        ValueType::Optional { elem } => CborShape::Nullable(Box::new(shape_of(elem, env, records))),
        ValueType::List { elem, max } => CborShape::List {
            elem: Box::new(shape_of(elem, env, records)),
            max: max.max,
            min: max.min,
        },
        ValueType::Record { alias } => record_shape(alias, env, records)
            .map_or_else(|what| CborShape::Unresolved { what }, CborShape::Record),
        ValueType::Union { alias } => union_shape(alias, env, records)
            .map_or_else(|what| CborShape::Unresolved { what }, CborShape::Union),
        ValueType::Decimal(decimal) => CborShape::Decimal(*decimal),
        ValueType::Map { .. }
        | ValueType::Set { .. }
        | ValueType::Param { .. }
        | ValueType::JsonObject(_)
        | ValueType::Inductive { .. } => CborShape::Unresolved {
            what: ty.to_string(),
        },
    }
}

/// The shape of a scalar of the type grammar.
fn scalar_shape(t: &SceType, env: &dyn TypeEnv) -> CborShape {
    match t {
        SceType::Bool => CborShape::Bool,
        SceType::Float32 => CborShape::Float { bits: 32 },
        SceType::Float64 => CborShape::Float { bits: 64 },
        SceType::Enum(reference) => match env.enum_type(&reference.alias) {
            Some(enumeration) => CborShape::Enum(CborEnum {
                alias: reference.alias.clone(),
                name: enumeration.name.clone(),
                carrier: enumeration.underlying.clone(),
                closed: enumeration.strict,
            }),
            None => CborShape::Unresolved {
                what: reference.alias.clone(),
            },
        },
        // The grammar reads a text and a byte string with their bound
        // (`ValueType::Text`, `ValueType::Bytes`); a scalar one has none.
        SceType::String => CborShape::Unresolved {
            what: "string".to_string(),
        },
        SceType::Bytes => CborShape::Unresolved {
            what: "bytes".to_string(),
        },
        SceType::Uint8
        | SceType::Uint16
        | SceType::Uint32
        | SceType::Uint64
        | SceType::Int8
        | SceType::Int16
        | SceType::Int32
        | SceType::Int64 => CborShape::Int {
            bits: t.int_bit_width().unwrap_or(64),
            signed: t.is_signed(),
        },
    }
}

/// The record `alias` names in `env`, its fields read in its own document's
/// scope; the alias where it does not resolve or holds itself.
fn record_shape(
    alias: &str,
    env: &dyn TypeEnv,
    records: &mut Vec<String>,
) -> Result<CborRecord, String> {
    let (fields, inner) = crate::forge::value_type::enter_record(alias, env, records)
        .map_err(|_| alias.to_string())?;
    let added = env.record_added(alias);
    let fields: Vec<CborField> = fields
        .into_iter()
        .map(|(id, ty)| {
            let present = ty.optional_elem().unwrap_or(&ty);
            let shape = shape_of(present, inner, records);
            // The default is a value of the field's type, read in the record's
            // own document, which names the field's enum.
            let default = lacked_value(&ty, added.and_then(|a| a.get(&id)), inner);
            CborField {
                optional: ty.optional_elem().is_some(),
                shape,
                default,
                id,
                ty,
            }
        })
        .collect();
    records.pop();
    Ok(CborRecord {
        alias: alias.to_string(),
        name: env.record_name(alias),
        by_key: text_key_order(fields.iter().map(|f| f.id.as_str())),
        fields,
    })
}

/// What a record whose map lacks the key of a field of type `ty` reads in its
/// place, as the deterministic CBOR of it (RFC 8949 section 4.2.1), the
/// field's revision facts `added` given and its enums read in `env`, the
/// record's own document (docs/adr/0044; SCE_FORGE.md section 4.6.1, "A record
/// whose schema grew"). A writer built before the field existed leaves
/// its key out, so a field a later revision added reads its `sce:default`, and
/// a list, which declares none, the empty list, as the lift reads a delivery
/// that lacks it. `None` where the key is not left out by such a writer:
/// - a field of the first revision (`added` is `None`), which every writer
///   writes, so a map that lacks it is refused;
/// - an optional field of any revision, whose missing key is how every writer
///   spells absence (docs/adr/0101, sections 2.1 and 2.5), so it reads absent
///   and a default it declares is not read here.
///
/// The bytes are read by the reader of the field's own value, so a default
/// is held to every rule a written value is held to and no second reader of
/// it exists, as the lift reads its defaults with the reader of a delivery.
/// The parser holds each default to its field's type (`read_field_revision`),
/// and refuses a field a later revision added that is neither optional nor a
/// list and declares none, so `None` stands for no default it keeps.
pub fn lacked_value(
    ty: &ValueType,
    added: Option<&crate::forge::value_type::AddedField>,
    env: &dyn TypeEnv,
) -> Option<Vec<u8>> {
    let added = added?;
    match ty {
        ValueType::Optional { .. } => None,
        ValueType::List { .. } => Some(vec![CBOR_EMPTY_ARRAY]),
        ValueType::Scalar(_)
        | ValueType::Text { .. }
        | ValueType::Regexp { .. }
        | ValueType::Bytes { .. }
        | ValueType::Record { .. }
        | ValueType::Union { .. }
        | ValueType::Map { .. }
        | ValueType::Set { .. }
        | ValueType::Decimal(_)
        | ValueType::Param { .. }
        | ValueType::JsonObject(_)
        | ValueType::Inductive { .. } => default_cbor(ty, added.default.as_deref()?, env),
    }
}

/// The head of an empty definite-length array: major type 4, count 0.
const CBOR_EMPTY_ARRAY: u8 = 0x80;

/// The deterministic CBOR of the default `text` of a field of the leaf type
/// `ty`, as the schema spells it ([`crate::forge::schema_revision::wire_of`]):
/// a number in its shortest head, major type 1 below zero; a float as a
/// single for a `float32` and a double for a `float64`, the width each reads
/// exactly; `true` or `false`; a text or a byte string of the default's own
/// bytes; an enum as the number its named variant declares; a decimal, whose
/// default is its canonical text, as its decimal fraction. `None` for a
/// default that is no value of `ty`, which the parser refuses before a plan is
/// made.
fn default_cbor(ty: &ValueType, text: &str, env: &dyn TypeEnv) -> Option<Vec<u8>> {
    use crate::forge::model::NumericLiteral;
    match ty {
        ValueType::Text { .. } | ValueType::Regexp { .. } => {
            Some(cbor_head_then(3, text.as_bytes()))
        }
        ValueType::Bytes { .. } => Some(cbor_head_then(2, text.as_bytes())),
        ValueType::Scalar(SceType::Bool) => match text {
            "true" => Some(vec![0xf5]),
            "false" => Some(vec![0xf4]),
            _ => None,
        },
        ValueType::Scalar(SceType::Enum(reference)) => {
            let enumeration = env.enum_type(&reference.alias)?;
            let variant = enumeration.variants.iter().find(|v| v.name == text)?;
            cbor_integer(variant.value)
        }
        ValueType::Scalar(SceType::Float32) => match SceType::Float32.numeric_literal(text).ok()? {
            NumericLiteral::Float(v) => {
                let mut out = vec![0xfa];
                out.extend_from_slice(&(v as f32).to_bits().to_be_bytes());
                Some(out)
            }
            NumericLiteral::Int(_) => None,
        },
        ValueType::Scalar(SceType::Float64) => match SceType::Float64.numeric_literal(text).ok()? {
            NumericLiteral::Float(v) => {
                let mut out = vec![0xfb];
                out.extend_from_slice(&v.to_bits().to_be_bytes());
                Some(out)
            }
            NumericLiteral::Int(_) => None,
        },
        ValueType::Scalar(t) => match t.numeric_literal(text).ok()? {
            NumericLiteral::Int(n) => cbor_integer(n),
            NumericLiteral::Float(_) => None,
        },
        ValueType::Decimal(decimal) => {
            let coefficient =
                sce_decimal::coefficient_of(text, decimal.precision(), decimal.scale()).ok()?;
            Some(cbor_decimal(coefficient, decimal.scale()))
        }
        ValueType::Optional { .. }
        | ValueType::Record { .. }
        | ValueType::Union { .. }
        | ValueType::List { .. }
        | ValueType::Map { .. }
        | ValueType::Set { .. }
        | ValueType::Param { .. }
        | ValueType::JsonObject(_)
        | ValueType::Inductive { .. } => None,
    }
}

/// The head of major type `major` whose argument is `n`, in its shortest form
/// (RFC 8949 sections 3 and 4.2.1).
fn cbor_head(major: u8, n: u64) -> Vec<u8> {
    let kind = major << 5;
    match n {
        0..=23 => vec![kind | n as u8],
        24..=0xff => vec![kind | 24, n as u8],
        0x100..=0xffff => {
            let mut out = vec![kind | 25];
            out.extend_from_slice(&(n as u16).to_be_bytes());
            out
        }
        0x1_0000..=0xffff_ffff => {
            let mut out = vec![kind | 26];
            out.extend_from_slice(&(n as u32).to_be_bytes());
            out
        }
        _ => {
            let mut out = vec![kind | 27];
            out.extend_from_slice(&n.to_be_bytes());
            out
        }
    }
}

/// A text (major type 3) or a byte string (major type 2) of `bytes`.
fn cbor_head_then(major: u8, bytes: &[u8]) -> Vec<u8> {
    let mut out = cbor_head(major, bytes.len() as u64);
    out.extend_from_slice(bytes);
    out
}

/// The integer `n`: major type 0, or major type 1 with the argument `-1 - n`
/// below zero; `None` past what a 64-bit argument holds.
fn cbor_integer(n: i128) -> Option<Vec<u8>> {
    if n >= 0 {
        u64::try_from(n).ok().map(|n| cbor_head(0, n))
    } else {
        u64::try_from(-1 - n).ok().map(|n| cbor_head(1, n))
    }
}

/// The decimal fraction `4([-scale, coefficient])` (docs/adr/0162, D8).
fn cbor_decimal(coefficient: i128, scale: u8) -> Vec<u8> {
    let exponent = match scale {
        0 => cbor_head(0, 0),
        _ => cbor_head(1, u64::from(scale) - 1),
    };
    // A bignum past what a 64-bit argument holds, of no leading zero byte: tag
    // 2, or tag 3 of `-1 - n` below zero, which is `!n`.
    let mantissa = cbor_integer(coefficient).unwrap_or_else(|| {
        let (tag, argument) = if coefficient < 0 {
            (3, !coefficient)
        } else {
            (2, coefficient)
        };
        let bytes = argument.to_be_bytes();
        let zeros = bytes.iter().take_while(|b| **b == 0).count();
        [cbor_head(6, tag), cbor_head_then(2, &bytes[zeros..])].concat()
    });
    [cbor_head(6, 4), cbor_head(4, 2), exponent, mantissa].concat()
}

/// The union `alias` names in `env`, each case's record read in the union's
/// own document's scope; the alias of what does not resolve or holds itself.
fn union_shape(
    alias: &str,
    env: &dyn TypeEnv,
    records: &mut Vec<String>,
) -> Result<CborUnion, String> {
    let union = crate::forge::value_type::enter_union(alias, env, records)
        .map_err(|_| alias.to_string())?;
    let tag_enum = union
        .scope
        .enums
        .get(&union.tag_enum)
        .map_or_else(|| union.tag_enum.clone(), |e| e.name.clone());
    let mut cases = Vec::with_capacity(union.cases.len());
    let mut unresolved = None;
    for case in &union.cases {
        let record = match &case.record {
            None => None,
            Some(record) => match record_shape(record, &union.scope, records) {
                Ok(record) => Some(record),
                Err(what) => {
                    unresolved = Some(what);
                    break;
                }
            },
        };
        cases.push(CborCase {
            variant: case.variant.name.clone(),
            number: case.variant.value,
            record,
        });
    }
    records.pop();
    match unresolved {
        Some(what) => Err(what),
        None => Ok(CborUnion {
            alias: alias.to_string(),
            name: union.name.clone(),
            tag_enum,
            cases,
        }),
    }
}

impl<'m> CborPlan<'m> {
    /// The plan of the CBOR codec `model`, given what its imports are: each
    /// entry's shape read in the types they name
    /// ([`crate::forge::import_context::import_type_scope`]).
    pub fn of(model: &'m CodecModel, imports: &[ImportContext]) -> Self {
        let scope = crate::forge::import_context::import_type_scope(imports);
        let entries = cbor_items(model, &scope);
        CborPlan {
            model,
            totality: codec_totality::cbor_totality(&entries),
            by_key: entry_key_order(&model.cbor_entries),
            entries,
        }
    }

    /// How many entries every value holds.
    pub fn required(&self) -> usize {
        self.entries.iter().filter(|item| item.required).count()
    }
}

/// The encode plan of a content-line codec (SCE_FORGE.md §4.6.4, docs/adr/0014,
/// docs/adr/0081 §1).
///
/// A component of content lines derives nothing a value says: every property
/// and parameter is presented. What the plan holds is the shape of each
/// property's lines, what each line holds, and which refusals precede a line:
/// a required property absent, more lines than the protocol states, a parameter
/// with no value of its property to stand on. Folding at 75 octets, escapes and
/// quoting are the runtime's line writer's.
pub struct ContentLinePlan<'m> {
    /// The codec the plan is of.
    pub model: &'m CodecModel,
    /// Its component and entries.
    pub lines: &'m ContentLineModel,
    /// Where the encode can refuse a value.
    pub totality: Totality,
    /// Each property, in declaration order: the order its lines are written in.
    pub properties: Vec<Property<'m>>,
}

/// One property of a content-line component.
pub struct Property<'m> {
    /// The property's entry.
    pub entry: &'m ContentLineEntry,
    /// The shape of its lines.
    pub shape: LineShape,
    /// Its parameters, in declaration order, written after its name.
    pub params: Vec<Param<'m>>,
    /// What one of its lines holds.
    pub value: LineValue,
}

/// The shape of a property's lines.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LineShape {
    /// Repeated, each line a record of its parameters and its value or values.
    Records {
        /// Whether a value holds one line or more; one with none is refused
        /// with [`RefusalKind::LineRequiredMissing`].
        required: bool,
        /// The most lines, where the protocol states it; more are refused with
        /// [`RefusalKind::LineTooMany`].
        at_most: Option<u32>,
    },
    /// Repeated, each line one value and no parameter.
    Repeated {
        /// As [`LineShape::Records::required`].
        required: bool,
        /// As [`LineShape::Records::at_most`].
        at_most: Option<u32>,
    },
    /// One line, or none where it is not required. A parameter with no value of
    /// its property to stand on is refused with
    /// [`RefusalKind::LineRequiredMissing`].
    One {
        /// Whether every value holds it.
        required: bool,
        /// Whether its line holds a list of values, absent where the list is
        /// empty.
        values: bool,
    },
}

/// A parameter of a property.
pub struct Param<'m> {
    /// The parameter's entry.
    pub entry: &'m ContentLineEntry,
    /// Whether every line holds it.
    pub required: bool,
    /// What it holds. The line writer can refuse every parameter's value, with
    /// [`RefusalKind::LineBadValue`].
    pub value: ParamValue,
}

/// What a parameter holds.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ParamValue {
    /// One of an enum's texts.
    Enum {
        /// The import alias of the enum.
        alias: String,
    },
    /// Text, of `max_size` bytes at most where the protocol states it.
    Text {
        /// The most bytes.
        max_size: Option<u32>,
    },
}

/// What one line of a property holds.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum LineValue {
    /// Values joined by `separator`, of `max_values` at most and `max_size`
    /// bytes each at most where the protocol states them; escaped as TEXT where
    /// `text`. Refused by the line writer with [`RefusalKind::LineBadValue`].
    Values {
        /// The separator.
        separator: String,
        /// Whether the values are TEXT.
        text: bool,
        /// The most bytes of one value.
        max_size: Option<u32>,
        /// The most values.
        max_values: Option<u32>,
    },
    /// Text, of `max_size` bytes at most; escaped as TEXT where `text`. Refused
    /// by the line writer with [`RefusalKind::LineBadValue`].
    Text {
        /// Whether it is TEXT.
        text: bool,
        /// The most bytes.
        max_size: Option<u32>,
    },
    /// One of an enum's texts. Refused by the line writer with
    /// [`RefusalKind::LineBadValue`].
    Enum {
        /// The import alias of the enum.
        alias: String,
    },
    /// A boolean.
    Bool,
    /// An unsigned integer; `wide` where it is 64 bits.
    Uint {
        /// Whether it is 64 bits wide.
        wide: bool,
    },
    /// A signed integer; `wide` where it is 64 bits.
    Int {
        /// Whether it is 64 bits wide.
        wide: bool,
    },
}

impl<'m> ContentLinePlan<'m> {
    /// The plan of the content-line codec `model`.
    ///
    /// # Panics
    ///
    /// Where `model` carries no content-line entries.
    pub fn of(model: &'m CodecModel) -> Self {
        let lines = model
            .content_line
            .as_ref()
            .expect("a content-line codec carries its entries");
        let properties = lines
            .entries
            .iter()
            .filter(|entry| entry.param.is_none())
            .map(|entry| Property {
                entry,
                shape: if lines.reads_records(entry) {
                    LineShape::Records {
                        required: entry.is_required(),
                        at_most: entry.max_count,
                    }
                } else if entry.repeated {
                    LineShape::Repeated {
                        required: entry.is_required(),
                        at_most: entry.max_count,
                    }
                } else {
                    LineShape::One {
                        required: entry.is_required(),
                        values: lines.reads_values(entry),
                    }
                },
                params: lines
                    .parameters_of(entry)
                    .map(|param| Param {
                        entry: param,
                        required: param.is_required(),
                        value: match param.present_type() {
                            SceType::Enum(r) => ParamValue::Enum {
                                alias: r.alias.clone(),
                            },
                            _ => ParamValue::Text {
                                max_size: param.max_size,
                            },
                        },
                    })
                    .collect(),
                value: line_value(entry),
            })
            .collect();
        ContentLinePlan {
            model,
            lines,
            // A content-line codec imports no codec: its refusals are its own.
            totality: codec_totality::analyse(model, &mut codec_totality::Resolved(&[])),
            properties,
        }
    }
}

/// What one line of the property `entry` holds.
fn line_value(entry: &ContentLineEntry) -> LineValue {
    if let Some(separator) = &entry.separator {
        return LineValue::Values {
            separator: separator.clone(),
            text: entry.text,
            max_size: entry.max_size,
            max_values: entry.max_values,
        };
    }
    match entry.present_type() {
        SceType::String => LineValue::Text {
            text: entry.text,
            max_size: entry.max_size,
        },
        SceType::Enum(r) => LineValue::Enum {
            alias: r.alias.clone(),
        },
        SceType::Bool => LineValue::Bool,
        SceType::Uint64 => LineValue::Uint { wide: true },
        SceType::Int64 => LineValue::Int { wide: true },
        ty if ty.is_signed() => LineValue::Int { wide: false },
        _ => LineValue::Uint { wide: false },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::value_type::{
        ScopedCase, ScopedEnum, ScopedRecord, ScopedUnion, ScopedVariant, TypeScope, WrittenType,
    };

    fn ty(text: &str) -> ValueType {
        WrittenType::read(text)
            .and_then(WrittenType::bounded)
            .unwrap_or_else(|why| panic!("`{text}` is a type: {why:?}"))
    }

    fn variant(name: &str, value: i128) -> ScopedVariant {
        ScopedVariant {
            name: name.to_string(),
            value,
        }
    }

    fn record(name: &str, fields: &[(&str, &str)], scope: TypeScope) -> ScopedRecord {
        ScopedRecord {
            identity: name.to_string(),
            name: name.to_string(),
            fields: fields
                .iter()
                .map(|(id, text)| (id.to_string(), ty(text)))
                .collect(),
            scope,
            added: Default::default(),
            lineage: Default::default(),
            blobs: Default::default(),
        }
    }

    /// The types of docs/adr/0101 section 2.7: the enum `Color`, the records
    /// `Customer` and `Line`, and the union `Payment` of `card`, `cash` and
    /// `voucher`, each case's record named in the union's own document.
    fn order_scope() -> TypeScope {
        let mut colors = TypeScope::default();
        colors.enums.insert(
            "Color".to_string(),
            ScopedEnum {
                identity: String::new(),
                name: "paint_color".to_string(),
                variants: vec![variant("red", 0), variant("green", 1), variant("blue", 2)],
                underlying: SceType::Uint8,
                strict: true,
            },
        );
        let mut cases = TypeScope::default();
        cases.records.insert(
            "Card".to_string(),
            record(
                "order_card",
                &[("last4", "string[4]"), ("amount", "uint32")],
                TypeScope::default(),
            ),
        );
        cases.records.insert(
            "Voucher".to_string(),
            record(
                "order_voucher",
                &[("voucher_code", "bytes[4]")],
                TypeScope::default(),
            ),
        );
        let mut scope = colors.clone();
        scope.records.insert(
            "Customer".to_string(),
            record(
                "order_customer",
                &[("full_name", "string[24]"), ("vip", "bool")],
                TypeScope::default(),
            ),
        );
        scope.records.insert(
            "Line".to_string(),
            record(
                "order_line",
                &[
                    ("sku", "string[16]"),
                    ("quantity", "uint16"),
                    ("color", "enum:Color"),
                    ("note", "optional<string[8]>"),
                ],
                colors,
            ),
        );
        scope.unions.insert(
            "Payment".to_string(),
            ScopedUnion {
                identity: "order_payment".to_string(),
                name: "order_payment".to_string(),
                tag: "method".to_string(),
                tag_enum: "Method".to_string(),
                cases: vec![
                    ScopedCase {
                        variant: variant("card", 0),
                        record: Some("Card".to_string()),
                    },
                    ScopedCase {
                        variant: variant("cash", 1),
                        record: None,
                    },
                    ScopedCase {
                        variant: variant("voucher", 2),
                        record: Some("Voucher".to_string()),
                    },
                ],
                scope: cases,
            },
        );
        scope
    }

    fn shape(text: &str) -> CborShape {
        CborShape::of(&ty(text), &order_scope())
    }

    fn uint(bits: u32) -> CborShape {
        CborShape::Int {
            bits,
            signed: false,
        }
    }

    #[test]
    fn a_number_a_text_and_a_list_are_planned_as_their_type_states() {
        assert_eq!(
            shape("int8"),
            CborShape::Int {
                bits: 8,
                signed: true
            }
        );
        assert_eq!(shape("uint64"), uint(64));
        assert_eq!(shape("float32"), CborShape::Float { bits: 32 });
        assert_eq!(shape("bool"), CborShape::Bool);
        assert_eq!(shape("string[8]"), CborShape::Text { max: 8 });
        // An exact length is an entry's own, never a type's.
        assert_eq!(
            shape("bytes[4]"),
            CborShape::Bytes {
                max: 4,
                exact: false
            }
        );
        // An absent element of a list is written as `null`.
        assert_eq!(
            shape("list<optional<uint16>>[3]"),
            CborShape::List {
                elem: Box::new(CborShape::Nullable(Box::new(uint(16)))),
                max: 3,
                min: 0,
            }
        );
        assert_eq!(
            shape("list<list<uint8>[2]>[1..2]"),
            CborShape::List {
                elem: Box::new(CborShape::List {
                    elem: Box::new(uint(8)),
                    max: 2,
                    min: 0,
                }),
                max: 2,
                min: 1,
            }
        );
        assert_eq!(
            shape("enum:Color"),
            CborShape::Enum(CborEnum {
                alias: "Color".to_string(),
                name: "paint_color".to_string(),
                carrier: SceType::Uint8,
                closed: true,
            })
        );
        assert_eq!(shape("list<uint8>[4]").listed_record(), None);
    }

    #[test]
    fn a_record_is_planned_with_its_fields_in_the_order_of_their_encoded_keys() {
        let CborShape::Record(customer) = shape("record:Customer") else {
            panic!("a record")
        };
        assert_eq!(
            customer,
            CborRecord {
                alias: "Customer".to_string(),
                name: "order_customer".to_string(),
                fields: vec![
                    CborField {
                        id: "full_name".to_string(),
                        ty: ty("string[24]"),
                        optional: false,
                        shape: CborShape::Text { max: 24 },
                        default: None,
                    },
                    CborField {
                        id: "vip".to_string(),
                        ty: ty("bool"),
                        optional: false,
                        shape: CborShape::Bool,
                        default: None,
                    },
                ],
                // `vip` first: its encoding is shorter (docs/adr/0101, section
                // 2.8).
                by_key: vec![1, 0],
            }
        );
        // A field's enum is read in the record's own document, and an optional
        // field is planned as its element, its key left out where it is absent.
        let line = shape("list<record:Line>[4]");
        let line = line.listed_record().expect("a list of records");
        let written: Vec<&str> = line.fields_by_key().map(|f| f.id.as_str()).collect();
        assert_eq!(written, ["sku", "note", "color", "quantity"]);
        let color = &line.fields[2];
        assert!(matches!(&color.shape, CborShape::Enum(e) if e.alias == "Color"));
        let note = &line.fields[3];
        assert!(note.optional);
        assert_eq!(note.ty, ty("optional<string[8]>"));
        assert_eq!(note.shape, CborShape::Text { max: 8 });
    }

    /// A field a later revision of the record's schema added is planned with
    /// the deterministic CBOR of what a map that lacks its key reads: its
    /// default, the empty list for a list; a field of the first revision, and
    /// an optional field of any revision, with none (docs/adr/0044).
    #[test]
    fn a_field_a_later_revision_added_is_planned_with_what_its_missing_key_reads() {
        // The record names its enum in its own document.
        let mut own = TypeScope::default();
        own.enums.insert(
            "Level".to_string(),
            ScopedEnum {
                identity: String::new(),
                name: "level".to_string(),
                variants: vec![
                    variant("nominal", 0),
                    variant("high", 5),
                    variant("fault", -1),
                ],
                underlying: SceType::Int8,
                strict: true,
            },
        );
        let mut revised = record(
            "revised",
            &[
                ("id", "uint8"),
                ("gain", "int16"),
                ("mode", "enum:Level"),
                ("label", "string[4]"),
                ("blob", "bytes[4]"),
                ("on", "bool"),
                ("wide", "uint64"),
                ("ratio", "float32"),
                ("precise", "float64"),
                ("tags", "list<uint8>[2]"),
                ("memo", "optional<string[4]>"),
                ("extra", "optional<uint8>"),
            ],
            own,
        );
        let added = |since: u32, default: Option<&str>| crate::forge::value_type::AddedField {
            since,
            default: default.map(str::to_string),
        };
        revised.added = [
            ("gain", added(2, Some("-3"))),
            ("mode", added(2, Some("fault"))),
            ("label", added(2, Some("none"))),
            ("blob", added(3, Some("ab"))),
            ("on", added(2, Some("true"))),
            ("wide", added(2, Some("300"))),
            ("ratio", added(2, Some("0.5"))),
            ("precise", added(2, Some("1.5"))),
            ("tags", added(2, None)),
            ("memo", added(2, None)),
            ("extra", added(2, Some("7"))),
        ]
        .into_iter()
        .map(|(id, field)| (id.to_string(), field))
        .collect();
        let mut scope = TypeScope::default();
        scope.records.insert("Revised".to_string(), revised);
        let CborShape::Record(plan) = CborShape::of(&ty("record:Revised"), &scope) else {
            panic!("a record")
        };
        let default_of = |id: &str| {
            plan.fields
                .iter()
                .find(|f| f.id == id)
                .unwrap_or_else(|| panic!("the record holds `{id}`"))
                .default
                .clone()
        };
        // A field of the first revision: a map that lacks it is refused.
        assert_eq!(default_of("id"), None);
        // -3, major type 1 of argument 2; `fault`, the number -1 its variant
        // declares in the record's own enum.
        assert_eq!(default_of("gain"), Some(vec![0x22]));
        assert_eq!(default_of("mode"), Some(vec![0x20]));
        assert_eq!(
            default_of("label"),
            Some(vec![0x64, b'n', b'o', b'n', b'e'])
        );
        assert_eq!(default_of("blob"), Some(vec![0x42, b'a', b'b']));
        assert_eq!(default_of("on"), Some(vec![0xf5]));
        assert_eq!(default_of("wide"), Some(vec![0x19, 0x01, 0x2c]));
        // A float32 as the single, a float64 as the double, each its reader's
        // exact width.
        assert_eq!(
            default_of("ratio"),
            Some(vec![0xfa, 0x3f, 0x00, 0x00, 0x00])
        );
        assert_eq!(
            default_of("precise"),
            Some(vec![0xfb, 0x3f, 0xf8, 0, 0, 0, 0, 0, 0])
        );
        // A list a later revision added reads empty.
        assert_eq!(default_of("tags"), Some(vec![0x80]));
        // An optional field's missing key is how a writer of any revision
        // spells absence: it reads absent, a default it declares unread.
        assert_eq!(default_of("memo"), None);
        assert_eq!(default_of("extra"), None);
    }

    /// A decimal's default is the decimal fraction the runtime writes for it
    /// (docs/adr/0162, D8): an integer mantissa within 64 bits, a bignum of no
    /// leading zero byte past them, and an exponent of two bytes past scale 24.
    #[test]
    fn a_decimals_default_is_planned_as_its_decimal_fraction() {
        let decimal = |precision, scale| ty(&format!("decimal({precision}, {scale})"));
        assert!(matches!(shape("decimal(9, 2)"), CborShape::Decimal(d) if d.scale() == 2));
        let cases: [(u8, u8, &str, &[u8]); 8] = [
            (9, 2, "2.50", &[0xc4, 0x82, 0x21, 0x18, 0xfa]),
            (9, 2, "-2.50", &[0xc4, 0x82, 0x21, 0x38, 0xf9]),
            (9, 0, "0", &[0xc4, 0x82, 0x00, 0x00]),
            (
                38,
                25,
                "0.0000000000000000000000001",
                &[0xc4, 0x82, 0x38, 0x18, 0x01],
            ),
            (
                20,
                0,
                "18446744073709551615",
                &[
                    0xc4, 0x82, 0x00, 0x1b, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
                ],
            ),
            (
                20,
                0,
                "18446744073709551616",
                &[0xc4, 0x82, 0x00, 0xc2, 0x49, 1, 0, 0, 0, 0, 0, 0, 0, 0],
            ),
            (
                20,
                0,
                "-18446744073709551616",
                &[
                    0xc4, 0x82, 0x00, 0x3b, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
                ],
            ),
            (
                20,
                0,
                "-18446744073709551617",
                &[0xc4, 0x82, 0x00, 0xc3, 0x49, 1, 0, 0, 0, 0, 0, 0, 0, 0],
            ),
        ];
        let scope = TypeScope::default();
        for (precision, scale, text, bytes) in cases {
            assert_eq!(
                default_cbor(&decimal(precision, scale), text, &scope).as_deref(),
                Some(bytes),
                "{text}"
            );
        }
        // Another spelling is no value of the type.
        assert_eq!(default_cbor(&decimal(9, 2), "2.5", &scope), None);
    }

    #[test]
    fn a_union_is_planned_with_each_case_by_its_variant_and_its_record() {
        let CborShape::Union(payment) = shape("union:Payment") else {
            panic!("a union")
        };
        assert_eq!(payment.alias, "Payment");
        assert_eq!(payment.name, "order_payment");
        let cases: Vec<(&str, i128, Option<&str>)> = payment
            .cases
            .iter()
            .map(|c| {
                (
                    c.variant.as_str(),
                    c.number,
                    c.record.as_ref().map(|r| r.name.as_str()),
                )
            })
            .collect();
        assert_eq!(
            cases,
            [
                ("card", 0, Some("order_card")),
                ("cash", 1, None),
                ("voucher", 2, Some("order_voucher")),
            ]
        );
        let card = payment.cases[0].record.as_ref().expect("a record");
        let written: Vec<&str> = card.fields_by_key().map(|f| f.id.as_str()).collect();
        assert_eq!(written, ["last4", "amount"]);
        // An optional union, as a list's element, is the union or `null`.
        assert_eq!(
            shape("list<optional<union:Payment>>[2]"),
            CborShape::List {
                elem: Box::new(CborShape::Nullable(Box::new(CborShape::Union(payment)))),
                max: 2,
                min: 0,
            }
        );
    }

    #[test]
    fn what_the_scope_does_not_resolve_is_named_and_a_record_that_holds_itself_ends() {
        assert_eq!(
            shape("record:Nope"),
            CborShape::Unresolved {
                what: "Nope".to_string()
            }
        );
        assert_eq!(
            shape("list<enum:Nope>[2]"),
            CborShape::List {
                elem: Box::new(CborShape::Unresolved {
                    what: "Nope".to_string()
                }),
                max: 2,
                min: 0,
            }
        );
        // A case whose record the union's document does not resolve.
        let mut scope = order_scope();
        if let Some(payment) = scope.unions.get_mut("Payment") {
            payment.scope.records.remove("Voucher");
        }
        assert_eq!(
            CborShape::of(&ty("union:Payment"), &scope),
            CborShape::Unresolved {
                what: "Voucher".to_string()
            }
        );
        // A record that holds itself through a list of itself.
        let inner = record(
            "node",
            &[("next", "list<record:Node>[2]")],
            TypeScope::default(),
        );
        let mut own = TypeScope::default();
        own.records.insert("Node".to_string(), inner);
        let mut scope = TypeScope::default();
        scope.records.insert(
            "Node".to_string(),
            record("node", &[("next", "list<record:Node>[2]")], own),
        );
        let CborShape::Record(node) = CborShape::of(&ty("record:Node"), &scope) else {
            panic!("a record")
        };
        assert_eq!(
            node.fields[0].shape,
            CborShape::List {
                elem: Box::new(CborShape::Unresolved {
                    what: "Node".to_string()
                }),
                max: 2,
                min: 0,
            }
        );
    }

    #[test]
    fn a_map_of_text_keys_is_written_shortest_key_first_then_by_its_bytes() {
        assert_eq!(
            text_key_order(["author", "seq", "id", "zz", "ab"]),
            vec![4, 2, 3, 1, 0]
        );
        // Past 23 bytes a text's head is two bytes: still the shorter first.
        let long = "a".repeat(24);
        let short = "b".repeat(23);
        assert_eq!(text_key_order([long.as_str(), short.as_str()]), vec![1, 0]);
        assert!(text_key_order(std::iter::empty::<&str>()).is_empty());
    }

    #[test]
    fn an_entry_is_planned_as_its_present_type_and_states_its_exact_length() {
        let label = crate::document_source::DocumentLabel {
            identifier: "t",
            diagnostic_label: ".scxml-fixture",
        };
        let xml = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                       sce:kind="codec" sce:encoding="cbor" sce:codec-format="2" name="t">
                 <datamodel>
                 <data id="raw" sce:type="bytes" sce:direction="in"/>
                 <data id="tag" sce:type="bytes" sce:key="3" sce:length="4" sce:direction="out"/>
                 <data id="blob" sce:type="optional&lt;bytes[8]&gt;" sce:key="1" sce:direction="out"/>
                 <data id="n" sce:type="uint16" sce:key="2" sce:direction="out"/>
               </datamodel></scxml>"#;
        let Ok(Some(crate::forge::model::ForgeDocument::Codec(m))) =
            crate::forge::parser::parse_forge(xml, label)
        else {
            panic!("the fixture is a codec document")
        };
        let items = cbor_items(&m, &TypeScope::default());
        let planned: Vec<(&str, bool, CborShape)> = items
            .iter()
            .map(|item| (item.entry.id.as_str(), item.required, item.value.clone()))
            .collect();
        assert_eq!(
            planned,
            vec![
                (
                    "tag",
                    true,
                    CborShape::Bytes {
                        max: 4,
                        exact: true
                    }
                ),
                (
                    "blob",
                    false,
                    CborShape::Bytes {
                        max: 8,
                        exact: false
                    }
                ),
                ("n", true, uint(16)),
            ]
        );
        assert_eq!(entry_key_order(&m.cbor_entries), vec![1, 2, 0]);
    }

    /// A parent may set each one-bit flag the value presents, whatever form the
    /// number of its carrier is written in: a chain names the flag its entries
    /// end on among them ([`ListWrite::ends`]). A flag of more bits is none.
    #[test]
    fn a_one_bit_flag_of_a_carrier_of_any_size_is_one_a_parent_may_set() {
        for size in ["16", "vle", "quic-varint"] {
            let label = crate::document_source::DocumentLabel {
                identifier: "t",
                diagnostic_label: ".scxml-fixture",
            };
            let xml = format!(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                          sce:kind="codec" sce:default-endian="big" name="t"><datamodel>
                     <sce:flags id="head" sce:type="uint16" sce:byte="0" sce:bit-size="{size}">
                       <sce:flag name="code" bit="0" width="7"/>
                       <sce:flag name="Z" bit="7"/>
                     </sce:flags>
                   </datamodel></scxml>"#
            );
            let Ok(Some(crate::forge::model::ForgeDocument::Codec(m))) =
                crate::forge::parser::parse_forge(&xml, label)
            else {
                panic!("{size}: the fixture is a codec document")
            };
            let plan = EncodePlan::of(&m, &[]);
            let settable: Vec<(&str, &str)> = plan
                .overridable
                .iter()
                .map(|(carrier, flag)| (carrier.id.as_str(), flag.name.as_str()))
                .collect();
            assert_eq!(settable, [("head", "Z")], "{size}");
        }
    }
}
