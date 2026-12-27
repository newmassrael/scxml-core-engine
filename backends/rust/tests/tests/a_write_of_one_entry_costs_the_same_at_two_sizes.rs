// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! What a write of a session whose tables are kept by their rows carries does not grow with the
//! tables (docs/adr/0249, "The write of one entry, at two sizes"): the endpoint a provisioning client
//! writes a directory into (`sce:std/scim/provider.scxml`), and a machine that follows the stream it
//! is told in, each asked the same at 100 accounts and 1000 memberships and at 10 000 and 100 000.
//! What each gives its store is counted, the rows put and removed of each table, their bytes and the
//! bytes of the state beside them, and is one count at both sizes.
//!
//! The machines are the modules `directory_by_rows` and `reader_by_rows` of the tree
//! `rust-integration`, generated for `sce-build/tests/fixtures/tables_by_rows/directory.yaml`. A pool
//! writes what they give and no more (crate `sce-rust-mesh`, `pool::tests::keeping_rows`), and what a
//! map walks to say what moved in it is its own contract (crate `sce-portable-bytes`, `map::rows`).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use sce_rust_runtime::json_nodes::{self, Bounds, READ_COMPLETE, READ_NONE};
use sce_rust_runtime::saved_state::{MovedRoom, PersistentPolicy, SavedRows, SavedState};
use sce_rust_runtime::{json, sce_string_from_str, Engine, EventMetadata, SceClock};
use sce_rust_tests::integration::directory_by_rows::provider_sm::{
    ProviderDeployment, ProviderPolicy,
};
use sce_rust_tests::integration::reader_by_rows::directory_reader_sm::DirectoryReaderPolicy;
use serde_json::{json as value, Value};

/// How many of each a directory holds. A group has one number of members at both sizes, so that the
/// row of a group, which holds the count, is of one length.
#[derive(Clone, Copy)]
struct Size {
    accounts: usize,
    groups: usize,
}

const MEMBERS: usize = 100;
const SMALL: Size = Size {
    accounts: 100,
    groups: 10,
};
const LARGE: Size = Size {
    accounts: 10_000,
    groups: 1_000,
};

/// What the deployment supplies the endpoint, as the fixture writes it.
const CONFIG: &str = r#"{"address":"https://people.example/scim/v2","issuer":"https://login.example/tenant","subject":"external_id","group_key":"external_id"}"#;

const USER: &str = "urn:ietf:params:scim:schemas:core:2.0:User";
const GROUP: &str = "urn:ietf:params:scim:schemas:core:2.0:Group";
const PATCH: &str = "urn:ietf:params:scim:api:messages:2.0:PatchOp";

/// 2026-01-01T00:00:00Z.
const AT_MS: u64 = 1_767_225_600_000;

/// What one write carries of a table: the rows put, the rows removed, and the bytes of the keys and
/// values of both.
type Moved = (usize, usize, usize);

/// What one write carries: of each table that moved, by its name, and the bytes of the state beside
/// the tables.
#[derive(Debug, PartialEq, Eq)]
struct Written {
    moved: BTreeMap<&'static str, Moved>,
    beside: usize,
}

impl Written {
    /// The rows put and the rows removed of each table that moved.
    fn rows(&self) -> Vec<(&'static str, usize, usize)> {
        self.moved
            .iter()
            .map(|(table, (put, removed, _))| (*table, *put, *removed))
            .collect()
    }
}

/// What `engine`, whose store holds its tables as they stood, gives it now; the store then holds that.
fn write<P: PersistentPolicy>(engine: &mut Engine<P>) -> Written {
    let (beside, tables) =
        P::save_rows_at(engine, AT_MS, MovedRoom::ENDLESS).expect("saves by rows");
    P::settle_tables(engine);
    let moved = tables
        .iter()
        .filter(|table| table.has_moved())
        .map(|table| {
            let SavedRows::Moved { removed, put } = &table.saved else {
                panic!("the store holds `{}`, and it is given whole", table.table);
            };
            let bytes = removed.iter().map(Vec::len).sum::<usize>()
                + put
                    .iter()
                    .map(|row| row.key.len() + row.value.len())
                    .sum::<usize>();
            (table.table, (put.len(), removed.len(), bytes))
        })
        .collect();
    Written {
        moved,
        beside: beside.to_json().len(),
    }
}

/// The id of the request `n` of an endpoint, and so of what it makes.
fn request_id(n: usize) -> String {
    format!("00000000-0000-4000-8000-{n:012x}")
}

/// The id of the account `n`, and of the group `n`: as long as one the endpoint draws, and in the
/// order of the numbers.
fn account_id(n: usize) -> String {
    format!("10000000-0000-4000-8000-{n:012x}")
}

fn group_id(n: usize) -> String {
    format!("20000000-0000-4000-8000-{n:012x}")
}

/// The members of the group `g` of a directory of `size`.
fn members_of(g: usize, size: Size) -> impl Iterator<Item = usize> {
    let mut members: Vec<usize> = (0..MEMBERS)
        .map(|i| (g * MEMBERS + i) % size.accounts)
        .collect();
    members.sort_unstable();
    members.into_iter()
}

/// The endpoint and what it answered since it was last asked.
struct Endpoint {
    engine: Box<Engine<ProviderPolicy>>,
    answered: Arc<Mutex<Vec<Value>>>,
    /// The requests it was asked, each of which has an id of its own as a door gives it one: what a
    /// request makes is kept under it.
    asked: usize,
}

impl Endpoint {
    /// The endpoint restored from `state`, or started where there is none, served by a host that
    /// keeps its answers and takes what it says of persons.
    fn new(state: Option<&SavedState>) -> Self {
        let deployed = || ProviderDeployment::read(CONFIG).expect("the deployment's values");
        let clock = SceClock::Manual(AT_MS * 1_000);
        let mut engine = match state {
            Some(state) => ProviderPolicy::restore_boxed(
                |slot| Ok(ProviderPolicy::new_in_place(slot, deployed())),
                state,
                clock,
                AT_MS,
            )
            .expect("a directory of this size is restored"),
            None => {
                let mut engine = Engine::new_boxed_with(|slot| {
                    Ok::<_, ()>(ProviderPolicy::new_in_place(slot, deployed()))
                })
                .expect("the policy is built");
                engine.set_clock(clock);
                engine
            }
        };
        let answered = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&answered);
        engine.register_mesh_router(move |request| {
            assert_eq!(request.target, "#requester");
            kept.lock()
                .expect("the answers")
                .push(serde_json::from_str(&request.event_data).expect("an answer is JSON"));
            Vec::new()
        });
        engine.register_revocation_processor(|_| {});
        engine.observe_into("directory");
        if state.is_none() {
            assert!(engine.initialize().is_ok());
        }
        Endpoint {
            engine,
            answered,
            asked: 0,
        }
    }

    /// Ask `method` of the resource at `path`, which is answered `status`, and answer the id of the
    /// one its answer names.
    fn ask(&mut self, method: &str, path: &[&str], body: &Value, status: u64) -> String {
        let nodes = match body {
            Value::Null => Vec::new(),
            body => json_nodes::read(
                &body.to_string(),
                &Bounds {
                    nodes: 4096,
                    name: 256,
                    text: 4096,
                },
            )
            .expect("a body within the bounds"),
        };
        let read = if body.is_null() {
            READ_NONE
        } else {
            READ_COMPLETE
        };
        let nodes: Value =
            serde_json::from_str(&json::write(&json_nodes::to_data(nodes))).expect("JSON");
        let data = value!({
            "method": method,
            "path": path,
            "query": [],
            "if_match": [],
            "if_none_match": [],
            "media_type": "application/scim+json",
            "at": AT_MS,
            "body_read": read,
            "body": nodes,
        });
        self.asked += 1;
        self.engine.raise_external_by_name_with_meta(
            "service.request.http",
            &EventMetadata {
                data: sce_string_from_str(&data.to_string()),
                invoke_id: sce_string_from_str(&request_id(self.asked)),
                ..EventMetadata::default()
            },
        );
        self.engine.step();
        let answers = std::mem::take(&mut *self.answered.lock().expect("the answers"));
        let [answer] = answers.as_slice() else {
            panic!("one answer to {method} {path:?}, and not {answers:?}");
        };
        assert_eq!(
            answer["status"],
            value!(status),
            "{method} {path:?}: {answer}"
        );
        // What the request said leaves with its write.
        let _ = self.engine.take_observed();
        answer["location"]
            .as_str()
            .and_then(|location| location.rsplit('/').next())
            .unwrap_or_default()
            .to_string()
    }
}

/// The account `name` as a client makes it.
fn account(name: &str) -> Value {
    value!({
        "schemas": [USER],
        "externalId": format!("ext-{name}"),
        "userName": format!("{name}@people.example"),
        "active": true
    })
}

fn patch(operation: &Value) -> Value {
    value!({"schemas": [PATCH], "Operations": [operation]})
}

/// `row` with each text of `names` replaced by the one beside it: what the machine wrote of one entry,
/// under the names of another.
fn renamed(row: &str, names: &[(&str, &str)]) -> Value {
    let mut row = row.to_string();
    for (was, is) in names {
        assert_eq!(was.len(), is.len(), "a row under another name is as long");
        row = row.replace(was, is);
    }
    serde_json::from_str(&row).expect("a row")
}

/// A directory of `size` as the endpoint saves one: the rows of the one account and the one group it
/// was asked to make, written again under each name of the directory. It is not asked for each of
/// them, which is a hundred thousand requests.
fn directory(size: Size) -> SavedState {
    let mut endpoint = Endpoint::new(None);
    let person = endpoint.ask("POST", &["Users"], &account("p00000"), 201);
    let crew = value!({
        "schemas": [GROUP],
        "externalId": "ext-g00000",
        "displayName": "Group g00000",
        "members": [{"value": person}]
    });
    let crew = endpoint.ask("POST", &["Groups"], &crew, 201);
    let saved = ProviderPolicy::save_at(&endpoint.engine, AT_MS).expect("saves");
    let mut state: Value = serde_json::from_str(&saved.to_json()).expect("a saved state");
    let tables = &mut state["variables"];
    for table in ["accounts", "names", "subjects"] {
        let row = tables[table][0].to_string();
        tables[table] = (0..size.accounts)
            .map(|n| {
                renamed(
                    &row,
                    &[(&person, &account_id(n)), ("p00000", &format!("p{n:05}"))],
                )
            })
            .collect();
    }
    let row = tables["memberships"][0].to_string();
    tables["memberships"] = (0..size.groups)
        .flat_map(|g| members_of(g, size).map(move |n| (g, n)))
        .map(|(g, n)| renamed(&row, &[(&crew, &group_id(g)), (&person, &account_id(n))]))
        .collect();
    for table in ["groups", "keys"] {
        let row = tables[table][0].to_string();
        assert!(!row.contains(&person), "a group's row names no member");
        tables[table] = (0..size.groups)
            .map(|g| {
                renamed(
                    &row,
                    &[(&crew, &group_id(g)), ("g00000", &format!("g{g:05}"))],
                )
            })
            .collect();
    }
    for group in tables["groups"].as_array_mut().expect("the groups") {
        assert_eq!(group[1]["members"], value!(1), "a group counts its members");
        group[1]["members"] = value!(MEMBERS);
    }
    SavedState::from_json(&state.to_string()).expect("a saved state")
}

/// What the writes of a client's requests carry, asked of an endpoint whose directory is of `size`.
fn writes_of_a_client(size: Size) -> Vec<(&'static str, Written)> {
    let mut endpoint = Endpoint::new(Some(&directory(size)));
    ProviderPolicy::settle_tables(&mut endpoint.engine);
    let mut writes = Vec::new();
    let person = endpoint.ask("POST", &["Users"], &account("fresh"), 201);
    writes.push(("an account made", write(&mut endpoint.engine)));
    for g in 0..3 {
        let joins = patch(&value!({"op": "add", "path": "members", "value": [{"value": person}]}));
        endpoint.ask("PATCH", &["Groups", &group_id(g)], &joins, 204);
        writes.push(("a member added", write(&mut endpoint.engine)));
    }
    let renames =
        patch(&value!({"op": "replace", "path": "userName", "value": "later@people.example"}));
    endpoint.ask("PATCH", &["Users", &person], &renames, 204);
    writes.push(("a userName changed", write(&mut endpoint.engine)));
    endpoint.ask("DELETE", &["Users", &person], &Value::Null, 204);
    writes.push(("an account removed", write(&mut endpoint.engine)));
    writes
}

/// Red if a request writes a row it left as it was, or a table whole, or if anything a write carries
/// grows with the directory.
#[test]
fn a_request_of_a_provisioning_client_writes_the_rows_it_changed_and_no_more() {
    let small = writes_of_a_client(SMALL);
    let rows: Vec<_> = small
        .iter()
        .map(|(request, written)| (*request, written.rows()))
        .collect();
    let joined = || {
        (
            "a member added",
            vec![("groups", 1, 0), ("memberships", 1, 0)],
        )
    };
    assert_eq!(
        rows,
        [
            (
                "an account made",
                vec![("accounts", 1, 0), ("names", 1, 0), ("subjects", 1, 0)]
            ),
            joined(),
            joined(),
            joined(),
            (
                "a userName changed",
                vec![("accounts", 1, 0), ("names", 1, 1)]
            ),
            (
                "an account removed",
                vec![
                    ("accounts", 0, 1),
                    ("groups", 3, 0),
                    ("memberships", 0, 3),
                    ("names", 0, 1),
                    ("subjects", 0, 1),
                ]
            ),
        ]
    );
    assert_eq!(small, writes_of_a_client(LARGE));
}

/// What the writes of a follower that holds the memberships of a directory of `size` carry, as it
/// takes in that an account came into a group and that it left.
fn writes_of_a_follower(size: Size) -> [Written; 2] {
    let told = |engine: &mut Engine<DirectoryReaderPolicy>, event: &str, g: usize, n: usize| {
        let entry = value!({"group": group_id(g), "account": account_id(n), "at": AT_MS});
        engine.raise_external_by_name(event, &entry.to_string());
        engine.step();
    };
    let mut first = Engine::new(DirectoryReaderPolicy::new());
    first.set_clock(SceClock::Manual(AT_MS * 1_000));
    assert!(first.initialize().is_ok());
    told(&mut first, "directory.member_added", 0, 0);
    let saved = DirectoryReaderPolicy::save_at(&first, AT_MS).expect("saves");
    let mut state: Value = serde_json::from_str(&saved.to_json()).expect("a saved state");
    let row = state["variables"]["memberships"][0].to_string();
    state["variables"]["memberships"] = (0..size.groups)
        .flat_map(|g| members_of(g, size).map(move |n| (g, n)))
        .map(|(g, n)| {
            renamed(
                &row,
                &[
                    (&group_id(0), &group_id(g)),
                    (&account_id(0), &account_id(n)),
                ],
            )
        })
        .collect();
    let state = SavedState::from_json(&state.to_string()).expect("a saved state");
    let mut engine = DirectoryReaderPolicy::restore_boxed(
        |slot| Ok(DirectoryReaderPolicy::new_in_place(slot)),
        &state,
        SceClock::Manual(AT_MS * 1_000),
        AT_MS,
    )
    .expect("a table of this size is restored");
    DirectoryReaderPolicy::settle_tables(&mut engine);
    ["directory.member_added", "directory.member_removed"].map(|event| {
        told(&mut engine, event, 0, size.accounts);
        write(&mut engine)
    })
}

/// Red if a follower's write of one entry carries its table, or grows with it.
#[test]
fn an_entry_a_follower_takes_in_writes_the_one_row_it_moved() {
    let small = writes_of_a_follower(SMALL);
    assert_eq!(small[0].rows(), [("memberships", 1, 0)]);
    assert_eq!(small[1].rows(), [("memberships", 0, 1)]);
    assert_eq!(small, writes_of_a_follower(LARGE));
}
