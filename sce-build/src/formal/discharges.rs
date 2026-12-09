// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The hand-written manifests held to the obligation manifest in both
//! directions (docs/adr/0169, D5): `sce-codegen formal discharges`.
//!
//! `docs/formal/proofs.json`, `models.json` and `traces.json` hold what a
//! person writes and no generator can: a proof, the runs of a model, the runs
//! of the code. Each entry that concludes (a proof, a run of a model that is to
//! hold, a recorded run that is to be accepted) may name the obligations it
//! discharges, `"discharges": [<name>, ...]`, by the names the obligation
//! manifest gives them ([`super::obligations`]). The two are compared both
//! ways, as a build system holds a target's declared outputs to what its rule
//! writes:
//!
//! - every obligation of a kind a person's proof or model discharges
//!   ([`BY_HAND`]) is named by an entry that concludes, or it is refused, with
//!   the line to write;
//! - every name an entry discharges is an obligation the generator derives, of
//!   such a kind, and the entry concludes; a name of nothing derived, one the
//!   generator's own dischargers take, and one a run that is to be refused
//!   names are each refused.
//!
//! Either refusal is `formal/discharge-mismatch`, naming each disagreement,
//! so a manifest cannot claim more than the documents ask of it nor leave out
//! what they ask. Whether the entry's proof or run holds is its own judge's
//! (`formal proofs`, `formal models`, `formal traces`): what is held here is
//! that the two manifests name one set.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::Value;

use super::models::Report;
use super::FormalError;

/// The key an entry names the obligations it discharges by.
pub const DISCHARGES: &str = "discharges";

/// The kinds of obligation a person's proof or model discharges, and so an
/// entry of a hand-written manifest: the property a construct requires
/// (docs/adr/0169, D3), whose module of the mechanism a person writes and a
/// run of the models manifest holds to its promise. Every other kind is taken
/// by the dischargers the obligation manifest names, which the generator runs.
pub const BY_HAND: &[&str] = &["property"];

/// The arrays of a traces manifest whose entries are runs, each named by its
/// `trace`.
const TRACE_ARRAYS: [&str; 5] = ["traces", "observed", "doors", "links", "events"];

/// The hand-written manifests a judgement reads, each where it is given.
#[derive(Debug, Clone, Copy, Default)]
pub struct Manifests<'a> {
    pub models: Option<&'a Path>,
    pub proofs: Option<&'a Path>,
    pub traces: Option<&'a Path>,
}

/// One entry of a hand-written manifest that names what it discharges.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The manifest, as it was given.
    pub manifest: String,
    /// The entry in it: a run of a model by its configuration and its module,
    /// a proof by its file, a recorded run by its file.
    pub place: String,
    /// Whether the entry concludes: a proof, a run that is to hold or to be
    /// accepted. A run that is to be refused discharges nothing.
    pub concludes: bool,
    /// The names of the obligations it discharges, in the order written.
    pub discharges: Vec<String>,
}

/// One obligation the generator derives, as the comparison reads it.
#[derive(Debug, Clone, Copy)]
pub struct Derived<'a> {
    pub name: &'a str,
    pub kind: &'a str,
    /// Its key, under which its discharge is kept (docs/adr/0169, D6).
    pub key: &'a str,
    /// The dischargers the obligation manifest names for it.
    pub dischargers: &'a [&'a str],
}

impl<'a> Derived<'a> {
    /// Every obligation of `manifest`.
    pub fn of(manifest: &'a super::obligations::Manifest) -> Vec<Self> {
        manifest
            .obligations
            .iter()
            .map(|obligation| Derived {
                name: &obligation.name,
                kind: obligation.kind,
                key: &obligation.key,
                dischargers: obligation.dischargers,
            })
            .collect()
    }

    /// Whether a hand-written entry is what discharges it.
    pub fn by_hand(&self) -> bool {
        BY_HAND.contains(&self.kind)
    }
}

/// The entries of `manifests` that name what they discharge, in the order of
/// the manifests (models, proofs, traces) and of their entries; or the
/// manifest that cannot be read, or whose `discharges` is no list of names,
/// each name once (`formal/declaration`).
pub fn entries(manifests: &Manifests<'_>) -> Result<Vec<Entry>, FormalError> {
    let mut entries = Vec::new();
    if let Some(path) = manifests.models {
        let (shown, manifest) = read(path)?;
        let mut problems = Vec::new();
        for model in array(&manifest, "models") {
            let module = text(model, "module");
            for run in array(model, "runs") {
                let place = format!("{} of {module}", text(run, "config"));
                let concludes = run.get("expect").and_then(Value::as_str) == Some("holds");
                push(&mut entries, &mut problems, &shown, place, concludes, run);
            }
        }
        declared(&shown, problems)?;
    }
    if let Some(path) = manifests.proofs {
        let (shown, manifest) = read(path)?;
        let mut problems = Vec::new();
        for proof in array(&manifest, "proofs") {
            let place = text(proof, "file");
            push(&mut entries, &mut problems, &shown, place, true, proof);
        }
        declared(&shown, problems)?;
    }
    if let Some(path) = manifests.traces {
        let (shown, manifest) = read(path)?;
        let mut problems = Vec::new();
        for kind in TRACE_ARRAYS {
            for run in array(&manifest, kind) {
                let place = format!("{} ({kind})", text(run, "trace"));
                let concludes = run.get("refused_at").is_none();
                push(&mut entries, &mut problems, &shown, place, concludes, run);
            }
        }
        declared(&shown, problems)?;
    }
    Ok(entries)
}

/// The manifest at `path`, as it was given, and its JSON.
fn read(path: &Path) -> Result<(String, Value), FormalError> {
    let shown = path.display().to_string();
    let text = std::fs::read_to_string(path).map_err(|e| FormalError::Declaration {
        manifest: shown.clone(),
        problems: vec![format!("cannot be read: {e}")],
    })?;
    let manifest = serde_json::from_str(&text).map_err(|e| FormalError::Declaration {
        manifest: shown.clone(),
        problems: vec![format!("is no JSON: {e}")],
    })?;
    Ok((shown, manifest))
}

/// The items of the array `key` of `value`, none where it has none.
fn array<'v>(value: &'v Value, key: &str) -> impl Iterator<Item = &'v Value> {
    value
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

/// The text `key` of `value`, or `?` where it has none: its own judge
/// refuses an entry that lacks it.
fn text(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("?")
        .to_string()
}

/// Add the entry `value` at `place` where it names what it discharges, or
/// the problem of a `discharges` that is no list of names, each once.
fn push(
    entries: &mut Vec<Entry>,
    problems: &mut Vec<String>,
    shown: &str,
    place: String,
    concludes: bool,
    value: &Value,
) {
    let Some(listed) = value.get(DISCHARGES) else {
        return;
    };
    let names: Option<Vec<String>> = listed.as_array().and_then(|items| {
        items
            .iter()
            .map(|item| {
                item.as_str()
                    .filter(|name| !name.trim().is_empty())
                    .map(str::to_string)
            })
            .collect()
    });
    let distinct = names
        .as_ref()
        .map_or(0, |names| names.iter().collect::<BTreeSet<_>>().len());
    match names {
        Some(names) if !names.is_empty() && distinct == names.len() => entries.push(Entry {
            manifest: shown.to_string(),
            place,
            concludes,
            discharges: names,
        }),
        _ => problems.push(format!(
            "{place}: {DISCHARGES} is a list of the names of the obligations it discharges, at least one and each once"
        )),
    }
}

/// `Ok` where `problems` is empty, else the declaration of `shown` refused.
fn declared(shown: &str, problems: Vec<String>) -> Result<(), FormalError> {
    if problems.is_empty() {
        Ok(())
    } else {
        Err(FormalError::Declaration {
            manifest: shown.to_string(),
            problems,
        })
    }
}

/// Where `derived` and `entries` disagree, each disagreement once, in the
/// order of the entries and then of the obligations: an entry that discharges
/// what the generator does not derive, what the generator's own dischargers
/// take, or that does not conclude; and an obligation a hand-written entry
/// discharges that no entry names, with the line to write.
pub fn mismatches(derived: &[Derived<'_>], entries: &[Entry]) -> Vec<String> {
    let by_name: BTreeMap<&str, &Derived<'_>> = derived.iter().map(|o| (o.name, o)).collect();
    let mut found = Vec::new();
    let mut named = BTreeSet::new();
    for entry in entries {
        for name in &entry.discharges {
            let at = format!("{}: {}", entry.manifest, entry.place);
            match by_name.get(name.as_str()) {
                None => found.push(format!(
                    "{at} discharges {name}, which the generator does not derive"
                )),
                Some(obligation) if !obligation.by_hand() => found.push(format!(
                    "{at} discharges {name}, which the generator's dischargers take ({}), not an entry a person writes",
                    obligation.dischargers.join(", ")
                )),
                Some(_) if !entry.concludes => found.push(format!(
                    "{at} discharges {name}, and a run that is to be refused discharges nothing"
                )),
                Some(_) => {
                    named.insert(name.as_str());
                }
            }
        }
    }
    for obligation in derived.iter().filter(|o| o.by_hand()) {
        if !named.contains(obligation.name) {
            found.push(format!(
                "{}: no entry discharges it: write \"{DISCHARGES}\": [\"{}\"] on the proof or the run that does",
                obligation.name, obligation.name
            ));
        }
    }
    found
}

/// Judge `derived` against the entries of `manifests`: a line for the
/// count of each side, and `formal/discharge-mismatch` naming every
/// disagreement where there is one.
pub fn check(
    derived: &[Derived<'_>],
    manifests: &Manifests<'_>,
    report: &mut Report<'_>,
) -> Result<(), FormalError> {
    let entries = entries(manifests)?;
    let by_hand = derived.iter().filter(|o| o.by_hand()).count();
    let named: usize = entries.iter().map(|entry| entry.discharges.len()).sum();
    (report.out)(&format!(
        "{} obligation(s) derived, {by_hand} of them discharged by a hand-written entry; {} entr(y/ies) name {named} discharge(s)",
        derived.len(),
        entries.len()
    ));
    let found = mismatches(derived, &entries);
    let shown = shown(manifests);
    if found.is_empty() {
        (report.out)(&format!(
            "{shown}: the manifests discharge exactly the derived obligations"
        ));
        return Ok(());
    }
    for mismatch in &found {
        (report.out)(&format!("FAIL {mismatch}"));
    }
    Err(FormalError::DischargeMismatch {
        manifests: shown,
        mismatches: found,
    })
}

/// The manifests a judgement read, as they were given, joined.
fn shown(manifests: &Manifests<'_>) -> String {
    let given: Vec<String> = [manifests.models, manifests.proofs, manifests.traces]
        .into_iter()
        .flatten()
        .map(|path| path.display().to_string())
        .collect();
    if given.is_empty() {
        "no hand-written manifest".to_string()
    } else {
        given.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formal::WorkDir;

    const INDUCTIVE: &[&str] = &["apalache", "tlc"];
    const TLC: &[&str] = &["tlc"];

    fn derived() -> Vec<Derived<'static>> {
        vec![
            Derived {
                name: "inductive:lamp.scxml:/scxml:TypeOK:initial",
                kind: "inductive",
                key: "",
                dischargers: INDUCTIVE,
            },
            Derived {
                name:
                    "property:deploy.yaml:/topology/a/machines/m/bindings/t:CausalLayer:CausalLayer",
                kind: "property",
                key: "",
                dischargers: TLC,
            },
        ]
    }

    const PROPERTY: &str =
        "property:deploy.yaml:/topology/a/machines/m/bindings/t:CausalLayer:CausalLayer";

    /// The three manifests of a tree in `dir`, where the models manifest's
    /// holding run of `CausalLayer` discharges `names`.
    fn written(
        dir: &WorkDir,
        names: Value,
    ) -> (std::path::PathBuf, std::path::PathBuf, std::path::PathBuf) {
        let models = dir.path().join("models.json");
        let proofs = dir.path().join("proofs.json");
        let traces = dir.path().join("traces.json");
        let mut run =
            serde_json::json!({"config": "CausalLayer.cfg", "expect": "holds", "states": 7});
        if !names.is_null() {
            run[DISCHARGES] = names;
        }
        let manifest = serde_json::json!({"v": 1, "models": [{"module": "CausalLayer", "runs": [
            run,
            {"config": "CausalLayer_without_retention.cfg", "expect": "violates", "invariant": "Kept", "without": "Retain"},
        ]}]});
        std::fs::write(&models, manifest.to_string()).expect("written");
        std::fs::write(
            &proofs,
            serde_json::json!({"v": 1, "proofs": [{"file": "a.rs"}]}).to_string(),
        )
        .expect("written");
        std::fs::write(
            &traces,
            serde_json::json!({"v": 1, "traces": [{"trace": "traces/a.json"}]}).to_string(),
        )
        .expect("written");
        (models, proofs, traces)
    }

    fn judged(paths: &(std::path::PathBuf, std::path::PathBuf, std::path::PathBuf)) -> Vec<String> {
        let manifests = Manifests {
            models: Some(&paths.0),
            proofs: Some(&paths.1),
            traces: Some(&paths.2),
        };
        mismatches(
            &derived(),
            &entries(&manifests).expect("the manifests are read"),
        )
    }

    /// Turns red if an obligation a hand-written entry discharges passes with
    /// no entry naming it (the loop over the obligations of [`BY_HAND`] in
    /// [`mismatches`]), or an entry that names what the generator does not
    /// derive passes (its `None` arm), or the two that agree are refused.
    #[test]
    fn the_formal_manifests_discharge_exactly_the_derived_obligations() {
        let dir = WorkDir::new("discharges-agree").expect("a scratch directory");
        let agreeing = written(&dir, serde_json::json!([PROPERTY]));
        assert_eq!(judged(&agreeing), Vec::<String>::new());

        let removed = written(&dir, Value::Null);
        let found = judged(&removed);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].starts_with(&format!("{PROPERTY}: no entry discharges it: write")),
            "{found:?}"
        );
        assert!(
            found[0].contains(&format!("\"discharges\": [\"{PROPERTY}\"]")),
            "{found:?}"
        );

        let added = written(
            &dir,
            serde_json::json!([
                PROPERTY,
                "property:deploy.yaml:/gone:CausalLayer:CausalLayer"
            ]),
        );
        let found = judged(&added);
        assert_eq!(
            found,
            vec![format!(
                "{}: CausalLayer.cfg of CausalLayer discharges property:deploy.yaml:/gone:CausalLayer:CausalLayer, which the generator does not derive",
                added.0.display()
            )]
        );
    }

    /// Turns red if an entry may claim an obligation the generator's own
    /// dischargers take, or a run that is to be refused may discharge one.
    #[test]
    fn an_entry_discharges_only_what_a_person_writes_and_only_where_it_concludes() {
        let dir = WorkDir::new("discharges-kinds").expect("a scratch directory");
        let inductive = written(
            &dir,
            serde_json::json!([PROPERTY, "inductive:lamp.scxml:/scxml:TypeOK:initial"]),
        );
        let found = judged(&inductive);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].ends_with("which the generator's dischargers take (apalache, tlc), not an entry a person writes"),
            "{found:?}"
        );

        let entries = vec![Entry {
            manifest: "models.json".to_string(),
            place: "CausalLayer_without_retention.cfg of CausalLayer".to_string(),
            concludes: false,
            discharges: vec![PROPERTY.to_string()],
        }];
        let found = mismatches(&derived(), &entries);
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found[0].ends_with("a run that is to be refused discharges nothing"));
        assert!(
            found[1].starts_with(PROPERTY),
            "a refusal's entry discharges nothing, so the obligation has none: {found:?}"
        );
    }

    /// Turns red if a `discharges` that is no list of names, each once, is
    /// read rather than refused as a declaration, or an entry that names none
    /// is read as one that does.
    #[test]
    fn a_discharges_that_is_no_list_of_names_is_refused() {
        let dir = WorkDir::new("discharges-shape").expect("a scratch directory");
        for bad in [
            serde_json::json!([]),
            serde_json::json!("x"),
            serde_json::json!([PROPERTY, PROPERTY]),
            serde_json::json!([""]),
            serde_json::json!([1]),
        ] {
            let paths = written(&dir, bad.clone());
            let manifests = Manifests {
                models: Some(&paths.0),
                ..Manifests::default()
            };
            match entries(&manifests) {
                Err(FormalError::Declaration { problems, .. }) => assert_eq!(
                    problems,
                    vec![format!(
                        "CausalLayer.cfg of CausalLayer: {DISCHARGES} is a list of the names of the obligations it discharges, at least one and each once"
                    )],
                    "{bad}"
                ),
                other => panic!("{bad} is read: {other:?}"),
            }
        }
        let none = written(&dir, Value::Null);
        let manifests = Manifests {
            models: Some(&none.0),
            proofs: Some(&none.1),
            traces: Some(&none.2),
        };
        assert_eq!(entries(&manifests).expect("read"), Vec::<Entry>::new());
    }

    /// Turns red if this repository's manifests cannot be read for what they
    /// discharge: a key of theirs the reader takes for `discharges`, or an
    /// entry's `discharges` that is no list of names.
    #[test]
    fn this_repositorys_manifests_are_read_for_what_they_discharge() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let models = root.join("docs/formal/models.json");
        let proofs = root.join("docs/formal/proofs.json");
        let traces = root.join("docs/formal/traces.json");
        let read = entries(&Manifests {
            models: Some(&models),
            proofs: Some(&proofs),
            traces: Some(&traces),
        });
        assert!(read.is_ok(), "{read:?}");
    }

    /// Turns red if an entry of a proofs or a traces manifest is not read, or
    /// a recorded run declared to be refused is read as one that concludes.
    #[test]
    fn every_hand_written_manifest_names_what_it_discharges() {
        let dir = WorkDir::new("discharges-all").expect("a scratch directory");
        let proofs = dir.path().join("proofs.json");
        let traces = dir.path().join("traces.json");
        std::fs::write(
            &proofs,
            serde_json::json!({"v": 1, "proofs": [{"file": "a.rs", DISCHARGES: [PROPERTY]}]})
                .to_string(),
        )
        .expect("written");
        std::fs::write(
            &traces,
            serde_json::json!({"v": 1,
                "traces": [{"trace": "traces/a.json", DISCHARGES: [PROPERTY]}],
                "doors": [{"trace": "traces/b.json", "refused_at": 3, DISCHARGES: [PROPERTY]}]})
            .to_string(),
        )
        .expect("written");
        let read = entries(&Manifests {
            proofs: Some(&proofs),
            traces: Some(&traces),
            ..Manifests::default()
        })
        .expect("read");
        let seen: Vec<(&str, bool)> = read
            .iter()
            .map(|entry| (entry.place.as_str(), entry.concludes))
            .collect();
        assert_eq!(
            seen,
            vec![
                ("a.rs", true),
                ("traces/a.json (traces)", true),
                ("traces/b.json (doors)", false),
            ]
        );
    }
}
