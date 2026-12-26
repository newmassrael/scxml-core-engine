// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The recomputation of the records a judgment reads (docs/adr/0169, D6, and
//! its settlement 4): of the attested records of a set of documents'
//! obligations, every one made by a tool whose digest no judgment has judged
//! before and a uniform sample of one in the rate of the others, drawn by the
//! judgment's seed and each record's key ([`super::attestation::to_recompute`]), is
//! discharged again, and the verdict the run reaches is held to the one the
//! record states. A recomputation that disagrees voids the record, which is
//! `formal/discharge-unattested`; one whose run reaches no verdict judges
//! nothing, and is said so.
//!
//! The draw and the comparison are a function of the records, the seed, the
//! rate and the tools judged before, and of what each run concludes: the
//! same records and seed recompute the same records, in the order they were
//! read, and compare them alike on every machine. What runs a discharger is
//! the caller's ([`super::discharger`] for an inductive obligation), so a
//! record is recomputed by the discharger its judgment names. What a
//! disagreement revokes beyond the record (every record of its executor
//! since its last agreeing sample, and the executor's key) is written by the
//! integrator, which holds the keys.

use std::collections::BTreeSet;

use super::attestation::{to_recompute, Judgment, Verdict};
use super::FormalError;

/// What a discharger concluded when it ran again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Again {
    /// The run reached this verdict.
    Verdict(Verdict),
    /// The run reached none (a timeout, a tool out of memory, one that could
    /// not run), and why.
    NoVerdict(String),
}

/// How a record compares with its recomputation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Recomputed {
    /// The run reached the verdict the record states.
    Agrees,
    /// The run reached another: the record is void.
    Disagrees { recorded: Verdict, again: Verdict },
    /// The run reached no verdict, and why: the record is neither confirmed
    /// nor voided.
    NoVerdict(String),
}

/// One record recomputed.
#[derive(Debug, Clone, PartialEq)]
pub struct Recomputation<'a> {
    pub judgment: &'a Judgment,
    pub recomputed: Recomputed,
}

/// `recorded` held to what its recomputation concluded.
pub fn compare(recorded: Verdict, again: Again) -> Recomputed {
    match again {
        Again::Verdict(verdict) if verdict == recorded => Recomputed::Agrees,
        Again::Verdict(again) => Recomputed::Disagrees { recorded, again },
        Again::NoVerdict(why) => Recomputed::NoVerdict(why),
    }
}

/// The records of `read` a judgment drawn from `seed` recomputes, every
/// one of a tool whose digest is not in `judged_tools` and one in `rate` of
/// the others, each run again by `run` and compared with its verdict, in the
/// order of `read`. `run` is called for those records alone; an error it
/// answers ends the recomputation.
pub fn recompute<'a>(
    read: &'a [Judgment],
    judged_tools: &BTreeSet<&str>,
    seed: &[u8],
    rate: u32,
    mut run: impl FnMut(&Judgment) -> Result<Again, FormalError>,
) -> Result<Vec<Recomputation<'a>>, FormalError> {
    to_recompute(read, judged_tools, seed, rate)
        .into_iter()
        .map(|judgment| {
            let again = run(judgment)?;
            Ok(Recomputation {
                judgment,
                recomputed: compare(judgment.verdict, again),
            })
        })
        .collect()
}

/// The records `recomputed` voids, as `formal/discharge-unattested`
/// naming each with the verdict it states and the one its recomputation
/// reached; none where every recomputation agrees or reached no verdict.
pub fn voided(recomputed: &[Recomputation<'_>]) -> Option<FormalError> {
    let problems: Vec<String> = recomputed
        .iter()
        .filter_map(|one| match &one.recomputed {
            Recomputed::Disagrees { recorded, again } => Some(format!(
                "{} (key {}, record {} of {}): recorded {}, recomputed {}: the record is void",
                one.judgment.obligation,
                one.judgment.key,
                one.judgment.sequence,
                one.judgment.executor,
                shown(*recorded),
                shown(*again)
            )),
            Recomputed::Agrees | Recomputed::NoVerdict(_) => None,
        })
        .collect();
    (!problems.is_empty()).then(|| FormalError::DischargeUnattested {
        record: "a recomputation of the sample".to_string(),
        problems,
    })
}

/// A verdict as a judgment writes it.
pub fn shown(verdict: Verdict) -> &'static str {
    match verdict {
        Verdict::Holds => "holds",
        Verdict::Refuted => "refuted",
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::formal::attestation::{Outcome, Run};
    use crate::formal::discharge::{sha256_hex, Tool};

    /// A record of obligation `n`, its key drawn from `n`, made by the tool
    /// of digest `tool`, stating `outcome`.
    fn record(n: u32, tool: char, outcome: Outcome) -> Judgment {
        let key = sha256_hex(&n.to_be_bytes());
        let name = format!("inductive:lamp.scxml:/scxml:Safe{n}:initial");
        Judgment::of(Run {
            generator: &"0".repeat(64),
            obligation: &name,
            key: &key,
            discharger: "apalache",
            tool: Tool {
                name: "apalache".to_string(),
                version: "0.47.2".to_string(),
                sha256: tool.to_string().repeat(64),
            },
            outcome,
            detail: (outcome == Outcome::Refuted).then(|| "a step violates it".to_string()),
            counts: BTreeMap::new(),
            bounds: None,
            output: b"printed\n",
            executor: "integrator-1",
            sequence: u64::from(n),
        })
        .expect("a verdict is a record")
    }

    /// Turns red if a run that reaches the recorded verdict is read as a
    /// disagreement, another verdict as an agreement, or no verdict as
    /// either.
    #[test]
    fn a_recomputation_agrees_only_with_the_verdict_recorded() {
        assert_eq!(
            compare(Verdict::Holds, Again::Verdict(Verdict::Holds)),
            Recomputed::Agrees
        );
        assert_eq!(
            compare(Verdict::Holds, Again::Verdict(Verdict::Refuted)),
            Recomputed::Disagrees {
                recorded: Verdict::Holds,
                again: Verdict::Refuted
            }
        );
        assert_eq!(
            compare(Verdict::Refuted, Again::Verdict(Verdict::Holds)),
            Recomputed::Disagrees {
                recorded: Verdict::Refuted,
                again: Verdict::Holds
            }
        );
        assert_eq!(
            compare(Verdict::Refuted, Again::NoVerdict("timeout".to_string())),
            Recomputed::NoVerdict("timeout".to_string())
        );
    }

    /// Turns red if the records recomputed are not the ones the seed draws,
    /// if a record outside the sample is run, if one seed draws differently
    /// twice, or if the records come back in another order than read.
    #[test]
    fn the_seed_draws_the_records_run_again_and_the_same_seed_draws_them_again() {
        let read: Vec<Judgment> = (0..640u32)
            .map(|n| record(n, 'd', Outcome::Holds))
            .collect();
        let judged: BTreeSet<&str> = [read[0].tool.sha256.as_str()].into_iter().collect();
        let mut ran = Vec::new();
        let first = recompute(&read, &judged, b"judgment-7", 32, |judgment| {
            ran.push(judgment.key.clone());
            Ok(Again::Verdict(Verdict::Holds))
        })
        .expect("every run reaches a verdict");
        let drawn: Vec<&str> = read
            .iter()
            .filter(|judgment| {
                crate::formal::attestation::sampled(b"judgment-7", &judgment.key, 32)
            })
            .map(|judgment| judgment.key.as_str())
            .collect();
        assert!(
            !drawn.is_empty() && drawn.len() < read.len(),
            "{} drawn",
            drawn.len()
        );
        assert_eq!(
            ran, drawn,
            "only the records drawn are run, in the order read"
        );
        let keys: Vec<&str> = first.iter().map(|one| one.judgment.key.as_str()).collect();
        assert_eq!(keys, drawn);
        assert!(first.iter().all(|one| one.recomputed == Recomputed::Agrees));
        let second = recompute(&read, &judged, b"judgment-7", 32, |_| {
            Ok(Again::Verdict(Verdict::Holds))
        })
        .expect("every run reaches a verdict");
        assert_eq!(first, second);
        assert!(voided(&first).is_none());
    }

    /// Turns red if a record of a tool no judgment judged before is left out
    /// of the sample, or a disagreement among the records recomputed is not
    /// voided by name while an agreement and a run with no verdict are.
    #[test]
    fn every_record_of_a_new_tool_is_recomputed_and_a_disagreement_voids_it() {
        let read = vec![
            record(1, 'e', Outcome::Holds),
            record(2, 'e', Outcome::Refuted),
            record(3, 'e', Outcome::Holds),
        ];
        let judged: BTreeSet<&str> = BTreeSet::new();
        let recomputed = recompute(&read, &judged, b"any", u32::MAX, |judgment| {
            Ok(match judgment.sequence {
                1 => Again::Verdict(Verdict::Holds),
                2 => Again::Verdict(Verdict::Holds),
                _ => Again::NoVerdict("the tool ran out of memory".to_string()),
            })
        })
        .expect("the runs end");
        assert_eq!(recomputed.len(), 3, "every record of a new tool");
        assert_eq!(recomputed[0].recomputed, Recomputed::Agrees);
        assert_eq!(
            recomputed[1].recomputed,
            Recomputed::Disagrees {
                recorded: Verdict::Refuted,
                again: Verdict::Holds
            }
        );
        assert_eq!(
            recomputed[2].recomputed,
            Recomputed::NoVerdict("the tool ran out of memory".to_string())
        );
        match voided(&recomputed) {
            Some(FormalError::DischargeUnattested { problems, .. }) => {
                assert_eq!(problems.len(), 1, "{problems:?}");
                assert!(
                    problems[0].contains(&read[1].obligation)
                        && problems[0].contains("recorded refuted, recomputed holds"),
                    "{problems:?}"
                );
            }
            other => panic!("the disagreement voids its record: {other:?}"),
        }
    }

    /// Turns red if an error a run answers is swallowed rather than ending
    /// the recomputation.
    #[test]
    fn a_run_that_fails_ends_the_recomputation() {
        let read = vec![record(1, 'f', Outcome::Holds)];
        let judged: BTreeSet<&str> = BTreeSet::new();
        let ended = recompute(&read, &judged, b"any", 1, |_| {
            Err(FormalError::ToolUnavailable {
                tool: "Apalache".to_string(),
                detail: "not installed".to_string(),
            })
        });
        assert!(
            matches!(ended, Err(FormalError::ToolUnavailable { .. })),
            "{ended:?}"
        );
    }
}
