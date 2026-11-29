// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! D7 of docs/adr/0151 by self-composition on the reference evaluator (step 3 of
//! its order of work): for random contents and a viewer kept, a random change
//! that moves nothing the viewer may read (`Vis`, confirmed unmoved by the
//! evaluator's own filter), and the viewer's value before and after has the same
//! deterministic bytes, its rows, their order, every count and `total`
//! included (Barthe, D'Argenio and Rezk 2004; Goguen and Meseguer 1982).
//!
//! Two views are judged. The board of D1 joins two filtered tables, groups,
//! counts, nests and cuts, and is read by three viewers at once, so a join
//! that met the rows of one viewer with another's would count a project once
//! per viewer that may read it. `task_projects` joins its public tasks with a
//! filtered table on the left, so a filter that read the projects after the
//! join would drop a task whose project the viewer may not read, and the task
//! would come and go with a project the viewer cannot see. The casefile
//! `sce-build/tests/mutations/a_view_reads_a_table_only_through_its_filter.cases`
//! puts each of those defects in, and each must turn this test red.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::forge::view;
use sce_build::DocumentLabel;
use sce_view_reference::{evaluate, input_from_json, readable, Plan};
use serde_json::{json, Value as Json};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/view")
        .join(name)
}

/// The fixture view `name`, planned as the build plans it and lowered into the
/// reference evaluator's form.
fn reference_plan(name: &str) -> Plan {
    let path = fixture(name);
    let text = std::fs::read_to_string(&path).expect("the fixture reads");
    let document = path.to_string_lossy().into_owned();
    let label = DocumentLabel {
        identifier: name.trim_end_matches(".scxml"),
        diagnostic_label: &document,
    };
    let parsed = parse_forge_with_imports(&text, label)
        .unwrap_or_else(|e| panic!("{name} reads: {e:?}"))
        .expect("a view is a forge document");
    let dir = path.parent().expect("a fixture is in a directory");
    let plan = view::plan(&parsed, dir, &document)
        .unwrap_or_else(|e| panic!("{name} is planned: {e:?}"))
        .expect("a view has a plan");
    view::reference::plan(&plan).unwrap_or_else(|e| panic!("{name} is lowered: {e}"))
}

/// Sebastiano Vigna's SplitMix64, so a seed is one stream on every platform.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, bound: u64) -> u64 {
        self.next() % bound
    }

    fn between(&mut self, low: u64, high: u64) -> u64 {
        low + self.below(high - low + 1)
    }
}

/// The people kept as viewers.
const VIEWERS: [u64; 3] = [1, 2, 3];
/// The position the relations were followed to.
const FOLLOWED: u64 = 10;

/// A relation tuple: `object_type:object_id#relation@subject_type:subject_id`,
/// or of the set `#subject_relation`.
type Tuple = (
    &'static str,
    u64,
    &'static str,
    &'static str,
    u64,
    &'static str,
);

/// The contents of the tables the two views read.
#[derive(Clone, Debug, Default)]
struct World {
    tasks: BTreeMap<u64, Json>,
    projects: BTreeMap<u64, Json>,
    people: BTreeMap<u64, Json>,
    tuples: BTreeSet<Tuple>,
}

fn task(rng: &mut Rng) -> Json {
    let title = ["plan", "build", "test", "ship"][rng.below(4) as usize];
    json!({
        "project": rng.between(1, 6),
        "assignee": rng.between(1, 5),
        "open": rng.below(3) != 0,
        "due": rng.between(0, 9),
        "title": title,
        "points": rng.between(0, 8),
        "hours": rng.between(0, 4) as f64 * 0.5,
        "relations_at": rng.between(0, 12),
    })
}

fn project(rng: &mut Rng) -> Json {
    let title = ["alpha", "beta", "gamma", "delta"][rng.below(4) as usize];
    json!({
        "title": title,
        "relations_at": rng.between(0, 12),
    })
}

fn person(rng: &mut Rng) -> Json {
    let name = ["Ann", "Bo", "Cy", "Di"][rng.below(4) as usize];
    json!({ "name": name })
}

/// A tuple of the relations `access.scxml` derives: a person or a group a
/// viewer, an editor, banned from or a parent of a project, or a member of a
/// group.
fn tuple(rng: &mut Rng) -> Tuple {
    let project = rng.between(1, 6);
    let person = rng.between(1, 5);
    let group = rng.between(1, 3);
    match rng.below(7) {
        0 => ("project", project, "viewer", "person", person, ""),
        1 => ("project", project, "editor", "person", person, ""),
        2 => ("project", project, "viewer", "group", group, "member"),
        3 => ("project", project, "banned", "person", person, ""),
        4 => (
            "project",
            project,
            "parent",
            "project",
            rng.between(1, 6),
            "",
        ),
        5 => ("group", group, "member", "person", person, ""),
        _ => (
            "group",
            group,
            "member",
            "group",
            rng.between(1, 3),
            "member",
        ),
    }
}

impl World {
    fn random(rng: &mut Rng) -> Self {
        let mut world = World::default();
        for _ in 0..12 {
            world.tasks.insert(rng.between(1, 16), task(rng));
        }
        for _ in 0..5 {
            world.projects.insert(rng.between(1, 6), project(rng));
        }
        for _ in 0..4 {
            world.people.insert(rng.between(1, 5), person(rng));
        }
        for _ in 0..14 {
            world.tuples.insert(tuple(rng));
        }
        world
    }

    /// The contents after one random change: a row put or removed, or a tuple
    /// added or removed.
    fn changed(&self, rng: &mut Rng) -> Self {
        let mut next = self.clone();
        fn pick<T: Clone + Ord>(set: impl Iterator<Item = T>, rng: &mut Rng) -> Option<T> {
            let all: Vec<T> = set.collect();
            (!all.is_empty()).then(|| all[rng.below(all.len() as u64) as usize].clone())
        }
        match rng.below(8) {
            0 => {
                next.tasks.insert(rng.between(1, 16), task(rng));
            }
            1 => {
                if let Some(key) = pick(self.tasks.keys().copied(), rng) {
                    next.tasks.remove(&key);
                }
            }
            2 => {
                next.projects.insert(rng.between(1, 6), project(rng));
            }
            3 => {
                if let Some(key) = pick(self.projects.keys().copied(), rng) {
                    next.projects.remove(&key);
                }
            }
            4 => {
                next.people.insert(rng.between(1, 5), person(rng));
            }
            5 => {
                if let Some(key) = pick(self.people.keys().copied(), rng) {
                    next.people.remove(&key);
                }
            }
            6 => {
                next.tuples.insert(tuple(rng));
            }
            _ => {
                if let Some(t) = pick(self.tuples.iter().copied(), rng) {
                    next.tuples.remove(&t);
                }
            }
        }
        next
    }

    /// The contents as a view is evaluated over them.
    fn input(&self) -> Json {
        let rows = |table: &BTreeMap<u64, Json>| -> Json {
            table
                .iter()
                .map(|(key, row)| json!({ "key": key, "row": row }))
                .collect()
        };
        let tuples: Json = self
            .tuples
            .iter()
            .map(|(ot, oi, r, st, si, sr)| {
                json!({ "key": {
                    "object_type": ot, "object_id": oi, "relation": r,
                    "subject_type": st, "subject_id": si, "subject_relation": sr,
                }})
            })
            .collect();
        json!({
            "tables": {
                "tasks": rows(&self.tasks),
                "projects": rows(&self.projects),
                "people": rows(&self.people),
                "Access.tuples": tuples,
            },
            "viewers": VIEWERS,
            "followed": { "Access": FOLLOWED },
        })
    }
}

/// Walk `rounds` random changes from contents drawn from `seed`; for each,
/// and each viewer whose readable rows the change does not move, the viewer's
/// value has the same bytes before and after. How many such pairs were judged.
fn self_composed(view: &str, seed: u64, rounds: usize) -> usize {
    let plan = reference_plan(view);
    let mut rng = Rng(seed);
    let mut world = World::random(&mut rng);
    let mut judged = 0;
    for round in 0..rounds {
        let next = world.changed(&mut rng);
        let (before, after) = (world.input(), next.input());
        let before = input_from_json(&plan, &before).expect("the contents read");
        let after = input_from_json(&plan, &after).expect("the contents read");
        let seen = readable(&plan, &before).expect("what each viewer reads");
        let seen_after = readable(&plan, &after).expect("what each viewer reads");
        let values = evaluate(&plan, &before).expect("the view is answered");
        let values_after = evaluate(&plan, &after).expect("the view is answered");
        for (k, viewer) in VIEWERS.iter().enumerate() {
            if seen[k] != seen_after[k] {
                continue;
            }
            judged += 1;
            assert_eq!(
                values[k].cbor(),
                values_after[k].cbor(),
                "{view}, seed {seed}, round {round}: viewer {viewer}'s value moved under a change \
                 of nothing it may read\nbefore: {:?}\nafter: {:?}",
                values[k],
                values_after[k]
            );
        }
        world = next;
    }
    judged
}

#[test]
fn a_change_outside_a_viewers_relations_leaves_the_board_byte_identical() {
    let mut judged = 0;
    for seed in [0x0151_0001, 0x0151_0002, 0x0151_0003, 0x0151_0004] {
        judged += self_composed("board.scxml", seed, 160);
    }
    // Most changes move nothing some viewer reads: the statement was judged,
    // not passed over.
    assert!(judged >= 300, "only {judged} pairs were judged");
}

#[test]
fn a_change_outside_a_viewers_relations_leaves_a_left_join_of_a_filtered_table_byte_identical() {
    let mut judged = 0;
    for seed in [0x0151_0011, 0x0151_0012, 0x0151_0013, 0x0151_0014] {
        judged += self_composed("task_projects.scxml", seed, 160);
    }
    assert!(judged >= 300, "only {judged} pairs were judged");
}

#[test]
fn a_change_a_viewer_may_read_moves_its_value() {
    // The test above would hold of an evaluator that answered nothing: a
    // change of a row the viewer reads moves its value.
    let plan = reference_plan("task_projects.scxml");
    let mut world = World::default();
    world.tasks.insert(
        1,
        json!({"project": 1, "assignee": 1, "open": true, "due": 1, "title": "plan",
               "points": 1, "hours": 0.5, "relations_at": 0}),
    );
    world
        .projects
        .insert(1, json!({"title": "alpha", "relations_at": 0}));
    world
        .tuples
        .insert(("project", 1, "viewer", "person", 1, ""));
    let mut renamed = world.clone();
    renamed
        .projects
        .insert(1, json!({"title": "beta", "relations_at": 0}));
    let before = input_from_json(&plan, &world.input()).expect("the contents read");
    let after = input_from_json(&plan, &renamed.input()).expect("the contents read");
    assert_ne!(
        readable(&plan, &before).expect("read")[0],
        readable(&plan, &after).expect("read")[0]
    );
    let (a, b) = (
        evaluate(&plan, &before).expect("answered"),
        evaluate(&plan, &after).expect("answered"),
    );
    assert_ne!(a[0].cbor(), b[0].cbor());
    // Viewer 2 stands in no relation to the project: what it reads did not move,
    // and neither did its value.
    assert_eq!(
        readable(&plan, &before).expect("read")[1],
        readable(&plan, &after).expect("read")[1]
    );
    assert_eq!(a[1].cbor(), b[1].cbor());
}
