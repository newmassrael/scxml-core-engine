// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Whether a codec's encode can refuse a value, and why (docs/adr/0065 §2).
//!
//! An encode is a printer. Over its abstract syntax (the source a value
//! presents, docs/adr/0058 §1) it is total exactly when every value the
//! abstract syntax admits has a frame. Where the abstract syntax is wider than
//! the encodable set, the encode refuses the difference: a length past the
//! field that carries it, a flag that disagrees with the presence it announces.
//! This module names each of
//! those places, element by element, from the codec model and its roles alone,
//! so it is the one statement of when an encode can refuse. A codec's
//! declaration (`sce:encode-may-fail`) is held to it before any backend renders
//! (docs/adr/0065 §3), and the Rust encode writes a refusal exactly where it
//! names one ([`Totality::require`]).
//!
//! A conversion that cannot fail is not a refusal: a length or a count widens
//! into a 64-bit field on every target (docs/adr/0065 §5), a count bounded by
//! its list's `max-count` fits a field that holds the bound, and a codec's own
//! tag fits the bits it is written into: an arm's is declared there, and a
//! default arm holds an [`UnknownTag`] (docs/adr/0065 §6 R3). The tag a body
//! holds for a flag of the codec that holds it may not: the body's default arm
//! holds any tag of the byte its caller hands it, which a narrower flag refuses
//! ([`codec_roles::TagPastFlag`]). A list is no refusal either: its
//! source presents it as a `BoundedIter`, which holds no more entries than the
//! list's bound ([`list_bound`], docs/adr/0065 §6 R2). Nor is a bounded `bytes`
//! or `string` field: its source presents a `Bytes` or `Text` within the field's
//! bound, so a length derived from it fits what that bound fits
//! ([`byte_bound`], docs/adr/0077 §3). Nor is the encoded length of a body
//! (`sce:length-from`) whose codec has a largest frame its field holds: the
//! frame a body encodes to is no longer than its codec's largest
//! ([`Imports::codec_largest_encoded_bytes`], docs/adr/0065 §6 R9).

use crate::forge::import_context::ImportContext;
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::fmt;

use crate::forge::codec_constraints::{flag_bits, held_values, ValueRule};
use crate::forge::codec_end::{self, EndImports, Followed};
use crate::forge::codec_roles::{
    self, CodecRoles, Derivation, Determined, ElementId, InputImports, Role,
};
use crate::forge::codec_size::{self, Unbounded};
use crate::forge::encode_plan::{CborItem, CborRecord, CborShape};
use crate::forge::error::{ForgeError, ValidationError};

use crate::forge::model::{
    BitSize, CodecEncoding, CodecField, CodecModel, CodecVariant, ContentLineEntry,
    ContentLineModel, LengthBound, SceType, QUIC_VARINT_MAX,
};
use crate::forge::value_type::TypeScope;

/// What an encode refuses a value with: the `CodecError` it returns, or a codec
/// it holds refusing first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RefusalKind {
    /// A length or a count past the field or bits that carry it, a length the
    /// wire holds less an offset (`sce:length-arith`) that would be negative,
    /// or the tag a body's `<sce:default>` arm holds past the bits of the flag
    /// it is written into.
    LengthOutOfRange,
    /// A gated field whose presence disagrees with a gate the encoder cannot
    /// derive.
    PresentIfMismatch,
    /// Two things a value says of one number disagree.
    InconsistentSource,
    /// A 64-bit `quic-varint` field the source presents, whose value may be
    /// past the sixty-two bits its encoding carries (docs/adr/0198 D5). The
    /// encode answers it with the failure a decode answers a variable-length
    /// integer past its width with.
    VarintOutOfRange,
    /// A CBOR text or byte string past its `sce:max-size`, an enum value no
    /// unsigned integer carries, or a list of fewer records than its lower
    /// count.
    CborOutOfRange,
    /// A CBOR byte string of another length than its `sce:length`.
    CborWrongLength,
    /// A content-line value its line cannot carry: past its size, a control
    /// character, a variant with no text.
    LineBadValue,
    /// A content-line list or property a line requires, absent.
    LineRequiredMissing,
    /// A repeated content-line property of more lines than its
    /// `sce:max-count`.
    LineTooMany,
    /// A value a grammar codec's printer has no text for: one outside the
    /// language its token reads where it is printed, or a case no alternative
    /// reads (docs/adr/0163, D4).
    NotInLanguage,
    /// A value outside the range the document narrows an integer field to
    /// (`sce:range`, docs/adr/0100 §6), refused with the failure a decode
    /// answers the same value with, or outside the numbers the bits of its
    /// field hold, where the field has fewer than its type (docs/adr/0095,
    /// amendment of 2026-12-25), which no frame a decode reads holds.
    ValueOutOfRange,
    /// A byte string the document states holds a byte that is not zero
    /// (`sce:nonzero`, docs/adr/0100 §6) that is empty or all zero.
    BytesAllZero,
    /// A value a held codec reads to the end of the frame with, where another
    /// read follows it in the value: an entry of a list or a chain but its
    /// last, or an element a read follows ([`crate::forge::codec_end`],
    /// docs/adr/0102, amendment of 2026-12-22). Its decode would read the
    /// octets after it as its own.
    ReadToEndNotLast,
    /// A codec this one holds refuses.
    Child,
}

impl RefusalKind {
    /// The `CodecError` variant the encode returns, or `None` for a refusal
    /// a child returns itself.
    pub fn error_variant(self) -> Option<&'static str> {
        Some(match self {
            RefusalKind::LengthOutOfRange => "LengthOutOfRange",
            RefusalKind::PresentIfMismatch => "PresentIfMismatch",
            RefusalKind::InconsistentSource => "InconsistentSource",
            RefusalKind::VarintOutOfRange => "VleWidthOverflow",
            RefusalKind::CborOutOfRange => "CborOutOfRange",
            RefusalKind::CborWrongLength => "CborWrongLength",
            RefusalKind::LineBadValue => "LineBadValue",
            RefusalKind::LineRequiredMissing => "LineRequiredMissing",
            RefusalKind::LineTooMany => "LineTooMany",
            RefusalKind::NotInLanguage => "NotInLanguage",
            RefusalKind::ValueOutOfRange => "ValueOutOfRange",
            RefusalKind::BytesAllZero => "BytesAllZero",
            RefusalKind::ReadToEndNotLast => "ReadToEndNotLast",
            RefusalKind::Child => return None,
        })
    }
}

impl fmt::Display for RefusalKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(
            self.error_variant()
                .unwrap_or("a refusal of a codec it holds"),
        )
    }
}

/// One place an encode can refuse a value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub kind: RefusalKind,
    /// The element, as the codec names it: a field id, `carrier.flag`, an
    /// entry id, `<variant>`, or the import alias of a codec it holds.
    pub element: String,
    /// What the value can say that the encoding cannot carry.
    pub reason: String,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "`{}`: {} ({})", self.element, self.reason, self.kind)
    }
}

/// Every place the encode of one codec can refuse a value, in the order the
/// encode meets them.
#[derive(Debug, Default)]
pub struct Totality {
    refusals: Vec<Refusal>,
    /// The refusals an emitter has written, by kind and element: an emitter
    /// that writes one this analysis does not name, or names one it never
    /// writes, disagrees with the one statement of when the encode refuses.
    written: RefCell<BTreeSet<(RefusalKind, String)>>,
}

impl Totality {
    /// Whether the encode refuses no value.
    pub fn is_total(&self) -> bool {
        self.refusals.is_empty()
    }

    /// The places the encode can refuse a value.
    pub fn refusals(&self) -> &[Refusal] {
        &self.refusals
    }

    /// Whether the encode refuses at `element` with `kind`.
    pub fn refuses(&self, kind: RefusalKind, element: &str) -> bool {
        self.refusals
            .iter()
            .any(|r| r.kind == kind && r.element == element)
    }

    /// The `CodecError::…` an emitter writes where the encode refuses at
    /// `element` with `kind`, recorded as written.
    ///
    /// Panics when this analysis names no such refusal: the emitter is about
    /// to write a refusal of a codec the analysis calls total, or one the
    /// declaration was not held to. That is a defect of the generator, not of
    /// the document.
    pub fn require(&self, kind: RefusalKind, element: &str) -> String {
        assert!(
            self.refuses(kind, element),
            "the encode writes a {kind} refusal at `{element}` that the totality analysis \
             does not name (docs/adr/0065 §2)"
        );
        self.written
            .borrow_mut()
            .insert((kind, element.to_string()));
        match kind.error_variant() {
            Some(variant) => format!("CodecError::{variant}"),
            None => String::new(),
        }
    }

    /// Record that a value of the encode's interface is held by its own type to
    /// what this analysis names at `element` with `kind`, so the emitter has no
    /// test of it to write: a number the bits of its field do not hold is made
    /// by no constructor of a printed Python value's class
    /// (`sce_forge_runtime.bounded.BoundedInt`).
    ///
    /// Panics where this analysis names no such refusal, as [`Self::require`]
    /// does.
    pub fn held_by_type(&self, kind: RefusalKind, element: &str) {
        assert!(
            self.refuses(kind, element),
            "a type holds a value to a {kind} refusal at `{element}` that the totality \
             analysis does not name (docs/adr/0065 §2)"
        );
        self.written
            .borrow_mut()
            .insert((kind, element.to_string()));
    }

    /// Panics when a refusal this analysis names was never written by the
    /// emitter that rendered the encode ([`Self::require`]) and is held by no
    /// type of the value ([`Self::held_by_type`]). Called once the
    /// encode is rendered.
    pub fn assert_all_written(&self, codec: &str) {
        let written = self.written.borrow();
        for r in &self.refusals {
            assert!(
                written.contains(&(r.kind, r.element.clone())),
                "codec `{codec}`: the totality analysis names {r}, which the encode never \
                 writes (docs/adr/0065 §2)"
            );
        }
    }
}

/// What the analysis asks of the codecs and types a codec imports.
pub trait Imports: InputImports + EndImports {
    /// Whether the encode of the codec imported as `alias` can refuse.
    fn codec_may_fail(&mut self, alias: &str) -> bool;
    /// The most bytes any value of the codec imported as `alias` encodes to,
    /// or why it has no such number: [`codec_size::largest_encoded_bytes`], the
    /// one statement of a codec's largest frame that refuses where it cannot
    /// be sure. `None` where the alias names no codec the build could read,
    /// one that closes a cycle of imports among them. What the encoded length
    /// of a body is bounded by (docs/adr/0065 §6 R9).
    fn codec_largest_encoded_bytes(&mut self, alias: &str) -> Option<Result<u64, Unbounded>>;
    /// The enums, records and unions the codec's aliases name, each record and
    /// union in the scope of its own document, as the one type grammar reads
    /// them: what a CBOR entry's shape is read in
    /// ([`crate::forge::encode_plan::CborShape`]). An alias that did not
    /// resolve is absent.
    fn type_scope(&mut self) -> TypeScope;
}

/// The imports a codec's generation resolved: each codec import says whether
/// its encode can refuse, and each enum, event-schema and union import the
/// type it declares.
pub struct Resolved<'a>(pub &'a [ImportContext]);

impl InputImports for Resolved<'_> {
    fn declared(&mut self, alias: &str) -> Option<codec_roles::ImportDeclares> {
        codec_roles::Contexts(self.0).declared(alias)
    }

    fn says_input(&mut self, alias: &str, input: &str) -> bool {
        codec_roles::Contexts(self.0).says_input(alias, input)
    }

    fn says_input_partly(&mut self, alias: &str, input: &str) -> bool {
        codec_roles::Contexts(self.0).says_input_partly(alias, input)
    }

    fn entry_shape(&mut self, alias: &str) -> Option<codec_roles::EntryShape> {
        codec_roles::Contexts(self.0).entry_shape(alias)
    }
}

impl EndImports for Resolved<'_> {
    fn codec_may_read_to_end(&mut self, alias: &str) -> bool {
        self.0
            .iter()
            .any(|i| i.alias == alias && i.kind == "codec" && i.codec_may_read_to_end)
    }
}

impl Imports for Resolved<'_> {
    fn codec_may_fail(&mut self, alias: &str) -> bool {
        self.0
            .iter()
            .any(|i| i.alias == alias && i.kind == "codec" && i.codec_source_can_refuse)
    }

    fn codec_largest_encoded_bytes(&mut self, alias: &str) -> Option<Result<u64, Unbounded>> {
        self.0
            .iter()
            .find(|i| i.alias == alias && i.kind == "codec")
            .and_then(|i| i.codec_largest_encoded_bytes.clone())
    }

    fn type_scope(&mut self) -> TypeScope {
        crate::forge::import_context::import_type_scope(self.0)
    }
}

/// Whether the encode of `m`, whose imports are resolved as `imports`, can
/// refuse a value.
pub fn may_fail(m: &CodecModel, imports: &[ImportContext]) -> bool {
    !analyse(m, &mut Resolved(imports)).is_total()
}

/// Hold `m`'s statement of its encode's totality (`sce:encode-may-fail`) to
/// the refusals the encode has (docs/adr/0065 §3): a codec that states it is
/// total and refuses somewhere is refused at the first place it refuses, and
/// one that states it may fail and refuses nowhere is refused at its root.
///
/// A CBOR entry is judged by the shape of its type at every depth
/// (docs/adr/0101, section 5.2), whether or not a printer lowers it yet.
pub fn check(m: &CodecModel, imports: &[ImportContext]) -> Result<(), ForgeError> {
    // docs/adr/0163, D2 and D3: a grammar is held to its checks and its
    // bindings before its refusals are counted, which a grammar refused has
    // none of.
    if m.encoding == CodecEncoding::Grammar {
        crate::forge::grammar::plan(m, &crate::forge::import_context::import_type_scope(imports))?;
    }
    let totality = analyse(m, &mut Resolved(imports));
    match (m.encode_may_fail, totality.refusals().first()) {
        (false, Some(r)) => Err(
            ForgeError::from(ValidationError::CodecUndeclaredEncodeRefusal {
                codec: m.name.clone(),
                element: r.element.clone(),
                kind: r.kind.to_string(),
                reason: r.reason.clone(),
            })
            .at_line(element_line(m, &r.element)),
        ),
        (true, None) => Err(
            ForgeError::from(ValidationError::CodecEncodeMayFailWithoutRefusal {
                codec: m.name.clone(),
            })
            .at_line(m.source_location.as_ref().and_then(|l| l.line)),
        ),
        _ => Ok(()),
    }
}

/// Hold a codec's lists to the law that a walk moves (docs/adr/0077 §7): a list
/// that states no `max-count` and whose entry can take no bytes is refused at
/// its field, since no frame ends its walk.
pub fn check_lists_move(codec: &crate::forge::codec_size::SizedCodec) -> Result<(), ForgeError> {
    match crate::forge::codec_size::list_that_cannot_move(codec) {
        Some(field) => Err(ForgeError::from(ValidationError::CodecListCannotMove {
            codec: codec.model.name.clone(),
            field: field.id.clone(),
        })
        .at_line(element_line(&codec.model, &field.id))),
        None => Ok(()),
    }
}

/// The row an element of `m` is declared at: a field's (or a flag's carrier's),
/// a CBOR or content-line entry's, the root's for anything else.
fn element_line(m: &CodecModel, element: &str) -> Option<u32> {
    let field = element.split('.').next().unwrap_or(element);
    m.fields
        .iter()
        .find(|f| f.id == field)
        .and_then(|f| f.line)
        .or_else(|| {
            m.content_line
                .iter()
                .flat_map(|c| c.entries.iter())
                .find(|e| e.id == element)
                .and_then(|e| e.line)
        })
        .or_else(|| {
            m.cbor_entries
                .iter()
                .find(|e| e.id == element)
                .and_then(|e| e.line)
        })
        .or_else(|| m.source_location.as_ref().and_then(|l| l.line))
}

/// The places the encode of `m` can refuse a value.
pub fn analyse(m: &CodecModel, imports: &mut dyn Imports) -> Totality {
    let mut refusals = Vec::new();
    match m.encoding {
        CodecEncoding::Positional => positional(m, imports, &mut refusals),
        CodecEncoding::Cbor => {
            let scope = imports.type_scope();
            cbor(
                &crate::forge::encode_plan::cbor_items(m, &scope),
                &mut refusals,
            );
        }
        CodecEncoding::ContentLine => {
            if let Some(model) = &m.content_line {
                content_line(model, &mut refusals);
            }
        }
        // docs/adr/0163, D4: the places the printer has no text for a value.
        CodecEncoding::Grammar => {
            refusals.extend(crate::forge::grammar::refusals(m, &imports.type_scope()));
        }
    }
    Totality {
        refusals,
        written: RefCell::default(),
    }
}

// ── Positional ────────────────────────────────────────────────────────

/// Why a derived number has no largest value.
#[derive(Debug, Clone, PartialEq, Eq)]
enum NoBound {
    /// What it measures states no bound in its type: a byte string or a text
    /// with no `sce:max-size`, a list with no `max-count`.
    Unstated,
    /// A body it is the encoded length of has no largest frame, for the reason
    /// its codec's size gives ([`codec_size::held_bytes`]).
    Body(Unbounded),
}

/// The largest value a derived number can take, or why what it measures is
/// unbounded in the abstract syntax.
fn number_bound(
    m: &CodecModel,
    by: &Derivation,
    imports: &mut dyn Imports,
) -> Result<u64, NoBound> {
    let stated = |bound: Option<u64>| bound.ok_or(NoBound::Unstated);
    match by {
        // A list is counted against its bound before its count is derived, so
        // the count never exceeds the largest of the bounds it is shared by. A
        // list with no bound leaves the count unbounded.
        Derivation::CountOf { lists } => stated(
            lists
                .iter()
                .map(|id| {
                    m.fields
                        .iter()
                        .find(|f| &f.id == id)
                        .and_then(|f| list_bound(f, &m.fields))
                })
                .collect::<Option<Vec<u64>>>()
                .and_then(|counted| counted.into_iter().max()),
        ),
        // An input is one bit (docs/adr/0065 §6 R4a).
        Derivation::BoundInput { .. } => Ok(1),
        // A length is the content's, which its type holds within its bound
        // (docs/adr/0077 §3), less the offset the wire subtracts. A content
        // without such a bound leaves the number unbounded.
        Derivation::LengthOf { contents } => stated(
            contents
                .iter()
                .map(|c| {
                    m.fields
                        .iter()
                        .find(|f| f.id == c.field)
                        .and_then(|f| byte_bound(f, &m.fields))
                        .and_then(|b| b.max?.checked_add_signed(-i64::from(c.arith)))
                })
                .collect::<Option<Vec<u64>>>()
                .and_then(|carried| carried.into_iter().max()),
        ),
        // An encoded length is the frame the body's codec writes, which is no
        // longer than the largest frame of that codec (docs/adr/0065 §6 R9):
        // the largest of them where several bodies share the number. A body
        // whose codec has no largest frame leaves the number unbounded, and
        // says which of its fields does.
        Derivation::EncodedLengthOf { bodies } => {
            let mut largest = 0u64;
            for body in bodies {
                let alias = m
                    .fields
                    .iter()
                    .find(|f| &f.id == body)
                    .and_then(|f| f.embed_body_alias.as_deref())
                    .ok_or(NoBound::Unstated)?;
                let held = imports.codec_largest_encoded_bytes(alias);
                let bytes = codec_size::held_bytes(&format!("field '{body}'"), alias, held)
                    .map_err(NoBound::Body)?;
                largest = largest.max(bytes);
            }
            Ok(largest)
        }
        _ => Err(NoBound::Unstated),
    }
}

/// The bounds a `bytes` or `string` field's value is held to by its type: the
/// `length-ref` or `tail` field's [`LengthBound`] (docs/adr/0077 §1), whose
/// largest length is the field's bound ([`CodecField::bound`]), or `None` where
/// the language states none or one past what a `usize` holds on every target.
/// The Rust source, parts, borrowed and owned forms then hold the field as a
/// `Bytes` or `Text` of these bounds (§3), so a value outside them is not one the
/// source can present; a field with no bound is `{ usize::MAX }`, as a list with
/// none is, so there is one shape and no bare slice (§7).
///
/// The one statement of which fields carry their bound in their type: the
/// analysis reads it to drop the refusals the type makes impossible, and the
/// Rust emitter reads it to name the type. `None` only for a field that holds
/// no length.
pub fn byte_bound(field: &CodecField, fields: &[CodecField]) -> Option<LengthBound> {
    if !matches!(field.sce_type, SceType::Bytes | SceType::String)
        || !matches!(field.bit_size, BitSize::Tail | BitSize::LengthRef { .. })
    {
        return None;
    }
    // The bound the type holds is the language's largest length, as
    // [`CodecField::bound`] states it, or, for a bound the build that compiles
    // the tree fixes (docs/adr/0222), the most the build may give it: every
    // proof made of the type holds whatever the build gives, and the type names
    // the constant ([`LengthBound::late`]).
    field.length_bound(fields).map(|b| LengthBound {
        max: b.max.filter(|max| *max <= u64::from(u32::MAX)),
        ..b
    })
}

/// Whether the wire's `length - arith` of the content `field` is never negative
/// because its type holds at least `arith` bytes, for a positive `arith` (an
/// `sce:length-arith` of `+1`, docs/adr/0077 §3). The analysis reads it to drop
/// the refusal and the Rust emitter to subtract without a check.
pub fn held_to_offset(field: &CodecField, fields: &[CodecField], arith: i32) -> bool {
    arith > 0 && byte_bound(field, fields).is_some_and(|b| b.min >= u64::from(arith.unsigned_abs()))
}

/// The number of entries the list `field` is held to: its bound
/// ([`CodecField::bound`]), what its `max-count` or `max-depth` states met with
/// what the field that carries its count can say, or `None` where the protocol
/// states none (docs/adr/0077 §7). A list with none is refused past no count,
/// and stored only at a capacity or by a profile whose list grows. `fields` is
/// the codec's field list.
pub fn list_bound(field: &CodecField, fields: &[CodecField]) -> Option<u64> {
    field.bound(fields)
}

/// The fewest entries the list `field` holds where it is present: one for a
/// chain closed by an entry flag, whose every entry but the last has the flag
/// set (docs/adr/0065 §6 R7), and none for any other list.
pub fn list_least(field: &CodecField) -> u64 {
    match &field.bit_size {
        BitSize::TlvChain {
            terminate_on: crate::forge::model::TlvTerminateStrategy::EntryFlag { .. },
            ..
        } => 1,
        _ => 0,
    }
}

/// Whether a Rust view holds the list `field` as its first entry and the list
/// after it (docs/adr/0180, D6): a list of one entry or more ([`list_least`])
/// the view's default holds, since a view needs a default and a list of one
/// entry or more has none. The scan of such a list keeps the first entry it
/// reads.
///
/// The view's default holds a list that is always present, and one an arm its
/// default starts in holds (`codec_roles::GateGroup::default_arms`,
/// docs/adr/0065 §6 R4c). It holds no other gated list, whose absence is the
/// default, and the chain a group refines by its memberships is held as each
/// arm says and not as the list alone. `fields` and `groups` are the codec's.
pub fn held_by_its_first_entry(
    field: &CodecField,
    fields: &[CodecField],
    groups: &[codec_roles::GateGroup],
) -> bool {
    if list_least(field) == 0 {
        return false;
    }
    if field.present_if.is_none() {
        return true;
    }
    groups.iter().any(|group| {
        group.chain() != Some(field.id.as_str())
            && group
                .default_arms(fields)
                .iter()
                .any(|arm| arm.fields.contains(&field.id))
    })
}

/// The width in bits of an unsigned integer type, or `None` for another type.
fn unsigned_bits(ty: &SceType) -> Option<u32> {
    Some(match ty {
        SceType::Uint8 => 8,
        SceType::Uint16 => 16,
        SceType::Uint32 => 32,
        SceType::Uint64 => 64,
        _ => return None,
    })
}

/// How many bits of a number that is never negative, a length or a count, the
/// integer field `field` carries: the bits a frame holds of it
/// (`CodecField::held_bits`), less the sign of a signed one. `None` for a
/// field of another type.
pub fn magnitude_bits(field: &CodecField) -> Option<u32> {
    let held = field.held_bits()?;
    Some(held.saturating_sub(u32::from(field.sce_type.is_signed())))
}

/// The largest value the field `field` carries, every bit of
/// `magnitude_bits` set, or `None` for a field of another type. The one
/// statement of the bound a derived number is checked against before it is
/// written into the field, which every backend's encode reads
/// (docs/adr/0065 §5): a number past it is one whose low bits alone would
/// reach the frame.
pub fn largest_held(field: &CodecField) -> Option<u64> {
    magnitude_bits(field).map(mask_of)
}

/// [`largest_held`] where it is smaller than the largest value of the field's
/// type, so that a number the type holds may still be past the field.
pub fn largest_held_below_type(field: &CodecField) -> Option<u64> {
    let held = largest_held(field)?;
    let (_, of_type) = field.sce_type.int_value_range()?;
    (i128::from(held) < of_type).then_some(held)
}

/// Whether a derived number (a `usize`) at most `bound` always fits a field
/// that carries at most `largest` ([`largest_held`]): an unsigned field of 64
/// bits holds every `usize` on every target Rust supports (docs/adr/0065 §5),
/// and another holds a number whose bound is no larger than its own.
pub fn number_fits(largest: Option<u64>, bound: Option<u64>) -> bool {
    match (largest, bound) {
        (Some(u64::MAX), _) => true,
        (Some(largest), Some(bound)) => bound <= largest,
        _ => false,
    }
}

/// The largest value of `bits` bits.
fn mask_of(bits: u32) -> u64 {
    flag_bits(0, bits)
}

/// The bit-range a variant's tag is read from, when it is one: a flag of the
/// peeked byte or of the carrier field.
fn tag_flag<'m>(
    variant: &'m CodecVariant,
    fields: &'m [CodecField],
) -> Option<&'m crate::forge::model::FlagDef> {
    match (&variant.peek_byte, &variant.tag_flag) {
        (Some(peek), Some(flag)) => peek.flags.iter().find(|f| &f.name == flag),
        (None, Some(flag)) => variant
            .tag_field
            .as_ref()
            .and_then(|id| fields.iter().find(|f| &f.id == id))
            .and_then(|carrier| carrier.flags.iter().find(|f| &f.name == flag)),
        _ => None,
    }
}

/// The type a variant's tag is held in: the width of the bit-range it is read
/// from, or the carrier field's own type.
pub fn tag_type(m: &CodecModel) -> SceType {
    m.variant.as_ref().map_or(SceType::Uint8, |variant| {
        variant_tag_type(variant, &m.fields)
    })
}

/// [`tag_type`] of the variant `variant` of a codec whose fields are `fields`:
/// of an imported codec too, which its importer holds as those two.
pub fn variant_tag_type(variant: &CodecVariant, fields: &[CodecField]) -> SceType {
    match tag_flag(variant, fields) {
        Some(def) => match def.width.max(1) {
            0..=8 => SceType::Uint8,
            9..=16 => SceType::Uint16,
            17..=32 => SceType::Uint32,
            _ => SceType::Uint64,
        },
        None => variant
            .tag_field
            .as_ref()
            .and_then(|id| fields.iter().find(|f| &f.id == id))
            .map_or(SceType::Uint8, |carrier| carrier.sce_type.clone()),
    }
}

/// The tags a variant's default arm may hold (docs/adr/0065 §6 R3): each value
/// inside the bits the tag is read from and outside every arm's tag.
///
/// The arm holds its tag as a type that admits these values and no other, so a
/// default arm is written as it is and read back as the default arm. Its encode
/// has nothing to refuse, and the analysis names no refusal for the tag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownTag {
    /// The type the tag is held in ([`tag_type`]).
    pub ty: SceType,
    /// The bits the tag is read from: the bit-range's width, or the type's.
    pub bits: u32,
    /// The tags the arms name, which a default arm may not hold, in the order
    /// the document declares them. An arm under a build feature is among them in
    /// every build: a build without the feature refuses its tag on decode, and
    /// the default arm never holds it.
    pub known: Vec<u64>,
    /// The refusals of the variant, each `(mask, value)`: no tag one of them
    /// covers is one a default arm holds in every build (docs/adr/0100 §2.3).
    /// A refusal under a build feature is among them: a build with the feature
    /// refuses its tags, so a tag the default arm holds in every build is
    /// outside it.
    pub refused: Vec<(u64, u64)>,
}

impl UnknownTag {
    /// The largest tag the bits hold.
    pub fn max(&self) -> u64 {
        mask_of(self.bits)
    }

    /// The largest tag the bits hold, when it is smaller than the largest value
    /// of the type, so that a tag of the type can be past it.
    pub fn max_below_type(&self) -> Option<u64> {
        let type_bits = unsigned_bits(&self.ty).unwrap_or(64);
        (self.bits < type_bits).then(|| self.max())
    }

    /// Whether `tag` is one a default arm may hold in every build.
    pub fn admits(&self, tag: u64) -> bool {
        tag <= self.max()
            && !self.known.contains(&tag)
            && !self
                .refused
                .iter()
                .any(|&(mask, value)| tag & mask == value)
    }

    /// The known tags as runs of consecutive values, each `(first, last)`, in
    /// ascending order: a backend writes a run as one range.
    pub fn known_runs(&self) -> Vec<(u64, u64)> {
        let mut tags = self.known.clone();
        tags.sort_unstable();
        tags.dedup();
        let mut runs: Vec<(u64, u64)> = Vec::new();
        for tag in tags {
            match runs.last_mut() {
                Some((_, last)) if last.checked_add(1) == Some(tag) => *last = tag,
                _ => runs.push((tag, tag)),
            }
        }
        runs
    }
}

/// The tags `m`'s default arm may hold, or `None` when its variant has no
/// default arm.
pub fn unknown_tag(m: &CodecModel) -> Option<UnknownTag> {
    let variant = m.variant.as_ref()?;
    variant.default_arm.as_ref()?;
    let ty = tag_type(m);
    let bits = match tag_flag(variant, &m.fields) {
        Some(def) => def.width.max(1),
        // A tag read whole off its field is a number of the bits a frame holds
        // of it, and one its caller supplies is a byte.
        None => variant
            .tag_field
            .as_ref()
            .and_then(|id| m.fields.iter().find(|f| &f.id == id))
            .and_then(CodecField::held_bits)
            .unwrap_or_else(|| unsigned_bits(&ty).unwrap_or(64)),
    };
    Some(UnknownTag {
        ty,
        bits,
        known: variant.arms.iter().map(|a| a.value).collect(),
        refused: variant
            .refusals
            .iter()
            .map(|refusal| (refusal.mask, refusal.value))
            .collect(),
    })
}

/// The fields whose size the element `id` is derived from, when it is a
/// length, a count or an encoded length: the bytes or text a length measures,
/// the lists a count counts, and the bodies an encoded length is the frame of
/// (docs/adr/0058 §1).
pub fn measured<'m>(m: &'m CodecModel, roles: &CodecRoles, id: &ElementId) -> Vec<&'m CodecField> {
    let Some(Role::Derived(by)) = roles.role_of(id) else {
        return Vec::new();
    };
    let names: Vec<&str> = by
        .iter()
        .flat_map(|d| match d {
            Derivation::LengthOf { contents } => contents
                .iter()
                .map(|c| c.field.as_str())
                .collect::<Vec<_>>(),
            Derivation::CountOf { lists } => lists.iter().map(String::as_str).collect(),
            Derivation::EncodedLengthOf { bodies } => bodies.iter().map(String::as_str).collect(),
            _ => Vec::new(),
        })
        .collect();
    m.fields
        .iter()
        .filter(|f| names.contains(&f.id.as_str()))
        .collect()
}

/// Whether a source presents `field`: it is not derived whole.
pub fn presented(roles: &CodecRoles, field: &CodecField) -> bool {
    !matches!(
        roles.role_of(&ElementId::Field(field.id.clone())),
        Some(Role::Derived(_))
    )
}

/// Whether the element `id` is derived only while the fields it measures are
/// there: a length or a count of content that is gated has nothing to be
/// derived from when the gate is off, and the wire still holds a number, which
/// the source states (docs/adr/0058 §1, "a length or count of gated content").
///
/// Content absent only where the value would hold an arm the build leaves out
/// (docs/adr/0201) is there in every value the build holds, so its length is
/// derived from it as an ungated field's is.
pub fn stated_when_absent(m: &CodecModel, roles: &CodecRoles, id: &ElementId) -> bool {
    matches!(roles.determined(m, id), Some(Determined::WhileHeld(_)))
}

/// Whether a source states `field` while its content is absent
/// ([`stated_when_absent`]): a length or a count, not gated itself.
pub fn stated(m: &CodecModel, roles: &CodecRoles, field: &CodecField) -> bool {
    !presented(roles, field)
        && field.present_if.is_none()
        && stated_when_absent(m, roles, &ElementId::Field(field.id.clone()))
}

/// The import alias of the codec a list or an embedded body holds.
pub fn child_alias(field: &CodecField) -> Option<&str> {
    if field.is_repeat() {
        field.repeat_body_alias.as_deref()
    } else if field.is_tlv_chain() {
        field.tlv_chain_body_alias.as_deref()
    } else if field.is_embed() {
        field.embed_body_alias.as_deref()
    } else {
        None
    }
}

fn positional(m: &CodecModel, imports: &mut dyn Imports, out: &mut Vec<Refusal>) {
    // An input or a gate that reads a flag a body's arm fills is held to it,
    // and that may refuse beside the derivation of the flag itself.
    let roles = codec_roles::classify_with(m, &mut *imports);
    let push = |out: &mut Vec<Refusal>, kind, element: &str, reason: String| {
        out.push(Refusal {
            kind,
            element: element.to_string(),
            reason,
        });
    };

    // A list is no refusal: its source holds no more entries than its bound
    // (docs/adr/0065 §6 R2, `list_bound`).
    for (id, by) in roles.derived() {
        for derivation in by {
            derived(m, &roles, id, derivation, &mut *imports, out);
        }
    }

    // The gates the encoder cannot derive a flag from. A gate on an input the
    // value says is derived (docs/adr/0065 §6 R4a).
    for check in roles.source_checks() {
        if m.fields
            .iter()
            .any(|f| f.id == check.field && f.present_if.is_some())
        {
            push(
                out,
                RefusalKind::PresentIfMismatch,
                &check.field,
                format!(
                    "the field may be given where `{}` says it is absent, or left out where it \
                     says it is there",
                    check.gate
                ),
            );
        }
    }

    // A 64-bit QUIC variable-length integer the source presents, or states
    // where what it measures is absent, may hold a value its encoding has no
    // room for (docs/adr/0198 D5). A number the encode derives is held to the
    // same bound in `derived`.
    for field in m.fields.iter().filter(|f| f.varint_narrower_than_type()) {
        if presented(&roles, field) || stated(m, &roles, field) {
            push(
                out,
                RefusalKind::VarintOutOfRange,
                &field.id,
                format!(
                    "the value may be past {QUIC_VARINT_MAX}, the largest a QUIC \
                     variable-length integer carries"
                ),
            );
        }
    }

    // A value the encode holds to what its field carries before it writes a
    // byte: to what the document states (docs/adr/0100 §6), and to the bits of
    // a field of fewer than its type (docs/adr/0095, amendment of 2026-12-25),
    // whose low bits another value has too. No declaration derives an element a
    // rule of the document narrows (`codec/constraint-on-derived-element`), so
    // the value presents each; a number the encode derives is held to the bits
    // in `derived`, and here where the value states it.
    let held = held_values(m, &mut |alias| {
        imports.type_scope().enums.get(alias).cloned()
    });
    for held in held {
        let Some(field) = m.fields.iter().find(|f| f.id == held.field) else {
            continue;
        };
        if !(presented(&roles, field) || stated(m, &roles, field)) {
            continue;
        }
        let (kind, reason) = match held.rule {
            ValueRule::Range(range) => (
                RefusalKind::ValueOutOfRange,
                match (held.by_bits, field.range) {
                    (false, _) => {
                        format!("the value may be outside {range}, the values sce:range admits")
                    }
                    (true, None) => format!(
                        "the value may be outside {range}, the values the {} bits of the field \
                         hold",
                        field.bit_size.as_attr()
                    ),
                    (true, Some(_)) => format!(
                        "the value may be outside {range}, the values sce:range admits of the \
                         ones the {} bits of the field hold",
                        field.bit_size.as_attr()
                    ),
                },
            ),
            ValueRule::NonZero => (
                RefusalKind::BytesAllZero,
                "the bytes may be empty or every one zero, which sce:nonzero refuses".to_string(),
            ),
        };
        push(out, kind, &field.id, reason);
    }

    // A held codec says an input that this one hands it a value of from
    // elsewhere: the two may disagree.
    for check in &roles.input_checks {
        push(
            out,
            RefusalKind::PresentIfMismatch,
            check.binder.site.element(&check.binder.alias),
            format!(
                "`{}` says its input `{}` itself, and may say it otherwise than {}",
                check.binder.alias, check.binder.input, check.against
            ),
        );
    }

    // docs/adr/0102, amendment of 2026-12-22: a held value that reads to the
    // end of the frame where another read follows it in the value.
    for check in codec_end::end_checks(m, &mut *imports) {
        let follows = match (&check.followed, check.entries) {
            (Followed::Never, _) => "the next entry",
            (_, true) => "the next entry, or what follows the list",
            (_, false) => "what follows it",
        };
        push(
            out,
            RefusalKind::ReadToEndNotLast,
            &check.field.id,
            format!(
                "a value of `{}` may read to the end of the frame before {follows}, which its \
                 decode would read as its own",
                check.codec
            ),
        );
    }

    // A codec it holds refuses, and then so does this one.
    for field in &m.fields {
        if let Some(alias) = child_alias(field) {
            if imports.codec_may_fail(alias) {
                push(
                    out,
                    RefusalKind::Child,
                    &field.id,
                    format!("it holds `{alias}`, whose encode can refuse"),
                );
            }
        }
    }

    // docs/adr/0180, amendment of 2026-12-18: a chain that writes its kept
    // identities from fields of their own writes the body of one that names
    // its codec (`<sce:known body>`) by that codec. A kept body read by an arm
    // of the entry codec refuses where that arm does, which the entry codec's
    // own refusal already names. Its tail holds no more entries than its
    // max-depth leaves after the kept fields, so the two never pass it.
    for field in &m.fields {
        let BitSize::TlvChain {
            admission: Some(admission),
            ..
        } = &field.bit_size
        else {
            continue;
        };
        if admission.tail.is_none() {
            continue;
        }
        let named = out
            .iter()
            .any(|r| r.kind == RefusalKind::Child && r.element == field.id);
        let refusing = admission
            .known
            .iter()
            .filter(|known| known.keep.is_some() && known.feature.is_none())
            .filter_map(|known| known.body.as_deref())
            .find(|alias| imports.codec_may_fail(alias));
        if let (false, Some(alias)) = (named, refusing) {
            push(
                out,
                RefusalKind::Child,
                &field.id,
                format!("it writes a kept body by `{alias}`, whose encode can refuse"),
            );
        }
        // A kept body written by an arm of the entry codec whose value says an
        // input the chain hands each entry by the entry before it: a kept
        // field follows no entry that sets it, so a body that says it set is
        // refused.
        let BitSize::TlvChain { entry_binds, .. } = &field.bit_size else {
            continue;
        };
        let Some(shape) = child_alias(field).and_then(|alias| imports.entry_shape(alias)) else {
            continue;
        };
        let Some((_, kept)) = crate::forge::chain_admission::kept_in_fields(
            field,
            &shape.fields,
            shape.variant.as_ref(),
        ) else {
            continue;
        };
        let says_bound = kept.iter().find_map(|kept| {
            let crate::forge::chain_admission::IdentityArm::Selected(tag) = kept.arm else {
                return None;
            };
            if kept.known.body.is_some() {
                return None;
            }
            let arm = shape.arms.iter().find(|arm| arm.value == tag)?;
            arm.forwarded
                .iter()
                .find(|input| input.said && entry_binds.iter().any(|b| b.input == input.from))
                .map(|input| (kept.known.keep.as_deref().unwrap_or_default(), input))
        });
        if let Some((keep, input)) = says_bound {
            push(
                out,
                RefusalKind::PresentIfMismatch,
                &field.id,
                format!(
                    "the body kept in `{keep}` may say `{}` set, which the chain sets only \
                     after the entry its `<sce:entry-flag-bind>` names",
                    input.input
                ),
            );
        }
    }
    if let Some(variant) = &m.variant {
        for arm in variant.arms.iter().chain(variant.default_arm.iter()) {
            if imports.codec_may_fail(&arm.body_alias) {
                push(
                    out,
                    RefusalKind::Child,
                    &arm.body_alias,
                    format!("an arm holds `{}`, whose encode can refuse", arm.body_alias),
                );
            }
        }
    }
}

/// The refusals of one derivation of the element `id`.
fn derived(
    m: &CodecModel,
    roles: &CodecRoles,
    id: &ElementId,
    by: &Derivation,
    imports: &mut dyn Imports,
    out: &mut Vec<Refusal>,
) {
    let element = id.to_string();
    let push = |out: &mut Vec<Refusal>, kind, element: &str, reason: String| {
        out.push(Refusal {
            kind,
            element: element.to_string(),
            reason,
        });
    };
    let field_of = |name: &str| m.fields.iter().find(|f| f.id == name);
    // What the number is measured from, each always there or gated.
    let gated = |name: &str| field_of(name).is_some_and(|f| f.present_if.is_some());
    let sources: Vec<(String, bool)> = match by {
        Derivation::LengthOf { contents } => {
            // A content whose type holds at least the offset is never shorter
            // than it (docs/adr/0077 §3).
            for content in contents.iter().filter(|c| {
                c.arith > 0
                    && !field_of(&c.field).is_some_and(|f| held_to_offset(f, &m.fields, c.arith))
            }) {
                push(
                    out,
                    RefusalKind::LengthOutOfRange,
                    &content.field,
                    format!(
                        "the wire holds its length less {}, so it may not be shorter than that",
                        content.arith
                    ),
                );
            }
            contents
                .iter()
                .filter(|c| field_of(&c.field).is_some())
                .map(|c| (c.field.clone(), gated(&c.field)))
                .collect()
        }
        Derivation::CountOf { lists } => lists
            .iter()
            .filter(|l| field_of(l).is_some() && !roles.counted_with_another(l))
            .map(|l| (l.clone(), gated(l)))
            .collect(),
        // A body a gate leaves out has no frame to measure, and the wire still
        // carries the number, which the value states: an encoded length is a
        // length of gated content as a length of bytes is (docs/adr/0058 §1).
        Derivation::EncodedLengthOf { bodies } => bodies
            .iter()
            .filter(|b| field_of(b).is_some())
            .map(|b| (b.clone(), gated(b)))
            .collect(),
        Derivation::PresenceOf { gated: fields } => {
            // Fields one group holds are present together (docs/adr/0065 §6
            // R4b), so they cannot disagree.
            let one_group = fields
                .first()
                .and_then(|g| roles.group_of(&g.field))
                .is_some_and(|group| fields.iter().all(|g| group.contains(&g.field)));
            if fields.len() > 1 && !one_group {
                push(
                    out,
                    RefusalKind::InconsistentSource,
                    &element,
                    format!(
                        "the fields it announces ({}) may disagree about whether it is set",
                        fields
                            .iter()
                            .map(|g| format!("`{}`", g.field))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                );
            }
            return;
        }
        // The input each body or arm says. The arms of one variant are one
        // source, which is there when one of them is.
        Derivation::BoundInput { binders } => {
            let mut sources: Vec<(String, bool)> = Vec::new();
            for binder in binders {
                match &binder.site {
                    codec_roles::BindSite::Embed { field } => {
                        sources.push((field.clone(), gated(field)));
                    }
                    codec_roles::BindSite::Arm => {
                        if !sources.iter().any(|(s, _)| s == "<variant>") {
                            sources.push(("<variant>".to_string(), true));
                        }
                    }
                    codec_roles::BindSite::List { .. } => {}
                }
            }
            sources
        }
        // A flag filled from the arm a body holds carries a named arm's tag,
        // which the validator holds to its bits, and of a `<sce:default>` arm's
        // the tags its bits hold: one past them has no frame, since the bits it
        // would leave are another arm's (docs/adr/0100 §1.2).
        Derivation::ParentTag { .. } => {
            let held: Vec<String> = roles
                .tags_past_flag
                .iter()
                .filter(|tag| tag.flag == *id)
                .map(|tag| format!("`{}` at `{}`", tag.alias, tag.site.label()))
                .collect();
            if !held.is_empty() {
                let width = flag_width(m, id).max(1);
                push(
                    out,
                    RefusalKind::LengthOutOfRange,
                    &element,
                    format!(
                        "the <sce:default> arm of {} may hold a tag past {}, the largest the \
                         {width} {} of the flag hold{}",
                        held.join(" and of "),
                        mask_of(width),
                        if width == 1 { "bit" } else { "bits" },
                        if width == 1 { "s" } else { "" },
                    ),
                );
            }
            return;
        }
        // A known arm's tag is declared inside the tag's bits, and a default
        // arm's is an [`UnknownTag`], which holds no other (docs/adr/0065 §6 R3).
        // A flag of a disjunction is the value its arm gives it, one bit
        // (docs/adr/0065 §6 R4c).
        // A fixed value is the declaration's (docs/adr/0100 §3): the encode
        // writes a constant the parser held to the element's width, and no
        // value says anything it could disagree with.
        Derivation::ArmOf { .. }
        | Derivation::VariantTag { .. }
        | Derivation::ChainContinuation { .. }
        | Derivation::Fixed { .. } => return,
    };

    // Several sources of one number agree, or no frame says all of them.
    let always = sources.iter().filter(|(_, g)| !g).count();
    let gated_count = sources.len() - always;
    if always >= 2 || (always >= 1 && gated_count >= 1) || (always == 0 && gated_count >= 2) {
        push(
            out,
            RefusalKind::InconsistentSource,
            &element,
            format!(
                "it is derived from {}, which may disagree in size",
                sources
                    .iter()
                    .map(|(s, _)| format!("`{s}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        );
    }

    let measured = number_bound(m, by, imports);
    let bound = measured.as_ref().ok().copied();
    // What an encoded length is past its carrier by: the largest frame of the
    // body it counts, or why the body has none (docs/adr/0065 §6 R9). Any
    // other number is past it by a bound its content does not state.
    let past = |carrier: String| match (&measured, by) {
        (Err(NoBound::Body(why)), _) => format!("{carrier}: {why}"),
        (Ok(most), Derivation::EncodedLengthOf { .. }) => {
            format!("{carrier}: the body it counts encodes to as many as {most} bytes")
        }
        _ => carrier,
    };
    let free = always == 0 && gated_count >= 1;
    match id {
        ElementId::Field(name) => {
            let Some(field) = field_of(name) else {
                return;
            };
            // An unsigned field of 64 bits holds every length and count; any
            // other, a `uint64` in fewer bits and a 64-bit `quic-varint` among
            // them, holds the number only where the number's bound is no larger.
            let largest = largest_held(field);
            if !number_fits(largest, bound) {
                push(
                    out,
                    RefusalKind::LengthOutOfRange,
                    &element,
                    past(match largest {
                        Some(n) => {
                            format!("the number may be past {n}, the largest its field holds")
                        }
                        None => "the number may be one its field's type does not hold".to_string(),
                    }),
                );
            }
            // A stated length a group holds is on the side where its content
            // is absent (docs/adr/0065 §6 R4b): never said beside content.
            if free && stated(m, roles, field) && roles.group_of(&field.id).is_none() {
                push(
                    out,
                    RefusalKind::InconsistentSource,
                    &element,
                    "the value may state a number beside content that says another".to_string(),
                );
            }
        }
        ElementId::Flag { .. } => {
            let width = flag_width(m, id);
            if width < 64 && bound.is_none_or(|b| b > mask_of(width)) {
                push(
                    out,
                    RefusalKind::LengthOutOfRange,
                    &element,
                    past(format!(
                        "the number may be past {}, the largest its {width} bits hold",
                        mask_of(width)
                    )),
                );
            }
        }
        ElementId::Variant => {}
    }
}

/// The width of the bit-range `id` names.
fn flag_width(m: &CodecModel, id: &ElementId) -> u32 {
    let ElementId::Flag { field, flag } = id else {
        return 64;
    };
    m.fields
        .iter()
        .find(|f| &f.id == field)
        .and_then(|carrier| carrier.flags.iter().find(|d| &d.name == flag))
        .map_or(64, |def| def.width)
}

// ── CBOR ──────────────────────────────────────────────────────────────

/// Where the encode of a CBOR codec whose entries are `items` can refuse a
/// value: what [`crate::forge::encode_plan::CborPlan::totality`] holds.
pub(crate) fn cbor_totality(items: &[CborItem<'_>]) -> Totality {
    let mut refusals = Vec::new();
    cbor(items, &mut refusals);
    Totality {
        refusals,
        written: RefCell::default(),
    }
}

/// The refusals of a CBOR codec's encode, read from the shape of each entry's
/// type at every depth (docs/adr/0101, section 5.2), each named at its entry,
/// its reason naming the place in the type it stands at.
///
/// The encode refuses a value its source can present and the encoding cannot
/// carry. A text and a byte string of the codec's own map are presented within
/// their bounds (`Text`, `Bytes`; docs/adr/0065 §6 R1, docs/adr/0077 §3), a
/// list in the language's list of its bound, which holds no more than the bound
/// (docs/adr/0086, section 7.4), and a record in the payload type of its event
/// schema's unit, which holds a text in the bounded text and a value inside a
/// list in the bounded types of a composition (docs/adr/0086, section 7.1).
/// What none of them holds is refused: a list of fewer elements than its lower
/// count, at any depth, and a byte string a record's field holds, bare or
/// optional, past its bound: a value the units of Kotlin, Go, Python and Swift
/// can hold, in the language's own vector, and those of Rust, C++ and C11
/// cannot. The totality is the document's, one reading on every lane, so it
/// names the entry on each. A number of any sign is a value of its type, written as major type 0
/// or 1, so an enum of a signed carrier refuses nothing (docs/adr/0101,
/// sections 2.1 and 5.2).
fn cbor(items: &[CborItem<'_>], out: &mut Vec<Refusal>) {
    for item in items {
        if let Some(reason) = out_of_range(&item.value, &item.entry.id, false) {
            out.push(Refusal {
                kind: RefusalKind::CborOutOfRange,
                element: item.entry.id.clone(),
                reason,
            });
        }
    }
}

/// Whether a value of `shape` that its presented type holds can still have no
/// encoding ([`out_of_range`]): a list below its lower count at any depth, and
/// a byte string a record's field holds past its bound, `field` saying the
/// shape is a record's own field. The one reading every printer's checks make
/// of a shape, so they check exactly where the totality names a refusal.
pub fn cbor_value_refuses(shape: &CborShape, field: bool) -> bool {
    out_of_range(shape, "", field).is_some()
}

/// Why a value of `shape`, at `place` in its entry, has no encoding though its
/// presented type holds it: the first reason in the order the encode meets the
/// parts, or `None` where every value it can present has one. `field` is
/// whether the shape is a record's own field, held as the record's unit holds
/// one entry, and not inside a list, held in the bounded types of a
/// composition.
fn out_of_range(shape: &CborShape, place: &str, field: bool) -> Option<String> {
    match shape {
        CborShape::List { elem, min, .. } => {
            if *min > 0 {
                return Some(format!(
                    "a list `{place}` of fewer elements than its lower count {min} has no \
                     encoding"
                ));
            }
            out_of_range(elem, &format!("{place}[]"), false)
        }
        CborShape::Bytes { max, .. } if field => Some(format!(
            "a byte string `{place}` past its bound {max} has no encoding"
        )),
        CborShape::Nullable(elem) => out_of_range(elem, place, field),
        CborShape::Record(record) => fields_out_of_range(record, place),
        CborShape::Union(union) => union.cases.iter().find_map(|case| {
            case.record.as_ref().and_then(|record| {
                fields_out_of_range(record, &format!("{place}.{}", case.variant))
            })
        }),
        CborShape::Int { .. }
        | CborShape::Float { .. }
        | CborShape::Decimal(_)
        | CborShape::Bool
        | CborShape::Text { .. }
        | CborShape::Bytes { .. }
        | CborShape::Enum(_)
        | CborShape::Unresolved { .. } => None,
    }
}

/// [`out_of_range`] of the fields of `record`, at `place`, in the order its
/// map writes them.
fn fields_out_of_range(record: &CborRecord, place: &str) -> Option<String> {
    record
        .fields_by_key()
        .find_map(|field| out_of_range(&field.shape, &format!("{place}.{}", field.id), true))
}

// ── Content line ──────────────────────────────────────────────────────

fn content_line(model: &ContentLineModel, out: &mut Vec<Refusal>) {
    let mut push = |kind, e: &ContentLineEntry, reason: &str| {
        out.push(Refusal {
            kind,
            element: e.id.clone(),
            reason: reason.to_string(),
        });
    };
    for e in &model.entries {
        let is_param = e.param.is_some();
        if !is_param {
            // `sce:repeated` marks a list, which `sce:max-count` only bounds
            // where the protocol does (docs/adr/0077 §7).
            let required_list = e.repeated && e.is_required();
            let optional_with_params =
                !e.repeated && !e.is_required() && model.parameters_of(e).next().is_some();
            if required_list || optional_with_params {
                push(
                    RefusalKind::LineRequiredMissing,
                    e,
                    if required_list {
                        "the list may be empty where its line is required"
                    } else {
                        "a parameter may be given without the property it stands on"
                    },
                );
            }
        }
        if writes_refusing_value(e) {
            push(
                RefusalKind::LineBadValue,
                e,
                "the value may hold what its line cannot carry: past its size, a control \
                 character, a variant with no text",
            );
        }
        if !is_param && e.repeated && e.max_count.is_some() {
            push(
                RefusalKind::LineTooMany,
                e,
                "the list may hold more lines than its sce:max-count",
            );
        }
    }
}

/// Whether the line writer refuses some value of `e`: a text, a list of
/// values, or a variant, whose text the writer looks up.
fn writes_refusing_value(e: &ContentLineEntry) -> bool {
    e.separator.is_some()
        || matches!(e.present_type(), SceType::String | SceType::Enum(_))
        || e.param.is_some() && !matches!(e.present_type(), SceType::Enum(_))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::value_type::ValueType;

    struct NoImports;

    impl InputImports for NoImports {
        fn declared(&mut self, _alias: &str) -> Option<codec_roles::ImportDeclares> {
            None
        }
        fn says_input(&mut self, _alias: &str, _input: &str) -> bool {
            false
        }
        fn says_input_partly(&mut self, _alias: &str, _input: &str) -> bool {
            false
        }
        fn entry_shape(&mut self, _alias: &str) -> Option<codec_roles::EntryShape> {
            None
        }
    }

    impl EndImports for NoImports {
        fn codec_may_read_to_end(&mut self, _alias: &str) -> bool {
            false
        }
    }

    impl Imports for NoImports {
        fn codec_may_fail(&mut self, _alias: &str) -> bool {
            false
        }
        fn codec_largest_encoded_bytes(&mut self, _alias: &str) -> Option<Result<u64, Unbounded>> {
            None
        }
        fn type_scope(&mut self) -> TypeScope {
            TypeScope::default()
        }
    }

    fn model(xml: &str) -> CodecModel {
        let label = crate::document_source::DocumentLabel {
            identifier: "t",
            diagnostic_label: ".scxml-fixture",
        };
        match crate::forge::parser::parse_forge(xml, label) {
            Ok(Some(crate::forge::model::ForgeDocument::Codec(m))) => m,
            Ok(_) => panic!("the fixture is not a codec document"),
            Err(located) => panic!("the fixture does not parse: {:?}", located.error),
        }
    }

    /// The imports of a codec whose codec `entry` may read to the end of its
    /// frame, and nothing else.
    struct Ending;

    impl InputImports for Ending {
        fn declared(&mut self, _alias: &str) -> Option<codec_roles::ImportDeclares> {
            None
        }
        fn says_input(&mut self, _alias: &str, _input: &str) -> bool {
            false
        }
        fn says_input_partly(&mut self, _alias: &str, _input: &str) -> bool {
            false
        }
        fn entry_shape(&mut self, _alias: &str) -> Option<codec_roles::EntryShape> {
            None
        }
    }

    impl EndImports for Ending {
        fn codec_may_read_to_end(&mut self, alias: &str) -> bool {
            alias == "entry"
        }
    }

    impl Imports for Ending {
        fn codec_may_fail(&mut self, _alias: &str) -> bool {
            false
        }
        fn codec_largest_encoded_bytes(&mut self, _alias: &str) -> Option<Result<u64, Unbounded>> {
            None
        }
        fn type_scope(&mut self) -> TypeScope {
            TypeScope::default()
        }
    }

    /// docs/adr/0102, amendment of 2026-12-22: a list of a codec some value of
    /// which reads to the end of the frame is refused at the list, every entry
    /// but its last followed by the next; a body of it a read follows is
    /// refused at the body; a body of it that is the codec's last read is not.
    ///
    /// Turns red where `positional` leaves out the refusals of
    /// `codec_end::end_checks`.
    #[test]
    fn a_read_to_the_end_before_another_read_is_refused_at_its_element() {
        let held = |elements: &str| {
            model(&format!(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                       sce:kind="codec" sce:default-endian="big" name="t">
                 <sce:import src="entry.scxml" kind="codec" as="entry"/>
                 <datamodel>
{elements}
                 </datamodel></scxml>"#
            ))
        };
        let m = held(
            r#"<sce:field id="n" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
               <sce:repeat id="items" type="entry" sce:byte="1" count="n" max-count="4"/>
               <sce:embed id="body" type="entry" sce:byte="2"/>
               <sce:field id="trailer" sce:type="uint8" sce:byte="3" sce:bit-size="8"/>"#,
        );
        let totality = analyse(&m, &mut Ending);
        assert!(totality.refuses(RefusalKind::ReadToEndNotLast, "items"));
        assert!(totality.refuses(RefusalKind::ReadToEndNotLast, "body"));
        assert!(!analyse(&m, &mut NoImports).refuses(RefusalKind::ReadToEndNotLast, "items"));

        let last = held(r#"<sce:embed id="body" type="entry" sce:byte="0"/>"#);
        assert!(!analyse(&last, &mut Ending).refuses(RefusalKind::ReadToEndNotLast, "body"));
    }

    fn kinds(m: &CodecModel) -> Vec<(RefusalKind, String)> {
        analyse(m, &mut NoImports)
            .refusals()
            .iter()
            .map(|r| (r.kind, r.element.clone()))
            .collect()
    }

    #[test]
    fn a_cbor_map_of_strings_and_byte_strings_within_their_bounds_is_total() {
        // Each is presented as a `Text` or `Bytes` of its bounds (docs/adr/0065
        // §6 R1), each bound written in its type or as its legacy attribute
        // (docs/adr/0101, section 1.3), so no size is left for the encode to
        // refuse.
        let m = model(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                       sce:kind="codec" sce:encoding="cbor" sce:codec-format="2" name="t">
                 <datamodel>
                 <data id="raw" sce:type="bytes" sce:direction="in"/>
                 <data id="note" sce:type="string" sce:key="1" sce:max-size="8" sce:direction="out"/>
                 <data id="blob" sce:type="bytes" sce:key="2" sce:max-size="12" sce:direction="out"/>
                 <data id="tag" sce:type="bytes" sce:key="3" sce:length="4" sce:direction="out"/>
                 <data id="free" sce:type="optional&lt;string[16]&gt;" sce:key="4" sce:direction="out"/>
               </datamodel></scxml>"#,
        );
        assert!(analyse(&m, &mut NoImports).is_total(), "{:?}", kinds(&m));
    }

    /// A CBOR codec of `entries` whose root carries `root_attrs`.
    fn cbor_model(root_attrs: &str, entries: &str) -> CodecModel {
        cbor_importing(root_attrs, "", entries)
    }

    /// A CBOR codec of the import lines `imports` and of `entries`, whose root
    /// carries `root_attrs`.
    fn cbor_importing(root_attrs: &str, imports: &str, entries: &str) -> CodecModel {
        model(&format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                       sce:kind="codec" sce:encoding="cbor" sce:codec-format="2"{root_attrs} name="t">
{imports}
                 <datamodel>
                 <data id="raw" sce:type="bytes" sce:direction="in"/>
{entries}
               </datamodel></scxml>"#
        ))
    }

    /// One entry `n` under key 0 of the type `ty`, as an attribute spells it.
    fn one_entry(ty: &str) -> String {
        format!(
            r#"                 <data id="n" sce:type="{}" sce:key="0" sce:direction="out"/>"#,
            ty.replace('<', "&lt;").replace('>', "&gt;")
        )
    }

    /// The type the grammar reads `text` as, every bound in it.
    fn ty(text: &str) -> ValueType {
        crate::forge::value_type::WrittenType::read(text)
            .and_then(crate::forge::value_type::WrittenType::bounded)
            .unwrap_or_else(|why| panic!("`{text}` is a type: {why:?}"))
    }

    /// The imports of a codec whose aliases name the types of `0`, and no
    /// codec.
    struct Scoped(TypeScope);

    impl InputImports for Scoped {
        fn declared(&mut self, _alias: &str) -> Option<codec_roles::ImportDeclares> {
            None
        }
        fn says_input(&mut self, _alias: &str, _input: &str) -> bool {
            false
        }
        fn says_input_partly(&mut self, _alias: &str, _input: &str) -> bool {
            false
        }
        fn entry_shape(&mut self, _alias: &str) -> Option<codec_roles::EntryShape> {
            None
        }
    }

    impl EndImports for Scoped {
        fn codec_may_read_to_end(&mut self, _alias: &str) -> bool {
            false
        }
    }

    impl Imports for Scoped {
        fn codec_may_fail(&mut self, _alias: &str) -> bool {
            false
        }
        fn codec_largest_encoded_bytes(&mut self, _alias: &str) -> Option<Result<u64, Unbounded>> {
            None
        }
        fn type_scope(&mut self) -> TypeScope {
            self.0.clone()
        }
    }

    /// A scope of the record `R` of `fields`, the union `U` whose case `full`
    /// holds `R` and whose case `none` holds nothing, and the enums `Signed`,
    /// of an `int8` carrier, and `Plain`, of a `uint8` one.
    fn scope(fields: &[(&str, &str)]) -> TypeScope {
        use crate::forge::value_type::{
            ScopedCase, ScopedEnum, ScopedRecord, ScopedUnion, ScopedVariant,
        };
        let variant = |name: &str, value: i128| ScopedVariant {
            name: name.to_string(),
            value,
        };
        let enumeration = |underlying: SceType| ScopedEnum {
            identity: String::new(),
            name: "e".to_string(),
            variants: vec![
                variant("low", if underlying.is_signed() { -1 } else { 0 }),
                variant("high", 1),
            ],
            underlying,
            strict: true,
        };
        let mut enums = std::collections::BTreeMap::new();
        enums.insert("Signed".to_string(), enumeration(SceType::Int8));
        enums.insert("Plain".to_string(), enumeration(SceType::Uint8));
        // The record names the enums by the same aliases in its own document.
        let record = ScopedRecord {
            identity: "r".to_string(),
            name: "r".to_string(),
            fields: fields
                .iter()
                .map(|(id, text)| (id.to_string(), ty(text)))
                .collect(),
            scope: TypeScope {
                enums: enums.clone(),
                ..TypeScope::default()
            },
            added: Default::default(),
            lineage: Default::default(),
            blobs: Default::default(),
        };
        let mut union_scope = TypeScope::default();
        union_scope.records.insert("R".to_string(), record.clone());
        let mut scope = TypeScope {
            enums,
            ..TypeScope::default()
        };
        scope.records.insert("R".to_string(), record);
        scope.unions.insert(
            "U".to_string(),
            ScopedUnion {
                identity: "u".to_string(),
                name: "u".to_string(),
                tag: "kind".to_string(),
                tag_enum: "Kind".to_string(),
                cases: vec![
                    ScopedCase {
                        variant: variant("none", 0),
                        record: None,
                    },
                    ScopedCase {
                        variant: variant("full", 1),
                        record: Some("R".to_string()),
                    },
                ],
                scope: union_scope,
            },
        );
        scope
    }

    /// The import lines of the aliases [`scope`] names.
    const SCOPE_IMPORTS: &str = r#"                 <sce:import kind="event-schema" src="r.scxml" as="R"/>
                 <sce:import kind="union" src="u.scxml" as="U"/>
                 <sce:import kind="enum" src="signed.scxml" as="Signed"/>
                 <sce:import kind="enum" src="plain.scxml" as="Plain"/>"#;

    /// The refusals of the one entry of type `ty`, its types read in `scope`.
    fn scoped_refusals(ty: &str, scope: TypeScope) -> Vec<Refusal> {
        let m = cbor_importing("", SCOPE_IMPORTS, &one_entry(ty));
        analyse(&m, &mut Scoped(scope)).refusals().to_vec()
    }

    #[test]
    fn a_list_below_its_lower_count_is_refused_at_any_depth() {
        // docs/adr/0101, section 3.5: on every backend, whether a printer
        // lowers the entry yet or not (section 5.2).
        for (ty, place) in [
            ("list<uint8>[1..4]", "`n`"),
            ("list<list<uint8>[2..3]>[4]", "`n[]`"),
            ("optional<list<bool>[1..2]>", "`n`"),
        ] {
            let m = cbor_model("", &one_entry(ty));
            let t = analyse(&m, &mut NoImports);
            assert_eq!(
                kinds(&m),
                vec![(RefusalKind::CborOutOfRange, "n".to_string())],
                "{ty}"
            );
            assert!(
                t.refusals()[0].reason.contains(place),
                "{ty}: {:?}",
                t.refusals()
            );
        }
        let entries = one_entry("list<uint8>[1..4]");
        let err = check(&cbor_model("", &entries), &[]).expect_err("the statement is untrue");
        assert!(matches!(
            validation(err),
            ValidationError::CodecUndeclaredEncodeRefusal { .. }
        ));
        check(&cbor_model(r#" sce:encode-may-fail="true""#, &entries), &[])
            .expect("a true statement is accepted");
        // A list of no lower count, of any depth, is held within its bound by
        // its type.
        assert!(analyse(
            &cbor_model("", &one_entry("list<list<uint8>[3]>[4]")),
            &mut NoImports
        )
        .is_total());
        // A codec of entries that refuse nothing is still held to its
        // statement.
        let m = cbor_model(r#" sce:encode-may-fail="true""#, &one_entry("uint8"));
        assert!(check(&m, &[]).is_err());
    }

    #[test]
    fn a_byte_string_a_record_holds_is_refused_past_its_bound() {
        // A byte string the codec's map holds is presented as the `Bytes` of
        // its bound, and one inside a list is held in the bounded byte string
        // of a composition; one a record's field holds, bare or optional, is
        // held in the vector of some languages, which carries none.
        assert!(scoped_refusals("bytes[4]", scope(&[])).is_empty());
        assert!(scoped_refusals("list<bytes[4]>[2]", scope(&[])).is_empty());
        assert!(scoped_refusals("record:R", scope(&[("blobs", "list<bytes[4]>[2]")])).is_empty());
        for (ty, fields, place) in [
            (
                "record:R",
                [("id", "uint8"), ("blob", "optional<bytes[4]>")],
                "`n.blob`",
            ),
            (
                "list<record:R>[2]",
                [("id", "uint8"), ("blob", "optional<bytes[4]>")],
                "`n[].blob`",
            ),
        ] {
            let refusals = scoped_refusals(ty, scope(&fields));
            assert_eq!(refusals.len(), 1, "{ty}: {refusals:?}");
            assert!(refusals[0].reason.contains(place), "{ty}: {refusals:?}");
        }
        for (ty, place) in [
            ("record:R", "`n.blob`"),
            ("optional<record:R>", "`n.blob`"),
            ("list<record:R>[3]", "`n[].blob`"),
            ("union:U", "`n.full.blob`"),
        ] {
            let refusals = scoped_refusals(ty, scope(&[("id", "uint8"), ("blob", "bytes[4]")]));
            assert_eq!(refusals.len(), 1, "{ty}: {refusals:?}");
            assert_eq!(refusals[0].kind, RefusalKind::CborOutOfRange, "{ty}");
            assert_eq!(refusals[0].element, "n", "{ty}");
            assert!(refusals[0].reason.contains(place), "{ty}: {refusals:?}");
        }
    }

    #[test]
    fn a_record_of_texts_numbers_and_floats_is_total_wherever_it_stands() {
        // A text a record holds is in the bounded text of its unit, and every
        // number, bool and float is a value with an encoding.
        let fields = [
            ("note", "string[8]"),
            ("n", "int64"),
            ("x", "float32"),
            ("ok", "bool"),
            ("level", "enum:Plain"),
        ];
        for ty in [
            "record:R",
            "list<record:R>[2]",
            "union:U",
            "list<optional<union:U>>[2]",
        ] {
            assert!(
                scoped_refusals(ty, scope(&fields)).is_empty(),
                "{ty}: {:?}",
                scoped_refusals(ty, scope(&fields))
            );
        }
    }

    #[test]
    fn a_type_the_imports_do_not_resolve_names_no_refusal() {
        // The compile refuses such an entry by its own name before any
        // printer reads the plan.
        for ty in ["record:R", "optional<record:R>", "union:U", "enum:Signed"] {
            assert!(scoped_refusals(ty, TypeScope::default()).is_empty(), "{ty}");
        }
    }

    #[test]
    fn a_value_of_an_enum_of_a_signed_carrier_is_no_refusal() {
        // docs/adr/0101, section 2.1: the integer of its declared number, major
        // type 1 below zero, so a negative value has an encoding. A signed
        // integer is the same (section 3.5 names no refusal of one).
        for ty in [
            "enum:Plain",
            "enum:Signed",
            "optional<enum:Signed>",
            "record:R",
            "list<int8>[2]",
        ] {
            assert!(
                scoped_refusals(ty, scope(&[("level", "enum:Signed")])).is_empty(),
                "{ty}"
            );
        }
        // The codec of the one entry refuses nothing, so a statement that its
        // encode may fail is untrue of it (`check`).
        let m = cbor_importing(
            r#" sce:encode-may-fail="true""#,
            SCOPE_IMPORTS,
            &one_entry("enum:Signed"),
        );
        assert!(analyse(&m, &mut Scoped(scope(&[]))).is_total());
    }

    #[test]
    fn a_codec_of_scalars_is_total() {
        let m = model(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                       sce:kind="codec" name="t"><datamodel>
                 <sce:field id="a" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
                 <sce:field id="b" sce:type="uint32" sce:byte="1" sce:bit-size="32"/>
               </datamodel></scxml>"#,
        );
        assert!(analyse(&m, &mut NoImports).is_total());
    }

    #[test]
    fn a_length_its_content_is_held_within_does_not_refuse_however_narrow() {
        // The content's type holds it within its bound, the declared one cut to
        // what the length carries (docs/adr/0077 §3), so every length it can
        // present fits the length field. That holds where the declaration is
        // past the carrier, and under an offset the type's least length covers.
        for (max, arith) in [("255", ""), ("300", ""), ("16", r#"sce:length-arith="+1""#)] {
            let narrow = model(&format!(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                           sce:kind="codec" name="t"><datamodel>
                     <sce:field id="len" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
                     <sce:field id="data" sce:type="bytes" sce:byte="1" sce:bit-size="length-ref"
                                sce:length-field="len" sce:max-size="{max}" {arith}/>
                   </datamodel></scxml>"#
            ));
            assert!(
                analyse(&narrow, &mut NoImports).is_total(),
                "max-size {max} {arith}: {:?}",
                kinds(&narrow)
            );
        }
        let wide = model(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                       sce:kind="codec" name="t"><datamodel>
                 <sce:field id="len" sce:type="uint64" sce:byte="0" sce:bit-size="vle"/>
                 <sce:field id="data" sce:type="bytes" sce:byte="1" sce:bit-size="length-ref"
                            sce:length-field="len" sce:max-size="255"/>
               </datamodel></scxml>"#,
        );
        assert!(analyse(&wide, &mut NoImports).is_total());
    }

    /// A 64-bit `quic-varint` carries sixty-two bits (docs/adr/0198 D5): one the
    /// source presents is refused past them, and a narrower one, whose type
    /// the encoding holds whole, is not.
    #[test]
    fn a_64_bit_quic_varint_the_source_presents_is_refused_past_62_bits() {
        let m = model(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                       sce:kind="codec" name="t"><datamodel>
                 <sce:field id="narrow" sce:type="uint32" sce:byte="0" sce:bit-size="quic-varint"/>
                 <sce:field id="wide" sce:type="uint64" sce:byte="1" sce:bit-size="quic-varint"/>
                 <sce:field id="zint" sce:type="uint64" sce:byte="2" sce:bit-size="vle"/>
               </datamodel></scxml>"#,
        );
        assert_eq!(
            kinds(&m),
            vec![(RefusalKind::VarintOutOfRange, "wide".to_string())]
        );
        assert_eq!(
            RefusalKind::VarintOutOfRange.error_variant(),
            Some("VleWidthOverflow")
        );
        let held: Vec<Option<u64>> = m.fields.iter().map(largest_held).collect();
        assert_eq!(
            held,
            vec![
                Some(u64::from(u32::MAX)),
                Some(QUIC_VARINT_MAX),
                Some(u64::MAX)
            ]
        );
    }

    /// A length a 64-bit `quic-varint` carries is held to 2^62 - 1 as a length
    /// is held to its field's width: refused where its content states no bound
    /// within that, total where it does, where a 64-bit VLE is total either way.
    #[test]
    fn a_length_in_a_64_bit_quic_varint_is_held_to_62_bits() {
        let codec = |len: &str, max: &str| {
            model(&format!(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                           sce:kind="codec" name="t"><datamodel>
                     <sce:field id="len" sce:type="uint64" sce:byte="0" sce:bit-size="{len}"/>
                     <sce:field id="data" sce:type="bytes" sce:byte="1" sce:bit-size="length-ref"
                                sce:length-field="len" {max}/>
                   </datamodel></scxml>"#
            ))
        };
        assert_eq!(
            kinds(&codec("quic-varint", "")),
            vec![(RefusalKind::LengthOutOfRange, "len".to_string())]
        );
        assert!(analyse(
            &codec("quic-varint", r#"sce:max-size="255""#),
            &mut NoImports
        )
        .is_total());
        assert!(analyse(&codec("vle", ""), &mut NoImports).is_total());
    }

    /// A default arm of a tag read whole from a 64-bit `quic-varint` holds the
    /// sixty-two bits the encoding carries, so its encode has nothing to refuse.
    #[test]
    fn a_default_arm_of_a_quic_varint_tag_holds_62_bits() {
        let m = model(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                       sce:kind="codec" name="t">
                 <sce:import src="a.scxml" kind="codec" as="a"/>
                 <sce:import src="b.scxml" kind="codec" as="b"/>
                 <datamodel>
                 <sce:field id="kind" sce:type="uint64" sce:byte="0" sce:bit-size="quic-varint"/>
                 <sce:variant tag="kind">
                   <sce:arm value="0x06" type="a"/>
                   <sce:arm value="0x08" type="b"/>
                   <sce:default type="a"/>
                 </sce:variant>
               </datamodel></scxml>"#,
        );
        let unknown = unknown_tag(&m).expect("the variant has a default arm");
        assert_eq!(unknown.bits, 62);
        assert_eq!(unknown.max_below_type(), Some(QUIC_VARINT_MAX));
        assert!(unknown.admits(QUIC_VARINT_MAX));
        assert!(!unknown.admits(QUIC_VARINT_MAX + 1));
        assert!(analyse(&m, &mut NoImports).is_total(), "{:?}", kinds(&m));
    }

    /// A default arm of a tag read off a fixed field of fewer bits than its
    /// type holds a tag of those bits: one past them would be written as the
    /// tag its low bits are, another arm's among them.
    #[test]
    fn a_default_arm_of_a_tag_narrower_than_its_type_holds_its_bits() {
        let m = model(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                       sce:kind="codec" name="t">
                 <sce:import src="a.scxml" kind="codec" as="a"/>
                 <datamodel>
                 <sce:field id="kind" sce:type="uint16" sce:byte="0" sce:bit-size="8"/>
                 <sce:variant tag="kind">
                   <sce:arm value="1" type="a"/>
                   <sce:default type="a"/>
                 </sce:variant>
               </datamodel></scxml>"#,
        );
        let unknown = unknown_tag(&m).expect("the variant has a default arm");
        assert_eq!(unknown.ty, SceType::Uint16);
        assert_eq!(unknown.bits, 8);
        assert_eq!(unknown.max_below_type(), Some(0xff));
        assert!(unknown.admits(0xff));
        assert!(!unknown.admits(0x101));
    }

    #[test]
    fn a_disjunction_of_flags_its_fields_alone_read_does_not_refuse() {
        // The flags are derived from the arm the value holds (docs/adr/0065
        // §6 R4c).
        let m = model(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                       sce:kind="codec" name="t"><datamodel>
                 <sce:flags id="flags" sce:type="uint8" sce:byte="0" sce:bit-size="8">
                   <sce:flag name="a" bit="0"/><sce:flag name="b" bit="1"/>
                 </sce:flags>
                 <sce:field id="seq" sce:type="uint16" sce:byte="1" sce:bit-size="16"
                            sce:present-if="flags.a || flags.b"/>
               </datamodel></scxml>"#,
        );
        assert!(analyse(&m, &mut NoImports).is_total());
    }

    #[test]
    fn a_disjunction_of_a_flag_another_gate_reads_is_a_check_the_encode_refuses_at() {
        let m = model(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                       sce:kind="codec" name="t"><datamodel>
                 <sce:flags id="flags" sce:type="uint8" sce:byte="0" sce:bit-size="8">
                   <sce:flag name="a" bit="0"/><sce:flag name="b" bit="1"/>
                 </sce:flags>
                 <sce:field id="extra" sce:type="uint8" sce:byte="1" sce:bit-size="8"
                            sce:present-if="flags.a"/>
                 <sce:field id="seq" sce:type="uint16" sce:byte="2" sce:bit-size="16"
                            sce:present-if="flags.a || flags.b"/>
               </datamodel></scxml>"#,
        );
        assert_eq!(
            kinds(&m),
            vec![(RefusalKind::PresentIfMismatch, "seq".to_string())]
        );
    }

    #[test]
    fn a_one_flag_gate_is_derived_and_does_not_refuse() {
        let m = model(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                       sce:kind="codec" name="t"><datamodel>
                 <sce:flags id="flags" sce:type="uint8" sce:byte="0" sce:bit-size="8">
                   <sce:flag name="a" bit="0"/>
                 </sce:flags>
                 <sce:field id="seq" sce:type="uint16" sce:byte="1" sce:bit-size="16"
                            sce:present-if="flags.a"/>
               </datamodel></scxml>"#,
        );
        assert!(analyse(&m, &mut NoImports).is_total());
    }

    /// A default arm holds a tag inside the bits the tag is read from and
    /// outside every arm's tag, so the tag it writes is not a refusal
    /// (docs/adr/0065 §6 R3).
    #[test]
    fn a_default_arm_holds_only_a_tag_its_bits_hold_and_no_arm_names() {
        let m = model(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                       sce:kind="codec" name="t">
                 <sce:import src="a.scxml" kind="codec" as="a"/>
                 <sce:import src="b.scxml" kind="codec" as="b"/>
                 <datamodel>
                 <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
                   <sce:flag name="id" bit="0" width="4"/>
                   <sce:flag name="enc" bit="5" width="2"/>
                 </sce:flags>
                 <sce:variant tag="header.enc">
                   <sce:arm value="0x00" type="a" default="true"/>
                   <sce:arm value="0x01" type="b"/>
                   <sce:arm value="0x02" type="b"/>
                   <sce:default type="a"/>
                 </sce:variant>
               </datamodel></scxml>"#,
        );
        let unknown = unknown_tag(&m).expect("the variant has a default arm");
        assert_eq!(
            unknown,
            UnknownTag {
                ty: SceType::Uint8,
                bits: 2,
                known: vec![0, 1, 2],
                refused: Vec::new(),
            }
        );
        assert_eq!(unknown.known_runs(), vec![(0, 2)]);
        assert_eq!(unknown.max_below_type(), Some(3));
        assert_eq!(
            (0..=4).filter(|&t| unknown.admits(t)).collect::<Vec<_>>(),
            vec![3]
        );
        assert!(analyse(&m, &mut NoImports).is_total());
    }

    /// Runs of consecutive tags are written as one range, and the gaps between
    /// them break the runs.
    #[test]
    fn the_known_tags_are_grouped_into_runs_of_consecutive_values() {
        let unknown = UnknownTag {
            ty: SceType::Uint8,
            bits: 8,
            known: vec![7, 1, 2, 3, 9, 8, 255],
            refused: Vec::new(),
        };
        assert_eq!(unknown.known_runs(), vec![(1, 3), (7, 9), (255, 255)]);
        assert_eq!(unknown.max_below_type(), None);
    }

    /// docs/adr/0100 §2.3: a tag a refusal covers is no tag of the default
    /// arm, a refusal under a feature among them, so a tag the default arm
    /// holds is one it holds in every build. Turns red where `admits` stops
    /// reading `refused`, or `unknown_tag` leaves a featured refusal out.
    #[test]
    fn a_refused_tag_is_no_tag_of_the_default_arm() {
        let m = model(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                     sce:kind="codec" name="refusing">
               <sce:import src="a.scxml" kind="codec" as="a"/>
               <datamodel>
                 <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
                   <sce:flag name="id" bit="0" width="3"/>
                 </sce:flags>
                 <sce:variant tag="header.id">
                   <sce:arm value="0x00" type="a"/>
                   <sce:refuse mask="0x6" value="0x6"/>
                   <sce:refuse mask="0x5" value="0x1" feature="strict"/>
                   <sce:default type="a"/>
                 </sce:variant>
               </datamodel></scxml>"#,
        );
        let unknown = unknown_tag(&m).expect("the variant has a default arm");
        assert_eq!(unknown.refused, vec![(0x6, 0x6), (0x5, 0x1)]);
        assert_eq!(
            (0..=8).filter(|&t| unknown.admits(t)).collect::<Vec<_>>(),
            vec![2, 4, 5]
        );
    }

    #[test]
    fn a_codec_that_holds_a_refusing_codec_refuses() {
        struct Refusing;
        impl InputImports for Refusing {
            fn declared(&mut self, _alias: &str) -> Option<codec_roles::ImportDeclares> {
                None
            }
            fn says_input(&mut self, _alias: &str, _input: &str) -> bool {
                false
            }
            fn says_input_partly(&mut self, _alias: &str, _input: &str) -> bool {
                false
            }
            fn entry_shape(&mut self, _alias: &str) -> Option<codec_roles::EntryShape> {
                None
            }
        }
        impl EndImports for Refusing {
            fn codec_may_read_to_end(&mut self, _alias: &str) -> bool {
                false
            }
        }

        impl Imports for Refusing {
            fn codec_may_fail(&mut self, alias: &str) -> bool {
                alias == "inner"
            }
            fn codec_largest_encoded_bytes(
                &mut self,
                _alias: &str,
            ) -> Option<Result<u64, Unbounded>> {
                None
            }
            fn type_scope(&mut self) -> TypeScope {
                TypeScope::default()
            }
        }
        let m = model(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                       sce:kind="codec" name="t">
                 <sce:import kind="codec" src="inner.scxml" as="inner"/>
                 <datamodel>
                 <sce:field id="tag" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
                 <sce:embed id="body" type="inner" sce:byte="1"/>
               </datamodel></scxml>"#,
        );
        let t = analyse(&m, &mut Refusing);
        assert_eq!(
            t.refusals()
                .iter()
                .map(|r| (r.kind, r.element.as_str()))
                .collect::<Vec<_>>(),
            vec![(RefusalKind::Child, "body")]
        );
    }

    /// The imports of a codec whose aliases name the codecs of `0`, each
    /// resolved for its size by hand, and none of whose encode refuses.
    struct Held(std::collections::BTreeMap<String, codec_size::SizedCodec>);

    impl InputImports for Held {
        fn declared(&mut self, _alias: &str) -> Option<codec_roles::ImportDeclares> {
            None
        }
        fn says_input(&mut self, _alias: &str, _input: &str) -> bool {
            false
        }
        fn says_input_partly(&mut self, _alias: &str, _input: &str) -> bool {
            false
        }
        fn entry_shape(&mut self, _alias: &str) -> Option<codec_roles::EntryShape> {
            None
        }
    }

    impl EndImports for Held {
        fn codec_may_read_to_end(&mut self, _alias: &str) -> bool {
            false
        }
    }

    impl Imports for Held {
        fn codec_may_fail(&mut self, _alias: &str) -> bool {
            false
        }
        fn codec_largest_encoded_bytes(&mut self, alias: &str) -> Option<Result<u64, Unbounded>> {
            self.0.get(alias).map(codec_size::largest_encoded_bytes)
        }
        fn type_scope(&mut self) -> TypeScope {
            TypeScope::default()
        }
    }

    /// The codec of `xml` resolved for its size, each alias of `imports` naming
    /// the codec beside it.
    fn sized(xml: &str, imports: Vec<(&str, codec_size::SizedCodec)>) -> codec_size::SizedCodec {
        codec_size::SizedCodec {
            model: model(xml),
            imports: imports
                .into_iter()
                .map(|(alias, held)| {
                    (
                        alias.to_string(),
                        codec_size::SizedImport::Codec(Box::new(held)),
                    )
                })
                .collect(),
            declared: Vec::new(),
            scope: TypeScope::default(),
        }
    }

    /// The imports of a codec that holds `held` as `body_codec`.
    fn holding(held: codec_size::SizedCodec) -> Held {
        Held([("body_codec".to_string(), held)].into_iter().collect())
    }

    /// Two bytes and the rest of the frame, the rest as `rest` bounds it: the
    /// record a one-byte size is written before.
    fn record(rest: &str) -> codec_size::SizedCodec {
        sized(
            &format!(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                           sce:kind="codec" name="t"><datamodel>
                     <sce:field id="a" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
                     <sce:field id="b" sce:type="uint8" sce:byte="1" sce:bit-size="8"/>
                     <sce:field id="rest" sce:type="bytes" sce:byte="2" sce:bit-size="tail" {rest}/>
                   </datamodel></scxml>"#
            ),
            Vec::new(),
        )
    }

    /// A codec whose field `len`, declared as `len` says, is the encoded length
    /// of the body it holds as `body_codec` (`sce:length-from`).
    fn counting(len: &str) -> CodecModel {
        model(&format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                       sce:kind="codec" name="t">
                 <sce:import kind="codec" src="body.scxml" as="body_codec"/>
                 <datamodel>
                 <sce:field id="len" {len} sce:byte="0"/>
                 <sce:embed id="body" type="body_codec" sce:byte="1" sce:length-from="len"/>
               </datamodel></scxml>"#
        ))
    }

    const ONE_BYTE: &str = r#"sce:type="uint8" sce:bit-size="8""#;

    /// The reasons the encode of `m` is refused at `len` for, as out of range.
    fn out_of_range(m: &CodecModel, imports: &mut dyn Imports) -> Vec<String> {
        analyse(m, imports)
            .refusals()
            .iter()
            .filter(|r| r.kind == RefusalKind::LengthOutOfRange && r.element == "len")
            .map(|r| r.reason.clone())
            .collect()
    }

    /// docs/adr/0065 §6 R9: the encoded length of a body is no more than the
    /// largest frame of the body's codec, so a field that holds that many
    /// refuses none, and one that holds a byte fewer refuses, saying how many
    /// the body encodes to.
    ///
    /// Turns red where `number_bound` answers an encoded length with no bound
    /// (the rows that fit), where it answers less than the codec's largest
    /// frame (the row one past), or where `number_fits` admits a bound past
    /// the field.
    #[test]
    fn an_encoded_length_is_held_to_the_largest_frame_of_its_body() {
        let parent = counting(ONE_BYTE);
        // Two bytes and a rest of 252 are 254, and of 253 are 255, the largest
        // one byte says; a rest of 254 makes 256.
        for rest in [1u64, 252, 253] {
            let mut imports = holding(record(&format!(r#"sce:max-size="{rest}""#)));
            assert!(
                analyse(&parent, &mut imports).is_total(),
                "a rest of {rest}: {:?}",
                out_of_range(&parent, &mut imports)
            );
        }
        let mut imports = holding(record(r#"sce:max-size="254""#));
        assert_eq!(
            analyse(&parent, &mut imports)
                .refusals()
                .iter()
                .map(|r| (r.kind, r.element.as_str(), r.reason.as_str()))
                .collect::<Vec<_>>(),
            vec![(
                RefusalKind::LengthOutOfRange,
                "len",
                "the number may be past 255, the largest its field holds: the body it counts \
                 encodes to as many as 256 bytes"
            )]
        );
    }

    /// A body whose codec has no largest frame leaves its encoded length with
    /// no bound, as it was before the body's size was asked, and the refusal
    /// says through which field of which codec the size is lost.
    ///
    /// Turns red where `number_bound` takes a body with no bound as one of no
    /// bytes, or where `derived` drops the reason the size gives.
    #[test]
    fn an_encoded_length_of_a_body_with_no_largest_frame_is_refused_by_name() {
        let parent = counting(ONE_BYTE);
        assert_eq!(
            out_of_range(&parent, &mut holding(record(""))),
            vec![
                "the number may be past 255, the largest its field holds: field 'body' holds \
                 'body_codec', whose own size is unbounded: field 'rest' (sce:bit-size=\"tail\") \
                 has no sce:max-size"
                    .to_string()
            ]
        );
        // An alias that names no codec the build could read, a codec that
        // holds itself among them, has no largest frame either.
        let unread = out_of_range(&parent, &mut NoImports);
        assert_eq!(unread.len(), 1, "{unread:?}");
        assert!(
            unread[0].starts_with(
                "the number may be past 255, the largest its field holds: field 'body' names \
                 the import 'body_codec'"
            ) && unread[0].contains("closes a cycle of imports"),
            "{unread:?}"
        );
    }

    /// docs/adr/0222: a body whose rest is bounded by a limit the build that
    /// compiles the tree fixes has no largest frame at generation, so a length
    /// that counts it is held to no number, whatever default the document
    /// writes, and the refusal names the limit. A proof made at the default
    /// would not hold of a build that raises it.
    ///
    /// Turns red where the size of such a body answers the default (the rest
    /// of 1 would then fit one byte), or where the reason drops the limit.
    #[test]
    fn an_encoded_length_of_a_body_bounded_at_the_build_is_held_to_no_default() {
        let body = sized(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                       sce:kind="codec" name="t">
                 <sce:build-limit name="rest_max"/>
                 <datamodel>
                 <sce:field id="a" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
                 <sce:field id="rest" sce:type="bytes" sce:byte="1" sce:bit-size="tail"
                            sce:max-size="rest_max=1"/>
               </datamodel></scxml>"#,
            Vec::new(),
        );
        let parent = counting(ONE_BYTE);
        assert_eq!(
            out_of_range(&parent, &mut holding(body)),
            vec![
                "the number may be past 255, the largest its field holds: field 'body' holds \
                 'body_codec', whose own size is unbounded: field 'rest' (sce:bit-size=\"tail\") \
                 is bounded by the build limit 'rest_max', which the build that compiles the \
                 tree fixes, so no number states it at generation"
                    .to_string()
            ]
        );
    }

    /// A 64-bit length holds every encoded length (docs/adr/0065 §5), whatever
    /// its body's bound, and a narrower one is held to what its encoding
    /// carries.
    #[test]
    fn an_encoded_length_in_a_64_bit_field_asks_nothing_of_its_body() {
        let wide = counting(r#"sce:type="uint64" sce:bit-size="vle""#);
        assert!(analyse(&wide, &mut holding(record(""))).is_total());
        assert!(analyse(&wide, &mut NoImports).is_total());
        let two_bytes = counting(r#"sce:type="uint16" sce:bit-size="16""#);
        assert!(analyse(&two_bytes, &mut holding(record(r#"sce:max-size="65533""#))).is_total());
        assert_eq!(
            out_of_range(&two_bytes, &mut holding(record(r#"sce:max-size="65534""#))),
            vec![
                "the number may be past 65535, the largest its field holds: the body it counts \
                 encodes to as many as 65536 bytes"
                    .to_string()
            ]
        );
    }

    /// A field of fewer bits than its type carries what those bits hold: the
    /// encode writes no others (SCE_FORGE.md, "Where a fixed field's bits
    /// lie"), so a number past them is refused as one past the type is. The top
    /// bit of a signed field is its sign, and no bit of a length.
    ///
    /// Turns red where `largest_held` answers the largest value of the type.
    #[test]
    fn a_length_is_held_to_the_bits_of_its_field_and_not_to_its_type() {
        for (ty, bits, largest, below_type) in [
            ("uint16", 8, 0xFF_u64, true),
            ("uint32", 24, 0xFF_FFFF, true),
            ("uint64", 8, 0xFF, true),
            ("int16", 8, 0x7F, true),
            ("uint16", 16, 0xFFFF, false),
            ("int8", 8, 0x7F, false),
        ] {
            let parent = counting(&format!(r#"sce:type="{ty}" sce:bit-size="{bits}""#));
            let len = &parent.fields[0];
            assert_eq!(largest_held(len), Some(largest), "{ty} in {bits} bits");
            assert_eq!(
                largest_held_below_type(len),
                below_type.then_some(largest),
                "{ty} in {bits} bits"
            );
            // The record is two bytes and its rest.
            let rest = |most: u64| record(&format!(r#"sce:max-size="{most}""#));
            assert!(
                analyse(&parent, &mut holding(rest(largest - 2))).is_total(),
                "{ty} in {bits} bits"
            );
            assert_eq!(
                out_of_range(&parent, &mut holding(rest(largest - 1))),
                vec![format!(
                    "the number may be past {largest}, the largest its field holds: the body it \
                     counts encodes to as many as {} bytes",
                    largest + 1
                )],
                "{ty} in {bits} bits"
            );
        }
    }

    /// The length of a byte string and the count of a list need no such check
    /// in an unsigned field of fewer bits than its type: the content's own type
    /// holds it to what those bits say (docs/adr/0077 §1), so no value presents
    /// a number past them.
    ///
    /// Turns red where the bound of a content is read from the type of the
    /// field that carries its length.
    #[test]
    fn a_content_is_held_to_the_bits_of_the_field_that_measures_it() {
        let m = model(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                       sce:kind="codec" name="t"><datamodel>
                 <sce:field id="len" sce:type="uint32" sce:byte="0" sce:bit-size="24"/>
                 <sce:field id="data" sce:type="bytes" sce:byte="3" sce:bit-size="length-ref"
                            sce:length-field="len"/>
               </datamodel></scxml>"#,
        );
        assert_eq!(
            byte_bound(&m.fields[1], &m.fields).and_then(|b| b.max),
            Some(0xFF_FFFF)
        );
        assert!(analyse(&m, &mut NoImports).is_total(), "{:?}", kinds(&m));
    }

    /// The largest frame of a body is counted through what it holds: a field a
    /// gate may leave out at its full width, and a codec it holds at that
    /// codec's own largest frame.
    ///
    /// Turns red where the bound of a body leaves out a gated field or a held
    /// codec (the count below is then short), or where the analysis reads a
    /// figure other than `codec_size::largest_encoded_bytes`.
    #[test]
    fn an_encoded_length_counts_a_gated_field_and_a_held_codec_at_their_largest() {
        // One byte of kind and a rest of at most `rest`.
        let leaf = |rest: u64| {
            sized(
                &format!(
                    r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                               sce:kind="codec" name="t"><datamodel>
                         <sce:field id="kind" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
                         <sce:field id="rest" sce:type="bytes" sce:byte="1" sce:bit-size="tail"
                                    sce:max-size="{rest}"/>
                       </datamodel></scxml>"#
                ),
                Vec::new(),
            )
        };
        // One byte of flags, two of a sequence number a flag gates, and the
        // leaf: 1 + 2 + (1 + rest).
        let nested = |rest: u64| {
            sized(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                           sce:kind="codec" name="t">
                     <sce:import kind="codec" src="leaf.scxml" as="leaf"/>
                     <datamodel>
                     <sce:flags id="flags" sce:type="uint8" sce:byte="0" sce:bit-size="8">
                       <sce:flag name="has_seq" bit="0"/>
                     </sce:flags>
                     <sce:field id="seq" sce:type="uint16" sce:byte="1" sce:bit-size="16"
                                sce:present-if="flags.has_seq"/>
                     <sce:embed id="inner" type="leaf" sce:byte="3"/>
                   </datamodel></scxml>"#,
                vec![("leaf", leaf(rest))],
            )
        };
        let parent = counting(ONE_BYTE);
        let by = Derivation::EncodedLengthOf {
            bodies: vec!["body".to_string()],
        };
        assert_eq!(
            number_bound(&parent, &by, &mut holding(nested(10))),
            Ok(1 + 2 + 1 + 10)
        );
        // 1 + 2 + 1 + 251 is 255, which one byte says, and one more is not.
        assert!(analyse(&parent, &mut holding(nested(251))).is_total());
        assert_eq!(
            out_of_range(&parent, &mut holding(nested(252))),
            vec![
                "the number may be past 255, the largest its field holds: the body it counts \
                 encodes to as many as 256 bytes"
                    .to_string()
            ]
        );
    }

    /// A one-byte length over bytes: an encode that refuses, stated as `root`.
    /// One length two contents share: they may disagree in size, which no type
    /// of either rules out, so the encode refuses at the length.
    fn length_codec(root: &str) -> CodecModel {
        model(&format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                       sce:kind="codec" {root} name="t"><datamodel>
                 <sce:field id="len" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
                 <sce:field id="a" sce:type="bytes" sce:byte="1" sce:bit-size="length-ref"
                            sce:length-field="len" sce:max-size="8"/>
                 <sce:field id="b" sce:type="bytes" sce:byte="2" sce:bit-size="length-ref"
                            sce:length-field="len" sce:max-size="8"/>
               </datamodel></scxml>"#
        ))
    }

    /// Scalars alone: an encode that refuses nothing, stated as `root`.
    fn scalar_codec(root: &str) -> CodecModel {
        model(&format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
                       sce:kind="codec" {root} name="t"><datamodel>
                 <sce:field id="a" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
               </datamodel></scxml>"#
        ))
    }

    fn validation(err: ForgeError) -> ValidationError {
        match err.into_positioned().0 {
            ForgeError::Validation(v) => *v,
            other => panic!("not a validation error: {other:?}"),
        }
    }

    #[test]
    fn a_codec_that_refuses_and_states_it_is_total_is_refused_where_it_refuses() {
        let err = check(&length_codec(""), &[]).expect_err("the statement is untrue");
        match validation(err) {
            ValidationError::CodecUndeclaredEncodeRefusal { element, kind, .. } => {
                assert_eq!(
                    (element.as_str(), kind.as_str()),
                    ("len", "InconsistentSource")
                );
            }
            other => panic!("another refusal: {other:?}"),
        }
        check(&length_codec(r#"sce:encode-may-fail="true""#), &[])
            .expect("a true statement is accepted");
    }

    #[test]
    fn a_codec_that_refuses_nothing_and_states_it_may_fail_is_refused() {
        let err = check(&scalar_codec(r#"sce:encode-may-fail="true""#), &[])
            .expect_err("the statement is untrue");
        assert!(matches!(
            validation(err),
            ValidationError::CodecEncodeMayFailWithoutRefusal { .. }
        ));
        check(&scalar_codec(""), &[]).expect("a true statement is accepted");
    }
}
