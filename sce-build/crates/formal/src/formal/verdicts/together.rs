// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The checks a judgement asks of TLC's runs beside the one graph of its
//! states (docs/adr/0115, D15, "One search for many checks" and "Each
//! progress check a search of its own").
//!
//! A model checker builds the state graph of a specification once and checks
//! every property asked of it over that graph (Clarke, Grumberg and Peled,
//! *Model Checking*, 1999). A check that only asks whether a predicate holds
//! in every reachable state, or stays reachable from every one, is decided
//! over the one graph of the states ([`super::states`]), which no check
//! broken ends. What is settled here needs a run of TLC:
//!
//! - Invariants: those of a judgement whose graph was not read, and, for each
//!   `<sce:possible>` that holds, the invariant that its condition never
//!   holds, whose broken run is its witness. TLC checks every invariant its
//!   configuration lists over the one graph it explores, ends the run at the
//!   first state that breaks one and names it (`Error: Invariant X is
//!   violated`, [`tlc::violated_invariants`]). That state is the first of its
//!   search that breaks any invariant listed, so it is the first that breaks
//!   the one named: the run of a check made with others is the run TLC gives
//!   of it alone, and its account and scenario are the same. So the
//!   invariants are made by as few runs as TLC's answers allow ([`settle`]):
//!   a run that breaks one is read as that check's answer, and the others are
//!   run again without it.
//! - Temporal properties: every macrostep ending, the machine settling again,
//!   and each guarantee of progress, each judged under the fairness of the
//!   live specification, which no labelling of the states decides. TLC names
//!   none it finds broken (`Error: Temporal properties were violated.`), so
//!   a run of several that breaks one answers no check, and the search it
//!   made is spent for no verdict. Each is made by a run of its own
//!   ([`apart`]): every run answers its one check, holding or broken, with
//!   the behaviour TLC gives of it alone, a violation of one hides no other,
//!   and the runs a judgement makes are fixed by its document, never by which
//!   check TLC happened to find broken first.
//!
//! Any other answer of a run of several invariants (an evaluation that
//! failed, a module SANY refused, an invariant broken that no check names) is
//! no check's, and from then on each invariant is run alone, as a judge that
//! runs one check at a time does: one check that cannot be evaluated leaves
//! the others judged.
//!
//! TLC's `-continue` is not used. With it a run goes on past a broken
//! invariant and reports every state that breaks one, each with the whole
//! behaviour to it, and of a state that breaks several only the first listed:
//! an invariant that marks a bound reached (`WithinMost`) is broken by every
//! state at the bound, so the report grows with the space, and a check broken
//! only where another is broken is never named.

use crate::formal::tlc;

/// One invariant of a plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Planned<'a> {
    /// The invariant, by the name the configuration lists it by and TLC
    /// names it by where a state breaks it.
    pub(crate) invariant: &'a str,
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
            invariant: name,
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

/// What a run that made one check alone answered of it, `broken_by` TLC's
/// status for a run that breaks a check of its kind (`tlc::SAFETY` for an
/// invariant, `tlc::LIVENESS` for a temporal property): a run that ends with
/// another status, a queue's capacity passed among them, breaks nothing it
/// checked.
fn alone(answer: tlc::Answer, broken_by: i32) -> Outcome {
    let status = answer.status;
    match status {
        tlc::HOLDS => Outcome::Holds,
        status if status == broken_by => Outcome::Broken(answer),
        _ => Outcome::Unanswered(answer),
    }
}

/// Answer every invariant of `plan` by the runs `run` makes, each of the
/// invariants it is given together, in the plan's order: what each check's
/// runs answered, in the same order. Each run either answers a check or keeps
/// the checks further apart than the run before, so the runs are at most the
/// checks and one more.
pub(crate) fn settle<'a, E>(
    plan: &[Planned<'a>],
    mut run: impl FnMut(&[&'a str]) -> Result<tlc::Answer, E>,
) -> Result<Vec<Outcome>, E> {
    let mut found: Vec<Option<Outcome>> = vec![None; plan.len()];
    // Whether each check is run alone: a run of several answered what names
    // no check of it.
    let mut each_alone = false;
    loop {
        unask(plan, &mut found);
        let asked = asked(&found, each_alone);
        if asked.is_empty() {
            break;
        }
        let invariants: Vec<&'a str> = asked.iter().map(|&at| plan[at].invariant).collect();
        let answer = run(&invariants)?;
        if let [only] = asked[..] {
            found[only] = Some(alone(answer, tlc::SAFETY));
            continue;
        }
        match answer.status {
            tlc::HOLDS => {
                for &at in &asked {
                    found[at] = Some(Outcome::Holds);
                }
            }
            tlc::SAFETY => match named(plan, &asked, &answer.output) {
                Some(at) => found[at] = Some(Outcome::Broken(answer)),
                None => each_alone = true,
            },
            _ => each_alone = true,
        }
    }
    Ok(found
        .into_iter()
        .map(|outcome| outcome.unwrap_or(Outcome::Unasked))
        .collect())
}

/// Answer each temporal property of `properties` by a run `run` makes of it
/// alone, in their order: what each run answered of its one property. A run
/// that breaks one answers it, with the behaviour TLC gives of it alone, and
/// every other property is still answered by its own run (docs/adr/0115, D15,
/// "Each progress check a search of its own").
pub(crate) fn apart<'a, E>(
    properties: &[&'a str],
    mut run: impl FnMut(&'a str) -> Result<tlc::Answer, E>,
) -> Result<Vec<Outcome>, E> {
    let mut found = Vec::with_capacity(properties.len());
    for &property in properties {
        found.push(of_property(run(property)?));
    }
    Ok(found)
}

/// What the run of one temporal property made alone answered of it: a
/// violation where TLC ended with the status of a broken temporal property,
/// and no answer where it ended with another but holding.
pub(crate) fn of_property(answer: tlc::Answer) -> Outcome {
    alone(answer, tlc::LIVENESS)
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

/// The checks, by their places, that the next run makes: every one not
/// answered, or the first of them alone where `each_alone` says so.
fn asked(found: &[Option<Outcome>], each_alone: bool) -> Vec<usize> {
    let pending = found
        .iter()
        .enumerate()
        .filter(|(_, outcome)| outcome.is_none())
        .map(|(at, _)| at);
    if each_alone {
        pending.take(1).collect()
    } else {
        pending.collect()
    }
}

/// The check among `asked` that TLC's report `output` names a broken
/// invariant, the first it names.
fn named(plan: &[Planned<'_>], asked: &[usize], output: &str) -> Option<usize> {
    tlc::violated_invariants(output).iter().find_map(|name| {
        asked
            .iter()
            .copied()
            .find(|&at| plan[at].invariant == name.as_str())
    })
}

/// What the progress of a run that checks each of `names` at once names its
/// step by.
pub(crate) fn step_of_names(names: &[&str]) -> String {
    format!("together: {}", names.join(", "))
}

/// What the progress of a run that checks the temporal property `name` alone
/// names its step by.
pub(crate) fn step_alone(name: &str) -> String {
    format!("alone: {name}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formal::tlc::said;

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
    fn held() -> String {
        said::held(40, 17)
    }

    /// What TLC prints of a run that breaks the invariant `name`, which it
    /// names, in its tool mode, as the pinned commit's `tlc2.output.MP` words
    /// it.
    fn broke(name: &str) -> String {
        format!(
            "{}{}{}{}{}",
            said::invariant_violated(name),
            said::behaviour_follows(),
            said::state(1, "<Initial predicate>", "/\\ x = 0"),
            said::state(
                2,
                "<PExternal line 9, col 1 to line 9, col 30 of module M>",
                "/\\ x = 1"
            ),
            said::stats(12, 9, 3)
        )
    }

    /// What TLC prints of a run that breaks a temporal property, which it
    /// does not name.
    fn temporal() -> String {
        format!(
            "{}{}{}",
            said::temporal_violated(),
            said::state(1, "<Initial predicate>", "/\\ x = 0"),
            said::back_to(1, "<PStep line 3, col 1 to line 3, col 9 of module M>")
        )
    }

    /// The names each run was given, in the order of the runs.
    type Runs = Vec<Vec<String>>;

    /// Settle `plan` against TLC's answers `answers`, one for each run in
    /// order: what each check was found and the names each run checked.
    fn settled(plan: &[Planned<'_>], answers: &[(i32, String)]) -> (Vec<Outcome>, Runs) {
        let mut runs: Runs = Vec::new();
        let found = settle(plan, |invariants| {
            runs.push(invariants.iter().map(|name| name.to_string()).collect());
            let (status, output) = answers
                .get(runs.len() - 1)
                .unwrap_or_else(|| panic!("run {} was not expected: {runs:?}", runs.len()));
            Ok::<_, String>(answer(runs.len(), *status, output))
        })
        .expect("every run answers");
        (found, runs)
    }

    /// The plan of a machine with a bound and two invariant guarantees, the
    /// first with two parts made stronger.
    fn plan() -> Vec<Planned<'static>> {
        vec![
            Planned::invariant("WithinMost"),
            Planned::invariant("Guarantee1"),
            Planned {
                invariant: "Guarantee1Stronger1",
                while_held: Some(1),
            },
            Planned {
                invariant: "Guarantee1Stronger2",
                while_held: Some(1),
            },
            Planned::invariant("Guarantee2"),
        ]
    }

    /// docs/adr/0115, D15, "One search for many checks": turns red if a plan
    /// none of whose checks is broken is made by more than one run, or if
    /// that run leaves out a check or says one does not hold.
    #[test]
    fn a_plan_nothing_breaks_is_one_run() {
        let (found, runs) = settled(&plan(), &[(tlc::HOLDS, held())]);
        assert_eq!(runs.len(), 1, "{runs:?}");
        assert_eq!(
            runs[0],
            [
                "WithinMost",
                "Guarantee1",
                "Guarantee1Stronger1",
                "Guarantee1Stronger2",
                "Guarantee2"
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
                (tlc::HOLDS, held()),
            ],
        );
        assert_eq!(runs.len(), 3, "{runs:?}");
        assert!(!runs[1].iter().any(|name| name == "Guarantee1Stronger1"));
        assert_eq!(runs[2], ["Guarantee1", "Guarantee1Stronger2", "Guarantee2"]);
        match &found[2] {
            Outcome::Broken(answer) => {
                assert_eq!(answer.run, 1);
                assert!(answer
                    .output
                    .contains("Invariant Guarantee1Stronger1 is violated"));
            }
            other => panic!("Guarantee1Stronger1 is not broken by the first run: {other:?}"),
        }
        assert!(matches!(&found[0], Outcome::Broken(answer) if answer.run == 2));
        for at in [1, 3, 4] {
            assert!(found[at].holds(), "{at}: {:?}", found[at]);
        }
    }

    /// Turns red if an invariant TLC names broken in the initial state is
    /// not read as that invariant's.
    #[test]
    fn an_invariant_broken_by_the_initial_state_is_named() {
        let initial = said::invariant_violated_initially("Guarantee2", "/\\ x = 0\n");
        let (found, runs) = settled(&plan(), &[(tlc::SAFETY, initial), (tlc::HOLDS, held())]);
        assert_eq!(runs.len(), 2);
        assert!(matches!(&found[4], Outcome::Broken(answer) if answer.run == 1));
    }

    /// Turns red if a part made stronger is still asked of a guarantee that
    /// is broken, which it is too, so a run more is made of it.
    #[test]
    fn a_part_made_stronger_is_not_asked_of_a_broken_guarantee() {
        let (found, runs) = settled(
            &plan(),
            &[(tlc::SAFETY, broke("Guarantee1")), (tlc::HOLDS, held())],
        );
        assert_eq!(runs.len(), 2, "{runs:?}");
        assert_eq!(runs[1], ["WithinMost", "Guarantee2"]);
        assert!(matches!(found[1], Outcome::Broken(_)));
        assert!(matches!(found[2], Outcome::Unasked));
        assert!(matches!(found[3], Outcome::Unasked));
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
            Planned::invariant("Guarantee3"),
        ];
        let failed = "Error: Evaluating invariant Guarantee2 failed.\n";
        let (found, runs) = settled(
            &plan,
            &[
                (75, failed.to_string()),
                (tlc::HOLDS, held()),
                (75, failed.to_string()),
                (tlc::HOLDS, held()),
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

    /// The temporal properties each run was given, and what each property
    /// was found, of `properties` answered by `answers` in the order of
    /// the runs.
    fn apart_against(properties: &[&str], answers: &[(i32, String)]) -> (Vec<Outcome>, Runs) {
        let mut runs: Runs = Vec::new();
        let found = apart(properties, |property| {
            runs.push(vec![property.to_string()]);
            let (status, output) = answers
                .get(runs.len() - 1)
                .unwrap_or_else(|| panic!("run {} was not expected: {runs:?}", runs.len()));
            Ok::<_, String>(answer(runs.len(), *status, output))
        })
        .expect("every run answers");
        (found, runs)
    }

    /// docs/adr/0115, D15, "Each progress check a search of its own": turns
    /// red if temporal properties are checked by a run of several, if a run
    /// is left out after one that breaks its property, or if a property is
    /// read otherwise than by the run made of it alone. The property broken
    /// is the first, then the last: either way every property is one run,
    /// and the others hold.
    #[test]
    fn each_temporal_property_is_a_run_of_its_own() {
        let properties = ["MacrostepsEnd", "SettlesAgain", "Guarantee3"];
        for broken in [0, 2] {
            let answers: Vec<(i32, String)> = (0..properties.len())
                .map(|at| {
                    if at == broken {
                        (tlc::LIVENESS, temporal())
                    } else {
                        (tlc::HOLDS, held())
                    }
                })
                .collect();
            let (found, runs) = apart_against(&properties, &answers);
            assert_eq!(
                runs,
                [
                    vec!["MacrostepsEnd"],
                    vec!["SettlesAgain"],
                    vec!["Guarantee3"]
                ]
            );
            for (at, outcome) in found.iter().enumerate() {
                if at == broken {
                    assert!(
                        matches!(outcome, Outcome::Broken(answer) if answer.run == at + 1),
                        "{at}: {outcome:?}"
                    );
                } else {
                    assert!(outcome.holds(), "{at}: {outcome:?}");
                }
            }
        }
    }

    /// Turns red if a check run alone is read otherwise than by the status
    /// of its kind: a property's run that ends with an invariant's status
    /// breaks nothing it checked, and so does an invariant's run that ends
    /// with a temporal property's.
    #[test]
    fn a_check_run_alone_is_read_by_the_status_of_its_kind() {
        let property = ["Guarantee3"];
        let (found, _) = apart_against(&property, &[(tlc::SAFETY, broke("NoOverflow"))]);
        assert!(matches!(&found[0], Outcome::Unanswered(answer) if answer.status == tlc::SAFETY));
        let (found, _) = apart_against(&property, &[(tlc::LIVENESS, temporal())]);
        assert!(matches!(found[0], Outcome::Broken(_)));
        let (found, _) = apart_against(&property, &[(tlc::HOLDS, held())]);
        assert!(found[0].holds());
        let invariant = [Planned::invariant("Guarantee1")];
        let (found, _) = settled(&invariant, &[(tlc::LIVENESS, temporal())]);
        assert!(matches!(&found[0], Outcome::Unanswered(answer) if answer.status == tlc::LIVENESS));
    }

    /// Turns red if the progress of a run does not name each check it makes.
    #[test]
    fn a_run_is_named_by_its_checks() {
        assert_eq!(step_of_names(&["A", "B"]), "together: A, B");
        assert_eq!(step_alone("P"), "alone: P");
    }
}
