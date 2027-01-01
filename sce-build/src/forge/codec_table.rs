// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The table of a codec's value's layout as a model neutral of the language
//! (docs/adr/0180, D3; docs/adr/0242, D3): one row per field, in wire order,
//! each saying how the field is on the wire, what gates it, which number it
//! keeps for the rows after it and what the encode derives into it. A printer
//! spells the rows in a language, and an image holds them as data, so what a
//! codec's frames are is decided here once. The rows are lowered from the
//! codec's plan ([`EncodePlan`]), the one the printed form is printed from, so
//! the two forms read and write the same frames.
//!
//! What a target knows of its own values, the type of a field's place and
//! whether a codec it holds states a layout, the lowering asks it
//! ([`TableTarget`]). A codec whose forms no table states is answered with why
//! ([`NotATable`]).

use crate::forge::chain_scan::{chain_scan_plan, ChainScanPlan};
use crate::forge::codec_constraints::{flag_bits, DispatchBits, TagPartition, UseSite};
use crate::forge::codec_roles::{BindSite, ElementId};
use crate::forge::codec_totality::{child_alias, magnitude_bits, RefusalKind};
use crate::forge::encode_plan::{
    byte_bound, list_bound, Absent, Bound, Derive, EncodePlan, Measured, NumberInto,
};
use crate::forge::import_context::ImportContext;
use crate::forge::model::{
    BitSize, CodecEncoding, CodecField, CodecModel, CountRef, Endian, PresentIfPredicate,
    PresentIfScope, SceType, TlvKnown,
};

/// The most numbers a table keeps for the rows after the one that reads them:
/// the Rust runtime's `KEPT_NUMBERS`, and what every walker of the rows keeps.
pub const KEPT_NUMBERS: usize = 16;

/// The bits of the tag a caller hands a body it dispatches: a byte.
pub const CALLER_TAG_MASK: u64 = 0xff;

/// Why a codec's value states no layout, said as the generated unit says it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotATable(pub String);

/// What the target of a lowering knows of its own values.
pub trait TableTarget {
    /// The target's name of the type `ty`, for a refusal that says it.
    fn type_name(&self, ty: &SceType) -> String;

    /// Whether the codec imported as `alias` states its layout.
    fn laid_out(&self, alias: &str) -> bool;

    /// Whether the value holds a place for the field `at` of the codec: false
    /// for a field the encode derives, which the parts a sender fills leave
    /// out. Asked once of each field, in wire order.
    fn place(&mut self, at: usize, field: &CodecField) -> Result<bool, NotATable>;
}

/// The rows of a codec's table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecTable {
    /// One row per field, in wire order.
    pub rows: Vec<Row>,
    /// The row after them that a variant is (docs/adr/0180, D4).
    pub variant: Option<Variant>,
    /// Each refusal the table's write makes, by its kind and the element the
    /// totality analysis names it at, every one the analysis names
    /// (docs/adr/0065 §2).
    pub refusals: Vec<(RefusalKind, String)>,
}

/// One field's row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// Whether the value holds a place for the field.
    pub placed: bool,
    /// How the field is on the wire.
    pub form: Form,
    /// The clauses of its gate, any of which opens it; empty where it is not
    /// gated.
    pub gate: Vec<GateClause>,
    /// The bytes of no field the decode reads past before it.
    pub pad: u32,
    /// The slot the walker keeps its number at.
    pub keep: Option<usize>,
    /// What the encode derives into it.
    pub derive: Vec<Derivation>,
}

/// A range of the bits of a number kept at a slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bits {
    pub slot: usize,
    pub shift: u32,
    /// The bits read, from `shift`: a mask with holes where a tag leaves flags
    /// out.
    pub mask: u64,
}

impl Bits {
    /// The `width` bits from `shift` of the number kept at `slot`.
    fn range(slot: usize, shift: u32, width: u32) -> Self {
        Self {
            slot,
            shift,
            mask: flag_bits(0, width),
        }
    }
}

/// What a count or a length is read off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Count {
    /// A kept number, less `plus` which the wire adds.
    Kept { of: Bits, plus: i64 },
    /// The rest of the frame.
    Rest,
}

/// One clause of a gate: the flag of a kept number, open where it is set, or
/// where it is clear where `negate`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GateClause {
    pub of: Bits,
    pub negate: bool,
}

/// How a field is on the wire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Form {
    /// A number of `bytes` bytes.
    Fixed {
        bytes: u32,
        order: Endian,
        signed: bool,
    },
    /// A ZInt of `bits`.
    ZInt { bits: u32 },
    /// A QUIC variable-length integer of `bits` (docs/adr/0198).
    QuicVarint { bits: u32 },
    /// A byte string, or a text where `text`.
    String {
        text: bool,
        count: Count,
        bound: Bound,
    },
    /// The body of the codec imported as `alias`, read within the length its
    /// count says where it has one.
    Nested {
        alias: String,
        length: Option<Count>,
    },
    /// A list of the entries of the codec imported as `alias`.
    List {
        alias: String,
        count: Count,
        bound: Bound,
    },
    /// A chain of the entries of the codec imported as `alias`, scanned by
    /// `scan` (docs/adr/0173 decision 4); a target that judges no entry reads
    /// it observed.
    Chain { alias: String, scan: ChainScanPlan },
}

/// Which derivation the encode writes into a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DerivedFrom {
    /// The bytes or entries of a row's field.
    Count,
    /// The encoded length of a row's body.
    Length,
    /// A flag set where the gated field of a row is there.
    Present,
    /// A flag set where it is not.
    Absent,
    /// The tag of the arm the variant holds.
    Tag,
}

/// One derivation the encode writes into a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Derivation {
    /// The lowest bit of the range it is written into.
    pub shift: u32,
    /// How many bits the range is.
    pub width: u32,
    pub from: DerivedFrom,
    /// The row it is derived from.
    pub from_row: usize,
}

/// The variant of a codec: where its tag is read from, its arms in the order the
/// codec declares them, the default arm last, and the arm a value made by
/// default holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Variant {
    pub tag: TagSource,
    pub arms: Vec<Arm>,
    pub made: usize,
}

/// Where a variant's tag is read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagSource {
    /// Bits of a kept number.
    Kept(Bits),
    /// The tag the caller hands the codec, its one input.
    Caller,
}

/// One arm of a variant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arm {
    /// The tag that names it; `None` for the default arm.
    pub tag: Option<u64>,
    /// The build feature it is compiled under (docs/adr/0072).
    pub feature: Option<String>,
    /// The codec its body is, by its alias.
    pub body: String,
    /// The bits of a field read before it that its body is handed as its
    /// caller's tag.
    pub handed: Option<Bits>,
}

/// The number a count is read off: a field whole, or a range of its bits.
struct Counted {
    field: String,
    shift: u32,
    width: u32,
}

impl Counted {
    /// The number `reference` names, `field` or `field.flag`, of the fields
    /// of `m`.
    fn of(m: &CodecModel, reference: &str) -> Result<Self, NotATable> {
        match reference.split_once('.') {
            None => Ok(Self {
                field: reference.trim().to_string(),
                shift: 0,
                width: 64,
            }),
            Some((field, flag)) => {
                let def = m
                    .fields
                    .iter()
                    .find(|f| f.id == field.trim())
                    .and_then(|f| f.flags.iter().find(|d| d.name == flag.trim()))
                    .ok_or_else(|| NotATable(format!("the count `{reference}` names no flag")))?;
                Ok(Self {
                    field: field.trim().to_string(),
                    shift: def.bit,
                    width: def.width,
                })
            }
        }
    }

    fn whole(&self) -> bool {
        self.width == 64
    }
}

/// A form with the count it is read by still named by its field, before the
/// slots of the kept numbers are known.
enum Read {
    Fixed {
        bytes: u32,
        order: Endian,
        signed: bool,
    },
    ZInt {
        bits: u32,
    },
    QuicVarint {
        bits: u32,
    },
    String {
        text: bool,
        bound: Bound,
    },
    Nested {
        alias: String,
    },
    List {
        alias: String,
        bound: Bound,
    },
    Chain {
        alias: String,
        scan: ChainScanPlan,
    },
}

/// A clause of a gate, by the field it reads.
struct Clause {
    carrier: usize,
    bit: u32,
    width: u32,
    negate: bool,
}

/// Keep the number of the field at `at` for the rows after it.
fn keep(kept: &mut Vec<usize>, at: usize) {
    if !kept.contains(&at) {
        kept.push(at);
    }
}

/// The table of the positional codec `m`, whose imports are `imports`, for
/// `target`, or why no table states it.
pub fn lower(
    m: &CodecModel,
    imports: &[ImportContext],
    target: &mut dyn TableTarget,
) -> Result<CodecTable, NotATable> {
    let no = |why: String| Err(NotATable(why));
    if m.encoding != CodecEncoding::Positional {
        return no("its encoding is not positional, and a table states a positional codec".into());
    }
    // docs/adr/0232: a table writes a value whose layout it states, and a
    // consumer's own type states none, so a codec whose writer reads that
    // value where it lies is printed.
    if m.source.is_in_place() {
        return no(
            "it reads a consumer's value where it lies (sce:source=\"in-place\"), whose \
             layout no table states"
                .into(),
        );
    }
    if !m.flag_inputs.is_empty() {
        return no("its caller hands it flag inputs, which no table reads".into());
    }
    let plan = EncodePlan::of(m, imports);
    if !plan.groups().is_empty() {
        return no("a gate decides a group of its fields, which no table states".into());
    }
    let index = |id: &str| m.fields.iter().position(|f| f.id == id);
    // The fields whose number a later row reads: a gate's carrier, a count, a
    // body's length. Each keeps it at a slot of the walker's frame.
    let mut kept: Vec<usize> = Vec::new();
    let mut reads: Vec<Read> = Vec::new();
    let mut gates: Vec<Vec<Clause>> = Vec::new();
    let mut counts: Vec<Option<Counted>> = Vec::new();
    let mut placed: Vec<bool> = Vec::new();
    let mut static_offset = Some(0u32);
    let mut pads: Vec<u32> = Vec::new();
    for (at, f) in m.fields.iter().enumerate() {
        // A frame that lays its fields out by byte pads a fixed field to its
        // offset past a byte no field holds, and its payload, the last field,
        // to its offset where a field is aligned for DMA: the decode reads the
        // padding past and the encode writes it as zeros (docs/adr/0095 §2).
        let padded = m.positional_layout_is_valid()
            && (matches!(f.bit_size, BitSize::Fixed { .. })
                || (f.is_variable_length() && m.has_dma_aligned_fields()));
        let pad = match static_offset {
            Some(offset) if f.byte_offset == offset => 0,
            Some(offset) if padded && f.byte_offset > offset => f.byte_offset - offset,
            Some(_) => {
                return no(format!(
                    "the field `{}` is not at the byte after the field before it",
                    f.id
                ))
            }
            None => 0,
        };
        let gate = match &f.present_if {
            Some(predicate) => clauses(m, at, predicate)?,
            None => Vec::new(),
        };
        let is_placed = target.place(at, f)?;
        if !is_placed
            && !matches!(
                f.bit_size,
                BitSize::Fixed { .. } | BitSize::Vle { .. } | BitSize::QuicVarint { .. }
            )
        {
            return no(format!(
                "the parts hold no field `{}`, which is no number the encode derives",
                f.id
            ));
        }
        let (read, counted) = read_of(m, imports, &plan, f, target)?;
        if let Some(counted) = &counted {
            let Some(carrier) = index(&counted.field) else {
                return no(format!("the count of `{}` names no field", f.id));
            };
            let carrier_field = &m.fields[carrier];
            if carrier >= at || carrier_field.present_if.is_some() {
                return no(format!(
                    "the count of `{}` is read off `{}`, which is not a field always read before it",
                    f.id, carrier_field.id
                ));
            }
            keep(&mut kept, carrier);
        }
        for clause in &gate {
            keep(&mut kept, clause.carrier);
        }
        static_offset = match (static_offset, &read, gate.is_empty()) {
            (Some(offset), Read::Fixed { bytes, .. }, true) => Some(offset + pad + bytes),
            _ => None,
        };
        placed.push(is_placed);
        reads.push(read);
        gates.push(gate);
        counts.push(counted);
        pads.push(pad);
    }
    // A variant is the row after the fields, over the value's enum: its tag a
    // range of a field read before it, or its caller's, and each arm's body
    // read by its own table (docs/adr/0180, D4).
    let variant = variant_of(m, imports, &plan, &reads, target)?;
    for carrier in variant.iter().flat_map(Found::carriers) {
        keep(&mut kept, carrier);
    }
    if kept.len() > KEPT_NUMBERS {
        return no(format!(
            "{} of its fields are read by a field after them, past the {KEPT_NUMBERS} numbers a table keeps",
            kept.len()
        ));
    }
    kept.sort_unstable();
    let slot = |at: usize| kept.iter().position(|k| *k == at).unwrap_or_default();
    let mut derive = derivations(m, &plan)?;
    // The encode writes the tag of the arm the value holds into the bits its
    // variant's tag reads, the holes its mask leaves kept.
    if let Some(Found {
        tag:
            FoundTag::Field {
                field,
                shift,
                width,
                ..
            },
        ..
    }) = &variant
    {
        derive.push((
            *field,
            Derivation {
                shift: *shift,
                width: *width,
                from: DerivedFrom::Tag,
                from_row: m.fields.len(),
            },
        ));
    }
    // Every count the decode reads off a number is a number the encode
    // derives, or a value could state a count its field does not hold.
    for (at, counted) in counts.iter().enumerate() {
        let Some(counted) = counted else { continue };
        let carrier = index(&counted.field).unwrap_or_default();
        let range = if counted.whole() {
            magnitude_bits(&m.fields[carrier]).map(|width| (0, width))
        } else {
            Some((counted.shift, counted.width))
        };
        let derived = derive.iter().any(|(row, d)| {
            *row == carrier && d.from_row == at && Some((d.shift, d.width)) == range
        });
        if !derived {
            return no(format!(
                "the count of `{}` is not a number the encode derives from it",
                m.fields[at].id
            ));
        }
    }
    let gated: Vec<bool> = gates
        .iter()
        .zip(&placed)
        .map(|(gate, placed)| !gate.is_empty() && *placed)
        .collect();
    let refusals = row_refusals(m, &plan, &reads, &gated, &derive, variant.is_some())?;
    let mut rows = Vec::with_capacity(m.fields.len());
    for (at, read) in reads.into_iter().enumerate() {
        let f = &m.fields[at];
        let count = |plus: i64| match &counts[at] {
            Some(c) => Count::Kept {
                of: Bits::range(slot(index(&c.field).unwrap_or_default()), c.shift, c.width),
                plus,
            },
            None => Count::Rest,
        };
        let form = match read {
            Read::Fixed {
                bytes,
                order,
                signed,
            } => Form::Fixed {
                bytes,
                order,
                signed,
            },
            Read::ZInt { bits } => Form::ZInt { bits },
            Read::QuicVarint { bits } => Form::QuicVarint { bits },
            Read::String { text, bound } => Form::String {
                text,
                count: count(f.length_arith.map_or(0, i64::from)),
                bound,
            },
            Read::Nested { alias } => Form::Nested {
                alias,
                length: counts[at].is_some().then(|| count(0)),
            },
            Read::List { alias, bound } => Form::List {
                alias,
                count: count(0),
                bound,
            },
            Read::Chain { alias, scan } => Form::Chain { alias, scan },
        };
        rows.push(Row {
            placed: placed[at],
            form,
            gate: gates[at]
                .iter()
                .map(|c| GateClause {
                    of: Bits::range(slot(c.carrier), c.bit, c.width),
                    negate: c.negate,
                })
                .collect(),
            pad: pads[at],
            keep: kept.contains(&at).then(|| slot(at)),
            derive: derive
                .iter()
                .filter(|(row, _)| *row == at)
                .map(|(_, d)| *d)
                .collect(),
        });
    }
    let variant = variant.map(|found| Variant {
        tag: match found.tag {
            FoundTag::Field {
                field, shift, mask, ..
            } => TagSource::Kept(Bits {
                slot: slot(field),
                shift,
                mask,
            }),
            FoundTag::Caller => TagSource::Caller,
        },
        arms: found
            .arms
            .into_iter()
            .map(|arm| Arm {
                tag: arm.tag,
                feature: arm.feature,
                body: arm.body,
                handed: arm
                    .handed
                    .map(|(field, shift, width)| Bits::range(slot(field), shift, width)),
            })
            .collect(),
        made: found.made,
    });
    Ok(CodecTable {
        rows,
        variant,
        refusals,
    })
}

/// Each refusal the totality analysis of `plan` names (docs/adr/0065 §2), as
/// the row of the table of `m` that makes it, or why no row makes one: the
/// walker's one write refuses a gated field whose presence disagrees with its
/// gate where the row holds the field (`gated`), a number past the bits a
/// derivation writes it into, two derivations of one range that disagree, a
/// length less the offset its count adds that would be negative, and a body,
/// a list's entry or an arm's body its own table refuses. `reads` and
/// `derive` are the rows' reads and derivations; `variant` says a row
/// writes the codec's variant.
fn row_refusals(
    m: &CodecModel,
    plan: &EncodePlan<'_>,
    reads: &[Read],
    gated: &[bool],
    derive: &[(usize, Derivation)],
    variant: bool,
) -> Result<Vec<(RefusalKind, String)>, NotATable> {
    let row_of = |field: &str| m.fields.iter().position(|f| f.id == field);
    // The derivations written into what `element` names: a field's number,
    // or the bits of a flag of its carrier.
    let derivations_into = |element: &str| -> usize {
        let named = match element.split_once('.') {
            Some((field, flag)) => row_of(field).and_then(|at| {
                m.fields[at]
                    .flags
                    .iter()
                    .find(|def| def.name == flag)
                    .map(|def| (at, Some((def.bit, def.width))))
            }),
            None => row_of(element).map(|at| (at, None)),
        };
        named.map_or(0, |(at, bits)| {
            derive
                .iter()
                .filter(|(row, d)| *row == at && bits.is_none_or(|b| (d.shift, d.width) == b))
                .count()
        })
    };
    let mut out = Vec::new();
    for refusal in plan.totality.refusals() {
        let element = refusal.element.as_str();
        let made = match refusal.kind {
            RefusalKind::PresentIfMismatch => {
                plan.gate_checks.iter().any(|f| f.id == element)
                    && row_of(element).is_some_and(|at| gated.get(at).copied().unwrap_or(false))
            }
            RefusalKind::LengthOutOfRange => {
                derivations_into(element) > 0
                    || row_of(element)
                        .is_some_and(|at| m.fields[at].length_arith.is_some_and(|plus| plus != 0))
            }
            RefusalKind::InconsistentSource => derivations_into(element) > 1,
            // A value past what a 64-bit QUIC integer carries, which its row
            // refuses as it writes it (docs/adr/0198 D5).
            RefusalKind::VarintOutOfRange => row_of(element)
                .is_some_and(|at| matches!(reads.get(at), Some(Read::QuicVarint { .. }))),
            RefusalKind::Child => {
                row_of(element).is_some_and(|at| {
                    matches!(
                        reads.get(at),
                        Some(Read::Nested { .. } | Read::List { .. } | Read::Chain { .. })
                    )
                }) || (variant
                    && m.variant.iter().any(|v| {
                        v.arms
                            .iter()
                            .chain(v.default_arm.iter())
                            .any(|arm| arm.body_alias == element)
                    }))
            }
            _ => false,
        };
        if !made {
            return Err(NotATable(format!(
                "its encode refuses at `{element}` ({}), which no row of a table makes",
                refusal.kind
            )));
        }
        out.push((refusal.kind, refusal.element.clone()));
    }
    Ok(out)
}

/// The clauses of the gate `predicate` of the field at `at` of `m`: each a
/// flag of a carrier always read before it.
fn clauses(
    m: &CodecModel,
    at: usize,
    predicate: &PresentIfPredicate,
) -> Result<Vec<Clause>, NotATable> {
    let field = &m.fields[at];
    let mut out = Vec::new();
    // A table spells a disjunction of clauses (docs/adr/0100, Landing order
    // step 1); any other formula is refused by name before a table is asked
    // for (`codec_construct_refusal`), and is no table here either.
    let Some(clauses) = predicate.clauses() else {
        return Err(NotATable(format!(
            "the gate of `{}` is a formula that is no disjunction of clauses",
            field.id
        )));
    };
    for p in clauses {
        if p.scope != PresentIfScope::Local {
            return Err(NotATable(format!(
                "the gate of `{}` reads no flag of a field of the codec's own",
                field.id
            )));
        }
        let carrier = m
            .fields
            .iter()
            .position(|f| f.id == p.field_id)
            .filter(|c| *c < at && m.fields[*c].present_if.is_none())
            .ok_or_else(|| {
                NotATable(format!(
                    "the gate of `{}` reads `{}`, which is not a field always read before it",
                    field.id, p.field_id
                ))
            })?;
        let def = m.fields[carrier]
            .flags
            .iter()
            .find(|d| d.name == p.flag_name)
            .ok_or_else(|| {
                NotATable(format!(
                    "the gate of `{}` names no flag of `{}`",
                    field.id, p.field_id
                ))
            })?;
        out.push(Clause {
            carrier,
            bit: def.bit,
            width: def.width,
            negate: p.negate,
        });
    }
    Ok(out)
}

/// The width of a number of the type `ty` and whether it is signed, or
/// `None` for a type that is no integer or float.
fn number(ty: &SceType) -> Option<(u32, bool)> {
    Some(match ty {
        SceType::Uint8 => (8, false),
        SceType::Uint16 => (16, false),
        SceType::Uint32 => (32, false),
        SceType::Uint64 => (64, false),
        SceType::Int8 => (8, true),
        SceType::Int16 => (16, true),
        SceType::Int32 => (32, true),
        SceType::Int64 => (64, true),
        SceType::Float32 => (32, false),
        SceType::Float64 => (64, false),
        _ => return None,
    })
}

/// Whether the codec imported as `alias` is a body its caller's tag
/// dispatches: a variant with no tag of its own, read handed the tag.
fn caller_tagged(imports: &[ImportContext], alias: &str) -> bool {
    imports
        .iter()
        .any(|i| i.alias == alias && i.codec_variant_is_caller_tag)
}

/// Whether `alias` names a codec `imports` holds.
fn names_a_codec(imports: &[ImportContext], alias: &str) -> bool {
    imports
        .iter()
        .any(|i| i.alias == alias && i.kind == "codec")
}

/// How the row of the field `f` reads it, and the number its count is read off.
fn read_of(
    m: &CodecModel,
    imports: &[ImportContext],
    plan: &EncodePlan<'_>,
    f: &CodecField,
    target: &mut dyn TableTarget,
) -> Result<(Read, Option<Counted>), NotATable> {
    let no = |why: String| Err(NotATable(why));
    match &f.bit_size {
        BitSize::Fixed { bits } => {
            let bits = *bits;
            if f.bit_offset.is_some() || !matches!(bits, 8 | 16 | 32 | 64) {
                return no(format!(
                    "the field `{}` is {bits} bits within a byte, which no table states",
                    f.id
                ));
            }
            let Some((width, signed)) = number(&f.sce_type) else {
                return no(format!(
                    "the field `{}` holds a {}, which no table states",
                    f.id,
                    target.type_name(&f.sce_type)
                ));
            };
            if width != bits {
                return no(format!(
                    "the field `{}` is {bits} bits held in a number of {width}",
                    f.id
                ));
            }
            Ok((
                Read::Fixed {
                    bytes: bits / 8,
                    order: f.effective_endian(m.default_endian),
                    signed,
                },
                None,
            ))
        }
        BitSize::Vle { width_bits } => {
            let unsigned = matches!(
                (&f.sce_type, width_bits),
                (SceType::Uint16, 16) | (SceType::Uint32, 32) | (SceType::Uint64, 64)
            );
            if !unsigned {
                return no(format!(
                    "the field `{}` is a ZInt of {width_bits} bits held in a {}, which no table states",
                    f.id,
                    target.type_name(&f.sce_type)
                ));
            }
            Ok((Read::ZInt { bits: *width_bits }, None))
        }
        BitSize::QuicVarint { width_bits } => {
            let unsigned = matches!(
                (&f.sce_type, width_bits),
                (SceType::Uint8, 8)
                    | (SceType::Uint16, 16)
                    | (SceType::Uint32, 32)
                    | (SceType::Uint64, 64)
            );
            if !unsigned {
                return no(format!(
                    "the field `{}` is a QUIC integer of {width_bits} bits held in a {}, which no table states",
                    f.id,
                    target.type_name(&f.sce_type)
                ));
            }
            Ok((Read::QuicVarint { bits: *width_bits }, None))
        }
        BitSize::LengthRef { .. } | BitSize::Tail => {
            let text = match f.sce_type {
                SceType::String => true,
                SceType::Bytes => false,
                _ => {
                    return no(format!(
                        "the field `{}` has a length and holds no byte string or text",
                        f.id
                    ))
                }
            };
            let counted = match f.length_field() {
                Some(reference) => Some(Counted::of(m, reference)?),
                None => {
                    if m.fields.last().map(|last| last.id.as_str()) != Some(f.id.as_str()) {
                        return no(format!(
                            "the field `{}` takes the frame's rest before another field",
                            f.id
                        ));
                    }
                    None
                }
            };
            if f.length_arith
                .is_some_and(|arith| i8::try_from(arith).is_err())
            {
                return no(format!("the length of `{}` is offset past a byte", f.id));
            }
            Ok((
                Read::String {
                    text,
                    bound: byte_bound(f, &m.fields),
                },
                counted,
            ))
        }
        BitSize::Embed => {
            let alias = f.embed_body_alias.as_deref().unwrap_or_default();
            if !target.laid_out(alias) {
                return no(format!(
                    "the field `{}` holds `{alias}`, whose value states no layout",
                    f.id
                ));
            }
            if caller_tagged(imports, alias) {
                return no(format!(
                    "the field `{}` holds `{alias}`, a body its caller's tag dispatches, which the row of a body hands nothing",
                    f.id
                ));
            }
            let counted = match &f.embed_length_from {
                Some(reference) => Some(Counted::of(m, reference)?),
                None => None,
            };
            if !names_a_codec(imports, alias) {
                return no(format!(
                    "the field `{}` holds `{alias}`, which names no codec it imports",
                    f.id
                ));
            }
            Ok((
                Read::Nested {
                    alias: alias.to_string(),
                },
                counted,
            ))
        }
        BitSize::Repeat { count_ref } => {
            let alias = list_entry(imports, plan, f, target)?;
            let counted = match count_ref {
                CountRef::LengthField(reference) => Some(Counted::of(m, reference)?),
                CountRef::UntilEof => {
                    if m.fields.last().map(|last| last.id.as_str()) != Some(f.id.as_str()) {
                        return no(format!(
                            "the list `{}` takes the frame's rest before another field",
                            f.id
                        ));
                    }
                    None
                }
                // docs/adr/0100 §5.1: where such a list ends is decided by its
                // element's arms, which no row of the table reads.
                CountRef::UntilUnmatched => {
                    return no(format!(
                        "the list `{}` ends before a byte its element names no arm for",
                        f.id
                    ));
                }
            };
            Ok((
                Read::List {
                    alias,
                    bound: list_bound(f, &m.fields),
                },
                counted,
            ))
        }
        // docs/adr/0180, D6, amendment of 2026-12-22: a view that keeps the
        // body of an identity as its view keeps it where the walk reads the
        // body, in a place of the sum its set's bodies state
        // (`ChainBodies::Keeps`), which the table's walker, generic over no
        // view, is handed none of: the codec is printed, its unit saying why,
        // and no build keeps the entry where another keeps the body.
        BitSize::TlvChain {
            admission: Some(admission),
            ..
        } if admission.known.iter().any(TlvKnown::keeps_its_body) => {
            let kept: Vec<String> = admission
                .known
                .iter()
                .filter(|known| known.keeps_its_body())
                .map(|known| {
                    format!(
                        "the identity `{}` as its view (keep=\"{}\")",
                        known.id_text,
                        known.keep.as_deref().unwrap_or_default()
                    )
                })
                .collect();
            no(format!(
                "the chain `{}` keeps the body of {}, which no table's walker reads",
                f.id,
                kept.join(" and of ")
            ))
        }
        // docs/adr/0199, D7: a table writes a list of the parts by the run
        // it is laid out as, and a chain placed by identity holds a place for
        // each identity, which no row states: the codec is written printed.
        BitSize::TlvChain {
            admission: Some(admission),
            ..
        } if admission.place_by_identity => no(format!(
            "the chain `{}` places its parts by identity, which no table writes",
            f.id
        )),
        // docs/adr/0180, amendment of 2026-12-18: a chain whose kept
        // identities are written from fields of their own writes each before
        // its tail with a header the document fixes, which no row states: the
        // codec is written printed.
        BitSize::TlvChain {
            admission: Some(admission),
            ..
        } if admission.tail.is_some() => no(format!(
            "the chain `{}` writes its kept identities from fields of their own, which no \
             table writes",
            f.id
        )),
        BitSize::TlvChain { .. } => {
            let alias = list_entry(imports, plan, f, target)?;
            let entry_fields = imports
                .iter()
                .find(|i| i.alias == alias && i.kind == "codec")
                .map(|i| i.codec_fields.as_slice())
                .unwrap_or_default();
            // The scan reads the chain's rule as data, a range of a carrier its
            // entry answers; a rule its entry answers by no carrier is read as
            // a type, which no row names. A chain that carries a test of the
            // entry before it to the next (`<sce:entry-flag-bind>`) hands its
            // entries a flag input, so its entry states no layout and
            // `list_entry` has refused it above: no row rewrites an input.
            let scan = chain_scan_plan(f, entry_fields, 0).map_err(|why| {
                NotATable(format!(
                    "the chain `{}` is scanned by no table: {why}",
                    f.id
                ))
            })?;
            // The rule's ranges are bits of a number every entry holds, which
            // the walker reads off the entry's row of that place.
            let carrier = entry_fields.get(usize::from(scan.carrier()));
            let numbered = carrier.is_some_and(|c| {
                c.present_if.is_none()
                    && matches!(
                        c.bit_size,
                        BitSize::Fixed { .. } | BitSize::Vle { .. } | BitSize::QuicVarint { .. }
                    )
            });
            if !numbered {
                return no(format!(
                    "the chain `{}` reads its rule off a field of its entry that is no number every entry holds",
                    f.id
                ));
            }
            Ok((Read::Chain { alias, scan }, None))
        }
    }
}

/// The codec the entries of the list or the chain `f` are, by its alias, which
/// the row's walker can read.
fn list_entry(
    imports: &[ImportContext],
    plan: &EncodePlan<'_>,
    f: &CodecField,
    target: &mut dyn TableTarget,
) -> Result<String, NotATable> {
    let alias = child_alias(f).unwrap_or_default();
    let has_laws = plan
        .roles
        .list_laws
        .iter()
        .any(|law| matches!(&law.binder.site, BindSite::List { field } if *field == f.id));
    if has_laws {
        return Err(NotATable(format!(
            "the list `{}` holds its entries to a law, which no table states",
            f.id
        )));
    }
    if !target.laid_out(alias) {
        return Err(NotATable(format!(
            "the list `{}` holds `{alias}`, whose value states no layout",
            f.id
        )));
    }
    if caller_tagged(imports, alias) {
        return Err(NotATable(format!(
            "the list `{}` holds `{alias}`, a body its caller's tag dispatches, which the row of a list hands nothing",
            f.id
        )));
    }
    if !names_a_codec(imports, alias) {
        return Err(NotATable(format!(
            "the list `{}` holds `{alias}`, which names no codec it imports",
            f.id
        )));
    }
    Ok(alias.to_string())
}

/// A variant as it is found, its numbers named by their fields before their
/// slots are known.
struct Found {
    tag: FoundTag,
    arms: Vec<FoundArm>,
    made: usize,
}

enum FoundTag {
    /// The bits `mask` from `shift` of the number of the field at `field`, into
    /// whose `width` bits from `shift` the encode derives the tag.
    Field {
        field: usize,
        shift: u32,
        mask: u64,
        width: u32,
    },
    Caller,
}

struct FoundArm {
    tag: Option<u64>,
    feature: Option<String>,
    body: String,
    /// The field, the lowest bit and the width of the bits handed to the body.
    handed: Option<(usize, u32, u32)>,
}

impl Found {
    /// The fields whose number the variant's row reads: its tag's and each
    /// one whose bits an arm's body is handed.
    fn carriers(&self) -> Vec<usize> {
        let tag = match self.tag {
            FoundTag::Field { field, .. } => Some(field),
            FoundTag::Caller => None,
        };
        tag.into_iter()
            .chain(
                self.arms
                    .iter()
                    .filter_map(|arm| arm.handed.map(|(field, _, _)| field)),
            )
            .collect()
    }
}

/// The variant of `m`, whose imports are `imports` and whose plan is `plan`,
/// over the reads of its fields `reads`; `None` for a codec with no variant,
/// and why no table states it where none does.
fn variant_of(
    m: &CodecModel,
    imports: &[ImportContext],
    plan: &EncodePlan<'_>,
    reads: &[Read],
    target: &mut dyn TableTarget,
) -> Result<Option<Found>, NotATable> {
    let Some(v) = &m.variant else {
        return Ok(None);
    };
    let no = |why: String| Err(NotATable(why));
    if v.peek_byte.is_some() {
        return no(
            "its variant's tag is a byte its arm's body reads again, which no table states".into(),
        );
    }
    if v.crosses_any() {
        return no(
            "a build crosses an arm of its variant (docs/adr/0072, amendment of 2026-12-15), \
             whose bytes no table's row reads"
                .into(),
        );
    }
    if !v.refusals.is_empty() {
        return no(
            "its variant refuses tags by rule (docs/adr/0100 §2), which no table's row states"
                .into(),
        );
    }
    let tag = match &v.tag_field {
        None => FoundTag::Caller,
        Some(id) => {
            let field = m
                .fields
                .iter()
                .position(|f| &f.id == id)
                .filter(|at| {
                    m.fields[*at].present_if.is_none()
                        && matches!(
                            reads.get(*at),
                            Some(Read::Fixed { .. } | Read::ZInt { .. } | Read::QuicVarint { .. })
                        )
                })
                .ok_or_else(|| {
                    NotATable(format!(
                        "the tag of its variant is read off `{id}`, which is no number always read"
                    ))
                })?;
            match &v.tag_flag {
                None => {
                    let partition = TagPartition::of(m).ok_or_else(|| {
                        NotATable(format!(
                            "the tag of its variant leaves flags of `{id}` out that resolve to no bits"
                        ))
                    })?;
                    FoundTag::Field {
                        field,
                        shift: 0,
                        mask: partition.mask,
                        width: partition.width,
                    }
                }
                Some(flag) => {
                    let def = m.fields[field]
                        .flags
                        .iter()
                        .find(|d| &d.name == flag)
                        .ok_or_else(|| {
                            NotATable(format!("the tag of its variant names no flag of `{id}`"))
                        })?;
                    let width = def.width.max(1);
                    FoundTag::Field {
                        field,
                        shift: def.bit,
                        mask: flag_bits(0, width),
                        width,
                    }
                }
            }
        }
    };
    let mask = match tag {
        FoundTag::Field { mask, .. } => mask,
        FoundTag::Caller => CALLER_TAG_MASK,
    };
    if plan.arms.len() > usize::from(u8::MAX) {
        return no(format!(
            "its variant has {} arms, past the {} a table's enum names by a byte",
            plan.arms.len(),
            u8::MAX
        ));
    }
    let mut arms = Vec::with_capacity(plan.arms.len());
    for arm in &plan.arms {
        let held = arm.held();
        let (named, site) = match arm.tag {
            Some(tag) => (format!("the arm {tag:#x}"), UseSite::Arm { tag }),
            None => ("the default arm".to_string(), UseSite::Default),
        };
        if arm.tag.is_some_and(|tag| tag & !mask != 0) {
            return no(format!(
                "{named} is a tag past the bits its variant's tag reads"
            ));
        }
        // The arm's codec and the one it holds both state their layouts: the
        // view's hook answers the table through the arm's codec's hook.
        if let Some(alias) = [arm.codec, held]
            .into_iter()
            .find(|alias| !target.laid_out(alias))
        {
            return no(format!(
                "{named} holds `{alias}`, whose value states no layout"
            ));
        }
        if arm.by_default && arm.feature.is_some() {
            return no(format!(
                "{named}, which a value made by default holds, is compiled under a build feature"
            ));
        }
        // A body its caller's tag dispatches is handed the bits of the flag
        // its import names where they are the default arm's tag's; a known
        // arm whose tag fixes them holds the one arm of the body they name
        // (`encode_plan::Arm::held`), which is handed nothing.
        let handed = match plan.arm_dispatches.iter().find(|d| d.site == site) {
            None => None,
            Some(dispatch) => match dispatch.bits {
                DispatchBits::Derived => {
                    return no(format!(
                        "{named} hands its body bits the encode derives from the body's arm, which no table derives"
                    ))
                }
                DispatchBits::Known { .. } => None,
                DispatchBits::Held => {
                    let carrier = m
                        .fields
                        .iter()
                        .position(|f| f.id == dispatch.carrier.id)
                        .filter(|c| m.fields[*c].present_if.is_none())
                        .ok_or_else(|| {
                            NotATable(format!(
                                "{named} hands its body bits of `{}`, which is not a field always read",
                                dispatch.carrier.id
                            ))
                        })?;
                    Some((carrier, dispatch.flag.bit, dispatch.flag.width.max(1)))
                }
            },
        };
        if handed.is_none() && caller_tagged(imports, held) {
            return no(format!(
                "{named} holds `{held}`, a body its caller's tag dispatches, with a tag no row hands it"
            ));
        }
        if !names_a_codec(imports, held) {
            return no(format!(
                "{named} holds `{held}`, which names no codec it imports"
            ));
        }
        arms.push(FoundArm {
            tag: arm.tag,
            feature: arm.feature.map(str::to_string),
            body: held.to_string(),
            handed,
        });
    }
    Ok(Some(Found {
        tag,
        arms,
        made: plan
            .arms
            .iter()
            .position(|arm| arm.by_default)
            .unwrap_or_default(),
    }))
}

/// Each derivation of the plan of `m`, by the row it is written into: a
/// count, a length or a body's encoded length, into a field or a flag of a
/// carrier, and a flag set where the fields it gates are present.
fn derivations(
    m: &CodecModel,
    plan: &EncodePlan<'_>,
) -> Result<Vec<(usize, Derivation)>, NotATable> {
    let row = |id: &str| m.fields.iter().position(|f| f.id == id);
    let range = |element: &ElementId| -> Option<(usize, u32, u32)> {
        match element {
            ElementId::Field(id) => {
                let at = row(id)?;
                Some((at, 0, magnitude_bits(&m.fields[at])?))
            }
            ElementId::Flag { field, flag } => {
                let at = row(field)?;
                let def = m.fields[at].flags.iter().find(|d| &d.name == flag)?;
                Some((at, def.bit, def.width))
            }
            ElementId::Variant => None,
        }
    };
    let mut out = Vec::new();
    for derived in &plan.derivations {
        let located = || {
            range(&derived.element).ok_or_else(|| {
                NotATable(format!(
                    "the encode derives `{}`, which no row of a table holds",
                    derived.element
                ))
            })
        };
        match &derived.by {
            Derive::Number(number) => {
                let (at, shift, width) = located()?;
                let [measure] = number.measures.as_slice() else {
                    return Err(NotATable(format!(
                        "the number `{}` measures {} fields, which no table derives",
                        derived.element,
                        number.measures.len()
                    )));
                };
                if let NumberInto::Field { absent, .. } = &number.into {
                    if matches!(absent, Absent::Group | Absent::Stated) {
                        return Err(NotATable(format!(
                            "the number `{}` is stated by the value where its content is absent",
                            derived.element
                        )));
                    }
                }
                let (from, of) = match &measure.of {
                    Measured::Bytes { field, .. } => (DerivedFrom::Count, field.id.as_str()),
                    Measured::Entries { list } => (DerivedFrom::Count, list.id.as_str()),
                    Measured::Encoded { body, .. } => (DerivedFrom::Length, body.id.as_str()),
                    Measured::Says { .. } | Measured::Start { .. } | Measured::ArmSays { .. } => {
                        return Err(NotATable(format!(
                            "the number `{}` is an input a held codec says, which no table derives",
                            derived.element
                        )))
                    }
                };
                let from_row = row(of).unwrap_or_default();
                out.push((
                    at,
                    Derivation {
                        shift,
                        width,
                        from,
                        from_row,
                    },
                ));
            }
            Derive::Presence(presence) => {
                let (at, shift, width) = located()?;
                if presence.together {
                    return Err(NotATable(format!(
                        "the flag `{}` decides a group, which no table states",
                        derived.element
                    )));
                }
                for (gated, clear) in &presence.of {
                    out.push((
                        at,
                        Derivation {
                            shift,
                            width,
                            from: if *clear {
                                DerivedFrom::Absent
                            } else {
                                DerivedFrom::Present
                            },
                            from_row: row(&gated.id).unwrap_or_default(),
                        },
                    ));
                }
            }
            // The flag that says another entry of a chain follows is set on
            // each entry but the last by the chain's row, in place of what the
            // entry holds (docs/adr/0065 §6 R7).
            Derive::ChainContinuation => {}
            // The tag is derived once, into the bits the variant's tag reads,
            // by the variant's row, whichever flags of its field it covers.
            Derive::VariantTag => {}
            // A value the document fixes is checked against the frame by the
            // decode (docs/adr/0100 §3), a refusal no row of a table makes.
            Derive::Fixed { .. } => {
                return Err(NotATable(format!(
                    "the document fixes `{}`, and no row of a table holds a frame to a value",
                    derived.element
                )))
            }
            Derive::ParentTag(_) | Derive::ArmFlag { .. } => {
                return Err(NotATable(format!(
                    "the encode derives `{}` from the arm a body or a group holds, which no table states",
                    derived.element
                )))
            }
        }
    }
    Ok(out)
}
