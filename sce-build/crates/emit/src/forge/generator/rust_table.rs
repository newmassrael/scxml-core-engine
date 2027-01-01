// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The table of a Rust codec's value's layout (docs/adr/0180, D3): the Rust
//! spelling of the rows [`codec_table`] lowers, each saying where its field is
//! in the value (`offset_of!`) besides how it is on the wire. What a codec's
//! frames are is decided there (docs/adr/0242, D3).
//!
//! A variant is a row over the value's enum, each arm's body read by its own
//! table at its offset in the enum ([`VariantOf`], docs/adr/0180, D4). A codec
//! of no field is a table of no row, which reads and writes nothing.
//!
//! A codec whose forms no table states keeps its printed form, and the lowering
//! answers why ([`NotATable`]): a codec of another encoding, a variant on a
//! peeked byte, the flag inputs a caller hands it, a gate group, a chain whose
//! scan is no table, a list held to a law, a field of bits within a byte, or a
//! field that holds a codec whose value states no layout. Each row's place is
//! named twice, by its offset and by the type its form writes ([`Place`]), so
//! a value whose field is not of that type is a build error where the table is
//! made.
//!
//! The owned type and the view are two types of one wire, so their tables are
//! one lowering whose rows differ only in the places' types ([`TypeStated`]):
//! a view holds its byte strings and texts as the frame's, its bodies as their
//! views and its lists as spans of the frame (docs/adr/0180, D2).

use super::*;
use crate::forge::codec_table::{
    self, Bits, Count, DerivedFrom, Form, TableTarget, TagSource, CALLER_TAG_MASK,
};
use crate::forge::codec_totality::RefusalKind;
use crate::forge::encode_plan::EncodePlan;

pub(crate) use crate::forge::codec_table::NotATable;

/// Where a generated unit names the runtime's tables.
pub(super) const RUNTIME_TABLE: &str = "::sce_forge_runtime::table";

/// A field of a codec's value, the type its row's form writes at its offset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Place {
    /// The field, as the value names it.
    pub(crate) id: String,
    /// The type of its place.
    pub(crate) ty: String,
}

/// The table of a codec's value: its rows, as the expressions of the
/// runtime's `CodecRow` a generated unit writes, the place of each field, and
/// the rule of each chain its rows scan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Layout {
    /// One row per field, in wire order.
    pub(crate) rows: Vec<String>,
    /// The field of each row and the type of its place, in the same order.
    pub(crate) places: Vec<Place>,
    /// What the template prints the constants of each chain's rule from, in
    /// wire order: the scan its row names and, where a view's read judges
    /// its entries, what the chain admits ([`rust_view::ChainScanPlan`]).
    pub(crate) chains: Vec<serde_json::Value>,
    /// The constants the rows name besides, as the items of the layout's
    /// impl, each line indented as the impl's: the arms of a variant.
    pub(crate) consts: Vec<String>,
    /// Each refusal the table's write makes, by its kind and the element the
    /// totality analysis names it at, every one the analysis names
    /// (docs/adr/0065 §2): where the build writes the codec by its table, its
    /// rows are its encode, and the interface records each as written
    /// ([`row_refusals`]).
    pub(crate) refusals: Vec<(RefusalKind, String)>,
}

/// Which type of a codec a table states (docs/adr/0180, D2).
pub(crate) enum TypeStated<'t> {
    /// The owned type, at the profile `S` of its impl.
    Owned,
    /// The view a frame is read as ([`ViewStated`]).
    View(ViewStated<'t>),
    /// The parts a sender fills (docs/adr/0180, D5), which an encode alone
    /// reads: the type of each field the parts hold, by the field's name, as
    /// it is where it is there; `None` for a field the encode derives, which
    /// the parts do not hold and whose row writes the number it derives.
    Parts(&'t dyn Fn(&str) -> Option<String>),
}

/// What the tables of the chains of a codec hold of the chains a table of it
/// states, each by the expression of its place in them, by the chain's name
/// (docs/adr/0225, D7, fifth amendment); `None` where the chain's table states
/// its own. The table and the printed read of a codec's view name what this
/// answers alike.
#[derive(Clone, Copy)]
pub(crate) struct SetShares<'t> {
    /// The rule the chain is scanned by (docs/adr/0225, D3), its entry of the
    /// tables.
    pub(crate) scan: &'t dyn Fn(&str) -> Option<String>,
    /// The admission the chain states (docs/adr/0225, D1; docs/adr/0229, D9),
    /// its entry of the tables, which the table of a view judges it by.
    pub(crate) admission: &'t dyn Fn(&str) -> Option<String>,
    /// Where the numbers of the codecs the chain reads the body of each rank
    /// by start in the table of its bodies, and where an entry's body starts,
    /// as the admission of a table of a view that states its own prints them
    /// (docs/adr/0225, D7, amendments of 2026-12-20 and fifth amendment); none
    /// where it reads no body.
    pub(crate) admission_reading: &'t dyn Fn(&str) -> Option<String>,
}

impl SetShares<'static> {
    /// What a codec whose tables hold none of its chains shares: nothing.
    pub(crate) const NOTHING: Self = Self {
        scan: &|_| None,
        admission: &|_| None,
        admission_reading: &|_| None,
    };
}

/// What the table of a view is stated from besides the codec (docs/adr/0180,
/// D2).
#[derive(Clone, Copy)]
pub(crate) struct ViewStated<'t> {
    /// The type of each field as the view's declaration names it, by the
    /// field's name, an `Option` where it is gated.
    pub(crate) declared: &'t dyn Fn(&str) -> Option<String>,
}

/// The table of the Rust value of the positional codec `m`, whose imports are
/// `imports`, or why no table states it: a codec it holds is read by its table
/// where its value states its layout in this build, and each chain by the rule
/// `shares` names for it where its set shares one.
pub(crate) fn lower(
    m: &CodecModel,
    imports: &[ImportContext],
    shares: &SetShares<'_>,
) -> Result<Layout, NotATable> {
    lower_with(
        m,
        imports,
        &laid_out_in(imports),
        &TypeStated::Owned,
        shares,
    )
}

/// The table of the view of the positional codec `m`, whose imports are
/// `imports`, each field of the type `declared` names it by in the view
/// (`None` for a field the view does not hold), each chain scanned by the rule
/// and judged by the admission `shares` names for it where its set shares one,
/// or why no table states it: where [`lower`] states the owned type, the same
/// rows state the view. A body the view holds is read by the table of its own
/// view. The bodies of a chain's known identities are read by the hook the
/// view's read is handed (`TableHook::read_body`, docs/adr/0225, D7,
/// amendment of 2026-12-20), so no row names their reads.
pub(crate) fn lower_view(
    m: &CodecModel,
    imports: &[ImportContext],
    declared: &dyn Fn(&str) -> Option<String>,
    shares: &SetShares<'_>,
) -> Result<Layout, NotATable> {
    lower_with(
        m,
        imports,
        &laid_out_in(imports),
        &TypeStated::View(ViewStated { declared }),
        shares,
    )
}

/// The table of the parts of the positional codec `m` (docs/adr/0180, D5),
/// whose imports are `imports`, each field the parts hold of the type
/// `declared` names it by (`None` for a field the encode derives), or why no
/// table states it: where [`lower`] states the owned type, the same rows
/// state the parts, each byte string a run of slices and each text the run
/// of its pieces, each body and list entry the parts of its codec, and each
/// chain by the rule `shares` names for it where its set shares one. The parts
/// are read from no frame.
pub(crate) fn lower_parts(
    m: &CodecModel,
    imports: &[ImportContext],
    declared: &dyn Fn(&str) -> Option<String>,
    shares: &SetShares<'_>,
) -> Result<Layout, NotATable> {
    lower_with(
        m,
        imports,
        &laid_out_in(imports),
        &TypeStated::Parts(declared),
        shares,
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
    lower_with(
        m,
        imports,
        &|_: &str| true,
        &TypeStated::Owned,
        &SetShares::NOTHING,
    )
    .err()
}

/// The names of the Rust value a table states, as its lowering asks them.
struct RustTarget<'a, 't> {
    m: &'a CodecModel,
    imports: &'a [ImportContext],
    held: &'a dyn Fn(&str) -> bool,
    stated: &'a TypeStated<'t>,
    l: &'a LangCtx,
    /// The plan whose roles the owned type's fields are typed by, made when a
    /// field is first asked for.
    plan: Option<EncodePlan<'a>>,
    /// The type of each field's place where the field is present, by the
    /// field, empty for one the value holds no place for.
    inners: Vec<String>,
}

impl TableTarget for RustTarget<'_, '_> {
    fn type_name(&self, ty: &SceType) -> String {
        self.l.type_name(ty).into_owned()
    }

    fn laid_out(&self, alias: &str) -> bool {
        (self.held)(alias)
    }

    fn place(&mut self, _at: usize, f: &CodecField) -> Result<bool, NotATable> {
        let (m, imports) = (self.m, self.imports);
        let id = self.l.codec_field_id(&f.id);
        let declared = match self.stated {
            TypeStated::Owned => {
                let plan = self.plan.get_or_insert_with(|| EncodePlan::of(m, imports));
                Some(
                    rust_owned_field_keys(f, m, &plan.roles, imports, self.l, false, None)
                        .map_err(|e| {
                            NotATable(format!("the field `{}` has no owned type: {e}", f.id))
                        })?
                        .0,
                )
            }
            TypeStated::View(view) => Some(
                (view.declared)(&id)
                    .ok_or_else(|| NotATable(format!("the view holds no field `{}`", f.id)))?,
            ),
            TypeStated::Parts(declared) => declared(&id),
        };
        let inner = match &declared {
            Some(declared) if f.present_if.is_some() => declared
                .strip_prefix("Option<")
                .and_then(|held| held.strip_suffix('>'))
                .unwrap_or(declared)
                .to_string(),
            Some(declared) => declared.clone(),
            None => String::new(),
        };
        self.inners.push(inner);
        Ok(declared.is_some())
    }
}

/// [`lower`] of the type `stated`, a codec it holds, by its alias, read by
/// its table where `held` says its value states its layout, and each chain of it
/// by what `shares` names for it.
fn lower_with(
    m: &CodecModel,
    imports: &[ImportContext],
    held: &dyn Fn(&str) -> bool,
    stated: &TypeStated<'_>,
    shares: &SetShares<'_>,
) -> Result<Layout, NotATable> {
    let l = LangCtx::new(crate::generator::Language::Rust, imports);
    let mut target = RustTarget {
        m,
        imports,
        held,
        stated,
        l: &l,
        plan: None,
        inners: Vec::with_capacity(m.fields.len()),
    };
    let table = codec_table::lower(m, imports, &mut target)?;
    let RustTarget { plan, inners, .. } = target;
    let mut rows = Vec::with_capacity(m.fields.len());
    let mut places = Vec::with_capacity(m.fields.len());
    let mut chains = Vec::new();
    for ((row, f), inner) in table.rows.iter().zip(&m.fields).zip(&inners) {
        // The type of the field's place, where the value holds one.
        let place = row.placed.then(|| Place {
            id: l.codec_field_id(&f.id),
            ty: if row.gate.is_empty() {
                inner.clone()
            } else {
                format!("{RUNTIME_CODEC}::Maybe<{inner}>")
            },
        });
        let form = match &row.form {
            Form::Fixed {
                bytes,
                order,
                signed,
            } => {
                let order = match order {
                    Endian::Big => "Big",
                    Endian::Little => "Little",
                    Endian::Native => "Native",
                };
                format!(
                    "{RUNTIME_TABLE}::Form::Fixed {{ bytes: {bytes}, order: {RUNTIME_TABLE}::Order::{order}, signed: {signed}, into: {} }}",
                    stated_scalar(inner)
                )
            }
            Form::ZInt { bits } => format!(
                "{RUNTIME_TABLE}::Form::ZInt {{ bits: {bits}, into: {} }}",
                stated_scalar(inner)
            ),
            Form::QuicVarint { bits } => format!(
                "{RUNTIME_TABLE}::Form::QuicVarint {{ bits: {bits}, into: {} }}",
                stated_scalar(inner)
            ),
            Form::String {
                text,
                count,
                bound: limit,
            } => {
                let (count, limit) = (count_of(count), bound(*limit));
                // The owned type holds it as its profile states it; a view
                // holds the frame's, which states itself. The parts hold a
                // byte string as the run of slices a sender lends
                // (docs/adr/0180, D5), and a text as the run of the pieces it
                // is gathered from, each a whole `str` and laid out as the run
                // of their bytes, so one row writes both (docs/adr/0180,
                // amendment of 2026-12-17).
                let held = match stated {
                    TypeStated::Parts(_) => None,
                    TypeStated::Owned => {
                        let tag = rust_storage_tag(&m.name, &f.id);
                        let (states, constant) = if *text {
                            ("StatesStr", "STR")
                        } else {
                            ("StatesBytes", "BYTES")
                        };
                        Some(format!(
                            "<{STORAGE_PARAM} as {RUNTIME_TABLE}::{states}<{tag}>>::{constant}"
                        ))
                    }
                    TypeStated::View(_) => Some(format!(
                        "<{inner} as {RUNTIME_TABLE}::StatedString>::HELD"
                    )),
                };
                match held {
                    None => format!(
                        "{RUNTIME_TABLE}::Form::Run {{ count: {count}, bound: {limit} }}"
                    ),
                    Some(held) => format!(
                        "{RUNTIME_TABLE}::Form::{} {{ count: {count}, bound: {limit}, held: {held} }}",
                        if *text { "Text" } else { "Bytes" },
                    ),
                }
            }
            Form::Nested { alias, length } => format!(
                "{RUNTIME_TABLE}::Form::Nested {{ table: {}, length: {}, inputs: &[] }}",
                table_of(imports, alias, stated),
                match length {
                    Some(count) => format!("Some({})", count_of(count)),
                    None => "None".to_string(),
                }
            ),
            Form::List {
                alias,
                count,
                bound: limit,
            } => format!(
                "{RUNTIME_TABLE}::Form::List {{ entry: {}, count: {}, bound: {}, held: {}, inputs: &[] }}",
                table_of(imports, alias, stated),
                count_of(count),
                bound(*limit),
                list_held(m, f, inner, stated)
            ),
            Form::Chain { alias, scan } => {
                let (entry, held) = (
                    table_of(imports, alias, stated),
                    list_held(m, f, inner, stated),
                );
                // A view judges each entry by what the chain admits before its hook
                // is shown it; the eager read of an owned value reads what the peer
                // sent, as an observer does (docs/adr/0173 decision 5).
                // The parts are written alone, and a write judges no entry.
                let scan = match stated {
                    TypeStated::Owned | TypeStated::Parts(_) => scan.clone().observed(),
                    TypeStated::View(_) => scan.clone(),
                };
                let name = format!("LAYOUT_{}_SCAN", filters::to_upper_snake_case(f.id.clone()));
                // docs/adr/0225, D3, amendment of 2026-12-17: a chain whose set
                // shares its rule is scanned by that one `static`, which its view's
                // printed read names too, and the table states no rule of its own.
                let shared_scan = (shares.scan)(&f.id);
                // docs/adr/0225, D1, and docs/adr/0229, D9: a chain whose set
                // shares its admission is judged by that one constant, which its
                // view's printed read names too, and the table states no
                // admission or rules of its own.
                let shared = match stated {
                    TypeStated::View(_) if scan.admits() => (shares.admission)(&f.id),
                    _ => None,
                };
                let admit = scan.admits().then(|| match &shared {
                    Some(path) => format!("&{path}"),
                    None => format!(
                        "Self::LAYOUT_{}_ADMIT",
                        filters::to_upper_snake_case(f.id.clone())
                    ),
                });
                let mut rule = scan.context(&name, (m.name.as_str(), f.id.as_str()));
                if let Some(admitted) = rule
                    .get_mut("admit")
                    .and_then(serde_json::Value::as_object_mut)
                {
                    if let Some(path) = &shared {
                        admitted.insert("name".into(), path.clone().into());
                        admitted.insert("shared".into(), true.into());
                    }
                    // Where the numbers of the codecs a view reads the bodies of
                    // the chain's ranks by start in the table of its bodies, which
                    // the admission holds; the owned and the parts' tables read no
                    // body.
                    let bodies_at = match stated {
                        TypeStated::View(_) => (shares.admission_reading)(&f.id),
                        TypeStated::Owned | TypeStated::Parts(_) => None,
                    };
                    admitted.insert("bodies_at".into(), bodies_at.into());
                }
                if let Some(path) = &shared_scan {
                    rule["shared"] = path.clone().into();
                }
                // docs/adr/0199, D2: the rules the chain's admission is ruled by
                // are a constant of the value's table, as its admission is, which
                // the admission names through `Self`.
                if let Some(rules) = rule
                    .get_mut("admit")
                    .and_then(|admit| admit.get_mut("rules"))
                    .filter(|rules| rules.is_object())
                {
                    let at = format!("Self::{}", rules["name"].as_str().unwrap_or_default());
                    rules["at"] = at.into();
                }
                // The view keeps the entry of each known identity the document
                // names a field for (docs/adr/0180, D6), at the place of that
                // field, which its chain's row names; the owned type keeps none.
                let kept = match stated {
                    TypeStated::View(_) => rust_view::kept_fields(f, imports),
                    TypeStated::Owned | TypeStated::Parts(_) => Vec::new(),
                };
                let kept_name = format!("LAYOUT_{}_KEPT", filters::to_upper_snake_case(f.id.clone()));
                if let (true, false, Some(admitted)) =
                    (scan.admits(), kept.is_empty(), rule.get_mut("admit"))
                {
                    let fields: Vec<serde_json::Value> = kept
                        .iter()
                        .map(|k| {
                            serde_json::json!({
                                "id": format!("{:#x}", k.identity),
                                "field": k.id,
                                "ty": k.ty(),
                            })
                        })
                        .collect();
                    admitted["kept"] = serde_json::Value::Array(fields);
                    admitted["kept_name"] = kept_name.clone().into();
                    // The admission makes the table of the fields by rank, an
                    // identity this build leaves out kept in none (docs/adr/0199,
                    // D3; docs/adr/0229, D8).
                    admitted["kept_by"] = admit
                        .as_deref()
                        .unwrap_or_default()
                        .trim_start_matches('&')
                        .into();
                }
                let kept = (scan.admits() && !kept.is_empty()).then(|| format!("Self::{kept_name}"));
                chains.push(rule.clone());
                // The site the chain's entries are shown to a hook at is the
                // row's, no part of its rule (docs/adr/0225), and so are the
                // places its view keeps entries in, no part of what it admits
                // (docs/adr/0229, amendment of 2026-12-15).
                let scan = match &shared_scan {
                    Some(path) => format!("&{path}"),
                    None => format!("Self::{name}"),
                };
                format!(
                    "{RUNTIME_TABLE}::Form::Chain {{ scan: {scan}, site: {site}, admit: {}, kept: {}, entry: {entry}, held: {held} }}",
                    admit
                        .as_ref()
                        .map_or_else(|| "None".to_string(), |admit| format!("Some({admit})")),
                    kept.as_ref()
                        .map_or_else(|| "None".to_string(), |kept| format!("Some({kept})")),
                    site = rule["site"].as_str().unwrap_or_default(),
                )
            }
        };
        // A field the parts do not hold is a row of no place: the number the
        // encode derives into it, which no place is read for.
        let mut printed = match &place {
            Some(place) => format!(
                "{RUNTIME_TABLE}::CodecRow::new(::core::mem::offset_of!(Self, {}), {form})",
                place.id
            ),
            None => format!("{RUNTIME_TABLE}::CodecRow::new(0, {form})"),
        };
        if !row.gate.is_empty() {
            let value_at = match &place {
                Some(_) => format!("{RUNTIME_CODEC}::Maybe::<{inner}>::VALUE_OFFSET"),
                None => "0".to_string(),
            };
            let mut gates: Vec<String> = row
                .gate
                .iter()
                .map(|clause| {
                    format!(
                        "{RUNTIME_TABLE}::Gate::{}({})",
                        if clause.negate { "Clear" } else { "Set" },
                        bits_of(clause.of)
                    )
                })
                .collect();
            let gate = if gates.len() == 1 {
                gates.remove(0)
            } else {
                format!("{RUNTIME_TABLE}::Gate::Any(&[{}])", gates.join(", "))
            };
            printed.push_str(&format!(".gated({gate}, {value_at})"));
        }
        if row.pad > 0 {
            printed.push_str(&format!(".padded({})", row.pad));
        }
        if let Some(slot) = row.keep {
            printed.push_str(&format!(".keeping({slot})"));
        }
        let into: Vec<String> = row
            .derive
            .iter()
            .map(|d| {
                let from = match d.from {
                    DerivedFrom::Count => "Count",
                    DerivedFrom::Length => "Length",
                    DerivedFrom::Present => "Present",
                    DerivedFrom::Absent => "Absent",
                    DerivedFrom::Tag => "Tag",
                };
                format!(
                    "{RUNTIME_TABLE}::Derivation {{ shift: {}, width: {}, from: {RUNTIME_TABLE}::DerivedFrom::{from}({}) }}",
                    d.shift, d.width, d.from_row
                )
            })
            .collect();
        if !into.is_empty() {
            printed.push_str(&format!(".deriving(&[{}])", into.join(", ")));
        }
        rows.push(printed);
        places.extend(place);
    }
    let consts = match &table.variant {
        Some(found) => {
            let plan = plan.unwrap_or_else(|| EncodePlan::of(m, imports));
            let variant = VariantOf::of(m, imports, &plan, found, stated);
            rows.push(variant.row());
            places.push(Place {
                id: "body".to_string(),
                ty: variant.enum_type.clone(),
            });
            variant.consts()
        }
        None => Vec::new(),
    };
    // The fields a view keeps the entries of its chains in are no rows: the
    // walk of the chain writes them (docs/adr/0180, D6). Each is a place of the
    // value all the same, which the table's type names.
    if let TypeStated::View(_) = stated {
        for f in &m.fields {
            for kept in rust_view::kept_fields(f, imports) {
                places.push(Place {
                    ty: kept.ty(),
                    id: kept.id,
                });
            }
        }
    }
    Ok(Layout {
        rows,
        places,
        chains,
        consts,
        refusals: table.refusals,
    })
}

/// The scalar a number's place holds, as a row's `into` names it: `None` for
/// a number of no place (`scalar` empty), whose row writes what the encode
/// derives.
fn stated_scalar(scalar: &str) -> String {
    if scalar.is_empty() {
        "None".to_string()
    } else {
        format!("Some(<{scalar} as {RUNTIME_TABLE}::StatedScalar>::SCALAR)")
    }
}

/// The runtime's `Bits` of `bits`, as a literal, so a slice of them is
/// promoted.
fn bits_of(bits: Bits) -> String {
    bits_at(&format!("Row({})", bits.slot), bits.shift, bits.mask)
}

/// The runtime's `Bits` of the bits `mask` from `shift` of the number
/// `source` names, a variant of the runtime's `Source`, as a literal: a mask
/// with holes, which a tag that leaves flags out reads, as its own bits.
fn bits_at(source: &str, shift: u32, mask: u64) -> String {
    let mask = if mask == u64::MAX {
        "u64::MAX".to_string()
    } else {
        format!("{mask:#x}")
    };
    format!(
        "{RUNTIME_TABLE}::Bits {{ from: {RUNTIME_TABLE}::Source::{source}, shift: {shift}, mask: {mask} }}"
    )
}

/// The runtime's `Count` of `count`.
fn count_of(count: &Count) -> String {
    match count {
        Count::Kept { of, plus } => format!(
            "{RUNTIME_TABLE}::Count::Kept {{ of: {}, plus: {plus} }}",
            bits_of(*of)
        ),
        Count::Rest => format!("{RUNTIME_TABLE}::Count::Rest"),
    }
}

/// The table of the codec imported as `alias`, as the type `stated` holds it.
fn table_of(imports: &[ImportContext], alias: &str, stated: &TypeStated<'_>) -> String {
    // The lowering names a codec this build imports, so a type is there.
    let ty = held_type(imports, alias, stated).unwrap_or_default();
    format!("<{ty} as {RUNTIME_TABLE}::TableType>::TABLE")
}

/// How the place of the list or the chain `f`, which holds `inner` in the type
/// `stated`, holds its entries: the owned type holds them owned, in the list its
/// profile states; a view holds them as the span of the frame they were read
/// from, each read again as its entry's view.
fn list_held(m: &CodecModel, f: &CodecField, inner: &str, stated: &TypeStated<'_>) -> String {
    match stated {
        TypeStated::Owned => {
            let tag = rust_storage_tag(&m.name, &f.id);
            format!("<{STORAGE_PARAM} as {RUNTIME_TABLE}::StatesList<{tag}>>::LIST")
        }
        TypeStated::View(_) | TypeStated::Parts(_) => {
            format!("<{inner} as {RUNTIME_TABLE}::StatedContainer>::HELD")
        }
    }
}

/// The type of the value of the codec imported as `alias`, as the type
/// `stated` holds it, named through the module of that codec's unit
/// ([`ImportContext::module`]): a row names the table of a codec it holds,
/// an embedded body, a list's or a chain's entry or an arm's body, by this
/// path, whichever unit the codec is in, so no row needs a line that brings
/// the type in. `None` where no codec is imported as `alias`.
fn held_type(imports: &[ImportContext], alias: &str, stated: &TypeStated<'_>) -> Option<String> {
    let import = imports
        .iter()
        .find(|i| i.alias == alias && i.kind == "codec")?;
    let ty = match stated {
        TypeStated::Owned => rust_held_entry(imports, alias, &import.type_name),
        TypeStated::View(_) => rust_view::view_type(imports, alias, &import.type_name),
        TypeStated::Parts(_) => rust_source::parts_type_of(import),
    };
    Some(format!("{}::{ty}", import.module))
}

/// The variant of a codec as its Rust table states it (docs/adr/0180, D4).
struct VariantOf {
    /// Where the tag is read from.
    tag: TagSource,
    /// The arms, each at its discriminant in the enum.
    arms: Vec<ArmOf>,
    /// The discriminant of the arm a value made by default holds.
    made: usize,
    /// The value's enum, as the type stated names it.
    enum_type: String,
    /// The type of the tag the default arm keeps.
    unknown: String,
    /// The pair the default arm holds its tag and its body in, where its body
    /// is handed bits of the tag (`rust_source::held_default`).
    pair: Option<String>,
}

/// One arm of a variant as its table states it.
struct ArmOf {
    /// The tag that names it; `None` for the default arm.
    tag: Option<u64>,
    /// The build feature it is compiled under (docs/adr/0072).
    feature: Option<String>,
    /// The type of its body, as the type stated names it.
    body: String,
    /// The bits of a field read before it that its body is handed as its
    /// caller's tag.
    handed: Option<Bits>,
}

impl VariantOf {
    /// The variant `found` of `m`, named as the type `stated` holds it.
    fn of(
        m: &CodecModel,
        imports: &[ImportContext],
        plan: &EncodePlan<'_>,
        found: &codec_table::Variant,
        stated: &TypeStated<'_>,
    ) -> Self {
        let arms = found
            .arms
            .iter()
            .map(|arm| ArmOf {
                tag: arm.tag,
                feature: arm.feature.clone(),
                body: held_type(imports, &arm.body, stated).unwrap_or_default(),
                handed: arm.handed,
            })
            .collect();
        let p = filters::to_pascal_case(m.name.clone());
        let enum_type = match stated {
            TypeStated::Owned if codec_self_borrowed(m, imports) => format!(
                "{p}VariantIn{}",
                if codec_variant_body_borrowed(m, imports) {
                    format!("<{STORAGE_PARAM}>")
                } else {
                    String::new()
                }
            ),
            TypeStated::Owned => format!("{p}Variant"),
            TypeStated::View(_) => format!(
                "{p}ViewVariant{}",
                rust_view::view_lifetime(codec_variant_view_borrowed(m, imports))
            ),
            TypeStated::Parts(_) => rust_source::parts_body_type(m, imports),
        };
        let pair = rust_source::held_default(plan)
            .filter(|d| imports.iter().any(|i| i.alias == d.codec))
            .map(|_| rust_source::default_arm_type(&p));
        Self {
            tag: found.tag,
            arms,
            made: found.made,
            enum_type,
            unknown: rust_source::unknown_tag_type(&p),
            pair,
        }
    }

    /// The variant's row, at the value's `body`.
    fn row(&self) -> String {
        let tag = match self.tag {
            TagSource::Kept(bits) => bits_of(bits),
            TagSource::Caller => bits_at("Input(0)", 0, CALLER_TAG_MASK),
        };
        format!(
            "{RUNTIME_TABLE}::CodecRow::new(::core::mem::offset_of!(Self, body), {RUNTIME_TABLE}::Form::Variant {{ tag: {tag}, arms: Self::LAYOUT_ARMS }})"
        )
    }

    /// The constants the variant's row names, as the items of the layout's
    /// impl: the body of each arm, in a build that holds it, its offset read
    /// off the enum's `#[repr(C, u8)]` layout (the arms' union at the enum's
    /// alignment, past the discriminant), the known arms by ascending tag, and
    /// the arms as rows.
    fn consts(&self) -> Vec<String> {
        let t = RUNTIME_TABLE;
        let e = &self.enum_type;
        let u = &self.unknown;
        let arms_at = format!("::core::mem::align_of::<{e}>()");
        let mut out = Vec::new();
        let mut kept_at = None;
        for (discriminant, arm) in self.arms.iter().enumerate() {
            let name = arm_const(arm.tag.map(|_| discriminant));
            let b = &arm.body;
            let at = match (arm.tag, &self.pair) {
                (Some(_), _) => arms_at.clone(),
                (None, Some(pair)) => {
                    kept_at = Some(format!(
                        "{arms_at} + ::core::mem::offset_of!({pair}<{b}>, tag)"
                    ));
                    format!("{arms_at} + ::core::mem::offset_of!({pair}<{b}>, body)")
                }
                (None, None) => {
                    kept_at = Some(arms_at.clone());
                    format!(
                        "{arms_at} + ::core::mem::size_of::<{u}>().next_multiple_of(::core::mem::align_of::<{b}>())"
                    )
                }
            };
            let inputs = arm.handed.map(bits_of).unwrap_or_default();
            let built = format!(
                "{t}::ArmBody::Built({t}::BuiltArm {{ discriminant: {discriminant}, at: {at}, table: <{b} as {t}::TableType>::TABLE, inputs: &[{inputs}] }})"
            );
            let said = match arm.tag {
                Some(tag) => format!("    /// The body of the arm of the tag {tag:#x}"),
                None => "    /// The body of the default arm".to_string(),
            };
            match &arm.feature {
                Some(feature) => {
                    out.push(format!(
                        "{said}, in a build that holds it (docs/adr/0072).\n    {}\n    const {name}: {t}::ArmBody = {built};",
                        rust_feature_cfg(feature)
                    ));
                    out.push(format!(
                        "{said}, which a build without its feature refuses.\n    {}\n    const {name}: {t}::ArmBody = {t}::ArmBody::NotBuilt;",
                        rust_feature_cfg_off(feature)
                    ));
                }
                None => out.push(format!(
                    "{said}.\n    const {name}: {t}::ArmBody = {built};"
                )),
            }
        }
        let mut known: Vec<(u64, usize)> = self
            .arms
            .iter()
            .enumerate()
            .filter_map(|(discriminant, arm)| arm.tag.map(|tag| (tag, discriminant)))
            .collect();
        known.sort_unstable();
        let rows: Vec<String> = known
            .iter()
            .map(|(tag, discriminant)| {
                format!(
                    "{t}::ArmRow {{ tag: {tag}, body: Self::{} }}",
                    arm_const(Some(*discriminant))
                )
            })
            .collect();
        out.push(format!(
            "    /// The known arms of the variant, by ascending tag.\n    const LAYOUT_ARM_ROWS: &'static [{t}::ArmRow] = &[{}];",
            rows.join(", ")
        ));
        let otherwise = match kept_at {
            Some(tag_at) => format!(
                "{t}::Otherwise::Kept {{ tag_at: {tag_at}, tag_bytes: ::core::mem::size_of::<{u}>() as u8, body: Self::{} }}",
                arm_const(None)
            ),
            None => format!("{t}::Otherwise::Refused"),
        };
        let made = match self.arms.get(self.made).and_then(|arm| arm.tag) {
            Some(tag) => format!(
                "Some({})",
                known
                    .iter()
                    .position(|(k, _)| *k == tag)
                    .unwrap_or_default()
            ),
            None => "None".to_string(),
        };
        out.push(format!(
            "    /// The arms of the variant as rows (docs/adr/0180, D4): the enum's\n    /// layout, its known arms, what a tag none of them names is read as and\n    /// the arm a value made by default holds.\n    const LAYOUT_ARMS: &'static {t}::VariantRows = &{t}::VariantRows::new(\n        ::core::mem::size_of::<{e}>(),\n        ::core::mem::align_of::<{e}>(),\n        Self::LAYOUT_ARM_ROWS,\n        {otherwise},\n        {made},\n    );"
        ));
        out
    }
}

/// The name of the constant of the body of the arm at `discriminant`, or of
/// the default arm's where it is `None`.
fn arm_const(discriminant: Option<usize>) -> String {
    match discriminant {
        Some(discriminant) => format!("LAYOUT_ARM_{discriminant}"),
        None => "LAYOUT_ARM_DEFAULT".to_string(),
    }
}

/// The runtime's `Bound` of `bound`, a bound past which a frame states none
/// held as the most a `u64` says.
///
/// A most the build that compiles the tree fixes (docs/adr/0222) is the
/// constant it names, widened to `u64`.
fn bound(bound: crate::forge::encode_plan::Bound) -> String {
    let most = match bound.late {
        Some(limit) => format!("{} as u64", limit.rust_path()),
        None => bound
            .most
            .map_or_else(|| "u64::MAX".to_string(), |most| most.to_string()),
    };
    format!("{RUNTIME_TABLE}::Bound::new({}, {most})", bound.least)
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
        codec_named("codec_laid", inputs, body)
    }

    /// [`model_of`] of the codec named `name`: its document's name, which
    /// names its types, as a document's stem does.
    fn codec_named(name: &str, inputs: &str, body: &str) -> CodecModel {
        let xml = format!(
            r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{name}" version="1.0">
{inputs}
  <datamodel>
{body}
  </datamodel>
</scxml>"##
        );
        let label = DocumentLabel {
            identifier: name,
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
        let layout = lower(&model_of("", FORMS), &[], &SetShares::NOTHING)
            .expect("a table states the codec");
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
    /// A gate the encode cannot derive the presence from, a disjunction with a
    /// flag the value presents, is a refusal of the table's write, which the
    /// layout names at the gated field's row (docs/adr/0065 §2); a gate the
    /// encode derives the flag of is none.
    #[test]
    fn a_gate_the_encode_cannot_derive_is_a_refusal_the_layout_names() {
        let body = r#"
    <sce:flags id="flags" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="has_seq" bit="0"/>
      <sce:flag name="wants_trailer" bit="1"/>
    </sce:flags>
    <sce:field id="seq" sce:type="uint16" sce:byte="1" sce:bit-size="16"
               sce:present-if="flags.has_seq"/>
    <sce:field id="trailer" sce:type="uint8" sce:byte="3" sce:bit-size="8"
               sce:present-if="flags.has_seq || flags.wants_trailer"/>"#;
        let layout =
            lower(&model_of("", body), &[], &SetShares::NOTHING).expect("a table states the codec");
        assert_eq!(
            layout.refusals,
            [(RefusalKind::PresentIfMismatch, "trailer".to_string())]
        );
        let derived = lower(&model_of("", FORMS), &[], &SetShares::NOTHING)
            .expect("a table states the codec");
        assert!(
            !derived
                .refusals
                .iter()
                .any(|(kind, _)| *kind == RefusalKind::PresentIfMismatch),
            "a gate the encode derives is a refusal: {:?}",
            derived.refusals
        );
    }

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
        let view = lower_view(&model, &[], &declared, &SetShares::NOTHING)
            .expect("a table states the view");
        let owned = lower(&model, &[], &SetShares::NOTHING).expect("a table states the codec");
        let types: Vec<&str> = view.places.iter().map(|p| p.ty.as_str()).collect();
        let maybe = format!("{RUNTIME_CODEC}::Maybe<u32>");
        assert_eq!(
            types,
            ["u8", maybe.as_str(), "u16", text.as_str(), bytes.as_str()]
        );
        assert_eq!(view.rows[..3], owned.rows[..3]);
        let t = RUNTIME_TABLE;
        assert!(
            view.rows[3].ends_with(&format!("held: <{text} as {t}::StatedString>::HELD }})")),
            "{}",
            view.rows[3]
        );
        assert!(
            view.rows[4].ends_with(&format!("held: <{bytes} as {t}::StatedString>::HELD }})")),
            "{}",
            view.rows[4]
        );
    }

    /// The parts hold a text as the run of the pieces a sender gathers it from
    /// and a byte string as the run of its slices, so both are the row of a
    /// run, which the walker writes slice after slice and whose count it takes
    /// from the run's length, the sum of its pieces (docs/adr/0180, amendment
    /// of 2026-12-17); the rows before them are the owned type's.
    #[test]
    fn the_parts_write_a_text_and_a_byte_string_as_runs() {
        let model = model_of("", FORMS);
        let text = format!("{RUNTIME_CODEC}::Bounded<{RUNTIME_CODEC}::FrameTextRun<'a>, 64>");
        let bytes = format!("{RUNTIME_CODEC}::Bounded<{RUNTIME_CODEC}::FrameRun<'a>, 32>");
        let declared = |id: &str| -> Option<String> {
            Some(match id {
                "header" => "u8".to_string(),
                "id" => "Option<u32>".to_string(),
                "name" => text.clone(),
                "rest" => bytes.clone(),
                _ => return None,
            })
        };
        let parts = lower_parts(&model, &[], &declared, &SetShares::NOTHING)
            .expect("a table states the parts");
        let types: Vec<&str> = parts.places.iter().map(|p| p.ty.as_str()).collect();
        let maybe = format!("{RUNTIME_CODEC}::Maybe<u32>");
        assert_eq!(types, ["u8", maybe.as_str(), text.as_str(), bytes.as_str()]);
        let t = RUNTIME_TABLE;
        for (at, what) in [(3, "the text"), (4, "the byte string")] {
            assert!(
                parts.rows[at].contains(&format!("{t}::Form::Run {{ count: ")),
                "{what} is a run: {}",
                parts.rows[at]
            );
            assert!(
                !parts.rows[at].contains("held:"),
                "a run states no storage: {}",
                parts.rows[at]
            );
        }
    }

    /// A view that declares no field the codec has states no layout: its
    /// table would leave the field out.
    #[test]
    fn a_view_that_holds_no_field_of_its_codec_is_no_table() {
        assert_eq!(
            lower_view(
                &model_of("", FORMS),
                &[],
                &|_: &str| None,
                &SetShares::NOTHING
            ),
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
        assert_eq!(lower(&model, &[], &SetShares::NOTHING), why);
        assert_eq!(why_not_a_table(&model, &[]), why.err());
    }

    /// A codec a table states whatever it holds has no reason to be printed in
    /// any build, however its build's lists make it.
    #[test]
    fn a_codec_a_table_states_has_no_reason_to_be_printed() {
        assert_eq!(why_not_a_table(&model_of("", FORMS), &[]), None);
    }

    /// The import `alias` of the codec whose fields are `fields`, whose value
    /// states its layout in the build.
    fn entry_import(alias: &str, fields: Vec<CodecField>) -> ImportContext {
        let import = crate::forge::model::ForgeImport {
            src: format!("{alias}.scxml"),
            kind: crate::forge::model::ForgeKind::Codec,
            alias: alias.to_string(),
            member: None,
            line: None,
            embed_dispatch: None,
            flag_binds: Vec::new(),
            presence: None,
            requires: None,
            arguments: Default::default(),
        };
        let mut context = resolve_single_import(
            &import,
            &crate::generator::Language::Rust,
            &crate::ForgeCompileOptions::default(),
        );
        context.codec_fields = fields;
        context.rust_laid_out = true;
        context
    }

    /// The import of the entry codec the chains below read.
    const IMPORT: &str = r#"<sce:import src="entry.scxml" kind="codec" as="entry"/>"#;

    /// The entry of a chain: a header whose low bits are its identity, whose
    /// bit 4 marks it mandatory and whose bit 7 says another entry follows.
    const ENTRY: &str = r#"
    <sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="ext_id" bit="0" width="4"/>
      <sce:flag name="M" bit="4"/>
      <sce:flag name="Z" bit="7"/>
    </sce:flags>
    <sce:field id="value" sce:type="uint8" sce:byte="1" sce:bit-size="8"/>"#;

    /// A chain the entry's flag ends, which states what it admits.
    const CHAIN: &str = r#"
    <sce:field id="kind" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:tlv-chain id="extensions" type="entry" sce:byte="1"
                   max-depth="4" terminate-on="entry-flag" entry-flag-name="Z"
                   entry-id="header" entry-id-except="header.Z"
                   unknown-mandatory="refuse" mandatory-flag="header.M">
      <sce:known id="0x1" mandatory="false"/>
      <sce:known id="0x2" mandatory="false" repeat="refuse"/>
    </sce:tlv-chain>"#;

    /// A chain is a row of its entry's table, scanned by the rule its layout
    /// prints from the chain's context: the owned type's eager read judges no
    /// entry by what the chain admits, and the view's does. The flag that
    /// says another entry follows is the chain's row's to write, so no row
    /// derives it.
    #[test]
    fn a_chain_is_a_row_whose_view_judges_what_it_admits() {
        let entry = codec_named("entry", "", ENTRY);
        let imports = [entry_import("entry", entry.fields)];
        let model = model_of(IMPORT, CHAIN);
        let t = RUNTIME_TABLE;
        let owned =
            lower(&model, &imports, &SetShares::NOTHING).expect("a table states the chain's codec");
        assert!(!owned.rows[0].contains(".deriving("), "{}", owned.rows[0]);
        assert!(
            owned.rows[1].contains(&format!(
                "{t}::Form::Chain {{ scan: Self::LAYOUT_EXTENSIONS_SCAN, site: CODEC_LAID_EXTENSIONS_SITE, admit: None, kept: None, entry: <super::entry::Entry as {t}::TableType>::TABLE, held: <S as {t}::StatesList<CodecLaidExtensionsField>>::LIST }}"
            )),
            "{}",
            owned.rows[1]
        );
        assert_eq!(owned.chains.len(), 1);
        assert_eq!(owned.chains[0]["name"], "LAYOUT_EXTENSIONS_SCAN");
        assert_eq!(owned.chains[0]["end"], "Flag");
        assert_eq!(owned.chains[0]["carrier"], 0);
        assert_eq!(owned.chains[0]["inputs"], 0);
        assert!(owned.chains[0]["admit"].is_null());
        let list = format!("Bounded<{RUNTIME_CODEC}::NonEmptyListView<'a, EntryWalk, 0>, 1, 4>");
        let declared = |id: &str| -> Option<String> {
            Some(match id {
                "kind" => "u8".to_string(),
                "extensions" => list.clone(),
                _ => return None,
            })
        };
        let view = lower_view(&model, &imports, &declared, &SetShares::NOTHING)
            .expect("a table states the view");
        assert_eq!(view.rows[0], owned.rows[0]);
        assert!(
            view.rows[1].contains(&format!(
                "admit: Some(Self::LAYOUT_EXTENSIONS_ADMIT), kept: None, entry: <super::entry::EntryView as {t}::TableType>::TABLE, held: <{list} as {t}::StatedContainer>::HELD }}"
            )),
            "{}",
            view.rows[1]
        );
        assert_eq!(view.chains[0]["admit"]["name"], "LAYOUT_EXTENSIONS_ADMIT");
        assert!(view.chains[0]["admit"].get("shared").is_none());
        // docs/adr/0229, D9; docs/adr/0225, D7, fifth amendment: a chain whose
        // admission the tables of its set's chains hold is judged by that
        // entry, and its table states no admission of its own.
        let shared = "<super::shared_bodies::SetChains as ::sce_forge_runtime::codec::ChainTables>\
                      ::ADMITS[super::shared_bodies::SetChains::ADMIT_0123456789ABCDEF as usize]";
        let sharing = |chain: &str| (chain == "extensions").then(|| shared.to_string());
        let view = lower_view(
            &model,
            &imports,
            &declared,
            &SetShares {
                admission: &sharing,
                ..SetShares::NOTHING
            },
        )
        .expect("a table states the view");
        assert!(
            view.rows[1].contains(&format!("admit: Some(&{shared}), kept: None, ")),
            "{}",
            view.rows[1]
        );
        assert_eq!(view.chains[0]["admit"]["name"], shared);
        assert_eq!(view.chains[0]["admit"]["shared"], true);
    }

    /// A chain whose rule the tables of its set's chains hold is scanned by
    /// that one entry in the table of the owned type and of the view alike,
    /// whatever it admits, and no table states the rule again (docs/adr/0225,
    /// D3, amendment of 2026-12-17, and D7, fifth amendment).
    ///
    /// Turns red where `read_of` names the table's own `LAYOUT_<CHAIN>_SCAN`
    /// for a chain whose rule the tables hold, or marks no rule the template
    /// leaves out.
    #[test]
    fn a_chain_is_scanned_by_the_rule_its_set_shares_in_every_table() {
        let entry = codec_named("entry", "", ENTRY);
        let imports = [entry_import("entry", entry.fields)];
        let model = model_of(IMPORT, CHAIN);
        let path = "<super::shared_bodies::SetChains as ::sce_forge_runtime::codec::ChainTables>\
                    ::SCANS[super::shared_bodies::SetChains::SCAN_0123456789ABCDEF as usize]";
        let scan = |chain: &str| (chain == "extensions").then(|| path.to_string());
        let shares = SetShares {
            scan: &scan,
            ..SetShares::NOTHING
        };
        let list = format!("Bounded<{RUNTIME_CODEC}::NonEmptyListView<'a, EntryWalk, 0>, 1, 4>");
        let declared = |id: &str| -> Option<String> {
            Some(match id {
                "kind" => "u8".to_string(),
                "extensions" => list.clone(),
                _ => return None,
            })
        };
        let owned = lower(&model, &imports, &shares).expect("a table states the chain's codec");
        let view =
            lower_view(&model, &imports, &declared, &shares).expect("a table states the view");
        for layout in [&owned, &view] {
            assert!(
                layout.rows[1].contains(&format!("Chain {{ scan: &{path}, site: ")),
                "{}",
                layout.rows[1]
            );
            assert_eq!(layout.chains[0]["shared"], path);
        }
        assert_eq!(view.chains[0]["admit"]["name"], "LAYOUT_EXTENSIONS_ADMIT");
    }

    /// A chain whose parts are placed by identity (docs/adr/0199, D7) keeps
    /// its codec printed: the parts hold a place for each identity it knows,
    /// which no row states, so no form of the codec is a table.
    ///
    /// Turns red where the placed arm of `read_of` is dropped, which lays the
    /// chain out as a run its parts do not hold.
    #[test]
    fn a_chain_placed_by_identity_keeps_the_codec_printed() {
        let entry = codec_named("entry", "", ENTRY);
        let imports = [entry_import("entry", entry.fields)];
        let placed = r#"
    <sce:flags id="kind" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="Z" bit="7"/>
    </sce:flags>
    <sce:tlv-chain id="extensions" type="entry" sce:byte="1" sce:present-if="kind.Z"
                   max-depth="4" terminate-on="entry-flag" entry-flag-name="Z"
                   entry-id="header" entry-id-except="header.Z"
                   unknown-mandatory="refuse" mandatory-flag="header.M"
                   place="by-identity">
      <sce:known id="0x1" mandatory="false" keep="one"/>
      <sce:known id="0x2" mandatory="false" repeat="refuse" keep="two"/>
    </sce:tlv-chain>"#;
        let why = NotATable(
            "the chain `extensions` places its parts by identity, which no table writes".into(),
        );
        assert_eq!(
            lower(&model_of(IMPORT, placed), &imports, &SetShares::NOTHING).err(),
            Some(why.clone())
        );
        assert_eq!(
            why_not_a_table(&model_of(IMPORT, placed), &imports),
            Some(why)
        );
    }

    /// A view that keeps the body of an identity as its view keeps its codec
    /// printed, the reason naming the identity and the field it keeps it in
    /// (docs/adr/0180, D6, amendment of 2026-12-22); an identity known only
    /// under a feature keeps its entry, which a table keeps, and so does one
    /// that names no codec of its body.
    ///
    /// Turns red where `read_of` lays out a chain whose view keeps a body as
    /// its view, or where `TlvKnown::keeps_its_body` holds for an identity a
    /// feature gates or one whose body no codec reads.
    #[test]
    fn a_body_kept_as_its_view_keeps_the_codec_printed() {
        let entry = codec_named("entry", "", ENTRY);
        let imports = [entry_import("entry", entry.fields)];
        let chain = |known: &str| {
            format!(
                r#"
    <sce:field id="kind" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:tlv-chain id="extensions" type="entry" sce:byte="1"
                   max-depth="4" terminate-on="entry-flag" entry-flag-name="Z"
                   entry-id="header" entry-id-except="header.Z"
                   unknown-mandatory="refuse" mandatory-flag="header.M">
      {known}
    </sce:tlv-chain>"#
            )
        };
        let kept = chain(r#"<sce:known id="0x1" mandatory="false" body="stamp" keep="stamp"/>"#);
        let why = NotATable(
            "the chain `extensions` keeps the body of the identity `0x1` as its view \
             (keep=\"stamp\"), which no table's walker reads"
                .into(),
        );
        assert_eq!(
            lower(&model_of(IMPORT, &kept), &imports, &SetShares::NOTHING).err(),
            Some(why.clone())
        );
        assert_eq!(
            why_not_a_table(&model_of(IMPORT, &kept), &imports),
            Some(why)
        );
        for entry_kept in [
            r#"<sce:known id="0x1" mandatory="false" body="stamp" keep="stamp" feature="stamped"/>"#,
            r#"<sce:known id="0x1" mandatory="false" keep="stamp"/>"#,
        ] {
            let model = model_of(IMPORT, &chain(entry_kept));
            let BitSize::TlvChain {
                admission: Some(admission),
                ..
            } = &model.fields[1].bit_size
            else {
                panic!("the second field is the chain");
            };
            assert!(
                !admission.known[0].keeps_its_body(),
                "{entry_kept} keeps its body"
            );
            assert_eq!(why_not_a_table(&model, &imports), None, "{entry_kept}");
        }
    }

    /// A codec whose writer reads a consumer's value where it lies
    /// (docs/adr/0232) keeps its codec printed: a consumer's own type states
    /// no layout a table could write it by.
    ///
    /// Turns red where `lower_with` lays out a codec that states
    /// `sce:source="in-place"`.
    #[test]
    fn a_codec_read_where_it_lies_keeps_the_codec_printed() {
        let mut model = model_of(
            "",
            r#"<sce:field id="kind" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>"#,
        );
        assert!(
            lower(&model, &[], &SetShares::NOTHING).is_ok(),
            "the plain codec is a table"
        );
        model.source = CodecSource::InPlace;
        let why = NotATable(
            "it reads a consumer's value where it lies (sce:source=\"in-place\"), whose layout \
             no table states"
                .into(),
        );
        assert_eq!(
            lower(&model, &[], &SetShares::NOTHING).err(),
            Some(why.clone())
        );
        assert_eq!(why_not_a_table(&model, &[]), Some(why));
    }

    /// A chain whose rule reads a field of its entry that is no number every
    /// entry holds stays printed: the walker reads the rule's ranges off the
    /// number of the entry's row of the rule's carrier.
    #[test]
    fn a_chain_read_off_no_number_of_its_entry_keeps_the_codec_printed() {
        let entry = codec_named(
            "entry",
            "",
            r#"<sce:field id="rest" sce:type="bytes" sce:byte="0" sce:bit-size="tail"
               sce:max-size="8"/>"#,
        );
        let imports = [entry_import("entry", entry.fields)];
        let chain = r#"<sce:tlv-chain id="extensions" type="entry" sce:byte="0" max-depth="4"/>"#;
        assert_eq!(
            lower(&model_of(IMPORT, chain), &imports, &SetShares::NOTHING),
            Err(NotATable(
                "the chain `extensions` reads its rule off a field of its entry that is no number every entry holds".into()
            ))
        );
    }

    /// A frame laid out by byte pads a field past a byte no field holds, and
    /// its payload to its offset where a field is aligned for DMA: each row
    /// reads its padding past and writes it as zeros.
    #[test]
    fn a_field_past_a_byte_no_field_holds_is_padded_to_its_offset() {
        let body = r#"
    <sce:field id="kind" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="len" sce:type="uint16" sce:byte="2" sce:bit-size="16"/>
    <sce:field id="payload" sce:type="bytes" sce:byte="8" sce:bit-size="length-ref"
               sce:length-field="len" sce:max-size="32" sce:dma-burst-align="8"/>"#;
        let layout =
            lower(&model_of("", body), &[], &SetShares::NOTHING).expect("a table states the codec");
        assert!(!layout.rows[0].contains(".padded("), "{}", layout.rows[0]);
        assert!(layout.rows[1].contains(".padded(1)"), "{}", layout.rows[1]);
        assert!(layout.rows[2].contains(".padded(4)"), "{}", layout.rows[2]);
    }

    /// The imports of the arms below: a number and a pick, whose values state
    /// their layouts.
    const ARM_IMPORTS: &str = r#"
  <sce:import src="num.scxml" kind="codec" as="num"/>
  <sce:import src="pick.scxml" kind="codec" as="pick"/>"#;

    /// The imports [`ARM_IMPORTS`] names, `pick` a body its caller's tag
    /// dispatches where `pick_caller_tagged`.
    fn arm_imports(pick_caller_tagged: bool) -> [ImportContext; 2] {
        let field = r#"<sce:field id="value" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>"#;
        let num = entry_import("num", codec_named("num", "", field).fields);
        let mut pick = entry_import("pick", codec_named("pick", "", field).fields);
        pick.codec_variant_is_caller_tag = pick_caller_tagged;
        [num, pick]
    }

    /// A field the whole of which is the tag of a variant: the arm of the tag
    /// 0x02, then the one a value made by default holds, then the default arm.
    const VARIANT: &str = r#"
    <sce:field id="kind" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:variant tag="kind">
      <sce:arm value="0x02" type="pick"/>
      <sce:arm value="0x01" type="num" default="true"/>
      <sce:default type="num"/>
    </sce:variant>"#;

    /// A variant is a row after the fields over the value's enum: its tag is
    /// the number its field keeps, into which the encode derives the tag of
    /// the arm the value holds; each arm's body is read by its table at its
    /// offset in the `#[repr(C, u8)]` enum, the default arm's past the tag it
    /// keeps; the known arms are rows by ascending tag, and a value made by
    /// default holds the arm marked so. The view's rows are the same over the
    /// view's enum and the views of the bodies.
    #[test]
    fn a_variant_is_a_row_whose_arms_are_read_by_their_tables() {
        let model = model_of(ARM_IMPORTS, VARIANT);
        let imports = arm_imports(false);
        let t = RUNTIME_TABLE;
        let owned = lower(&model, &imports, &SetShares::NOTHING)
            .expect("a table states the variant's codec");
        let ids: Vec<&str> = owned.places.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["kind", "body"]);
        assert_eq!(owned.places[1].ty, "CodecLaidVariant");
        assert_eq!(
            owned.rows[0],
            format!(
                "{t}::CodecRow::new(::core::mem::offset_of!(Self, kind), {t}::Form::Fixed {{ bytes: 1, order: {t}::Order::Big, signed: false, into: Some(<u8 as {t}::StatedScalar>::SCALAR) }})\
                 .keeping(0).deriving(&[{t}::Derivation {{ shift: 0, width: 8, from: {t}::DerivedFrom::Tag(1) }}])"
            )
        );
        assert_eq!(
            owned.rows[1],
            format!(
                "{t}::CodecRow::new(::core::mem::offset_of!(Self, body), {t}::Form::Variant {{ tag: {t}::Bits {{ from: {t}::Source::Row(0), shift: 0, mask: 0xff }}, arms: Self::LAYOUT_ARMS }})"
            )
        );
        let arms_at = "::core::mem::align_of::<CodecLaidVariant>()";
        assert_eq!(owned.consts.len(), 5);
        assert!(
            owned.consts[0].ends_with(&format!(
                "const LAYOUT_ARM_0: {t}::ArmBody = {t}::ArmBody::Built({t}::BuiltArm {{ discriminant: 0, at: {arms_at}, table: <super::pick::Pick as {t}::TableType>::TABLE, inputs: &[] }});"
            )),
            "{}",
            owned.consts[0]
        );
        assert!(
            owned.consts[2].ends_with(&format!(
                "const LAYOUT_ARM_DEFAULT: {t}::ArmBody = {t}::ArmBody::Built({t}::BuiltArm {{ discriminant: 2, at: {arms_at} + ::core::mem::size_of::<CodecLaidUnknownTag>().next_multiple_of(::core::mem::align_of::<super::num::Num>()), table: <super::num::Num as {t}::TableType>::TABLE, inputs: &[] }});"
            )),
            "{}",
            owned.consts[2]
        );
        assert!(
            owned.consts[3].ends_with(&format!(
                "&[{t}::ArmRow {{ tag: 1, body: Self::LAYOUT_ARM_1 }}, {t}::ArmRow {{ tag: 2, body: Self::LAYOUT_ARM_0 }}];"
            )),
            "{}",
            owned.consts[3]
        );
        assert!(
            owned.consts[4].ends_with(&format!(
                "{t}::Otherwise::Kept {{ tag_at: {arms_at}, tag_bytes: ::core::mem::size_of::<CodecLaidUnknownTag>() as u8, body: Self::LAYOUT_ARM_DEFAULT }},\n        Some(0),\n    );"
            )),
            "{}",
            owned.consts[4]
        );
        let declared = |id: &str| (id == "kind").then(|| "u8".to_string());
        let view = lower_view(&model, &imports, &declared, &SetShares::NOTHING)
            .expect("a table states the view");
        assert_eq!(view.rows, owned.rows);
        assert_eq!(view.places[1].ty, "CodecLaidViewVariant");
        assert!(
            view.consts[0].contains(&format!(
                "at: ::core::mem::align_of::<CodecLaidViewVariant>(), table: <super::pick::PickView as {t}::TableType>::TABLE"
            )),
            "{}",
            view.consts[0]
        );
    }

    /// A body its caller's tag dispatches has a variant and no field: its row
    /// reads the tag its caller hands it, the first input, and no row derives
    /// it; a tag no arm names, where there is no default arm, is refused.
    #[test]
    fn a_body_its_callers_tag_dispatches_reads_the_tag_it_is_handed() {
        let handed = r#"
    <sce:variant>
      <sce:arm value="0x00" type="num" default="true"/>
      <sce:arm value="0x01" type="pick"/>
    </sce:variant>"#;
        let layout = lower(
            &model_of(ARM_IMPORTS, handed),
            &arm_imports(false),
            &SetShares::NOTHING,
        )
        .expect("a table states the body");
        let t = RUNTIME_TABLE;
        assert_eq!(
            layout.rows,
            [format!(
                "{t}::CodecRow::new(::core::mem::offset_of!(Self, body), {t}::Form::Variant {{ tag: {t}::Bits {{ from: {t}::Source::Input(0), shift: 0, mask: 0xff }}, arms: Self::LAYOUT_ARMS }})"
            )]
        );
        assert_eq!(layout.places.len(), 1);
        assert!(
            layout.consts[3].ends_with(&format!(
                "{t}::Otherwise::Refused,\n        Some(0),\n    );"
            )),
            "{}",
            layout.consts[3]
        );
    }

    /// An arm under a build feature is two constants, one a build with the
    /// feature holds, whose body is read by its table, and one a build
    /// without it holds, which refuses the arm's tag.
    #[test]
    fn an_arm_under_a_feature_is_refused_in_a_build_without_it() {
        let gated = r#"
    <sce:field id="kind" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:variant tag="kind">
      <sce:arm value="0x01" type="num"/>
      <sce:arm value="0x02" type="pick" feature="extra"/>
      <sce:default type="num"/>
    </sce:variant>"#;
        let layout = lower(
            &model_of(ARM_IMPORTS, gated),
            &arm_imports(false),
            &SetShares::NOTHING,
        )
        .expect("a table states the variant's codec");
        let t = RUNTIME_TABLE;
        assert_eq!(layout.consts.len(), 6);
        assert!(
            layout.consts[1].contains(&format!(
                "#[cfg(feature = \"extra\")]\n    const LAYOUT_ARM_1: {t}::ArmBody = {t}::ArmBody::Built("
            )),
            "{}",
            layout.consts[1]
        );
        assert!(
            layout.consts[2].ends_with(&format!(
                "#[cfg(not(feature = \"extra\"))]\n    const LAYOUT_ARM_1: {t}::ArmBody = {t}::ArmBody::NotBuilt;"
            )),
            "{}",
            layout.consts[2]
        );
    }

    /// An arm whose body its caller's tag dispatches, which the variant hands
    /// no tag, keeps the codec printed: the printed read hands the body the
    /// tag of its marked arm, which no row states.
    #[test]
    fn an_arm_whose_body_is_handed_no_tag_keeps_the_codec_printed() {
        assert_eq!(
            lower(&model_of(ARM_IMPORTS, VARIANT), &arm_imports(true), &SetShares::NOTHING),
            Err(NotATable(
                "the arm 0x2 holds `pick`, a body its caller's tag dispatches, with a tag no row hands it".into()
            ))
        );
    }

    /// An arm whose tag names the one arm of a body its caller's tag
    /// dispatches holds that arm's codec, and is a table's only where the
    /// body's codec states its layout too: the view's hook shows the arm
    /// through the body's codec's hook.
    #[test]
    fn an_arm_holding_one_arm_of_a_body_needs_the_bodys_layout() {
        let imports_xml = format!(
            r#"{ARM_IMPORTS}
  <sce:import src="inner.scxml" kind="codec" as="inner"/>"#
        );
        let known = r#"
    <sce:flags id="kind" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="k" bit="0" width="2"/>
    </sce:flags>
    <sce:variant tag="kind">
      <sce:arm value="0x02" type="pick"/>
      <sce:default type="num"/>
    </sce:variant>"#;
        let model = model_of(&imports_xml, known);
        let [num, mut pick] = arm_imports(true);
        pick.embed_dispatch = Some(crate::forge::model::EmbedDispatch {
            flag_source: "kind.k".into(),
            line: None,
        });
        pick.codec_arm_documents = vec![crate::forge::generator::ArmDocument {
            value: Some(0x02),
            document_name: "inner".into(),
            presents_nothing: false,
            forwarded: Vec::new(),
        }];
        pick.rust_laid_out = false;
        let field = r#"<sce:field id="value" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>"#;
        let mut inner = entry_import("inner", codec_named("inner", "", field).fields);
        inner.document_name = "inner".into();
        assert_eq!(
            lower(&model, &[num, pick, inner], &SetShares::NOTHING),
            Err(NotATable(
                "the arm 0x2 holds `pick`, whose value states no layout".into()
            ))
        );
    }

    /// A variant whose tag is a byte its arm's body reads again stays
    /// printed: the walker reads the tag off a number a row kept.
    #[test]
    fn a_variant_on_a_peeked_byte_keeps_the_codec_printed() {
        let peeked = r#"
    <sce:variant tag="peek.kind">
      <sce:peek-byte id="peek" sce:type="uint8">
        <sce:flag name="kind" bit="0" width="2"/>
      </sce:peek-byte>
      <sce:arm value="0x01" type="num"/>
      <sce:arm value="0x02" type="pick"/>
      <sce:default type="num"/>
    </sce:variant>"#;
        assert_eq!(
            lower(
                &model_of(ARM_IMPORTS, peeked),
                &arm_imports(false),
                &SetShares::NOTHING
            ),
            Err(NotATable(
                "its variant's tag is a byte its arm's body reads again, which no table states"
                    .into()
            ))
        );
    }

    /// Every row and constant that names the table of a codec it holds names
    /// that codec's type through the module of its unit, the codec being in
    /// another unit than the one the table is printed in: an embedded body, a
    /// list's entry, a chain's entry and each arm's body, in the owned type's
    /// table and in the view's. A type named bare is in scope only where a line
    /// brings it in, which no row asks for.
    #[test]
    fn a_row_names_a_held_codec_through_the_module_of_its_unit() {
        let t = RUNTIME_TABLE;
        let held_names = |layout: &Layout| -> Vec<String> {
            let text = layout
                .rows
                .iter()
                .chain(&layout.consts)
                .cloned()
                .collect::<Vec<_>>()
                .join("\n");
            text.match_indices(&format!(" as {t}::TableType>::TABLE"))
                .map(|(at, _)| {
                    let head = &text[..at];
                    head[head.rfind('<').map_or(0, |open| open + 1)..].to_string()
                })
                .collect()
        };
        let body = r#"
    <sce:field id="kind" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="n" sce:type="uint8" sce:byte="1" sce:bit-size="8"/>
    <sce:embed id="head" type="num" sce:byte="2"/>
    <sce:repeat id="items" type="pick" sce:byte="3" count="n" max-count="4"/>
    <sce:variant tag="kind">
      <sce:arm value="0x01" type="num"/>
      <sce:arm value="0x02" type="pick"/>
      <sce:default type="num"/>
    </sce:variant>"#;
        let held = model_of(ARM_IMPORTS, body);
        let imports = arm_imports(false);
        let owned = lower(&held, &imports, &SetShares::NOTHING).expect("a table states the codec");
        let declared = |id: &str| -> Option<String> {
            Some(match id {
                "kind" | "n" => "u8".to_string(),
                "head" => "NumView".to_string(),
                "items" => "Items".to_string(),
                _ => return None,
            })
        };
        let view = lower_view(&held, &imports, &declared, &SetShares::NOTHING)
            .expect("a table states the view");
        let entry = codec_named("entry", "", ENTRY);
        let chained = model_of(IMPORT, CHAIN);
        let chain_imports = [entry_import("entry", entry.fields)];
        let chain_owned =
            lower(&chained, &chain_imports, &SetShares::NOTHING).expect("a table states the chain");
        let chain_declared = |id: &str| -> Option<String> {
            Some(match id {
                "kind" => "u8".to_string(),
                "extensions" => "Extensions".to_string(),
                _ => return None,
            })
        };
        let chain_view = lower_view(
            &chained,
            &chain_imports,
            &chain_declared,
            &SetShares::NOTHING,
        )
        .expect("a table states the chain's view");
        for (layout, expected) in [
            (
                &owned,
                [
                    "super::num::Num",
                    "super::pick::Pick",
                    "super::pick::Pick",
                    "super::num::Num",
                ]
                .as_slice(),
            ),
            (
                &view,
                [
                    "super::num::NumView",
                    "super::pick::PickView",
                    "super::pick::PickView",
                    "super::num::NumView",
                ]
                .as_slice(),
            ),
            (&chain_owned, ["super::entry::Entry"].as_slice()),
            (&chain_view, ["super::entry::EntryView"].as_slice()),
        ] {
            let names = held_names(layout);
            assert!(
                expected
                    .iter()
                    .all(|ty| names.iter().any(|name| name == ty)),
                "{expected:?} among {names:?}"
            );
            assert!(
                names.iter().all(|name| name.starts_with("super::")),
                "a row names a held codec without the module of its unit: {names:?}"
            );
        }
    }

    /// A codec of no field, an arm's body whose tag says all there is, is a
    /// table of no row, so a codec that holds it is a table where it would be
    /// with any other body: its value has no place, and the owned type and the
    /// view state it alike.
    #[test]
    fn a_codec_of_no_field_is_a_table_of_no_row() {
        let empty = model_of("", "");
        let owned =
            lower(&empty, &[], &SetShares::NOTHING).expect("a table states a codec of no field");
        assert!(owned.rows.is_empty(), "{:?}", owned.rows);
        assert!(owned.places.is_empty());
        assert!(owned.consts.is_empty());
        assert_eq!(why_not_a_table(&empty, &[]), None);
        let view = lower_view(
            &empty,
            &[],
            &|_: &str| -> Option<String> { None },
            &SetShares::NOTHING,
        )
        .expect("and its view");
        assert!(view.rows.is_empty(), "{:?}", view.rows);
    }

    /// A codec whose caller hands it flag inputs stays printed: a table reads
    /// no input.
    #[test]
    fn a_codec_handed_flag_inputs_keeps_the_codec_printed() {
        let inputs = r#"<sce:flag-inputs><sce:flag-input name="N" width="1"/></sce:flag-inputs>"#;
        let body = r#"<sce:field id="a" sce:type="uint8" sce:byte="0" sce:bit-size="8"
               sce:present-if="N"/>"#;
        assert_eq!(
            lower(&model_of(inputs, body), &[], &SetShares::NOTHING),
            Err(NotATable(
                "its caller hands it flag inputs, which no table reads".into()
            ))
        );
    }
}
