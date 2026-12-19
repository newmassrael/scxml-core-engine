// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The functions a machine of rows is printed as beside its policy's hooks,
//! and the call that takes each effect (docs/adr/0168, decision 2 and the
//! amendment of 2026-12-19).
//!
//! An effect calls the hooks its exits run, its transition's content and the
//! hooks its entries run, and stores the state it leaves the machine in. A
//! chain of exits or a path of entries that runs two hooks or more is one
//! function the effects call; one that runs a single hook is that hook,
//! called where the chain or the path would be. The effects whose calls are
//! the same but for the content are one shell: a function that makes those
//! calls and runs, between the exits and the entries, the content its caller
//! selects. That is procedural abstraction with the content as its parameter,
//! defunctionalised (Reynolds, "Definitional interpreters for higher-order
//! programming languages", 1972): the selector is first-order data, and the
//! shell calls each content by name, so a stack bound follows every call it
//! makes (docs/adr/0136). A shell of one content takes no selector.

use super::{Effect, EffectPlan, PlanFinal};
use crate::document_tables::{DocumentTables, PathStep};
use crate::model::{SCXMLModel, State};

/// What the policy's hooks run for each state of a machine printed as its
/// own transition body, read from the lowered model as the engine's hooks
/// read it: one reading for both plans (docs/adr/0168, stages 2 and 3), so
/// the hooks a printed body calls are chosen alike in each.
#[derive(Clone, Copy)]
pub struct StateHooks<'m> {
    /// The lowered model.
    pub model: &'m SCXMLModel,
    /// Its tables.
    pub tables: &'m DocumentTables,
    /// The plan's `<final>`s whose entry does more than their `<onentry>`.
    pub finals: &'m [PlanFinal],
    /// The plan's states that invoke.
    pub invoking: &'m [u16],
}

impl<'m> StateHooks<'m> {
    fn state_of(&self, state: u16) -> Option<&'m State> {
        let row = self.tables.states.get(usize::from(state))?;
        self.model.states.get(row.id.as_str())
    }

    /// Whether `state` is a `<final>` whose entry raises a done event,
    /// evaluates `<donedata>` or may complete a `<parallel>`, which it does in
    /// the hook of its entry, after its `<onentry>`, as the engine's entry hook
    /// does (docs/adr/0168, stage 2, step 4).
    pub fn finishes(&self, state: u16) -> bool {
        self.finals
            .iter()
            .any(|plan_final| plan_final.state == state)
    }

    /// Whether the entry of `state` runs a hook: its `<onentry>`, or what a
    /// `<final>` does after it ([`finishes`](Self::finishes)).
    pub fn enters(&self, state: u16) -> bool {
        self.finishes(state)
            || self
                .state_of(state)
                .is_some_and(|s| s.on_entry_blocks.iter().any(|block| !block.is_empty()))
    }

    /// Whether `state` invokes: it defers its invocations in its entry and
    /// cancels them in its exit, as the engine's hooks do (docs/adr/0168,
    /// stage 2, step 5).
    pub fn invokes(&self, state: u16) -> bool {
        self.invoking.contains(&state)
    }

    /// Whether the exit of `state` runs a hook: its `<onexit>`, or the cancel
    /// of its invocations.
    pub fn exits(&self, state: u16) -> bool {
        self.invokes(state)
            || self
                .state_of(state)
                .is_some_and(|s| s.on_exit_blocks.iter().any(|block| !block.is_empty()))
    }

    /// Whether `state` has `<initial>` content, which its entry by default
    /// runs.
    pub fn initial(&self, state: u16) -> bool {
        self.state_of(state)
            .is_some_and(|s| !s.initial_transition_actions.is_empty())
    }
}

/// One state of a path of entries whose entry runs a hook, and the hooks it
/// runs, in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntryCall {
    /// Its `StateId`.
    pub state: u16,
    /// Whether its `<onentry>` runs ([`StateHooks::enters`]).
    pub enter: bool,
    /// Whether its `<initial>` content runs: it is entered by default, and
    /// has some.
    pub initial: bool,
    /// Whether it defers its invocations.
    pub invokes: bool,
}

/// How the exits of an effect, or of a stop, are run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitsCall {
    /// The exit hook of the one state of the chain whose exit runs one.
    Hook(u16),
    /// The function of a chain of two hooks or more, by its place in
    /// [`Shells::exit_chains`].
    Chain(usize),
}

/// How the entries of an effect are run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntriesCall {
    /// The `<onentry>` hook of the one state of the path that runs a hook,
    /// which runs nothing else.
    Enter(u16),
    /// The `<initial>` content of the one state of the path that runs a hook,
    /// which runs nothing else.
    Initial(u16),
    /// The function of a path of more, by its place in
    /// [`Shells::entry_paths`].
    Path(usize),
}

/// One function the effects whose calls are the same but for their content
/// share: its calls, in Appendix D's order, and the contents it runs between
/// its exits and its entries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shell<C> {
    /// Its exits, `None` where no state it exits runs a hook.
    pub exits: Option<ExitsCall>,
    /// Its entries, `None` where no state it enters runs a hook.
    pub entries: Option<EntriesCall>,
    /// The atomic state the machine is in afterwards.
    pub next: u16,
    /// Whether [`next`](Self::next) ends the run ([`Effect::ends`]).
    pub ends: bool,
    /// What the end of the run exits: the stop of [`next`](Self::next),
    /// `None` where the run does not end or that runs no hook.
    pub end_exits: Option<ExitsCall>,
    /// Its arms: the content each runs, `None` for an effect whose transition
    /// has none, distinct and in ascending order. A shell of more than one is
    /// told which by its caller ([`selects`](Self::selects)).
    pub arms: Vec<Option<C>>,
}

impl<C> Shell<C> {
    /// Whether its caller selects its arm: it has more than one.
    pub fn selects(&self) -> bool {
        self.arms.len() > 1
    }
}

/// The call that takes an effect: its shell, and the arm of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShellCall {
    /// The shell, by its place in [`Shells::shells`].
    pub shell: usize,
    /// The arm, by its place in the shell's [`arms`](Shell::arms).
    pub arm: usize,
}

/// The functions a plan of rows is printed as beside the policy's hooks, and
/// the call of each effect and each stop, with each content named by `C`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shells<C> {
    /// Each distinct chain of two exit hooks or more, the states in exit
    /// order, in the order the effects and the stops meet them.
    pub exit_chains: Vec<Vec<u16>>,
    /// Each distinct path of entries that runs more than one hook, or defers
    /// an invocation, in the order the effects meet them.
    pub entry_paths: Vec<Vec<EntryCall>>,
    /// The shells, in the order the effects meet them, the initial entry's
    /// last.
    pub shells: Vec<Shell<C>>,
    /// The call of each effect of the plan, by its place in
    /// [`EffectPlan::effects`].
    pub effects: Vec<ShellCall>,
    /// The call of the entry into the initial configuration.
    pub initial: ShellCall,
    /// What stopping the machine exits in each of its states, by its place in
    /// [`EffectPlan::states`].
    pub stops: Vec<Option<ExitsCall>>,
}

impl<C: Clone + Ord> Shells<C> {
    /// The functions of `plan`, whose states run the hooks `hooks` reads, and
    /// whose effects run the content `content` names: the one place the
    /// printed body's sharing is decided (docs/adr/0168, the amendment of
    /// 2026-12-19).
    pub fn of(
        plan: &EffectPlan,
        hooks: &StateHooks<'_>,
        mut content: impl FnMut(&Effect) -> Option<C>,
    ) -> Self {
        let mut pools = Pools::default();
        let mut keys: Vec<Calls> = Vec::new();
        let mut arms: Vec<Vec<Option<C>>> = Vec::new();
        let mut taken: Vec<(usize, Option<C>)> = Vec::new();
        for effect in plan.effects.iter().chain(std::iter::once(&plan.initial)) {
            let end_exits = if effect.ends {
                plan.state(effect.next)
                    .and_then(|state| pools.exits(hooks, &state.stop_exits))
            } else {
                None
            };
            let key = Calls {
                exits: pools.exits(hooks, &effect.exits),
                entries: pools.entries(hooks, &effect.entries),
                next: effect.next,
                ends: effect.ends,
                end_exits,
            };
            let shell = match keys.iter().position(|known| *known == key) {
                Some(position) => position,
                None => {
                    keys.push(key);
                    arms.push(Vec::new());
                    keys.len() - 1
                }
            };
            let arm = content(effect);
            arms[shell].push(arm.clone());
            taken.push((shell, arm));
        }
        for shell_arms in &mut arms {
            shell_arms.sort();
            shell_arms.dedup();
        }
        let mut calls: Vec<ShellCall> = taken
            .into_iter()
            .map(|(shell, arm)| {
                // Every content taken is among its shell's arms.
                let (Ok(arm) | Err(arm)) = arms[shell].binary_search(&arm);
                ShellCall { shell, arm }
            })
            .collect();
        // The initial entry was taken last.
        let initial = calls[plan.effects.len()];
        calls.truncate(plan.effects.len());
        let stops = plan
            .states
            .iter()
            .map(|state| pools.exits(hooks, &state.stop_exits))
            .collect();
        let shells = keys
            .into_iter()
            .zip(arms)
            .map(|(key, arms)| Shell {
                exits: key.exits,
                entries: key.entries,
                next: key.next,
                ends: key.ends,
                end_exits: key.end_exits,
                arms,
            })
            .collect();
        Self {
            exit_chains: pools.exit_chains,
            entry_paths: pools.entry_paths,
            shells,
            effects: calls,
            initial,
            stops,
        }
    }
}

impl<C> Shells<C> {
    /// The states whose exit hooks `call` runs, in exit order.
    pub fn exited(&self, call: ExitsCall) -> Vec<u16> {
        match call {
            ExitsCall::Hook(state) => vec![state],
            ExitsCall::Chain(chain) => self.exit_chains[chain].clone(),
        }
    }

    /// The states whose entry hooks `call` runs, in entry order, each with
    /// the hooks it runs.
    pub fn entered(&self, call: EntriesCall) -> Vec<EntryCall> {
        let alone = |state: u16, enter: bool| EntryCall {
            state,
            enter,
            initial: !enter,
            invokes: false,
        };
        match call {
            EntriesCall::Enter(state) => vec![alone(state, true)],
            EntriesCall::Initial(state) => vec![alone(state, false)],
            EntriesCall::Path(path) => self.entry_paths[path].clone(),
        }
    }
}

/// The calls of an effect but its content: what one shell is made of.
#[derive(PartialEq)]
struct Calls {
    exits: Option<ExitsCall>,
    entries: Option<EntriesCall>,
    next: u16,
    ends: bool,
    end_exits: Option<ExitsCall>,
}

/// The chains and the paths that are functions of their own, each once.
#[derive(Default)]
struct Pools {
    exit_chains: Vec<Vec<u16>>,
    entry_paths: Vec<Vec<EntryCall>>,
}

impl Pools {
    /// How the exits of `states`, in exit order, are run: none where no state
    /// runs a hook, the hook where one does, and the chain's function where
    /// more do.
    fn exits(&mut self, hooks: &StateHooks<'_>, states: &[u16]) -> Option<ExitsCall> {
        let chain: Vec<u16> = states
            .iter()
            .copied()
            .filter(|&state| hooks.exits(state))
            .collect();
        let alone = match chain.as_slice() {
            [] => return None,
            [state] => Some(*state),
            _ => None,
        };
        Some(match alone {
            Some(state) => ExitsCall::Hook(state),
            None => ExitsCall::Chain(pooled(&mut self.exit_chains, chain)),
        })
    }

    /// How the entries of `steps`, in entry order, are run: none where no
    /// state runs a hook, the hook where one state runs one alone, and the
    /// path's function elsewhere.
    fn entries(&mut self, hooks: &StateHooks<'_>, steps: &[PathStep]) -> Option<EntriesCall> {
        let path: Vec<EntryCall> = steps
            .iter()
            .map(|step| EntryCall {
                state: step.state,
                enter: hooks.enters(step.state),
                initial: step.by_default && hooks.initial(step.state),
                invokes: hooks.invokes(step.state),
            })
            .filter(|entry| entry.enter || entry.initial || entry.invokes)
            .collect();
        let alone = match path.as_slice() {
            [] => return None,
            [EntryCall {
                state,
                enter: true,
                initial: false,
                invokes: false,
            }] => Some(EntriesCall::Enter(*state)),
            [EntryCall {
                state,
                enter: false,
                initial: true,
                invokes: false,
            }] => Some(EntriesCall::Initial(*state)),
            _ => None,
        };
        Some(alone.unwrap_or_else(|| EntriesCall::Path(pooled(&mut self.entry_paths, path))))
    }
}

/// The place of `item` in `pool`, which it joins at the end when it is not
/// there yet.
fn pooled<T: PartialEq>(pool: &mut Vec<T>, item: T) -> usize {
    match pool.iter().position(|known| *known == item) {
        Some(position) => position,
        None => {
            pool.push(item);
            pool.len() - 1
        }
    }
}
