// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The behaviour program of a component in a suite image (docs/adr/0242, D3):
//! the values its variables start at and, for each block of executable content
//! and each transition, the instructions the evaluator runs. The rows of
//! [`super::ImageComponent`] say what selects a transition and what it leaves
//! and enters; this says what runs.
//!
//! [`ImageProgram::of`] reads the model the static lowering wrote for
//! [`ProgramTarget`](crate::forge::static_lowering::program::ProgramTarget), in
//! whose slots every statement and condition stands as a form of the
//! instruction set. Anything it finds no form for refuses the component by
//! name.

use crate::document_tables::{DocumentTables, TransitionOrigin};
use crate::forge::expr::program_tree::{Guard, Instr, Loop, Message, Stmt};
use crate::forge::static_lowering::StaticLowering;
use crate::model::{Action, SCXMLModel};
use crate::test_component::snapshot::SnapshotBranch;

/// One step of a block of executable content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Content {
    Statement(Stmt),
    /// An `<if>`: its conditions in order, each with its block, and the block of
    /// its `<else>`.
    If {
        arms: Vec<(Instr, Vec<Content>)>,
        otherwise: Vec<Content>,
    },
    /// A `<foreach>`: the block runs once for each element of the list as it
    /// is when the loop begins.
    Foreach {
        head: Loop,
        body: Vec<Content>,
    },
    /// A `<send>` of the template's value to a port.
    Send {
        port: String,
        message: Message,
    },
}

/// A block of executable content.
pub type Block = Vec<Content>;

/// What runs in one state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StateProgram {
    pub entry: Vec<Block>,
    pub exit: Vec<Block>,
}

/// What runs on one transition, by its number in the component's rows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TransitionProgram {
    pub guard: Guard,
    /// What the round's snapshot must show and taking removes.
    pub branch: Option<SnapshotBranch>,
    /// Run as the branch is taken, before any state is left.
    pub take: Vec<Stmt>,
    pub content: Block,
}

/// What a variable of a component starts at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VariableStart {
    /// The value of the instruction.
    Value(Instr),
    /// The suite's value of the module parameter of the variable's name, read
    /// as a value of the type of the number given.
    Parameter(u32),
}

/// A component's behaviour.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImageProgram {
    /// Each variable, in declaration order, with what it starts at.
    pub variables: Vec<(String, VariableStart)>,
    /// One per state, in the order of the component's state rows.
    pub states: Vec<StateProgram>,
    /// One per transition, in the order of its transition rows.
    pub transitions: Vec<TransitionProgram>,
}

fn unwritten(what: &str, text: &str) -> String {
    format!("{what} `{text}` is not a form of the instruction set of a suite image")
}

fn instr(what: &str, text: &str) -> Result<Instr, String> {
    Instr::parse(text).ok_or_else(|| unwritten(what, text))
}

fn statements(what: &str, text: &str) -> Result<Vec<Stmt>, String> {
    Stmt::parse_all(text).ok_or_else(|| unwritten(what, text))
}

fn block(actions: &[Action]) -> Result<Block, String> {
    let mut out = Vec::with_capacity(actions.len());
    for action in actions {
        match action.action_type.as_str() {
            "if" => {
                let (written, otherwise) = action.lowered_if_arms();
                let arms = written
                    .into_iter()
                    .map(|(cond, actions)| Ok((instr("the condition", cond)?, block(actions)?)))
                    .collect::<Result<Vec<_>, String>>()?;
                out.push(Content::If {
                    arms,
                    otherwise: block(otherwise)?,
                });
            }
            "send" if !action.native_message.is_empty() => {
                let message = Message::parse(&action.native_message)
                    .ok_or_else(|| unwritten("the message", &action.native_message))?;
                out.push(Content::Send {
                    port: action.target.clone(),
                    message,
                });
            }
            "foreach" if !action.native_loop.is_empty() => {
                if !action.native_code.is_empty() {
                    return Err(
                        "a <foreach> over a list held at a key has no instruction in a \
                         suite image yet"
                            .to_string(),
                    );
                }
                out.push(Content::Foreach {
                    head: Loop::parse(&action.native_loop)
                        .ok_or_else(|| unwritten("the loop", &action.native_loop))?,
                    body: block(&action.actions)?,
                });
            }
            other => {
                if action.native_code.is_empty() {
                    return Err(format!(
                        "a <{other}> has no instruction in a suite image yet"
                    ));
                }
                out.extend(
                    statements("the statement", &action.native_code)?
                        .into_iter()
                        .map(Content::Statement),
                );
            }
        }
    }
    Ok(out)
}

impl ImageProgram {
    /// The program of `model`, lowered in place for `ProgramTarget`, whose
    /// `lowering` holds its variables' starting values; `parameter_type`
    /// answers the type of the module parameter a variable of the name starts
    /// at, by its number in the image. The error names what has no instruction.
    pub fn of(
        model: &SCXMLModel,
        lowering: &StaticLowering,
        parameter_type: &mut dyn FnMut(&str) -> Result<u32, String>,
    ) -> Result<Self, String> {
        let tables = DocumentTables::of(model).map_err(|e| e.to_string())?;
        let parameters: &[String] = model
            .test_component
            .as_ref()
            .map_or(&[], |profile| &profile.module_parameters);
        let variables = lowering
            .fields
            .iter()
            .map(|field| {
                let start = if parameters.contains(&field.id) {
                    VariableStart::Parameter(parameter_type(&field.id)?)
                } else {
                    VariableStart::Value(instr("the starting value", &field.init)?)
                };
                Ok((field.id.clone(), start))
            })
            .collect::<Result<Vec<_>, String>>()?;

        let state = |id: u16| &model.states[&tables.states[usize::from(id)].id];
        let states = (0..tables.states.len())
            .map(|number| {
                let held = &model.states[&tables.states[number].id];
                let blocks = |list: &[Vec<Action>]| {
                    list.iter()
                        .map(|actions| block(actions))
                        .collect::<Result<Vec<_>, _>>()
                };
                Ok(StateProgram {
                    entry: blocks(&held.on_entry_blocks)?,
                    exit: blocks(&held.on_exit_blocks)?,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;

        let transitions = tables
            .transitions
            .iter()
            .map(|row| {
                Ok(match row.origin {
                    TransitionOrigin::Written { index_in_source } => {
                        let source = row.source.ok_or("a written transition of no state")?;
                        let written = &state(source).transitions[usize::from(index_in_source)];
                        TransitionProgram {
                            guard: Guard::parse(&written.native_guard)
                                .ok_or_else(|| unwritten("the guard", &written.native_guard))?,
                            branch: written.snapshot_branch.clone(),
                            take: statements("the taking", &written.native_take)?,
                            content: block(&written.actions)?,
                        }
                    }
                    TransitionOrigin::Initial => {
                        let source = row.source.ok_or("an initial transition of no state")?;
                        TransitionProgram {
                            content: block(&state(source).initial_transition_actions)?,
                            ..TransitionProgram::default()
                        }
                    }
                    TransitionOrigin::HistoryDefault(_) => {
                        return Err("a <history> has no instruction in a suite image".to_string())
                    }
                    TransitionOrigin::Document => TransitionProgram::default(),
                })
            })
            .collect::<Result<Vec<_>, String>>()?;

        Ok(Self {
            variables,
            states,
            transitions,
        })
    }
}
