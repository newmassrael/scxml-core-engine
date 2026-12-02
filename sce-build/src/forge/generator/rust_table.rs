// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The table of a Rust codec's value's layout (docs/adr/0180, D3): one row per
//! field, in wire order, each saying where the field is in the value
//! (`offset_of!`), how it is on the wire, what gates it, which number it keeps
//! for the rows after it and what the encode derives into it. The rows are
//! lowered from the codec's plan ([`EncodePlan`]), the one the printed form is
//! printed from, so the two forms read and write the same frames.
//!
//! A codec whose forms no table states keeps its printed form, and the lowering
//! answers why ([`NotATable`]): a codec of another encoding, a variant, the
//! inputs a caller hands it, a gate group, a chain, a list held to a law, a
//! field of bits within a byte, or a field that holds a codec whose value
//! states no layout. Each row's place is named twice, by its offset and by the
//! type its form writes ([`Place`]), so a value whose field is not of that
//! type is a build error where the table is made.
//!
//! The owned type and the view are two types of one wire, so their tables are
//! one lowering whose rows differ only in the places' types ([`TypeStated`]):
//! a view holds its byte strings and texts as the frame's, its bodies as their
//! views and its lists as spans of the frame (docs/adr/0180, D2).

use super::*;
use crate::forge::codec_roles::ElementId;
use crate::forge::encode_plan::{Absent, Derive, EncodePlan, Measured, NumberInto};

/// Where a generated unit names the runtime's tables.
pub(super) const RUNTIME_TABLE: &str = "::sce_forge_runtime::table";

/// The most numbers a table keeps for the rows after the one that reads them:
/// the runtime's `KEPT_NUMBERS`.
const KEPT_NUMBERS: usize = 16;

/// Why a codec's value states no layout, said as the generated unit says it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NotATable(pub(crate) String);

/// A field of a codec's value, the type its row's form writes at its offset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Place {
    /// The field, as the value names it.
    pub(crate) id: String,
    /// The type of its place.
    pub(crate) ty: String,
}

/// The table of a codec's value: its rows, as the expressions of the
/// runtime's `CodecRow` a generated unit writes, and the place of each field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Layout {
    /// One row per field, in wire order.
    pub(crate) rows: Vec<String>,
    /// The field of each row and the type of its place, in the same order.
    pub(crate) places: Vec<Place>,
}

/// Which type of a codec a table states (docs/adr/0180, D2).
pub(crate) enum TypeStated<'t> {
    /// The owned type, at the profile `S` of its impl.
    Owned,
    /// The view a frame is read as: the type of each field as the view's
    /// declaration names it, by the field's name, an `Option` where it is
    /// gated.
    View(&'t dyn Fn(&str) -> Option<String>),
}

/// What a row of a field reads, before the field's gate, keep and derivations.
enum RowRead {
    /// A number of `bytes` bytes in `order`, held as a value of `scalar`.
    Fixed {
        bytes: u32,
        order: &'static str,
        signed: bool,
        scalar: String,
    },
    /// A ZInt of `bits`, held as a value of `scalar`.
    ZInt { bits: u32, scalar: String },
    /// A byte string or a text, `held` as the profile states it.
    String {
        text: bool,
        bound: String,
        held: String,
    },
    /// The body of a codec, of the table `table`, read within the length its
    /// count says where it has one.
    Nested { table: String },
    /// A list of the entries of the table `entry`, `held` as the profile
    /// states it.
    List {
        entry: String,
        bound: String,
        held: String,
    },
}

/// The table of the Rust value of the positional codec `m`, whose imports are
/// `imports`, or why no table states it: a codec it holds is read by its table
/// where its value states its layout in this build.
pub(crate) fn lower(m: &CodecModel, imports: &[ImportContext]) -> Result<Layout, NotATable> {
    lower_with(m, imports, &laid_out_in(imports), &TypeStated::Owned)
}

/// The table of the view of the positional codec `m`, whose imports are
/// `imports`, each field of the type `declared` names it by in the view
/// (`None` for a field the view does not hold), or why no table states it:
/// where [`lower`] states the owned type, the same rows state the view. A
/// body the view holds is read by the table of its own view.
pub(crate) fn lower_view(
    m: &CodecModel,
    imports: &[ImportContext],
    declared: &dyn Fn(&str) -> Option<String>,
) -> Result<Layout, NotATable> {
    lower_with(
        m,
        imports,
        &laid_out_in(imports),
        &TypeStated::View(declared),
    )
}

/// Whether the codec imported as an alias of `imports` states its layout in
/// the build it is generated in ([`ImportContext::rust_laid_out`]).
fn laid_out_in(imports: &[ImportContext]) -> impl Fn(&str) -> bool + '_ {
    |alias: &str| {
        imports
            .iter()
            .find(|i| i.alias == alias)
            .is_some_and(|i| i.rust_laid_out)
    }
}

/// Why no table states the forms of `m` whatever its build's lists, or `None`
/// where a table states them once each codec it holds states its own. A codec
/// it holds is counted as one a table states: one that is not says why in its
/// own unit, and whether it is one in a build depends on that build's lists.
pub(crate) fn why_not_a_table(m: &CodecModel, imports: &[ImportContext]) -> Option<NotATable> {
    lower_with(m, imports, &|_: &str| true, &TypeStated::Owned).err()
}

/// [`lower`] of the type `stated`, a codec it holds, by its alias, read by
/// its table where `held` says its value states its layout.
fn lower_with(
    m: &CodecModel,
    imports: &[ImportContext],
    held: &dyn Fn(&str) -> bool,
    stated: &TypeStated<'_>,
) -> Result<Layout, NotATable> {
    let no = |why: String| Err(NotATable(why));
    if m.encoding != CodecEncoding::Positional {
        return no("its encoding is not positional, and a table states a positional codec".into());
    }
    if m.variant.is_some() {
        return no("it has a variant, which no table states".into());
    }
    if !m.flag_inputs.is_empty() {
        return no("its caller hands it flag inputs, which no table reads".into());
    }
    if m.fields.is_empty() {
        return no("it has no field".into());
    }
    let plan = EncodePlan::of(m, imports);
    if !plan.groups().is_empty() {
        return no("a gate decides a group of its fields, which no table states".into());
    }
    let l = LangCtx::new(crate::generator::Language::Rust, imports);
    let index = |id: &str| m.fields.iter().position(|f| f.id == id);
    // The fields whose number a later row reads: a gate's carrier, a count, a
    // body's length. Each keeps it at a slot of the walker's frame.
    let mut kept: Vec<usize> = Vec::new();
    let mut reads: Vec<RowRead> = Vec::new();
    let mut gates: Vec<Option<Vec<GateClause>>> = Vec::new();
    let mut counts: Vec<Option<Counted>> = Vec::new();
    let mut places: Vec<Place> = Vec::new();
    let mut static_offset = Some(0u32);
    for (at, f) in m.fields.iter().enumerate() {
        if f.dma_burst_align.is_some() {
            return no(format!(
                "the field `{}` is aligned for DMA, which no table states",
                f.id
            ));
        }
        if f.is_tlv_chain() {
            return no(format!(
                "the field `{}` is a chain, which no table states",
                f.id
            ));
        }
        if let Some(offset) = static_offset {
            if f.byte_offset != offset {
                return no(format!(
                    "the field `{}` is not at the byte after the field before it",
                    f.id
                ));
            }
        }
        let gate = match &f.present_if {
            Some(predicate) => Some(clauses(m, at, predicate)?),
            None => None,
        };
        let declared = match stated {
            TypeStated::Owned => {
                rust_owned_field_keys(f, m, &plan.roles, imports, &l, false, None)
                    .map_err(|e| NotATable(format!("the field `{}` has no owned type: {e}", f.id)))?
                    .0
            }
            TypeStated::View(declared) => declared(&l.codec_field_id(&f.id))
                .ok_or_else(|| NotATable(format!("the view holds no field `{}`", f.id)))?,
        };
        let inner = if gate.is_some() {
            declared
                .strip_prefix("Option<")
                .and_then(|held| held.strip_suffix('>'))
                .unwrap_or(&declared)
                .to_string()
        } else {
            declared.clone()
        };
        let (read, counted) = read_of(
            FieldOf {
                m,
                imports,
                plan: &plan,
                l: &l,
                f,
            },
            &inner,
            held,
            stated,
        )?;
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
        for clause in gate.iter().flatten() {
            keep(&mut kept, clause.carrier);
        }
        static_offset = match (static_offset, &read, &gate) {
            (Some(offset), RowRead::Fixed { bytes, .. }, None) => Some(offset + bytes),
            _ => None,
        };
        places.push(Place {
            id: l.codec_field_id(&f.id),
            ty: if gate.is_some() {
                format!("{RUNTIME_CODEC}::Maybe<{inner}>")
            } else {
                inner.clone()
            },
        });
        reads.push(read);
        gates.push(gate);
        counts.push(counted);
    }
    if kept.len() > KEPT_NUMBERS {
        return no(format!(
            "{} of its fields are read by a field after them, past the {KEPT_NUMBERS} numbers a table keeps",
            kept.len()
        ));
    }
    kept.sort_unstable();
    let slot = |at: usize| kept.iter().position(|k| *k == at).unwrap_or_default();
    let derive = derivations(m, &plan)?;
    // Every count the decode reads off a number is a number the encode
    // derives, or a value could state a count its field does not hold.
    for (at, counted) in counts.iter().enumerate() {
        let Some(counted) = counted else { continue };
        let carrier = index(&counted.field).unwrap_or_default();
        let range = if counted.whole {
            field_width(&m.fields[carrier]).map(|width| (0, width))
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
    let mut rows = Vec::with_capacity(m.fields.len());
    for (at, read) in reads.iter().enumerate() {
        let f = &m.fields[at];
        let place = &places[at];
        let count = |counted: &Option<Counted>, plus: i64| match counted {
            Some(c) => format!(
                "{RUNTIME_TABLE}::Count::Kept {{ of: {}, plus: {plus} }}",
                bits(
                    slot(index(&c.field).unwrap_or_default()),
                    c.shift,
                    if c.whole { 64 } else { c.width }
                )
            ),
            None => format!("{RUNTIME_TABLE}::Count::Rest"),
        };
        let form = match read {
            RowRead::Fixed {
                bytes,
                order,
                signed,
                scalar,
            } => format!(
                "{RUNTIME_TABLE}::Form::Fixed {{ bytes: {bytes}, order: {RUNTIME_TABLE}::Order::{order}, signed: {signed}, into: Some(<{scalar} as {RUNTIME_TABLE}::StatedScalar>::SCALAR) }}"
            ),
            RowRead::ZInt { bits, scalar } => format!(
                "{RUNTIME_TABLE}::Form::ZInt {{ bits: {bits}, into: Some(<{scalar} as {RUNTIME_TABLE}::StatedScalar>::SCALAR) }}"
            ),
            RowRead::String { text, bound, held } => {
                let plus = f.length_arith.map_or(0, i64::from);
                format!(
                    "{RUNTIME_TABLE}::Form::{} {{ count: {}, bound: {bound}, held: {held} }}",
                    if *text { "Text" } else { "Bytes" },
                    count(&counts[at], plus)
                )
            }
            RowRead::Nested { table } => format!(
                "{RUNTIME_TABLE}::Form::Nested {{ table: {table}, length: {}, inputs: &[] }}",
                match &counts[at] {
                    Some(_) => format!("Some({})", count(&counts[at], 0)),
                    None => "None".to_string(),
                }
            ),
            RowRead::List { entry, bound, held } => format!(
                "{RUNTIME_TABLE}::Form::List {{ entry: {entry}, count: {}, bound: {bound}, held: {held}, inputs: &[] }}",
                count(&counts[at], 0)
            ),
        };
        let mut row = format!(
            "{RUNTIME_TABLE}::CodecRow::new(::core::mem::offset_of!(Self, {}), {form})",
            place.id
        );
        if let Some(gate) = &gates[at] {
            let inner = place
                .ty
                .strip_prefix(&format!("{RUNTIME_CODEC}::Maybe<"))
                .and_then(|held| held.strip_suffix('>'))
                .unwrap_or(&place.ty);
            row.push_str(&format!(
                ".gated({}, {RUNTIME_CODEC}::Maybe::<{inner}>::VALUE_OFFSET)",
                gate_of(gate, &slot)
            ));
        }
        if kept.contains(&at) {
            row.push_str(&format!(".keeping({})", slot(at)));
        }
        let into: Vec<String> = derive
            .iter()
            .filter(|(row_at, _)| *row_at == at)
            .map(|(_, d)| {
                format!(
                    "{RUNTIME_TABLE}::Derivation {{ shift: {}, width: {}, from: {RUNTIME_TABLE}::DerivedFrom::{}({}) }}",
                    d.shift, d.width, d.from, d.from_row
                )
            })
            .collect();
        if !into.is_empty() {
            row.push_str(&format!(".deriving(&[{}])", into.join(", ")));
        }
        rows.push(row);
    }
    Ok(Layout { rows, places })
}

/// The number a count is read off: a field whole, or a range of its bits.
struct Counted {
    /// The field.
    field: String,
    /// Whether the count is the field whole.
    whole: bool,
    /// The lowest bit of the range, where it is not the field whole.
    shift: u32,
    /// How many bits the range is, where it is not the field whole.
    width: u32,
}

/// Keep the number of the field at `at` for the rows after it.
fn keep(kept: &mut Vec<usize>, at: usize) {
    if !kept.contains(&at) {
        kept.push(at);
    }
}

impl Counted {
    /// The number `reference` names, `field` or `field.flag`, of the fields
    /// of `m`.
    fn of(m: &CodecModel, reference: &str) -> Result<Self, NotATable> {
        match reference.split_once('.') {
            None => Ok(Self {
                field: reference.trim().to_string(),
                whole: true,
                shift: 0,
                width: 0,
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
                    whole: false,
                    shift: def.bit,
                    width: def.width,
                })
            }
        }
    }
}

/// One clause of a gate: the flag of the carrier at `carrier`, open where it
/// is set, or where it is clear where `negate`.
struct GateClause {
    carrier: usize,
    bit: u32,
    width: u32,
    negate: bool,
}

/// The clauses of the gate `predicate` of the field at `at` of `m`: each a
/// flag of a carrier always read before it.
fn clauses(
    m: &CodecModel,
    at: usize,
    predicate: &PresentIfPredicate,
) -> Result<Vec<GateClause>, NotATable> {
    let field = &m.fields[at];
    let mut out = Vec::new();
    let mut clause = Some(predicate);
    while let Some(p) = clause {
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
        out.push(GateClause {
            carrier,
            bit: def.bit,
            width: def.width,
            negate: p.negate,
        });
        clause = p.or_with.as_deref();
    }
    Ok(out)
}

/// The runtime's `Bits` of the `width` bits from `shift` of the number kept
/// at `slot`, as a literal, so a slice of them is promoted.
fn bits(slot: usize, shift: u32, width: u32) -> String {
    let mask = if width >= 64 {
        "u64::MAX".to_string()
    } else {
        format!("{:#x}", (1u64 << width) - 1)
    };
    format!(
        "{RUNTIME_TABLE}::Bits {{ from: {RUNTIME_TABLE}::Source::Row({slot}), shift: {shift}, mask: {mask} }}"
    )
}

/// The runtime's `Gate` of `clauses`, the slot of each carrier by `slot`.
fn gate_of(clauses: &[GateClause], slot: &dyn Fn(usize) -> usize) -> String {
    let one = |c: &GateClause| {
        format!(
            "{RUNTIME_TABLE}::Gate::{}({})",
            if c.negate { "Clear" } else { "Set" },
            bits(slot(c.carrier), c.bit, c.width)
        )
    };
    match clauses {
        [only] => one(only),
        many => format!(
            "{RUNTIME_TABLE}::Gate::Any(&[{}])",
            many.iter().map(one).collect::<Vec<_>>().join(", ")
        ),
    }
}

/// A field of a codec, with what its row is lowered from: the codec, its
/// imports, its plan and the language's names.
struct FieldOf<'r, 'm> {
    m: &'r CodecModel,
    imports: &'r [ImportContext],
    plan: &'r EncodePlan<'m>,
    l: &'r LangCtx,
    f: &'r CodecField,
}

/// How the row of the field `at.f`, whose place in the type `stated` holds
/// `inner` where the field is present, reads the field, and the number its
/// count is read off; a codec the field holds, by its alias, is read by its
/// table where `laid_out` says its value states its layout.
fn read_of(
    at: FieldOf<'_, '_>,
    inner: &str,
    laid_out: &dyn Fn(&str) -> bool,
    stated: &TypeStated<'_>,
) -> Result<(RowRead, Option<Counted>), NotATable> {
    let FieldOf {
        m,
        imports,
        plan,
        l,
        f,
    } = at;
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
                    l.type_name(&f.sce_type)
                ));
            };
            if width != bits {
                return no(format!(
                    "the field `{}` is {bits} bits held in a number of {width}",
                    f.id
                ));
            }
            let order = match f.effective_endian(m.default_endian) {
                Endian::Big => "Big",
                Endian::Little => "Little",
                Endian::Native => "Native",
            };
            Ok((
                RowRead::Fixed {
                    bytes: bits / 8,
                    order,
                    signed,
                    scalar: inner.to_string(),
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
                    l.type_name(&f.sce_type)
                ));
            }
            Ok((
                RowRead::ZInt {
                    bits: *width_bits,
                    scalar: inner.to_string(),
                },
                None,
            ))
        }
        BitSize::LengthRef | BitSize::Tail => {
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
            let counted = if matches!(f.bit_size, BitSize::Tail) {
                if m.fields.last().map(|last| last.id.as_str()) != Some(f.id.as_str()) {
                    return no(format!(
                        "the field `{}` takes the frame's rest before another field",
                        f.id
                    ));
                }
                None
            } else {
                let Some(reference) = &f.length_field else {
                    return no(format!("the field `{}` names no length", f.id));
                };
                Some(Counted::of(m, reference)?)
            };
            if f.length_arith
                .is_some_and(|arith| i8::try_from(arith).is_err())
            {
                return no(format!("the length of `{}` is offset past a byte", f.id));
            }
            // The owned type holds it as its profile states it; a view holds
            // the frame's, which states itself.
            let held = match stated {
                TypeStated::Owned => {
                    let tag = rust_storage_tag(&m.name, &f.id);
                    let (states, constant) = if text {
                        ("StatesStr", "STR")
                    } else {
                        ("StatesBytes", "BYTES")
                    };
                    format!("<{STORAGE_PARAM} as {RUNTIME_TABLE}::{states}<{tag}>>::{constant}")
                }
                TypeStated::View(_) => {
                    format!("<{inner} as {RUNTIME_TABLE}::StatedContainer>::HELD")
                }
            };
            Ok((
                RowRead::String {
                    text,
                    bound: bound(crate::forge::encode_plan::byte_bound(f, &m.fields)),
                    held,
                },
                counted,
            ))
        }
        BitSize::Embed => {
            let alias = f.embed_body_alias.as_deref().unwrap_or_default();
            if !laid_out(alias) {
                return no(format!(
                    "the field `{}` holds `{alias}`, whose value states no layout",
                    f.id
                ));
            }
            let counted = match &f.embed_length_from {
                Some(reference) => Some(Counted::of(m, reference)?),
                None => None,
            };
            Ok((
                RowRead::Nested {
                    table: format!("<{inner} as {RUNTIME_TABLE}::TableType>::TABLE"),
                },
                counted,
            ))
        }
        BitSize::Repeat { count_ref } => {
            let alias = f.repeat_body_alias.as_deref().unwrap_or_default();
            if !rust_source::list_laws(&plan.roles, &f.id).is_empty() {
                return no(format!(
                    "the list `{}` holds its entries to a law, which no table states",
                    f.id
                ));
            }
            if !laid_out(alias) {
                return no(format!(
                    "the list `{}` holds `{alias}`, whose value states no layout",
                    f.id
                ));
            }
            let no_entry =
                |e: ForgeError| NotATable(format!("the list `{}` has no entry type: {e}", f.id));
            // The owned type holds its entries owned, in the list its profile
            // states; a view holds them as the span of the frame they were
            // read from, each read again as its entry's view.
            let (entry, held) = match stated {
                TypeStated::Owned => {
                    let (entry, _) =
                        rust_owned_list_entry(f, &m.name, imports, l, false).map_err(no_entry)?;
                    let tag = rust_storage_tag(&m.name, &f.id);
                    (
                        entry,
                        format!("<{STORAGE_PARAM} as {RUNTIME_TABLE}::StatesList<{tag}>>::LIST"),
                    )
                }
                TypeStated::View(_) => {
                    let body = resolve_repeat_body_type(&m.name, alias, imports, l.lang)
                        .map_err(no_entry)?;
                    (
                        rust_view::view_type(imports, alias, &body),
                        format!("<{inner} as {RUNTIME_TABLE}::StatedContainer>::HELD"),
                    )
                }
            };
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
            };
            Ok((
                RowRead::List {
                    entry: format!("<{entry} as {RUNTIME_TABLE}::TableType>::TABLE"),
                    bound: bound(crate::forge::encode_plan::list_bound(f, &m.fields)),
                    held,
                },
                counted,
            ))
        }
        BitSize::TlvChain { .. } => no(format!(
            "the field `{}` is a chain, which no table states",
            f.id
        )),
    }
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

/// The runtime's `Bound` of `bound`, a bound past which a frame states none
/// held as the most a `u64` says.
fn bound(bound: crate::forge::encode_plan::Bound) -> String {
    format!(
        "{RUNTIME_TABLE}::Bound::new({}, {})",
        bound.least,
        bound
            .most
            .map_or_else(|| "u64::MAX".to_string(), |most| most.to_string())
    )
}

/// One derivation the encode writes into a row.
struct RowDerivation {
    /// The lowest bit of the range it is written into.
    shift: u32,
    /// How many bits the range is.
    width: u32,
    /// The runtime's `DerivedFrom` variant it is.
    from: &'static str,
    /// The row it is derived from.
    from_row: usize,
}

/// Each derivation of the plan of `m`, by the row it is written into: a
/// count, a length or a body's encoded length, into a field or a flag of a
/// carrier, and a flag set where the fields it gates are present.
fn derivations(
    m: &CodecModel,
    plan: &EncodePlan<'_>,
) -> Result<Vec<(usize, RowDerivation)>, NotATable> {
    let row = |id: &str| m.fields.iter().position(|f| f.id == id);
    let range = |element: &ElementId| -> Option<(usize, u32, u32)> {
        match element {
            ElementId::Field(id) => {
                let at = row(id)?;
                Some((at, 0, field_width(&m.fields[at])?))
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
        let Some((at, shift, width)) = range(&derived.element) else {
            return Err(NotATable(format!(
                "the encode derives `{}`, which no row of a table holds",
                derived.element
            )));
        };
        match &derived.by {
            Derive::Number(number) => {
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
                    Measured::Bytes { field, .. } => ("Count", field.id.as_str()),
                    Measured::Entries { list } => ("Count", list.id.as_str()),
                    Measured::Encoded { body, .. } => ("Length", body.id.as_str()),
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
                    RowDerivation {
                        shift,
                        width,
                        from,
                        from_row,
                    },
                ));
            }
            Derive::Presence(presence) => {
                if presence.together {
                    return Err(NotATable(format!(
                        "the flag `{}` decides a group, which no table states",
                        derived.element
                    )));
                }
                for (gated, clear) in &presence.of {
                    out.push((
                        at,
                        RowDerivation {
                            shift,
                            width,
                            from: if *clear { "Absent" } else { "Present" },
                            from_row: row(&gated.id).unwrap_or_default(),
                        },
                    ));
                }
            }
            Derive::VariantTag
            | Derive::ParentTag(_)
            | Derive::ArmFlag { .. }
            | Derive::ChainContinuation => {
                return Err(NotATable(format!(
                    "the encode derives `{}` from a variant or a chain, which no table states",
                    derived.element
                )))
            }
        }
    }
    Ok(out)
}

/// How many bits the number the field `f` holds is on the wire: its fixed
/// width, or a ZInt's; `None` for a field that holds no number.
fn field_width(f: &CodecField) -> Option<u32> {
    match f.bit_size {
        BitSize::Fixed { bits } => Some(bits),
        BitSize::Vle { width_bits } => Some(width_bits),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::model::ForgeDocument;
    use crate::forge::parser::parse_forge;
    use crate::DocumentLabel;

    /// The positional codec whose data model holds `body`, big endian, with
    /// `inputs` before its data model.
    fn model_of(inputs: &str, body: &str) -> CodecModel {
        let xml = format!(
            r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="codec_laid" version="1.0">
{inputs}
  <datamodel>
{body}
  </datamodel>
</scxml>"##
        );
        let label = DocumentLabel {
            identifier: "laid",
            diagnostic_label: ".scxml-fixture",
        };
        match parse_forge(&xml, label) {
            Ok(Some(ForgeDocument::Codec(model))) => model,
            Ok(_) => panic!("the fixture is not a codec document"),
            Err(located) => panic!("the fixture does not parse: {:?}", located.error),
        }
    }

    /// A flag that gates one field, a ZInt the gate opens, a length the encode
    /// derives and the text it counts, and the bytes to the frame's end.
    const FORMS: &str = r#"
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="has_id" bit="0"/>
    </sce:flags>
    <sce:field id="id" sce:type="uint32" sce:byte="1" sce:bit-size="vle"
               sce:present-if="header.has_id"/>
    <sce:field id="name_len" sce:type="uint16" sce:byte="2" sce:bit-size="vle"/>
    <sce:field id="name" sce:type="string" sce:byte="3" sce:bit-size="length-ref"
               sce:length-field="name_len" sce:max-size="64"/>
    <sce:field id="rest" sce:type="bytes" sce:byte="4" sce:bit-size="tail"
               sce:max-size="32"/>"#;

    /// Each field is a row in wire order, at its own place: the carrier keeps
    /// its number for the gate after it and takes the flag the gated field's
    /// presence derives, the gated ZInt is a `Maybe` the carrier's flag opens,
    /// the length keeps its number for the text it counts and takes the text's
    /// length, and the bytes to the frame's end count the rest.
    #[test]
    fn a_codec_of_scalars_lengths_and_gates_is_a_row_per_field() {
        let layout = lower(&model_of("", FORMS), &[]).expect("a table states the codec");
        let ids: Vec<&str> = layout.places.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["header", "id", "name_len", "name", "rest"]);
        let types: Vec<&str> = layout.places[..3].iter().map(|p| p.ty.as_str()).collect();
        let maybe = format!("{RUNTIME_CODEC}::Maybe<u32>");
        assert_eq!(types, ["u8", maybe.as_str(), "u16"]);
        assert_eq!(layout.rows.len(), 5);
        let t = RUNTIME_TABLE;
        assert_eq!(
            layout.rows[0],
            format!(
                "{t}::CodecRow::new(::core::mem::offset_of!(Self, header), {t}::Form::Fixed {{ bytes: 1, order: {t}::Order::Big, signed: false, into: Some(<u8 as {t}::StatedScalar>::SCALAR) }})\
                 .keeping(0).deriving(&[{t}::Derivation {{ shift: 0, width: 1, from: {t}::DerivedFrom::Present(1) }}])"
            )
        );
        assert_eq!(
            layout.rows[1],
            format!(
                "{t}::CodecRow::new(::core::mem::offset_of!(Self, id), {t}::Form::ZInt {{ bits: 32, into: Some(<u32 as {t}::StatedScalar>::SCALAR) }})\
                 .gated({t}::Gate::Set({t}::Bits {{ from: {t}::Source::Row(0), shift: 0, mask: 0x1 }}), {RUNTIME_CODEC}::Maybe::<u32>::VALUE_OFFSET)"
            )
        );
        assert_eq!(
            layout.rows[2],
            format!(
                "{t}::CodecRow::new(::core::mem::offset_of!(Self, name_len), {t}::Form::ZInt {{ bits: 16, into: Some(<u16 as {t}::StatedScalar>::SCALAR) }})\
                 .keeping(1).deriving(&[{t}::Derivation {{ shift: 0, width: 16, from: {t}::DerivedFrom::Count(3) }}])"
            )
        );
        assert!(
            layout.rows[3].contains(&format!(
                "{t}::Form::Text {{ count: {t}::Count::Kept {{ of: {t}::Bits {{ from: {t}::Source::Row(1), shift: 0, mask: u64::MAX }}, plus: 0 }}, bound: {t}::Bound::new("
            )),
            "{}",
            layout.rows[3]
        );
        assert!(
            layout.rows[4].contains(&format!("{t}::Form::Bytes {{ count: {t}::Count::Rest, ")),
            "{}",
            layout.rows[4]
        );
    }

    /// The view of the same codec is the same rows at the view's own places:
    /// its text and its bytes are the frame's, each stating itself, and every
    /// other row is the owned type's.
    #[test]
    fn a_view_is_the_owned_types_rows_at_its_own_places() {
        let model = model_of("", FORMS);
        let text = format!("{RUNTIME_CODEC}::Text<'a, 64>");
        let bytes = format!("{RUNTIME_CODEC}::Bytes<'a, 32>");
        let declared = |id: &str| -> Option<String> {
            Some(match id {
                "header" => "u8".to_string(),
                "id" => "Option<u32>".to_string(),
                "name_len" => "u16".to_string(),
                "name" => text.clone(),
                "rest" => bytes.clone(),
                _ => return None,
            })
        };
        let view = lower_view(&model, &[], &declared).expect("a table states the view");
        let owned = lower(&model, &[]).expect("a table states the codec");
        let types: Vec<&str> = view.places.iter().map(|p| p.ty.as_str()).collect();
        let maybe = format!("{RUNTIME_CODEC}::Maybe<u32>");
        assert_eq!(
            types,
            ["u8", maybe.as_str(), "u16", text.as_str(), bytes.as_str()]
        );
        assert_eq!(view.rows[..3], owned.rows[..3]);
        let t = RUNTIME_TABLE;
        assert!(
            view.rows[3].ends_with(&format!("held: <{text} as {t}::StatedContainer>::HELD }})")),
            "{}",
            view.rows[3]
        );
        assert!(
            view.rows[4].ends_with(&format!(
                "held: <{bytes} as {t}::StatedContainer>::HELD }})"
            )),
            "{}",
            view.rows[4]
        );
    }

    /// A view that declares no field the codec has states no layout: its
    /// table would leave the field out.
    #[test]
    fn a_view_that_holds_no_field_of_its_codec_is_no_table() {
        assert_eq!(
            lower_view(&model_of("", FORMS), &[], &|_: &str| None),
            Err(NotATable("the view holds no field `header`".into()))
        );
    }

    /// A flag that gates two fields the value holds decides a group, which no
    /// table states, so the codec stays printed and says why, in every build:
    /// the group is a fact of the codec's shape, asked before any field's row.
    #[test]
    fn a_flag_that_gates_a_group_keeps_the_codec_printed() {
        let grouped = r#"
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="p" bit="0"/>
    </sce:flags>
    <sce:field id="first" sce:type="uint8" sce:byte="1" sce:bit-size="8"
               sce:present-if="header.p"/>
    <sce:field id="second" sce:type="uint16" sce:byte="2" sce:bit-size="16"
               sce:present-if="header.p"/>"#;
        let why = Err(NotATable(
            "a gate decides a group of its fields, which no table states".into(),
        ));
        let model = model_of("", grouped);
        assert_eq!(lower(&model, &[]), why);
        assert_eq!(why_not_a_table(&model, &[]), why.err());
    }

    /// A codec a table states whatever it holds has no reason to be printed in
    /// any build, however its build's lists make it.
    #[test]
    fn a_codec_a_table_states_has_no_reason_to_be_printed() {
        assert_eq!(why_not_a_table(&model_of("", FORMS), &[]), None);
    }

    /// A codec whose caller hands it flag inputs stays printed: a table reads
    /// no input.
    #[test]
    fn a_codec_handed_flag_inputs_keeps_the_codec_printed() {
        let inputs = r#"<sce:flag-inputs><sce:flag-input name="N" width="1"/></sce:flag-inputs>"#;
        let body = r#"<sce:field id="a" sce:type="uint8" sce:byte="0" sce:bit-size="8"
               sce:present-if="N"/>"#;
        assert_eq!(
            lower(&model_of(inputs, body), &[]),
            Err(NotATable(
                "its caller hands it flag inputs, which no table reads".into()
            ))
        );
    }
}
