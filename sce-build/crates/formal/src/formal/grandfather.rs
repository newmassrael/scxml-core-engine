// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The grandfather list of docs/adr/0169, D9: the obligations that failed when
//! the derivation of their kind was introduced, by name, with the verdict each
//! had, so that a kind can be derived on a tree that does not hold all of it
//! yet without letting a new failure in.
//!
//! The list is a baseline that only shrinks (Sadowski et al., Lessons from
//! Building Static Analysis Tools at Google, 2018). It is written by the
//! generator ([`List::of`], [`List::text`]), committed at
//! [`DEFAULT_LIST`], and held three ways:
//!
//! - an entry names an obligation the generator derives, of the kind it
//!   names, and that fails: one whose obligation passes now, or is derived no
//!   more, is stale (`formal/grandfather-stale`), so the change that fixes it
//!   takes it off in the same commit;
//! - a candidate's list holds no entry its base's does not
//!   (`formal/grandfather-grew`), but in the commit that introduces a kind's
//!   derivation, which may add entries of that kind alone: a kind is
//!   introduced where the candidate derives obligations of it and the base
//!   derives none;
//! - a grandfathered obligation is still discharged and reported with every
//!   judgment, and does not block it; every other obligation does
//!   (docs/adr/0169, D7).
//!
//! Its wire form is `schemas/sce-formal-grandfathered.v1.schema.json`.

use std::collections::BTreeSet;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::discharges::Derived;
use super::models::Report;
use super::FormalError;

/// The surface's stability (`SCE_WIRE_CONTRACTS.md`), which the header of
/// `schemas/sce-formal-grandfathered.v1.schema.json` repeats.
pub const GRANDFATHERED_SCHEMA_STATUS: &str = "pre-release";

/// The version of the list's format this judge writes and reads.
pub const VERSION: u32 = 1;

/// Where this repository keeps its list, from the work tree's root.
pub const DEFAULT_LIST: &str = "docs/formal/grandfathered.json";

/// A grandfather list (`schemas/sce-formal-grandfathered.v1.schema.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct List {
    pub v: u32,
    /// The entries, in the order of their names, each name once.
    pub grandfathered: Vec<Entry>,
}

/// One obligation that failed where its kind was introduced.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    /// Its name, as the obligation manifest gives it.
    pub name: String,
    /// Its kind, the first part of its name.
    pub kind: String,
    /// What its discharge answered where it was grandfathered.
    pub verdict: String,
}

impl List {
    /// The list of `failing`, in the order of their names, each once: what
    /// the generator writes where a kind's derivation is introduced.
    pub fn of(failing: impl IntoIterator<Item = Entry>) -> Self {
        let mut grandfathered: Vec<Entry> = failing.into_iter().collect();
        grandfathered.sort();
        grandfathered.dedup_by(|a, b| a.name == b.name);
        Self {
            v: VERSION,
            grandfathered,
        }
    }

    /// The list's text, as it is committed: JSON, two spaces deep, and a
    /// newline at its end.
    pub fn text(&self) -> String {
        let text = serde_json::to_string_pretty(self)
            .expect("a grandfather list is JSON: a number and texts");
        format!("{text}\n")
    }

    /// Whether the obligation `name` is grandfathered: its failure is
    /// reported and does not block a judgment.
    pub fn holds(&self, name: &str) -> bool {
        self.grandfathered
            .binary_search_by(|entry| entry.name.as_str().cmp(name))
            .is_ok()
    }
}

/// The list `text` holds, or every problem with it: no list, another
/// version, an entry with an empty part, a kind its name is not of, or
/// entries out of the order of their names or a name twice.
pub fn parse(text: &str) -> Result<List, Vec<String>> {
    let list: List =
        serde_json::from_str(text).map_err(|e| vec![format!("is no grandfather list: {e}")])?;
    let mut problems = Vec::new();
    if list.v != VERSION {
        problems.push(format!(
            "the list is of version {}, and this judge reads version {VERSION} (\"v\": {VERSION})",
            list.v
        ));
    }
    for entry in &list.grandfathered {
        if [&entry.name, &entry.kind, &entry.verdict]
            .iter()
            .any(|part| part.trim().is_empty())
        {
            problems.push(format!(
                "{}: an entry names its obligation, its kind and its verdict, none of them empty",
                entry.name
            ));
        } else if !entry
            .name
            .strip_prefix(entry.kind.as_str())
            .is_some_and(|rest| rest.starts_with(':'))
        {
            problems.push(format!(
                "{}: named as of the kind {}, and its name is of another",
                entry.name, entry.kind
            ));
        }
    }
    for pair in list.grandfathered.windows(2) {
        if pair[0].name >= pair[1].name {
            problems.push(format!(
                "{} after {}: the entries are in the order of their names, each once",
                pair[1].name, pair[0].name
            ));
        }
    }
    if problems.is_empty() {
        Ok(list)
    } else {
        Err(problems)
    }
}

/// The list at `path`, or why it is none (`formal/declaration`).
pub fn read(path: &Path) -> Result<List, FormalError> {
    let shown = path.display().to_string();
    let text = std::fs::read_to_string(path).map_err(|e| FormalError::Declaration {
        manifest: shown.clone(),
        problems: vec![format!("cannot be read: {e}")],
    })?;
    parse(&text).map_err(|problems| FormalError::Declaration {
        manifest: shown,
        problems,
    })
}

/// The kinds `candidate` derives obligations of and the base derives none
/// of, `base` being the kinds the base derives: the kinds whose derivation
/// the candidate introduces.
pub fn introduced<'a>(candidate: &[Derived<'a>], base: &BTreeSet<&str>) -> BTreeSet<&'a str> {
    candidate
        .iter()
        .map(|obligation| obligation.kind)
        .filter(|kind| !base.contains(kind))
        .collect()
}

/// Each entry of `candidate` that `base` does not have, but for an entry
/// of a kind in `introduced`, in the order of the list.
pub fn grew(candidate: &List, base: &List, introduced: &BTreeSet<&str>) -> Vec<String> {
    candidate
        .grandfathered
        .iter()
        .filter(|entry| !base.holds(&entry.name) && !introduced.contains(entry.kind.as_str()))
        .map(|entry| {
            format!(
                "{}: grandfathered here and not at the base, and the derivation of {} is not introduced here: the list only shrinks",
                entry.name, entry.kind
            )
        })
        .collect()
}

/// Each entry of `list` that is stale against `derived`: one whose
/// obligation the generator derives no more, or of another kind than it
/// names, or that `passes` says passes now, in the order of the list.
pub fn stale(list: &List, derived: &[Derived<'_>], passes: &dyn Fn(&str) -> bool) -> Vec<String> {
    let mut found = Vec::new();
    for entry in &list.grandfathered {
        match derived
            .iter()
            .find(|obligation| obligation.name == entry.name)
        {
            None => found.push(format!(
                "{}: grandfathered, and the generator derives it no more: take it off the list",
                entry.name
            )),
            Some(obligation) if obligation.kind != entry.kind => found.push(format!(
                "{}: grandfathered as of the kind {}, and it is of the kind {}",
                entry.name, entry.kind, obligation.kind
            )),
            Some(_) if passes(&entry.name) => found.push(format!(
                "{}: grandfathered, and it passes now: take it off the list",
                entry.name
            )),
            Some(_) => {}
        }
    }
    found
}

/// What the discharge of one obligation concludes, as a list is written from
/// it: none where it passes, what refutes it where it fails, or why it has
/// no verdict.
pub type Concluded = Result<Option<String>, String>;

/// The list a candidate commits, written from the discharges of its
/// obligations: each entry of `current` whose obligation is still derived,
/// of the kind it names, and does not pass, as it was grandfathered; and,
/// of each kind of `introduced`, each obligation that fails and is not
/// listed yet, with what refutes it. `concluded` says what the discharge of
/// an obligation concludes. An obligation of a kind introduced whose
/// discharge reached no verdict is refused as
/// `formal/obligation-undischarged` (`store` the cache it was read from):
/// a kind is introduced with every one of its obligations judged, and the
/// list never holds what was not. With no kind introduced the list only
/// shrinks.
pub fn written(
    current: &List,
    derived: &[Derived<'_>],
    introduced: &BTreeSet<&str>,
    store: &str,
    concluded: &dyn Fn(&Derived<'_>) -> Concluded,
) -> Result<List, FormalError> {
    let mut entries: Vec<Entry> = Vec::new();
    for entry in &current.grandfathered {
        let Some(obligation) = derived
            .iter()
            .find(|obligation| obligation.name == entry.name)
        else {
            continue;
        };
        if obligation.kind == entry.kind && !matches!(concluded(obligation), Ok(None)) {
            entries.push(entry.clone());
        }
    }
    let mut undischarged = Vec::new();
    for obligation in derived
        .iter()
        .filter(|obligation| introduced.contains(obligation.kind))
    {
        if entries.iter().any(|entry| entry.name == obligation.name) {
            continue;
        }
        match concluded(obligation) {
            Ok(None) => {}
            Ok(Some(verdict)) => entries.push(Entry {
                name: obligation.name.to_string(),
                kind: obligation.kind.to_string(),
                verdict,
            }),
            Err(why) => undischarged.push(format!(
                "{}: {why}, and its kind is introduced here: discharge it before it is grandfathered",
                obligation.name
            )),
        }
    }
    if undischarged.is_empty() {
        Ok(List::of(entries))
    } else {
        Err(FormalError::ObligationUndischarged {
            store: store.to_string(),
            obligations: undischarged,
        })
    }
}

/// The base a candidate's list is held to: its list, and the kinds of the
/// obligations its generator derives.
#[derive(Debug, Clone, Copy)]
pub struct Base<'a> {
    pub list: &'a List,
    pub kinds: &'a BTreeSet<&'a str>,
}

/// Hold the list at `shown` to its base and to the obligations derived:
/// `formal/grandfather-grew` where it holds an entry its base does not
/// outside the kinds the candidate introduces, else
/// `formal/grandfather-stale` where an entry is stale. With no base, the
/// list is the first, and is held to the derivation alone.
pub fn check(
    shown: &str,
    candidate: &List,
    base: Option<Base<'_>>,
    derived: &[Derived<'_>],
    passes: &dyn Fn(&str) -> bool,
) -> Result<(), FormalError> {
    if let Some(base) = base {
        let entries = grew(candidate, base.list, &introduced(derived, base.kinds));
        if !entries.is_empty() {
            return Err(FormalError::GrandfatherGrew {
                list: shown.to_string(),
                entries,
            });
        }
    }
    let entries = stale(candidate, derived, passes);
    if entries.is_empty() {
        Ok(())
    } else {
        Err(FormalError::GrandfatherStale {
            list: shown.to_string(),
            entries,
        })
    }
}

/// [`check`], said: a line for the list's count, and a line for each entry
/// refused.
pub fn judge(
    shown: &str,
    candidate: &List,
    base: Option<Base<'_>>,
    derived: &[Derived<'_>],
    passes: &dyn Fn(&str) -> bool,
    report: &mut Report<'_>,
) -> Result<(), FormalError> {
    (report.out)(&format!(
        "{shown}: {} obligation(s) grandfathered, of {} derived",
        candidate.grandfathered.len(),
        derived.len()
    ));
    let judged = check(shown, candidate, base, derived, passes);
    match &judged {
        Ok(()) => (report.out)(&format!(
            "{shown}: every entry fails where it is derived, and the list did not grow"
        )),
        Err(FormalError::GrandfatherGrew { entries, .. })
        | Err(FormalError::GrandfatherStale { entries, .. }) => {
            for entry in entries {
                (report.out)(&format!("FAIL {entry}"));
            }
        }
        Err(_) => {}
    }
    judged
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    /// A list the generator writes, of two entries of one kind.
    const LIST: &str = r#"{
  "v": 1,
  "grandfathered": [
    {
      "name": "inductive:lamp.scxml:/scxml:Safe:Off",
      "kind": "inductive",
      "verdict": "refuted by apalache: a step of Off from a state of Safe ends outside it"
    },
    {
      "name": "inductive:lamp.scxml:/scxml:Safe:On",
      "kind": "inductive",
      "verdict": "refuted by apalache: a step of On from a state of Safe ends outside it"
    }
  ]
}
"#;

    type Mutation = (&'static str, fn(&mut Value));

    fn schema() -> Value {
        serde_json::from_str(include_str!(
            "../../../../../schemas/sce-formal-grandfathered.v1.schema.json"
        ))
        .expect("the grandfather schema is JSON")
    }

    fn validator(schema: &Value) -> jsonschema::JSONSchema {
        jsonschema::JSONSchema::options()
            .with_draft(jsonschema::Draft::Draft7)
            .compile(schema)
            .expect("the grandfather schema compiles")
    }

    #[test]
    fn schema_file_declares_status() {
        assert_eq!(
            schema()["x-sce-schema-status"].as_str(),
            Some(GRANDFATHERED_SCHEMA_STATUS),
            "schemas/sce-formal-grandfathered.v1.schema.json x-sce-schema-status disagrees \
             with GRANDFATHERED_SCHEMA_STATUS; SCE_WIRE_CONTRACTS.md requires one commit to \
             move both",
        );
    }

    /// Turns red if a list the generator writes leaves the schema, or the
    /// reader stops reading one the schema describes.
    #[test]
    fn a_grandfather_list_validates_against_the_wire_schema() {
        let list = parse(LIST).expect("the list is read");
        assert_eq!(list.grandfathered.len(), 2);
        assert_eq!(
            list.text(),
            LIST,
            "the generator writes the list as it is kept"
        );
        let schema = schema();
        for text in [
            LIST,
            include_str!("../../../../../docs/formal/grandfathered.json"),
        ] {
            let instance: Value = serde_json::from_str(text).expect("the list is JSON");
            let found: Vec<String> = match validator(&schema).validate(&instance) {
                Ok(()) => Vec::new(),
                Err(errors) => errors.map(|e| e.to_string()).collect(),
            };
            assert!(found.is_empty(), "{found:?}");
            assert!(parse(text).is_ok(), "{text}");
        }
        assert_eq!(
            schema["properties"]["v"]["const"].as_u64(),
            Some(u64::from(VERSION))
        );
    }

    /// Turns red if the schema accepts a list the reader refuses: each case
    /// changes one field of a list first shown valid, and the reader refuses
    /// it too.
    #[test]
    fn the_grandfather_schema_rejects_what_the_reader_refuses() {
        let schema = schema();
        let held = validator(&schema);
        let valid: Value = serde_json::from_str(LIST).expect("the list is JSON");
        assert!(
            held.validate(&valid).is_ok(),
            "the control list must be valid, or a refusal below shows nothing"
        );
        let cases: [Mutation; 6] = [
            ("another version", |l| l["v"] = serde_json::json!(2)),
            ("a member the list does not have", |l| {
                l["note"] = serde_json::json!("x");
            }),
            ("an entry with no verdict", |l| {
                l["grandfathered"][0]
                    .as_object_mut()
                    .expect("an entry is an object")
                    .remove("verdict");
            }),
            ("an entry with an empty verdict", |l| {
                l["grandfathered"][0]["verdict"] = serde_json::json!(" ");
            }),
            ("a name of no kind", |l| {
                l["grandfathered"][1]["name"] = serde_json::json!("Safe");
            }),
            ("a kind that is no kind's name", |l| {
                l["grandfathered"][1]["kind"] = serde_json::json!("Inductive");
            }),
        ];
        for (case, change) in cases {
            let mut changed = valid.clone();
            change(&mut changed);
            assert!(held.validate(&changed).is_err(), "{case} must be refused");
            assert!(
                parse(&changed.to_string()).is_err(),
                "the reader must refuse {case} too"
            );
        }
    }

    fn entry(name: &str, kind: &str) -> Entry {
        Entry {
            name: name.to_string(),
            kind: kind.to_string(),
            verdict: "refuted by apalache: a step of Off from a state of Inv ends outside it"
                .to_string(),
        }
    }

    /// Turns red if the list the generator writes is not in the order of its
    /// names, each once, or does not read back as itself.
    #[test]
    fn a_written_list_reads_back_as_itself() {
        let list = List::of([
            entry("inductive:b.scxml:/scxml:C:Off", "inductive"),
            entry("inductive:a.scxml:/scxml:C:On", "inductive"),
            entry("inductive:b.scxml:/scxml:C:Off", "inductive"),
        ]);
        assert_eq!(list.grandfathered.len(), 2);
        assert_eq!(list.grandfathered[0].name, "inductive:a.scxml:/scxml:C:On");
        assert_eq!(parse(&list.text()), Ok(list.clone()));
        assert!(list.text().ends_with("}\n"));
        assert!(list.holds("inductive:b.scxml:/scxml:C:Off"));
        assert!(!list.holds("inductive:c.scxml:/scxml:C:Off"));
    }

    fn derived<'a>(names: &[(&'a str, &'a str)]) -> Vec<Derived<'a>> {
        names
            .iter()
            .map(|&(name, kind)| Derived {
                name,
                kind,
                key: "",
                dischargers: &["apalache", "tlc"],
            })
            .collect()
    }

    const ON: &str = "inductive:lamp.scxml:/scxml:Safe:On";
    const OFF: &str = "inductive:lamp.scxml:/scxml:Safe:Off";
    const HELD: &str = "property:deploy.yaml:/lamp:Lamp:Bright";

    /// Turns red if a candidate's list may hold an entry its base's does not
    /// outside the kinds whose derivation the candidate introduces, or may
    /// not where the kind is introduced.
    #[test]
    fn a_list_grows_only_by_a_kind_its_derivation_introduces() {
        let base = List::of([entry(OFF, "inductive")]);
        let grown = List::of([entry(OFF, "inductive"), entry(ON, "inductive")]);
        let all = derived(&[(ON, "inductive"), (OFF, "inductive"), (HELD, "property")]);
        let never = |_: &str| false;
        let inductive: BTreeSet<&str> = ["inductive"].into_iter().collect();
        match check(
            "g.json",
            &grown,
            Some(Base {
                list: &base,
                kinds: &inductive,
            }),
            &all,
            &never,
        ) {
            Err(FormalError::GrandfatherGrew { list, entries }) => {
                assert_eq!(list, "g.json");
                assert_eq!(entries.len(), 1, "{entries:?}");
                assert!(entries[0]
                    .starts_with(&format!("{ON}: grandfathered here and not at the base")));
            }
            other => panic!("a grown list is refused as grown: {other:?}"),
        }
        let none = BTreeSet::new();
        assert!(
            check(
                "g.json",
                &grown,
                Some(Base {
                    list: &base,
                    kinds: &none
                }),
                &all,
                &never
            )
            .is_ok(),
            "the commit that introduces inductive may grandfather it"
        );
        let property = List::of([entry(OFF, "inductive"), entry(HELD, "property")]);
        assert_eq!(
            introduced(&all, &inductive).into_iter().collect::<Vec<_>>(),
            vec!["property"]
        );
        assert!(check(
            "g.json",
            &property,
            Some(Base {
                list: &base,
                kinds: &inductive
            }),
            &all,
            &never
        )
        .is_ok());
        assert!(check(
            "g.json",
            &List::of([]),
            Some(Base {
                list: &base,
                kinds: &inductive
            }),
            &all,
            &never
        )
        .is_ok());
    }

    /// Turns red if an entry whose obligation passes, is derived no more, or
    /// is of another kind stays on the list, or one that fails is called
    /// stale.
    #[test]
    fn an_entry_that_passes_or_is_derived_no_more_is_stale() {
        let list = List::of([entry(OFF, "inductive"), entry(ON, "inductive")]);
        let both = derived(&[(ON, "inductive"), (OFF, "inductive")]);
        assert!(check("g.json", &list, None, &both, &|_: &str| false).is_ok());
        let passes_on = |name: &str| name == ON;
        match check("g.json", &list, None, &both, &passes_on) {
            Err(FormalError::GrandfatherStale { entries, .. }) => {
                assert_eq!(
                    entries,
                    vec![format!(
                        "{ON}: grandfathered, and it passes now: take it off the list"
                    )]
                );
            }
            other => panic!("an entry that passes is stale: {other:?}"),
        }
        let gone = derived(&[(ON, "inductive")]);
        let found = stale(&list, &gone, &|_: &str| false);
        assert_eq!(
            found,
            vec![format!(
                "{OFF}: grandfathered, and the generator derives it no more: take it off the list"
            )]
        );
        let other_kind = derived(&[(ON, "inductive"), (OFF, "property")]);
        let found = stale(&list, &other_kind, &|_: &str| false);
        assert_eq!(found.len(), 1);
        assert!(
            found[0].contains("and it is of the kind property"),
            "{found:?}"
        );
    }

    /// Turns red if a list out of order, with a name twice, of another
    /// version, with an empty verdict or a kind its name is not of, is read.
    #[test]
    fn a_list_that_is_not_as_the_generator_writes_it_is_refused() {
        let cases: [(&str, &str); 5] = [
            (
                r#"{"v": 1, "grandfathered": [
                    {"name": "inductive:b:/scxml:C:Off", "kind": "inductive", "verdict": "x"},
                    {"name": "inductive:a:/scxml:C:Off", "kind": "inductive", "verdict": "x"}]}"#,
                "the entries are in the order of their names, each once",
            ),
            (
                r#"{"v": 1, "grandfathered": [
                    {"name": "inductive:a:/scxml:C:Off", "kind": "inductive", "verdict": "x"},
                    {"name": "inductive:a:/scxml:C:Off", "kind": "inductive", "verdict": "y"}]}"#,
                "the entries are in the order of their names, each once",
            ),
            (
                r#"{"v": 2, "grandfathered": []}"#,
                "this judge reads version 1",
            ),
            (
                r#"{"v": 1, "grandfathered": [
                    {"name": "inductive:a:/scxml:C:Off", "kind": "inductive", "verdict": " "}]}"#,
                "none of them empty",
            ),
            (
                r#"{"v": 1, "grandfathered": [
                    {"name": "inductive:a:/scxml:C:Off", "kind": "property", "verdict": "x"}]}"#,
                "named as of the kind property",
            ),
        ];
        for (text, why) in cases {
            match parse(text) {
                Err(problems) => assert!(
                    problems.iter().any(|problem| problem.contains(why)),
                    "{text}: {problems:?}"
                ),
                Ok(list) => panic!("{text} is read: {list:?}"),
            }
        }
        assert!(parse(r#"{"v": 1, "grandfathered": [], "note": "x"}"#).is_err());
    }

    /// The list written from the discharges keeps each entry that still
    /// fails, as it was grandfathered, drops one that passes now or is
    /// derived no more, adds each failing obligation of a kind introduced and
    /// of no other kind, and is refused where a kind introduced has an
    /// obligation with no verdict. Turns red if `written` adds a failing
    /// obligation of a kind not introduced (the list would grow), keeps an
    /// entry that passes, or writes a list over an obligation not judged.
    #[test]
    fn the_list_written_holds_what_fails_of_the_kinds_introduced() {
        const DIM: &str = "property:deploy.yaml:/lamp:Lamp:Dim";
        const GONE: &str = "inductive:gone.scxml:/scxml:Safe:On";
        let entry = |name: &str| Entry {
            name: name.to_string(),
            kind: "inductive".to_string(),
            verdict: "refuted: when it was grandfathered".to_string(),
        };
        let current = List::of([entry(ON), entry(OFF), entry(GONE)]);
        let obligations = derived(&[
            (ON, "inductive"),
            (OFF, "inductive"),
            (HELD, "property"),
            (DIM, "property"),
        ]);
        let judged = |obligation: &Derived<'_>| -> Concluded {
            match obligation.name {
                ON => Ok(Some("refuted: now".to_string())),
                HELD => Ok(Some("refuted: too dark".to_string())),
                _ => Ok(None),
            }
        };
        let none = BTreeSet::new();
        let shrunk = written(&current, &obligations, &none, "cache", &judged).expect("a list");
        assert_eq!(shrunk, List::of([entry(ON)]));
        let introduced = BTreeSet::from(["property"]);
        let grown = written(&current, &obligations, &introduced, "cache", &judged).expect("a list");
        assert_eq!(
            grown.grandfathered,
            vec![
                entry(ON),
                Entry {
                    name: HELD.to_string(),
                    kind: "property".to_string(),
                    verdict: "refuted: too dark".to_string(),
                },
            ]
        );
        let again = written(&current, &obligations, &introduced, "cache", &judged).expect("a list");
        assert_eq!(grown.text(), again.text());
        assert_eq!(parse(&grown.text()), Ok(grown));
        let unjudged = |obligation: &Derived<'_>| -> Concluded {
            match obligation.name {
                DIM => Err("no record under its key".to_string()),
                _ => judged(obligation),
            }
        };
        match written(&current, &obligations, &introduced, "cache", &unjudged) {
            Err(FormalError::ObligationUndischarged { store, obligations }) => {
                assert_eq!(store, "cache");
                assert_eq!(obligations.len(), 1, "{obligations:?}");
                assert!(obligations[0].starts_with(DIM), "{obligations:?}");
            }
            other => panic!("a kind introduced with an obligation not judged: {other:?}"),
        }
    }
}
