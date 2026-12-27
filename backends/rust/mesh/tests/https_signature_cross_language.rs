// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// SCE-VERIFIES: mesh-22.9

//! The message signatures of the HTTPS binding as both lanes make them (SCE_MESH.md section 22.9;
//! docs/adr/0109, D9; docs/adr/0181, D7): `tests/mesh/https_signature_cross_language.json`, a
//! list of cases computed apart from both lanes by `tests/mesh/https_signature_cross_language.py`.
//! Every request case the Rust signer writes byte for byte, as the C++ client's signer does
//! (tests/mesh/HttpsSignatureTest.cpp), and the Rust server verifies, and refuses with a covered
//! field changed or taken away; every response case the Rust server signs byte for byte, and a
//! client verifies, and refuses changed; and between them the cases cover every row of [`TABLE`],
//! so that a row added here without its case is red before the C++ table is asked to follow.

use std::path::PathBuf;

use sce_rust_crypto::bytes_of_hex;
use sce_rust_crypto::cose::TrustedKey;
use sce_rust_crypto::ed25519::KeyPair;
use sce_rust_mesh::https::signature::{
    digest_matches, field_value, key_of_offer, normalize_target_uri, parse_dictionary,
    verify_refusal, verify_response, Answered, BareItem, Member, Refusal, RequestSignature,
    RequestSigner, ResponseSigner, Signer, When, CONTENT_DIGEST_HEADER, KEY_HEADER, LABEL,
    SIGNATURE_INPUT_HEADER, SIGNED_STATUSES, TABLE,
};
use sce_rust_mesh::https::RequestMethod;

/// A list of header fields, each a name and a value.
type Fields = Vec<(String, String)>;

/// A verification of an answer: [`verify_response`] or [`verify_refusal`].
type Verify = fn(
    &[TrustedKey],
    u16,
    &dyn Fn(&str) -> Option<String>,
    &[u8],
    &Answered,
) -> Result<(), Refusal>;

/// The shared vector.
fn vector() -> serde_json::Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../tests/mesh/https_signature_cross_language.json");
    let text = std::fs::read_to_string(&path).expect("the cross-language vector");
    serde_json::from_str(&text).expect("the vector is JSON")
}

/// The vector's cases of `kind`, `request` or `response`.
fn cases(kind: &str) -> Vec<serde_json::Value> {
    let cases: Vec<serde_json::Value> = vector()["cases"]
        .as_array()
        .expect("a list of cases")
        .iter()
        .filter(|case| case["kind"].as_str() == Some(kind))
        .cloned()
        .collect();
    assert!(!cases.is_empty(), "the vector holds {kind} cases");
    cases
}

/// A case's name, which every assertion about it carries.
fn name(case: &serde_json::Value) -> &str {
    case["name"].as_str().expect("a name")
}

/// A case's text member `key`.
fn text<'a>(case: &'a serde_json::Value, key: &str) -> &'a str {
    case[key].as_str().expect("a text")
}

/// The 32 bytes the hexadecimal text `key` of a case spells.
fn bytes32(case: &serde_json::Value, key: &str) -> [u8; 32] {
    bytes_of_hex(text(case, key))
        .expect("hex")
        .try_into()
        .expect("32 bytes")
}

/// A list of `[name, value]` pairs as header fields.
fn fields(list: &serde_json::Value) -> Fields {
    list.as_array()
        .expect("a list of fields")
        .iter()
        .map(|pair| {
            (
                pair[0].as_str().expect("a name").to_string(),
                pair[1].as_str().expect("a value").to_string(),
            )
        })
        .collect()
}

/// A case's message as its receiver reads it: its own fields and the signed ones.
fn received(case: &serde_json::Value) -> Fields {
    let mut headers = fields(&case["headers"]);
    headers.extend(fields(&case["signed"]));
    headers
}

/// The request a response case answers.
fn answered(case: &serde_json::Value) -> Answered {
    let answered = &case["answered"];
    Answered {
        method: RequestMethod::Post,
        target_uri: text(answered, "target_uri").to_string(),
        ack: text(answered, "ack").to_string(),
        nonce: text(answered, "nonce").to_string(),
        content_digest: answered["content_digest"].as_str().map(str::to_string),
        if_match: answered["if_match"].as_str().map(str::to_string),
    }
}

/// `headers` without the field `name`.
fn without(headers: &[(String, String)], name: &str) -> Fields {
    headers
        .iter()
        .filter(|(key, _)| key != name)
        .cloned()
        .collect()
}

/// `headers` with the value of the field `name` changed.
fn changed(headers: &[(String, String)], name: &str) -> Fields {
    headers
        .iter()
        .map(|(key, value)| {
            if key == name {
                (key.clone(), format!("{value}0"))
            } else {
                (key.clone(), value.clone())
            }
        })
        .collect()
}

/// What the signature among `signed` covers, as its `Signature-Input` names it: each
/// component's name, and whether it is read from the request a response answers (`;req`).
fn covered_by(signed: &[(String, String)]) -> Vec<(String, bool)> {
    let input = field_value(signed, SIGNATURE_INPUT_HEADER).expect("a Signature-Input");
    let members = parse_dictionary(&input).expect("a dictionary");
    let Some((_, Member::InnerList(items, _))) = members.into_iter().find(|(key, _)| key == LABEL)
    else {
        panic!("no inner list under the profile's label in {input}");
    };
    items
        .into_iter()
        .map(|(bare, parameters)| {
            let BareItem::String(name) = bare else {
                panic!("a component named by other than a string in {input}");
            };
            let req = parameters.iter().any(|(key, _)| key == "req");
            (name, req)
        })
        .collect()
}

/// The Rust signer, given each request case's seed, target, fields and moment, writes exactly the
/// fields the C++ client writes. Red if the two lanes sign two profiles, the closed client's case
/// included.
#[test]
fn every_request_case_the_rust_signer_writes_byte_for_byte() {
    for case in cases("request") {
        let signer = RequestSigner::new(KeyPair::from_seed(&bytes32(&case, "seed")));
        let signed = signer
            .sign(
                RequestMethod::Post,
                text(&case, "target_uri"),
                &fields(&case["headers"]),
                case["created"].as_i64().expect("a moment"),
            )
            .expect("every covered field");
        assert_eq!(signed.to_vec(), fields(&case["signed"]), "{}", name(&case));
    }
}

/// Each request case the C++ client signed verifies under the key it offers, at its own moment,
/// over the target the server reads; its body is the one its digest covers. Red if the Rust
/// verification reads one byte of the signature base otherwise than the C++ signer writes it, or
/// takes a request with a covered field changed or taken away.
#[test]
fn every_request_case_verifies_at_the_rust_server() {
    for case in cases("request") {
        let label = name(&case);
        let target = text(&case, "target_uri");
        assert_eq!(
            normalize_target_uri(text(&case, "url")).as_deref(),
            Some(target),
            "{label}"
        );
        let created = case["created"].as_i64().expect("a moment");
        let body = bytes_of_hex(text(&case, "body")).expect("hex");
        let headers = received(&case);
        let field = |name: &str| field_value(&headers, name);
        assert!(
            digest_matches(&field(CONTENT_DIGEST_HEADER).expect("a digest"), &body),
            "{label}"
        );
        let offered = key_of_offer(&field(KEY_HEADER).expect("an offered key")).expect("a key");
        assert_eq!(offered, bytes32(&case, "public_key"), "{label}");
        let signature = RequestSignature::read(&field).expect("a signature of the profile");
        assert_eq!(
            signature.verify(&offered, RequestMethod::Post, target, &field, created, 300),
            Ok(()),
            "{label}"
        );

        let acknowledged = changed(&headers, "Sce-Mesh-Ack");
        let changed_field = |name: &str| field_value(&acknowledged, name);
        assert_eq!(
            signature.verify(
                &offered,
                RequestMethod::Post,
                target,
                &changed_field,
                created,
                300
            ),
            Err(Refusal::Signature),
            "{label}: a changed acknowledgement"
        );

        for (covered, _) in fields(&case["headers"]) {
            let less = without(&headers, &covered);
            let less_field = |name: &str| field_value(&less, name);
            let verdict = RequestSignature::read(&less_field).and_then(|read| {
                read.verify(
                    &offered,
                    RequestMethod::Post,
                    target,
                    &less_field,
                    created,
                    300,
                )
            });
            assert_eq!(
                verdict,
                Err(Refusal::Profile),
                "{label}: {covered} taken away"
            );
        }
    }
}

/// The Rust server, given each response case's key, status, fields and the request it answers,
/// signs exactly the case's fields. Red if the Rust signer's list moves from the one the case
/// names, which the C++ client verifies.
#[test]
fn every_response_case_the_rust_server_signs_byte_for_byte() {
    for case in cases("response") {
        let server = ResponseSigner::new(
            text(&case, "key_id"),
            KeyPair::from_seed(&bytes32(&case, "seed")),
        );
        let status = u16::try_from(case["status"].as_u64().expect("a status")).expect("a status");
        let signed = server
            .sign_answer(status, &fields(&case["headers"]), &answered(&case))
            .map(|signed| signed.to_vec());
        assert_eq!(signed, Some(fields(&case["signed"])), "{}", name(&case));
    }
}

/// Each response case verifies under the key the trust set knows by `key_id`: a `401` as a
/// refusal, any other as an answer, and neither as the other; and is refused with a covered field
/// changed or taken away, as the answer to another request or another body, or under another
/// incarnation. Red if
/// the Rust verification takes what it should not, or refuses a case the C++ client takes.
#[test]
fn every_response_case_verifies_and_a_changed_one_is_refused() {
    for case in cases("response") {
        let label = name(&case);
        let trusted = vec![TrustedKey {
            id: text(&case, "key_id").to_string(),
            public_key: bytes32(&case, "public_key"),
        }];
        let status = u16::try_from(case["status"].as_u64().expect("a status")).expect("a status");
        let body = bytes_of_hex(text(&case, "body")).expect("hex");
        let headers = received(&case);
        let field = |name: &str| field_value(&headers, name);
        let request = answered(&case);
        let refusal = status == 401;
        let verify: Verify = if refusal {
            verify_refusal
        } else {
            verify_response
        };
        let other: Verify = if refusal {
            verify_response
        } else {
            verify_refusal
        };

        assert_eq!(
            verify(&trusted, status, &field, &body, &request),
            Ok(()),
            "{label}"
        );
        assert_eq!(
            other(&trusted, status, &field, &body, &request),
            Err(Refusal::Profile),
            "{label}: a refusal is read as a refusal and an answer as an answer"
        );
        assert_eq!(
            verify(&[], status, &field, &body, &request),
            Err(Refusal::UnknownKey),
            "{label}"
        );

        let another_request = Answered {
            nonce: "AAAAAAAAAAAAAAAAAAAAAA".to_string(),
            ..request.clone()
        };
        assert_eq!(
            verify(&trusted, status, &field, &body, &another_request),
            Err(Refusal::Signature),
            "{label}: an answer to another request"
        );
        // docs/adr/0152, D3: an answer to a request that carried a digest answers that body alone,
        // and one to a request that carried none covers none.
        let other_digest = "sha-256=:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=:".to_string();
        if request.content_digest.is_some() {
            let another_body = Answered {
                content_digest: Some(other_digest.clone()),
                ..request.clone()
            };
            assert_eq!(
                verify(&trusted, status, &field, &body, &another_body),
                Err(Refusal::Signature),
                "{label}: an answer to another body"
            );
        }
        let another_digesting = Answered {
            content_digest: if request.content_digest.is_some() {
                None
            } else {
                Some(other_digest)
            },
            ..request.clone()
        };
        assert_eq!(
            verify(&trusted, status, &field, &body, &another_digesting),
            Err(Refusal::Profile),
            "{label}: an answer to a request that carried no digest, or to one that carried a digest"
        );
        let another_incarnation = Answered {
            if_match: if request.if_match.is_some() {
                None
            } else {
                Some("\"8\"".to_string())
            },
            ..request.clone()
        };
        assert_eq!(
            verify(&trusted, status, &field, &body, &another_incarnation),
            Err(Refusal::Profile),
            "{label}: an answer to a request made under another incarnation, or under none"
        );

        // The last of the answer's own fields: its body's digest, or what it numbers, gives or
        // offers.
        let own = fields(&case["headers"]);
        let (last, _) = own.last().expect("an answer carries its digest");
        let digest = last == CONTENT_DIGEST_HEADER;
        let altered = changed(&headers, last);
        let altered_field = |name: &str| field_value(&altered, name);
        assert_eq!(
            verify(&trusted, status, &altered_field, &body, &request),
            Err(if digest {
                Refusal::Digest
            } else {
                Refusal::Signature
            }),
            "{label}: {last} changed"
        );
        let less = without(&headers, last);
        let less_field = |name: &str| field_value(&less, name);
        assert_eq!(
            verify(&trusted, status, &less_field, &body, &request),
            Err(if digest {
                Refusal::Digest
            } else {
                Refusal::Profile
            }),
            "{label}: {last} taken away"
        );
    }
}

/// Between them the cases cover every row of [`TABLE`]: a row covered always by every case of
/// its signer, a row covered when carried by one case of its signer and left out by another; and
/// every status of [`SIGNED_STATUSES`] has a case. Red if a row is added to the table without a
/// case that covers it, carried and not carried.
#[test]
fn the_cases_cover_every_row_of_the_table() {
    let vector = vector();
    let all = vector["cases"].as_array().expect("a list of cases");
    let lists: Vec<(Signer, Vec<(String, bool)>)> = all
        .iter()
        .map(|case| {
            let signer = if case["kind"].as_str() == Some("request") {
                Signer::Request
            } else {
                Signer::Response
            };
            (signer, covered_by(&fields(&case["signed"])))
        })
        .collect();
    for row in TABLE {
        let component = (row.field.name().to_string(), row.of_request);
        let of_signer: Vec<&Vec<(String, bool)>> = lists
            .iter()
            .filter(|(signer, _)| *signer == row.signer)
            .map(|(_, list)| list)
            .collect();
        let covering = of_signer
            .iter()
            .filter(|list| list.contains(&component))
            .count();
        assert!(covering > 0, "no case covers {row:?}");
        match row.when {
            When::Always => assert_eq!(
                covering,
                of_signer.len(),
                "a case of its signer leaves out {row:?}"
            ),
            When::Carried => assert!(
                covering < of_signer.len(),
                "no case of its signer leaves out {row:?}"
            ),
        }
    }
    for status in SIGNED_STATUSES {
        assert!(
            all.iter()
                .any(|case| case["status"].as_u64() == Some(u64::from(status))),
            "no case of the status {status}"
        );
    }
}
