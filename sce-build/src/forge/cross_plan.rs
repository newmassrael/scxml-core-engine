// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The crossing read of a variant's arm a build leaves out, as data
//! (docs/adr/0072, amendment of 2026-12-15).
//!
//! A build without an arm's feature crosses the arm where its document says so
//! (`unbuilt="cross"`): the decode reads past the arm's body by its framing
//! alone and hands over the tag and the body's bytes. This module prints that
//! read from the same codec model the full read is printed from, so there is no
//! second grammar of a frame: [`program`] gives the routines of every codec
//! the crossing of some arms reaches, as the words each runtime's one
//! interpreter reads (`sce_forge_runtime::cross` in Rust; the C, C++ and Swift
//! runtimes hold the same interpreter), and [`least_frame`] gives the frame a
//! crossed default arm holds in a value made by default.
//!
//! A routine keeps the numbers the frame's end depends on (a carrier a gate, a
//! length, a tag or the end of a chain reads, a length, a count, an input a
//! codec hands one it holds) and skips every other value by its width. It
//! judges nothing a build that reads the arm judges beside: bounds, fixed
//! values, enums, texts, admissions and depths. For every frame such a build
//! accepts, the crossing consumes the same bytes.
//!
//! The words are the runtime's: see the table in
//! `backends/rust/forge-runtime/src/cross.rs`, which the operation numbers below
//! name one for one.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::forge::bit_layout::BitSpan;
use crate::forge::codec_constraints::flag_bits;
use crate::forge::codec_size::{SizedCodec, SizedImport};
use crate::forge::model::{
    BitSize, CodecEncoding, CodecField, CodecVariant, CountRef, Endian, FlagDef, ForgeImport,
    PresentIfPredicate, PresentIfScope, TlvEntryFlagBind, TlvTerminateStrategy, VariantArm,
};

/// The slots a routine reads into, its inputs first: the runtime's `SLOTS`.
pub const SLOTS: usize = 16;

pub(crate) const NONE: u64 = 0xFF;

pub(crate) const END: u64 = 0;
pub(crate) const TAKE: u64 = 1;
pub(crate) const PICK: u64 = 2;
pub(crate) const WORD: u64 = 3;
pub(crate) const ZINT: u64 = 4;
pub(crate) const QUIC: u64 = 5;
pub(crate) const SKIP: u64 = 6;
pub(crate) const REST: u64 = 7;
pub(crate) const CALL: u64 = 8;
pub(crate) const LIST: u64 = 9;
pub(crate) const CHAIN: u64 = 10;
pub(crate) const VARIANT: u64 = 11;

pub(crate) const INPUT_BITS: u64 = 0;
pub(crate) const INPUT_CONSTANT: u64 = 1;
pub(crate) const INPUT_FOLLOWS: u64 = 2;

/// Why a codec cannot be crossed: the codec, and the clause that follows "it
/// cannot be crossed: ".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Uncrossable {
    /// The codec's name.
    pub codec: String,
    /// Why.
    pub why: String,
}

impl fmt::Display for Uncrossable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "codec `{}` cannot be crossed by a build that leaves it out: {}",
            self.codec, self.why
        )
    }
}

fn refused(node: &SizedCodec, why: impl Into<String>) -> Uncrossable {
    Uncrossable {
        codec: node.model.name.clone(),
        why: why.into(),
    }
}

/// The routines of every codec some crossings reach, one per codec, shared.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Program {
    /// The words, every routine's in turn.
    pub words: Vec<u64>,
    routines: BTreeMap<String, usize>,
}

impl Program {
    /// Where the routine of the codec named `codec` starts.
    pub fn routine(&self, codec: &str) -> Option<usize> {
        self.routines.get(codec).copied()
    }

    /// The program of `words`, each routine of `routines` a codec's name and
    /// where its routine starts: a program written by hand, for a test of what
    /// reads one.
    #[cfg(test)]
    pub(crate) fn of_words(words: Vec<u64>, routines: &[(&str, usize)]) -> Self {
        Self {
            words,
            routines: routines
                .iter()
                .map(|(codec, at)| ((*codec).to_string(), *at))
                .collect(),
        }
    }

    /// Each codec's name and where its routine starts.
    pub fn routines(&self) -> impl Iterator<Item = (&str, usize)> + '_ {
        self.routines
            .iter()
            .map(|(codec, at)| (codec.as_str(), *at))
    }
}

/// The program that crosses each of `bodies`, the codecs of the arms a document
/// crosses, and every codec it reaches.
///
/// Each body must be a frame of its own: a codec that takes inputs from the
/// codec that holds it, flags or a tag, cannot be crossed where it is held as
/// bytes, and its caller refuses it before asking for its program.
pub fn program(bodies: &[&SizedCodec]) -> Result<Program, Uncrossable> {
    let mut demands = BTreeMap::new();
    for body in bodies {
        if !body.model.flag_inputs.is_empty() || takes_its_tag(body) {
            return Err(refused(
                body,
                "it takes inputs from the codec that holds it, which a body held as bytes does not say",
            ));
        }
        demand(body, &mut demands)?;
    }
    let mut printer = Printer {
        program: Program::default(),
        demands,
    };
    for body in bodies {
        printer.routine(body)?;
    }
    Ok(printer.program)
}

/// Whether the codec's variant takes its tag from the codec that holds it.
fn takes_its_tag(node: &SizedCodec) -> bool {
    node.model
        .variant
        .as_ref()
        .is_some_and(|v| v.tag_field.is_none() && v.peek_byte.is_none())
}

/// The mask of `width` bits.
fn mask(width: u32) -> u64 {
    flag_bits(0, width)
}

/// The codec the alias names among the node's imports.
fn codec_of<'s>(node: &'s SizedCodec, alias: &str) -> Result<&'s SizedCodec, Uncrossable> {
    match node.imports.get(alias) {
        Some(SizedImport::Codec(codec)) => Ok(codec),
        _ => Err(refused(
            node,
            format!("its import `{alias}` names no codec this build reads"),
        )),
    }
}

/// The node's declaration of the import `alias`.
fn declared<'s>(node: &'s SizedCodec, alias: &str) -> Option<&'s ForgeImport> {
    node.declared.iter().find(|i| i.alias == alias)
}

/// The field of `node` that declares the flag `flag`, and the flag.
fn carrier_of<'s>(node: &'s SizedCodec, flag: &str) -> Option<(&'s CodecField, &'s FlagDef)> {
    node.model
        .fields
        .iter()
        .find_map(|f| f.flags.iter().find(|d| d.name == flag).map(|d| (f, d)))
}

/// The carrier a name of a number refers to: `carrier.flag` or a field.
fn carrier_name(name: &str) -> &str {
    name.split_once('.')
        .map_or(name, |(carrier, _)| carrier.trim())
}

/// The arms a variant holds, the catch-all last.
fn arms_of(variant: &crate::forge::model::CodecVariant) -> impl Iterator<Item = &VariantArm> {
    variant.arms.iter().chain(variant.default_arm.iter())
}

/// The aliases of the codecs a read of `node` reads: each embedded body not
/// held within a length, each list's and chain's entry, each arm.
fn reached(node: &SizedCodec) -> Vec<&str> {
    let mut out = Vec::new();
    for f in &node.model.fields {
        match f.bit_size {
            BitSize::Embed if f.embed_length_from.is_none() => {
                out.extend(f.embed_body_alias.as_deref());
            }
            BitSize::Repeat { .. } => out.extend(f.repeat_body_alias.as_deref()),
            BitSize::TlvChain { .. } => out.extend(f.tlv_chain_body_alias.as_deref()),
            _ => {}
        }
    }
    if let Some(v) = &node.model.variant {
        out.extend(arms_of(v).map(|a| a.body_alias.as_str()));
    }
    out
}

/// The fields of each codec reached that a chain reads off its entries: the
/// carrier of its end flag and its identifier.
fn demand(
    node: &SizedCodec,
    demands: &mut BTreeMap<String, BTreeSet<String>>,
) -> Result<(), Uncrossable> {
    for f in &node.model.fields {
        if let BitSize::TlvChain {
            terminate_on,
            entry_id,
            ..
        } = &f.bit_size
        {
            let alias = f.tlv_chain_body_alias.as_deref().unwrap_or_default();
            let entry = codec_of(node, alias)?;
            let wanted = demands.entry(entry.model.name.clone()).or_default();
            if let TlvTerminateStrategy::EntryFlag { flag_name } = terminate_on {
                let (carrier, _) = carrier_of(entry, flag_name).ok_or_else(|| {
                    refused(
                        entry,
                        format!("no field declares the flag `{flag_name}` its chain ends by"),
                    )
                })?;
                wanted.insert(carrier.id.clone());
            }
            if let Some(id) = entry_id {
                wanted.insert(id.carrier.clone().unwrap_or_else(|| id.name.clone()));
            }
        }
    }
    for alias in reached(node) {
        demand(codec_of(node, alias)?, demands)?;
    }
    Ok(())
}

/// Where a routine keeps each number it keeps.
struct Layout {
    /// Each kept field's slot.
    fields: BTreeMap<String, u8>,
    /// Each input's slot and width, the caller's tag among them as `None`.
    inputs: Vec<(Option<String>, u32)>,
    /// The slot set when an entry of the chain has the identifier.
    watches: BTreeMap<(String, u64), u8>,
}

impl Layout {
    fn of(node: &SizedCodec, demanded: Option<&BTreeSet<String>>) -> Result<Self, Uncrossable> {
        let model = &node.model;
        let mut inputs: Vec<(Option<String>, u32)> = model
            .flag_inputs
            .iter()
            .map(|i| (Some(i.name.clone()), i.width))
            .collect();
        if takes_its_tag(node) {
            inputs.push((None, 64));
        }
        let mut wanted: BTreeSet<String> = demanded.cloned().unwrap_or_default();
        let mut watched: BTreeSet<(String, u64)> = BTreeSet::new();
        for f in &model.fields {
            for p in f.present_if.iter().flat_map(PresentIfPredicate::atoms) {
                match p.scope {
                    PresentIfScope::Local => {
                        wanted.insert(p.field_id.clone());
                    }
                    PresentIfScope::Chain => {
                        watched.insert((p.field_id.clone(), p.entry_id.unwrap_or(0)));
                    }
                    PresentIfScope::Input => {}
                }
            }
            match &f.bit_size {
                BitSize::LengthRef { length_field } => {
                    wanted.insert(carrier_name(length_field).to_string());
                }
                BitSize::Repeat {
                    count_ref: CountRef::LengthField(name),
                } => {
                    wanted.insert(carrier_name(name).to_string());
                }
                _ => {}
            }
            if let Some(from) = &f.embed_length_from {
                wanted.insert(carrier_name(from).to_string());
            }
        }
        if let Some(v) = &model.variant {
            if v.peek_byte.is_none() {
                wanted.extend(v.tag_field.clone());
            }
        }
        for import in &node.declared {
            for bind in &import.flag_binds {
                if let crate::forge::model::FlagBindSource::Carrier { carrier, .. } = &bind.source {
                    wanted.insert(carrier.clone());
                }
            }
            if let Some(dispatch) = &import.embed_dispatch {
                wanted.insert(carrier_name(&dispatch.flag_source).to_string());
            }
        }
        let mut next = inputs.len();
        let mut fields = BTreeMap::new();
        for f in &model.fields {
            if !wanted.contains(&f.id) {
                continue;
            }
            let number = match f.bit_size {
                BitSize::Fixed { bits } => bits <= 64,
                BitSize::Vle { .. } | BitSize::QuicVarint { .. } => true,
                _ => false,
            };
            if !number {
                return Err(refused(
                    node,
                    format!(
                        "the field `{}` its framing reads is no number of 64 bits at most",
                        f.id
                    ),
                ));
            }
            fields.insert(f.id.clone(), next as u8);
            next += 1;
        }
        let mut watches = BTreeMap::new();
        for w in watched {
            watches.insert(w, next as u8);
            next += 1;
        }
        if next > SLOTS {
            return Err(refused(
                node,
                format!("its framing reads {next} numbers, past the {SLOTS} a routine keeps"),
            ));
        }
        Ok(Self {
            fields,
            inputs,
            watches,
        })
    }

    /// The slot, shift and mask of the number `name` names: a kept field, a
    /// flag of one, or an input.
    fn bits(&self, node: &SizedCodec, name: &str) -> Result<(u8, u8, u64), Uncrossable> {
        let missing = || {
            refused(
                node,
                format!("its framing reads `{name}`, which it does not keep"),
            )
        };
        match name.split_once('.') {
            Some((carrier, flag)) => {
                let (carrier, flag) = (carrier.trim(), flag.trim());
                let slot = *self.fields.get(carrier).ok_or_else(missing)?;
                let def = node
                    .model
                    .fields
                    .iter()
                    .find(|f| f.id == carrier)
                    .and_then(|f| f.flags.iter().find(|d| d.name == flag))
                    .ok_or_else(missing)?;
                Ok((slot, def.bit as u8, mask(def.width)))
            }
            None => {
                if let Some(slot) = self.fields.get(name) {
                    return Ok((*slot, 0, u64::MAX));
                }
                let at = self
                    .inputs
                    .iter()
                    .position(|(input, _)| input.as_deref() == Some(name))
                    .ok_or_else(missing)?;
                Ok((at as u8, 0, mask(self.inputs[at].1)))
            }
        }
    }

    /// The slot of the caller's tag.
    fn caller_tag(&self) -> Option<u8> {
        self.inputs
            .iter()
            .position(|(i, _)| i.is_none())
            .map(|at| at as u8)
    }

    /// The clauses of the gate `pred` states: the slot, whether its bits are
    /// set, and their mask. A program tests a disjunction of clauses; a gate
    /// of another formula (docs/adr/0100 §1.3) is not crossed.
    fn clauses(
        &self,
        node: &SizedCodec,
        pred: Option<&PresentIfPredicate>,
    ) -> Result<Vec<(u8, bool, u64)>, Uncrossable> {
        let mut out = Vec::new();
        let clauses = match pred {
            None => Vec::new(),
            Some(gate) => gate.clauses().ok_or_else(|| {
                refused(
                    node,
                    "its gate is a formula that is no disjunction of clauses",
                )
            })?,
        };
        for p in clauses {
            let set = !p.negate;
            match p.scope {
                PresentIfScope::Local => {
                    let (slot, shift, m) =
                        self.bits(node, &format!("{}.{}", p.field_id, p.flag_name))?;
                    out.push((slot, set, m << shift));
                }
                PresentIfScope::Input => {
                    let (slot, _, m) = self.bits(node, &p.flag_name)?;
                    out.push((slot, set, m));
                }
                PresentIfScope::Chain => {
                    let key = (p.field_id.clone(), p.entry_id.unwrap_or(0));
                    let slot = *self.watches.get(&key).ok_or_else(|| {
                        refused(
                            node,
                            format!(
                                "its gate reads the chain `{}`, which it does not watch",
                                p.field_id
                            ),
                        )
                    })?;
                    out.push((slot, set, 1));
                }
            }
        }
        Ok(out)
    }
}

/// One instruction: its operation, its gate, the bytes of its first word
/// from the third up, and its operands.
fn instruction(op: u64, gate: &[(u8, bool, u64)], bytes: &[u64], operands: &[u64]) -> Vec<u64> {
    let mut w = op | ((gate.len() as u64) << 8);
    for (k, b) in bytes.iter().enumerate() {
        w |= (b & 0xFF) << (16 + 8 * k);
    }
    let mut out = vec![w];
    for (slot, set, m) in gate {
        out.push(u64::from(*slot) | (u64::from(*set) << 8));
        out.push(*m);
    }
    out.extend_from_slice(operands);
    out
}

/// The word that names bits of a slot.
fn slot_word(slot: u8, shift: u8) -> u64 {
    u64::from(slot) | (u64::from(shift) << 8)
}

fn order(endian: Endian) -> u64 {
    match endian {
        Endian::Little => 1,
        Endian::Big | Endian::Native => 0,
    }
}

struct Printer {
    program: Program,
    demands: BTreeMap<String, BTreeSet<String>>,
}

impl Printer {
    /// The routine of `node`, printed where it is not already.
    fn routine(&mut self, node: &SizedCodec) -> Result<usize, Uncrossable> {
        if let Some(at) = self.program.routine(&node.model.name) {
            return Ok(at);
        }
        let model = &node.model;
        if model.encoding != CodecEncoding::Positional {
            return Err(refused(
                node,
                "it is not laid out by position, and finds its end by a grammar of its own",
            ));
        }
        let mut callees = BTreeMap::new();
        for alias in reached(node) {
            let callee = codec_of(node, alias)?;
            let at = self.routine(callee)?;
            callees.insert(alias.to_string(), (at, callee));
        }
        let layout = Layout::of(node, self.demands.get(&model.name))?;
        let mut code = Vec::new();
        if model.positional_layout_is_valid() {
            let head = u64::from(model.min_frame_bytes());
            if head > 0 {
                code.extend(instruction(TAKE, &[], &[], &[head]));
            }
            for f in &model.fields {
                let (Some(slot), Some(span)) = (
                    layout.fields.get(&f.id),
                    BitSpan::of(f, model.default_endian),
                ) else {
                    continue;
                };
                if span.bytes > 8 {
                    return Err(refused(
                        node,
                        format!("its field `{}` is a number of more than 8 bytes", f.id),
                    ));
                }
                code.extend(instruction(
                    PICK,
                    &[],
                    &[
                        u64::from(*slot),
                        order(span.endian),
                        u64::from(span.bytes),
                        u64::from(span.shift),
                    ],
                    &[u64::from(span.byte), span.mask()],
                ));
            }
            for f in &model.fields {
                match &f.bit_size {
                    BitSize::Tail => code.extend(instruction(REST, &[], &[], &[])),
                    BitSize::LengthRef { length_field } => {
                        let (slot, shift, m) = layout.bits(node, length_field)?;
                        code.extend(instruction(
                            SKIP,
                            &[],
                            &[u64::from(slot), u64::from(shift)],
                            &[m, i64::from(f.length_arith.unwrap_or(0)) as u64],
                        ));
                    }
                    _ => {}
                }
            }
        } else {
            for f in &model.fields {
                if f.dma_burst_align.is_some() {
                    return Err(refused(
                        node,
                        format!(
                            "its field `{}` is aligned by padding a stream does not state",
                            f.id
                        ),
                    ));
                }
                let gate = layout.clauses(node, f.present_if.as_ref())?;
                let kept = layout.fields.get(&f.id).map_or(NONE, |s| u64::from(*s));
                match &f.bit_size {
                    BitSize::Fixed { bits } => {
                        let bytes = u64::from(bits.div_ceil(8));
                        if kept == NONE {
                            code.extend(instruction(TAKE, &gate, &[], &[bytes]));
                        } else {
                            code.extend(instruction(
                                WORD,
                                &gate,
                                &[kept, order(f.effective_endian(model.default_endian)), bytes],
                                &[],
                            ));
                        }
                    }
                    BitSize::Vle { .. } => code.extend(instruction(ZINT, &gate, &[kept], &[])),
                    BitSize::QuicVarint { .. } => {
                        code.extend(instruction(QUIC, &gate, &[kept], &[]))
                    }
                    BitSize::Tail => code.extend(instruction(REST, &gate, &[], &[])),
                    BitSize::LengthRef { length_field } => {
                        let (slot, shift, m) = layout.bits(node, length_field)?;
                        code.extend(instruction(
                            SKIP,
                            &gate,
                            &[u64::from(slot), u64::from(shift)],
                            &[m, i64::from(f.length_arith.unwrap_or(0)) as u64],
                        ));
                    }
                    BitSize::Embed => match &f.embed_length_from {
                        Some(from) => {
                            let (slot, shift, m) = layout.bits(node, from)?;
                            code.extend(instruction(
                                SKIP,
                                &gate,
                                &[u64::from(slot), u64::from(shift)],
                                &[m, 0],
                            ));
                        }
                        None => {
                            let alias = f.embed_body_alias.as_deref().unwrap_or_default();
                            let (at, callee) = callees[alias];
                            let inputs = self.inputs(node, &layout, alias, callee, &[])?;
                            let mut operands = vec![at as u64];
                            operands.extend(&inputs);
                            code.extend(instruction(
                                CALL,
                                &gate,
                                &[(inputs.len() / 2) as u64],
                                &operands,
                            ));
                        }
                    },
                    BitSize::Repeat { count_ref } => {
                        let alias = f.repeat_body_alias.as_deref().unwrap_or_default();
                        let (at, callee) = callees[alias];
                        let inputs = self.inputs(node, &layout, alias, callee, &[])?;
                        let (counted, slot, shift, m) = match count_ref {
                            CountRef::LengthField(name) => {
                                let (slot, shift, m) = layout.bits(node, name)?;
                                (1, slot, shift, m)
                            }
                            CountRef::UntilEof => (0, 0, 0, 0),
                            // docs/adr/0100 §5.1: where such a list ends is
                            // decided by its element's arms, which no word of
                            // the crossing reads.
                            CountRef::UntilUnmatched => {
                                return Err(refused(
                                    node,
                                    format!(
                                        "its list '{}' ends before a byte its element names no \
                                         arm for, which the crossing does not read",
                                        f.id
                                    ),
                                ));
                            }
                        };
                        let mut operands = vec![at as u64, m];
                        operands.extend(&inputs);
                        code.extend(instruction(
                            LIST,
                            &gate,
                            &[
                                (inputs.len() / 2) as u64,
                                counted,
                                u64::from(slot),
                                u64::from(shift),
                            ],
                            &operands,
                        ));
                    }
                    BitSize::TlvChain {
                        terminate_on,
                        entry_id,
                        entry_binds,
                        ..
                    } => {
                        let alias = f.tlv_chain_body_alias.as_deref().unwrap_or_default();
                        let (at, entry) = callees[alias];
                        let entry_layout = Layout::of(entry, self.demands.get(&entry.model.name))?;
                        let inputs = self.inputs(node, &layout, alias, entry, entry_binds)?;
                        let (by_flag, end) = match terminate_on {
                            TlvTerminateStrategy::ExhaustOrDepth => (0, (0, 0, 0)),
                            TlvTerminateStrategy::EntryFlag { flag_name } => {
                                let (carrier, _) = carrier_of(entry, flag_name).ok_or_else(|| {
                                    refused(entry, format!("no field declares the flag `{flag_name}` its chain ends by"))
                                })?;
                                (
                                    1,
                                    entry_layout
                                        .bits(entry, &format!("{}.{flag_name}", carrier.id))?,
                                )
                            }
                        };
                        let id = match entry_id {
                            Some(id) => Some(match &id.carrier {
                                Some(carrier) => {
                                    entry_layout.bits(entry, &format!("{carrier}.{}", id.name))?
                                }
                                None => {
                                    let (slot, _, _) = entry_layout.bits(entry, &id.name)?;
                                    let field = entry.model.fields.iter().find(|x| x.id == id.name);
                                    let except = id.except.iter().fold(0u64, |acc, name| {
                                        field
                                            .and_then(|x| x.flags.iter().find(|d| &d.name == name))
                                            .map_or(acc, |d| acc | (mask(d.width) << d.bit))
                                    });
                                    (slot, 0, !except)
                                }
                            }),
                            None => None,
                        };
                        let watches: Vec<(u64, u8)> = layout
                            .watches
                            .iter()
                            .filter(|((chain, _), _)| chain == &f.id)
                            .map(|((_, value), slot)| (*value, *slot))
                            .collect();
                        let (id_word, id_mask) =
                            id.map_or((0, 0), |(s, sh, m)| (slot_word(s, sh), m));
                        let mut operands =
                            vec![at as u64, slot_word(end.0, end.1), end.2, id_word, id_mask];
                        for (value, slot) in &watches {
                            operands.push(*value);
                            operands.push(u64::from(*slot));
                        }
                        operands.extend(&inputs);
                        code.extend(instruction(
                            CHAIN,
                            &gate,
                            &[
                                (inputs.len() / 2) as u64,
                                by_flag,
                                watches.len() as u64,
                                u64::from(id.is_some()),
                            ],
                            &operands,
                        ));
                    }
                }
            }
        }
        if let Some(v) = &model.variant {
            let (peeked, tag_word, tag_mask) = match (&v.peek_byte, &v.tag_field) {
                (Some(peek), _) => {
                    let (shift, m) = v
                        .tag_flag
                        .as_deref()
                        .and_then(|name| peek.flags.iter().find(|d| d.name == name))
                        .map_or((0, 0xFF), |d| (d.bit as u8, mask(d.width)));
                    (1, slot_word(0, shift), m)
                }
                (None, Some(tag)) => {
                    let (slot, shift, m) = match &v.tag_flag {
                        Some(flag) => layout.bits(node, &format!("{tag}.{flag}"))?,
                        None => layout.bits(node, tag)?,
                    };
                    let field = model.fields.iter().find(|f| &f.id == tag);
                    let except = v.tag_except.iter().fold(0u64, |acc, name| {
                        field
                            .and_then(|f| f.flags.iter().find(|d| &d.name == name))
                            .map_or(acc, |d| acc | (mask(d.width) << d.bit))
                    });
                    (0, slot_word(slot, shift), m & !except)
                }
                (None, None) => {
                    let slot = layout.caller_tag().unwrap_or(0);
                    (0, slot_word(slot, 0), u64::MAX)
                }
            };
            let mut operands = vec![tag_word, tag_mask];
            for arm in &v.arms {
                let (at, callee) = callees[arm.body_alias.as_str()];
                let inputs = self.inputs(node, &layout, &arm.body_alias, callee, &[])?;
                operands.extend([arm.value, at as u64, (inputs.len() / 2) as u64]);
                operands.extend(&inputs);
            }
            if let Some(arm) = &v.default_arm {
                let (at, callee) = callees[arm.body_alias.as_str()];
                let inputs = self.inputs(node, &layout, &arm.body_alias, callee, &[])?;
                operands.extend([at as u64, (inputs.len() / 2) as u64]);
                operands.extend(&inputs);
            }
            if v.arms.len() > 255 {
                return Err(refused(node, "its variant has more than 255 arms"));
            }
            code.extend(instruction(
                VARIANT,
                &[],
                &[
                    peeked,
                    v.arms.len() as u64,
                    u64::from(v.default_arm.is_some()),
                ],
                &operands,
            ));
        }
        code.push(END);
        let at = self.program.words.len();
        self.program.words.extend(code);
        self.program.routines.insert(model.name.clone(), at);
        Ok(at)
    }

    /// The inputs `node` hands `callee`, which it imports as `alias`: each of the
    /// callee's flag inputs by the bind that names it, a chain's entry by its
    /// `follows`, and its tag by the dispatch of the import.
    fn inputs(
        &self,
        node: &SizedCodec,
        layout: &Layout,
        alias: &str,
        callee: &SizedCodec,
        follows: &[TlvEntryFlagBind],
    ) -> Result<Vec<u64>, Uncrossable> {
        let import = declared(node, alias);
        let mut out = Vec::new();
        for input in &callee.model.flag_inputs {
            let bind = import.and_then(|i| i.flag_binds.iter().find(|b| b.input == input.name));
            match bind.map(|b| &b.source) {
                Some(crate::forge::model::FlagBindSource::Carrier { carrier, flag }) => {
                    let (slot, shift, m) = layout.bits(node, &format!("{carrier}.{flag}"))?;
                    out.extend([INPUT_BITS | (slot_word(slot, shift) << 8), m]);
                }
                Some(crate::forge::model::FlagBindSource::Input { name }) => {
                    let (slot, shift, m) = layout.bits(node, name)?;
                    out.extend([INPUT_BITS | (slot_word(slot, shift) << 8), m]);
                }
                None => match follows.iter().find(|b| b.input == input.name) {
                    Some(b) => out.extend([INPUT_FOLLOWS, b.previous_entry_id]),
                    None => out.extend([INPUT_CONSTANT, 0]),
                },
            }
        }
        if takes_its_tag(callee) {
            let dispatch = import.and_then(|i| i.embed_dispatch.as_ref()).ok_or_else(|| {
                refused(node, format!("it reads `{alias}`, whose tag its caller gives, with no `<sce:variant-dispatch>`"))
            })?;
            let (slot, shift, m) = layout.bits(node, &dispatch.flag_source)?;
            out.extend([INPUT_BITS | (slot_word(slot, shift) << 8), m]);
        }
        Ok(out)
    }
}

/// The most bytes a body of an arm of `variant` that a build crosses holds in a
/// frame the build accepts: the largest received frame of each crossed arm's
/// codec among `codec`'s imports
/// ([`crate::forge::codec_size::Measure::RECEIVED`]); `None` where one has no
/// bound or does not resolve.
pub fn largest_crossed(codec: &SizedCodec, variant: &CodecVariant) -> Option<u64> {
    variant.crossed_arms().try_fold(0u64, |most, arm| {
        let SizedImport::Codec(body) = codec.imports.get(&arm.body_alias)? else {
            return None;
        };
        crate::forge::codec_size::largest_frame_bytes(
            body,
            crate::forge::codec_size::Measure::RECEIVED,
        )
        .ok()
        .map(|bytes| most.max(bytes))
    })
}

/// The frame of the least value of `body`, the codec of an arm a build crosses
/// and its variant's default arm: what that build's `Default` of the variant holds
/// as the arm's bytes, the bytes its encode writes (docs/adr/0072, amendment of
/// 2026-12-15).
///
/// Every number is the constant the document states of it (a flag's `value` or
/// `fixed`, a field's `fixed`) and zero elsewhere; each length and count is the
/// least the frame admits, each list and chain whose frame ends it is empty, a
/// chain that ends by a flag holds one least entry whose flag is clear, and each
/// variant holds the arm its own default holds. Where the parent's variant peeks,
/// `tag` names the number of the body's header the parent reads its tag from
/// ([`peeked_name`]), and the tag, which the frame holds there.
pub fn least_frame(body: &SizedCodec, tag: Option<(&str, u64)>) -> Result<Vec<u8>, Uncrossable> {
    let overrides: Vec<(String, u64)> = tag
        .into_iter()
        .map(|(name, value)| (name.to_string(), value))
        .collect();
    least(body, &[], &overrides).map(|(bytes, _)| bytes)
}

/// The name of the number of `body`'s first field that holds the bits `width`
/// from `bit` of its first byte, which a parent that peeks the byte reads its
/// tag from: `carrier.flag` where a flag of the field holds them, the field
/// where it is that one byte, and `None` where neither does.
pub fn peeked_name(body: &SizedCodec, bit: u32, width: u32) -> Option<String> {
    let first = body.model.fields.first()?;
    if first.byte_offset != 0 || first.present_if.is_some() {
        return None;
    }
    if let Some(flag) = first
        .flags
        .iter()
        .find(|d| d.bit == bit && d.width == width)
    {
        return Some(format!("{}.{}", first.id, flag.name));
    }
    (bit == 0 && width == 8 && matches!(first.bit_size, BitSize::Fixed { bits: 8 }))
        .then(|| first.id.clone())
}

/// The number each field of a least frame holds.
type Values = BTreeMap<String, u64>;

/// The least frame of `node` with `inputs` its inputs, its flags named in
/// `overrides` holding the given values; and the number each field holds.
fn least(
    node: &SizedCodec,
    inputs: &[u64],
    overrides: &[(String, u64)],
) -> Result<(Vec<u8>, Values), Uncrossable> {
    let model = &node.model;
    if model.encoding != CodecEncoding::Positional {
        return Err(refused(
            node,
            "it is not laid out by position, and finds its end by a grammar of its own",
        ));
    }
    let mut values: Values = BTreeMap::new();
    for f in &model.fields {
        let flags = f.flags.iter().fold(0u64, |acc, d| {
            acc | ((d.constant().unwrap_or(0) & mask(d.width)) << d.bit)
        });
        values.insert(f.id.clone(), f.fixed.unwrap_or(0) | flags);
    }
    for (name, value) in overrides {
        set_named(node, &mut values, name, *value)?;
    }
    let layout = Layout::of(node, None)?;
    let input = |name: &str| -> u64 {
        layout
            .inputs
            .iter()
            .position(|(i, _)| i.as_deref() == Some(name))
            .and_then(|at| inputs.get(at).copied())
            .unwrap_or(0)
    };
    // The arm the variant holds, and the tag it is written with.
    let arm = match &model.variant {
        Some(v) => {
            let chosen = match (&v.peek_byte, &v.tag_field) {
                (None, None) => {
                    let tag = layout
                        .caller_tag()
                        .and_then(|at| inputs.get(usize::from(at)).copied())
                        .unwrap_or(0);
                    v.arms
                        .iter()
                        .find(|a| a.value == tag)
                        .map(|a| (a, a.value))
                        .or_else(|| v.default_arm.as_ref().map(|a| (a, tag)))
                }
                _ => v
                    .arms
                    .iter()
                    .find(|a| a.is_default)
                    .or_else(|| v.arms.first())
                    .map(|a| (a, a.value))
                    .or_else(|| v.default_arm.as_ref().map(|a| (a, 0))),
            };
            let Some((arm, tag)) = chosen else {
                return Err(refused(
                    node,
                    "its variant has no arm a least frame can hold",
                ));
            };
            if v.peek_byte.is_none() {
                if let Some(field) = &v.tag_field {
                    match &v.tag_flag {
                        Some(flag) => {
                            set_named(node, &mut values, &format!("{field}.{flag}"), tag)?
                        }
                        None => {
                            let kept = values.get(field).copied().unwrap_or(0);
                            let carrier = model.fields.iter().find(|f| &f.id == field);
                            let except = v.tag_except.iter().fold(0u64, |acc, name| {
                                carrier
                                    .and_then(|f| f.flags.iter().find(|d| &d.name == name))
                                    .map_or(acc, |d| acc | (mask(d.width) << d.bit))
                            });
                            values.insert(field.clone(), (kept & except) | (tag & !except));
                        }
                    }
                }
            }
            Some((arm, tag))
        }
        None => None,
    };
    // Each field the frame holds, and what each holds beside its number.
    let mut contents: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut present: BTreeSet<String> = BTreeSet::new();
    let mut chain_ids: BTreeMap<String, Vec<u64>> = BTreeMap::new();
    for f in &model.fields {
        if !holds(node, f.present_if.as_ref(), &values, &input, &chain_ids) {
            continue;
        }
        present.insert(f.id.clone());
        let content = match &f.bit_size {
            BitSize::Fixed { .. } | BitSize::Vle { .. } | BitSize::QuicVarint { .. } => continue,
            BitSize::Tail => Vec::new(),
            BitSize::LengthRef { length_field } => {
                let arith = i64::from(f.length_arith.unwrap_or(0));
                let length = arith.max(0);
                set_named(node, &mut values, length_field, (length - arith) as u64)?;
                vec![0; length as usize]
            }
            BitSize::Repeat { count_ref } => {
                if let CountRef::LengthField(name) = count_ref {
                    set_named(node, &mut values, name, 0)?;
                }
                Vec::new()
            }
            BitSize::TlvChain {
                terminate_on: TlvTerminateStrategy::EntryFlag { flag_name },
                entry_id,
                ..
            } => {
                let alias = f.tlv_chain_body_alias.as_deref().unwrap_or_default();
                let entry = codec_of(node, alias)?;
                let entry_inputs = least_inputs(node, alias, entry, &values, &input)?;
                let (bytes, entry_values) = least(
                    entry,
                    &entry_inputs,
                    &[(format!("{}.{flag_name}", carrier_id(entry, flag_name)?), 0)],
                )?;
                if let Some(id) = entry_id {
                    let value = match &id.carrier {
                        Some(carrier) => {
                            let carrier_field =
                                entry.model.fields.iter().find(|x| &x.id == carrier);
                            let def = carrier_field
                                .and_then(|x| x.flags.iter().find(|d| d.name == id.name));
                            let held = entry_values.get(carrier).copied().unwrap_or(0);
                            def.map_or(0, |d| (held >> d.bit) & mask(d.width))
                        }
                        None => {
                            let held = entry_values.get(&id.name).copied().unwrap_or(0);
                            let field = entry.model.fields.iter().find(|x| x.id == id.name);
                            let except = id.except.iter().fold(0u64, |acc, name| {
                                field
                                    .and_then(|x| x.flags.iter().find(|d| &d.name == name))
                                    .map_or(acc, |d| acc | (mask(d.width) << d.bit))
                            });
                            held & !except
                        }
                    };
                    chain_ids.insert(f.id.clone(), vec![value]);
                }
                bytes
            }
            BitSize::TlvChain { .. } => Vec::new(),
            BitSize::Embed => {
                let alias = f.embed_body_alias.as_deref().unwrap_or_default();
                let embedded = codec_of(node, alias)?;
                let embedded_inputs = least_inputs(node, alias, embedded, &values, &input)?;
                let (bytes, _) = least(embedded, &embedded_inputs, &[])?;
                if let Some(from) = &f.embed_length_from {
                    set_named(node, &mut values, from, bytes.len() as u64)?;
                }
                bytes
            }
        };
        contents.insert(f.id.clone(), content);
    }
    let mut out = Vec::new();
    if model.positional_layout_is_valid() {
        let mut head = vec![0u8; model.min_frame_bytes() as usize];
        for f in &model.fields {
            let Some(span) = BitSpan::of(f, model.default_endian) else {
                continue;
            };
            let value = values.get(&f.id).copied().unwrap_or(0);
            for at in span.byte..span.end() {
                if let (Some(piece), Some(byte)) = (span.piece(at), head.get_mut(at as usize)) {
                    let bits = value.checked_shr(piece.from).unwrap_or(0) & u64::from(piece.mask);
                    *byte |= (bits as u8) << piece.to;
                }
            }
        }
        out.extend(head);
        for f in &model.fields {
            out.extend(contents.get(&f.id).into_iter().flatten());
        }
    } else {
        for f in &model.fields {
            if !present.contains(&f.id) {
                continue;
            }
            let value = values.get(&f.id).copied().unwrap_or(0);
            match f.bit_size {
                BitSize::Fixed { bits } => {
                    let n = bits.div_ceil(8) as usize;
                    let big: Vec<u8> = (0..n)
                        .rev()
                        .map(|k| value.checked_shr(8 * k as u32).unwrap_or(0) as u8)
                        .collect();
                    match f.effective_endian(model.default_endian) {
                        Endian::Little => out.extend(big.iter().rev()),
                        Endian::Big | Endian::Native => out.extend(big),
                    }
                }
                BitSize::Vle { .. } => out.extend(zint(value)),
                BitSize::QuicVarint { .. } => out.extend(quic_varint(value)),
                _ => out.extend(contents.get(&f.id).into_iter().flatten()),
            }
        }
    }
    if let (Some(v), Some((arm, tag))) = (&model.variant, arm) {
        let body = codec_of(node, &arm.body_alias)?;
        let body_inputs = least_inputs(node, &arm.body_alias, body, &values, &input)?;
        let overrides: Vec<(String, u64)> = match &v.peek_byte {
            Some(peek) => {
                let (bit, width) = v
                    .tag_flag
                    .as_deref()
                    .and_then(|name| peek.flags.iter().find(|d| d.name == name))
                    .map_or((0, 8), |d| (d.bit, d.width));
                let name = peeked_name(body, bit, width).ok_or_else(|| {
                    refused(
                        body,
                        "no number of its first byte holds the tag its parent peeks",
                    )
                })?;
                vec![(name, tag)]
            }
            None => Vec::new(),
        };
        let (bytes, _) = least(body, &body_inputs, &overrides)?;
        out.extend(bytes);
    }
    Ok((out, values))
}

/// The id of the field that declares the flag `flag`.
fn carrier_id<'s>(node: &'s SizedCodec, flag: &str) -> Result<&'s str, Uncrossable> {
    carrier_of(node, flag)
        .map(|(f, _)| f.id.as_str())
        .ok_or_else(|| {
            refused(
                node,
                format!("no field declares the flag `{flag}` its tag is read from"),
            )
        })
}

/// Set the number `name` names, a field or `carrier.flag`, to `value`.
fn set_named(
    node: &SizedCodec,
    values: &mut Values,
    name: &str,
    value: u64,
) -> Result<(), Uncrossable> {
    match name.split_once('.') {
        Some((carrier, flag)) => {
            let (carrier, flag) = (carrier.trim(), flag.trim());
            let def = node
                .model
                .fields
                .iter()
                .find(|f| f.id == carrier)
                .and_then(|f| f.flags.iter().find(|d| d.name == flag))
                .ok_or_else(|| {
                    refused(
                        node,
                        format!("it names `{name}`, which it does not declare"),
                    )
                })?;
            let m = mask(def.width) << def.bit;
            let held = values.entry(carrier.to_string()).or_insert(0);
            *held = (*held & !m) | ((value << def.bit) & m);
        }
        None => {
            values.insert(name.to_string(), value);
        }
    }
    Ok(())
}

/// Whether the gate `pred` holds over a least frame's numbers.
fn holds(
    node: &SizedCodec,
    pred: Option<&PresentIfPredicate>,
    values: &Values,
    input: &dyn Fn(&str) -> u64,
    chain_ids: &BTreeMap<String, Vec<u64>>,
) -> bool {
    let Some(gate) = pred else {
        return true;
    };
    gate.holds(&mut |p| match p.scope {
        PresentIfScope::Local => {
            let held = values.get(&p.field_id).copied().unwrap_or(0);
            node.model
                .fields
                .iter()
                .find(|f| f.id == p.field_id)
                .and_then(|f| f.flags.iter().find(|d| d.name == p.flag_name))
                .map_or(0, |d| (held >> d.bit) & mask(d.width))
        }
        PresentIfScope::Input => input(&p.flag_name),
        PresentIfScope::Chain => u64::from(
            chain_ids
                .get(&p.field_id)
                .is_some_and(|ids| ids.contains(&p.entry_id.unwrap_or(0))),
        ),
    })
}

/// The inputs a least frame of `callee` takes from `node`'s numbers: each bind's
/// value, the first entry's 0 of a chain's, and the tag of a dispatch.
fn least_inputs(
    node: &SizedCodec,
    alias: &str,
    callee: &SizedCodec,
    values: &Values,
    input: &dyn Fn(&str) -> u64,
) -> Result<Vec<u64>, Uncrossable> {
    let import = declared(node, alias);
    let named = |name: &str| -> Result<u64, Uncrossable> {
        match name.split_once('.') {
            Some((carrier, flag)) => {
                let (carrier, flag) = (carrier.trim(), flag.trim());
                let held = values.get(carrier).copied().unwrap_or(0);
                let def = node
                    .model
                    .fields
                    .iter()
                    .find(|f| f.id == carrier)
                    .and_then(|f| f.flags.iter().find(|d| d.name == flag))
                    .ok_or_else(|| {
                        refused(
                            node,
                            format!("it names `{name}`, which it does not declare"),
                        )
                    })?;
                Ok((held >> def.bit) & mask(def.width))
            }
            None => Ok(input(name)),
        }
    };
    let mut out = Vec::new();
    for i in &callee.model.flag_inputs {
        let bind = import.and_then(|imp| imp.flag_binds.iter().find(|b| b.input == i.name));
        out.push(match bind.map(|b| &b.source) {
            Some(crate::forge::model::FlagBindSource::Carrier { carrier, flag }) => {
                named(&format!("{carrier}.{flag}"))?
            }
            Some(crate::forge::model::FlagBindSource::Input { name }) => input(name),
            None => 0,
        });
    }
    if takes_its_tag(callee) {
        let tag = match import.and_then(|imp| imp.embed_dispatch.as_ref()) {
            Some(dispatch) => named(&dispatch.flag_source)?,
            None => 0,
        };
        out.push(tag);
    }
    Ok(out)
}

/// The shortest ZInt of `value`: seven bits a byte, the high bit set on each but
/// the last, and a ninth byte of eight bits.
fn zint(mut value: u64) -> Vec<u8> {
    let mut out = Vec::new();
    while value > 0x7F && out.len() < 8 {
        out.push((value & 0x7F) as u8 | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
    out
}

/// The shortest QUIC variable-length integer of `value` (RFC 9000 §16).
fn quic_varint(value: u64) -> Vec<u8> {
    let (bytes, prefix) = match value {
        0..=0x3F => (1usize, 0x00u8),
        0x40..=0x3FFF => (2, 0x40),
        0x4000..=0x3FFF_FFFF => (4, 0x80),
        _ => (8, 0xC0),
    };
    let mut out: Vec<u8> = (0..bytes)
        .rev()
        .map(|k| value.checked_shr(8 * k as u32).unwrap_or(0) as u8)
        .collect();
    out[0] |= prefix;
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::model::ForgeDocument;

    /// A codec of `body` named `name`, its imports `imports` before its data
    /// model, resolved to `held`.
    fn codec(name: &str, imports: &str, body: &str, held: Vec<(&str, SizedCodec)>) -> SizedCodec {
        let xml = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{name}">
{imports}
  <datamodel>
{body}
  </datamodel>
</scxml>"#
        );
        let parsed = crate::forge::parser::parse_forge_with_imports(
            &xml,
            crate::document_source::DocumentLabel::symmetric(name),
        )
        .expect("the codec parses")
        .expect("a forge document");
        let ForgeDocument::Codec(model) = parsed.document else {
            panic!("expected a codec");
        };
        SizedCodec {
            model,
            imports: held
                .into_iter()
                .map(|(alias, c)| (alias.to_string(), SizedImport::Codec(Box::new(c))))
                .collect(),
            declared: parsed.imports,
            scope: Default::default(),
        }
    }

    /// An extension entry: a header whose low bits identify it, bit 7 says
    /// another follows, and bits 5..7 say the body is nothing, a ZInt or a
    /// ZInt length and its bytes.
    fn ext_entry() -> SizedCodec {
        let unit = codec("ext_unit", "", "", Vec::new());
        let zint = codec(
            "ext_zint",
            "",
            r#"<sce:field id="value" sce:type="uint64" sce:byte="0" sce:bit-size="vle"/>"#,
            Vec::new(),
        );
        let zbuf = codec(
            "ext_zbuf",
            "",
            r#"<sce:field id="value_len" sce:type="uint64" sce:byte="0" sce:bit-size="vle"/>
               <sce:field id="value" sce:type="bytes" sce:byte="1" sce:bit-size="length-ref"
                          sce:length-field="value_len" sce:max-size="64"/>"#,
            Vec::new(),
        );
        codec(
            "ext_entry",
            r#"<sce:import src="u.scxml" kind="codec" as="ext_unit"/>
               <sce:import src="z.scxml" kind="codec" as="ext_zint"/>
               <sce:import src="b.scxml" kind="codec" as="ext_zbuf"/>"#,
            r#"<sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
                 <sce:flag name="ext_id" bit="0" width="4"/>
                 <sce:flag name="M" bit="4"/>
                 <sce:flag name="enc" bit="5" width="2"/>
                 <sce:flag name="Z" bit="7"/>
               </sce:flags>
               <sce:variant tag="header.enc">
                 <sce:arm value="0x00" type="ext_unit" default="true"/>
                 <sce:arm value="0x01" type="ext_zint"/>
                 <sce:arm value="0x02" type="ext_zbuf"/>
                 <sce:default type="ext_unit"/>
               </sce:variant>"#,
            vec![("ext_unit", unit), ("ext_zint", zint), ("ext_zbuf", zbuf)],
        )
    }

    /// A query: a header with gate flags, a gated ZInt, a gated length and its
    /// bytes, and a chain of extension entries that ends by their flag Z.
    fn query() -> SizedCodec {
        codec(
            "query",
            r#"<sce:import src="e.scxml" kind="codec" as="ext"/>"#,
            r#"<sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
                 <sce:flag name="mid" bit="0" width="5" value="0x03"/>
                 <sce:flag name="C" bit="5"/>
                 <sce:flag name="P" bit="6"/>
                 <sce:flag name="Z" bit="7"/>
               </sce:flags>
               <sce:field id="consolidation" sce:type="uint64" sce:byte="1" sce:bit-size="vle"
                          sce:present-if="header.C"/>
               <sce:field id="parameters_len" sce:type="uint64" sce:byte="2" sce:bit-size="vle"
                          sce:present-if="header.P"/>
               <sce:field id="parameters" sce:type="bytes" sce:byte="3" sce:bit-size="length-ref"
                          sce:length-field="parameters_len" sce:max-size="255"
                          sce:present-if="header.P"/>
               <sce:tlv-chain id="extensions" type="ext" sce:byte="4" sce:present-if="header.Z"
                              terminate-on="entry-flag" entry-flag-name="Z"/>"#,
            vec![("ext", ext_entry())],
        )
    }

    /// The instructions of the routine at `at`, each its operation and the
    /// count of its words, read by the counts the runtime's table states.
    fn ops(program: &Program, at: usize) -> Vec<u64> {
        let p = &program.words;
        let b = |w: u64, n: u32| ((w >> (8 * n)) & 0xFF) as usize;
        let mut pc = at;
        let mut out = Vec::new();
        loop {
            let w = p[pc];
            let op = w & 0xFF;
            out.push(op);
            if op == END {
                return out;
            }
            pc += 1 + 2 * b(w, 1);
            pc += match op {
                TAKE => 1,
                PICK | SKIP => 2,
                WORD | ZINT | QUIC | REST => 0,
                CALL => 1 + 2 * b(w, 2),
                LIST => 2 + 2 * b(w, 2),
                CHAIN => 5 + 2 * b(w, 4) + 2 * b(w, 2),
                VARIANT => {
                    let mut n = 2;
                    for _ in 0..b(w, 3) {
                        n += 3 + 2 * p[pc + n + 2] as usize;
                    }
                    if b(w, 4) != 0 {
                        n += 2 + 2 * p[pc + n + 1] as usize;
                    }
                    n
                }
                _ => panic!("no operation {op}"),
            };
        }
    }

    #[test]
    fn a_query_is_crossed_by_its_gates_its_length_and_its_chain() {
        let query = query();
        let program = program(&[&query]).expect("the query crosses");
        let at = program.routine("query").expect("the query has a routine");
        // The header kept, a gated ZInt skipped, a gated ZInt length kept, the
        // bytes it counts, the chain, the end.
        assert_eq!(ops(&program, at), [WORD, ZINT, ZINT, SKIP, CHAIN, END]);
        let header = program.words[at];
        assert_eq!(
            header,
            WORD | (1 << 32),
            "the header is kept in slot 0, one byte"
        );
        // The chain ends by the entry's Z, bit 7 of the slot its header is in.
        let chain_at = at + 1 + 3 + 3 + 5;
        let chain = program.words[chain_at];
        assert_eq!(chain & 0xFF, CHAIN);
        assert_eq!((chain >> 24) & 0xFF, 1, "the chain ends by a flag");
        assert_eq!(
            program.words[chain_at + 3 + 1],
            7 << 8,
            "the end flag is bit 7 of slot 0"
        );
        assert_eq!(
            program.words[chain_at + 3 + 2],
            1,
            "the end flag is one bit"
        );
        assert_eq!(
            program.words[chain_at + 3],
            program
                .routine("ext_entry")
                .expect("the entry has a routine") as u64
        );
    }

    #[test]
    fn a_routine_is_printed_once_for_every_codec_that_reaches_it() {
        let query = query();
        let entry = ext_entry();
        let both = program(&[&query, &entry]).expect("both cross");
        let names: Vec<&str> = both.routines.keys().map(String::as_str).collect();
        assert_eq!(
            names,
            ["ext_entry", "ext_unit", "ext_zbuf", "ext_zint", "query"]
        );
        let alone = program(&[&query]).expect("the query crosses");
        assert_eq!(
            both.words, alone.words,
            "the entry adds no routine the query had not"
        );
    }

    #[test]
    fn a_body_that_takes_inputs_from_its_holder_is_refused() {
        let gated = codec(
            "gated",
            r#"<sce:flag-inputs><sce:flag-input name="N" width="1"/></sce:flag-inputs>"#,
            r#"<sce:field id="id" sce:type="uint16" sce:byte="0" sce:bit-size="vle"/>
               <sce:field id="suffix" sce:type="bytes" sce:byte="1" sce:bit-size="tail"
                          sce:max-size="64" sce:present-if="N"/>"#,
            Vec::new(),
        );
        let refusal = program(&[&gated]).expect_err("its inputs are its holder's");
        assert_eq!(refusal.codec, "gated");
        assert!(refusal.why.contains("inputs"), "{}", refusal.why);
    }

    #[test]
    fn the_least_frame_of_a_query_is_its_header_and_its_constant_tag() {
        let query = query();
        assert_eq!(
            least_frame(&query, Some(("header.mid", 0x03))),
            Ok(vec![0x03])
        );
        // The parent's tag lands in the flag it peeks, whatever the body's
        // constant says.
        assert_eq!(
            least_frame(&query, Some(("header.mid", 0x05))),
            Ok(vec![0x05])
        );
        // The flag a parent peeks is found by its bits.
        assert_eq!(peeked_name(&query, 0, 5).as_deref(), Some("header.mid"));
        assert_eq!(peeked_name(&query, 0, 4), None);
    }

    #[test]
    fn the_least_frame_of_a_flag_chain_holds_one_entry_whose_flag_is_clear() {
        let holder = codec(
            "holder",
            r#"<sce:import src="e.scxml" kind="codec" as="ext"/>"#,
            r#"<sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
                 <sce:flag name="Z" bit="7" value="1"/>
               </sce:flags>
               <sce:tlv-chain id="extensions" type="ext" sce:byte="1" sce:present-if="header.Z"
                              terminate-on="entry-flag" entry-flag-name="Z"/>"#,
            vec![("ext", ext_entry())],
        );
        assert_eq!(least_frame(&holder, None), Ok(vec![0x80, 0x00]));
    }

    #[test]
    fn a_length_with_an_addend_takes_the_least_length_it_admits() {
        let codec = codec(
            "zid",
            "",
            r#"<sce:field id="len" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
               <sce:field id="zid" sce:type="bytes" sce:byte="1" sce:bit-size="length-ref"
                          sce:length-field="len" sce:length-arith="+1" sce:max-size="16"/>"#,
            Vec::new(),
        );
        assert_eq!(least_frame(&codec, None), Ok(vec![0x00, 0x00]));
        let program = program(&[&codec]).expect("it crosses");
        let at = program.routine("zid").expect("it has a routine");
        // The head of one byte, its length picked, the bytes it counts and one.
        assert_eq!(ops(&program, at), [TAKE, PICK, SKIP, END]);
        assert_eq!(program.words[at + 3 + 3 + 1], 1, "the addend is +1");
    }

    /// The fields before a variant are crossed where they lie, a byte none of
    /// them holds among them, whether the variant's tag is one of them or the
    /// byte peeked after them: the encode writes them so.
    #[test]
    fn the_fields_before_a_peeked_variant_are_crossed_at_their_bytes() {
        let arm = |name: &str, kind: &str| {
            codec(
                name,
                "",
                &format!(
                    r#"<sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
                         <sce:flag name="kind" bit="0" width="1" value="{kind}"/>
                       </sce:flags>"#
                ),
                Vec::new(),
            )
        };
        let holder = codec(
            "holder",
            r#"<sce:import src="clear.scxml" kind="codec" as="clear"/>
               <sce:import src="set.scxml" kind="codec" as="set"/>"#,
            r#"<sce:field id="number" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
               <sce:field id="seq" sce:type="uint16" sce:byte="2" sce:bit-size="16"/>
               <sce:variant tag="peek.kind">
                 <sce:peek-byte id="peek" sce:type="uint8">
                   <sce:flag name="kind" bit="0" width="1"/>
                 </sce:peek-byte>
                 <sce:arm value="0x00" type="clear" default="true"/>
                 <sce:arm value="0x01" type="set"/>
               </sce:variant>"#,
            vec![("clear", arm("clear", "0x00")), ("set", arm("set", "0x01"))],
        );
        let program = program(&[&holder]).expect("it crosses");
        let at = program.routine("holder").expect("it has a routine");
        assert_eq!(ops(&program, at), [TAKE, VARIANT, END]);
        assert_eq!(program.words[at + 1], 4, "the head is the four bytes");
        assert_eq!(least_frame(&holder, None), Ok(vec![0x00; 5]));
    }

    #[test]
    fn integers_are_written_shortest() {
        assert_eq!(zint(0x7F), vec![0x7F]);
        assert_eq!(zint(0x80), vec![0x80, 0x01]);
        assert_eq!(zint(u64::MAX).len(), 9);
        assert_eq!(quic_varint(0x3F), vec![0x3F]);
        assert_eq!(quic_varint(0x40), vec![0x40, 0x40]);
    }
}
