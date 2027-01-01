// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The half of a browser node's blob transfers that runs in the page's WebAssembly module
//! (docs/adr/0153, D6; SCE_MESH.md §mesh-22.10): what the module `transfer` decides, handed to the
//! page's script as JSON. The script reads a `File`, sends it with `fetch`, which writes its length,
//! and keeps what a download brings.
//!
//! [`BrowserTransfer`] is one transfer, apart from the client core: a page that does not hold the node's
//! lock makes its own, since the key and the incarnation it is made under are in the store every page
//! of the origin shares (docs/adr/0117, D3 and D5). What each method answers is one JSON object:
//!
//! * `{"ask": "draw", "bytes"}`: draw that many random bytes and read the moment, then
//!   [`BrowserTransfer::drawn`].
//! * `{"ask": "sign", "base"}`: sign the base (standard base64 of its bytes) with the node's key, then
//!   [`BrowserTransfer::signed`].
//! * `{"ask": "carry", "method", "url", "headers"}`: send the request, the body of a `POST` being the
//!   bytes that were counted, then [`BrowserTransfer::answered`] with the head of the answer.
//! * `{"ask": "read"}`: give what the answer carries to [`BrowserTransfer::take`] as it arrives, then
//!   [`BrowserTransfer::ended`]. What a download takes is not proved before that.
//! * `{"done": "uploaded", "reference"}`, `{"done": "downloaded"}`, `{"done": "released"}`: the transfer was
//!   made. A reference is an object of `handle`, `size` (the text of its digits) and `sha256` (64
//!   hexadecimal digits), as an event of the page carries one.
//! * `{"failed", "words"}`: it came to nothing, for the reason `failed` names ([`failure`]). A download
//!   may be begun again, and goes on where it stands, but after `changed`, which it then says again.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use serde_json::{json, Value};
use sha2::{Digest as _, Sha256};

use sce_rust_crypto::blobs::Reference;
use sce_rust_crypto::ed25519::SIGNATURE_BYTES;
use sce_rust_crypto::hex;

use super::{millis, moment_of, read_pairs, read_settings, BrowserError, Given};
use crate::https::blobs::{CONTENT_LENGTH_HEADER, MAX_ANSWER_BYTES};
use crate::https::signature::{
    draw_nonce, field_value, BlobAsk, RequestKey, UnsignedRequest, NONCE_BYTES,
};
use crate::https::transfer::{BlobFailure, Judged, Received, Standing, Transfer, Wanted};

/// One transfer of a blob between a page and its server.
pub struct BrowserTransfer {
    moves: Moves,
    asking: Option<Asking>,
    /// What ended it for good.
    over: Option<BlobFailure>,
}

/// What the transfer is for, and how far it came.
enum Moves {
    Upload {
        size: u64,
        hash: Sha256,
        /// The digest the head of the answer states of its body, and the body.
        digest: Option<[u8; 32]>,
        answer: Vec<u8>,
    },
    Download(Received),
    Release {
        handle: String,
    },
}

/// One request, from its nonce to the head of its answer.
struct Asking {
    transfer: Transfer,
    key: RequestKey,
    unsigned: Option<(String, BlobAsk, UnsignedRequest)>,
}

impl BrowserTransfer {
    /// An upload, whose bytes are counted first ([`Self::counted`]).
    pub fn upload() -> Self {
        Self::of(Moves::Upload {
            size: 0,
            hash: Sha256::new(),
            digest: None,
            answer: Vec::new(),
        })
    }

    /// A download of the blob `reference` names, a JSON object of its `handle`, `size` and `sha256`; what
    /// else it says is not read.
    pub fn download(reference: &str) -> Result<Self, BrowserError> {
        let reference = read_reference(reference).ok_or_else(|| {
            BrowserError::Input("the reference names no blob by its handle, size and sha256".into())
        })?;
        Ok(Self::of(Moves::Download(Received::new(reference))))
    }

    /// The end of the client's hold of `handle`.
    pub fn release(handle: &str) -> Self {
        Self::of(Moves::Release {
            handle: handle.to_string(),
        })
    }

    fn of(moves: Moves) -> Self {
        BrowserTransfer {
            moves,
            asking: None,
            over: None,
        }
    }

    /// Count `bytes`, the next of those the page is to upload: a request declares their length and their
    /// digest before the first of them leaves.
    pub fn counted(&mut self, bytes: &[u8]) {
        if let Moves::Upload { size, hash, .. } = &mut self.moves {
            *size += bytes.len() as u64;
            hash.update(bytes);
        }
    }

    /// How many bytes of a download are taken.
    pub fn at(&self) -> u64 {
        match &self.moves {
            Moves::Download(received) => received.at(),
            Moves::Upload { .. } | Moves::Release { .. } => 0,
        }
    }

    /// Ask, as the node whose settings are `settings` ([`BrowserClient::start`](super::BrowserClient::start)
    /// reads them), `kept` being what the page's store holds of its membership now. `fresh` is the last
    /// value of the freshness step its server gave it, if the page knows one: without it the server
    /// gives one at the cost of a request.
    pub fn begin(&mut self, settings: &str, fresh: Option<String>) -> Result<String, BrowserError> {
        let (core, key, _) = read_settings(settings)?;
        if let Some(over) = &self.over {
            return Ok(failed(over));
        }
        let wanted = match &mut self.moves {
            Moves::Upload {
                size, hash, answer, ..
            } => {
                answer.clear();
                Wanted::Upload {
                    size: *size,
                    sha256: hash.clone().finalize().into(),
                }
            }
            Moves::Download(received) if received.at() > 0 && received.end().is_ok() => {
                return Ok(done("downloaded"));
            }
            Moves::Download(received) => received.wanted(),
            Moves::Release { handle } => Wanted::Release {
                handle: handle.clone(),
            },
        };
        let standing = Standing {
            incarnation: core.kept.as_ref().and_then(|kept| kept.incarnation),
            fresh,
        };
        Ok(match Transfer::new(core.way(), standing, wanted) {
            Ok(transfer) => {
                self.asking = Some(Asking {
                    transfer,
                    key,
                    unsigned: None,
                });
                draw()
            }
            Err(failure) => self.fail(failure),
        })
    }

    /// The page drew `random` (empty when its source gave nothing) and read `moment_ms`, in
    /// milliseconds since the Unix epoch.
    pub fn drawn(&mut self, random: &[u8], moment_ms: f64) -> Result<String, BrowserError> {
        let asking = self.asking.as_mut().ok_or_else(not_asked)?;
        let Some(nonce) = draw_nonce(&mut Given(random)) else {
            return Ok(self.fail(local("no random bytes could be drawn")));
        };
        let (url, asked) = asking.transfer.request(nonce);
        let created = i64::try_from(moment_of(moment_ms).as_secs()).unwrap_or(i64::MAX);
        let Some(unsigned) = asking.key.prepare_blob(&asked, created) else {
            return Ok(self.fail(local("the request could not be signed")));
        };
        let base = STANDARD.encode(unsigned.base());
        asking.unsigned = Some((url, asked, unsigned));
        Ok(json!({ "ask": "sign", "base": base }).to_string())
    }

    /// The node's key signed the base: `signature` is its 64 bytes, or empty when the key could not sign.
    pub fn signed(&mut self, signature: &[u8]) -> Result<String, BrowserError> {
        let (url, asked, unsigned) = self
            .asking
            .as_mut()
            .and_then(|asking| asking.unsigned.take())
            .ok_or_else(not_asked)?;
        if signature.len() != SIGNATURE_BYTES {
            return Ok(self.fail(local("the node's key did not sign")));
        }
        // A page may not write the length, and the browser does.
        let headers: Vec<(String, String)> = asked
            .headers
            .into_iter()
            .filter(|(name, _)| name != CONTENT_LENGTH_HEADER)
            .chain(unsigned.fields(signature))
            .collect();
        Ok(json!({
            "ask": "carry",
            "method": asked.method.name(),
            "url": url,
            "headers": headers,
        })
        .to_string())
    }

    /// The request was answered `status`, with `headers`, a JSON array of pairs of a name and a value.
    pub fn answered(&mut self, status: u16, headers: &str) -> Result<String, BrowserError> {
        let headers = read_pairs(headers)?;
        let asking = self.asking.as_mut().ok_or_else(not_asked)?;
        let judged = asking
            .transfer
            .judge(status, &|name| field_value(&headers, name));
        Ok(match judged {
            Judged::Again => draw(),
            Judged::Uploaded { digest: stated } => {
                if let Moves::Upload { digest, .. } = &mut self.moves {
                    *digest = stated;
                }
                read()
            }
            Judged::Bytes => read(),
            Judged::Released => done("released"),
            Judged::Failed(failure) => self.fail(failure),
        })
    }

    /// Take `bytes`, the next of what the answer carries.
    pub fn take(&mut self, bytes: &[u8]) -> Result<String, BrowserError> {
        if self.asking.is_none() {
            return Err(not_asked());
        }
        let taken = match &mut self.moves {
            Moves::Download(received) => received.take(bytes),
            Moves::Upload { answer, .. } if answer.len() + bytes.len() <= MAX_ANSWER_BYTES => {
                answer.extend_from_slice(bytes);
                Ok(())
            }
            Moves::Upload { .. } | Moves::Release { .. } => Err(BlobFailure::Unproved),
        };
        Ok(match taken {
            Ok(()) => read(),
            Err(failure) => self.fail(failure),
        })
    }

    /// The answer ended, as its length said or before.
    pub fn ended(&mut self) -> Result<String, BrowserError> {
        let asking = self.asking.take().ok_or_else(not_asked)?;
        let ended = match &self.moves {
            Moves::Download(received) => received.end().map(|()| done("downloaded")),
            Moves::Upload { digest, answer, .. } => {
                asking.transfer.uploaded(*digest, answer).map(|reference| {
                    json!({ "done": "uploaded", "reference": written(&reference) }).to_string()
                })
            }
            Moves::Release { .. } => Err(BlobFailure::Unproved),
        };
        Ok(ended.unwrap_or_else(|failure| self.fail(failure)))
    }

    fn fail(&mut self, failure: BlobFailure) -> String {
        self.asking = None;
        let text = failed(&failure);
        if failure == BlobFailure::Changed {
            self.over = Some(failure);
        }
        text
    }
}

fn draw() -> String {
    json!({ "ask": "draw", "bytes": NONCE_BYTES }).to_string()
}

fn read() -> String {
    json!({ "ask": "read" }).to_string()
}

fn done(what: &str) -> String {
    json!({ "done": what }).to_string()
}

fn local(words: &str) -> BlobFailure {
    BlobFailure::Local(words.to_string())
}

fn not_asked() -> BrowserError {
    BrowserError::Input("the transfer asked for nothing of that".to_string())
}

fn failed(failure: &BlobFailure) -> String {
    let mut told = json!({ "failed": name_of(failure), "words": failure.to_string() });
    if let BlobFailure::Refused {
        status,
        retry_after,
        proved,
    } = failure
    {
        told["status"] = json!(status);
        told["retry_after_ms"] = json!(retry_after.map(millis));
        told["proved"] = json!(proved);
    }
    told.to_string()
}

/// The name the page knows a failure by. That of a `refused` comes with the `status`, the
/// `retry_after_ms` the answer asked for, `null` for none, and whether the server `proved` it.
fn name_of(failure: &BlobFailure) -> &'static str {
    match failure {
        BlobFailure::NoHandle => "no-handle",
        BlobFailure::NoMember => "unjoined",
        BlobFailure::Refused { .. } => "refused",
        BlobFailure::Unproved => "unproved",
        BlobFailure::Changed => "changed",
        BlobFailure::Cut => "cut",
        BlobFailure::Local(_) => "local",
        BlobFailure::Transport(_) => "unreachable",
    }
}

/// `reference` as an event of the page carries it: the wire form of `sce:std/host/blob_ref.scxml`, but for
/// what the page says of the bytes.
fn written(reference: &Reference) -> Value {
    json!({
        "handle": reference.handle,
        "size": reference.size.to_string(),
        "sha256": hex(&reference.sha256),
    })
}

fn read_reference(text: &str) -> Option<Reference> {
    let value: Value = serde_json::from_str(text).ok()?;
    let member = |name: &str| value.get(name).and_then(Value::as_str);
    Some(Reference {
        handle: member("handle")?.to_string(),
        size: super::digits_of(member("size")?).ok()?,
        sha256: digest_of(member("sha256")?)?,
    })
}

/// The 32 bytes `text` spells in lower-case hexadecimal digits.
fn digest_of(text: &str) -> Option<[u8; 32]> {
    let digits = text.as_bytes();
    if digits.len() != 64 {
        return None;
    }
    let value = |digit: u8| match digit {
        b'0'..=b'9' => Some(digit - b'0'),
        b'a'..=b'f' => Some(digit - b'a' + 10),
        _ => None,
    };
    let mut digest = [0; 32];
    for (byte, &[high, low]) in digest.iter_mut().zip(digits.as_chunks::<2>().0) {
        *byte = value(high)? << 4 | value(low)?;
    }
    Some(digest)
}

#[cfg(test)]
mod tests;
