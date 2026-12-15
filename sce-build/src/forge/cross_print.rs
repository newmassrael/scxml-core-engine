// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The printed lowering of a crossing (docs/adr/0072, amendment of
//! 2026-12-15, section H).
//!
//! [`cross_plan::program`](crate::forge::cross_plan::program) states the read
//! past each arm a build crosses as words, which the runtime's one interpreter
//! reads: the table lowering. This module lowers the same words to code: the
//! interpreter specialized to one program. Each routine is a function; each
//! instruction is the step the interpreter calls for it
//! (`sce_forge_runtime::cross::{take, pick, fixed, skip, list, chain,
//! unnamed}` and the reader's own reads), its operands read here off the words
//! instead of by the interpreter as it runs; a gate is a test of constant
//! masks; and a slot is a local only where the routine reads what it keeps.
//! There is no second grammar: [`Routines::of`] decodes the words as the
//! interpreter does, and an emitter prints each instruction as that step, so
//! the two lowerings consume the same bytes and refuse alike.
//!
//! Which of the two a unit is printed in is the build's choice
//! ([`CrossLowering`]), by default the smaller by the size model
//! ([`CrossingSize`], docs/adr/0203).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::forge::cross_plan::{
    Program, CALL, CHAIN, END, INPUT_BITS, INPUT_CONSTANT, INPUT_FOLLOWS, LIST, PICK, QUIC, REST,
    SKIP, SLOTS, TAKE, VARIANT, WORD, ZINT,
};
use crate::forge::size_model::SizeModel;

/// Which lowering of its crossing a unit is printed in (docs/adr/0072,
/// amendment of 2026-12-15, section H). Like the forms of a cold codec
/// (docs/adr/0203) it is the build's choice, and either reads past every
/// frame alike.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CrossLowering {
    /// The smaller of the two by the size model ([`CrossingSize`]). The
    /// default.
    #[default]
    Smaller,
    /// Printed: a function per routine.
    Printed,
    /// The program's words, read by the runtime's one interpreter.
    Table,
}

impl CrossLowering {
    /// Whether a unit whose crossing costs `size` is printed.
    pub fn prints(self, size: CrossingSize) -> bool {
        match self {
            Self::Printed => true,
            Self::Table => false,
            Self::Smaller => size.printed < size.table,
        }
    }
}

/// The interpreter of the table lowering, `cross::run` and the steps it
/// calls, which an image that holds one crossing table links whole: what a
/// consumer's no_std image of one crossed unit held of it, in bytes.
pub const INTERPRETER: u64 = 6027;

/// The bytes of one word of a program, read-only data.
const WORD_BYTES: u64 = 8;

/// What an image holds of one unit's crossing in each lowering, in bytes, by
/// the size model (docs/adr/0203): the two figures the unit says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrossingSize {
    /// Printed: a body per routine, and per instruction the read, the call
    /// with its loop, or the arms it dispatches to, with the test of its gate.
    pub printed: u64,
    /// The table: the words, and the interpreter ([`INTERPRETER`]).
    pub table: u64,
}

impl CrossingSize {
    /// The figures of `program` by `model`'s coefficients. The call of a
    /// crossing at each site of the unit is one call in either lowering, and
    /// is counted in neither.
    pub fn of(program: &Program, model: &SizeModel) -> Result<Self, Malformed> {
        let routines = Routines::of(program)?;
        let mut printed = 0u64;
        for routine in &routines.routines {
            printed += model.body;
            for instruction in &routine.instructions {
                if !instruction.gate.is_empty() {
                    printed += model.gate;
                }
                printed += match &instruction.step {
                    Step::Call(_) | Step::List { .. } | Step::Chain { .. } => model.held,
                    Step::Variant { arms, other, .. } => {
                        model.arm_dispatch * (arms.len() + usize::from(other.is_some())) as u64
                    }
                    Step::Take(_)
                    | Step::Pick { .. }
                    | Step::Word { .. }
                    | Step::Int { .. }
                    | Step::Skip { .. }
                    | Step::Rest => model.field_read,
                };
            }
        }
        Ok(Self {
            printed,
            table: WORD_BYTES * program.words.len() as u64 + INTERPRETER,
        })
    }
}

/// Words no interpreter of the crossing reads as a program: a generator
/// defect, since only [`crate::forge::cross_plan::program`] writes them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Malformed(String);

impl fmt::Display for Malformed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the crossing's words are no program: {}", self.0)
    }
}

/// The word at `i`, and 0, which ends a routine, past the program's end.
fn word(p: &[u64], i: usize) -> u64 {
    p.get(i).copied().unwrap_or(0)
}

/// Byte `n` of `w`, counted from the least significant.
fn byte(w: u64, n: u32) -> usize {
    ((w >> (8 * n)) & 0xFF) as usize
}

/// A word that names a place in the program.
fn place(w: u64) -> usize {
    usize::try_from(w).unwrap_or(usize::MAX)
}

/// The bits of a slot a word names: its low byte the slot, its next the
/// shift, under `mask`. A slot past the routine's reads 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Bits {
    slot: usize,
    shift: usize,
    mask: u64,
}

impl Bits {
    fn of(w: u64, mask: u64) -> Self {
        Self {
            slot: byte(w, 0),
            shift: byte(w, 1),
            mask,
        }
    }
}

/// An input a call hands its callee, the callee's slot of its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Input {
    /// Bits of a slot of the caller.
    Bits(Bits),
    /// A constant.
    Constant(u64),
    /// Whether the entry before in a chain had this identifier.
    Follows(u64),
    /// An input of no kind the interpreter knows, which it reads as 0.
    Zero,
}

/// A clause of a gate: whether the bits of `mask` of a slot are set (`set`)
/// or clear.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Clause {
    slot: usize,
    set: bool,
    mask: u64,
}

/// A call of the routine at `routine`, with its inputs.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Call {
    routine: usize,
    inputs: Vec<Input>,
}

/// What a variant dispatches on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tag {
    /// Bits of the next byte, peeked.
    Peek { shift: usize, mask: u64 },
    /// Bits of a slot.
    Bits(Bits),
}

/// An instruction's step, its operands read off the words.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    Take(u64),
    Pick {
        slot: usize,
        at: u64,
        bytes: usize,
        order: usize,
        shift: usize,
        mask: u64,
    },
    Word {
        slot: usize,
        bytes: usize,
        order: usize,
    },
    Int {
        quic: bool,
        slot: usize,
    },
    Skip {
        length: Bits,
        addend: u64,
    },
    Rest,
    Call(Call),
    List {
        call: Call,
        count: Option<Bits>,
    },
    Chain {
        call: Call,
        by_flag: bool,
        end: Bits,
        id: Option<Bits>,
        watches: Vec<(u64, usize)>,
    },
    Variant {
        tag: Tag,
        arms: Vec<(u64, Call)>,
        other: Option<Call>,
    },
}

impl Step {
    /// The slot the step keeps its value in, where it keeps one.
    fn kept(&self) -> Option<usize> {
        match self {
            Self::Pick { slot, .. } | Self::Word { slot, .. } | Self::Int { slot, .. } => {
                Some(*slot).filter(|s| *s < SLOTS)
            }
            _ => None,
        }
    }

    /// The calls the step makes.
    fn calls(&self) -> Vec<&Call> {
        match self {
            Self::Call(call) | Self::List { call, .. } | Self::Chain { call, .. } => vec![call],
            Self::Variant { arms, other, .. } => arms
                .iter()
                .map(|(_, call)| call)
                .chain(other.iter())
                .collect(),
            _ => Vec::new(),
        }
    }

    /// The slots of the routine the step reads, but for its gate.
    fn reads(&self) -> Vec<usize> {
        let inputs = |call: &Call| -> Vec<usize> {
            call.inputs
                .iter()
                .filter_map(|input| match input {
                    Input::Bits(bits) => Some(bits.slot),
                    _ => None,
                })
                .collect()
        };
        match self {
            Self::Skip { length, .. } => vec![length.slot],
            Self::Call(call) | Self::Chain { call, .. } => inputs(call),
            Self::List { call, count } => {
                let mut reads = inputs(call);
                reads.extend(count.map(|c| c.slot));
                reads
            }
            Self::Variant { tag, arms, other } => {
                let mut reads: Vec<usize> = arms
                    .iter()
                    .map(|(_, call)| call)
                    .chain(other.iter())
                    .flat_map(inputs)
                    .collect();
                if let Tag::Bits(bits) = tag {
                    reads.push(bits.slot);
                }
                reads
            }
            _ => Vec::new(),
        }
    }
}

/// An instruction: its gate's clauses, any of which holding runs it, and its
/// step.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Instruction {
    gate: Vec<Clause>,
    step: Step,
}

/// The routine of a codec, its instructions in order.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Routine {
    codec: String,
    at: usize,
    instructions: Vec<Instruction>,
}

/// The inputs of `n` from `i`, and the place past them.
fn inputs(p: &[u64], i: usize, n: usize) -> Result<(Vec<Input>, usize), Malformed> {
    if n > SLOTS {
        return Err(Malformed(format!(
            "word {i}: a call hands {n} inputs, past the {SLOTS} slots of a routine"
        )));
    }
    let inputs = (0..n)
        .map(|k| {
            let w = word(p, i + 2 * k);
            let second = word(p, i + 2 * k + 1);
            match w & 0xFF {
                INPUT_BITS => Input::Bits(Bits::of(w >> 8, second)),
                INPUT_CONSTANT => Input::Constant(second),
                INPUT_FOLLOWS => Input::Follows(second),
                _ => Input::Zero,
            }
        })
        .collect();
    Ok((inputs, i + 2 * n))
}

/// The count of inputs a word of a variant's arm names.
fn arity(w: u64) -> usize {
    usize::try_from(w).unwrap_or(usize::MAX)
}

/// The instructions of the routine at `pc`, read as the interpreter reads
/// them.
fn decode(p: &[u64], mut pc: usize) -> Result<Vec<Instruction>, Malformed> {
    let mut out = Vec::new();
    loop {
        let here = pc;
        let w = word(p, pc);
        let op = w & 0xFF;
        if op == END {
            return Ok(out);
        }
        let clauses = byte(w, 1);
        let gate: Vec<Clause> = (0..clauses)
            .map(|c| {
                let clause = word(p, pc + 1 + 2 * c);
                Clause {
                    slot: byte(clause, 0),
                    set: byte(clause, 1) != 0,
                    mask: word(p, pc + 2 + 2 * c),
                }
            })
            .collect();
        pc += 1 + 2 * clauses;
        let step = match op {
            TAKE => {
                pc += 1;
                Step::Take(word(p, pc - 1))
            }
            PICK => {
                pc += 2;
                Step::Pick {
                    slot: byte(w, 2),
                    at: word(p, pc - 2),
                    bytes: byte(w, 4),
                    order: byte(w, 3),
                    shift: byte(w, 5),
                    mask: word(p, pc - 1),
                }
            }
            WORD => Step::Word {
                slot: byte(w, 2),
                bytes: byte(w, 4),
                order: byte(w, 3),
            },
            ZINT | QUIC => Step::Int {
                quic: op == QUIC,
                slot: byte(w, 2),
            },
            SKIP => {
                pc += 2;
                Step::Skip {
                    length: Bits::of(w >> 16, word(p, pc - 2)),
                    addend: word(p, pc - 1),
                }
            }
            REST => Step::Rest,
            CALL => {
                let routine = place(word(p, pc));
                let (inputs, next) = inputs(p, pc + 1, byte(w, 2))?;
                pc = next;
                Step::Call(Call { routine, inputs })
            }
            LIST => {
                let routine = place(word(p, pc));
                let count = (byte(w, 3) != 0).then(|| Bits::of(w >> 32, word(p, pc + 1)));
                let (inputs, next) = inputs(p, pc + 2, byte(w, 2))?;
                pc = next;
                Step::List {
                    call: Call { routine, inputs },
                    count,
                }
            }
            CHAIN => {
                let routine = place(word(p, pc));
                let count = byte(w, 4);
                let end = Bits::of(word(p, pc + 1), word(p, pc + 2));
                let id = (byte(w, 5) != 0).then(|| Bits::of(word(p, pc + 3), word(p, pc + 4)));
                let watches = (0..count)
                    .map(|k| (word(p, pc + 5 + 2 * k), place(word(p, pc + 6 + 2 * k))))
                    .collect();
                let (inputs, next) = inputs(p, pc + 5 + 2 * count, byte(w, 2))?;
                pc = next;
                Step::Chain {
                    call: Call { routine, inputs },
                    by_flag: byte(w, 3) != 0,
                    end,
                    id,
                    watches,
                }
            }
            VARIANT => {
                let tag = if byte(w, 2) != 0 {
                    Tag::Peek {
                        shift: byte(word(p, pc), 1),
                        mask: word(p, pc + 1),
                    }
                } else {
                    Tag::Bits(Bits::of(word(p, pc), word(p, pc + 1)))
                };
                pc += 2;
                let mut arms = Vec::new();
                for _ in 0..byte(w, 3) {
                    let value = word(p, pc);
                    let routine = place(word(p, pc + 1));
                    let (inputs, next) = inputs(p, pc + 3, arity(word(p, pc + 2)))?;
                    pc = next;
                    arms.push((value, Call { routine, inputs }));
                }
                let other = if byte(w, 4) != 0 {
                    let routine = place(word(p, pc));
                    let (inputs, next) = inputs(p, pc + 2, arity(word(p, pc + 1)))?;
                    pc = next;
                    Some(Call { routine, inputs })
                } else {
                    None
                };
                // The interpreter dispatches whatever the variant's gate
                // says, so its printed dispatch has none.
                out.push(Instruction {
                    gate: Vec::new(),
                    step: Step::Variant { tag, arms, other },
                });
                continue;
            }
            _ => {
                return Err(Malformed(format!(
                    "word {here}: no instruction has the operation {op}"
                )))
            }
        };
        out.push(Instruction { gate, step });
    }
}

/// The routines of a program, each decoded once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Routines {
    routines: Vec<Routine>,
}

impl Routines {
    /// The routines of `program`, read as the interpreter reads them. Every
    /// routine a call names is a codec's.
    pub(crate) fn of(program: &Program) -> Result<Self, Malformed> {
        let routines = program
            .routines()
            .map(|(codec, at)| {
                Ok(Routine {
                    codec: codec.to_string(),
                    at,
                    instructions: decode(&program.words, at)?,
                })
            })
            .collect::<Result<Vec<_>, Malformed>>()?;
        let starts: BTreeSet<usize> = routines.iter().map(|r| r.at).collect();
        for routine in &routines {
            for instruction in &routine.instructions {
                for call in instruction.step.calls() {
                    if !starts.contains(&call.routine) {
                        return Err(Malformed(format!(
                            "the routine of `{}` calls word {}, where no codec's routine starts",
                            routine.codec, call.routine
                        )));
                    }
                }
            }
        }
        Ok(Self { routines })
    }

    /// The inputs each routine is called with at most, and the slots a chain
    /// reads off each routine it reads its entries by: what each returns.
    fn interfaces(&self) -> (BTreeMap<usize, usize>, BTreeMap<usize, Vec<usize>>) {
        let mut arity: BTreeMap<usize, usize> = BTreeMap::new();
        let mut exports: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
        for routine in &self.routines {
            for instruction in &routine.instructions {
                for call in instruction.step.calls() {
                    let most = arity.entry(call.routine).or_default();
                    *most = (*most).max(call.inputs.len());
                }
                if let Step::Chain { call, end, id, .. } = &instruction.step {
                    let read = exports.entry(call.routine).or_default();
                    for bits in std::iter::once(end).chain(id.iter()) {
                        if bits.slot < SLOTS {
                            read.insert(bits.slot);
                        }
                    }
                }
            }
        }
        let exports = exports
            .into_iter()
            .map(|(at, slots)| (at, slots.into_iter().collect()))
            .collect();
        (arity, exports)
    }
}

/// A gate as the routine's constants leave it.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Gate {
    /// The step runs.
    Always,
    /// The step never runs.
    Never,
    /// The step runs where one of these clauses holds.
    When(Vec<Clause>),
}

/// What a step that keeps a value does with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Keep {
    /// Nothing reads it: the step reads past it, or, where it reads no byte,
    /// is not printed.
    Drop,
    /// The slot's local takes it.
    Assign,
    /// The slot's local is declared with it.
    Declare,
}

/// What a routine's slots are in its printed function.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Slots {
    /// Each instruction's gate.
    gates: Vec<Gate>,
    /// What each instruction does with the value it keeps.
    keeps: Vec<Keep>,
    /// Which watches of each chain set a slot something reads.
    watches: Vec<Vec<bool>>,
    /// The slots that read 0 wherever they are read: never set, or set only
    /// where nothing reads them.
    zero: BTreeSet<usize>,
    /// The inputs the function takes, and which of them it reads.
    params: Vec<bool>,
    /// The locals written after they are bound.
    mutable: BTreeSet<usize>,
    /// The locals declared 0 at the top, read before any step sets them.
    top: Vec<usize>,
    /// Whether a step picks bits of what the routine has read.
    picks: bool,
}

impl Slots {
    /// Whether `slot` reads 0 wherever it is read.
    fn is_zero(&self, slot: usize) -> bool {
        slot >= SLOTS || self.zero.contains(&slot)
    }

    /// The slots of `routine`, called with `arity` inputs at most, whose
    /// callers read `exports` of it.
    fn of(routine: &Routine, arity: usize, exports: &[usize]) -> Self {
        let n = routine.instructions.len();
        let written: BTreeSet<usize> = routine
            .instructions
            .iter()
            .flat_map(|i| {
                let mut slots: Vec<usize> = i.step.kept().into_iter().collect();
                if let Step::Chain { watches, .. } = &i.step {
                    slots.extend(watches.iter().map(|(_, s)| *s).filter(|s| *s < SLOTS));
                }
                slots
            })
            .collect();
        let mut zero: BTreeSet<usize> = (arity..SLOTS).filter(|s| !written.contains(s)).collect();
        loop {
            let is_zero = |slot: usize| slot >= SLOTS || zero.contains(&slot);
            let gates: Vec<Gate> = routine
                .instructions
                .iter()
                .map(|i| fold(&i.gate, &is_zero))
                .collect();
            let mut live: BTreeSet<usize> =
                exports.iter().copied().filter(|s| !is_zero(*s)).collect();
            let mut keeps = vec![Keep::Drop; n];
            let mut watches: Vec<Vec<bool>> = vec![Vec::new(); n];
            for (k, instruction) in routine.instructions.iter().enumerate().rev() {
                let gate = &gates[k];
                if *gate == Gate::Never {
                    continue;
                }
                if let Some(slot) = instruction.step.kept() {
                    if live.contains(&slot) {
                        keeps[k] = Keep::Assign;
                        if *gate == Gate::Always {
                            live.remove(&slot);
                        }
                    }
                }
                let reads: Vec<usize> = instruction
                    .step
                    .reads()
                    .into_iter()
                    .filter(|s| !is_zero(*s))
                    .collect();
                if let Step::Chain { watches: set, .. } = &instruction.step {
                    // A chain reads its inputs again for each entry, after the
                    // watches an entry before set.
                    watches[k] = set
                        .iter()
                        .map(|(_, s)| *s < SLOTS && (live.contains(s) || reads.contains(s)))
                        .collect();
                }
                live.extend(reads);
                if let Gate::When(clauses) = gate {
                    live.extend(clauses.iter().map(|c| c.slot));
                }
            }
            let mut set_live: BTreeSet<usize> = BTreeSet::new();
            for (k, instruction) in routine.instructions.iter().enumerate() {
                if keeps[k] != Keep::Drop {
                    set_live.extend(instruction.step.kept());
                }
                if let Step::Chain { watches: set, .. } = &instruction.step {
                    set_live.extend(
                        set.iter()
                            .zip(&watches[k])
                            .filter(|(_, on)| **on)
                            .map(|((_, s), _)| *s),
                    );
                }
            }
            let unset: Vec<usize> = (arity..SLOTS)
                .filter(|s| !zero.contains(s) && !set_live.contains(s))
                .collect();
            if !unset.is_empty() {
                zero.extend(unset);
                continue;
            }
            return Self::bind(routine, arity, &live, gates, keeps, watches, zero);
        }
    }

    /// Where each slot the routine reads is bound, `entry` those it reads
    /// before any step sets them.
    fn bind(
        routine: &Routine,
        arity: usize,
        entry: &BTreeSet<usize>,
        gates: Vec<Gate>,
        mut keeps: Vec<Keep>,
        watches: Vec<Vec<bool>>,
        zero: BTreeSet<usize>,
    ) -> Self {
        let count = (0..arity)
            .rev()
            .find(|s| entry.contains(s))
            .map_or(0, |s| s + 1);
        let params: Vec<bool> = (0..count).map(|s| entry.contains(&s)).collect();
        // Each slot set, by the steps that set it, in order: a step that keeps
        // its value, or a chain's watch.
        let mut sets: BTreeMap<usize, Vec<(usize, bool)>> = BTreeMap::new();
        for (k, instruction) in routine.instructions.iter().enumerate() {
            if keeps[k] != Keep::Drop {
                if let Some(slot) = instruction.step.kept() {
                    sets.entry(slot)
                        .or_default()
                        .push((k, gates[k] == Gate::Always));
                }
            }
            if let Step::Chain { watches: set, .. } = &instruction.step {
                for ((_, slot), on) in set.iter().zip(&watches[k]) {
                    if *on {
                        sets.entry(*slot).or_default().push((k, false));
                    }
                }
            }
        }
        let mut mutable = BTreeSet::new();
        let mut top = Vec::new();
        for (slot, steps) in &sets {
            let bound = params.get(*slot).copied().unwrap_or(false);
            if bound {
                mutable.insert(*slot);
            } else if entry.contains(slot) {
                top.push(*slot);
                mutable.insert(*slot);
            } else {
                // Read after it is set only: the first step that sets it sets
                // it whatever the gates say, so it declares the local.
                match steps.first() {
                    Some((k, true)) => {
                        keeps[*k] = Keep::Declare;
                        if steps.len() > 1 {
                            mutable.insert(*slot);
                        }
                    }
                    _ => {
                        top.push(*slot);
                        mutable.insert(*slot);
                    }
                }
            }
        }
        let picks = routine
            .instructions
            .iter()
            .zip(&keeps)
            .any(|(i, keep)| matches!(i.step, Step::Pick { .. }) && *keep != Keep::Drop);
        Self {
            gates,
            keeps,
            watches,
            zero,
            params,
            mutable,
            top,
            picks,
        }
    }
}

/// `clauses` as the slots that read 0 leave them: a clause of such a slot
/// holds where it asks the bits clear, and two clauses alike are one.
fn fold(clauses: &[Clause], is_zero: &impl Fn(usize) -> bool) -> Gate {
    if clauses.is_empty() {
        return Gate::Always;
    }
    let mut left: Vec<Clause> = Vec::new();
    for clause in clauses {
        if is_zero(clause.slot) || clause.mask == 0 {
            if !clause.set {
                return Gate::Always;
            }
            continue;
        }
        let opposite = Clause {
            set: !clause.set,
            ..*clause
        };
        if left.contains(&opposite) {
            return Gate::Always;
        }
        if !left.contains(clause) {
            left.push(*clause);
        }
    }
    if left.is_empty() {
        Gate::Never
    } else {
        Gate::When(left)
    }
}

/// The runtime module of the crossing's steps.
const CROSS: &str = "::sce_forge_runtime::cross";

/// The reader a printed routine reads from.
const READER: &str = "::sce_forge_runtime::codec::SceReader";

/// An expression, and whether it is an operation that a larger one has to
/// put in parentheses.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Expr {
    text: String,
    compound: bool,
}

impl Expr {
    fn atom(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            compound: false,
        }
    }

    /// The expression as an operand of a larger one.
    fn operand(&self) -> String {
        if self.compound {
            format!("({})", self.text)
        } else {
            self.text.clone()
        }
    }

    fn is_zero(&self) -> bool {
        self.text == "0"
    }
}

/// A constant, in hexadecimal.
fn hex(value: u64) -> String {
    format!("0x{value:X}")
}

/// The bits of `base` from `shift` under `mask`.
fn bits_of(base: Expr, shift: usize, mask: u64) -> Expr {
    if shift >= 64 || mask == 0 || base.is_zero() {
        return Expr::atom("0");
    }
    let shifted = if shift == 0 {
        base
    } else {
        Expr {
            text: format!("{} >> {shift}", base.operand()),
            compound: true,
        }
    };
    if mask == u64::MAX {
        shifted
    } else {
        Expr {
            text: format!("{} & {}", shifted.operand(), hex(mask)),
            compound: true,
        }
    }
}

/// Where a printed routine starts, what it takes and what it answers.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    name: String,
    params: usize,
    exports: Vec<usize>,
}

/// The printed lowering of a program in Rust: a function per routine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RustRoutines {
    text: String,
    entries: BTreeMap<usize, Entry>,
}

impl RustRoutines {
    /// The functions of `program`'s routines, each named `cross_<codec>`.
    pub(crate) fn of(program: &Program) -> Result<Self, Malformed> {
        let routines = Routines::of(program)?;
        let (arity, exports) = routines.interfaces();
        let mut slots = BTreeMap::new();
        let mut entries = BTreeMap::new();
        let mut names = BTreeSet::new();
        for routine in &routines.routines {
            let exported = exports.get(&routine.at).cloned().unwrap_or_default();
            let routine_slots = Slots::of(
                routine,
                arity.get(&routine.at).copied().unwrap_or(0),
                &exported,
            );
            let name = format!(
                "cross_{}",
                crate::filters::to_snake_case(routine.codec.clone())
            );
            if !names.insert(name.clone()) {
                return Err(Malformed(format!(
                    "two codecs' routines are both named `{name}`"
                )));
            }
            entries.insert(
                routine.at,
                Entry {
                    name,
                    params: routine_slots.params.len(),
                    exports: exported,
                },
            );
            slots.insert(routine.at, routine_slots);
        }
        let mut text = String::new();
        for routine in &routines.routines {
            let printer = Printer {
                entries: &entries,
                slots: &slots[&routine.at],
                lines: Vec::new(),
            };
            text.push_str(&printer.function(routine, &entries[&routine.at]));
        }
        Ok(Self { text, entries })
    }

    /// The functions, one after the other.
    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    /// The body `cross::hold` reads a frame of the routine at `at` by: the
    /// function where it takes nothing and answers nothing, a closure that
    /// calls it otherwise.
    pub(crate) fn body(&self, at: usize) -> Option<String> {
        let entry = self.entries.get(&at)?;
        Some(if entry.params == 0 && entry.exports.is_empty() {
            entry.name.clone()
        } else {
            format!("|r| {{ {}; }}", call_text(entry, &[]))
        })
    }
}

/// The call of `entry` with `inputs`, 0 for each it is not handed.
fn call_text(entry: &Entry, inputs: &[Expr]) -> String {
    if entry.params == 0 {
        format!("{}(r)", entry.name)
    } else {
        let args: Vec<String> = (0..entry.params)
            .map(|k| {
                inputs
                    .get(k)
                    .map_or_else(|| "0".to_string(), |e| e.text.clone())
            })
            .collect();
        format!("{}(r, [{}])", entry.name, args.join(", "))
    }
}

/// The printer of one routine's function.
struct Printer<'p> {
    entries: &'p BTreeMap<usize, Entry>,
    slots: &'p Slots,
    lines: Vec<String>,
}

impl Printer<'_> {
    fn line(&mut self, depth: usize, text: impl AsRef<str>) {
        self.lines
            .push(format!("{}{}", "    ".repeat(depth), text.as_ref()));
    }

    /// The value of `slot` where it is read.
    fn slot(&self, slot: usize) -> Expr {
        if self.slots.is_zero(slot) {
            Expr::atom("0")
        } else {
            Expr::atom(format!("s{slot}"))
        }
    }

    fn bits(&self, bits: Bits) -> Expr {
        bits_of(self.slot(bits.slot), bits.shift, bits.mask)
    }

    /// The inputs of `call`, `in_chain` where the call reads a chain's entry
    /// and so knows the identifier of the entry before.
    fn inputs(&self, call: &Call, in_chain: bool) -> Vec<Expr> {
        call.inputs
            .iter()
            .map(|input| match input {
                Input::Bits(bits) => self.bits(*bits),
                Input::Constant(value) => Expr::atom(hex(*value)),
                Input::Follows(id) if in_chain => {
                    Expr::atom(format!("u64::from(previous == Some({}))", hex(*id)))
                }
                Input::Follows(_) | Input::Zero => Expr::atom("0"),
            })
            .collect()
    }

    fn entry(&self, call: &Call) -> &Entry {
        &self.entries[&call.routine]
    }

    fn call(&self, call: &Call, in_chain: bool) -> String {
        call_text(self.entry(call), &self.inputs(call, in_chain))
    }

    /// The test a gate's clauses print as.
    fn condition(&self, clauses: &[Clause]) -> String {
        clauses
            .iter()
            .map(|c| {
                let bits = bits_of(self.slot(c.slot), 0, c.mask);
                format!("{} {} 0", bits.operand(), if c.set { "!=" } else { "==" })
            })
            .collect::<Vec<_>>()
            .join(" || ")
    }

    fn function(mut self, routine: &Routine, entry: &Entry) -> String {
        let params = if self.slots.params.is_empty() {
            String::new()
        } else {
            let names: Vec<String> = self
                .slots
                .params
                .iter()
                .enumerate()
                .map(|(s, read)| match (read, self.slots.mutable.contains(&s)) {
                    (false, _) => "_".to_string(),
                    (true, true) => format!("mut s{s}"),
                    (true, false) => format!("s{s}"),
                })
                .collect();
            format!(", [{}]: [u64; {}]", names.join(", "), names.len())
        };
        let answer = if entry.exports.is_empty() {
            String::new()
        } else {
            format!(" -> [u64; {}]", entry.exports.len())
        };
        // Every step a routine prints reads from the reader; one that prints
        // none does not name it.
        let reader = if self.slots.gates.iter().any(|g| *g != Gate::Never) {
            "r"
        } else {
            "_r"
        };
        let mut head = format!(
            "\n// The read past a frame of `{}` by its framing alone.\n#[allow(dead_code)]\nfn {}({reader}: &mut {READER}<'_>{params}){answer} {{\n",
            routine.codec, entry.name
        );
        if self.slots.picks {
            self.line(1, "let start = r.mark();");
        }
        for slot in self.slots.top.clone() {
            self.line(1, format!("let mut s{slot} = 0u64;"));
        }
        for (k, instruction) in routine.instructions.iter().enumerate() {
            match &self.slots.gates[k] {
                Gate::Never => {}
                Gate::Always => self.step(1, k, &instruction.step),
                Gate::When(clauses) => {
                    let condition = self.condition(clauses);
                    self.line(1, format!("if {condition} {{"));
                    self.step(2, k, &instruction.step);
                    self.line(1, "}");
                }
            }
        }
        if !entry.exports.is_empty() {
            let values: Vec<String> = entry.exports.iter().map(|s| self.slot(*s).text).collect();
            self.line(1, format!("[{}]", values.join(", ")));
        }
        for line in &self.lines {
            head.push_str(line);
            head.push('\n');
        }
        head.push_str("}\n");
        head
    }

    /// The statement that keeps `value` in `slot` as `keep` says, or reads
    /// past it.
    fn keep(&mut self, depth: usize, k: usize, slot: usize, value: Expr, reads: bool) {
        match self.slots.keeps[k] {
            Keep::Drop if reads => self.line(depth, format!("{};", value.text)),
            Keep::Drop => {}
            Keep::Assign => self.line(depth, format!("s{slot} = {};", value.text)),
            Keep::Declare => {
                let mutable = if self.slots.mutable.contains(&slot) {
                    "mut "
                } else {
                    ""
                };
                self.line(depth, format!("let {mutable}s{slot} = {};", value.text));
            }
        }
    }

    fn step(&mut self, depth: usize, k: usize, step: &Step) {
        match step {
            Step::Take(n) => self.line(depth, format!("{CROSS}::take(r, {n});")),
            Step::Pick {
                slot,
                at,
                bytes,
                order,
                shift,
                mask,
            } => {
                let picked = Expr::atom(format!("{CROSS}::pick(r, start, {at}, {bytes}, {order})"));
                self.keep(depth, k, *slot, bits_of(picked, *shift, *mask), false);
            }
            Step::Word { slot, bytes, order } => {
                let value = Expr::atom(format!("{CROSS}::fixed(r, {bytes}, {order})"));
                self.keep(depth, k, *slot, value, true);
            }
            Step::Int { quic, slot } => {
                let read = if *quic {
                    "r.read_quic_varint_u64()"
                } else {
                    "r.read_vle_u64()"
                };
                self.keep(depth, k, *slot, Expr::atom(read), true);
            }
            Step::Skip { length, addend } => {
                let length = self.bits(*length);
                let addend = if *addend == 0 {
                    "0".to_string()
                } else {
                    hex(*addend)
                };
                self.line(
                    depth,
                    format!("{CROSS}::skip(r, {}, {addend});", length.text),
                );
            }
            Step::Rest => self.line(depth, "r.take_rest();"),
            Step::Call(call) => {
                let text = self.call(call, false);
                self.line(depth, format!("{text};"));
            }
            Step::List { call, count } => {
                let count = count.map_or_else(
                    || "None".to_string(),
                    |c| format!("Some({})", self.bits(c).text),
                );
                let callee = self.entry(call);
                let entry = if callee.params == 0 && callee.exports.is_empty() {
                    callee.name.clone()
                } else {
                    format!("|r| {{ {}; }}", self.call(call, false))
                };
                self.line(depth, format!("{CROSS}::list(r, {count}, {entry});"));
            }
            Step::Chain { .. } => self.chain(depth, k, step),
            Step::Variant { tag, arms, other } => self.variant(depth, *tag, arms, other.as_ref()),
        }
    }

    /// A chain: each entry read by its routine, its identifier set where a
    /// watch waits for it, and its end bits answered.
    fn chain(&mut self, depth: usize, k: usize, step: &Step) {
        let Step::Chain {
            call,
            by_flag,
            end,
            id,
            watches,
        } = step
        else {
            return;
        };
        let (by_flag, end, id) = (*by_flag, *end, *id);
        let follows = call.inputs.iter().any(|i| matches!(i, Input::Follows(_)));
        let previous = if follows { "previous" } else { "_" };
        self.line(
            depth,
            format!("{CROSS}::chain(r, {by_flag}, |r, {previous}| {{"),
        );
        let callee = self.entry(call).clone();
        let read = self.call(call, true);
        let answered = |bits: Bits| -> Expr {
            match callee.exports.iter().position(|s| *s == bits.slot) {
                Some(at) => bits_of(Expr::atom(format!("entry[{at}]")), bits.shift, bits.mask),
                None => Expr::atom("0"),
            }
        };
        let end = if by_flag {
            answered(end)
        } else {
            Expr::atom("0")
        };
        let id = id.map(answered);
        let reads_entry =
            end.text.contains("entry[") || id.as_ref().is_some_and(|i| i.text.contains("entry["));
        if reads_entry {
            self.line(depth + 1, format!("let entry = {read};"));
        } else {
            self.line(depth + 1, format!("{read};"));
        }
        let answer_id = match id {
            Some(id) => {
                self.line(depth + 1, format!("let id = {};", id.text));
                let live = self.slots.watches[k].clone();
                for ((value, slot), on) in watches.iter().zip(live) {
                    if on {
                        self.line(depth + 1, format!("if id == {} {{", hex(*value)));
                        self.line(depth + 2, format!("s{slot} = 1;"));
                        self.line(depth + 1, "}");
                    }
                }
                "Some(id)"
            }
            None => "None",
        };
        self.line(depth + 1, format!("({}, {answer_id})", end.text));
        self.line(depth, "});");
    }

    /// A variant: the arm of the first value its tag equals, else its
    /// catch-all, else a refusal.
    fn variant(&mut self, depth: usize, tag: Tag, arms: &[(u64, Call)], other: Option<&Call>) {
        let peeks = matches!(tag, Tag::Peek { .. });
        let tag = match tag {
            Tag::Peek { shift, mask } => bits_of(Expr::atom("u64::from(r.peek_u8())"), shift, mask),
            Tag::Bits(bits) => self.bits(bits),
        };
        let otherwise = match other {
            Some(call) => format!("{};", self.call(call, false)),
            None => format!("{CROSS}::unnamed(r);"),
        };
        let mut seen = BTreeSet::new();
        let arms: Vec<(u64, String)> = arms
            .iter()
            .filter(|(value, _)| seen.insert(*value))
            .map(|(value, call)| (*value, format!("{};", self.call(call, false))))
            .collect();
        // A tag the routine knows to be 0, or a variant that names no arm:
        // the one call it makes, after the peek, which refuses an empty frame.
        if tag.is_zero() || arms.is_empty() {
            if peeks {
                self.line(depth, "r.peek_u8();");
            }
            let chosen = arms
                .iter()
                .find(|(v, _)| tag.is_zero() && *v == 0)
                .map_or(otherwise, |(_, call)| call.clone());
            self.line(depth, chosen);
            return;
        }
        self.line(depth, format!("match {} {{", tag.text));
        for (value, call) in arms {
            self.line(depth + 1, format!("{} => {{", hex(value)));
            self.line(depth + 2, call);
            self.line(depth + 1, "}");
        }
        self.line(depth + 1, "_ => {");
        self.line(depth + 2, otherwise);
        self.line(depth + 1, "}");
        self.line(depth, "}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A routine of a flags byte whose bit 0 gates a ZInt length and the bytes
    /// it counts, then a ZInt kept nowhere: the runtime's own `GATED` test.
    fn gated() -> Program {
        let words = vec![
            WORD | (1 << 32),
            ZINT | (1 << 8) | (1 << 16),
            1 << 8,
            1,
            SKIP | (1 << 8) | (1 << 16),
            1 << 8,
            1,
            u64::MAX,
            0,
            ZINT | (0xFF << 16),
            END,
        ];
        Program::of_words(words, &[("codec_gated", 0)])
    }

    fn printed(program: &Program) -> String {
        RustRoutines::of(program)
            .unwrap_or_else(|e| panic!("the words are a program: {e}"))
            .text()
            .to_string()
    }

    /// Where it turns red: a slot read under a gate is no local, the gate is
    /// not printed, or a value nothing reads is kept.
    #[test]
    fn a_gated_length_is_a_local_its_gate_tests() {
        let text = printed(&gated());
        let body = [
            "fn cross_codec_gated(r: &mut ::sce_forge_runtime::codec::SceReader<'_>) {",
            "    let mut s1 = 0u64;",
            "    let s0 = ::sce_forge_runtime::cross::fixed(r, 1, 0);",
            "    if (s0 & 0x1) != 0 {",
            "        s1 = r.read_vle_u64();",
            "    }",
            "    if (s0 & 0x1) != 0 {",
            "        ::sce_forge_runtime::cross::skip(r, s1, 0);",
            "    }",
            "    r.read_vle_u64();",
            "}",
        ]
        .join("\n");
        assert!(text.contains(&body), "{text}");
    }

    /// Where it turns red: a value no step reads is kept in a local, or a
    /// gate on a slot no step sets is printed as a test.
    #[test]
    fn a_value_nothing_reads_is_read_past_and_a_gate_on_an_unset_slot_is_decided() {
        let words = vec![
            // WORD slot 2, read by nothing.
            WORD | (2 << 16) | (1 << 32),
            // TAKE 3 where bit 0 of slot 5, never set, is set: never.
            TAKE | (1 << 8),
            5 | (1 << 8),
            1,
            3,
            // TAKE 4 where it is clear: always.
            TAKE | (1 << 8),
            5,
            1,
            4,
            END,
        ];
        let text = printed(&Program::of_words(words, &[("codec_plain", 0)]));
        assert!(
            text.contains("    ::sce_forge_runtime::cross::fixed(r, 1, 0);\n"),
            "{text}"
        );
        assert!(!text.contains("s2"), "{text}");
        assert!(!text.contains("take(r, 3)"), "{text}");
        assert!(
            text.contains("    ::sce_forge_runtime::cross::take(r, 4);\n"),
            "{text}"
        );
        assert!(!text.contains("if "), "{text}");
    }

    /// Where it turns red: a variant's dispatch tests another tag, or names
    /// another routine, than its words.
    #[test]
    fn a_peeked_variant_matches_its_tag_and_calls_each_arms_routine() {
        let words = vec![
            // At 0: VARIANT peeked, bits 0..5, one arm 0x3 to the routine at
            // 9 and a catch-all to the same.
            VARIANT | (1 << 16) | (1 << 24) | (1 << 32),
            0,
            0x1F,
            3,
            9,
            0,
            9,
            0,
            END,
            // At 9: TAKE 1.
            TAKE,
            1,
            END,
        ];
        let program = Program::of_words(words, &[("codec_request", 0), ("codec_body", 9)]);
        let text = printed(&program);
        let dispatch = [
            "    match u64::from(r.peek_u8()) & 0x1F {",
            "        0x3 => {",
            "            cross_codec_body(r);",
            "        }",
            "        _ => {",
            "            cross_codec_body(r);",
            "        }",
            "    }",
        ]
        .join("\n");
        assert!(text.contains(&dispatch), "{text}");
    }

    /// Where it turns red: a routine that reads nothing names the reader it
    /// does not read, which a build that denies warnings refuses.
    #[test]
    fn a_routine_of_no_step_names_no_reader() {
        let program = Program::of_words(vec![END], &[("codec_unit", 0)]);
        let text = printed(&program);
        assert!(
            text.contains(
                "fn cross_codec_unit(_r: &mut ::sce_forge_runtime::codec::SceReader<'_>) {\n}"
            ),
            "{text}"
        );
    }

    /// Where it turns red: an operation no interpreter knows is printed.
    #[test]
    fn an_unknown_operation_is_no_program() {
        let program = Program::of_words(vec![0xEE, END], &[("codec_bad", 0)]);
        assert!(RustRoutines::of(&program).is_err());
    }

    /// Where it turns red: a figure of the size model counts another term.
    #[test]
    fn the_figures_count_a_body_and_each_step_by_the_model() {
        let program = gated();
        let size = CrossingSize::of(&program, &SizeModel::THIRTY_TWO_BIT)
            .unwrap_or_else(|e| panic!("{e}"));
        let model = SizeModel::THIRTY_TWO_BIT;
        assert_eq!(
            size.printed,
            model.body + 4 * model.field_read + 2 * model.gate
        );
        assert_eq!(size.table, 8 * program.words.len() as u64 + INTERPRETER);
        assert!(CrossLowering::Smaller.prints(size));
        assert!(CrossLowering::Printed.prints(size));
        assert!(!CrossLowering::Table.prints(size));
    }
}
