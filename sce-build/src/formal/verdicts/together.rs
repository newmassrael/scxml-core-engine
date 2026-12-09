// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The checks a judgement asks of the behaviours of one specification, made
//! by as few runs of TLC as TLC's answers allow (docs/adr/0115, D15, "One
//! search for many checks").
//!
//! A model checker builds the state graph of a specification once and checks
//! every property asked of it over that graph (Clarke, Grumberg and Peled,
//! *Model Checking*, 1999). TLC checks every invariant and every temporal
//! property its configuration lists over the one graph it explores, and ends
//! the run at the first it finds broken. So the checks of one specification
//! are made in one run; a run that breaks one is read as that check's answer,
//! and the others are run again without it. A run that breaks nothing
//! answers every check it made.
//!
//! A check that only asks whether a predicate holds in every reachable state
//! is decided over the one graph of the states instead ([`super::states`]),
//! which no check broken ends. What is settled here is what needs TLC's run:
//! the temporal properties, whose violation is a behaviour; the witness of
//! each `<sce:possible>` that holds, a run from the start to a state where it
//! holds, each run ended at the first such state; and the invariants of a
//! judgement whose graph was not read.
//!
//! What TLC names decides what a run that breaks a check says:
//!
//! - An invariant is named (`Error: Invariant X is violated`,
//!   [`tlc::violated_invariants`]). The state TLC reports is the first of its
//!   search that breaks any invariant listed, so it is the first that breaks
//!   the one named: the run of a check made with others is the run TLC gives
//!   of it alone, and its account and scenario are the same.
//! - A temporal property is not (`Error: Temporal properties were
//!   violated.`). A run of one property among others that breaks one is read
//!   as no check's, and from then on each property is run apart from the
//!   others, the invariants still with it.
//! - Any other answer of a run of several checks (an evaluation that failed,
//!   a module SANY refused, an invariant broken that no check names) is no
//!   check's either, and from then on each check is run alone, as a judge
//!   that runs one check at a time does: one check that cannot be evaluated
//!   leaves the others judged.
//!
//! TLC's `-continue` is not used. With it a run goes on past a broken
//! invariant and reports every state that breaks one, each with the whole
//! behaviour to it, and of a state that breaks several only the first listed:
//! an invariant that marks a bound reached (`WithinMost`) is broken by every
//! state at the bound, so the report grows with the space, and a check broken
//! only where another is broken is never named.

use crate::formal::tlc;

/// What a run checks of the state graph, beside `NoOverflow`, which every run
/// checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Checked<'a> {
    /// An invariant, by its name: TLC names it where a state breaks it.
    Invariant(&'a str),
    /// A temporal property, by its name: TLC names none it finds broken.
    Property(&'a str),
}

impl<'a> Checked<'a> {
    /// The name the configuration lists it by.
    pub(crate) fn name(self) -> &'a str {
        match self {
            Checked::Invariant(name) | Checked::Property(name) => name,
        }
    }

    /// TLC's status for a run that breaks it.
    pub(crate) fn broken_by(self) -> i32 {
        match self {
            Checked::Invariant(_) => tlc::SAFETY,
            Checked::Property(_) => tlc::LIVENESS,
        }
    }
}

/// One check of a plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Planned<'a> {
    pub(crate) checked: Checked<'a>,
    /// The check, by its place in the plan, that this one is asked only while
    /// no run has answered otherwise than that it holds: a part of a guarantee
    /// made stronger is asked only of a guarantee that holds (docs/adr/0115,
    /// D15, "Vacuity"). None for a check asked whatever the others answer.
    pub(crate) while_held: Option<usize>,
}

impl<'a> Planned<'a> {
    /// The invariant `name`, asked whatever the others answer.
    pub(crate) fn invariant(name: &'a str) -> Self {
        Self {
            checked: Checked::Invariant(name),
            while_held: None,
        }
    }

    /// The temporal property `name`, asked whatever the others answer.
    pub(crate) fn property(name: &'a str) -> Self {
        Self {
            checked: Checked::Property(name),
            while_held: None,
        }
    }
}

/// What the runs answered of one check.
#[derive(Debug, Clone)]
pub(crate) enum Outcome {
    /// A run that made it ended with no violation: every reachable state was
    /// explored and none broke it.
    Holds,
    /// The run whose answer this is broke it: TLC ended with the status of
    /// its kind, naming it where it names one.
    Broken(tlc::Answer),
    /// The run that made it alone answered neither.
    Unanswered(tlc::Answer),
    /// It was not asked: the check it is asked under was answered otherwise
    /// than holding ([`Planned::while_held`]).
    Unasked,
}

impl Outcome {
    /// Whether a run that made it ended with no violation.
    pub(crate) fn holds(&self) -> bool {
        matches!(self, Outcome::Holds)
    }
}

/// How the checks not yet answered are run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Apart {
    /// Every check in one run.
    Nothing,
    /// The invariants in one run with one property: a run of several broke a
    /// property TLC does not name.
    Properties,
    /// Each check in a run of its own: a run of several answered what names
    /// no check of it.
    Every,
}

/// Answer every check of `plan` by the runs `run` makes, each of the checks it
/// is given together, in the plan's order: what each check's runs answered,
/// in the same order. Each run either answers a check or keeps the checks
/// further apart than the run before, so the runs are at most the checks and
/// two more.
pub(crate) fn settle<'a, E>(
    plan: &[Planned<'a>],
    mut run: impl FnMut(&[Checked<'a>]) -> Result<tlc::Answer, E>,
) -> Result<Vec<Outcome>, E> {
    let mut found: Vec<Option<Outcome>> = vec![None; plan.len()];
    let mut apart = Apart::Nothing;
    loop {
        unask(plan, &mut found);
        let asked = asked(plan, &found, apart);
        if asked.is_empty() {
            break;
        }
        let checks: Vec<Checked<'a>> = asked.iter().map(|&at| plan[at].checked).collect();
        let answer = run(&checks)?;
        let status = answer.status;
        if let [only] = asked[..] {
            let checked = plan[only].checked;
            found[only] = Some(match status {
                tlc::HOLDS => Outcome::Holds,
                status if status == checked.broken_by() => Outcome::Broken(answer),
                _ => Outcome::Unanswered(answer),
            });
            continue;
        }
        match status {
            tlc::HOLDS => {
                for &at in &asked {
                    found[at] = Some(Outcome::Holds);
                }
            }
            tlc::SAFETY => match named(plan, &asked, &answer.output) {
                Some(at) => found[at] = Some(Outcome::Broken(answer)),
                None => apart = Apart::Every,
            },
            tlc::LIVENESS => {
                let properties: Vec<usize> = asked
                    .iter()
                    .copied()
                    .filter(|&at| matches!(plan[at].checked, Checked::Property(_)))
                    .collect();
                match properties[..] {
                    [only] => found[only] = Some(Outcome::Broken(answer)),
                    [_, _, ..] if apart == Apart::Nothing => apart = Apart::Properties,
                    _ => apart = Apart::Every,
                }
            }
            _ => apart = Apart::Every,
        }
    }
    Ok(found
        .into_iter()
        .map(|outcome| outcome.unwrap_or(Outcome::Unasked))
        .collect())
}

/// Mark as not asked each check of `plan` whose check it is asked under was
/// answered otherwise than holding, and each asked under one so marked.
fn unask(plan: &[Planned<'_>], found: &mut [Option<Outcome>]) {
    loop {
        let mut marked = false;
        for (at, planned) in plan.iter().enumerate() {
            let Some(held) = planned.while_held else {
                continue;
            };
            let answered_otherwise = found[held].as_ref().is_some_and(|outcome| !outcome.holds());
            if found[at].is_none() && answered_otherwise {
                found[at] = Some(Outcome::Unasked);
                marked = true;
            }
        }
        if !marked {
            return;
        }
    }
}

/// The checks of `plan`, by their places, that the next run makes: every one
/// not answered, or as `apart` keeps them apart.
fn asked(plan: &[Planned<'_>], found: &[Option<Outcome>], apart: Apart) -> Vec<usize> {
    let pending: Vec<usize> = (0..plan.len()).filter(|&at| found[at].is_none()).collect();
    match apart {
        Apart::Nothing => pending,
        Apart::Properties => {
            let property = |at: &usize| matches!(plan[*at].checked, Checked::Property(_));
            let first = pending.iter().copied().find(property);
            pending
                .into_iter()
                .filter(|at| !property(at) || Some(*at) == first)
                .collect()
        }
        Apart::Every => pending.into_iter().take(1).collect(),
    }
}

/// The check among `asked` that TLC's report `output` names a broken
/// invariant, the first it names.
fn named(plan: &[Planned<'_>], asked: &[usize], output: &str) -> Option<usize> {
    tlc::violated_invariants(output).iter().find_map(|name| {
        asked.iter().copied().find(
            |&at| matches!(plan[at].checked, Checked::Invariant(listed) if listed == name.as_str()),
        )
    })
}

/// What the progress of a run that makes `checks` names its step by: each
/// check, by the name the configuration lists it by.
pub(crate) fn step_of(checks: &[Checked<'_>]) -> String {
    let names: Vec<&str> = checks.iter().map(|checked| checked.name()).collect();
    step_of_names(&names)
}

/// What the progress of a run that checks each of `names` at once names its
/// step by.
pub(crate) fn step_of_names(names: &[&str]) -> String {
    format!("together: {}", names.join(", "))
}

/// The invariants and the properties of `checks`, each in their order: what
/// the configuration of a run that makes them lists.
pub(crate) fn listed<'a>(checks: &[Checked<'a>]) -> (Vec<&'a str>, Vec<&'a str>) {
    let mut invariants = Vec::new();
    let mut properties = Vec::new();
    for checked in checks {
        match *checked {
            Checked::Invariant(name) => invariants.push(name),
            Checked::Property(name) => properties.push(name),
        }
    }
    (invariants, properties)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A run's answer as the pinned TLC gives it: its status and what it
    /// printed.
    fn answer(run: usize, status: i32, output: &str) -> tlc::Answer {
        tlc::Answer {
            run,
            status,
            output: output.to_string(),
            graph: None,
        }
    }

    /// What TLC prints of a run that holds.
    const HELD: &str = "Model checking completed. No error has been found.\n\
                        40 states generated, 17 distinct states found, 0 states left on queue.\n";

    /// What TLC prints of a run that breaks the invariant `name`, which it
    /// names, as the judge's fixtures record it: so 1.7.4 printed it, and so
    /// the pinned commit's `tlc2.output.MP` words it.
    fn broke(name: &str) -> String {
        format!(
            "Error: Invariant {name} is violated.\nError: The behavior up to this point is:\n\
             State 1: <Initial predicate>\n/\\ x = 0\n\nState 2: <PExternal line 9, col 1 to \
             line 9, col 30 of module M>\n/\\ x = 1\n\n\
             12 states generated, 9 distinct states found, 3 states left on queue.\n"
        )
    }

    /// What TLC prints of a run that breaks a temporal property, which it
    /// does not name.
    const TEMPORAL: &str = "Error: Temporal properties were violated.\n\
                            Error: The following behavior constitutes a counter-example:\n\
                            State 1: <Initial predicate>\n/\\ x = 0\n\n\
                            Back to state 1: <PStep line 3, col 1 to line 3, col 9 of module M>\n";

    /// The names each run was given, in the order of the runs.
    type Runs = Vec<Vec<String>>;

    /// Settle `plan` against TLC's answers `answers`, one for each run in
    /// order: what each check was found and the names each run checked.
    fn settled(plan: &[Planned<'_>], answers: &[(i32, String)]) -> (Vec<Outcome>, Runs) {
        let mut runs: Runs = Vec::new();
        let found = settle(plan, |checks| {
            runs.push(
                checks
                    .iter()
                    .map(|checked| checked.name().to_string())
                    .collect(),
            );
            let (status, output) = answers
                .get(runs.len() - 1)
                .unwrap_or_else(|| panic!("run {} was not expected: {runs:?}", runs.len()));
            Ok::<_, String>(answer(runs.len(), *status, output))
        })
        .expect("every run answers");
        (found, runs)
    }

    /// The plan of a machine with a bound, two invariant guarantees, the
    /// first with two parts made stronger, and two temporal properties.
    fn plan() -> Vec<Planned<'static>> {
        vec![
            Planned::invariant("WithinMost"),
            Planned::property("MacrostepsEnd"),
            Planned::invariant("Guarantee1"),
            Planned {
                checked: Checked::Invariant("Guarantee1Stronger1"),
                while_held: Some(2),
            },
            Planned {
                checked: Checked::Invariant("Guarantee1Stronger2"),
                while_held: Some(2),
            },
            Planned::invariant("Guarantee2"),
            Planned::property("Guarantee3"),
        ]
    }

    /// docs/adr/0115, D15, "One search for many checks": turns red if a plan
    /// none of whose checks is broken is made by more than one run, or if
    /// that run leaves out a check or says one does not hold.
    #[test]
    fn a_plan_nothing_breaks_is_one_run() {
        let (found, runs) = settled(&plan(), &[(tlc::HOLDS, HELD.to_string())]);
        assert_eq!(runs.len(), 1, "{runs:?}");
        assert_eq!(
            runs[0],
            [
                "WithinMost",
                "MacrostepsEnd",
                "Guarantee1",
                "Guarantee1Stronger1",
                "Guarantee1Stronger2",
                "Guarantee2",
                "Guarantee3"
            ]
        );
        assert!(found.iter().all(Outcome::holds), "{found:?}");
    }

    /// Turns red if a broken invariant is read as another check's than the
    /// one TLC names, if the run that broke it is not the answer kept for
    /// it, or if the others are not run again without it, with every check
    /// still to answer.
    #[test]
    fn a_broken_invariant_is_the_one_tlc_names_and_the_rest_run_again() {
        let (found, runs) = settled(
            &plan(),
            &[
                (tlc::SAFETY, broke("Guarantee1Stronger1")),
                (tlc::SAFETY, broke("WithinMost")),
                (tlc::HOLDS, HELD.to_string()),
            ],
        );
        assert_eq!(runs.len(), 3, "{runs:?}");
        assert!(!runs[1].iter().any(|name| name == "Guarantee1Stronger1"));
        assert_eq!(
            runs[2],
            [
                "MacrostepsEnd",
                "Guarantee1",
                "Guarantee1Stronger2",
                "Guarantee2",
                "Guarantee3"
            ]
        );
        match &found[3] {
            Outcome::Broken(answer) => {
                assert_eq!(answer.run, 1);
                assert!(answer
                    .output
                    .contains("Invariant Guarantee1Stronger1 is violated"));
            }
            other => panic!("Guarantee1Stronger1 is not broken by the first run: {other:?}"),
        }
        assert!(matches!(&found[0], Outcome::Broken(answer) if answer.run == 2));
        for at in [1, 2, 4, 5, 6] {
            assert!(found[at].holds(), "{at}: {:?}", found[at]);
        }
    }

    /// Turns red if an invariant TLC names broken in the initial state is
    /// not read as that invariant's.
    #[test]
    fn an_invariant_broken_by_the_initial_state_is_named() {
        let initial = "Error: Invariant Guarantee2 is violated by the initial state:\n\
                       /\\ x = 0\n";
        let (found, runs) = settled(
            &plan(),
            &[
                (tlc::SAFETY, initial.to_string()),
                (tlc::HOLDS, HELD.to_string()),
            ],
        );
        assert_eq!(runs.len(), 2);
        assert!(matches!(&found[5], Outcome::Broken(answer) if answer.run == 1));
    }

    /// Turns red if a part made stronger is still asked of a guarantee that
    /// is broken, which it is too, so a run more is made of it.
    #[test]
    fn a_part_made_stronger_is_not_asked_of_a_broken_guarantee() {
        let (found, runs) = settled(
            &plan(),
            &[
                (tlc::SAFETY, broke("Guarantee1")),
                (tlc::HOLDS, HELD.to_string()),
            ],
        );
        assert_eq!(runs.len(), 2, "{runs:?}");
        assert_eq!(
            runs[1],
            ["WithinMost", "MacrostepsEnd", "Guarantee2", "Guarantee3"]
        );
        assert!(matches!(found[2], Outcome::Broken(_)));
        assert!(matches!(found[3], Outcome::Unasked));
        assert!(matches!(found[4], Outcome::Unasked));
    }

    /// TLC names no temporal property it finds broken. Turns red if a run of
    /// several that breaks one is read as any one's, or if the properties
    /// are not then run one at a time, each with the invariants not yet
    /// answered.
    #[test]
    fn a_broken_property_among_several_is_found_by_running_each_apart() {
        let (found, runs) = settled(
            &plan(),
            &[
                (tlc::LIVENESS, TEMPORAL.to_string()),
                (tlc::HOLDS, HELD.to_string()),
                (tlc::LIVENESS, TEMPORAL.to_string()),
            ],
        );
        assert_eq!(runs.len(), 3, "{runs:?}");
        assert_eq!(
            runs[1],
            [
                "WithinMost",
                "MacrostepsEnd",
                "Guarantee1",
                "Guarantee1Stronger1",
                "Guarantee1Stronger2",
                "Guarantee2"
            ]
        );
        assert_eq!(runs[2], ["Guarantee3"]);
        assert!(found[1].holds());
        assert!(matches!(&found[6], Outcome::Broken(answer) if answer.run == 3));
        for at in [0, 2, 3, 4, 5] {
            assert!(found[at].holds(), "{at}: {:?}", found[at]);
        }
    }

    /// Turns red if a run of several that answers what names no check (an
    /// evaluation TLC could not make, status 75) is read as any check's, or
    /// if each check is not then run alone, so the one that cannot be
    /// evaluated is the only one not judged.
    #[test]
    fn an_answer_that_names_no_check_runs_each_alone() {
        let plan = [
            Planned::invariant("Guarantee1"),
            Planned::invariant("Guarantee2"),
            Planned::property("Guarantee3"),
        ];
        let failed = "Error: Evaluating invariant Guarantee2 failed.\n";
        let (found, runs) = settled(
            &plan,
            &[
                (75, failed.to_string()),
                (tlc::HOLDS, HELD.to_string()),
                (75, failed.to_string()),
                (tlc::HOLDS, HELD.to_string()),
            ],
        );
        assert_eq!(
            runs,
            [
                vec!["Guarantee1", "Guarantee2", "Guarantee3"],
                vec!["Guarantee1"],
                vec!["Guarantee2"],
                vec!["Guarantee3"]
            ]
        );
        assert!(found[0].holds());
        assert!(matches!(&found[1], Outcome::Unanswered(answer) if answer.status == 75));
        assert!(found[2].holds());
    }

    /// Turns red if a check run alone is read otherwise than by the status
    /// of its kind: a property's run that ends with an invariant's status
    /// breaks nothing it checked.
    #[test]
    fn a_check_run_alone_is_read_by_the_status_of_its_kind() {
        let plan = [Planned::property("Guarantee3")];
        let (found, _) = settled(&plan, &[(tlc::SAFETY, broke("NoOverflow"))]);
        assert!(matches!(&found[0], Outcome::Unanswered(answer) if answer.status == tlc::SAFETY));
        let (found, _) = settled(&plan, &[(tlc::LIVENESS, TEMPORAL.to_string())]);
        assert!(matches!(found[0], Outcome::Broken(_)));
    }

    /// Turns red if the configuration of a run is not given its invariants
    /// and its properties apart, each in the plan's order, or the progress
    /// of the run does not name each check.
    #[test]
    fn a_run_lists_its_checks_and_is_named_by_them() {
        let checks = [
            Checked::Invariant("A"),
            Checked::Property("P"),
            Checked::Invariant("B"),
        ];
        assert_eq!(listed(&checks), (vec!["A", "B"], vec!["P"]));
        assert_eq!(step_of(&checks), "together: A, P, B");
    }
}
