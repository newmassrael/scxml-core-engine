// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// SCE-VERIFIES: mesh-23.1

//! An endpoint another system's provisioning client writes accounts and groups into by SCIM 2.0
//! (docs/adr/0238, step 8; RFC 7643 and RFC 7644): the library's machine
//! `sce:std/scim/provider.scxml`, served by the program the generator writes for
//! tests/server/deployments/provisioning, which is a declaration, the bounds of its build and no
//! code.
//!
//! What it holds is each operation of the protocol a client needs, with its preconditions, its
//! refusals and its bounds; that what a request changed is said as the difference it made, each
//! fact once, in an order every reader of the stream can follow
//! ([`sce_server_suite::directory`]); that whoever acts for a person is out with the request that ends
//! the person; and that a server killed at any stage of its work leaves the stream, the state and
//! what its client was answered in agreement.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use sce_rust_crypto::secret_file;
use sce_rust_session_store::{
    Admission, Delegation, Exchange, MembershipStore, SqliteStore, Terms,
};
use sce_server_suite::api::{Answer, Api};
use sce_server_suite::clock::wall_ms;
use sce_server_suite::directory::{read_facts, Directory, Fact, Said, ADDRESS, ISSUER};
use sce_server_suite::draw::{seed_for, Draw};
use sce_server_suite::process::{Program, ServerOptions, ServerProcess};
use sce_server_suite::protocol::{Halt, Report, Stage, TRANSPORT};
use sce_server_suite::scratch::Scratch;
use sce_server_suite::{count_from, KILLS_VARIABLE};
use serde_json::{json, Value};

/// The server (tests/server/deployments/provisioning).
const SERVER: Program = sce_server_suite::program!(provisioning);

/// The address its deployment declares, and the path below it.
const LISTEN: &str = "127.0.0.1:9441";
const PATH: &str = "/scim/v2";

/// The token its configuration places.
const TOKEN: &str = "the-token";

/// How long a server may take to say it serves, to report what it did, and to stop.
const PATIENCE: Duration = Duration::from_secs(60);

/// How long an exchange may take before the client gives up on it.
const EXCHANGE: Duration = Duration::from_secs(10);

/// How long an exchange may take with a server that is to halt: it answers nothing from then on,
/// and the scenario asks the same again of the next one.
const HALTED: Duration = Duration::from_secs(2);

/// The bounds of the build (tests/server/deployments/provisioning/limits.json).
const ACCOUNTS: usize = 8;
const GROUPS: usize = 4;
const GROUP_MEMBERS: usize = 5;
const MEMBERSHIPS: usize = 8;
const PAGE: usize = 3;

const USER: &str = "urn:ietf:params:scim:schemas:core:2.0:User";
const GROUP: &str = "urn:ietf:params:scim:schemas:core:2.0:Group";
const ENTERPRISE: &str = "urn:ietf:params:scim:schemas:extension:enterprise:2.0:User";
const PATCH: &str = "urn:ietf:params:scim:api:messages:2.0:PatchOp";
const ERROR: &str = "urn:ietf:params:scim:api:messages:2.0:Error";

/// A server of the deployment over a store of its own, and its client.
struct Endpoint {
    scratch: Scratch,
    server: ServerProcess,
    api: Api,
}

/// The server over the store of `scratch`, its token in a file beside it.
fn options(scratch: &Scratch) -> ServerOptions {
    let name = "token.secret";
    secret_file::create(&scratch.path().join(name), name, TOKEN.as_bytes())
        .unwrap_or_else(|error| panic!("{error}"));
    ServerOptions {
        listeners: vec![(LISTEN, format!(r#""tokens": [{{"file": "{name}"}}]"#))],
        ..ServerOptions::new(SERVER, scratch.store())
    }
}

/// The client of `server` once it serves, which waits `patience` for an answer.
fn client_of(server: &ServerProcess, patience: Duration) -> Api {
    server
        .await_ready(PATIENCE)
        .unwrap_or_else(|error| panic!("{error}"));
    Api {
        address: server
            .address(LISTEN)
            .unwrap_or_else(|error| panic!("{error}")),
        token: Some(TOKEN.to_string()),
        patience,
    }
}

/// Ask `method` of the resource at `path` below the endpoint's.
fn ask(
    api: &Api,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &Value,
) -> std::io::Result<Answer> {
    let body = match body {
        Value::Null => String::new(),
        body => body.to_string(),
    };
    api.ask(&format!("{method} {PATH}{path}"), headers, &body)
}

impl Endpoint {
    fn new(name: &str) -> Endpoint {
        let scratch = Scratch::new(name);
        let server = ServerProcess::start(&options(&scratch)).expect("the server");
        let api = client_of(&server, EXCHANGE);
        Endpoint {
            scratch,
            server,
            api,
        }
    }

    /// The answer to a request with `headers` beside the client's own.
    fn with(&self, method: &str, path: &str, headers: &[(&str, &str)], body: &Value) -> Answer {
        ask(&self.api, method, path, headers, body)
            .unwrap_or_else(|error| panic!("{method} {path}: {error}"))
    }

    fn ask(&self, method: &str, path: &str, body: &Value) -> Answer {
        self.with(method, path, &[], body)
    }

    fn get(&self, path: &str) -> Answer {
        self.ask("GET", path, &Value::Null)
    }

    /// Make the resource `body` below `path`, and give its id.
    fn made(&self, path: &str, body: &Value) -> String {
        let answer = self.ask("POST", path, body);
        assert_eq!(answer.status, 201, "{body}: {answer:?}");
        id_of(&answer)
    }

    /// Make an account of the userName `<name>@people.example` whose person is `ext-<name>`.
    fn person(&self, name: &str) -> String {
        self.made("/Users", &account(name))
    }

    /// Patch the resource at `path` by `operations`.
    fn patch(&self, path: &str, operations: &Value) -> Answer {
        self.ask("PATCH", path, &patch(operations))
    }

    /// Stop the server, which did all it did well, and read the facts it said.
    fn facts(self) -> Vec<Said> {
        let reports = self.server.stop(PATIENCE).reported();
        assert!(
            !reports
                .iter()
                .any(|reported| matches!(reported.report, Report::Error(_))),
            "{reports:?}"
        );
        facts_in(&self.scratch)
    }
}

/// The facts in the store of `scratch`, whose server was ended, each of which follows from those
/// before it.
fn facts_in(scratch: &Scratch) -> Vec<Said> {
    let file = SqliteStore::open(scratch.store()).expect("the store the server kept");
    let said = read_facts(&file).unwrap_or_else(|error| panic!("{error}"));
    directory_after(&said);
    said
}

/// What a reader holds after `said`. It follows one fact at a time, so it reads every beginning of
/// the stream and refuses one that names a membership of what is not there.
fn directory_after(said: &[Said]) -> Directory {
    let mut held = Directory::default();
    for said in said {
        held.follow(&said.fact)
            .unwrap_or_else(|error| panic!("{error}"));
    }
    held
}

fn body_of(answer: &Answer) -> Value {
    serde_json::from_str(&answer.body).unwrap_or_else(|error| panic!("{answer:?}: {error}"))
}

fn id_of(answer: &Answer) -> String {
    match &body_of(answer)["id"] {
        Value::String(id) => id.clone(),
        other => panic!("the id is {other}: {answer:?}"),
    }
}

/// What `answer` shows of a resource beside what the server says of every one: its schemas, its id
/// and its meta.
fn shown(answer: &Answer) -> Value {
    let mut body = body_of(answer);
    if let Value::Object(members) = &mut body {
        members.retain(|name, _| !matches!(name.as_str(), "schemas" | "id" | "meta"));
    }
    body
}

/// Assert that `answer` is the refusal `status` with the `scimType` `kind`, or with none.
fn refused(answer: &Answer, status: u16, kind: Option<&str>, context: &str) {
    assert_eq!(answer.status, status, "{context}: {answer:?}");
    let body = body_of(answer);
    assert_eq!(body["schemas"], json!([ERROR]), "{context}: {body}");
    assert_eq!(
        body["status"],
        json!(status.to_string()),
        "{context}: {body}"
    );
    assert_eq!(body["scimType"], json!(kind), "{context}: {body}");
    assert!(
        body["detail"]
            .as_str()
            .is_some_and(|detail| !detail.is_empty()),
        "{context}: {body}"
    );
    assert_eq!(answer.header("etag"), None, "{context}");
}

fn account(name: &str) -> Value {
    json!({
        "schemas": [USER],
        "externalId": format!("ext-{name}"),
        "userName": format!("{name}@people.example"),
        "active": true
    })
}

fn patch(operations: &Value) -> Value {
    json!({"schemas": [PATCH], "Operations": operations})
}

fn text(value: &str) -> String {
    value.to_string()
}

/// The moment, as a record says one.
fn now_ms() -> i64 {
    i64::try_from(wall_ms()).expect("a moment a record holds")
}

fn person_changed(account: &str, subject: &str, active: bool) -> Fact {
    Fact::PersonChanged {
        account: text(account),
        subject: Some(text(subject)),
        active,
    }
}

fn person_removed(account: &str, subject: &str) -> Fact {
    Fact::PersonRemoved {
        account: text(account),
        subject: Some(text(subject)),
    }
}

fn group_changed(group: &str, key: &str, name: &str) -> Fact {
    Fact::GroupChanged {
        group: text(group),
        key: Some(text(key)),
        name: text(name),
    }
}

fn member_added(group: &str, account: &str) -> Fact {
    Fact::MemberAdded {
        group: text(group),
        account: text(account),
    }
}

fn member_removed(group: &str, account: &str) -> Fact {
    Fact::MemberRemoved {
        group: text(group),
        account: text(account),
    }
}

/// The facts `said` as a scenario names them: what each is of, the version it says and what it says.
fn listed(said: &[Said]) -> Vec<(String, u64, Fact)> {
    said.iter()
        .map(|said| {
            let version = said.version.parse().expect("a version is a count");
            (said.origin.clone(), version, said.fact.clone())
        })
        .collect()
}

/// An account is created as a client of a directory creates one, read, replaced, patched in the
/// words of such a client, and removed; each answer is the protocol's, and the stream holds what
/// each request changed of the person: a title is no such change. Red if an answer misses its
/// entity tag or its location, if the instant of the last change is the one of the creation, if a
/// text for a boolean is refused, or if a change nobody follows is said.
#[test]
fn an_account_is_created_read_replaced_patched_and_removed() {
    let endpoint = Endpoint::new("provisioning-account");
    let began = now_ms();
    let mut ada = json!({
        "schemas": [USER, ENTERPRISE],
        "externalId": "ext-ada",
        "userName": "Ada@people.example",
        "name": {"formatted": "Ada Byron", "familyName": "Byron", "givenName": "Ada"},
        "displayName": "Ada Byron",
        "active": true,
        "emails": [{"value": "ada@people.example", "type": "work", "primary": true}],
        "roles": [],
        "title": "",
        "meta": {"resourceType": "User"},
        ENTERPRISE: {"department": "Engines", "manager": {"value": "ben"}}
    });
    let created = endpoint.ask("POST", "/Users", &ada);
    assert_eq!(created.status, 201, "{created:?}");
    let id = id_of(&created);
    let (path, place) = (format!("/Users/{id}"), format!("{ADDRESS}/Users/{id}"));
    assert_eq!(created.header("location"), Some(place.as_str()));
    assert_eq!(created.header("etag"), Some("W/\"1\""));
    assert_eq!(
        created.header("content-type"),
        Some("application/scim+json")
    );
    let body = body_of(&created);
    assert_eq!(body["schemas"], json!([USER, ENTERPRISE]));
    let meta = &body["meta"];
    assert_eq!(meta["resourceType"], "User");
    assert_eq!(meta["location"], json!(place));
    assert_eq!(meta["version"], "W/\"1\"");
    assert_eq!(meta["created"], meta["lastModified"]);
    assert!(
        meta["created"].as_str().is_some_and(|at| at.len() == 24),
        "{meta}"
    );
    // What the client said, without the names that say nothing: an empty text and an empty list.
    let members = ada.as_object_mut().expect("an object");
    members.retain(|name, _| !matches!(name.as_str(), "schemas" | "meta" | "roles" | "title"));
    assert_eq!(shown(&created), ada);

    ada["title"] = json!("Countess");
    ada["displayName"] = json!("Ada, Countess of Lovelace");
    // The instants are said to the millisecond, so the write that changes one is a later one.
    std::thread::sleep(Duration::from_millis(5));
    let replaced = endpoint.ask("PUT", &path, &ada);
    assert_eq!(replaced.status, 200, "{replaced:?}");
    assert_eq!(replaced.header("etag"), Some("W/\"2\""));
    assert_eq!(shown(&replaced), ada);
    let later = &body_of(&replaced)["meta"];
    assert_eq!(later["created"], meta["created"]);
    assert!(
        later["lastModified"].as_str() > meta["lastModified"].as_str(),
        "{later} after {meta}"
    );
    let read = endpoint.get(&path);
    assert_eq!(
        (read.status, &read.body, read.header("etag")),
        (200, &replaced.body, replaced.header("etag"))
    );
    let unmoved = endpoint.with("GET", &path, &[("if-none-match", "W/\"2\"")], &Value::Null);
    assert_eq!((unmoved.status, unmoved.body.as_str()), (304, ""));

    let patched = endpoint.patch(
        &path,
        &json!([{"op": "Replace", "path": "active", "value": "False"}]),
    );
    assert_eq!((patched.status, patched.body.as_str()), (204, ""));
    assert_eq!(patched.header("etag"), Some("W/\"3\""));
    ada["active"] = json!(false);
    assert_eq!(shown(&endpoint.get(&path)), ada);

    let removed = endpoint.ask("DELETE", &path, &Value::Null);
    assert_eq!((removed.status, removed.body.as_str()), (204, ""));
    refused(&endpoint.get(&path), 404, None, "a removed account");
    let ended = now_ms();

    let said = endpoint.facts();
    assert_eq!(
        listed(&said),
        [
            (id.clone(), 1, person_changed(&id, "ext-ada", true)),
            (id.clone(), 3, person_changed(&id, "ext-ada", false)),
            (id.clone(), 4, person_removed(&id, "ext-ada")),
        ]
    );
    for said in &said {
        assert!((began..=ended).contains(&said.at_ms), "{said:?}");
    }
}

/// The members of a group come and go by a create, a replace, each form of a patch and the removal
/// of an account and of the group, and each request says the difference it made: what is said of
/// the group first, then the members that went and those that came, each in the order of their
/// ids. Red if a patch is said operation by operation, if a member that stays is said again, or if
/// a fact names what the reader does not hold at that point.
#[test]
fn members_come_and_go_as_the_difference_of_one_request() {
    let endpoint = Endpoint::new("provisioning-members");
    let mut people = ["ada", "ben", "cyd"].map(|name| (endpoint.person(name), name));
    people.sort();
    let [(a, a_name), (b, b_name), (c, c_name)] = people;
    let value = |ids: &[&String]| Value::Array(ids.iter().map(|id| json!({"value": id})).collect());
    let crew = |name: &str, ids: &[&String]| {
        json!({
            "schemas": [GROUP],
            "externalId": "g-1",
            "displayName": name,
            "members": value(ids)
        })
    };

    let created = endpoint.ask("POST", "/Groups", &crew("Crew", &[&b, &a]));
    assert_eq!(created.status, 201, "{created:?}");
    let g = id_of(&created);
    let path = format!("/Groups/{g}");
    let member = |id: &str| json!({"value": id, "$ref": format!("{ADDRESS}/Users/{id}")});
    assert_eq!(
        shown(&created),
        json!({"externalId": "g-1", "displayName": "Crew", "members": [member(&a), member(&b)]})
    );

    // Two go, one comes, and the name changes, in one request.
    let replaced = endpoint.ask("PUT", &path, &crew("New crew", &[&c]));
    assert_eq!(
        (replaced.status, replaced.header("etag")),
        (200, Some("W/\"2\""))
    );
    assert_eq!(shown(&replaced)["members"], json!([member(&c)]));

    // The forms of a patch, the third a net of nothing for `b`.
    let patches = [
        json!([{"op": "Add", "path": "members", "value": value(&[&b, &a])}]),
        json!([{"op": "Remove", "path": "members", "value": value(&[&c, &a])}]),
        json!([
            {"op": "remove", "path": format!("members[value eq \"{b}\"]")},
            {"op": "add", "value": {"members": value(&[&c])}},
            {"op": "add", "path": "members", "value": {"value": b}},
        ]),
        json!([
            {"op": "remove", "path": "members"},
            {"op": "replace", "path": "displayName", "value": "Rest"},
            {"op": "add", "path": "members", "value": value(&[&a, &b])},
        ]),
        json!([{"op": "replace", "path": "members", "value": value(&[&b])}]),
        json!([{"op": "add", "path": "members", "value": value(&[&c])}]),
    ];
    for (n, operations) in patches.iter().enumerate() {
        let patched = endpoint.patch(&path, operations);
        assert_eq!(patched.status, 204, "{operations}: {patched:?}");
        let version = format!("W/\"{}\"", n + 3);
        assert_eq!(
            patched.header("etag"),
            Some(version.as_str()),
            "{operations}"
        );
    }
    let read = endpoint.get(&path);
    assert_eq!(shown(&read)["members"], json!([member(&b), member(&c)]));

    // An account that goes takes its membership with it, which is a version of the group.
    let gone = endpoint.ask("DELETE", &format!("/Users/{c}"), &Value::Null);
    assert_eq!(gone.status, 204);
    let read = endpoint.get(&path);
    assert_eq!(read.header("etag"), Some("W/\"9\""));
    assert_eq!(shown(&read)["members"], json!([member(&b)]));
    assert_eq!(endpoint.ask("DELETE", &path, &Value::Null).status, 204);

    let of = |id: &str| format!("{g}/{id}");
    let (subject_a, subject_b, subject_c) = (
        format!("ext-{a_name}"),
        format!("ext-{b_name}"),
        format!("ext-{c_name}"),
    );
    let said = listed(&endpoint.facts());
    let made: BTreeSet<Fact> = said[..3].iter().map(|(_, _, fact)| fact.clone()).collect();
    assert_eq!(
        made,
        BTreeSet::from([
            person_changed(&a, &subject_a, true),
            person_changed(&b, &subject_b, true),
            person_changed(&c, &subject_c, true),
        ])
    );
    assert_eq!(
        said[3..],
        [
            (g.clone(), 1, group_changed(&g, "g-1", "Crew")),
            (of(&a), 1, member_added(&g, &a)),
            (of(&b), 1, member_added(&g, &b)),
            (g.clone(), 2, group_changed(&g, "g-1", "New crew")),
            (of(&a), 2, member_removed(&g, &a)),
            (of(&b), 2, member_removed(&g, &b)),
            (of(&c), 2, member_added(&g, &c)),
            (of(&a), 3, member_added(&g, &a)),
            (of(&b), 3, member_added(&g, &b)),
            (of(&a), 4, member_removed(&g, &a)),
            (of(&c), 4, member_removed(&g, &c)),
            (of(&c), 5, member_added(&g, &c)),
            (g.clone(), 6, group_changed(&g, "g-1", "Rest")),
            (of(&c), 6, member_removed(&g, &c)),
            (of(&a), 6, member_added(&g, &a)),
            (of(&a), 7, member_removed(&g, &a)),
            (of(&c), 8, member_added(&g, &c)),
            (of(&c), 9, member_removed(&g, &c)),
            (c.clone(), 2, person_removed(&c, &subject_c)),
            (of(&b), 10, member_removed(&g, &b)),
            (
                g.clone(),
                10,
                Fact::GroupRemoved {
                    group: g.clone(),
                    key: Some(text("g-1"))
                }
            ),
        ]
    );
}

/// An account that is made inactive, given another subject or removed is no longer the word of who
/// its person is, so every incarnation that acts for that person, of whichever open machine keeps
/// its members in the store, stands no more once the client is answered; one that acts for another
/// person, or for the same subject of another issuer, does. Red if the document leaves one of the
/// three out, says it of a change that ends nobody, or names the subject the account has now for
/// the one it had.
#[test]
fn whoever_acts_for_a_person_is_out_with_the_request_that_ends_them() {
    /// Longer than the scenario takes.
    const TERMS: Terms = Terms {
        lease_ms: 600_000,
        provisional_ms: 600_000,
        max_members: 32,
        proof_required: false,
    };
    let endpoint = Endpoint::new("persons-out");
    let store = SqliteStore::open(endpoint.scratch.store()).expect("the store the server writes");
    // A member of an open machine that acts for a person, as the server that proved them keeps one
    // in the store the endpoint writes: its incarnation.
    let join = |member: &str, issuer: &str, subject: &str| -> u64 {
        let now = wall_ms();
        let offered = store
            .offer(member, "n1", TERMS.provisional_ms, now)
            .expect("a join is answered");
        let delegation = Delegation {
            person: sce_rust_session_store::Person {
                issuer: text(issuer),
                subject: text(subject),
                proved_ms: now,
                method: text("pwd"),
            },
            until_ms: now + TERMS.lease_ms,
            sealed: Vec::new(),
            tag: None,
        };
        let confirming = Exchange {
            incarnation: offered.incarnation,
            mark: 1,
            credential: None,
            delegation: Some(&delegation),
        };
        let admitted = store
            .admit_as(member, &confirming, TERMS, now)
            .expect("an offer is judged");
        assert!(
            matches!(admitted, Admission::Confirmed { .. }),
            "{member}: {admitted:?}"
        );
        offered.incarnation
    };
    let stands = |member: &str, incarnation: u64| -> bool {
        let judged = store
            .admit(member, incarnation, 1, TERMS, wall_ms())
            .expect("an exchange is judged");
        match judged {
            Admission::Current { .. } => true,
            Admission::Fenced { current: None } => false,
            other => panic!("{member}: {other:?}"),
        }
    };

    let kept = endpoint.person("kept");
    let kept_phone = join("phone/k", ISSUER, "ext-kept");
    let elsewhere = join("phone/e", "https://login.example/other", "ext-off");

    // Made inactive: every device is out with the answer, and only then.
    let off = format!("/Users/{}", endpoint.person("off"));
    let (phone, desk) = (
        join("phone/o", ISSUER, "ext-off"),
        join("desk/o", ISSUER, "ext-off"),
    );
    let titled = json!([{"op": "replace", "path": "title", "value": "Dr"}]);
    assert_eq!(endpoint.patch(&off, &titled).status, 204);
    assert!(stands("phone/o", phone) && stands("desk/o", desk));
    let active = |to: bool| json!([{"op": "replace", "path": "active", "value": to}]);
    assert_eq!(endpoint.patch(&off, &active(false)).status, 204);
    assert!(!stands("phone/o", phone) && !stands("desk/o", desk));

    // Made active again: nobody is let in by it, and who signs in anew stands, whatever else is
    // changed of the account.
    assert_eq!(endpoint.patch(&off, &active(true)).status, 204);
    assert!(!stands("phone/o", phone));
    let anew = join("phone/o", ISSUER, "ext-off");
    let titled = json!([{"op": "replace", "path": "title", "value": "Prof"}]);
    assert_eq!(endpoint.patch(&off, &titled).status, 204);
    assert!(stands("phone/o", anew));

    // Given another subject: who the account was is out, and who it is now is not.
    let moved = format!("/Users/{}", endpoint.person("moved"));
    let (was, is) = (
        join("phone/m", ISSUER, "ext-moved"),
        join("desk/m", ISSUER, "ext-married"),
    );
    let mut renamed = account("moved");
    renamed["externalId"] = json!("ext-married");
    assert_eq!(endpoint.ask("PUT", &moved, &renamed).status, 200);
    assert!(!stands("phone/m", was) && stands("desk/m", is));

    // Removed.
    assert_eq!(endpoint.ask("DELETE", &moved, &Value::Null).status, 204);
    assert!(!stands("desk/m", is));

    // Never active: an account that is made so vouches for nobody.
    let late = join("phone/l", ISSUER, "ext-late");
    let mut inactive = account("late");
    inactive["active"] = json!(false);
    endpoint.made("/Users", &inactive);
    assert!(!stands("phone/l", late));

    assert!(stands("phone/k", kept_phone), "of the account {kept}");
    assert!(stands("phone/e", elsewhere), "a person of another issuer");
    endpoint.facts();
}

/// Each request that comes again is answered, changes nothing and says nothing, whatever a client
/// does with an answer it lost; a create that comes again is refused as the duplicate it is, and
/// tells the client to look for the account. Red if a repeat makes a version, a fact or a write.
#[test]
fn a_request_that_comes_again_changes_nothing() {
    let endpoint = Endpoint::new("provisioning-again");
    let begun = endpoint.server.await_begun(PATIENCE);
    let ada = endpoint.person("ada");
    let ben = endpoint.person("ben");
    let crew = |name: &str| json!({"externalId": "g-1", "displayName": name});
    let group = endpoint.made("/Groups", &crew("Crew"));
    let first = endpoint.server.written(PATIENCE);
    assert_eq!(
        first,
        [begun + 1, begun + 2, begun + 3],
        "one request, one write"
    );
    let last = first[2];

    let (at_ada, at_group) = (format!("/Users/{ada}"), format!("/Groups/{group}"));
    let mut replaced = account("ada");
    replaced["title"] = json!("Countess");
    let switched = patch(&json!([{"op": "replace", "value": {"active": false}}]));
    let mail = patch(&json!([
        {"op": "add", "path": "emails", "value": [{"type": "work", "value": "ada@people.example"}]}
    ]));
    let joined = patch(&json!([{"op": "add", "path": "members", "value": [{"value": ada}]}]));
    let left = patch(&json!([{"op": "remove", "path": format!("members[value eq \"{ada}\"]")}]));
    let asked: [(&str, &str, &Value, u16, u16); 9] = [
        ("PUT", &at_ada, &replaced, 200, 200),
        ("PATCH", &at_ada, &switched, 204, 204),
        ("PATCH", &at_ada, &mail, 204, 204),
        ("PUT", &at_group, &crew("New crew"), 200, 200),
        ("PATCH", &at_group, &joined, 204, 204),
        ("PATCH", &at_group, &left, 204, 204),
        ("POST", "/Users", &account("cyd"), 201, 409),
        ("DELETE", &at_ada, &Value::Null, 204, 404),
        ("DELETE", &at_group, &Value::Null, 204, 404),
    ];
    for (n, (method, path, body, first, again)) in asked.into_iter().enumerate() {
        let context = format!("{method} {path} {body}");
        let answer = endpoint.ask(method, path, body);
        assert_eq!(answer.status, first, "{context}: {answer:?}");
        for _ in 0..3 {
            let repeated = endpoint.ask(method, path, body);
            assert_eq!(repeated.status, again, "{context}: {repeated:?}");
            if again == first {
                assert_eq!(repeated.header("etag"), answer.header("etag"), "{context}");
                assert_eq!(repeated.body, answer.body, "{context}");
            }
            if again == 409 {
                refused(&repeated, 409, Some("uniqueness"), &context);
            }
        }
        let written = endpoint.server.written(PATIENCE);
        let expected = last + u64::try_from(n).expect("a short list") + 1;
        assert_eq!(written, [expected], "{context}");
    }

    let said = listed(&endpoint.facts());
    let of = format!("{group}/{ada}");
    assert_eq!(
        said[..6],
        [
            (ada.clone(), 1, person_changed(&ada, "ext-ada", true)),
            (ben.clone(), 1, person_changed(&ben, "ext-ben", true)),
            (group.clone(), 1, group_changed(&group, "g-1", "Crew")),
            (ada.clone(), 3, person_changed(&ada, "ext-ada", false)),
            (group.clone(), 2, group_changed(&group, "g-1", "New crew")),
            (of.clone(), 3, member_added(&group, &ada)),
        ]
    );
    assert_eq!(said[6], (of, 4, member_removed(&group, &ada)));
    assert_eq!(said.len(), 10, "{said:?}");
}

/// A precondition is met or the request changes nothing: a replace, a patch and a removal of
/// another version than the resource has are refused `412`, in either form of the tag, and one of
/// its version is carried out. Red if a tag is not read, or if a request that would change nothing
/// is refused for a tag that is old because it was carried out before.
#[test]
fn a_change_of_another_version_is_refused() {
    let endpoint = Endpoint::new("provisioning-preconditions");
    let id = endpoint.person("ada");
    let path = format!("/Users/{id}");
    let mut titled = account("ada");
    titled["title"] = json!("Countess");
    let patched = patch(&json!([{"op": "add", "path": "title", "value": "Lady"}]));
    let none = Value::Null;
    let changes: [(&str, &Value); 3] = [("PUT", &titled), ("PATCH", &patched), ("DELETE", &none)];

    for tag in ["W/\"7\"", "\"7\"", "\"0\", W/\"2\"", "\"one\""] {
        for (method, body) in changes {
            let answer = endpoint.with(method, &path, &[("if-match", tag)], body);
            refused(&answer, 412, None, &format!("{method} if {tag}"));
        }
    }
    assert_eq!(endpoint.get(&path).header("etag"), Some("W/\"1\""));

    for (n, (method, body)) in changes.into_iter().enumerate() {
        let tag = format!("\"0\", W/\"{}\"", n + 1);
        let answer = endpoint.with(method, &path, &[("if-match", tag.as_str())], body);
        assert!(matches!(answer.status, 200 | 204), "{method}: {answer:?}");
        // The answer was lost and the client asks the same again, with the tag it knew.
        let again = endpoint.with(method, &path, &[("if-match", tag.as_str())], body);
        let expected = if method == "DELETE" {
            404
        } else {
            answer.status
        };
        assert_eq!(again.status, expected, "{method}: {again:?}");
        assert_eq!(again.header("etag").is_some(), method != "DELETE");
    }
    let said = listed(&endpoint.facts());
    assert_eq!(
        said,
        [
            (id.clone(), 1, person_changed(&id, "ext-ada", true)),
            (id.clone(), 4, person_removed(&id, "ext-ada")),
        ]
    );
}

/// A patch does what RFC 7644 section 3.5.2 has each operation do, in the words of the clients
/// there are: a name in either case, a path with a filter, a schema's URN before a name, a value
/// without a path whose names are paths, and an attribute with parts given as a text. Red if a
/// form is refused or taken for another one.
#[test]
fn a_patch_does_what_its_operations_say() {
    let endpoint = Endpoint::new("provisioning-patch");
    let base = json!({
        "externalId": "ext-ada",
        "userName": "ada@people.example",
        "active": true,
        "displayName": "Ada",
        "name": {"givenName": "Ada", "familyName": "Byron"},
        "emails": [
            {"value": "w@x.example", "type": "work"},
            {"value": "h@x.example", "type": "home", "primary": true}
        ]
    });
    let id = endpoint.made("/Users", &base);
    let path = format!("/Users/{id}");
    let work = json!({"value": "w@x.example", "type": "work"});
    let home = json!({"value": "h@x.example", "type": "home", "primary": true});
    let gone = json!(null);

    // The operations, and what each member of the base is after them.
    let done: Vec<(Value, Value)> = vec![
        (
            json!([{"op": "replace", "value": {"displayName": "A"}}]),
            json!({"displayName": "A"}),
        ),
        (
            json!([{"op": "Replace", "value": {"DISPLAYNAME": "A", "name.givenName": "Augusta"}}]),
            json!({"displayName": "A", "name": {"givenName": "Augusta", "familyName": "Byron"}}),
        ),
        (
            json!([{"op": "replace", "path": "name", "value": {"givenName": "Augusta"}}]),
            json!({"name": {"givenName": "Augusta", "familyName": "Byron"}}),
        ),
        (
            json!([{"op": "add", "path": format!("{USER}:name.middleName"), "value": "K"}]),
            json!({"name": {"givenName": "Ada", "familyName": "Byron", "middleName": "K"}}),
        ),
        (
            json!([{"op": "remove", "path": "name"}]),
            json!({"name": gone}),
        ),
        (
            json!([{"op": "remove", "path": "displayName"}]),
            json!({"displayName": gone}),
        ),
        (
            json!([{"op": "replace", "value": {"displayName": gone}}]),
            json!({"displayName": gone}),
        ),
        (
            json!([
                {"op": "replace", "path": "displayName", "value": "A"},
                {"op": "remove", "path": "displayName"},
                {"op": "add", "path": "displayName", "value": "Z"}
            ]),
            json!({"displayName": "Z"}),
        ),
        (json!([{"op": "remove", "path": "active"}]), json!({})),
        (
            json!([{"op": "replace", "path": "emails[type eq \"work\"].value", "value": "n@x.example"}]),
            json!({"emails": [{"value": "n@x.example", "type": "work"}, home]}),
        ),
        (
            json!([{"op": "add", "path": "emails[type eq \"other\"].value", "value": "o@x.example"}]),
            json!({"emails": [work, home, {"value": "o@x.example", "type": "other"}]}),
        ),
        (
            json!([{"op": "remove", "path": "emails[type eq \"HOME\"]"}]),
            json!({"emails": [work]}),
        ),
        (
            json!([{"op": "remove", "path": "emails", "value": [{"value": "W@x.example"}]}]),
            json!({"emails": [home]}),
        ),
        (
            json!([{"op": "remove", "path": "emails[type eq \"home\"].primary"}]),
            json!({"emails": [work, {"value": "h@x.example", "type": "home"}]}),
        ),
        (
            // The last value given as the primary one is.
            json!([{"op": "add", "path": "emails", "value": [
                {"value": "o@x.example", "type": "other", "primary": true},
                {"value": "w@x.example", "type": "work"}
            ]}]),
            json!({"emails": [
                work,
                {"value": "h@x.example", "type": "home", "primary": false},
                {"value": "o@x.example", "type": "other", "primary": true}
            ]}),
        ),
        (
            json!([{"op": "replace", "path": "emails", "value": [{"value": "o@x.example"}]}]),
            json!({"emails": [{"value": "o@x.example"}]}),
        ),
        (
            json!([{"op": "add", "path": format!("{ENTERPRISE}:department"), "value": "Engines"}]),
            json!({ENTERPRISE: {"department": "Engines"}}),
        ),
        (
            json!([{"op": "add", "value": {
                format!("{ENTERPRISE}:department"): "Engines",
                ENTERPRISE: {"manager": {"value": "ben"}}
            }}]),
            json!({ENTERPRISE: {"department": "Engines", "manager": {"value": "ben"}}}),
        ),
        (
            json!([{"op": "add", "path": format!("{ENTERPRISE}:manager"), "value": "ben"}]),
            json!({ENTERPRISE: {"manager": {"value": "ben"}}}),
        ),
    ];
    for (operations, changed) in done {
        let started = endpoint.ask("PUT", &path, &base);
        assert_eq!(started.status, 200, "{operations}: {started:?}");
        assert_eq!(shown(&started), base, "{operations}");
        let patched = endpoint.patch(&path, &operations);
        assert_eq!(patched.status, 204, "{operations}: {patched:?}");
        let mut expected = base.clone();
        let members = expected.as_object_mut().expect("an object");
        for (name, value) in changed.as_object().expect("an object") {
            if value.is_null() {
                members.remove(name);
            } else {
                members.insert(name.clone(), value.clone());
            }
        }
        assert_eq!(shown(&endpoint.get(&path)), expected, "{operations}");
    }

    // What is refused, and with which `scimType`: nothing of the patch is done, the operations
    // before the one refused among them.
    let started = endpoint.ask("PUT", &path, &base);
    assert_eq!(started.status, 200);
    let version = started.header("etag").map(str::to_string);
    // An element given twice is held once, and the one after it is numbered as if it had been
    // given once: the replace is no change. Red if the repeat is held or takes a number.
    let mut twice = base.clone();
    twice["emails"] = json!([work, work, home]);
    let held = endpoint.ask("PUT", &path, &twice);
    assert_eq!(held.status, 200, "{held:?}");
    assert_eq!(held.header("etag").map(str::to_string), version);
    assert_eq!(shown(&held), base);
    let no_target =
        json!({"op": "replace", "path": "emails[type eq \"other\"].value", "value": "o"});
    let wrong: [(Value, &str); 23] = [
        (json!([]), "invalidSyntax"),
        (json!({"op": "remove", "path": "title"}), "invalidSyntax"),
        (json!(["remove"]), "invalidSyntax"),
        (
            json!([{"op": "move", "path": "title", "value": "x"}]),
            "invalidSyntax",
        ),
        (json!([{"path": "title", "value": "x"}]), "invalidSyntax"),
        (json!([{"op": "remove"}]), "noTarget"),
        (json!([no_target]), "noTarget"),
        (json!([{"op": "add", "path": "title"}]), "invalidValue"),
        (json!([{"op": "add", "value": "x"}]), "invalidValue"),
        (
            json!([{"op": "add", "path": "title", "value": 7}]),
            "invalidValue",
        ),
        (
            json!([{"op": "add", "path": "active", "value": "perhaps"}]),
            "invalidValue",
        ),
        (
            json!([{"op": "remove", "path": "emails", "value": [{"type": "work"}]}]),
            "invalidValue",
        ),
        (
            json!([{"op": "add", "path": "nickNames", "value": "x"}]),
            "invalidPath",
        ),
        (
            json!([{"op": "add", "path": "name.nick", "value": "x"}]),
            "invalidPath",
        ),
        (
            json!([{"op": "add", "path": "emails.value", "value": "x"}]),
            "invalidPath",
        ),
        (
            json!([{"op": "remove", "path": "emails[type eq work]"}]),
            "invalidPath",
        ),
        // The groups of an account are an attribute of RFC 7643 this endpoint does not keep.
        (
            json!([{"op": "add", "path": "groups", "value": "x"}]),
            "invalidPath",
        ),
        (
            json!([{"op": "add", "path": 7, "value": "x"}]),
            "invalidPath",
        ),
        (
            json!([{"op": "replace", "path": "id", "value": "x"}]),
            "mutability",
        ),
        (
            json!([{"op": "replace", "path": "meta.version", "value": "x"}]),
            "mutability",
        ),
        (
            json!([{"op": "remove", "path": format!("schemas[value eq \"{USER}\"]")}]),
            "mutability",
        ),
        (json!([{"op": "remove", "path": "userName"}]), "mutability"),
        (
            json!([
                {"op": "replace", "path": "displayName", "value": "A"},
                {"op": "remove", "path": "meta"}
            ]),
            "mutability",
        ),
    ];
    for (operations, kind) in wrong {
        let answer = endpoint.patch(&path, &operations);
        refused(&answer, 400, Some(kind), &operations.to_string());
    }
    let read = endpoint.get(&path);
    assert_eq!(read.header("etag").map(str::to_string), version);
    assert_eq!(shown(&read), base);
    assert_eq!(
        listed(&endpoint.facts()).len(),
        1,
        "one person, never changed"
    );
}

/// `query` as a request target spells its value.
fn encoded(query: &str) -> String {
    query
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                char::from(byte).to_string()
            }
            byte => format!("%{byte:02X}"),
        })
        .collect()
}

/// The members `name` of the resources a list holds, and how many the list says there are.
fn listing(answer: &Answer, name: &str) -> (Vec<String>, usize) {
    assert_eq!(answer.status, 200, "{answer:?}");
    let body = body_of(answer);
    let resources = body["Resources"].as_array().expect("a list of resources");
    assert_eq!(body["itemsPerPage"], json!(resources.len()), "{body}");
    let held = resources
        .iter()
        .map(|resource| match &resource[name] {
            Value::String(text) => text.clone(),
            other => panic!("{name} is {other}: {body}"),
        })
        .collect();
    let total = body["totalResults"].as_u64().expect("a count of resources");
    (held, usize::try_from(total).expect("a small count"))
}

/// A query names the resources whose attributes are what it says, by `eq` and `and`, an attribute
/// of several values by any of them; it is answered a page at a time, and a resource with the
/// attributes the client asks for. Red if a text is compared by its case where the attribute is
/// not, if one value of an attribute answers for two that are asked for, if a filter this server
/// does not serve finds nothing in place of a refusal, or if a page leaves out what it does not
/// hold.
#[test]
fn a_query_names_resources_by_their_attributes() {
    let endpoint = Endpoint::new("provisioning-query");
    let person = |name: &str, more: Value| {
        let mut body = account(name);
        let members = body.as_object_mut().expect("an object");
        members.extend(more.as_object().expect("an object").clone());
        endpoint.made("/Users", &body)
    };
    let ada = person(
        "ada",
        json!({"displayName": "Ada \"the\" Countess", "title": "Dr"}),
    );
    let ben = person(
        "ben",
        json!({
            "title": "dr",
            "active": false,
            "emails": [{"value": "ben@x.example", "type": "work"}, {"value": "b@y.example"}]
        }),
    );
    person("cyd", json!({ENTERPRISE: {"department": "Engines"}}));
    person("dee", json!({}));
    let group = |key: &str, name: &str, ids: &[&String]| {
        let members: Vec<Value> = ids.iter().map(|id| json!({"value": id})).collect();
        let body = json!({"externalId": key, "displayName": name, "members": members});
        endpoint.made("/Groups", &body)
    };
    let crew = group("g-1", "Crew", &[&ada, &ben]);
    group("g-2", "Rest", &[&ben]);

    let find =
        |place: &str, filter: &str| endpoint.get(&format!("{place}?filter={}", encoded(filter)));
    let of_ada = format!("id eq \"{ada}\"");
    let of_both = format!("members.value eq \"{ada}\" and members eq \"{ben}\"");
    let of_ben = format!("members eq \"{ben}\"");
    let of_the_engines = format!("{ENTERPRISE}:department eq \"engines\"");
    let found: [(&str, &str, &[&str]); 21] = [
        ("/Users", "userName eq \"ADA@people.example\"", &["ext-ada"]),
        ("/Users", "username EQ \"ada@people.example\"", &["ext-ada"]),
        ("/Users", "externalId eq \"ext-ada\"", &["ext-ada"]),
        // An external id is the client's own, and its case is a part of it.
        ("/Users", "externalId eq \"EXT-ada\"", &[]),
        ("/Users", &of_ada, &["ext-ada"]),
        ("/Users", "title eq \"DR\" and active eq true", &["ext-ada"]),
        ("/Users", "active eq false", &["ext-ben"]),
        (
            "/Users",
            "displayName eq \"ada \\\"the\\\" countess\"",
            &["ext-ada"],
        ),
        ("/Users", "emails eq \"b@y.example\"", &["ext-ben"]),
        ("/Users", "emails.type eq \"work\"", &["ext-ben"]),
        // Two values of one attribute, and one value asked for twice.
        (
            "/Users",
            "emails eq \"B@y.example\" and emails eq \"ben@x.example\"",
            &["ext-ben"],
        ),
        (
            "/Users",
            "emails eq \"b@y.example\" and emails eq \"nobody\"",
            &[],
        ),
        (
            "/Users",
            "emails eq \"b@y.example\" and emails eq \"B@Y.example\"",
            &["ext-ben"],
        ),
        ("/Users", &of_the_engines, &["ext-cyd"]),
        ("/Users", "userName eq \"nobody\"", &[]),
        ("/Users", "id eq \"nobody\"", &[]),
        (
            "/Users",
            "userName eq \"ada@people.example\" and active eq false",
            &[],
        ),
        ("/Groups", "displayName eq \"crew\"", &["g-1"]),
        ("/Groups", &of_both, &["g-1"]),
        ("/Groups", "members eq \"nobody\"", &[]),
        ("/Groups", "externalId eq \"g-2\"", &["g-2"]),
    ];
    for (place, filter, expected) in found {
        let (held, total) = listing(&find(place, filter), "externalId");
        assert_eq!(held, expected, "{filter}");
        assert_eq!(total, held.len(), "{filter}");
    }
    let (held, _) = listing(&find("/Groups", &of_ben), "externalId");
    assert_eq!(
        BTreeSet::from_iter(held),
        BTreeSet::from([text("g-1"), text("g-2")])
    );

    for filter in [
        "",
        "userName sw \"a\"",
        "userName pr",
        "userName eq \"a\" or userName eq \"b\"",
        "not (userName eq \"a\")",
        "(userName eq \"a\")",
        "userName eq ada",
        "userName eq true",
        "userName eq \"a",
        "userName eq \"\\q\"",
        "userName",
        "nobody eq \"a\"",
        "meta.version eq \"a\"",
        "emails[type eq \"work\"] eq \"a\"",
    ] {
        refused(&find("/Users", filter), 400, Some("invalidFilter"), filter);
    }

    // The pages of every account, in one order.
    let every = |query: &str| endpoint.get(&format!("/Users{query}"));
    let (first, total) = listing(&every(""), "externalId");
    let (then, _) = listing(&every(&format!("?startIndex={}", PAGE + 1)), "externalId");
    assert_eq!((first.len(), then.len(), total), (PAGE, 1, 4));
    let whole: Vec<String> = first.iter().chain(&then).cloned().collect();
    assert_eq!(BTreeSet::from_iter(&whole).len(), 4, "{whole:?}");
    for (query, expected, start) in [
        ("?startIndex=0", &whole[..3], 1),
        ("?startIndex=-5&count=1", &whole[..1], 1),
        ("?startIndex=2&count=2", &whole[1..3], 2),
        ("?startIndex=9", &whole[..0], 9),
        ("?count=0", &whole[..0], 1),
        ("?count=-1", &whole[..0], 1),
        // A parameter the protocol does not have says nothing.
        ("?sortWith=userName&count=2", &whole[..2], 1),
    ] {
        let answer = every(query);
        let (held, total) = listing(&answer, "externalId");
        assert_eq!((held.as_slice(), total), (expected, 4), "{query}");
        assert_eq!(body_of(&answer)["startIndex"], json!(start), "{query}");
    }
    for query in ["?count=two", "?startIndex=1.5"] {
        refused(&every(query), 400, Some("invalidValue"), query);
    }

    // What of a resource is shown. Its schemas and its id always are.
    let of = |place: &str, query: &str| {
        let mut body = body_of(&endpoint.get(&format!("{place}{query}")));
        let members = body.as_object_mut().expect("an object");
        assert!(members.remove("schemas").is_some() && members.remove("id").is_some());
        let mut names: Vec<String> = members.keys().cloned().collect();
        names.sort();
        names
    };
    let (at_ben, at_crew) = (format!("/Users/{ben}"), format!("/Groups/{crew}"));
    let asked: [(&str, &str, &[&str]); 5] = [
        (
            &at_ben,
            "?attributes=userName,TITLE,nobody",
            &["title", "userName"],
        ),
        (&at_ben, "?attributes=emails.type,meta", &["emails", "meta"]),
        (
            &at_ben,
            "?excludedAttributes=emails,active,externalId",
            &["meta", "title", "userName"],
        ),
        (
            &at_crew,
            "?excludedAttributes=members",
            &["displayName", "externalId", "meta"],
        ),
        (&at_crew, "?attributes=members.value", &["members"]),
    ];
    for (place, query, expected) in asked {
        assert_eq!(of(place, query), expected, "{query}");
    }
    let types = body_of(&endpoint.get(&format!("{at_ben}?attributes=emails.type")));
    assert_eq!(types["emails"], json!([{"type": "work"}]));
    let both = endpoint.get(&format!(
        "{at_ben}?attributes=title&excludedAttributes=emails"
    ));
    refused(&both, 400, Some("invalidValue"), "both lists of attributes");

    // A patch is answered with the resource when the client says what of it.
    let patched = endpoint.patch(
        &format!("{at_ben}?attributes=title"),
        &json!([{"op": "replace", "path": "title", "value": "Prof"}]),
    );
    assert_eq!(patched.status, 200, "{patched:?}");
    assert_eq!(shown(&patched), json!({"title": "Prof"}));
    endpoint.facts();
}

/// The endpoint says what it is where RFC 7644 section 4 has a client look: its configuration, its
/// types of resource and its schemas, each at the address it names itself by, and what it does not
/// serve is `501`. Red if a schema leaves out an attribute the endpoint keeps, or if a client is
/// told of an operation it is then refused.
#[test]
fn the_endpoint_describes_itself() {
    let endpoint = Endpoint::new("provisioning-describe");
    let config = body_of(&endpoint.get("/ServiceProviderConfig"));
    assert_eq!(config["patch"]["supported"], json!(true));
    assert_eq!(config["etag"]["supported"], json!(true));
    assert_eq!(
        config["filter"],
        json!({"supported": true, "maxResults": PAGE})
    );
    for name in ["bulk", "sort", "changePassword"] {
        assert_eq!(config[name]["supported"], json!(false), "{name}");
    }
    let schemes = config["authenticationSchemes"].as_array();
    assert_eq!(schemes.map(Vec::len), Some(1), "{config}");
    assert_eq!(
        config["authenticationSchemes"][0]["type"],
        "oauthbearertoken"
    );

    for (place, names) in [
        ("/ResourceTypes", vec!["User", "Group"]),
        ("/Schemas", vec![USER, ENTERPRISE, GROUP]),
    ] {
        let (held, total) = listing(&endpoint.get(place), "id");
        assert_eq!(held, names, "{place}");
        assert_eq!(total, held.len(), "{place}");
        let every = body_of(&endpoint.get(place));
        for (n, name) in names.iter().enumerate() {
            let one = body_of(&endpoint.get(&format!("{place}/{name}")));
            assert_eq!(one, every["Resources"][n], "{place}/{name}");
            let location = format!("{ADDRESS}{place}/{name}");
            assert_eq!(one["meta"]["location"], json!(location));
        }
        refused(&endpoint.get(&format!("{place}/Nobody")), 404, None, place);
    }
    let user = body_of(&endpoint.get("/ResourceTypes/User"));
    assert_eq!(user["endpoint"], "/Users");
    assert_eq!(user["schema"], USER);
    assert_eq!(
        user["schemaExtensions"],
        json!([{"schema": ENTERPRISE, "required": false}])
    );

    // The attributes a client may write are the ones the schema names: each part of a name.
    let schema = body_of(&endpoint.get(&format!("/Schemas/{USER}")));
    let attributes = schema["attributes"].as_array().expect("its attributes");
    let named = |name: &str| {
        attributes
            .iter()
            .find(|attribute| attribute["name"] == name)
            .unwrap_or_else(|| panic!("{name} in {schema}"))
    };
    assert_eq!(named("userName")["required"], json!(true));
    assert_eq!(named("userName")["uniqueness"], "server");
    assert_eq!(named("userName")["caseExact"], json!(false));
    assert_eq!(named("active")["type"], "boolean");
    assert_eq!(named("emails")["multiValued"], json!(true));
    let parts: BTreeSet<&str> = named("name")["subAttributes"]
        .as_array()
        .expect("its parts")
        .iter()
        .filter_map(|part| part["name"].as_str())
        .collect();
    assert_eq!(
        parts,
        BTreeSet::from([
            "formatted",
            "familyName",
            "givenName",
            "middleName",
            "honorificPrefix",
            "honorificSuffix"
        ])
    );

    let query = json!({"schemas": ["urn:ietf:params:scim:api:messages:2.0:SearchRequest"]});
    let none = Value::Null;
    for (method, path, body) in [
        ("POST", "/Bulk", &query),
        ("GET", "/Me", &none),
        ("POST", "/.search", &query),
        ("POST", "/Users/.search", &query),
        ("DELETE", "/Users", &none),
        ("POST", "/Users/1", &query),
        ("PUT", "/ServiceProviderConfig", &query),
    ] {
        let answer = endpoint.ask(method, path, body);
        refused(&answer, 501, None, &format!("{method} {path}"));
    }
    for path in ["/users", "/Users/nobody", "/Users/a/b", "/Nobody"] {
        refused(&endpoint.get(path), 404, None, path);
    }
    assert!(endpoint.facts().is_empty());
}

/// A body the endpoint cannot take is refused by what is wrong with it, a resource without what its
/// schema requires or of the person of another one is not made, and nothing is kept of either. Red
/// if one of these is a server's failure, or if a refused request leaves its name taken.
#[test]
fn a_resource_that_cannot_be_is_refused() {
    let endpoint = Endpoint::new("provisioning-refused");
    let post = |media: &str, body: &str| {
        endpoint
            .api
            .ask(
                &format!("POST {PATH}/Users"),
                &[("content-type", media)],
                body,
            )
            .unwrap_or_else(|error| panic!("{body}: {error}"))
    };
    let ada = account("ada").to_string();
    for (media, body, status, kind) in [
        ("text/plain", ada.as_str(), 415, None),
        (
            "application/scim+json",
            "{\"userName\": ",
            400,
            Some("invalidSyntax"),
        ),
        ("application/scim+json", "[]", 400, Some("invalidSyntax")),
        ("application/scim+json", "{}", 400, Some("invalidValue")),
        (
            "application/json",
            "{\"userName\": 7}",
            400,
            Some("invalidValue"),
        ),
        (
            "application/json",
            "{\"userName\": \"\"}",
            400,
            Some("invalidValue"),
        ),
    ] {
        refused(&post(media, body), status, kind, body);
    }
    let nobody = endpoint.ask("POST", "/Users", &Value::Null);
    refused(&nobody, 400, Some("invalidSyntax"), "no body");

    let created = post("application/scim+json; charset=utf-8", &ada);
    assert_eq!(created.status, 201, "{created:?}");
    let id = id_of(&created);
    // The same userName in another case, and the same person under another userName.
    let mut named = account("bea");
    named["userName"] = json!("ADA@people.example");
    let mut twice = account("bea");
    twice["externalId"] = json!("ext-ada");
    for body in [&named, &twice] {
        let answer = endpoint.ask("POST", "/Users", body);
        refused(&answer, 409, Some("uniqueness"), &body.to_string());
    }
    // Nothing of the two was kept. An account without what names its person is one of nobody, and
    // two of them are not one person.
    let bea = endpoint.person("bea");
    for name in ["cyd", "dee"] {
        let mut body = account(name);
        let members = body.as_object_mut().expect("an object");
        members.remove("externalId");
        endpoint.made("/Users", &body);
    }
    let taken = endpoint.patch(
        &format!("/Users/{bea}"),
        &json!([{"op": "replace", "path": "externalId", "value": "ext-ada"}]),
    );
    refused(
        &taken,
        409,
        Some("uniqueness"),
        "the person of another account",
    );

    let group = |members: Value| {
        let body = json!({"externalId": "g-1", "displayName": "Crew", "members": members});
        endpoint.ask("POST", "/Groups", &body)
    };
    let long = bea.repeat(2);
    for members in [
        json!([{"value": "nobody"}]),
        json!([{"value": id}, {"value": long}]),
    ] {
        let context = format!("{members}");
        refused(&group(members), 400, Some("invalidValue"), &context);
    }
    let unnamed = endpoint.ask("POST", "/Groups", &json!({"externalId": "g-1"}));
    refused(
        &unnamed,
        400,
        Some("invalidValue"),
        "a group without a name",
    );
    assert_eq!(group(json!([{"value": id}])).status, 201);
    let again = group(json!([]));
    refused(&again, 409, Some("uniqueness"), "the key of another group");

    let said = endpoint.facts();
    let without = said
        .iter()
        .filter(|said| matches!(said.fact, Fact::PersonChanged { subject: None, .. }))
        .count();
    assert_eq!((without, said.len()), (2, 6), "{said:?}");
}

/// Each bound of the build refuses the request that would pass it with `507`, names itself, and
/// changes nothing; what fits is still taken, and what goes makes room. Red if anything is dropped
/// without a word, or if a request that is refused left a part of itself.
#[test]
fn a_bound_that_is_reached_refuses_and_changes_nothing() {
    let endpoint = Endpoint::new("provisioning-bounds");
    let full = |answer: &Answer, bound: &str| {
        refused(answer, 507, None, bound);
        let body = body_of(answer);
        let detail = body["detail"].as_str().unwrap_or_default();
        assert!(detail.contains(bound), "{detail} names {bound}");
    };
    let people: Vec<String> = (0..ACCOUNTS)
        .map(|n| endpoint.person(&format!("p{n}")))
        .collect();
    let past = endpoint.ask("POST", "/Users", &account("past"));
    full(&past, "scim_accounts");

    // More values than one resource may have, in one request.
    let mails: Vec<Value> = (0..40)
        .map(|n| json!({"value": format!("m{n}@x.example"), "type": "other"}))
        .collect();
    let mut many = account("p0");
    many["emails"] = json!(mails);
    let at_first = format!("/Users/{}", people[0]);
    full(&endpoint.ask("PUT", &at_first, &many), "scim_values");
    assert_eq!(endpoint.get(&at_first).header("etag"), Some("W/\"1\""));

    let members =
        |ids: &[String]| -> Vec<Value> { ids.iter().map(|id| json!({"value": id})).collect() };
    let post = |n: usize, ids: &[String]| {
        let body = json!({
            "externalId": format!("g-{n}"),
            "displayName": format!("Crew {n}"),
            "members": members(ids)
        });
        endpoint.ask("POST", "/Groups", &body)
    };
    full(&post(0, &people[..=GROUP_MEMBERS]), "scim_group_members");
    let first = post(0, &people[..GROUP_MEMBERS]);
    assert_eq!(first.status, 201, "{first:?}");
    let left = MEMBERSHIPS - GROUP_MEMBERS;
    full(&post(1, &people[..=left]), "scim_memberships");
    assert_eq!(post(1, &people[..left]).status, 201);
    for n in 2..GROUPS {
        assert_eq!(post(n, &[]).status, 201);
    }
    full(&post(GROUPS, &[]), "scim_groups");

    // One more member of a full group, and one in place of another.
    let at_group = format!("/Groups/{}", id_of(&first));
    let join = json!({"op": "add", "path": "members", "value": members(&people[7..])});
    full(
        &endpoint.patch(&at_group, &json!([join])),
        "scim_group_members",
    );
    let leave = json!({"op": "remove", "path": format!("members[value eq \"{}\"]", people[0])});
    assert_eq!(endpoint.patch(&at_group, &json!([leave, join])).status, 204);

    // An account that goes makes room for another, and its name is free.
    let last = format!("/Users/{}", people[6]);
    assert_eq!(endpoint.ask("DELETE", &last, &Value::Null).status, 204);
    endpoint.person("p6");
    let past = endpoint.ask("POST", "/Users", &account("past"));
    full(&past, "scim_accounts");

    let held = directory_after(&endpoint.facts());
    assert_eq!(
        (held.people.len(), held.groups.len(), held.members.len()),
        (ACCOUNTS, GROUPS, MEMBERSHIPS)
    );
}

/// How many times the campaign kills its server, unless the environment says otherwise: at each
/// stage of a session's work three times.
const KILLS: u64 = 15;

/// How many accounts and groups the campaign has at once at most, each at its own place: as many as
/// a server takes with every account in every group, so that no request of it meets a bound.
const PEOPLE: usize = 4;
const CREWS: usize = 2;
const _: () = assert!(PEOPLE * CREWS <= MEMBERSHIPS && PEOPLE <= GROUP_MEMBERS);

/// How many requests the last server takes, after those the killed ones took.
const LAST: usize = 30;

/// An account as the client means it to be. What is counted is the versions it had.
#[derive(Debug, Clone, PartialEq)]
struct Person {
    id: String,
    version: u64,
    active: bool,
    title: u64,
}

/// A group as the client means it to be, its members by their places.
#[derive(Debug, Clone, PartialEq)]
struct Crew {
    id: String,
    version: u64,
    name: u64,
    members: BTreeSet<usize>,
}

/// All the client means the endpoint to hold.
#[derive(Debug, Clone, Default, PartialEq)]
struct Meant {
    people: BTreeMap<usize, Person>,
    crews: BTreeMap<usize, Crew>,
}

/// One request of the campaign.
#[derive(Debug, Clone)]
enum Step {
    Join(usize),
    Retitle(usize, u64),
    Switch(usize, bool),
    Dismiss(usize),
    Form(usize, u64, BTreeSet<usize>),
    /// A replace, of the name and the members at once.
    Reform(usize, u64, BTreeSet<usize>),
    /// A patch, of who comes and who goes.
    Exchange(usize, BTreeSet<usize>, BTreeSet<usize>),
    Disband(usize),
}

impl Meant {
    /// Some of the people there are.
    fn some_people(&self, draw: &mut Draw) -> BTreeSet<usize> {
        let some = self.people.keys().filter(|_| draw.chance(50));
        some.copied().collect()
    }

    /// A request that is possible now. It may ask for what is so already.
    fn step(&self, draw: &mut Draw) -> Step {
        if draw.chance(50) {
            let place = usize::try_from(draw.below(PEOPLE as u64)).unwrap_or(0);
            match (self.people.contains_key(&place), draw.below(5)) {
                (false, _) => Step::Join(place),
                (true, 0) => Step::Dismiss(place),
                (true, 1 | 2) => Step::Switch(place, draw.chance(50)),
                (true, _) => Step::Retitle(place, draw.below(3)),
            }
        } else {
            let place = usize::try_from(draw.below(CREWS as u64)).unwrap_or(0);
            let (name, some) = (draw.below(3), self.some_people(draw));
            match (self.crews.contains_key(&place), draw.below(6)) {
                (false, _) => Step::Form(place, name, some),
                (true, 0) => Step::Disband(place),
                (true, 1 | 2) => Step::Reform(place, name, some),
                (true, _) => {
                    let gone = &self.some_people(draw) - &some;
                    Step::Exchange(place, some, gone)
                }
            }
        }
    }

    fn values(&self, places: &BTreeSet<usize>) -> Value {
        let ids = places.iter().map(|place| &self.people[place].id);
        Value::Array(ids.map(|id| json!({"value": id})).collect())
    }

    fn crew_body(&self, place: usize, name: u64, members: &BTreeSet<usize>) -> Value {
        json!({
            "externalId": format!("g-{place}"),
            "displayName": format!("Crew {name}"),
            "members": self.values(members)
        })
    }

    /// What `step` asks: the method, the path, the body, and the answer to it, and to it when it
    /// was carried out before.
    fn request(&self, step: &Step) -> (&'static str, String, Value, u16, u16) {
        let person = |place: &usize| format!("/Users/{}", self.people[place].id);
        let crew = |place: &usize| format!("/Groups/{}", self.crews[place].id);
        match step {
            Step::Join(place) => {
                let body = account(&format!("p{place}"));
                ("POST", text("/Users"), body, 201, 409)
            }
            Step::Retitle(place, title) => {
                let mut body = account(&format!("p{place}"));
                body["active"] = json!(self.people[place].active);
                body["title"] = json!(format!("t{title}"));
                ("PUT", person(place), body, 200, 200)
            }
            Step::Switch(place, active) => {
                let value = json!(if *active { "True" } else { "False" });
                let body = patch(&json!([{"op": "Replace", "path": "active", "value": value}]));
                ("PATCH", person(place), body, 204, 204)
            }
            Step::Dismiss(place) => ("DELETE", person(place), Value::Null, 204, 404),
            Step::Form(place, name, members) => {
                let body = self.crew_body(*place, *name, members);
                ("POST", text("/Groups"), body, 201, 409)
            }
            Step::Reform(place, name, members) => {
                let body = self.crew_body(*place, *name, members);
                ("PUT", crew(place), body, 200, 200)
            }
            Step::Exchange(place, come, go) => {
                let body = patch(&json!([
                    {"op": "Remove", "path": "members", "value": self.values(go)},
                    {"op": "Add", "path": "members", "value": self.values(come)}
                ]));
                ("PATCH", crew(place), body, 204, 204)
            }
            Step::Disband(place) => ("DELETE", crew(place), Value::Null, 204, 404),
        }
    }

    /// What is after `step`; `id` is the one the endpoint gave what the step made.
    fn after(&self, step: &Step, id: &str) -> Meant {
        let mut next = self.clone();
        let reformed = |crew: &Crew, name: u64, members: BTreeSet<usize>| {
            let same = crew.name == name && crew.members == members;
            Crew {
                id: crew.id.clone(),
                version: crew.version + u64::from(!same),
                name,
                members,
            }
        };
        match step {
            Step::Join(place) => {
                let person = Person {
                    id: text(id),
                    version: 1,
                    active: true,
                    title: 0,
                };
                next.people.insert(*place, person);
            }
            Step::Retitle(place, title) => {
                // The title `0` is one no account has until it is given: an account that was made
                // has none, which the first replace changes.
                let person = next.people.get_mut(place).expect("a person");
                let title = title + 1;
                person.version += u64::from(person.title != title);
                person.title = title;
            }
            Step::Switch(place, active) => {
                let person = next.people.get_mut(place).expect("a person");
                person.version += u64::from(person.active != *active);
                person.active = *active;
            }
            Step::Dismiss(place) => {
                next.people.remove(place);
                for crew in next.crews.values_mut() {
                    crew.version += u64::from(crew.members.remove(place));
                }
            }
            Step::Form(place, name, members) => {
                let crew = Crew {
                    id: text(id),
                    version: 1,
                    name: *name,
                    members: members.clone(),
                };
                next.crews.insert(*place, crew);
            }
            Step::Reform(place, name, members) => {
                let crew = reformed(&self.crews[place], *name, members.clone());
                next.crews.insert(*place, crew);
            }
            Step::Exchange(place, come, go) => {
                let crew = &self.crews[place];
                let members = &(&crew.members - go) | come;
                let crew = reformed(crew, crew.name, members);
                next.crews.insert(*place, crew);
            }
            Step::Disband(place) => {
                next.crews.remove(place);
            }
        }
        next
    }

    /// The members of every group, as `(group, account)`.
    fn members(&self) -> BTreeSet<(String, String)> {
        let of = |crew: &Crew| -> Vec<(String, String)> {
            let ids = crew.members.iter().map(|place| &self.people[place].id);
            ids.map(|id| (crew.id.clone(), id.clone())).collect()
        };
        self.crews.values().flat_map(of).collect()
    }

    /// What a reader of the stream is to hold.
    fn directory(&self) -> Directory {
        let subject = |place: &usize| Some(format!("ext-p{place}"));
        let key = |place: &usize| Some(format!("g-{place}"));
        Directory {
            people: (self.people.iter())
                .map(|(place, person)| (person.id.clone(), (subject(place), person.active)))
                .collect(),
            groups: (self.crews.iter())
                .map(|(place, crew)| (crew.id.clone(), (key(place), format!("Crew {}", crew.name))))
                .collect(),
            members: self.members(),
        }
    }
}

/// The facts that say how `after` differs from `before`, one request apart, in the order they are
/// said in: what a group is, who left, what is no more, what a person is, who came.
fn facts_between(before: &Meant, after: &Meant) -> Vec<Fact> {
    let (held, now) = (before.directory(), after.directory());
    let mut facts = Vec::new();
    for (group, (key, name)) in &now.groups {
        if held.groups.get(group) != Some(&(key.clone(), name.clone())) {
            facts.push(Fact::GroupChanged {
                group: group.clone(),
                key: key.clone(),
                name: name.clone(),
            });
        }
    }
    facts.extend(
        (&held.members - &now.members)
            .iter()
            .map(|(g, a)| member_removed(g, a)),
    );
    for (account, (subject, _)) in &held.people {
        if !now.people.contains_key(account) {
            facts.push(Fact::PersonRemoved {
                account: account.clone(),
                subject: subject.clone(),
            });
        }
    }
    for (group, (key, _)) in &held.groups {
        if !now.groups.contains_key(group) {
            facts.push(Fact::GroupRemoved {
                group: group.clone(),
                key: key.clone(),
            });
        }
    }
    for (account, (subject, active)) in &now.people {
        if held.people.get(account) != Some(&(subject.clone(), *active)) {
            facts.push(Fact::PersonChanged {
                account: account.clone(),
                subject: subject.clone(),
                active: *active,
            });
        }
    }
    facts.extend(
        (&now.members - &held.members)
            .iter()
            .map(|(g, a)| member_added(g, a)),
    );
    facts
}

/// Look for the id of the resource `step` made, which its lost answer told: a client that asks
/// again is told that there is one, and finds it by the name it gave it.
fn id_found(api: &Api, step: &Step) -> std::io::Result<String> {
    let query = match step {
        Step::Join(place) => format!("/Users?filter=userName%20eq%20%22p{place}@people.example%22"),
        Step::Form(place, ..) => format!("/Groups?filter=externalId%20eq%20%22g-{place}%22"),
        step => panic!("{step:?} makes nothing"),
    };
    let (ids, _) = listing(&ask(api, "GET", &query, &[], &Value::Null)?, "id");
    assert_eq!(ids.len(), 1, "{query}: {ids:?}");
    Ok(ids[0].clone())
}

/// The client of the campaign: what it means the endpoint to hold, the facts that says, and the
/// request it has no answer to yet.
#[derive(Default)]
struct Campaign {
    meant: Meant,
    said: Vec<Fact>,
    asked: Option<Step>,
    /// Whether the request was sent before, so that it may have been carried out.
    unsure: bool,
}

impl Campaign {
    /// Ask the request that is not answered yet, or the next one drawn; what it is answered is what
    /// the endpoint holds.
    fn go_on(&mut self, api: &Api, draw: &mut Draw, context: &str) -> std::io::Result<()> {
        let step = match self.asked.take() {
            Some(step) => step,
            None => {
                self.unsure = false;
                self.meant.step(draw)
            }
        };
        self.asked = Some(step.clone());
        let (method, path, body, first, again) = self.meant.request(&step);
        let context = format!("{method} {path} {body}; {context}");
        let unsure = std::mem::replace(&mut self.unsure, true);
        let answer = ask(api, method, &path, &[], &body)?;
        assert!(
            answer.status == first || (unsure && answer.status == again),
            "{answer:?} to {context}"
        );
        let id = match answer.status {
            201 => id_of(&answer),
            409 => id_found(api, &step)?,
            _ => String::new(),
        };
        let after = self.meant.after(&step, &id);
        let version = match &step {
            Step::Join(place)
            | Step::Retitle(place, _)
            | Step::Switch(place, _)
            | Step::Dismiss(place) => after.people.get(place).map(|person| person.version),
            Step::Form(place, ..)
            | Step::Reform(place, ..)
            | Step::Exchange(place, ..)
            | Step::Disband(place) => after.crews.get(place).map(|crew| crew.version),
        };
        let tag = version
            .filter(|_| answer.status < 300)
            .map(|version| format!("W/\"{version}\""));
        assert_eq!(
            answer.header("etag"),
            tag.as_deref(),
            "{answer:?} to {context}"
        );
        self.said.extend(facts_between(&self.meant, &after));
        self.meant = after;
        self.asked = None;
        Ok(())
    }

    /// Assert that the store of `scratch` holds the facts of every request that was answered, and
    /// after them those of the one that was not, or none of them.
    fn hold(&self, scratch: &Scratch, context: &str) {
        let kept: Vec<Fact> = facts_in(scratch)
            .into_iter()
            .map(|said| said.fact)
            .collect();
        let answered = kept.get(..self.said.len()).unwrap_or(&kept);
        assert_eq!(answered, self.said, "{context}");
        let more = &kept[answered.len()..];
        let unanswered = self.asked.as_ref().map_or_else(Vec::new, |step| {
            // The id of what a request made is the one thing its client does not know.
            let id = more.iter().find_map(|fact| match fact {
                Fact::GroupChanged { group, .. } => Some(group.as_str()),
                Fact::PersonChanged { account, .. } => Some(account.as_str()),
                _ => None,
            });
            let after = self.meant.after(step, id.unwrap_or_default());
            facts_between(&self.meant, &after)
        });
        assert!(
            more.is_empty() || more == unanswered,
            "{more:?} was said of {:?}; {context}",
            self.asked
        );
    }
}

/// A server killed at every stage of a session's work while its client makes, changes and removes
/// accounts and groups: what the client was answered is in the stream and is what the next server
/// holds, a request whose answer was lost was carried out whole or not at all and is safe to ask
/// again, and the stream says each difference once, in an order it can be followed in from its
/// beginning to any point. Red if the facts of one request are more than one write, if an answer
/// leaves before the write is durable, or if the facts are the operations and not the difference.
#[test]
fn what_a_client_was_answered_is_what_the_stream_and_the_next_server_hold() {
    let name = "what_a_client_was_answered_is_what_the_stream_and_the_next_server_hold";
    let seed = seed_for(name);
    let mut draw = Draw::new(seed);
    let scratch = Scratch::new("provisioning-killed");
    let options = options(&scratch);
    let kills = count_from(KILLS_VARIABLE, KILLS);
    let mut campaign = Campaign::default();
    let mut reached: Vec<Halt> = Vec::new();
    for life in 0..kills {
        let stage = TRANSPORT[usize::try_from(life).unwrap_or(0) % TRANSPORT.len()];
        let halt = Halt {
            stage,
            // The one session is loaded once in the life of a server.
            at: match stage {
                Stage::Load => 1,
                _ => draw.between(1, 9),
            },
        };
        let context = format!("life {life}, halted at {halt}, seed {seed}");
        let server = ServerProcess::start(&ServerOptions {
            halt: Some(halt),
            ..options.clone()
        })
        .unwrap_or_else(|error| panic!("{error}; {context}"));
        let api = client_of(&server, HALTED);
        let deadline = Instant::now() + PATIENCE;
        let halted = loop {
            assert!(Instant::now() < deadline, "no halt in time; {context}");
            if campaign.go_on(&api, &mut draw, &context).is_err() {
                if let Some(halt) = server.halted() {
                    break halt;
                }
            }
        };
        reached.push(halted);
        server.kill();
        campaign.hold(&scratch, &context);
    }
    for stage in TRANSPORT.iter().take(usize::try_from(kills).unwrap_or(0)) {
        assert!(
            reached.iter().any(|halt| halt.stage == *stage),
            "no server was killed at {}: {reached:?}; seed {seed}",
            stage.name()
        );
    }

    let server = ServerProcess::start(&options).expect("the last server");
    let api = client_of(&server, EXCHANGE);
    let endpoint = Endpoint {
        scratch,
        server,
        api,
    };
    let context = format!("the last server, seed {seed}");
    for _ in 0..LAST {
        campaign
            .go_on(&endpoint.api, &mut draw, &context)
            .unwrap_or_else(|error| panic!("{error}; {context}"));
    }
    let meant = campaign.meant.clone();
    for (place, person) in &meant.people {
        let read = endpoint.get(&format!("/Users/{}", person.id));
        let mut expected = account(&format!("p{place}"));
        let members = expected.as_object_mut().expect("an object");
        members.remove("schemas");
        members.insert(text("active"), json!(person.active));
        if person.title > 0 {
            members.insert(text("title"), json!(format!("t{}", person.title - 1)));
        }
        assert_eq!(shown(&read), expected, "{context}");
    }
    for crew in meant.crews.values() {
        let read = shown(&endpoint.get(&format!("/Groups/{}", crew.id)));
        let members: BTreeSet<String> = (read["members"].as_array().into_iter().flatten())
            .filter_map(|member| member["value"].as_str().map(str::to_string))
            .collect();
        let expected: BTreeSet<String> = crew
            .members
            .iter()
            .map(|place| meant.people[place].id.clone())
            .collect();
        assert_eq!(members, expected, "{context}");
    }
    let said = endpoint.facts();
    let facts: Vec<Fact> = said.iter().map(|said| said.fact.clone()).collect();
    assert_eq!(facts, campaign.said, "{context}");
    assert_eq!(directory_after(&said), meant.directory(), "{context}");
}
