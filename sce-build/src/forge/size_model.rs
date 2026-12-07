// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a cold codec costs an image in each of its two forms, and which form a
//! build that asks for the smaller one generates (docs/adr/0203).
//!
//! A codec off a build's hot path is printed, its fields read and written out
//! of line (docs/adr/0173 decision 3), or a table of its value's layout read
//! and written by the runtime's one interpreter (docs/adr/0180). Which is the
//! smaller is a fact of the code the generator writes: a table is read-only
//! data, a header and a row per field for each type a table states (the owned
//! value, the view of its own, the parts), and one call of an entry point per
//! method; a printed body is code, a frame per body and a read or a write per
//! field. Both are counted here from the codec's document ([`CodecShape`]),
//! each in bytes, by one linear model whose coefficients are stated
//! ([`SizeModel`]), so the size ledger that reads an image can put each figure
//! beside what the image holds of the codec and say per codec whether the model
//! holds.
//!
//! The choice is made for a set, not for one codec:
//!
//! - a codec is a table only where a table states it and every codec it holds,
//!   transitively, so its table reads them by theirs;
//! - its table is counted with the rows of every codec it reaches that is not a
//!   table of its own, since the image then holds those rows for it alone;
//! - it is a table only where, in every type it has, its table is smaller than
//!   its printed body, so no reading of the image (whichever of its types the
//!   image reads or writes) holds more of it than its printed form would;
//! - and the set has tables only where what they save together is more than
//!   the walker, which an image that holds one table links whole.
//!
//! A codec on the hot path, or one the build keeps printed (`--printed`), has
//! no answer here: its form is the build's declaration (docs/adr/0139,
//! docs/adr/0180, D1).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::Serialize;

use crate::forge::model::CodecModel;

/// The types of a codec a table states and a printed body reads or writes
/// (docs/adr/0180, D2, D5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum CodecType {
    /// The owned value: read into, read as a value and written.
    Owned,
    /// The view of its own a frame is read as, where the codec has one
    /// (`{Codec}View` no alias of `{Codec}`): read with a hook and written.
    View,
    /// The parts a sender fills, which an encode alone reads.
    Parts,
}

impl CodecType {
    /// The bodies of the type a printed codec reads with.
    fn reads(self) -> u64 {
        match self {
            Self::Owned | Self::View => 1,
            Self::Parts => 0,
        }
    }

    /// The bodies of the type a printed codec writes with: one, the writer over
    /// the codec's forms at this type.
    fn writes(self) -> u64 {
        1
    }

    /// The methods of the type a table codec has, each one call of an entry
    /// point held in place: the read, the read into and the write of the owned
    /// value, the hooked read and the write of a view, the encode of the parts.
    fn entry_points(self) -> u64 {
        match self {
            Self::Owned => 3,
            Self::View => 2,
            Self::Parts => 1,
        }
    }

    /// The type as the model's answer names it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Owned => "owned",
            Self::View => "view",
            Self::Parts => "parts",
        }
    }
}

impl fmt::Display for CodecType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// What the model reads of one codec: the counts its document gives, and why
/// no table states it where none does.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct CodecShape {
    /// Its fields, a row of its table each.
    pub fields: u64,
    /// Whether it holds a variant, a row of its table whose arms are rows of
    /// their own.
    pub variant: bool,
    /// The arms of its variant, the default arm among them.
    pub arms: u64,
    /// Its fields a gate leaves out (`sce:present-if`).
    pub gated: u64,
    /// Its fields that hold another codec: an embedded body, a list, a chain.
    pub held: u64,
    /// Whether it is generated with a view of its own, a third type.
    pub own_view: bool,
    /// Why no table states its forms whatever the build's lists, as its Rust
    /// generation answers it (docs/adr/0180, D1); `None` where one does.
    pub refused: Option<String>,
}

impl CodecShape {
    /// The shape of `codec`, generated with its view where `views` says, of
    /// which `refused` says why no table states it, where none does.
    pub fn of(codec: &CodecModel, views: bool, refused: Option<&str>) -> Self {
        let count = |n: usize| u64::try_from(n).unwrap_or(u64::MAX);
        let arms = codec
            .variant
            .as_ref()
            .map_or(0, |v| v.arms.len() + usize::from(v.default_arm.is_some()));
        Self {
            fields: count(codec.fields.len()),
            variant: codec.variant.is_some(),
            arms: count(arms),
            gated: count(
                codec
                    .fields
                    .iter()
                    .filter(|f| f.present_if.is_some())
                    .count(),
            ),
            held: count(
                codec
                    .fields
                    .iter()
                    .filter(|f| f.is_embed() || f.is_repeat() || f.is_tlv_chain())
                    .count(),
            ),
            own_view: views && codec.has_own_view(),
            refused: refused.map(str::to_string),
        }
    }

    /// The rows of each of its tables: one per field, and one for its variant.
    fn rows(&self) -> u64 {
        self.fields + u64::from(self.variant)
    }

    /// The types it has, each a table of its own where it is one.
    pub fn types(&self) -> impl Iterator<Item = CodecType> + '_ {
        [CodecType::Owned, CodecType::View, CodecType::Parts]
            .into_iter()
            .filter(|ty| *ty != CodecType::View || self.own_view)
    }
}

/// The coefficients of the model, each in bytes of an image (docs/adr/0203,
/// D2). A build may hand its own, refitted to what its size ledger reads
/// ([`crate::forge::body_reads::BodyReadSites::build_lists_sized`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SizeModel {
    /// One row of a table (the runtime's `CodecRow`), read-only data.
    pub row: u64,
    /// The header of one table (`CodecTable` and its key), read-only data.
    pub table: u64,
    /// One arm of a variant's rows (`ArmRow`), read-only data.
    pub arm: u64,
    /// One call of an entry point held in place, at one site.
    pub entry_call: u64,
    /// The frame of one printed body: its prologue, its verdict, its return.
    pub body: u64,
    /// One field a printed body reads, out of line.
    pub field_read: u64,
    /// One field a printed body writes, out of line, its error passed on.
    pub field_write: u64,
    /// The test of one gate in a printed body.
    pub gate: u64,
    /// The call of a held codec's body in a printed body, with its window or
    /// its loop.
    pub held: u64,
    /// The dispatch to one arm of a variant in a printed body.
    pub arm_dispatch: u64,
    /// The walker: the one decode, the one encode and what they call, which an
    /// image that holds one table links whole.
    pub walker: u64,
}

impl SizeModel {
    /// The model of a 32-bit bare-metal image built for size, the target the
    /// consumer's size ledger reads (docs/adr/0203, D2): a row as the runtime
    /// lays `CodecRow` out where a `u64` is aligned to eight bytes, and the
    /// code a printed body spends on what it reads and writes as the size
    /// ledger read the printed bodies the tables were measured against.
    pub const THIRTY_TWO_BIT: Self = Self {
        row: 136,
        table: 64,
        arm: 32,
        entry_call: 12,
        body: 24,
        field_read: 16,
        field_write: 20,
        gate: 8,
        held: 16,
        arm_dispatch: 12,
        walker: 6144,
    };

    /// The read-only data of one table of `shape`: its header, its rows and
    /// the arms of its variant.
    pub fn table_data(&self, shape: &CodecShape) -> u64 {
        self.table + self.row * shape.rows() + self.arm * shape.arms
    }

    /// The bytes of the type `ty` of `shape` as a table: its data and the
    /// calls of its entry points.
    pub fn table_bytes(&self, shape: &CodecShape, ty: CodecType) -> u64 {
        self.table_data(shape) + self.entry_call * ty.entry_points()
    }

    /// The bytes of the type `ty` of `shape` printed: each body it reads and
    /// writes with, its frame, its gates, its held codecs and its arms, and
    /// each field read or written.
    pub fn printed_bytes(&self, shape: &CodecShape, ty: CodecType) -> u64 {
        let frame = self.body
            + self.gate * shape.gated
            + self.held * shape.held
            + self.arm_dispatch * shape.arms;
        ty.reads() * (frame + self.field_read * shape.fields)
            + ty.writes() * (frame + self.field_write * shape.fields)
    }
}

impl Default for SizeModel {
    fn default() -> Self {
        Self::THIRTY_TWO_BIT
    }
}

/// One type of a codec, as a table and printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct TypeBytes {
    /// The type.
    pub ty: CodecType,
    /// Its bytes as a table, with the rows of each codec its table reaches that
    /// is no table of its own.
    pub table: u64,
    /// Its bytes printed.
    pub printed: u64,
}

/// Why the model gives a cold codec the form it gives it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SizeReason {
    /// Its table is smaller in every type, and the set's tables pay the
    /// walker: it saves `saving` bytes.
    Smaller {
        /// What its tables save against its printed bodies.
        saving: u64,
    },
    /// Its table is no smaller than its printed body in the type `ty`.
    Larger {
        /// The first such type.
        ty: CodecType,
    },
    /// No table states it in this build.
    NoTable {
        /// Why, as a clause.
        why: String,
    },
    /// Its table is smaller in every type, but the tables of the set save
    /// `saving` bytes together, no more than the walker's `walker`.
    Walker {
        /// What every table of the set would save.
        saving: u64,
        /// The walker's bytes.
        walker: u64,
    },
}

/// The model's answer for one cold codec of a set (docs/adr/0203, D3): each of
/// its types' bytes in each form, the form a build that asks for the smaller
/// one generates, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CodecSize {
    /// The codec, by its name.
    pub codec: String,
    /// Whether it is read and written by its table.
    pub table: bool,
    /// Each of its types' bytes in each form; none where no table states it.
    pub types: Vec<TypeBytes>,
    /// Why it has the form it has.
    pub reason: SizeReason,
}

impl fmt::Display for CodecSize {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.table { "a table" } else { "printed" })?;
        for (index, ty) in self.types.iter().enumerate() {
            let lead = if index == 0 { ": " } else { "; " };
            write!(
                f,
                "{lead}{} {} B as a table, {} B printed",
                ty.ty, ty.table, ty.printed
            )?;
        }
        match &self.reason {
            SizeReason::Smaller { saving } => write!(f, "; its tables save {saving} B"),
            SizeReason::Larger { ty } => {
                write!(f, "; its {ty} table is no smaller than its printed body")
            }
            SizeReason::NoTable { why } => write!(f, ": no table states it, since {why}"),
            SizeReason::Walker { saving, walker } => write!(
                f,
                "; the tables of its set save {saving} B, no more than the walker's {walker} B"
            ),
        }
    }
}

/// What the model reads of a set: each codec's shape, the codecs each holds,
/// the cold codecs it answers for and those the build keeps printed.
pub(crate) struct SetShapes<'a> {
    /// Each codec's shape, by its name.
    pub(crate) shapes: &'a BTreeMap<String, CodecShape>,
    /// The codecs of the set each codec holds, by the holder's name.
    pub(crate) held: &'a BTreeMap<String, BTreeSet<String>>,
    /// The codecs off the hot path the build does not keep printed.
    pub(crate) cold: &'a BTreeSet<String>,
    /// The codecs the build keeps printed (`--printed`), which state no layout.
    pub(crate) kept_printed: &'a BTreeSet<String>,
}

/// The model's answer for each cold codec of `set` under `model`, by name
/// (docs/adr/0203, D3).
pub(crate) fn choose(set: &SetShapes<'_>, model: &SizeModel) -> BTreeMap<String, CodecSize> {
    let mut stated: BTreeMap<String, bool> = BTreeMap::new();
    for codec in set.shapes.keys() {
        laid_out(codec, set, &mut stated, &mut BTreeSet::new());
    }
    let is_stated = |codec: &str| stated.get(codec).copied().unwrap_or(false);
    // Every cold codec a table states starts a table; one whose table, with the
    // rows it reaches of codecs that are no tables, is no smaller in a type
    // leaves, which can only add rows to the tables that hold it, until none
    // leaves.
    let mut tables: BTreeSet<&str> = set
        .cold
        .iter()
        .map(String::as_str)
        .filter(|&codec| is_stated(codec))
        .collect();
    loop {
        let larger: Vec<&str> = tables
            .iter()
            .copied()
            .filter(|codec| !smaller(&figures(codec, set, &tables, model)))
            .collect();
        if larger.is_empty() {
            break;
        }
        for codec in larger {
            tables.remove(codec);
        }
    }
    let saving: u64 = tables
        .iter()
        .map(|codec| saving_of(&figures(codec, set, &tables, model)))
        .sum();
    let walker_paid = saving > model.walker;
    set.cold
        .iter()
        .map(|codec| {
            let size = if !is_stated(codec.as_str()) {
                CodecSize {
                    codec: codec.clone(),
                    table: false,
                    types: Vec::new(),
                    reason: SizeReason::NoTable {
                        why: why_no_table(codec, set, &stated),
                    },
                }
            } else {
                let types = figures(codec, set, &tables, model);
                let (table, reason) = if !tables.contains(codec.as_str()) {
                    let ty = types
                        .iter()
                        .find(|ty| ty.table >= ty.printed)
                        .map_or(CodecType::Owned, |ty| ty.ty);
                    (false, SizeReason::Larger { ty })
                } else if walker_paid {
                    (
                        true,
                        SizeReason::Smaller {
                            saving: saving_of(&types),
                        },
                    )
                } else {
                    (
                        false,
                        SizeReason::Walker {
                            saving,
                            walker: model.walker,
                        },
                    )
                };
                CodecSize {
                    codec: codec.clone(),
                    table,
                    types,
                    reason,
                }
            };
            (codec.clone(), size)
        })
        .collect()
}

/// Whether a table states `codec` in this build: the build does not keep it
/// printed, a table states its own forms, and every codec it holds is stated
/// too. A codec that holds itself, through any codecs, is none: its table's
/// depth would have no end. Each answer is kept in `stated`.
fn laid_out(
    codec: &str,
    set: &SetShapes<'_>,
    stated: &mut BTreeMap<String, bool>,
    visiting: &mut BTreeSet<String>,
) -> bool {
    if let Some(known) = stated.get(codec) {
        return *known;
    }
    if !visiting.insert(codec.to_string()) {
        return false;
    }
    let own = !set.kept_printed.contains(codec)
        && set
            .shapes
            .get(codec)
            .is_some_and(|shape| shape.refused.is_none());
    let mut held_stated = true;
    if let Some(held) = set.held.get(codec) {
        for child in held {
            // Each is asked, so each is answered once.
            if !laid_out(child, set, stated, visiting) {
                held_stated = false;
            }
        }
    }
    visiting.remove(codec);
    let answer = own && held_stated;
    stated.insert(codec.to_string(), answer);
    answer
}

/// Why no table states `codec`, as a clause.
fn why_no_table(codec: &str, set: &SetShapes<'_>, stated: &BTreeMap<String, bool>) -> String {
    if let Some(why) = set
        .shapes
        .get(codec)
        .and_then(|shape| shape.refused.as_deref())
    {
        return why.to_string();
    }
    if set.kept_printed.contains(codec) {
        return "the build keeps it printed".to_string();
    }
    let unstated = set.held.get(codec).and_then(|held| {
        held.iter()
            .find(|child| !stated.get(child.as_str()).copied().unwrap_or(false))
    });
    match unstated {
        Some(child) => format!("it holds `{child}`, whose value states no layout in this build"),
        None => "it holds itself through the codecs it holds".to_string(),
    }
}

/// Each type of `codec`'s bytes in each form, the tables of the set being
/// `tables`: its table counted with the data of every codec it reaches that
/// is no table of its own.
fn figures(
    codec: &str,
    set: &SetShapes<'_>,
    tables: &BTreeSet<&str>,
    model: &SizeModel,
) -> Vec<TypeBytes> {
    let Some(shape) = set.shapes.get(codec) else {
        return Vec::new();
    };
    let reached: u64 = reached_untabled(codec, set, tables)
        .iter()
        .filter_map(|held| set.shapes.get(held.as_str()))
        .map(|held| model.table_data(held))
        .sum();
    shape
        .types()
        .map(|ty| TypeBytes {
            ty,
            table: model.table_bytes(shape, ty) + reached,
            printed: model.printed_bytes(shape, ty),
        })
        .collect()
}

/// The codecs `codec` holds, transitively, that are no tables of their own:
/// a table reads each by its table, which the image then holds for it.
fn reached_untabled(codec: &str, set: &SetShapes<'_>, tables: &BTreeSet<&str>) -> BTreeSet<String> {
    let mut reached = BTreeSet::new();
    let mut pending: Vec<&str> = set
        .held
        .get(codec)
        .into_iter()
        .flatten()
        .map(String::as_str)
        .collect();
    while let Some(held) = pending.pop() {
        if held == codec || tables.contains(held) || !reached.insert(held.to_string()) {
            continue;
        }
        pending.extend(set.held.get(held).into_iter().flatten().map(String::as_str));
    }
    reached
}

/// Whether a codec of `types` is smaller as a table in each of them.
fn smaller(types: &[TypeBytes]) -> bool {
    !types.is_empty() && types.iter().all(|ty| ty.table < ty.printed)
}

/// What a codec of `types` saves as a table.
fn saving_of(types: &[TypeBytes]) -> u64 {
    types
        .iter()
        .map(|ty| ty.printed.saturating_sub(ty.table))
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A model whose terms each test reads apart.
    const TERMS: SizeModel = SizeModel {
        row: 10,
        table: 5,
        arm: 3,
        entry_call: 1,
        body: 7,
        field_read: 2,
        field_write: 4,
        gate: 1,
        held: 6,
        arm_dispatch: 2,
        walker: 0,
    };

    /// A model under which a table of a byte a row is smaller than its printed
    /// body in every type, its walker costing `walker`.
    const fn cheap(walker: u64) -> SizeModel {
        SizeModel {
            row: 1,
            table: 0,
            arm: 0,
            entry_call: 0,
            body: 10,
            field_read: 5,
            field_write: 5,
            gate: 0,
            held: 0,
            arm_dispatch: 0,
            walker,
        }
    }

    /// A shape of `fields` fields, `gated` of them gated and `held` of them
    /// holding a codec, with no variant and no view of its own.
    fn shape(fields: u64, gated: u64, held: u64) -> CodecShape {
        CodecShape {
            fields,
            gated,
            held,
            ..CodecShape::default()
        }
    }

    /// A codec of a set: its name, its shape and the names of the codecs it
    /// holds.
    type Member<'a> = (&'a str, CodecShape, &'a [&'a str]);

    /// The answer for the set of `codecs`, of which `cold` are cold and `kept`
    /// kept printed, under `model`.
    fn answer(
        codecs: &[Member<'_>],
        cold: &[&str],
        kept: &[&str],
        model: &SizeModel,
    ) -> BTreeMap<String, CodecSize> {
        let shapes: BTreeMap<String, CodecShape> = codecs
            .iter()
            .map(|(name, shape, _)| (name.to_string(), shape.clone()))
            .collect();
        let held: BTreeMap<String, BTreeSet<String>> = codecs
            .iter()
            .filter(|(_, _, held)| !held.is_empty())
            .map(|(name, _, held)| {
                (
                    name.to_string(),
                    held.iter().map(|h| h.to_string()).collect(),
                )
            })
            .collect();
        let cold: BTreeSet<String> = cold.iter().map(|c| c.to_string()).collect();
        let kept_printed: BTreeSet<String> = kept.iter().map(|c| c.to_string()).collect();
        choose(
            &SetShapes {
                shapes: &shapes,
                held: &held,
                cold: &cold,
                kept_printed: &kept_printed,
            },
            model,
        )
    }

    #[test]
    fn each_types_bytes_are_the_sum_of_the_models_terms() {
        let s = shape(4, 2, 1);
        // A header and a row a field; each method one call.
        assert_eq!(TERMS.table_data(&s), 5 + 10 * 4);
        assert_eq!(TERMS.table_bytes(&s, CodecType::Owned), 45 + 3);
        assert_eq!(TERMS.table_bytes(&s, CodecType::Parts), 45 + 1);
        // The frame of a body with two gates and a held codec, then each
        // field: the owned value is read and written, the parts written.
        let frame = 7 + 2 + 6;
        assert_eq!(
            TERMS.printed_bytes(&s, CodecType::Owned),
            (frame + 2 * 4) + (frame + 4 * 4)
        );
        assert_eq!(TERMS.printed_bytes(&s, CodecType::Parts), frame + 4 * 4);
        // A variant is a row of its own and its arms rows of theirs, and each
        // printed body dispatches to each arm.
        let v = CodecShape {
            variant: true,
            arms: 3,
            ..shape(2, 0, 0)
        };
        assert_eq!(TERMS.table_data(&v), 5 + 10 * 3 + 3 * 3);
        assert_eq!(TERMS.printed_bytes(&v, CodecType::Parts), 7 + 2 * 3 + 4 * 2);
    }

    #[test]
    fn a_codec_has_a_view_type_only_where_it_is_generated_with_one_of_its_own() {
        let plain = shape(1, 0, 0);
        assert_eq!(
            plain.types().collect::<Vec<_>>(),
            [CodecType::Owned, CodecType::Parts]
        );
        let viewed = CodecShape {
            own_view: true,
            ..plain
        };
        assert_eq!(
            viewed.types().collect::<Vec<_>>(),
            [CodecType::Owned, CodecType::View, CodecType::Parts]
        );
    }

    #[test]
    fn a_codec_whose_table_is_larger_in_one_type_is_printed() {
        // Owned: 48 B as a table against 54 B printed; parts: 46 B against 31 B.
        let sizes = answer(&[("c", shape(4, 2, 1), &[])], &["c"], &[], &TERMS);
        let c = &sizes["c"];
        assert!(!c.table, "{c}");
        assert_eq!(
            c.reason,
            SizeReason::Larger {
                ty: CodecType::Parts
            }
        );
        assert_eq!(
            c.types,
            [
                TypeBytes {
                    ty: CodecType::Owned,
                    table: 48,
                    printed: 54
                },
                TypeBytes {
                    ty: CodecType::Parts,
                    table: 46,
                    printed: 31
                },
            ]
        );
    }

    #[test]
    fn a_codec_smaller_in_every_type_is_a_table_where_the_set_pays_the_walker() {
        // Owned: 4 B as a table against 60 B printed; parts: 4 B against 30 B.
        // It saves 82 B.
        let codecs: [Member<'_>; 1] = [("c", shape(4, 0, 0), &[])];
        let paid = answer(&codecs, &["c"], &[], &cheap(81));
        assert!(paid["c"].table, "{}", paid["c"]);
        assert_eq!(paid["c"].reason, SizeReason::Smaller { saving: 82 });
        let unpaid = answer(&codecs, &["c"], &[], &cheap(82));
        assert!(!unpaid["c"].table, "{}", unpaid["c"]);
        assert_eq!(
            unpaid["c"].reason,
            SizeReason::Walker {
                saving: 82,
                walker: 82
            }
        );
    }

    #[test]
    fn a_table_is_counted_with_the_rows_of_the_codecs_it_reaches_that_are_no_tables() {
        // The child is hot, so not cold: its rows are the parent's table's.
        let codecs: [Member<'_>; 3] = [
            ("parent", shape(4, 0, 1), &["child"]),
            ("child", shape(2, 0, 0), &["leaf"]),
            ("leaf", shape(3, 0, 0), &[]),
        ];
        let sizes = answer(&codecs, &["parent", "leaf"], &[], &cheap(0));
        // The leaf is a table of its own, so the parent reaches the child
        // alone.
        assert!(sizes["leaf"].table, "{}", sizes["leaf"]);
        for ty in &sizes["parent"].types {
            assert_eq!(ty.table, 4 + 2, "{ty:?}");
        }
        assert!(!sizes.contains_key("child"));
        // A leaf that is no table of its own is reached through the child.
        let sizes = answer(&codecs, &["parent"], &[], &cheap(0));
        for ty in &sizes["parent"].types {
            assert_eq!(ty.table, 4 + 2 + 3, "{ty:?}");
        }
    }

    #[test]
    fn a_table_whose_reach_is_larger_than_what_it_saves_is_printed() {
        // Alone the parent's table is 1 B against 30 B printed in its owned
        // type; the hot child it reaches adds 40 B of rows.
        let codecs: [Member<'_>; 2] = [
            ("parent", shape(1, 0, 1), &["child"]),
            ("child", shape(40, 0, 0), &[]),
        ];
        let sizes = answer(&codecs, &["parent"], &[], &cheap(0));
        assert!(!sizes["parent"].table, "{}", sizes["parent"]);
        assert_eq!(
            sizes["parent"].reason,
            SizeReason::Larger {
                ty: CodecType::Owned
            }
        );
    }

    #[test]
    fn a_codec_that_holds_one_no_table_states_is_printed_and_says_which() {
        let codecs: [Member<'_>; 2] = [
            ("parent", shape(4, 0, 1), &["kept"]),
            ("kept", shape(1, 0, 0), &[]),
        ];
        let sizes = answer(&codecs, &["parent"], &["kept"], &cheap(0));
        let parent = &sizes["parent"];
        assert!(!parent.table && parent.types.is_empty(), "{parent}");
        assert_eq!(
            parent.reason,
            SizeReason::NoTable {
                why: "it holds `kept`, whose value states no layout in this build".to_string()
            }
        );
        // A codec whose own forms no table states says the generator's reason.
        let refused = CodecShape {
            refused: Some("its encoding is CBOR".to_string()),
            ..shape(1, 0, 0)
        };
        let sizes = answer(&[("cbor", refused, &[])], &["cbor"], &[], &cheap(0));
        assert_eq!(
            sizes["cbor"].to_string(),
            "printed: no table states it, since its encoding is CBOR"
        );
    }

    #[test]
    fn a_codec_that_holds_itself_is_no_table() {
        let codecs: [Member<'_>; 2] =
            [("a", shape(4, 0, 1), &["b"]), ("b", shape(4, 0, 1), &["a"])];
        let sizes = answer(&codecs, &["a", "b"], &[], &cheap(0));
        for codec in ["a", "b"] {
            assert!(
                matches!(sizes[codec].reason, SizeReason::NoTable { .. }),
                "{}",
                sizes[codec]
            );
        }
    }

    #[test]
    fn the_stated_model_prints_a_small_cold_codec_and_says_by_how_much() {
        // Owned: 64 + 4 * 136 + 3 * 12 = 644 B as a table, against
        // (24 + 4 * 16) + (24 + 4 * 20) = 192 B printed.
        let sizes = answer(
            &[("c", shape(4, 0, 0), &[])],
            &["c"],
            &[],
            &SizeModel::default(),
        );
        assert_eq!(
            sizes["c"].to_string(),
            "printed: owned 644 B as a table, 192 B printed; parts 620 B as a table, \
             104 B printed; its owned table is no smaller than its printed body"
        );
    }
}
