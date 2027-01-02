// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The bytes of a component's program (docs/SCE_SUITE_IMAGE.md): each
//! instruction and statement a tag byte and its operands, each operator the
//! number of its place in the instruction set's tables.

use super::{Reader, Writer};
use crate::forge::expr::program_tree::{
    Class, Guard, Instr, Loop, Message, Stmt, TimerStart, BINARY_WORDS, CHECKED_OPS, UNARY_WORDS,
};
use crate::forge::ring_ops::VOCABULARY;
use crate::suite_image::program::{
    Block, Content, ImageProgram, StateProgram, TransitionProgram, VariableStart,
};
use crate::suite_image::template::{Comparison, ImageTemplate, Matcher};
use crate::suite_image::{malformed, ImageError};
use crate::test_component::snapshot::{SnapshotBranch, TemplateRef};
use crate::test_component::Verdict;

/// The deepest instruction or block a reader follows.
const MAX_DEPTH: usize = 256;

fn number_of<T: PartialEq>(table: impl Iterator<Item = T>, item: &T) -> Result<u8, ImageError> {
    table
        .enumerate()
        .find(|(_, held)| held == item)
        .and_then(|(number, _)| u8::try_from(number).ok())
        .ok_or_else(|| ImageError::Unsupported("an operator of no number".to_string()))
}

impl Writer {
    fn class(&mut self, class: Class) {
        let (kind, bits) = match class {
            Class::Bool => (0, 0),
            Class::Int {
                signed: false,
                bits,
            } => (1, bits),
            Class::Int { signed: true, bits } => (2, bits),
            Class::Float { bits } => (3, bits),
            Class::Text => (4, 0),
            Class::Bytes => (5, 0),
            Class::Value => (6, 0),
        };
        self.u8(kind);
        self.u8(bits);
    }

    fn instrs(&mut self, instrs: &[Instr]) -> Result<(), ImageError> {
        self.list(instrs, |w, instr| w.instr(instr))
    }

    fn optional_instr(&mut self, instr: Option<&Instr>) -> Result<(), ImageError> {
        self.option(instr, |w, instr| w.instr(instr))
    }

    fn instr(&mut self, instr: &Instr) -> Result<(), ImageError> {
        match instr {
            Instr::Bool(value) => {
                self.u8(0);
                self.flag(*value);
            }
            Instr::Int(class, value) => {
                self.u8(1);
                self.class(*class);
                self.i128(*value);
            }
            Instr::Real(class, text) => {
                self.u8(2);
                self.class(*class);
                self.string(text)?;
            }
            Instr::Text(text) => {
                self.u8(3);
                self.string(text)?;
            }
            Instr::Bytes(bytes) => {
                self.u8(4);
                self.count(bytes.len())?;
                self.out.extend_from_slice(bytes);
            }
            Instr::Null => self.u8(5),
            Instr::Name(name) => {
                self.u8(6);
                self.string(name)?;
            }
            Instr::Field(name) => {
                self.u8(7);
                self.string(name)?;
            }
            Instr::Payload => self.u8(8),
            Instr::Member(object, property) => {
                self.u8(9);
                self.instr(object)?;
                self.string(property)?;
            }
            Instr::Index(object, index) => {
                self.u8(10);
                self.instr(object)?;
                self.instr(index)?;
            }
            Instr::Utf8(source) => {
                self.u8(11);
                self.instr(source)?;
            }
            Instr::Unary(op, class, operand) => {
                self.u8(12);
                let number = number_of(UNARY_WORDS.iter().map(|(o, _)| *o), op)?;
                self.u8(number);
                self.class(*class);
                self.instr(operand)?;
            }
            Instr::Binary {
                op,
                operand,
                result,
                left,
                right,
            } => {
                self.u8(13);
                let number = number_of(BINARY_WORDS.iter().map(|(o, _)| *o), op)?;
                self.u8(number);
                self.class(*operand);
                self.class(*result);
                self.instr(left)?;
                self.instr(right)?;
            }
            Instr::Concat(left, right) => {
                self.u8(14);
                self.instr(left)?;
                self.instr(right)?;
            }
            Instr::Choose(condition, consequent, alternate) => {
                self.u8(15);
                self.instr(condition)?;
                self.instr(consequent)?;
                self.instr(alternate)?;
            }
            Instr::Otherwise(value, fallback) => {
                self.u8(16);
                self.instr(value)?;
                self.instr(fallback)?;
            }
            Instr::Total(op, class, operands) => {
                self.u8(17);
                let number = number_of(VOCABULARY.iter().map(|(_, o)| *o), op)?;
                self.u8(number);
                self.class(*class);
                self.instrs(operands)?;
            }
            Instr::Checked(op, class, operands) => {
                self.u8(18);
                let number = number_of(CHECKED_OPS.iter().copied(), op)?;
                self.u8(number);
                self.class(*class);
                self.instrs(operands)?;
            }
            Instr::Len(of) => {
                self.u8(19);
                self.instr(of)?;
            }
            Instr::Round(of) => {
                self.u8(20);
                self.instr(of)?;
            }
            Instr::Floor(of) => {
                self.u8(21);
                self.instr(of)?;
            }
            Instr::Call(callee, args) => {
                self.u8(22);
                self.instr(callee)?;
                self.instrs(args)?;
            }
            Instr::EmptyList => self.u8(23),
            Instr::Record(fields) => {
                self.u8(24);
                self.list(fields, |w, (name, value)| {
                    w.string(name)?;
                    w.instr(value)
                })?;
            }
            Instr::Bounded(value, capacity) => {
                self.u8(25);
                self.u32(*capacity);
                self.instr(value)?;
            }
            Instr::Guarded(value, failed) => {
                self.u8(26);
                self.instr(value)?;
                self.statements(failed)?;
            }
            Instr::Subject => self.u8(27),
            Instr::Parameter(name) => {
                self.u8(28);
                self.string(name)?;
            }
            Instr::List(elements) => {
                self.u8(29);
                self.instrs(elements)?;
            }
            Instr::Variant(variant, record) => {
                self.u8(30);
                self.string(variant)?;
                self.optional_instr(record.as_deref())?;
            }
            Instr::Apply(unit, args) => {
                self.u8(31);
                self.string(unit)?;
                self.instrs(args)?;
            }
            Instr::Replaced {
                source,
                index,
                octets,
            } => {
                self.u8(32);
                self.u32(*index);
                self.count(octets.len())?;
                self.out.extend_from_slice(octets);
                self.instr(source)?;
            }
        }
        Ok(())
    }

    fn statements(&mut self, statements: &[Stmt]) -> Result<(), ImageError> {
        self.list(statements, |w, statement| w.statement(statement))
    }

    fn statement(&mut self, statement: &Stmt) -> Result<(), ImageError> {
        match statement {
            Stmt::Assign(place, value) => {
                self.u8(0);
                self.instr(place)?;
                self.instr(value)?;
            }
            Stmt::Append {
                place,
                capacity,
                value,
                full,
            } => {
                self.u8(1);
                self.u32(*capacity);
                self.instr(place)?;
                self.instr(value)?;
                self.statements(full)?;
            }
            Stmt::Clear(place) => {
                self.u8(2);
                self.instr(place)?;
            }
            Stmt::Log(label, value) => {
                self.u8(3);
                self.string(label)?;
                self.optional_instr(value.as_ref())?;
            }
            Stmt::SetVerdict(verdict, reason) => {
                self.u8(4);
                let number = number_of(Verdict::ALL.into_iter(), verdict)?;
                self.u8(number);
                self.optional_instr(reason.as_ref())?;
            }
            Stmt::StartTimer(timer, start) => {
                self.u8(5);
                self.string(timer)?;
                match start {
                    TimerStart::Default => self.u8(0),
                    TimerStart::Micros(micros) => {
                        self.u8(1);
                        self.i128(i128::from(*micros));
                    }
                    TimerStart::Seconds(numerator, denominator) => {
                        self.u8(2);
                        self.instr(numerator)?;
                        self.instr(denominator)?;
                    }
                }
            }
            Stmt::StopTimer(timer) => {
                self.u8(6);
                self.string(timer)?;
            }
            Stmt::DynamicError(why) => {
                self.u8(7);
                self.string(why)?;
            }
            Stmt::Raise(reason, message) => {
                self.u8(8);
                self.string(reason)?;
                self.string(message)?;
            }
            Stmt::Receiving { statement, failed } => {
                self.u8(9);
                self.statements(statement)?;
                self.statements(failed)?;
            }
            Stmt::ConditionFailed(ordinal) => {
                self.u8(10);
                self.u32(*ordinal);
            }
            Stmt::BindMessage => self.u8(11),
        }
        Ok(())
    }

    fn block(&mut self, block: &Block) -> Result<(), ImageError> {
        self.list(block, |w, content| match content {
            Content::Statement(statement) => {
                w.u8(0);
                w.statement(statement)
            }
            Content::If { arms, otherwise } => {
                w.u8(1);
                w.list(arms, |w, (condition, block)| {
                    w.instr(condition)?;
                    w.block(block)
                })?;
                w.block(otherwise)
            }
            Content::Foreach { head, body } => {
                w.u8(3);
                w.string(&head.item)?;
                w.option(head.index.as_ref(), |w, index| w.string(index))?;
                w.instr(&head.list)?;
                w.block(body)
            }
            Content::Send { port, message } => {
                w.u8(2);
                w.string(port)?;
                w.string(&message.unit)?;
                w.string(&message.event)?;
                w.instrs(&message.args)
            }
        })
    }

    fn template(&mut self, template: &TemplateRef) -> Result<(), ImageError> {
        self.string(&template.alias)?;
        self.string(&template.unit)?;
        self.string(&template.event)?;
        self.strings_list(&template.args)?;
        self.option(template.octets.as_ref(), |w, &octets| {
            w.u32(octets);
            Ok(())
        })
    }

    fn branch(&mut self, branch: &SnapshotBranch) -> Result<(), ImageError> {
        match branch {
            SnapshotBranch::Receive { port, template } => {
                self.u8(0);
                self.string(port)?;
                self.option(template.as_ref(), |w, template| w.template(template))
            }
            SnapshotBranch::Timeout { timer } => {
                self.u8(1);
                self.string(timer)
            }
            SnapshotBranch::Done { ptc } => {
                self.u8(2);
                self.string(ptc)
            }
        }
    }

    fn matchers(&mut self, matchers: &[Matcher]) -> Result<(), ImageError> {
        self.list(matchers, |w, matcher| w.matcher(matcher))
    }

    fn comparison(&mut self, comparison: Comparison) {
        self.u8(match comparison {
            Comparison::Equal => 0,
            Comparison::AtLeast => 1,
            Comparison::AtMost => 2,
        });
    }

    fn matcher(&mut self, matcher: &Matcher) -> Result<(), ImageError> {
        match matcher {
            Matcher::True => self.u8(0),
            Matcher::Compare {
                at,
                comparison,
                with,
            } => {
                self.u8(1);
                self.comparison(*comparison);
                self.instr(at)?;
                self.instr(with)?;
            }
            Matcher::Count {
                at,
                comparison,
                count,
                characters,
            } => {
                self.u8(2);
                self.comparison(*comparison);
                self.u32(*count);
                self.flag(*characters);
                self.instr(at)?;
            }
            Matcher::Template { unit, at, args } => {
                self.u8(3);
                self.string(unit)?;
                self.instr(at)?;
                self.instrs(args)?;
            }
            Matcher::Absent(at) => {
                self.u8(4);
                self.instr(at)?;
            }
            Matcher::Present(at, then) => {
                self.u8(5);
                self.instr(at)?;
                self.matcher(then)?;
            }
            Matcher::AbsentOr(at, then) => {
                self.u8(6);
                self.instr(at)?;
                self.matcher(then)?;
            }
            Matcher::Case {
                at,
                variant,
                record,
            } => {
                self.u8(7);
                self.instr(at)?;
                self.string(variant)?;
                self.option(record.as_deref(), |w, then| w.matcher(then))?;
            }
            Matcher::All(parts) => {
                self.u8(8);
                self.matchers(parts)?;
            }
            Matcher::Any(parts) => {
                self.u8(9);
                self.matchers(parts)?;
            }
            Matcher::Not(part) => {
                self.u8(10);
                self.matcher(part)?;
            }
        }
        Ok(())
    }

    /// One template of the suite.
    pub(super) fn template_table(&mut self, template: &ImageTemplate) -> Result<(), ImageError> {
        self.string(&template.name)?;
        self.u32(template.ty);
        self.list(&template.parameters, |w, (name, ty)| {
            w.string(name)?;
            w.u32(*ty);
            Ok(())
        })?;
        self.matcher(&template.matcher)?;
        self.optional_instr(template.value.as_ref())
    }

    /// One component's program, written after its rows.
    pub(super) fn program(&mut self, program: &ImageProgram) -> Result<(), ImageError> {
        self.list(&program.variables, |w, (name, start)| {
            w.string(name)?;
            match start {
                VariableStart::Value(value) => {
                    w.u8(0);
                    w.instr(value)
                }
                VariableStart::Parameter(ty) => {
                    w.u8(1);
                    w.u32(*ty);
                    Ok(())
                }
            }
        })?;
        self.list(&program.states, |w, state| {
            w.list(&state.entry, |w, block| w.block(block))?;
            w.list(&state.exit, |w, block| w.block(block))
        })?;
        self.list(&program.transitions, |w, transition| {
            w.optional_instr(transition.guard.condition.as_ref())?;
            w.option(transition.guard.matched.as_ref(), |w, values| {
                w.instrs(values)
            })?;
            w.option(transition.branch.as_ref(), |w, branch| w.branch(branch))?;
            w.statements(&transition.take)?;
            w.block(&transition.content)
        })
    }
}

impl Reader<'_> {
    fn class(&mut self) -> Result<Class, ImageError> {
        let kind = self.u8()?;
        let bits = self.u8()?;
        let int = matches!(bits, 8 | 16 | 32 | 64);
        match kind {
            0 if bits == 0 => Ok(Class::Bool),
            1 | 2 if int => Ok(Class::Int {
                signed: kind == 2,
                bits,
            }),
            3 if matches!(bits, 32 | 64) => Ok(Class::Float { bits }),
            4 if bits == 0 => Ok(Class::Text),
            5 if bits == 0 => Ok(Class::Bytes),
            6 if bits == 0 => Ok(Class::Value),
            _ => Err(malformed("a class the instruction set does not hold")),
        }
    }

    fn numbered<T: Copy>(&mut self, table: &[T]) -> Result<T, ImageError> {
        let number = usize::from(self.u8()?);
        table
            .get(number)
            .copied()
            .ok_or_else(|| malformed("an operator the instruction set does not hold"))
    }

    fn below(depth: usize) -> Result<usize, ImageError> {
        if depth >= MAX_DEPTH {
            return Err(malformed(
                "a program nested past the depth a reader follows",
            ));
        }
        Ok(depth + 1)
    }

    fn instrs(&mut self, depth: usize) -> Result<Vec<Instr>, ImageError> {
        self.list(|r| r.instr(depth))
    }

    fn boxed(&mut self, depth: usize) -> Result<Box<Instr>, ImageError> {
        self.instr(depth).map(Box::new)
    }

    fn instr(&mut self, depth: usize) -> Result<Instr, ImageError> {
        let depth = Self::below(depth)?;
        Ok(match self.u8()? {
            0 => Instr::Bool(self.flag()?),
            1 => Instr::Int(self.class()?, self.i128()?),
            2 => Instr::Real(self.class()?, self.string()?),
            3 => Instr::Text(self.string()?),
            4 => {
                let length = self.u32()? as usize;
                Instr::Bytes(self.take(length)?.to_vec())
            }
            5 => Instr::Null,
            6 => Instr::Name(self.string()?),
            7 => Instr::Field(self.string()?),
            8 => Instr::Payload,
            9 => {
                let object = self.boxed(depth)?;
                Instr::Member(object, self.string()?)
            }
            10 => Instr::Index(self.boxed(depth)?, self.boxed(depth)?),
            11 => Instr::Utf8(self.boxed(depth)?),
            12 => {
                let ops: Vec<_> = UNARY_WORDS.iter().map(|(op, _)| *op).collect();
                let op = self.numbered(&ops)?;
                let class = self.class()?;
                Instr::Unary(op, class, self.boxed(depth)?)
            }
            13 => {
                let ops: Vec<_> = BINARY_WORDS.iter().map(|(op, _)| *op).collect();
                let op = self.numbered(&ops)?;
                let operand = self.class()?;
                let result = self.class()?;
                Instr::Binary {
                    op,
                    operand,
                    result,
                    left: self.boxed(depth)?,
                    right: self.boxed(depth)?,
                }
            }
            14 => Instr::Concat(self.boxed(depth)?, self.boxed(depth)?),
            15 => Instr::Choose(self.boxed(depth)?, self.boxed(depth)?, self.boxed(depth)?),
            16 => Instr::Otherwise(self.boxed(depth)?, self.boxed(depth)?),
            17 => {
                let ops: Vec<_> = VOCABULARY.iter().map(|(_, op)| *op).collect();
                let op = self.numbered(&ops)?;
                let class = self.class()?;
                let operands = self.instrs(depth)?;
                if operands.len() != op.arity() {
                    return Err(malformed("an operation of the wrong number of operands"));
                }
                Instr::Total(op, class, operands)
            }
            18 => {
                let op = self.numbered(&CHECKED_OPS)?;
                let class = self.class()?;
                Instr::Checked(op, class, self.instrs(depth)?)
            }
            19 => Instr::Len(self.boxed(depth)?),
            20 => Instr::Round(self.boxed(depth)?),
            21 => Instr::Floor(self.boxed(depth)?),
            22 => {
                let callee = self.boxed(depth)?;
                Instr::Call(callee, self.instrs(depth)?)
            }
            23 => Instr::EmptyList,
            24 => Instr::Record(self.list(|r| Ok((r.string()?, r.instr(depth)?)))?),
            25 => {
                let capacity = self.u32()?;
                Instr::Bounded(self.boxed(depth)?, capacity)
            }
            26 => {
                let value = self.boxed(depth)?;
                Instr::Guarded(value, self.statements(depth)?)
            }
            27 => Instr::Subject,
            28 => Instr::Parameter(self.string()?),
            29 => Instr::List(self.instrs(depth)?),
            30 => {
                let variant = self.string()?;
                Instr::Variant(variant, self.option(|r| r.boxed(depth))?)
            }
            31 => {
                let unit = self.string()?;
                Instr::Apply(unit, self.instrs(depth)?)
            }
            32 => {
                let index = self.u32()?;
                let length = self.u32()? as usize;
                let octets = self.take(length)?.to_vec();
                Instr::Replaced {
                    source: self.boxed(depth)?,
                    index,
                    octets,
                }
            }
            _ => return Err(malformed("an instruction the set does not hold")),
        })
    }

    fn statements(&mut self, depth: usize) -> Result<Vec<Stmt>, ImageError> {
        self.list(|r| r.statement(depth))
    }

    fn statement(&mut self, depth: usize) -> Result<Stmt, ImageError> {
        let depth = Self::below(depth)?;
        Ok(match self.u8()? {
            0 => Stmt::Assign(self.instr(depth)?, self.instr(depth)?),
            1 => {
                let capacity = self.u32()?;
                Stmt::Append {
                    capacity,
                    place: self.instr(depth)?,
                    value: self.instr(depth)?,
                    full: self.statements(depth)?,
                }
            }
            2 => Stmt::Clear(self.instr(depth)?),
            3 => {
                let label = self.string()?;
                Stmt::Log(label, self.option(|r| r.instr(depth))?)
            }
            4 => {
                let verdict = self.numbered(&Verdict::ALL)?;
                Stmt::SetVerdict(verdict, self.option(|r| r.instr(depth))?)
            }
            5 => {
                let timer = self.string()?;
                let start = match self.u8()? {
                    0 => TimerStart::Default,
                    1 => TimerStart::Micros(
                        u64::try_from(self.i128()?)
                            .map_err(|_| malformed("a duration that is no microsecond count"))?,
                    ),
                    2 => TimerStart::Seconds(self.instr(depth)?, self.instr(depth)?),
                    _ => return Err(malformed("a timer started in no way")),
                };
                Stmt::StartTimer(timer, start)
            }
            6 => Stmt::StopTimer(self.string()?),
            7 => Stmt::DynamicError(self.string()?),
            8 => Stmt::Raise(self.string()?, self.string()?),
            9 => Stmt::Receiving {
                statement: self.statements(depth)?,
                failed: self.statements(depth)?,
            },
            10 => Stmt::ConditionFailed(self.u32()?),
            11 => Stmt::BindMessage,
            _ => return Err(malformed("a statement the set does not hold")),
        })
    }

    fn block(&mut self, depth: usize) -> Result<Block, ImageError> {
        let depth = Self::below(depth)?;
        self.list(|r| {
            Ok(match r.u8()? {
                0 => Content::Statement(r.statement(depth)?),
                1 => {
                    let arms = r.list(|r| Ok((r.instr(depth)?, r.block(depth)?)))?;
                    Content::If {
                        arms,
                        otherwise: r.block(depth)?,
                    }
                }
                2 => Content::Send {
                    port: r.string()?,
                    message: Message {
                        unit: r.string()?,
                        event: r.string()?,
                        args: r.instrs(depth)?,
                    },
                },
                3 => {
                    let item = r.string()?;
                    let index = r.option(Reader::string)?;
                    let list = r.instr(depth)?;
                    Content::Foreach {
                        head: Loop { item, index, list },
                        body: r.block(depth)?,
                    }
                }
                _ => return Err(malformed("a step of content the set does not hold")),
            })
        })
    }

    fn template(&mut self) -> Result<TemplateRef, ImageError> {
        Ok(TemplateRef {
            alias: self.string()?,
            unit: self.string()?,
            event: self.string()?,
            args: self.strings_list()?,
            octets: self.option(Self::u32)?,
        })
    }

    fn branch(&mut self) -> Result<SnapshotBranch, ImageError> {
        Ok(match self.u8()? {
            0 => SnapshotBranch::Receive {
                port: self.string()?,
                template: self.option(Self::template)?,
            },
            1 => SnapshotBranch::Timeout {
                timer: self.string()?,
            },
            2 => SnapshotBranch::Done {
                ptc: self.string()?,
            },
            _ => return Err(malformed("a branch of no kind")),
        })
    }

    fn comparison(&mut self) -> Result<Comparison, ImageError> {
        match self.u8()? {
            0 => Ok(Comparison::Equal),
            1 => Ok(Comparison::AtLeast),
            2 => Ok(Comparison::AtMost),
            _ => Err(malformed("a comparison that is none")),
        }
    }

    fn matchers(&mut self, depth: usize) -> Result<Vec<Matcher>, ImageError> {
        self.list(|r| r.matcher(depth))
    }

    fn matcher(&mut self, depth: usize) -> Result<Matcher, ImageError> {
        let depth = Self::below(depth)?;
        Ok(match self.u8()? {
            0 => Matcher::True,
            1 => {
                let comparison = self.comparison()?;
                Matcher::Compare {
                    comparison,
                    at: self.instr(depth)?,
                    with: self.instr(depth)?,
                }
            }
            2 => {
                let comparison = self.comparison()?;
                let count = self.u32()?;
                let characters = self.flag()?;
                Matcher::Count {
                    at: self.instr(depth)?,
                    comparison,
                    count,
                    characters,
                }
            }
            3 => Matcher::Template {
                unit: self.string()?,
                at: self.instr(depth)?,
                args: self.instrs(depth)?,
            },
            4 => Matcher::Absent(self.instr(depth)?),
            5 => Matcher::Present(self.instr(depth)?, Box::new(self.matcher(depth)?)),
            6 => Matcher::AbsentOr(self.instr(depth)?, Box::new(self.matcher(depth)?)),
            7 => Matcher::Case {
                at: self.instr(depth)?,
                variant: self.string()?,
                record: self.option(|r| r.matcher(depth).map(Box::new))?,
            },
            8 => Matcher::All(self.matchers(depth)?),
            9 => Matcher::Any(self.matchers(depth)?),
            10 => Matcher::Not(Box::new(self.matcher(depth)?)),
            _ => return Err(malformed("a matcher the set does not hold")),
        })
    }

    /// One template of the suite, as [`Writer::template_table`] writes it.
    pub(super) fn template_table(&mut self) -> Result<ImageTemplate, ImageError> {
        Ok(ImageTemplate {
            name: self.string()?,
            ty: self.u32()?,
            parameters: self.list(|r| Ok((r.string()?, r.u32()?)))?,
            matcher: self.matcher(0)?,
            value: self.option(|r| r.instr(0))?,
        })
    }

    /// One component's program, as [`Writer::program`] writes it.
    pub(super) fn program(&mut self) -> Result<ImageProgram, ImageError> {
        Ok(ImageProgram {
            variables: self.list(|r| {
                let name = r.string()?;
                let start = match r.u8()? {
                    0 => VariableStart::Value(r.instr(0)?),
                    1 => VariableStart::Parameter(r.u32()?),
                    _ => return Err(malformed("a variable that starts in no way known")),
                };
                Ok((name, start))
            })?,
            states: self.list(|r| {
                Ok(StateProgram {
                    entry: r.list(|r| r.block(0))?,
                    exit: r.list(|r| r.block(0))?,
                })
            })?,
            transitions: self.list(|r| {
                Ok(TransitionProgram {
                    guard: Guard {
                        condition: r.option(|r| r.instr(0))?,
                        matched: r.option(|r| r.instrs(0))?,
                    },
                    branch: r.option(Self::branch)?,
                    take: r.statements(0)?,
                    content: r.block(0)?,
                })
            })?,
        })
    }
}
