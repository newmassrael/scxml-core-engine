// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The JSON Schema the generator writes beside a server program, and the reader the program reads
//! its configuration with, take the same configurations (docs/adr/0238, D1).
//!
//! Both follow the deployment's declaration, one in the generator (`mesh::server_program`) and one
//! in the program's library (`sce_rust_server::configuration`), and an operator checks a file by
//! the first before the second reads it. So for servers of tests/server/deployments that ask for
//! different things a configuration that states all its declaration asks for is judged by both, and
//! so is each made from it by one change: a member left out, one nobody reads added to an object, a
//! value of another kind in place of one.
//!
//! The schema's judge is the `jsonschema` crate, which is neither.

use std::path::Path;

use jsonschema::{Draft, JSONSchema};
use sce_rust_server::configuration::Configuration;
use sce_rust_server::declaration::{
    Accepts, Declaration, HttpsAuthenticator, KeyPinning, Presented,
};
use sce_server_suite::servers;
use serde_json::{json, Map, Value};

/// A server: what the program was written with, and the schema written beside it.
struct Server {
    declared: &'static Declaration,
    schema: &'static str,
}

macro_rules! servers {
    ($($server:ident),* $(,)?) => {
        [$(Server {
            declared: &servers::$server::program::DECLARED,
            schema: include_str!(concat!(
                env!("OUT_DIR"),
                "/sce-trees/tests/server/src/servers/",
                stringify!($server),
                "/",
                stringify!($server),
                ".config.schema.json"
            )),
        }),*]
    };
}

/// A server for each thing a declaration may ask of a configuration beside another: an address
/// alone, a seam's world, the credential its requests present, the tokens of an API, the keys its
/// documents name, the identity provider it is proved persons by, the values its store holds it to,
/// and all the rest at once.
const SERVERS: [Server; 8] = servers![
    ledger,
    outside,
    pulling,
    register,
    upgrade_2,
    club,
    provisioning,
    whole
];

/// A configuration that states everything `declared` lets one state.
fn whole(declared: &Declaration) -> Value {
    let key = "0f".repeat(32);
    let secret = json!({ "file": "secret.key" });
    let mut listeners = Map::new();
    for listener in declared.listeners {
        let mut stated = json!({
            "address": "127.0.0.1:0",
            "certificate": { "chain": "chain.pem", "key": "key.pem" },
            "max_connections": 20,
            "max_connections_per_address": 4,
            "retry_after_ms": 100,
            "handshake_timeout_ms": 1000,
            "header_timeout_ms": 1000,
            "body_timeout_ms": 1000,
        });
        match listener.accepts {
            Accepts::Https {
                authenticator,
                key_pins,
            } => {
                stated["base_path"] = json!("/base");
                stated["max_exchanges"] = json!(10);
                stated["max_exchanges_per_client"] = json!(2);
                if authenticator == HttpsAuthenticator::Mtls {
                    stated["client_authorities"] = json!("clients.pem");
                    stated["certificates"] = json!({ "client": key });
                }
                if key_pins == Some(KeyPinning::Registered) {
                    stated["registered_keys"] = json!({ "client": key });
                }
            }
            Accepts::HttpApi => {
                stated["tokens"] = json!([secret, { "variable": "NEW_TOKEN" }]);
                stated["max_requests"] = json!(10);
            }
        }
        listeners.insert(listener.listen.to_string(), stated);
    }
    let mut configuration = json!({
        "owner": "a",
        "store": "sessions.db",
        "metrics": { "address": "127.0.0.1:0" },
    });
    if !listeners.is_empty() {
        configuration["listeners"] = Value::Object(listeners);
    }
    if declared.keyring {
        configuration["key_encryption_key"] = json!({ "variable": "WRAPPING_KEY" });
    }
    if declared.keys {
        configuration["keys"] = json!({
            "trust": { "signers": [{ "id": "a", "public_key": key }] },
            "signing": { "a": secret },
            "symmetric": { "a": secret },
            "mac": { "a": secret },
        });
    }
    if !declared.credentials.is_empty() {
        let credentials: Map<String, Value> = declared
            .credentials
            .iter()
            .map(|credential| {
                let mut stated = json!({ "secret": secret });
                if matches!(credential.kind, Presented::Refresh { .. }) {
                    stated["refresh_token"] = json!({ "variable": "REFRESH_TOKEN" });
                }
                (credential.name.to_string(), stated)
            })
            .collect();
        configuration["credentials"] = Value::Object(credentials);
    }
    if !declared.people.is_empty() {
        configuration["identity"] = json!({
            "issuer": "https://id.example",
            "client_id": "a",
            "client_secret": secret,
            "redirect": "https://a.example/in",
            "signed_out": "https://a.example/out",
            "max_age_s": 60,
            "person_ttl_ms": 1000,
            "subject": "sub",
            "authorities": "ca.pem",
            "reaching": ["10.0.0.0/8"],
        });
    }
    if !declared.members.is_empty() {
        let members: Map<String, Value> = declared
            .members
            .iter()
            .map(|open| {
                let stated = json!({
                    "lease_ms": open.lease_ms,
                    "max_instances": open.max_instances,
                });
                (open.machine.to_string(), stated)
            })
            .collect();
        configuration["members"] = Value::Object(members);
    }
    let settled: Map<String, Value> = declared
        .settles()
        .into_iter()
        .map(|name| (name.to_string(), json!({ "replaces": "a" })))
        .collect();
    if !settled.is_empty() {
        configuration["settled"] = Value::Object(settled);
    }
    if !declared.seams.is_empty() {
        let seams: Map<String, Value> = declared
            .seams
            .iter()
            .map(|seam| ((*seam).to_string(), json!({ "at": 1 })))
            .collect();
        configuration["seams"] = Value::Object(seams);
    }
    configuration
}

/// Every value one change makes of `value`, each with what the change was; `at` is where `value`
/// stands, a JSON pointer.
fn changed(value: &Value, at: &str) -> Vec<(String, Value)> {
    let mut made: Vec<(String, Value)> = [
        json!(null),
        json!(true),
        json!(0),
        json!(-1),
        json!(7),
        json!(""),
        json!("zz"),
        json!([]),
        json!({}),
    ]
    .into_iter()
    .map(|other| (format!("{at} is {other}"), other))
    .collect();
    match value {
        Value::Object(members) => {
            let mut more = members.clone();
            more.insert("nobody_reads".to_string(), json!(1));
            made.push((format!("{at} holds one more member"), Value::Object(more)));
            for (name, member) in members {
                let mut less = members.clone();
                less.remove(name);
                made.push((format!("{at} is without {name}"), Value::Object(less)));
                for (change, member) in changed(member, &format!("{at}/{name}")) {
                    let mut with = members.clone();
                    with.insert(name.clone(), member);
                    made.push((change, Value::Object(with)));
                }
            }
        }
        Value::Array(items) => {
            for (place, item) in items.iter().enumerate() {
                for (change, item) in changed(item, &format!("{at}/{place}")) {
                    let mut with = items.clone();
                    with[place] = item;
                    made.push((change, Value::Array(with)));
                }
            }
        }
        _ => {}
    }
    made
}

/// Red if a member is added to the reader and not to the schema, or the other way, if one of them
/// asks for what the other leaves to be left out, or if they take a value of different kinds.
#[test]
fn the_schema_takes_what_the_reader_takes() {
    for Server { declared, schema } in &SERVERS {
        let schema: Value = serde_json::from_str(schema).expect("a schema in JSON");
        let schema = JSONSchema::options()
            .with_draft(Draft::Draft202012)
            .compile(&schema)
            .unwrap_or_else(|error| panic!("the schema of {}: {error}", declared.name));
        let read = |stated: &Value| {
            Configuration::read(&stated.to_string(), Path::new("/run"), declared).map(drop)
        };
        let whole = whole(declared);
        assert_eq!(read(&whole), Ok(()), "{}: {whole}", declared.name);
        assert!(schema.is_valid(&whole), "{}: {whole}", declared.name);

        let (mut taken, mut refused) = (0, 0);
        for (change, stated) in changed(&whole, "") {
            let read = read(&stated);
            assert_eq!(
                schema.is_valid(&stated),
                read.is_ok(),
                "{}: {change}: the reader said {read:?} of {stated}",
                declared.name
            );
            if read.is_ok() {
                taken += 1;
            } else {
                refused += 1;
            }
        }
        assert!(
            taken > 0 && refused > 0,
            "{}: the changes made {taken} configurations that are taken and {refused} that are \
             refused, so they told nothing apart",
            declared.name
        );
    }
}
