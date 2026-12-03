// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// Passwords through the reference host (docs/SCE_HOST_FEATURES.md, section
// 17; docs/adr/0183): a hash made under the salt the host draws, verified
// against its password and no other, answered as one to make again once the
// host's cost has moved; a stored hash the host cannot use costs a
// verification and is not valid; past the bound on hashes in flight a start
// fails `busy` at once; a start records no password.

use std::sync::Arc;

use sce_rust_host_features::password::{
    Cost, PasswordPolicy, PASSWORD_HASH, PASSWORD_MAX, PASSWORD_VERIFY,
};
use sce_rust_host_features::{
    Begun, HttpRequest, HttpResponse, Invocation, Outcome, Params, RandomSource, ReferenceHost,
    ScriptedClock, ScriptedRandom, Transport, TransportFailure,
};
use sce_rust_metrics::recording::Recording;
use sce_rust_metrics::{Counter, HostFailure, HostOperation, Metrics};
use serde_json::{json, Value};

struct Unreachable;

impl Transport for Unreachable {
    fn exchange(&mut self, _: &HttpRequest) -> Result<Option<HttpResponse>, TransportFailure> {
        Err(TransportFailure::Network)
    }
}

/// A random source that gives nothing.
struct Exhausted;

impl RandomSource for Exhausted {
    fn fill(&mut self, _: &mut [u8]) -> bool {
        false
    }
}

/// A cost Argon2id computes in a moment, so the cases judge the host and not
/// the hash; the hash itself is held to its known answers in
/// `sce-rust-crypto`'s `tests/password.rs`.
const CHEAP: Cost = Cost {
    memory_kib: 64,
    passes: 1,
    lanes: 1,
};

/// The salt the scripted source gives a hash, and its unpadded base64.
const SALT: [u8; 16] = [0x11; 16];
const SALT_TEXT: &str = "EREREREREREREREREREREQ";

fn params(pairs: &[(&str, &str)]) -> Params {
    pairs
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect()
}

/// A host that hashes at `cost`, computes `in_flight` at once, and whose random
/// source gives [`SALT`] first.
fn host(cost: Cost, in_flight: usize) -> ReferenceHost<Unreachable> {
    let mut host = ReferenceHost::new(Box::new(ScriptedClock::new()), Unreachable);
    host.set_password_policy(
        PasswordPolicy::new(cost, Cost::CEILING, in_flight).expect("a policy the host computes"),
    );
    let mut source = ScriptedRandom::new();
    source.set(&SALT);
    host.set_random_source(Box::new(source));
    host
}

/// Start `operation` with `pairs` and read its completion as JSON.
fn done(host: &mut ReferenceHost<Unreachable>, operation: &str, pairs: &[(&str, &str)]) -> Value {
    match host.start(operation, &Invocation::new("s", "op", 1), &params(pairs)) {
        Some(Outcome::Done(data)) => serde_json::from_str(&data).expect("a result is JSON"),
        other => panic!("{operation}: no completion: {other:?}"),
    }
}

/// The hash `host` makes of `password`.
fn hashed(host: &mut ReferenceHost<Unreachable>, password: &str) -> String {
    let result = done(host, PASSWORD_HASH, &[("password", password)]);
    assert_eq!(result["error"], "", "{result}");
    result["hash"].as_str().expect("a hash is text").to_string()
}

#[test]
fn a_hash_is_argon2id_under_the_drawn_salt_at_the_policys_cost() {
    let mut host = host(CHEAP, 4);
    let text = hashed(&mut host, "correct horse");
    let head = format!("$argon2id$v=19$m=64,t=1,p=1${SALT_TEXT}$");
    assert!(text.starts_with(&head), "{text}");
    assert_eq!(text.len(), head.len() + 43, "a tag of 32 bytes: {text}");
}

#[test]
fn a_hash_verifies_its_password_and_no_other() {
    let mut host = host(CHEAP, 4);
    let text = hashed(&mut host, "correct horse");
    assert_eq!(
        done(
            &mut host,
            PASSWORD_VERIFY,
            &[("password", "correct horse"), ("hash", text.as_str())]
        ),
        json!({ "error": "", "valid": true, "rehash": false })
    );
    assert_eq!(
        done(
            &mut host,
            PASSWORD_VERIFY,
            &[("password", "correct horsf"), ("hash", text.as_str())]
        ),
        json!({ "error": "", "valid": false, "rehash": false })
    );
}

/// docs/adr/0183, D4: once the host's cost has moved, a hash made before
/// verifies its password and asks to be made again; a wrong password is no
/// match whatever the cost.
#[test]
fn a_hash_of_another_cost_verifies_and_asks_to_be_made_again() {
    let mut host = host(CHEAP, 4);
    let text = hashed(&mut host, "correct horse");
    let later = Cost {
        memory_kib: 128,
        ..CHEAP
    };
    host.set_password_policy(PasswordPolicy::new(later, Cost::CEILING, 4).expect("a policy"));
    assert_eq!(
        done(
            &mut host,
            PASSWORD_VERIFY,
            &[("password", "correct horse"), ("hash", text.as_str())]
        ),
        json!({ "error": "", "valid": true, "rehash": true })
    );
    assert_eq!(
        done(
            &mut host,
            PASSWORD_VERIFY,
            &[("password", "wrong"), ("hash", text.as_str())]
        ),
        json!({ "error": "", "valid": false, "rehash": false })
    );
    // The reference implementation's string of two lanes (phc-winner-argon2's
    // known answer at 256 KiB, two passes, two lanes), which this host does not
    // make, verifies and asks to be made again.
    let two_lanes =
        "$argon2id$v=19$m=256,t=2,p=2$c29tZXNhbHQ$bQk8UB/VmZZF4Oo79iDXuL5/0ttZwg2f/5U52iv1cDc";
    assert_eq!(
        done(
            &mut host,
            PASSWORD_VERIFY,
            &[("password", "password"), ("hash", two_lanes)]
        ),
        json!({ "error": "", "valid": true, "rehash": true })
    );
}

/// docs/adr/0183, D5: a stored hash the host cannot use, the empty one of a
/// user the document does not know included, is not valid, never a failure or
/// a refusal, and the host does not panic on it.
#[test]
fn an_empty_or_malformed_hash_is_no_match() {
    let mut host = host(CHEAP, 4);
    let text = hashed(&mut host, "pw");
    let past_ceiling = text.replacen("m=64", "m=1048576", 1);
    for stored in [
        "",
        "not a hash",
        "$argon2i$v=19$m=64,t=1,p=1$ERERERERERERERERERERE$AAAAAAAAAAAAAAAAAAAAAA",
        "$argon2id$v=19$m=64,t=1,p=1$",
        "$argon2id$v=19$m=64,t=1,p=1$$",
        "$$$$$$$$",
        past_ceiling.as_str(),
    ] {
        assert_eq!(
            done(
                &mut host,
                PASSWORD_VERIFY,
                &[("password", "pw"), ("hash", stored)]
            ),
            json!({ "error": "", "valid": false, "rehash": false }),
            "{stored:?}"
        );
    }
}

/// docs/adr/0183, D6: past the policy's bound a start fails `busy` at once,
/// counted under that code, and the permit a work holds is given back when it
/// ends.
#[test]
fn past_the_bound_on_hashes_in_flight_a_start_is_busy() {
    let mut host = host(CHEAP, 1);
    let recording = Arc::new(Recording::new());
    host.set_metrics(Arc::clone(&recording) as Arc<dyn Metrics>);
    let first = host
        .begin(
            PASSWORD_HASH,
            &Invocation::new("s", "first", 1),
            &params(&[("password", "pw")]),
        )
        .expect("a standard type");
    let Begun::Started(work) = first else {
        panic!("the first hash is computed after the host's lock")
    };
    assert_eq!(
        done(&mut host, PASSWORD_HASH, &[("password", "pw")]),
        json!({ "error": "busy", "hash": "" })
    );
    assert_eq!(
        done(
            &mut host,
            PASSWORD_VERIFY,
            &[("password", "pw"), ("hash", "")]
        ),
        json!({ "error": "busy", "valid": false, "rehash": false })
    );
    assert_eq!(
        recording.counted(Counter::HostOperationFailures {
            operation: HostOperation::PasswordHash,
            code: HostFailure::Busy,
        }),
        1
    );
    let Outcome::Done(data) = work.finish() else {
        panic!("a hash completes")
    };
    let result: Value = serde_json::from_str(&data).expect("JSON");
    assert_eq!(result["error"], "", "{result}");
    // The permit came back with the work's end.
    let again = done(
        &mut host,
        PASSWORD_VERIFY,
        &[("password", "pw"), ("hash", "")],
    );
    assert_eq!(
        again,
        json!({ "error": "", "valid": false, "rehash": false })
    );
    // A work dropped unfinished gives its permit back too.
    let dropped = host
        .begin(
            PASSWORD_HASH,
            &Invocation::new("s", "dropped", 1),
            &params(&[("password", "pw")]),
        )
        .expect("a standard type");
    assert!(matches!(dropped, Begun::Started(_)));
    drop(dropped);
    let after = done(&mut host, PASSWORD_HASH, &[("password", "pw")]);
    assert_eq!(after["error"], "", "{after}");
}

#[test]
fn a_hash_with_no_salt_to_draw_fails_unavailable() {
    let mut host = host(CHEAP, 4);
    host.set_random_source(Box::new(Exhausted));
    assert_eq!(
        done(&mut host, PASSWORD_HASH, &[("password", "pw")]),
        json!({ "error": "unavailable", "hash": "" })
    );
}

/// A value past its field's bound, which a typed request cannot carry, is
/// refused; a password at its bound is hashed.
#[test]
fn a_password_or_a_hash_past_its_bound_is_refused() {
    let mut host = host(CHEAP, 4);
    let refused = Some(Outcome::Refuse(r#"{"reason":"invalid_argument"}"#));
    let at_bound = "p".repeat(PASSWORD_MAX);
    let past = "p".repeat(PASSWORD_MAX + 1);
    let invocation = Invocation::new("s", "op", 1);
    assert_eq!(
        host.start(
            PASSWORD_HASH,
            &invocation,
            &params(&[("password", past.as_str())])
        ),
        refused
    );
    assert_eq!(
        host.start(
            PASSWORD_VERIFY,
            &invocation,
            &params(&[("password", "pw"), ("hash", "h".repeat(129).as_str())])
        ),
        refused
    );
    // 28 bytes of algorithm, version and cost, a salt of 22 digits, a tag of 43.
    assert_eq!(hashed(&mut host, &at_bound).len(), 94);
}

/// docs/adr/0183, D8: the host records each start it was given, and records a
/// password and a hash as `sce-secret`, so it keeps neither past the start.
#[test]
fn a_start_records_no_password_and_no_hash() {
    let mut host = host(CHEAP, 4);
    let text = hashed(&mut host, "correct horse");
    done(
        &mut host,
        PASSWORD_VERIFY,
        &[("password", "correct horse"), ("hash", text.as_str())],
    );
    let starts = host.take_starts();
    assert_eq!(starts.len(), 2);
    for start in &starts {
        assert_eq!(
            start.params["password"], "sce-secret",
            "{}",
            start.operation
        );
    }
    assert_eq!(starts[1].params["hash"], "sce-secret");
}

#[test]
fn a_policy_hashes_only_at_a_cost_its_ceiling_holds() {
    assert!(PasswordPolicy::new(Cost::STANDARD, Cost::CEILING, 4).is_some());
    assert_eq!(PasswordPolicy::default(), PasswordPolicy::STANDARD);
    assert_eq!(PasswordPolicy::STANDARD.cost(), Cost::STANDARD);
    assert!(
        PasswordPolicy::new(Cost::STANDARD, CHEAP, 4).is_none(),
        "above its ceiling"
    );
    let none = Cost { passes: 0, ..CHEAP };
    assert!(
        PasswordPolicy::new(none, Cost::CEILING, 4).is_none(),
        "no pass"
    );
}
