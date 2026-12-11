// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The checks a judgement asks of the states a search reaches and of no
//! behaviour, decided over the one graph of a run of TLC (docs/adr/0115, D15,
//! "One search for many checks").
//!
//! Whether a predicate holds in every reachable state (an invariant: a
//! guarantee of `<sce:always>` or `<sce:step>`, each part of one made
//! stronger, a bound the search may reach) and whether a state where it holds
//! can be reached from every one (`AG EF`, a `<sce:possible>` and each part of
//! one made stronger) are each a question of the state graph alone, answered
//! by labelling its states (Clarke, Grumberg and Peled, *Model Checking*,
//! 1999, the labelling algorithm of CTL). The module a run explores labels
//! each state with whether each predicate holds there, by a variable of its
//! own for each, the predicate of the state's values, so the graph is the
//! specification's, and TLC writes it whole (docs/adr/0115, D15, "Labelled
//! by the step"): every check is
//! decided by one run however many there are and however many are broken. A
//! check broken that a verdict shows the run of (a guarantee violated, a
//! capacity passed) is run again alone, for the behaviour TLC gives of it:
//! the graph holds no behaviour a lane could replay, since TLC reaches every
//! step of the module of the graph through that module's one next-state
//! action and so names none by the step of Appendix D it is, and of each
//! state only the labels are read. The run alone ends at the first state it
//! finds that breaks the check, so it searches the space only as far as that
//! state (docs/adr/0115, D15, "Each progress check a search of its own").
//!
//! Where the graph is not read (a predicate TLC cannot evaluate, a graph
//! written short), every check is made as a judge that has no graph makes
//! it: the invariants by as few runs as TLC's answers allow
//! ([`together::settle`]), and each `AG EF` over a graph of its own, so one
//! check that cannot be evaluated leaves the others judged.

use super::together::{self, Outcome, Planned};
use crate::formal::models::Over;
use crate::formal::tlc;

/// One check of the states a search reaches: the predicate, by the operator
/// that states it, and what is asked of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct StateCheck<'a> {
    pub(crate) name: &'a str,
    pub(crate) over: Over,
    /// The check, by its place among the others, that this one is asked only
    /// while it holds: a part of a guarantee made stronger is asked only of a
    /// guarantee that holds (docs/adr/0115, D15, "Vacuity"). The graph
    /// answers it whatever; a judge with no graph does not ask it otherwise.
    pub(crate) while_held: Option<usize>,
    /// Of an `AG EF`, the operator of the condition it is asked from: only
    /// the states where that holds are asked to reach one where `name` does
    /// (docs/adr/0115, D9, the amendment of 2026-12-11).
    pub(crate) from: Option<&'a str>,
}

impl<'a> StateCheck<'a> {
    /// That `name` holds in every reachable state, asked whatever the others
    /// answer.
    pub(crate) fn every(name: &'a str) -> Self {
        Self {
            name,
            over: Over::Every,
            while_held: None,
            from: None,
        }
    }

    /// That a state where `name` holds can be reached from every reachable
    /// state, asked whatever the others answer.
    pub(crate) fn possible(name: &'a str) -> Self {
        Self {
            name,
            over: Over::Possible,
            while_held: None,
            from: None,
        }
    }
}

/// What the one graph of `checks` is asked, in their order: the predicates
/// it carries, by their operators, and what is asked of each. The condition
/// an `AG EF` is asked from is carried after the checks, once however many
/// are asked from it, and asked of every state, which the graph answers at no
/// cost and nothing reads.
pub(crate) fn asked<'a>(checks: &[StateCheck<'a>]) -> (Vec<&'a str>, Vec<Over>) {
    let mut names: Vec<&'a str> = checks.iter().map(|check| check.name).collect();
    let mut over: Vec<Over> = checks.iter().map(|check| check.over).collect();
    for (at, check) in checks.iter().enumerate() {
        let (Over::Possible, Some(from)) = (check.over, check.from) else {
            continue;
        };
        let carried = match names[checks.len()..].iter().position(|name| *name == from) {
            Some(place) => checks.len() + place,
            None => {
                names.push(from);
                over.push(Over::Every);
                names.len() - 1
            }
        };
        over[at] = Over::PossibleFrom(carried);
    }
    (names, over)
}

/// What was found of one check of the states.
#[derive(Debug, Clone)]
pub(crate) enum Found {
    /// Whether it holds as it was asked.
    Held(bool),
    /// It was not answered.
    Unread(Unread),
}

/// Why a check of the states was not answered.
#[derive(Debug, Clone)]
pub(crate) enum Unread {
    /// The graph that decides it was not read.
    Graph(String),
    /// The run that made it alone answered neither of TLC's verdicts.
    Run(tlc::Answer),
    /// It was not asked: the check it is asked under did not hold.
    Unasked,
}

impl Found {
    /// Whether it was answered as holding.
    pub(crate) fn holds(&self) -> bool {
        matches!(self, Found::Held(true))
    }

    /// Whether it holds, or why it was not answered, `what` what it was to
    /// decide.
    pub(crate) fn held(&self, what: &str) -> Result<bool, String> {
        match self {
            Found::Held(held) => Ok(*held),
            Found::Unread(Unread::Graph(why)) => Err(why.clone()),
            Found::Unread(Unread::Run(answer)) => {
                Err(super::not_answered(what, answer.status, &answer.output))
            }
            Found::Unread(Unread::Unasked) => Err(super::UNASKED.to_string()),
        }
    }
}

/// Answer every one of `checks`, in their order: by `graph`, the one run
/// that writes the graph of a module carrying each predicate, given their
/// names and what is asked of each in order; or, where it is not read, by
/// `invariants`, runs that check the invariants they are given together
/// ([`together::settle`]), and `possible`, `AG EF` of one predicate, from
/// the condition it is asked from where it is, over a graph of its own.
pub(crate) fn decide<'a, E>(
    checks: &[StateCheck<'a>],
    graph: impl FnOnce(&[&'a str], &[Over]) -> Result<Result<Vec<bool>, String>, E>,
    mut invariants: impl FnMut(&[&'a str]) -> Result<tlc::Answer, E>,
    mut possible: impl FnMut(&'a str, Option<&'a str>) -> Result<Result<bool, String>, E>,
) -> Result<Vec<Found>, E> {
    if checks.is_empty() {
        return Ok(Vec::new());
    }
    let (names, over) = asked(checks);
    if let Ok(held) = graph(&names, &over)? {
        return Ok(held
            .into_iter()
            .take(checks.len())
            .map(Found::Held)
            .collect());
    }
    let mut found: Vec<Option<Found>> = vec![None; checks.len()];
    // The place in the plan of the invariants of each check that is one.
    let mut placed: Vec<Option<usize>> = vec![None; checks.len()];
    let mut plan = Vec::new();
    for (at, check) in checks.iter().enumerate() {
        if check.over == Over::Every {
            placed[at] = Some(plan.len());
            plan.push(Planned {
                invariant: check.name,
                while_held: check.while_held.and_then(|held| placed[held]),
            });
        }
    }
    let settled = together::settle(&plan, &mut invariants)?;
    for (at, place) in placed.iter().enumerate() {
        if let Some(place) = *place {
            found[at] = Some(match &settled[place] {
                Outcome::Holds => Found::Held(true),
                Outcome::Broken(_) => Found::Held(false),
                Outcome::Unanswered(answer) => Found::Unread(Unread::Run(answer.clone())),
                Outcome::Unasked => Found::Unread(Unread::Unasked),
            });
        }
    }
    for (at, check) in checks.iter().enumerate() {
        if check.over != Over::Possible {
            continue;
        }
        let asked = check
            .while_held
            .is_none_or(|held| found[held].as_ref().is_some_and(Found::holds));
        found[at] = Some(if asked {
            match possible(check.name, check.from)? {
                Ok(held) => Found::Held(held),
                Err(why) => Found::Unread(Unread::Graph(why)),
            }
        } else {
            Found::Unread(Unread::Unasked)
        });
    }
    Ok(found
        .into_iter()
        .map(|found| found.unwrap_or(Found::Unread(Unread::Unasked)))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formal::tlc::said;

    /// A run's answer: its status and what it printed.
    fn answer(run: usize, status: i32, output: &str) -> tlc::Answer {
        tlc::Answer {
            run,
            status,
            output: output.to_string(),
            graph: None,
        }
    }

    /// The checks of a machine with a bound, an invariant guarantee with two
    /// parts made stronger, and a possibility with one.
    fn checks() -> Vec<StateCheck<'static>> {
        vec![
            StateCheck::every("WithinMost"),
            StateCheck::every("Guarantee1"),
            StateCheck {
                while_held: Some(1),
                ..StateCheck::every("Guarantee1Stronger1")
            },
            StateCheck {
                while_held: Some(1),
                ..StateCheck::every("Guarantee1Stronger2")
            },
            StateCheck::possible("Guarantee2"),
            StateCheck {
                while_held: Some(4),
                ..StateCheck::possible("Guarantee2Stronger1")
            },
        ]
    }

    /// docs/adr/0115, D15, "One search for many checks": turns red if the
    /// checks of the states are not all given to the one run of the graph,
    /// each with what is asked of it in order, or if a check the graph
    /// answers broken is run again: every part made stronger is broken here,
    /// as in a document whose guarantees are not vacuous, and no other run
    /// is made.
    #[test]
    fn every_check_of_the_states_is_one_run_however_many_are_broken() {
        let mut graphs = Vec::new();
        let found = decide(
            &checks(),
            |names, over| {
                graphs.push((names.join(" "), over.to_vec()));
                Ok::<_, String>(Ok(vec![false, true, false, false, true, false]))
            },
            |checks| panic!("an invariant was run apart from the graph: {checks:?}"),
            |name, _| panic!("a possibility was decided apart from the graph: {name}"),
        )
        .expect("decided");
        assert_eq!(
            graphs,
            [(
                "WithinMost Guarantee1 Guarantee1Stronger1 Guarantee1Stronger2 Guarantee2 \
                 Guarantee2Stronger1"
                    .to_string(),
                vec![
                    Over::Every,
                    Over::Every,
                    Over::Every,
                    Over::Every,
                    Over::Possible,
                    Over::Possible
                ]
            )]
        );
        let held: Vec<bool> = found.iter().map(Found::holds).collect();
        assert_eq!(held, [false, true, false, false, true, false]);
    }

    /// Turns red if a graph that is not read leaves a check unjudged that a
    /// run of its own answers, if a part made stronger is asked of a
    /// guarantee that is broken, or if a possibility is not decided over a
    /// graph of its own.
    #[test]
    fn a_graph_not_read_is_answered_by_the_runs_of_a_judge_with_none() {
        let mut runs: Vec<Vec<String>> = Vec::new();
        let mut possibles = Vec::new();
        let found = decide(
            &checks(),
            |_, _| Ok::<_, String>(Err("TLC answered 75".to_string())),
            |checks| {
                runs.push(checks.iter().map(|name| name.to_string()).collect());
                Ok(match runs.len() {
                    1 => answer(1, tlc::SAFETY, &said::invariant_violated("Guarantee1")),
                    2 => answer(2, tlc::SAFETY, &said::invariant_violated("WithinMost")),
                    _ => answer(3, tlc::HOLDS, ""),
                })
            },
            |name, _| {
                possibles.push(name.to_string());
                Ok(match name {
                    "Guarantee2" => Ok(true),
                    _ => Err("TLC wrote no graph".to_string()),
                })
            },
        )
        .expect("decided");
        assert_eq!(
            runs,
            [
                vec![
                    "WithinMost",
                    "Guarantee1",
                    "Guarantee1Stronger1",
                    "Guarantee1Stronger2"
                ],
                vec!["WithinMost"],
            ]
        );
        assert_eq!(possibles, ["Guarantee2", "Guarantee2Stronger1"]);
        assert_eq!(found[0].held("the bound"), Ok(false));
        assert_eq!(found[1].held("the guarantee"), Ok(false));
        assert!(matches!(found[2], Found::Unread(Unread::Unasked)));
        assert!(matches!(found[3], Found::Unread(Unread::Unasked)));
        assert_eq!(found[4].held("the possibility"), Ok(true));
        assert_eq!(
            found[5].held("the part"),
            Err("TLC wrote no graph".to_string())
        );
    }

    /// Turns red if a run that answers neither verdict is read as one, or
    /// its answer is not kept to say why.
    #[test]
    fn a_check_a_run_does_not_answer_says_why() {
        let found = decide(
            &[StateCheck::every("Guarantee1")],
            |_, _| Ok::<_, String>(Err("no graph".to_string())),
            |_| {
                Ok(answer(
                    1,
                    75,
                    "Error: Evaluating invariant Guarantee1 failed.\n",
                ))
            },
            |name, _| panic!("{name} is no possibility"),
        )
        .expect("decided");
        let why = found[0].held("the property").expect_err("not answered");
        assert!(why.contains("75") || why.contains("Evaluating"), "{why}");
    }

    /// docs/adr/0115, D9, the amendment of 2026-12-11: a possibility asked
    /// from a condition is asked of the graph from the place its condition is
    /// carried at, after the checks and once for every check asked from it,
    /// and only the checks are answered; where the graph is not read, its
    /// graph of its own is asked from the same condition. Turns red if the
    /// condition is not carried, is carried twice, is asked from the wrong
    /// place, is answered among the checks, or is left out of a possibility
    /// decided alone.
    #[test]
    fn a_possibility_is_asked_from_the_condition_it_names() {
        let checks = [
            StateCheck::every("Guarantee1"),
            StateCheck {
                from: Some("Guarantee2From"),
                ..StateCheck::possible("Guarantee2")
            },
            StateCheck {
                while_held: Some(1),
                from: Some("Guarantee2From"),
                ..StateCheck::possible("Guarantee2Stronger1")
            },
            StateCheck {
                while_held: Some(1),
                from: Some("Guarantee2Stronger2From"),
                ..StateCheck::possible("Guarantee2Stronger2")
            },
        ];
        let (names, over) = asked(&checks);
        assert_eq!(
            names,
            [
                "Guarantee1",
                "Guarantee2",
                "Guarantee2Stronger1",
                "Guarantee2Stronger2",
                "Guarantee2From",
                "Guarantee2Stronger2From"
            ]
        );
        assert_eq!(
            over,
            [
                Over::Every,
                Over::PossibleFrom(4),
                Over::PossibleFrom(4),
                Over::PossibleFrom(5),
                Over::Every,
                Over::Every
            ]
        );
        let found = decide(
            &checks,
            |_, over| Ok::<_, String>(Ok(vec![true; over.len()])),
            |checks| panic!("an invariant was run apart from the graph: {checks:?}"),
            |name, _| panic!("a possibility was decided apart from the graph: {name}"),
        )
        .expect("decided");
        assert_eq!(found.len(), checks.len());
        let mut alone = Vec::new();
        decide(
            &checks[1..2],
            |_, _| Ok::<_, String>(Err("no graph".to_string())),
            |checks| panic!("{checks:?} are no invariants"),
            |name, from| {
                alone.push((name.to_string(), from.map(str::to_string)));
                Ok(Ok(true))
            },
        )
        .expect("decided");
        assert_eq!(
            alone,
            [("Guarantee2".to_string(), Some("Guarantee2From".to_string()))]
        );
    }
}
