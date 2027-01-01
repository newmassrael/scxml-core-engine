// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

use super::*;
use crate::https::blobs::{write_answer, BlobMethod, REPR_DIGEST_HEADER};
use crate::https::freshness::FRESH_HEADER;
use crate::https::signature::{
    content_digest, digest_field, RequestSigner, ResponseSigner, CONTENT_DIGEST_HEADER,
    NONCE_HEADER,
};
use crate::https::{entity_tag, IF_MATCH_HEADER};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use sce_rust_crypto::ed25519::KeyPair;

const HANDLE: &str = "blob:00112233445566778899aabbccddeeff";
const BYTES: &[u8] = b"0123456789";
const URL: &str = "http://127.0.0.1:4100/sce-mesh/2/phone/a1/blobs";
/// 2027-01-15, in seconds and in milliseconds since the Unix epoch.
const NOW_S: i64 = 1_800_000_000;
const NOW_MS: f64 = 1_800_000_000_000.0;

fn key() -> KeyPair {
    KeyPair::from_seed(&[7; 32])
}

fn server() -> KeyPair {
    KeyPair::from_seed(&[3; 32])
}

/// The settings of an instance whose store holds `incarnation`, as the script writes them.
fn settings(incarnation: Option<&str>) -> String {
    json!({
        "origin": "http://127.0.0.1:4100",
        "base": "http://127.0.0.1:4100",
        "own": "phone",
        "instance": "a1",
        "server": "list",
        "public_key": URL_SAFE_NO_PAD.encode(key().public_key()),
        "durable": true,
        "verify": [{ "id": "list-key", "public_key": URL_SAFE_NO_PAD.encode(server().public_key()) }],
        "kept": { "incarnation": incarnation, "nonce": null },
    })
    .to_string()
}

fn reference() -> Reference {
    Reference {
        handle: HANDLE.to_string(),
        size: BYTES.len() as u64,
        sha256: Sha256::digest(BYTES).into(),
    }
}

fn read_of(text: &str) -> Value {
    serde_json::from_str(text).expect("JSON")
}

/// Draw and sign the request `transfer` asks for, as the page does: the request it then carries.
fn signed(transfer: &mut BrowserTransfer) -> Value {
    let drawn = read_of(&transfer.drawn(&[3; NONCE_BYTES], NOW_MS).expect("asked"));
    assert_eq!(drawn["ask"], "sign", "{drawn}");
    let base = STANDARD
        .decode(drawn["base"].as_str().expect("a base"))
        .expect("base64");
    let carry = read_of(&transfer.signed(&key().sign(&base)).expect("asked"));
    assert_eq!(carry["ask"], "carry", "{carry}");
    carry
}

/// The request `carry` is to the server it reaches, `length` being what the browser says of its body.
fn arrived(carry: &Value, length: Option<u64>) -> BlobAsk {
    let mut headers: Vec<(String, String)> =
        read_pairs(&carry["headers"].to_string()).expect("pairs of a name and a value");
    assert_eq!(field_value(&headers, CONTENT_LENGTH_HEADER), None);
    if let Some(length) = length {
        headers.push((CONTENT_LENGTH_HEADER.to_string(), length.to_string()));
    }
    let method = [
        BlobMethod::Upload,
        BlobMethod::Download,
        BlobMethod::Release,
    ]
    .into_iter()
    .find(|method| carry["method"] == method.name())
    .expect("a method of the routes");
    BlobAsk {
        method,
        target_uri: carry["url"].as_str().expect("a URL").to_string(),
        headers,
    }
}

/// What `transfer` makes of the answer of `status` with `fields` the server signs to `asked`.
fn answered(
    transfer: &mut BrowserTransfer,
    asked: &BlobAsk,
    status: u16,
    fields: &[(&str, String)],
) -> Value {
    let mut headers: Vec<(String, String)> = fields
        .iter()
        .map(|(name, value)| (name.to_string(), value.clone()))
        .collect();
    let signature = ResponseSigner::new("list-key", server())
        .sign_blob_answer(status, &headers, asked)
        .expect("a nonce");
    headers.extend(signature);
    let headers = json!(headers).to_string();
    read_of(&transfer.answered(status, &headers).expect("asked"))
}

/// D6: an upload counts the page's bytes first, signs what the native client signs, the length the
/// browser writes among it, signs once more the value of the freshness step it is given, and ends with
/// the reference an event carries. Red if the two shells sign another request, or the script were handed
/// a length it may not write.
#[test]
fn an_upload_is_counted_signed_and_answered_with_its_reference() {
    let mut transfer = BrowserTransfer::upload();
    transfer.counted(&BYTES[..4]);
    transfer.counted(&BYTES[4..]);
    let asks = transfer
        .begin(&settings(Some("7")), None)
        .expect("settings");
    assert_eq!(
        read_of(&asks),
        json!({ "ask": "draw", "bytes": NONCE_BYTES })
    );
    let asked = arrived(&signed(&mut transfer), Some(10));
    assert_eq!(asked.target_uri, URL);
    for (name, value) in [
        (CONTENT_DIGEST_HEADER, Some(content_digest(BYTES))),
        (IF_MATCH_HEADER, Some(entity_tag(7))),
        (FRESH_HEADER, None),
    ] {
        assert_eq!(field_value(&asked.headers, name), value, "{name}");
    }
    let given = [(FRESH_HEADER, "new".to_string())];
    assert_eq!(answered(&mut transfer, &asked, 401, &given)["ask"], "draw");

    let asked = arrived(&signed(&mut transfer), Some(10));
    assert_eq!(
        field_value(&asked.headers, FRESH_HEADER).as_deref(),
        Some("new")
    );
    let native = RequestSigner::new(key())
        .sign_blob(&asked, NOW_S)
        .expect("every field the signature covers");
    assert!(
        native.iter().all(|field| asked.headers.contains(field)),
        "{native:?} is not among {:?}",
        asked.headers
    );

    let body = write_answer(&reference());
    let stated = [(CONTENT_DIGEST_HEADER, content_digest(&body))];
    let read = json!({ "ask": "read" });
    assert_eq!(answered(&mut transfer, &asked, 200, &stated), read);
    for part in [&body[..9], &body[9..]] {
        assert_eq!(read_of(&transfer.take(part).expect("asked")), read);
    }
    assert_eq!(
        read_of(&transfer.ended().expect("asked")),
        json!({
            "done": "uploaded",
            "reference": {
                "handle": HANDLE,
                "size": "10",
                "sha256": "84d89877f0d4041efb6bf91a16f0248f2fd573e6af05c19f96bedb9f882f7882",
            },
        })
    );
    assert!(transfer.ended().is_err(), "it is over");
}

/// D5 and D6: a download that was cut goes on where it stands, and is the blob once its digest is the
/// reference's; one that changed is over for good. Red if a page were told that bytes are whole before
/// they are, or that others are the blob.
#[test]
fn a_download_goes_on_where_it_was_cut_and_proves_the_bytes() {
    let text = json!({
        "handle": HANDLE,
        "size": "10",
        "sha256": hex(&reference().sha256),
        "media_type": "image/png",
    })
    .to_string();
    let of_blob = (REPR_DIGEST_HEADER, digest_field(&reference().sha256));
    let begin = |transfer: &mut BrowserTransfer| {
        let fresh = Some("held".to_string());
        read_of(
            &transfer
                .begin(&settings(Some("7")), fresh)
                .expect("settings"),
        )
    };

    let mut transfer = BrowserTransfer::download(&text).expect("a reference");
    begin(&mut transfer);
    let carry = signed(&mut transfer);
    assert_eq!(carry["url"], alloc::format!("{URL}/{HANDLE}"));
    let asked = arrived(&carry, None);
    assert_eq!(
        field_value(&asked.headers, FRESH_HEADER).as_deref(),
        Some("held")
    );
    answered(&mut transfer, &asked, 200, core::slice::from_ref(&of_blob));
    transfer.take(&BYTES[..4]).expect("asked");
    assert_eq!(read_of(&transfer.ended().expect("asked"))["failed"], "cut");
    assert_eq!(transfer.at(), 4);

    begin(&mut transfer);
    let asked = arrived(&signed(&mut transfer), None);
    assert_eq!(
        field_value(&asked.headers, "Range").as_deref(),
        Some("bytes=4-")
    );
    let part = ("Content-Range", "bytes 4-9/10".to_string());
    answered(&mut transfer, &asked, 206, &[of_blob.clone(), part]);
    transfer.take(&BYTES[4..]).expect("asked");
    let downloaded = json!({ "done": "downloaded" });
    assert_eq!(read_of(&transfer.ended().expect("asked")), downloaded);
    assert_eq!(begin(&mut transfer), downloaded, "every byte is here");

    let mut transfer = BrowserTransfer::download(&text).expect("a reference");
    begin(&mut transfer);
    let asked = arrived(&signed(&mut transfer), None);
    answered(&mut transfer, &asked, 200, &[of_blob]);
    transfer.take(b"0123456780").expect("asked");
    assert_eq!(
        read_of(&transfer.ended().expect("asked"))["failed"],
        "changed"
    );
    assert_eq!(begin(&mut transfer)["failed"], "changed", "it stays so");
}

/// Everything a transfer comes to has a name the page tells it by, and what is no reference and what was
/// not asked for are refused. Red if a page in no incarnation asked its server anything.
#[test]
fn a_page_is_told_why_a_transfer_came_to_nothing() {
    let began = |mut transfer: BrowserTransfer, held| {
        read_of(&transfer.begin(&settings(held), None).expect("settings"))
    };
    let release = || BrowserTransfer::release(HANDLE);
    assert_eq!(began(release(), None)["failed"], "unjoined");
    let other = BrowserTransfer::release("blob:../x");
    assert_eq!(began(other, Some("7"))["failed"], "no-handle");

    let mut transfer = release();
    assert!(transfer.drawn(&[3; NONCE_BYTES], NOW_MS).is_err());
    transfer
        .begin(&settings(Some("7")), None)
        .expect("settings");
    let asked = arrived(&signed(&mut transfer), None);
    let wait = [("Retry-After", "3".to_string())];
    assert_eq!(
        answered(&mut transfer, &asked, 503, &wait),
        json!({
            "failed": "refused",
            "words": "the server refused the transfer with 503",
            "status": 503,
            "retry_after_ms": 3000,
            "proved": true,
        })
    );
    transfer
        .begin(&settings(Some("7")), None)
        .expect("settings");
    let asked = arrived(&signed(&mut transfer), None);
    assert_eq!(
        answered(&mut transfer, &asked, 200, &[]),
        json!({ "done": "released" })
    );
    transfer
        .begin(&settings(Some("7")), None)
        .expect("settings");
    let none = read_of(&transfer.drawn(&[], NOW_MS).expect("asked"));
    assert_eq!(none["failed"], "local", "a page whose source gave nothing");

    for text in [
        "{}".to_string(),
        json!({ "handle": HANDLE, "size": 10, "sha256": "aa".repeat(32) }).to_string(),
        json!({ "handle": HANDLE, "size": "10", "sha256": "AA".repeat(32) }).to_string(),
        json!({ "handle": HANDLE, "size": "10", "sha256": "aa" }).to_string(),
    ] {
        assert!(BrowserTransfer::download(&text).is_err(), "{text}");
    }
}
