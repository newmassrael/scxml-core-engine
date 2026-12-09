// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! What a judgment decides of a candidate (docs/adr/0169, D7), for the
//! documents of its merge result:
//!
//! 1. every obligation the candidate's generator derives has a passing
//!    discharge under its key that an executor of the integrator attests
//!    ([`super::attestation`]); one that has none is refused as
//!    `formal/obligation-undischarged`, naming each with what its key holds,
//!    but for an obligation the grandfather list holds, which is reported and
//!    does not block;
//! 2. the derivation is monotone: every obligation the base's generator
//!    derives of the same documents the candidate's derives too, unless every
//!    commit of the range that changes the deriver changes nothing else and
//!    gives its reason in a bullet `- Spec: <why>`
//!    (`formal/derivation-narrowed`);
//! 3. the hand-written manifests agree with the derivation both ways
//!    ([`super::discharges`]);
//! 4. the grandfather list only shrank ([`super::grandfather`]), each entry
//!    held to the discharge its obligation has now.
//!
//! Every refusal is judged and said: one red never hides another. The
//! discharges themselves, the sample a judgment recomputes and the queue
//! that waits for them are the integrator's; this is the decision over what
//! they left in the store.

use std::collections::BTreeSet;
use std::path::Path;

use super::attestation::{self, Executors, Found, Verdict};
use super::derived::Read;
use super::discharge::Store;
use super::discharges::{self, Derived, Manifests};
use super::grandfather::{self, List};
use super::isolation::{names_its_reason, range_spec, Repository};
use super::models::Report;
use super::FormalError;

/// This repository's deriver of obligations, by default: what a commit that
/// narrows the derivation for a reason changes alone.
pub const DERIVER: &[&str] = &["sce-build/src/formal/obligations.rs"];

/// A grandfather list, by the path it was read from, and its base's.
#[derive(Debug, Clone, Copy)]
pub struct Lists<'a> {
    pub shown: &'a str,
    pub candidate: &'a List,
    pub base: Option<&'a List>,
}

/// What one judgment reads.
#[derive(Debug, Clone, Copy)]
pub struct Case<'a> {
    /// The obligations the candidate's generator derives.
    pub derived: &'a [Derived<'a>],
    /// The manifest the base's generator wrote of the same documents, by the
    /// path it was read from.
    pub base: Option<(&'a str, &'a Read)>,
    /// The commits that narrow the derivation for a reason, where every
    /// commit of the range that changes the deriver does
    /// ([`reasoned_narrowing`]).
    pub reasoned: Option<&'a [String]>,
    pub manifests: Manifests<'a>,
    pub lists: Option<Lists<'a>>,
    /// The discharge cache, whose integrator's namespace is read.
    pub store: &'a Store,
    pub trust: &'a Executors,
}

/// Whether `path` is of the deriver: one of its paths, or under one of its
/// directories.
fn of_deriver(deriver: &[String], path: &str) -> bool {
    deriver.iter().any(|named| {
        let named = named.trim_end_matches('/');
        path == named
            || path
                .strip_prefix(named)
                .is_some_and(|rest| rest.starts_with('/'))
    })
}

/// The commits of `range` in the work tree that holds `root` that change
/// `deriver`, each by its short name and subject, where every one of them
/// changes nothing else and gives its reason, and there is one; otherwise
/// none, and a narrowed derivation is refused.
pub fn reasoned_narrowing(
    root: &Path,
    range: &str,
    deriver: &[String],
) -> Result<Option<Vec<String>>, FormalError> {
    let unreadable = |detail: String| FormalError::ToolUnavailable {
        tool: "git".to_string(),
        detail,
    };
    let range = range_spec(range).map_err(unreadable)?;
    let repository = Repository::new(root);
    let mut reasoned = Vec::new();
    for commit in repository.commits(&range).map_err(unreadable)? {
        let changed = repository.changed(&commit).map_err(unreadable)?;
        if !changed.iter().any(|path| of_deriver(deriver, path)) {
            continue;
        }
        let message = repository.message(&commit).map_err(unreadable)?;
        if !changed.iter().all(|path| of_deriver(deriver, path)) || !names_its_reason(&message) {
            return Ok(None);
        }
        let short = commit.get(..11).unwrap_or(commit.as_str());
        reasoned.push(format!("{short} {}", message.lines().next().unwrap_or("")));
    }
    Ok((!reasoned.is_empty()).then_some(reasoned))
}

/// The obligations of `base` that `derived` does not have, in the order of
/// the base's manifest.
pub fn narrowed(derived: &[Derived<'_>], base: &Read) -> Vec<String> {
    let names: BTreeSet<&str> = derived.iter().map(|obligation| obligation.name).collect();
    base.obligations
        .iter()
        .filter(|obligation| !names.contains(obligation.name.as_str()))
        .map(|obligation| obligation.name.clone())
        .collect()
}

/// Judge `case`: a line for each refusal and for each count, and every
/// refusal as one error, `FormalError::Judged` where there are several.
pub fn judge(case: &Case<'_>, report: &mut Report<'_>) -> Result<(), FormalError> {
    let mut refusals = Vec::new();

    if let Some((shown, base)) = case.base {
        let gone = narrowed(case.derived, base);
        if gone.is_empty() {
            (report.out)(&format!(
                "{shown}: the candidate's generator derives every obligation the base's does ({})",
                base.obligations.len()
            ));
        } else if let Some(commits) = case.reasoned {
            (report.out)(&format!(
                "{shown}: {} obligation(s) derived no more, narrowed for a reason by {}",
                gone.len(),
                commits.join("; ")
            ));
            for name in &gone {
                (report.out)(&format!("NARROWED {name}"));
            }
        } else {
            for name in &gone {
                (report.out)(&format!(
                    "FAIL {name}: the base's generator derives it and the candidate's does not"
                ));
            }
            refusals.push(FormalError::DerivationNarrowed {
                base: shown.to_string(),
                obligations: gone,
            });
        }
    }

    let mut passing: BTreeSet<&str> = BTreeSet::new();
    let mut undischarged = Vec::new();
    let mut grandfathered = 0usize;
    for obligation in case.derived {
        let held = match attestation::find(case.store, obligation.key, case.trust) {
            Ok(Some(Found::Admitted(judgment))) if judgment.verdict == Verdict::Holds => {
                passing.insert(obligation.name);
                continue;
            }
            Ok(Some(Found::Admitted(judgment))) => judgment.concluded(),
            Ok(Some(Found::Void(why))) => format!("its record is void: {why}"),
            Ok(None) => "no record under its key".to_string(),
            Err(err) => {
                let why = format!("its record is refused: {err}");
                refusals.push(err);
                why
            }
        };
        let line = format!("{}: {held}", obligation.name);
        if case
            .lists
            .is_some_and(|lists| lists.candidate.holds(obligation.name))
        {
            grandfathered += 1;
            (report.out)(&format!("GRANDFATHERED {line}"));
        } else {
            (report.out)(&format!("FAIL {line}"));
            undischarged.push(line);
        }
    }
    (report.out)(&format!(
        "{} obligation(s) derived: {} discharged, {grandfathered} grandfathered, {} undischarged",
        case.derived.len(),
        passing.len(),
        undischarged.len()
    ));
    if !undischarged.is_empty() {
        refusals.push(FormalError::ObligationUndischarged {
            store: case.store.root().display().to_string(),
            obligations: undischarged,
        });
    }

    if let Err(err) = discharges::check(case.derived, &case.manifests, report) {
        refusals.push(err);
    }

    if let Some(lists) = case.lists {
        let base_kinds = case.base.map(|(_, base)| base.kinds());
        let base = lists
            .base
            .zip(base_kinds.as_ref())
            .map(|(list, kinds)| grandfather::Base { list, kinds });
        let passes = |name: &str| passing.contains(name);
        if let Err(err) = grandfather::judge(
            lists.shown,
            lists.candidate,
            base,
            case.derived,
            &passes,
            report,
        ) {
            refusals.push(err);
        }
    }

    match refusals.len() {
        0 => Ok(()),
        1 => Err(refusals.remove(0)),
        _ => Err(FormalError::Judged { refusals }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_of_the_deriver_by_its_name_or_its_directory() {
        let deriver = [
            "sce-build/src/formal/obligations.rs".to_string(),
            "tools/deriver/".to_string(),
        ];
        assert!(of_deriver(&deriver, "sce-build/src/formal/obligations.rs"));
        assert!(of_deriver(&deriver, "tools/deriver/rules.toml"));
        assert!(!of_deriver(&deriver, "tools/deriver-old/rules.toml"));
        assert!(!of_deriver(
            &deriver,
            "sce-build/src/formal/obligations.rs.orig"
        ));
    }
}
