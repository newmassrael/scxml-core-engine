// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! What a machine whose deployment lists a view of it `readable:` answers the
//! request for a page of the view with (docs/adr/0194, D7): the request's data
//! read as a payload is, the page as the JSON of the record its document names,
//! and nothing of the machine changed by it. A host reaches it by the functions
//! of every machine (`PersistentPolicy::hold_reader`, `let_readers_go`,
//! `answer_read`), so what a host does with the answer is told apart from it
//! (crate `sce-rust-mesh`, `pool::tests::reading_pages`).
//!
//! Four machines, each in the module its deployment is generated into:
//!
//! * [`listed`]: `readable_tasks` of `sce-build/tests/fixtures/readable_view/`,
//!   whose view everyone reads alike.
//! * [`mine`]: `seen_tasks` of `readable_by_person/` beside it, whose viewers
//!   are persons, of whom its deployment keeps two for a second each. Who asks is
//!   what its host was told, never what the request says.
//! * [`of_a_kind`]: `kind_tasks` of the same directory, whose viewers are of two
//!   kinds (the amendment of 2026-12-27, A2), of whom it keeps two.
//! * [`by_members`]: `labelled_notes` of `readable_by_members/`, whose view a read
//!   searches by the members of a JSON object (the amendment of 2026-12-31). Its
//!   transitions read the pages as well (D6).
//!
//! Beside them [`by_a_statement`], `paging_tasks` of the first directory: a
//! machine no deployment lists, whose transitions read the pages (D6).
//!
//! No other backend prints a view's circuit, so no scenario replays them:
//! `tests/view.rs` runs each of [`CHECKS`] natively, and the wasm32 module runs
//! each under its hosts ([`crate::checks`]).

use std::mem::MaybeUninit;

use sce_rust_runtime::helpers::session_id::{Incarnation, SessionIdRefusal};
use sce_rust_runtime::saved_state::{PersistentPolicy, ReadRefused, Reader, SavedState};
use sce_rust_runtime::{Engine, SceClock};
use serde_json::{json, Value};

use crate::checks::Checks;

/// The session id and the incarnation each machine is built under:
/// `wasm32-unknown-unknown` has no source of randomness to draw one from, so its
/// host gives them (docs/adr/0045; docs/adr/0150, D6).
const SESSION_ID: &str = "pages";
const INCARNATION: Incarnation = [0x5a; 16];

/// The machine of `saved`, a machine's saved state, read back from its text.
fn restored<P: PersistentPolicy>(
    built: impl FnOnce(&mut MaybeUninit<P>) -> Result<&mut P, SessionIdRefusal>,
    saved: &str,
) -> Box<Engine<P>> {
    let state = SavedState::from_json(saved).expect("the text of a saved state");
    P::restore_boxed(
        |slot| {
            Ok(
                built(slot)
                    .unwrap_or_else(|_| panic!("`{SESSION_ID}` is an id a session may have")),
            )
        },
        &state,
        SceClock::Manual(0),
        0,
    )
    .unwrap_or_else(|refusal| panic!("the machine restores: {refusal}"))
}

/// The request for a page of the view the one who asks is the viewer of.
const LIST_MINE: &str = "service.request.list.mine";

/// The machine whose policy `built` writes, started.
fn started<P: PersistentPolicy>(
    built: impl FnOnce(&mut MaybeUninit<P>) -> Result<&mut P, SessionIdRefusal>,
) -> Box<Engine<P>> {
    let mut engine = Engine::new_boxed_with(built)
        .unwrap_or_else(|_| panic!("`{SESSION_ID}` is an id a session may have"));
    assert!(engine.initialize().is_ok(), "the machine starts");
    engine
}

/// Hand the machine the event `event` with `data`, and run it to quiescence. A
/// name no event of the machine matches fails the check: the engine drops one
/// silently.
fn told<P: PersistentPolicy>(engine: &mut Engine<P>, event: &str, data: &Value) {
    assert!(
        P::resolve_event_by_name(event).is_some(),
        "the machine's events do not match `{event}`"
    );
    engine.raise_external_by_name(event, &data.to_string());
    crate::settle(engine);
}

/// The page `engine` answers `reader` at `now_ms` for the request `event` with
/// `data`, the viewer it is of the view held first, as a host does.
fn asked<P: PersistentPolicy>(
    engine: &mut Engine<P>,
    event: &str,
    reader: &Reader<'_>,
    data: &Value,
    now_ms: u64,
) -> Result<Value, ReadRefused> {
    P::hold_reader(engine, event, reader, now_ms)?;
    P::answer_read(engine, event, reader, &data.to_string())
        .expect("the deployment lists the view under the request")
        .map(|page| serde_json::from_str(&page).expect("a page is JSON"))
}

/// The machine's saved state, at the wall clock's origin.
fn saved<P: PersistentPolicy>(engine: &Engine<P>) -> String {
    P::save_at(engine, 0)
        .unwrap_or_else(|refusal| panic!("the machine saves: {refusal}"))
        .to_json()
}

/// The first page of a view, of at most two rows.
fn first() -> Value {
    json!({"after": null, "limit": 2})
}

/// The keys of the rows of `page`.
fn keys(page: &Value) -> Vec<&str> {
    let rows = page["rows"].as_array().expect("rows");
    rows.iter()
        .map(|row| row["task"].as_str().expect("the digits of a key"))
        .collect()
}

/// A view everyone reads alike, whose rows its parameters select.
mod listed {
    use serde_json::{json, Value};

    use super::*;
    use crate::integration::readable_view::readable_tasks_sm::ReadableTasksPolicy as Policy;

    const LIST: &str = "service.request.list.tasks";

    /// The machine with four open tasks of project 1, one done, and one of project 2.
    fn machine() -> Box<Engine<Policy>> {
        let mut engine =
            started(|slot| Policy::new_with_identity_in_place(slot, SESSION_ID, INCARNATION));
        for (key, project, state, due) in [
            (10, 1, "open", 50),
            (11, 1, "open", 20),
            (12, 1, "done", 10),
            (13, 1, "open", 20),
            (14, 1, "open", 30),
            (20, 2, "open", 25),
        ] {
            let task = json!({
                "key": key, "project": project, "state": state, "due": due,
                "title": format!("t\"{key}")
            });
            told(&mut engine, "task.put", &task);
        }
        engine
    }

    fn page(engine: &mut Engine<Policy>, data: &Value) -> Value {
        asked(engine, LIST, &Reader::default(), data, 0)
            .unwrap_or_else(|refused| panic!("{data}: {refused}"))
    }

    /// Each parameter selects, the enumeration by its name; a page holds the rows the view declares
    /// and in its order, their texts as JSON writes them and a 64-bit key as the text of its digits,
    /// the count of every row, and the key the next page is read after, which the client sends back
    /// as it was told it. Red if a parameter, the seek key or the limit is not the request's own.
    pub fn a_request_is_answered_with_a_page_and_the_key_the_next_starts_after() {
        let mut engine = machine();
        let walked = page(
            &mut engine,
            &json!({"project": 1, "state": "open", "after": null, "limit": 2}),
        );
        assert_eq!(
            walked,
            json!({
                "rows": [
                    {"task": "11", "state": "open", "due": 20, "title": "t\"11"},
                    {"task": "13", "state": "open", "due": 20, "title": "t\"13"},
                ],
                "total": 4,
                "next": {"due": 20, "task": "13"},
            })
        );
        assert_eq!(
            page(
                &mut engine,
                &json!({"project": 1, "state": "open", "after": walked["next"], "limit": 60000}),
            ),
            json!({
                "rows": [
                    {"task": "14", "state": "open", "due": 30, "title": "t\"14"},
                    {"task": "10", "state": "open", "due": 50, "title": "t\"10"},
                ],
                "total": 4,
                "next": null,
            }),
            "a limit past the view's bound reads the bound"
        );
        let done = page(
            &mut engine,
            &json!({"project": 1, "state": "done", "after": null, "limit": 2}),
        );
        assert_eq!((keys(&done), &done["total"]), (vec!["12"], &json!(1)));
        assert_eq!(
            page(
                &mut engine,
                &json!({"project": 2, "state": "open", "after": null, "limit": 0}),
            ),
            json!({"rows": [], "total": 1, "next": null}),
            "a limit of 0 reads the count alone"
        );
    }

    /// A request whose data is no value of its schema is refused by the reader every payload is read
    /// by, with the place in it: the first page is asked for with a null `after`, and a request
    /// without the key is not one. An event the deployment lists no view under is none of the
    /// machine's. Red if a value out of its type is read as another, or another event is answered.
    pub fn a_request_that_is_no_value_of_its_schema_is_refused_with_the_place() {
        let mut engine = machine();
        for (data, place) in [
            (
                json!({"project": 256, "state": "open", "after": null, "limit": 2}),
                "/project",
            ),
            (
                json!({"project": 1, "state": "shut", "after": null, "limit": 2}),
                "/state",
            ),
            (
                json!({"project": 1, "state": "open", "after": {"due": 1, "task": "x"}, "limit": 2}),
                "/after/task",
            ),
            (
                json!({"project": 1, "state": "open", "after": null, "limit": -1}),
                "/limit",
            ),
            (json!({"project": 1, "state": "open", "limit": 2}), "/after"),
        ] {
            match asked(&mut engine, LIST, &Reader::default(), &data, 0) {
                Err(ReadRefused::Payload(refusal)) => {
                    assert_eq!(refusal.pointer(), place, "{data}: {}", refusal.reason());
                    assert!(!refusal.reason().is_empty(), "{data}");
                }
                other => panic!("{data} is no value of the schema: {other:?}"),
            }
        }
        for event in ["task.put", "service.request.list"] {
            assert!(Policy::answer_read(&engine, event, &Reader::default(), "{}").is_none());
        }
    }

    /// A read changes nothing of the machine: what it saves is the same before and after one. Red if
    /// the answer is made through anything the machine keeps.
    pub fn a_read_leaves_the_machine_as_it_was() {
        let mut engine = machine();
        let before = saved(&engine);
        page(
            &mut engine,
            &json!({"project": 1, "state": "open", "after": null, "limit": 2}),
        );
        assert_eq!(saved(&engine), before);
    }
}

/// A machine whose transitions read the pages themselves (docs/adr/0194, D6): what each read
/// takes is in the variable `page`, which the machine saves.
mod by_a_statement {
    use serde_json::{json, Value};

    use super::*;
    use crate::integration::readable_view::paging_tasks_sm::PagingTasksPolicy as Policy;

    /// The machine with four open tasks of project 1, one done, and one of project 2.
    fn machine() -> Box<Engine<Policy>> {
        let mut engine =
            started(|slot| Policy::new_with_identity_in_place(slot, SESSION_ID, INCARNATION));
        for (key, project, state, due) in [
            (10, 1, "open", 50),
            (11, 1, "open", 20),
            (12, 1, "done", 10),
            (13, 1, "open", 20),
            (14, 1, "open", 30),
            (20, 2, "open", 25),
        ] {
            let task = json!({
                "key": key, "project": project, "state": state, "due": due,
                "title": format!("t{}", key % 2)
            });
            told(&mut engine, "task.put", &task);
        }
        engine
    }

    /// The variable `name` as the machine saves it.
    fn variable(engine: &Engine<Policy>, name: &str) -> Value {
        let saved: Value = serde_json::from_str(&saved(engine)).expect("a saved state is JSON");
        let held = &saved["variables"][name];
        assert!(!held.is_null(), "the machine saves no `{name}`: {saved}");
        held.clone()
    }

    /// What the last statement read: the keys of its rows, the count of every row, and the key of
    /// the row the next page is read after.
    fn read(engine: &Engine<Policy>) -> (Vec<String>, Value, Value) {
        let page = variable(engine, "page");
        (
            keys(&page).into_iter().map(str::to_string).collect(),
            page["total"].clone(),
            page["next"]["task"].clone(),
        )
    }

    fn rows(keys: &[&str]) -> Vec<String> {
        keys.iter().map(|key| key.to_string()).collect()
    }

    /// Each argument selects, the enumeration, the key that may be absent and the limit among them;
    /// the page after the last one is read by the key it gave, out of the variable the next page
    /// takes the place of. Red if an argument is not the one its place names.
    pub fn a_statement_reads_a_page_and_the_one_after_it() {
        let mut engine = machine();
        let ask = |project: u8, state: &str, after: Value, limit: u16| json!({"project": project, "state": state, "after": after, "limit": limit});
        told(&mut engine, "paging.read", &ask(1, "open", Value::Null, 2));
        assert_eq!(read(&engine), (rows(&["11", "13"]), json!(4), json!("13")));
        told(&mut engine, "paging.next", &Value::Null);
        assert_eq!(read(&engine), (rows(&["14", "10"]), json!(4), Value::Null));
        let after = json!({"due": 20, "task": "11"});
        told(&mut engine, "paging.read", &ask(1, "open", after, 1));
        assert_eq!(read(&engine), (rows(&["13"]), json!(4), json!("13")));
        told(
            &mut engine,
            "paging.read",
            &ask(1, "done", Value::Null, 60000),
        );
        assert_eq!(read(&engine), (rows(&["12"]), json!(1), Value::Null));
        told(
            &mut engine,
            "paging.after",
            &json!({"due": 30, "task": "14"}),
        );
        assert_eq!(read(&engine), (rows(&["10"]), json!(4), Value::Null));
        assert_eq!(variable(&engine, "reads"), json!(5));
    }

    /// A page is read of the tables as they are where the statement stands: each put of the machine
    /// is followed by a read of the first task of its project and state, itself among them. Red if
    /// the page is one of the tables as the macrostep found them.
    pub fn a_statement_reads_the_put_before_it() {
        let mut engine = machine();
        assert_eq!(
            read(&engine),
            (rows(&["20"]), json!(1), Value::Null),
            "the one task of project 2, the last one put"
        );
        let task = json!({"key": 15, "project": 1, "state": "open", "due": 1, "title": "t"});
        told(&mut engine, "task.put", &task);
        assert_eq!(read(&engine), (rows(&["15"]), json!(5), json!("15")));
    }

    /// A text past its parameter's bound is no value of it: the statement writes nothing, the
    /// machine is told `error.execution` and the statements after it do not run. Red if the text is
    /// cut, or the page of another title is taken.
    pub fn a_text_past_the_parameters_bound_reads_no_page() {
        let mut engine = machine();
        let titled = |title: &str| json!({ "title": title });
        told(&mut engine, "paging.titled", &titled("t1"));
        let of_title = (rows(&["11", "13"]), json!(2), Value::Null);
        assert_eq!(read(&engine), of_title);
        told(&mut engine, "paging.titled", &titled("a title of 17 b.."));
        assert_eq!(read(&engine), of_title, "nothing was written");
        assert_eq!(variable(&engine, "reads"), json!(1));
        assert_eq!(variable(&engine, "failed"), json!(true));
        told(&mut engine, "paging.titled", &titled("no such title"));
        assert_eq!(read(&engine), (rows(&[]), json!(0), Value::Null));
    }
}

/// A view whose rows a read finds by the members of their labels (docs/adr/0194, the amendment of
/// 2026-12-31): a page shows at most two rows and a read looks at no more than three.
mod by_members {
    use serde_json::{json, Value};

    use super::*;
    use crate::integration::readable_by_members::labelled_notes_sm::LabelledNotesPolicy as Policy;

    const LIST: &str = "service.request.list.notes";

    fn built(slot: &mut MaybeUninit<Policy>) -> Result<&mut Policy, SessionIdRefusal> {
        Policy::new_with_identity_in_place(slot, SESSION_ID, INCARNATION)
    }

    fn put(engine: &mut Engine<Policy>, id: u32, board: u8, at: u32, labels: Value) {
        let note = json!({"id": id, "board": board, "at": at, "labels": labels});
        told(engine, "note.put", &note);
    }

    /// The machine with eight notes of board 1, five of which have `"app":"a"` and five
    /// `"tier":"web"`, and one of board 2.
    fn machine() -> Box<Engine<Policy>> {
        let mut engine = started(built);
        for (id, board, at, labels) in [
            (1, 1, 10, json!({"app": "a", "tier": "web"})),
            (2, 1, 20, json!({"app": "a", "tier": "db"})),
            (3, 1, 30, json!({"app": "b", "tier": "web"})),
            (4, 1, 40, json!({"app": "a", "tier": "web", "n": 1})),
            (5, 1, 50, json!({"app": "a", "of": {"tier": "web"}})),
            (6, 1, 60, json!({"app": "a", "tier": "db"})),
            (7, 2, 70, json!({"app": "a", "tier": "web"})),
            (8, 1, 35, json!({"app": "c", "tier": "web"})),
            (9, 1, 32, json!({"app": "c", "tier": "web"})),
        ] {
            put(&mut engine, id, board, at, labels);
        }
        engine
    }

    /// What a page says: its notes, and when the note the next one is read after was put.
    fn said(page: &Value) -> (Vec<u64>, Value) {
        let rows = page["rows"].as_array().expect("rows");
        let notes = rows.iter().map(|row| row["note"].as_u64().expect("a key"));
        assert!(page["total"].is_null(), "a search counts nothing: {page}");
        (notes.collect(), page["next"]["at"].clone())
    }

    fn page(engine: &mut Engine<Policy>, labels: Value, after: &Value) -> Value {
        let data = json!({"board": 1, "labels": labels, "after": after, "limit": 2});
        asked(engine, LIST, &Reader::default(), &data, 0)
            .unwrap_or_else(|refused| panic!("{data}: {refused}"))
    }

    /// The page the machine's last statement took.
    fn taken(engine: &Engine<Policy>) -> Value {
        let state: Value = serde_json::from_str(&saved(engine)).expect("a saved state is JSON");
        state["variables"]["page"].clone()
    }

    /// Every note asked for has each label, whatever others it has, the newest first: of the two
    /// labels five notes have, the walk reads the one named first, and a page ends after the three
    /// rows it may look at, short of the two it may show. Red if a note without a label is shown, a
    /// label is matched below the first level, or a walk leaves one out.
    pub fn a_page_of_the_notes_with_every_label_is_walked_to_its_end() {
        let mut engine = machine();
        let both = || json!({"tier": "web", "app": "a"});
        let one = page(&mut engine, both(), &Value::Null);
        assert_eq!(
            one,
            json!({
                "rows": [
                    {"note": 4, "at": 40, "labels": {"app": "a", "n": 1, "tier": "web"}},
                ],
                "next": {"at": 40, "note": 4},
            })
        );
        let two = page(&mut engine, both(), &one["next"]);
        assert_eq!(said(&two), (vec![1], Value::Null));
        for (labels, notes, next) in [
            (json!({}), vec![6, 5], json!(50)),
            (json!({"n": 1.0}), vec![4], Value::Null),
            (json!({"of": {"tier": "web"}}), vec![5], Value::Null),
            (json!({"of": {}}), vec![], Value::Null),
            (json!({"n": null}), vec![], Value::Null),
        ] {
            let read = page(&mut engine, labels.clone(), &Value::Null);
            assert_eq!(said(&read), (notes, next), "{labels}");
        }
    }

    /// A note put again under other labels is found by those and no longer by the old, and the
    /// machine restored finds what the one saved found. Red if a list keeps a row that left it, or a
    /// restored machine keeps none.
    pub fn a_note_put_again_is_found_by_the_labels_it_has_now() {
        let mut engine = machine();
        put(&mut engine, 4, 1, 40, json!({"app": "b"}));
        let of_b =
            |engine: &mut Engine<Policy>| said(&page(engine, json!({"app": "b"}), &Value::Null));
        assert_eq!(of_b(&mut engine), (vec![4, 3], Value::Null));
        let both = json!({"app": "a", "tier": "web"});
        let short = page(&mut engine, both.clone(), &Value::Null);
        assert_eq!(said(&short), (vec![], json!(20)), "no row, and a next");
        let rest = page(&mut engine, both, &short["next"]);
        assert_eq!(said(&rest), (vec![1], Value::Null));
        let mut again = restored(built, &saved(&engine));
        assert_eq!(of_b(&mut again), (vec![4, 3], Value::Null));
    }

    /// A statement asks by the labels of its event, whose bounds are smaller than the parameter's,
    /// and by those a variable keeps. Red if either is not the object it names.
    pub fn a_statement_reads_a_page_of_the_notes_with_the_labels_it_holds() {
        let mut engine = machine();
        let look = json!({"board": 1, "labels": {"tier": "web", "app": "a"}, "after": null});
        told(&mut engine, "notes.look", &look);
        assert_eq!(said(&taken(&engine)), (vec![4], json!(40)));
        told(&mut engine, "notes.next", &Value::Null);
        assert_eq!(said(&taken(&engine)), (vec![1], Value::Null));
    }

    /// A value that is no object, and one of more members than the parameter's type holds, are
    /// refused with the field. Red if either is asked as another.
    pub fn a_request_whose_labels_are_no_value_of_the_parameter_is_refused() {
        let mut engine = machine();
        let nine: serde_json::Map<String, Value> =
            (0..9).map(|at| (format!("k{at}"), json!(at))).collect();
        for labels in [json!("app"), Value::Object(nine)] {
            let data = json!({"board": 1, "labels": labels, "after": null, "limit": 2});
            match asked(&mut engine, LIST, &Reader::default(), &data, 0) {
                Err(ReadRefused::Payload(refusal)) => {
                    assert_eq!(refusal.pointer(), "/labels", "{data}: {}", refusal.reason());
                }
                other => panic!("{data} is no value of the schema: {other:?}"),
            }
        }
    }
}

/// A view whose viewers are persons.
mod mine {
    use serde_json::{json, Value};

    use super::*;
    use crate::integration::readable_by_person::seen_tasks_sm::SeenTasksPolicy as Policy;

    /// The machine with three tasks of the project plan, which alice reads, and one of the project
    /// bill, which bob reads.
    fn machine() -> Box<Engine<Policy>> {
        let mut engine =
            started(|slot| Policy::new_with_identity_in_place(slot, SESSION_ID, INCARNATION));
        for (key, project, due) in [
            (10, "plan", 50),
            (11, "plan", 20),
            (12, "plan", 30),
            (20, "bill", 25),
        ] {
            let task =
                json!({"key": key, "project": project, "due": due, "title": format!("t{key}")});
            told(&mut engine, "mine.task_put", &task);
        }
        for (project, person) in [("plan", "alice"), ("bill", "bob")] {
            granted(&mut engine, project, person);
        }
        engine
    }

    /// Make `person` a reader of the tasks of `project`.
    fn granted(engine: &mut Engine<Policy>, project: &str, person: &str) {
        let grant = json!({"project": project, "person": person});
        told(engine, "mine.granted", &grant);
    }

    fn person(subject: &str) -> Reader<'_> {
        Reader {
            person: Some(subject),
            instance: Some("a1"),
            ..Reader::default()
        }
    }

    fn ask(
        engine: &mut Engine<Policy>,
        reader: &Reader<'_>,
        data: &Value,
        now_ms: u64,
    ) -> Result<Value, ReadRefused> {
        asked(engine, LIST_MINE, reader, data, now_ms)
    }

    /// Each person is answered the rows that person may read and no other, walks them by the key
    /// each page ends with, and sees at the next read what changed since. Red if a page is another
    /// person's, or is one the first read kept.
    pub fn each_person_walks_the_rows_that_person_may_read() {
        let mut engine = machine();
        let page = ask(&mut engine, &person("alice"), &first(), 0).expect("a page");
        assert_eq!(
            page,
            json!({
                "rows": [
                    {"task": "11", "due": 20, "title": "t11"},
                    {"task": "12", "due": 30, "title": "t12"},
                ],
                "total": 3,
                "next": {"due": 30, "task": "12"},
            })
        );
        let rest = json!({"after": page["next"], "limit": 2});
        let page = ask(&mut engine, &person("alice"), &rest, 1).expect("a page");
        assert_eq!((keys(&page), &page["next"]), (vec!["10"], &Value::Null));
        let page = ask(&mut engine, &person("bob"), &first(), 2).expect("a page");
        assert_eq!((keys(&page), &page["total"]), (vec!["20"], &json!(1)));

        granted(&mut engine, "plan", "bob");
        let page = ask(&mut engine, &person("bob"), &first(), 3).expect("a page");
        assert_eq!((keys(&page), &page["total"]), (vec!["11", "20"], &json!(4)));
    }

    /// One the host was told of no person for, one whose subject is no identity of the view's
    /// viewers, and one the machine does not hold are each no viewer, and a person who may read
    /// nothing is one, of an empty page. Red if any reads as another, or if the read holds one by
    /// itself.
    pub fn nobody_is_answered_as_another() {
        let mut engine = machine();
        let nobody = Reader {
            instance: Some("alice"),
            ..Reader::default()
        };
        for reader in [nobody, person("a subject past eight bytes")] {
            assert_eq!(
                ask(&mut engine, &reader, &first(), 0),
                Err(ReadRefused::NoViewer)
            );
        }
        assert_eq!(
            Policy::answer_read(&engine, LIST_MINE, &person("alice"), &first().to_string()),
            Some(Err(ReadRefused::NoViewer)),
            "no read holds her"
        );
        let page = ask(&mut engine, &person("carol"), &first(), 0).expect("a page");
        assert_eq!(page, json!({"rows": [], "total": 0, "next": null}));
    }

    /// Two persons are held at once, a third is refused and neither let go of for it; each is held
    /// for a second past its own last read, and once one's is over the third takes its place. Red if
    /// a read puts another out, if a second read holds twice, or if one is held past its time.
    pub fn a_read_for_a_viewer_past_max_viewers_is_refused_and_no_kept_viewer_is_evicted() {
        let mut engine = machine();
        assert_eq!(Policy::let_readers_go(&mut engine, 0), None);
        let mut read =
            |person_: &str, now| ask(&mut engine, &person(person_), &first(), now).map(drop);
        let full = Err(ReadRefused::ViewersFull { max_viewers: 2 });
        assert_eq!(read("alice", 0), Ok(()));
        assert_eq!(read("bob", 100), Ok(()));
        assert_eq!(read("carol", 200), full);
        assert_eq!(read("alice", 600), Ok(()), "held still");
        assert_eq!(read("carol", 1_099), full);
        assert_eq!(read("carol", 1_100), Ok(()), "bob's second is over");
        assert_eq!(read("bob", 1_101), full);

        assert_eq!(Policy::let_readers_go(&mut engine, 1_599), Some(1_600));
        assert_eq!(Policy::let_readers_go(&mut engine, 1_600), Some(2_100));
        assert_eq!(Policy::let_readers_go(&mut engine, 2_100), None);
    }

    /// A viewer held is derived from what the machine holds and is no part of it: what it saves is
    /// the same before and after a read. Red if a hold is saved.
    pub fn a_viewer_held_is_not_saved() {
        let mut engine = machine();
        let before = saved(&engine);
        ask(&mut engine, &person("alice"), &first(), 0).expect("a page");
        assert_eq!(saved(&engine), before);
    }
}

/// A view whose viewers are of two kinds: the user 7 is one and the license 7 another. A host says
/// which kind one is of by the issuer that proved it, so here it is told.
mod of_a_kind {
    use sce_rust_runtime::saved_state::ReadPrincipal;
    use serde_json::json;

    use super::*;
    use crate::integration::readable_by_kind::kind_tasks_sm::KindTasksPolicy as Policy;

    /// The machine with one task of each of three projects: the user 7 reads plan, the license 7
    /// reads bill, and both read news.
    fn machine() -> Box<Engine<Policy>> {
        let mut engine =
            started(|slot| Policy::new_with_identity_in_place(slot, SESSION_ID, INCARNATION));
        for (key, project) in [(1, "plan"), (2, "bill"), (3, "news")] {
            let task = json!({"key": key, "project": project, "due": key, "title": project});
            told(&mut engine, "mine.task_put", &task);
        }
        for (project, kind) in [
            ("plan", "user"),
            ("bill", "license"),
            ("news", "user"),
            ("news", "license"),
        ] {
            let grant = json!({"project": project, "kind": kind, "subject": "7"});
            told(&mut engine, "kind.granted", &grant);
        }
        engine
    }

    fn principal<'a>(kind: &'a str, subject: &'a str) -> Reader<'a> {
        Reader {
            principal: Some(ReadPrincipal { kind, subject }),
            ..Reader::default()
        }
    }

    fn read(engine: &mut Engine<Policy>, reader: &Reader<'_>) -> Result<Vec<String>, ReadRefused> {
        let page = asked(engine, LIST_MINE, reader, &first(), 0)?;
        Ok(keys(&page).into_iter().map(str::to_string).collect())
    }

    /// Each reads the rows of its own kind and subject, and the two are the two viewers the
    /// deployment keeps, so a third is refused. Red if a viewer is told by its subject alone.
    pub fn one_subject_of_two_kinds_is_two_viewers() {
        let mut engine = machine();
        let mut keys = |kind| read(&mut engine, &principal(kind, "7"));
        assert_eq!(keys("user"), Ok(vec!["1".to_string(), "3".to_string()]));
        assert_eq!(keys("license"), Ok(vec!["2".to_string(), "3".to_string()]));
        assert_eq!(keys("user"), Ok(vec!["1".to_string(), "3".to_string()]));
        assert_eq!(
            read(&mut engine, &principal("user", "8")),
            Err(ReadRefused::ViewersFull { max_viewers: 2 })
        );
    }

    /// A principal of a kind the view does not name, a subject that is no identity of a viewer, and
    /// one the host was told of without a kind are each no viewer. Red if one is read as a principal
    /// of another kind.
    pub fn who_is_of_no_kind_of_the_view_is_no_viewer() {
        let mut engine = machine();
        let person = Reader {
            person: Some("7"),
            ..Reader::default()
        };
        for reader in [
            principal("product", "7"),
            principal("user", "a subject past eight bytes"),
            person,
        ] {
            assert_eq!(read(&mut engine, &reader), Err(ReadRefused::NoViewer));
        }
    }
}

/// The checks, each by its name.
pub const CHECKS: Checks = Checks::new(
    "the pages a machine answers",
    &[
        (
            "a_request_is_answered_with_a_page_and_the_key_the_next_starts_after",
            listed::a_request_is_answered_with_a_page_and_the_key_the_next_starts_after as fn(),
        ),
        (
            "a_request_that_is_no_value_of_its_schema_is_refused_with_the_place",
            listed::a_request_that_is_no_value_of_its_schema_is_refused_with_the_place as fn(),
        ),
        (
            "a_read_leaves_the_machine_as_it_was",
            listed::a_read_leaves_the_machine_as_it_was as fn(),
        ),
        (
            "a_statement_reads_a_page_and_the_one_after_it",
            by_a_statement::a_statement_reads_a_page_and_the_one_after_it as fn(),
        ),
        (
            "a_statement_reads_the_put_before_it",
            by_a_statement::a_statement_reads_the_put_before_it as fn(),
        ),
        (
            "a_text_past_the_parameters_bound_reads_no_page",
            by_a_statement::a_text_past_the_parameters_bound_reads_no_page as fn(),
        ),
        (
            "a_page_of_the_notes_with_every_label_is_walked_to_its_end",
            by_members::a_page_of_the_notes_with_every_label_is_walked_to_its_end as fn(),
        ),
        (
            "a_note_put_again_is_found_by_the_labels_it_has_now",
            by_members::a_note_put_again_is_found_by_the_labels_it_has_now as fn(),
        ),
        (
            "a_statement_reads_a_page_of_the_notes_with_the_labels_it_holds",
            by_members::a_statement_reads_a_page_of_the_notes_with_the_labels_it_holds as fn(),
        ),
        (
            "a_request_whose_labels_are_no_value_of_the_parameter_is_refused",
            by_members::a_request_whose_labels_are_no_value_of_the_parameter_is_refused as fn(),
        ),
        (
            "each_person_walks_the_rows_that_person_may_read",
            mine::each_person_walks_the_rows_that_person_may_read as fn(),
        ),
        (
            "nobody_is_answered_as_another",
            mine::nobody_is_answered_as_another as fn(),
        ),
        (
            "a_read_for_a_viewer_past_max_viewers_is_refused_and_no_kept_viewer_is_evicted",
            mine::a_read_for_a_viewer_past_max_viewers_is_refused_and_no_kept_viewer_is_evicted
                as fn(),
        ),
        (
            "a_viewer_held_is_not_saved",
            mine::a_viewer_held_is_not_saved as fn(),
        ),
        (
            "one_subject_of_two_kinds_is_two_viewers",
            of_a_kind::one_subject_of_two_kinds_is_two_viewers as fn(),
        ),
        (
            "who_is_of_no_kind_of_the_view_is_no_viewer",
            of_a_kind::who_is_of_no_kind_of_the_view_is_no_viewer as fn(),
        ),
    ],
);
