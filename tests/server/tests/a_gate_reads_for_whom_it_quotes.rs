// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A server behind a gate answers it, for each principal it quotes, the page of the rows that one
//! may read (docs/adr/0194, the amendment of 2026-12-27, A1, A2 and A5;
//! tests/server/deployments/gated).
//!
//! The gate and the machine beside it are the scenario: each joins with a key of its own and signs
//! what it sends. The gate says what the catalog holds, the table A5 works out: an asset in each of
//! the environments 0 (global), 1 (shared) and 2 (isolated), the one of 1 of the product 5, and a
//! second asset of 0 that everyone may read.
//!
//! What the pool does of a read that waits, and of a quote no read asks with, is held where it is
//! built (`sce_rust_mesh::pool`).

use std::net::SocketAddr;
use std::time::{Duration, Instant};

use sce_rust_crypto::secret_file;
use sce_rust_mesh::generated::rpc_status::RpcStatus;
use sce_rust_mesh::https::RequestMethod;
use sce_server_suite::process::{Program, ServerOptions, ServerProcess};
use sce_server_suite::scratch::Scratch;
use sce_server_suite::sealed;
use sce_server_suite::signing::{SignedInstance, Under};
use sce_server_suite::wire::{self, Ids, Seen, Speaker};
use serde_json::{json, Value};

const SERVER: Program = sce_server_suite::program!(gated);

const LIST: &str = "service.request.list.assets";

/// The issuers of the deployment, each of the kind its principals are of.
const USER: &str = "https://id.example";
const LICENSE: &str = "urn:gate:license";
const PRODUCT: &str = "urn:gate:product";
const STAFF: &str = "urn:gate:staff";

/// How long the server may take to serve, and to answer.
const PATIENCE: Duration = Duration::from_secs(60);

/// An instance of an open machine that has joined.
struct Joined {
    instance: SignedInstance,
    under: Under,
    ids: Ids,
}

impl Joined {
    /// The one instance of `machine`, joined at the server `server` with the key of the seed `key`.
    fn new(server: SocketAddr, machine: &'static str, key: u8) -> Joined {
        let speaker = Speaker {
            machine,
            instance: Some("g1"),
        };
        let mut instance = SignedInstance::new(server, speaker, &[key; 32]);
        let answer = instance.send(&[], &[]);
        let (_, under) = instance.offered(&answer);
        Joined {
            instance,
            under,
            ids: Ids::of(speaker, u64::from(key)),
        }
    }

    /// Say `event` with `data`.
    fn say(&mut self, event: &str, data: &Value) {
        let said = wire::said(&mut self.ids, event, &data.to_string());
        let answer = self.instance.send(&said, &self.under);
        assert_eq!(answer.status, 200, "{event} {data}");
        self.instance.read(&answer);
    }

    /// The request for a page with `data`, asked for `whom`: a subject, and the issuer that
    /// vouches for it or none for the name of a kind of one principal.
    fn asking(&mut self, whom: Option<(&str, Option<&str>)>, data: &Value) -> wire::Request {
        let asked = wire::request(&mut self.ids, LIST, &data.to_string());
        match whom {
            Some((subject, issuer)) => wire::quoting(&asked, subject, issuer),
            None => asked,
        }
    }

    /// What `request` is answered with.
    fn answered(&mut self, request: &wire::Request) -> Seen {
        let mut answer = self.instance.send(&request.bytes, &self.under);
        let deadline = Instant::now() + PATIENCE;
        loop {
            assert_eq!(answer.status, 200);
            let seen = self.instance.read(&answer).into_iter();
            if let Some(reply) = seen
                .filter(|seen| seen.wire_id == Some(request.wire_id))
                .last()
            {
                return reply;
            }
            assert!(Instant::now() < deadline, "no answer in time");
            answer = self.instance.send(&[], &self.under);
        }
    }

    /// The page `whom` is shown of the environment `data` names.
    fn page(&mut self, whom: (&str, Option<&str>), data: &Value) -> Value {
        let request = self.asking(Some(whom), data);
        let reply = self.answered(&request);
        assert!(reply.is_ok_reply(), "{whom:?} {data}: {reply:?}");
        serde_json::from_str(&reply.data).expect("a page is JSON")
    }

    /// How a request asked for `whom` is refused.
    fn refused(&mut self, whom: Option<(&str, Option<&str>)>) -> (RpcStatus, String) {
        let request = self.asking(whom, &first(1));
        let reply = self.answered(&request);
        let status = reply.status.expect("a refusal says its status");
        (status, reply.reason.unwrap_or_default())
    }
}

/// The first page of the environment `environment`.
fn first(environment: u64) -> Value {
    json!({"environment": environment, "after": null, "limit": 4})
}

/// The assets `page` shows, by their ids.
fn shown(page: &Value) -> Vec<u64> {
    let rows = page["rows"].as_array().expect("rows");
    rows.iter().map(|row| number(&row["id"])).collect()
}

/// A 64-bit integer as JSON holds one, a number or the text of its digits.
fn number(value: &Value) -> u64 {
    value
        .as_u64()
        .or_else(|| value.as_str().and_then(|digits| digits.parse().ok()))
        .unwrap_or_else(|| panic!("{value} is no integer"))
}

/// The tuple `object#relation@subject`, each of the two a type and a number.
fn tuple(object: (&str, u64), relation: &str, subject: (&str, u64), of: &str) -> Value {
    json!({
        "object_type": object.0, "object_id": object.1, "relation": relation,
        "subject_type": subject.0, "subject_id": subject.1, "subject_relation": of,
    })
}

/// Say to the catalog what A5's table is asked of.
fn filled(gate: &mut Joined) {
    // Each environment shows its own assets, and the shared one the global ones too.
    for (id, environment, shows) in [(1, 0, 0), (2, 1, 1), (3, 2, 2), (4, 1, 0)] {
        let reach = json!({"id": id, "environment": environment, "shows": shows});
        gate.say("reach.put", &reach);
    }
    for (id, environment, name) in [
        (1, 1, "shared"),
        (2, 2, "own"),
        (3, 0, "global"),
        (4, 0, "open"),
    ] {
        let asset = json!({"id": id, "environment": environment, "name": name, "created": id * 10});
        gate.say("asset.put", &asset);
        let of = tuple(
            ("asset", id),
            "environment",
            ("environment", environment),
            "",
        );
        gate.say("access.put", &of);
    }
    for (object, relation, subject, of) in [
        (("asset", 1), "reader", ("user", 7), ""),
        (("asset", 2), "reader", ("user", 7), ""),
        (("asset", 1), "reader", ("license", 7), ""),
        (("asset", 1), "product", ("product", 5), ""),
        (("product", 5), "holder", ("product", 5), ""),
        (("asset", 4), "reader", ("everyone", 0), ""),
        (("environment", 1), "actor", ("everyone", 0), ""),
        (("environment", 1), "admin", ("staff", 1), ""),
        (("environment", 0), "steward", ("environment", 1), "admin"),
        (("environment", 2), "admin", ("staff", 2), ""),
        (("environment", 0), "admin", ("staff", 0), ""),
    ] {
        gate.say("access.put", &tuple(object, relation, subject, of));
    }
}

/// The server, serving, and the gate and the machine beside it, each joined.
fn served(scratch: &Scratch) -> (ServerProcess, Joined, Joined) {
    secret_file::create(&scratch.path().join("door.key"), "door.key", &[0x51; 32])
        .unwrap_or_else(|error| panic!("{error}"));
    let options = ServerOptions {
        members: vec![
            sealed::wrapped_in(scratch),
            (
                "keys",
                r#"{"signing": {"catalog-door": {"file": "door.key"}}}"#.to_string(),
            ),
        ],
        ..ServerOptions::new(SERVER, scratch.store())
    };
    let server = ServerProcess::start(&options)
        .unwrap_or_else(|error| panic!("the server did not start: {error}"));
    server
        .await_ready(PATIENCE)
        .unwrap_or_else(|why| panic!("{why}"));
    let at = |listen: &str| server.address(listen).unwrap_or_else(|why| panic!("{why}"));
    let gate = Joined::new(at("127.0.0.1:9451"), "gate", 1);
    let desk = Joined::new(at("127.0.0.1:9452"), "desk", 2);
    (server, gate, desk)
}

/// Each row of A5's table. Red if a license is read as the user of its number, if a page shows an
/// asset of an environment its reader may not name, if what everyone may read is shown twice, or if
/// the one of `anonymous` is no viewer.
#[test]
fn each_principal_a_gate_quotes_is_shown_what_it_may_read() {
    let scratch = Scratch::new("gated-table");
    let (_server, mut gate, _desk) = served(&scratch);
    filled(&mut gate);
    for (subject, issuer, environment, expected) in [
        ("7", Some(USER), 1, &[4, 1][..]),
        ("7", Some(USER), 2, &[]),
        ("7", Some(LICENSE), 1, &[4, 1]),
        ("5", Some(PRODUCT), 1, &[4, 1]),
        ("5", Some(USER), 1, &[4]),
        ("anonymous", None, 1, &[4]),
        ("1", Some(STAFF), 1, &[4, 3, 1]),
        ("2", Some(STAFF), 2, &[2]),
        ("0", Some(STAFF), 0, &[4, 3]),
    ] {
        let page = gate.page((subject, issuer), &first(environment));
        let whom = format!("{subject} of {issuer:?} in {environment}: {page}");
        assert_eq!(shown(&page), expected, "{whom}");
        assert_eq!(number(&page["total"]), expected.len() as u64, "{whom}");
        assert!(page["next"].is_null(), "{whom}");
    }
}

/// A1 and A8: nobody but the gate says whom a read is for, and nothing the request's data says does.
/// Red if a principal is read out of the data, if a page read after a row its reader may not see
/// tells of it, if a quote of another machine or one altered on its way is taken, or if a principal
/// no kind is of is read as another.
#[test]
fn nobody_reads_as_another_by_what_a_request_says() {
    let scratch = Scratch::new("gated-refused");
    let (_server, mut gate, mut desk) = served(&scratch);
    filled(&mut gate);
    let user = |subject| (subject, Some(USER));

    let mut claiming = first(1);
    claiming["user"] = json!("7");
    claiming["subject_id"] = json!(7);
    assert_eq!(shown(&gate.page(user("9"), &claiming)), [4]);

    // The key of the global asset, which the administrator of 1 is shown, and the user 7 is not.
    let mut one = first(1);
    one["limit"] = json!(2);
    let staff = gate.page(("1", Some(STAFF)), &one);
    assert_eq!(shown(&staff), [4, 3]);
    one["after"] = staff["next"].clone();
    let after = gate.page(user("7"), &one);
    assert_eq!((shown(&after), number(&after["total"])), (vec![1], 2));

    for whom in [
        None,
        Some(("9", Some("https://elsewhere.example"))),
        Some(("anonymous", Some(USER))),
        Some(("user", None)),
        Some(("07", Some(USER))),
    ] {
        assert_eq!(
            gate.refused(whom),
            (RpcStatus::NotFound, "no-viewer".to_string()),
            "{whom:?}"
        );
    }
    let (status, _) = desk.refused(Some(user("9")));
    assert_eq!(status, RpcStatus::Unimplemented, "the desk is no gate");

    let asked = gate.asking(Some(user("9")), &first(1));
    let another = wire::quoting(&asked, "7", Some(USER));
    let altered = gate.instance.altered(
        RequestMethod::Post,
        &asked.bytes,
        &another.bytes,
        &gate.under,
    );
    assert_eq!(altered.status, 401, "it is not what the gate signed");
    let reply = gate.answered(&asked);
    let page: Value = serde_json::from_str(&reply.data).expect("a page is JSON");
    assert_eq!(shown(&page), [4], "what the gate signed is answered");
}
