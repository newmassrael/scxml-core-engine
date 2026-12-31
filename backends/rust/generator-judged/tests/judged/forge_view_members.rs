// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The pages of a maintained view searched by the members of a JSON object, compiled
//! and run (docs/adr/0194, the amendment of 2026-12-31, step 3 of its order of work).
//!
//! `build.rs` generates two such views of `sce-build/tests/fixtures/view/`:
//! `labelled_entries`, of the entries of one environment, and `seen_entries`, of those a
//! viewer or everyone may read up to a time. The reference evaluator answers a page by
//! filters over the whole tables and keeps no list, so a page of the circuit has its
//! bytes exactly when the lists say what the entries' labels do.
//!
//! - `a_page_of_members_equals_its_reference_after_every_change`: both views, over
//!   random entries, grants, viewers and reads.
//! - `the_generated_searches_are_read_as_the_model_answers`: the cases an independent
//!   model wrote, `tests/forge/conformance/view_page_cases.json`, its "searches".
//! - `a_read_of_members_costs_no_more_with_more_entries_that_lack_them`: the work of a
//!   read and of a change of the printed circuit (B4).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use sce_forge_runtime::json_object::{JsonObject, Workspace};
use sce_forge_runtime::view_maintenance::ViewWork;
use sce_portable_bytes::Heap;
use sce_view_reference::types::encode;
use sce_view_reference::{evaluate_page, Input, PageRead, Value};
use serde_json::Value as Json;

use super::forge_view_everyone::{
    assert_same, int, random_grant, record, reference_plan, Draw, Grant, PEOPLE, PROJECTS,
};
use crate::view_modules::entry::EntryPayload;
use crate::view_modules::entry_after::EntryAfterPayload;
use crate::view_modules::entry_page::EntryPagePayload;
use crate::view_modules::labelled_entries::{LabelledEntries, LabelledEntriesParams};
use crate::view_modules::seen_entries::{SeenEntries, SeenEntriesParams};

/// The seeds the random changes are drawn from.
const SEEDS: [u64; 3] = [
    0x0194_1231_0000_0001,
    0x0194_1231_0000_0002,
    0x0194_1231_0000_0003,
];

/// The object `spelled` says, in the type a place declares.
fn object<const B: usize, const D: usize, const K: usize>(
    spelled: &str,
) -> JsonObject<B, D, K, Heap> {
    JsonObject::read_in(spelled, Workspace::<256, 4, 8>::new().room())
        .unwrap_or_else(|refusal| panic!("{spelled}: {refusal:?}"))
}

/// An entry: the environment it is of, when it was put, and its labels as whoever put
/// it spelled them.
#[derive(Debug, Clone, PartialEq)]
struct Entry {
    environment: u64,
    at: u64,
    labels: String,
}

impl Entry {
    fn payload(&self) -> EntryPayload<Heap> {
        EntryPayload {
            environment: self.environment,
            at: self.at,
            labels: object(&self.labels),
        }
    }

    fn value(&self) -> Value {
        record(vec![
            ("environment", int(self.environment)),
            ("at", int(self.at)),
            (
                "labels",
                Value::Text(self.payload().labels.as_str().to_string()),
            ),
        ])
    }
}

/// A page in the value form.
fn page_value(page: &EntryPagePayload<Heap>) -> Value {
    let rows = page.rows.as_slice().iter().map(|row| {
        record(vec![
            ("id", int(row.id)),
            ("at", int(row.at)),
            ("labels", Value::Text(row.labels.as_str().to_string())),
        ])
    });
    record(vec![
        ("rows", Value::List(rows.collect())),
        (
            "next",
            page.next
                .as_ref()
                .map_or(Value::Absent, |next| place((next.at, next.id))),
        ),
    ])
}

/// A place in the order of the entries.
fn place((at, id): (u64, u64)) -> Value {
    record(vec![("at", int(at)), ("id", int(id))])
}

/// One read of either view.
#[derive(Debug, Clone)]
struct Read {
    environment: u64,
    until: u64,
    labels: String,
    after: Option<(u64, u64)>,
    limit: u32,
}

impl Read {
    fn seek_key(&self) -> Option<EntryAfterPayload> {
        self.after.map(|(at, id)| EntryAfterPayload { at, id })
    }

    fn asked(&self, view: &str) -> PageRead {
        let labels = object::<128, 3, 8>(&self.labels);
        let mut asked = PageRead {
            limit: u64::from(self.limit),
            after: self.after.map(place),
            ..PageRead::default()
        };
        let first = match view {
            "labelled_entries" => ("environment", int(self.environment)),
            _ => ("until", int(self.until)),
        };
        asked.values.insert(first.0.to_string(), first.1);
        asked.values.insert(
            "labels".to_string(),
            Value::Text(labels.as_str().to_string()),
        );
        asked
    }
}

/// The two circuits, and what they were given as the test holds it.
struct Audit {
    labelled: LabelledEntries,
    seen: SeenEntries,
    entries: BTreeMap<u64, Entry>,
    grants: BTreeSet<Grant>,
    kept: BTreeSet<u64>,
}

impl Audit {
    fn new() -> Self {
        Self {
            labelled: LabelledEntries::new(),
            seen: SeenEntries::new(),
            entries: BTreeMap::new(),
            grants: BTreeSet::new(),
            kept: BTreeSet::new(),
        }
    }

    fn entry(&mut self, key: u64, entry: Option<Entry>) {
        let old = self.entries.get(&key).map(Entry::payload);
        let new = entry.as_ref().map(Entry::payload);
        self.labelled.entries(&key, old.as_ref(), new.as_ref());
        self.seen.entries(&key, old.as_ref(), new.as_ref());
        match entry {
            Some(entry) => self.entries.insert(key, entry),
            None => self.entries.remove(&key),
        };
    }

    /// Put the tuple `grant`, or take it back.
    fn grant(&mut self, grant: Grant) {
        let was = self.grants.contains(&grant);
        self.seen.access_tuples(&grant.payload(), was, !was);
        if !self.grants.remove(&grant) {
            self.grants.insert(grant);
        }
    }

    /// Keep the viewer `person`, or let it go.
    fn turn(&mut self, person: u64) {
        if self.kept.remove(&person) {
            self.seen.release(&SeenEntries::viewer_atom(&person));
        } else {
            self.seen.keep(SeenEntries::viewer_atom(&person));
            self.kept.insert(person);
        }
    }

    fn input(&self) -> Input {
        let mut input = Input::default();
        input.tables.insert(
            "entries".to_string(),
            self.entries
                .iter()
                .map(|(key, entry)| record(vec![("key", int(*key)), ("row", entry.value())]))
                .collect(),
        );
        input.tables.insert(
            "Access.tuples".to_string(),
            self.grants.iter().map(Grant::value).collect(),
        );
        input.viewers = self.kept.iter().map(|person| int(*person)).collect();
        input
    }

    fn labelled_page(&self, read: &Read, work: &mut ViewWork) -> EntryPagePayload<Heap> {
        let params = LabelledEntriesParams {
            environment: read.environment,
            labels: object(&read.labels),
        };
        self.labelled
            .page(&params, read.seek_key().as_ref(), read.limit, work)
    }

    fn seen_page(&self, person: u64, read: &Read) -> EntryPagePayload<Heap> {
        let params = SeenEntriesParams {
            until: read.until,
            labels: object(&read.labels),
        };
        self.seen.page(
            &SeenEntries::viewer_atom(&person),
            &params,
            read.seek_key().as_ref(),
            read.limit,
            &mut ViewWork::default(),
        )
    }
}

/// Labels of a few names and values, so that entries share some of them, a number and
/// a name each spelled in two ways.
fn random_labels(draw: &mut Draw, likely: u64) -> String {
    const VALUES: [&str; 5] = ["null", "1", "1.0e0", r#"{"k": [1, 2]}"#, r#""x""#];
    let mut members = Vec::new();
    for names in [["app", "\\u0061pp"], ["tier", "tier"], ["é", "\\u00e9"]] {
        if draw.below(4) < likely {
            members.push(format!("\"{}\": {}", draw.pick(&names), draw.pick(&VALUES)));
        }
    }
    if draw.below(2) == 0 {
        members.reverse();
    }
    format!("{{{}}}", members.join(", "))
}

/// Red if a label an entry loses leaves it in its list, or one it keeps leaves another
/// row of it there; if a list is not the shortest; if the rows of a viewer and of
/// everyone are not read as one list; or if `next` is the last row shown and not the
/// last looked at.
#[test]
fn a_page_of_members_equals_its_reference_after_every_change() {
    const CHANGES: usize = 260;
    let labelled = reference_plan("labelled_entries");
    let seen = reference_plan("seen_entries");
    let (mut shown, mut short, mut of_viewers) = (0, 0, 0);
    for seed in SEEDS {
        let mut draw = Draw(seed);
        let mut audit = Audit::new();
        for step in 0..CHANGES {
            let what = match draw.below(8) {
                0 => {
                    let person = *draw.pick(&PEOPLE);
                    audit.turn(person);
                    format!("viewer {person} kept or let go")
                }
                1 => {
                    let grant = random_grant(&mut draw);
                    let what = format!("{grant:?} put or taken back");
                    audit.grant(grant);
                    what
                }
                _ => {
                    let key = draw.below(40);
                    let entry = (draw.below(6) != 0).then(|| {
                        let labels = random_labels(&mut draw, 3);
                        match audit.entries.get(&key) {
                            // A change of its labels alone.
                            Some(entry) if draw.below(2) == 0 => Entry {
                                labels,
                                ..entry.clone()
                            },
                            _ => Entry {
                                environment: draw.below(PROJECTS),
                                at: draw.below(6),
                                labels,
                            },
                        }
                    });
                    audit.entry(key, entry);
                    format!("entry {key}")
                }
            };
            let read = Read {
                environment: draw.below(PROJECTS),
                until: draw.below(7),
                labels: random_labels(&mut draw, 2),
                after: (draw.below(3) == 0).then(|| (draw.below(6), draw.below(40))),
                limit: *draw.pick(&[0, 1, 2, 100]),
            };
            let when = format!("seed {seed:#x}, change {step}: {what}, {read:?}");
            let input = audit.input();
            let mut same = |page: &EntryPagePayload<Heap>, reference: &Value, when: &str| {
                assert_same(&page_value(page), reference, when);
                let rows = page.rows.as_slice().len();
                shown += rows;
                short += usize::from(rows < read.limit.min(3) as usize && page.next.is_some());
                rows
            };
            let pages = evaluate_page(&labelled, &input, &read.asked("labelled_entries"))
                .expect("the reference answers");
            let page = audit.labelled_page(&read, &mut ViewWork::default());
            same(&page, &pages[0], &when);
            let pages = evaluate_page(&seen, &input, &read.asked("seen_entries"))
                .expect("the reference answers");
            assert_eq!(pages.len(), audit.kept.len(), "one page per viewer kept");
            for (person, reference) in audit.kept.iter().zip(&pages) {
                let page = audit.seen_page(*person, &read);
                of_viewers += same(&page, reference, &format!("{when}, viewer {person}"));
            }
            // A viewer that is not kept is told of nothing.
            for person in PEOPLE.iter().filter(|p| !audit.kept.contains(p)) {
                let page = audit.seen_page(*person, &read);
                assert!(
                    page.rows.as_slice().is_empty() && page.next.is_none(),
                    "{when}"
                );
            }
        }
    }
    assert!(shown > 500, "the reads show rows: {shown}");
    assert!(of_viewers > 200, "the viewers' among them: {of_viewers}");
    assert!(short > 50, "reads end at the rows they look at: {short}");
}

/// Red if the circuit answers a page of a generated case otherwise than the model.
#[test]
fn the_generated_searches_are_read_as_the_model_answers() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/forge/conformance/view_page_cases.json");
    let cases: Json =
        serde_json::from_str(&std::fs::read_to_string(&path).expect("the cases read"))
            .expect("JSON");
    let number = |value: &Json| value.as_u64().expect("a number");
    let said = |value: &Json| value.as_str().expect("a text").to_string();
    let mut answered = 0;
    for case in cases["searches"].as_array().expect("a list of searches") {
        assert_eq!(case["view"], "labelled_entries.scxml");
        let mut audit = Audit::new();
        let steps = case["steps"].as_array().expect("steps");
        let values = case["values"].as_array().expect("values");
        assert_eq!(steps.len(), values.len());
        for (at, (step, expected)) in steps.iter().zip(values).enumerate() {
            if let Some(key) = step["remove"].as_u64() {
                audit.entry(key, None);
            } else {
                let row = &step["put"]["row"];
                let entry = Entry {
                    environment: number(&row["environment"]),
                    at: number(&row["at"]),
                    labels: said(&row["labels"]),
                };
                audit.entry(number(&step["put"]["key"]), Some(entry));
            }
            let read = &step["read"];
            let read = Read {
                environment: number(&read["params"]["environment"]),
                until: 0,
                labels: said(&read["params"]["labels"]),
                after: read["after"]
                    .as_object()
                    .map(|after| (number(&after["at"]), number(&after["id"]))),
                limit: u32::try_from(number(&read["limit"])).expect("a limit"),
            };
            let page = audit.labelled_page(&read, &mut ViewWork::default());
            assert_eq!(
                &encode(&page_value(&page)),
                expected,
                "seed {}, after step {at}, {read:?}",
                case["seed"]
            );
            answered += 1;
        }
    }
    assert!(answered >= 6 * 72, "{answered} pages");
}

/// The work of one read of a label ten entries have, of one read of two labels, and of
/// one entry whose label changes, beside `others` entries of other labels.
fn work_beside(others: u64) -> (ViewWork, ViewWork, ViewWork) {
    let mut audit = Audit::new();
    let entry = |at: u64, labels: &str| Entry {
        environment: 1,
        at,
        labels: labels.to_string(),
    };
    for key in 0..others {
        let labels = format!(r#"{{"team": {}, "half": {}}}"#, key % 7, key % 2);
        audit.entry(key, Some(entry(key, &labels)));
    }
    for key in others..others + 10 {
        audit.entry(key, Some(entry(key - others, r#"{"rare": 1}"#)));
    }
    let read = |labels: &str| {
        let read = Read {
            environment: 1,
            until: 0,
            labels: labels.to_string(),
            after: None,
            limit: 100,
        };
        let mut work = ViewWork::default();
        let page = audit.labelled_page(&read, &mut work);
        (page.rows.as_slice().len(), work)
    };
    let (rows, one) = read(r#"{"rare": 1}"#);
    assert_eq!(rows, 2, "as many as it may look at");
    let (_, two) = read(r#"{"team": 3, "half": 0}"#);
    let before = audit.labelled.work();
    audit.entry(3, Some(entry(3, r#"{"rare": 2}"#)));
    (one, two, audit.labelled.work().since(before))
}

/// Red if a read looks at rows that lack the label, or at more than it may, or if a
/// change of one entry costs more in a larger table.
#[test]
fn a_read_of_members_costs_no_more_with_more_entries_that_lack_them() {
    let (one, two, change) = work_beside(2_000);
    assert_eq!((one, two, change), work_beside(4_000));
    // The two ends of a label's entries, and the two it may look at.
    assert_eq!(one.read, 2 + 2);
    assert_eq!(two.read, 2 * 2 + 2);
    // Its place, two labels lost and one gained.
    assert_eq!(change.read, 1 + 2 + 1);
}
