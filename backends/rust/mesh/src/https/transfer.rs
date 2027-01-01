// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The client's half of the blob routes (docs/adr/0153, D6; SCE_MESH.md section 22.10), as far as
//! it moves nothing: [`Transfer`] makes the request a shell signs and carries, and judges the head
//! of its answer; [`Received`] holds the bytes of a download to the reference they were asked by.
//! Both shells of the client run it, as both run the core of its exchanges (docs/adr/0117, D1).
//!
//! A transfer is apart from the client's exchanges: it holds up neither lane, and what the server
//! answers it says nothing of the client's readiness or its membership.

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::fmt;
use core::time::Duration;

use sce_rust_crypto::blobs::Reference;
use sce_rust_crypto::cose::TrustedKey;
use sha2::{Digest as _, Sha256};

use super::blobs::{
    content_range, is_handle, read_answer, BlobMethod, BLOBS_SEGMENT, BYTES_TYPE,
    CONTENT_LENGTH_HEADER, CONTENT_RANGE_HEADER, RANGE_HEADER, REPR_DIGEST_HEADER,
};
use super::freshness::FRESH_HEADER;
use super::signature::{
    digest_field, sha256_of_field, verify_blob_answer, BlobAsk, CONTENT_DIGEST_HEADER, NONCE_HEADER,
};
use super::{entity_tag, read_retry_after, HttpsFailure, RetryAfter, IF_MATCH_HEADER};

/// Why a transfer of a blob came to nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlobFailure {
    /// The handle is not one a server gives: nothing was asked.
    NoHandle,
    /// The client is an instance of an open machine and stands under no incarnation now: nothing
    /// was asked. It may once it joined ([`LinkEvent::Ready`](super::LinkEvent::Ready)).
    NoMember,
    /// The server answered `status`, and asks to be left alone for `retry_after` where it says so.
    /// `proved` is whether its signature covers the answer, for a client that verifies what its
    /// server sends: one that is not may be an intermediary's.
    Refused {
        status: u16,
        retry_after: Option<Duration>,
        proved: bool,
    },
    /// An answer that says the transfer was made, with no signature of the server's, or without what
    /// such an answer carries.
    Unproved,
    /// What arrived is not what the reference names, or the server holds the upload as another.
    Changed,
    /// The answer ended before the bytes it said: the server found a chunk of the blob changed, or
    /// the connection went. The same download may be asked to go on where it stands.
    Cut,
    /// The client's own source or destination of the bytes failed.
    Local(String),
    /// No answer came.
    Transport(HttpsFailure),
}

impl fmt::Display for BlobFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BlobFailure::NoHandle => f.write_str("the handle is not one a server gives"),
            BlobFailure::NoMember => f.write_str("the instance stands under no incarnation"),
            BlobFailure::Refused { status, proved, .. } => {
                let by = if *proved {
                    "the server"
                } else {
                    "an answer nobody signed"
                };
                write!(f, "{by} refused the transfer with {status}")
            }
            BlobFailure::Unproved => f.write_str("no answer of the server's proves the transfer"),
            BlobFailure::Changed => f.write_str("the bytes are not those of the reference"),
            BlobFailure::Cut => f.write_str("the blob ended before its length"),
            BlobFailure::Local(words) => f.write_str(words),
            BlobFailure::Transport(failure) => failure.fmt(f),
        }
    }
}

impl core::error::Error for BlobFailure {}

/// How a client reaches its server's blobs: what of its binding every transfer shares.
#[derive(Debug, Clone)]
pub(super) struct Way {
    /// The URL of the client's exchanges, and the same as a signature covers it.
    pub(super) url: String,
    pub(super) target_uri: String,
    /// The `Authorization` header, when the credential is one.
    pub(super) authorization: Option<String>,
    /// Whether the client signs its requests.
    pub(super) signs: bool,
    /// The keys an answer is verified under, when the client verifies any.
    pub(super) verify: Option<Vec<TrustedKey>>,
    /// Whether the client is an instance of an open machine.
    pub(super) instance: bool,
}

/// What a transfer takes of the client's exchanges as it begins: the incarnation the client stands
/// under, and the last value of the freshness step its server gave it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Standing {
    pub(super) incarnation: Option<u64>,
    pub(super) fresh: Option<String>,
}

/// What a client asks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Wanted {
    /// That the server take in the `size` bytes whose SHA-256 is `sha256`.
    Upload { size: u64, sha256: [u8; 32] },
    /// The bytes of `reference` from `offset` on, which a download that was cut before goes on at.
    Download { reference: Reference, offset: u64 },
    /// That its hold of `handle` end.
    Release { handle: String },
}

/// One transfer, from its request to the judgement of its answer. It moves nothing: a shell gives it
/// a nonce, signs the request it makes where the client signs, and carries it.
#[derive(Debug, Clone)]
pub(super) struct Transfer {
    way: Way,
    standing: Standing,
    wanted: Wanted,
    /// The request the answer is judged by.
    asked: Option<BlobAsk>,
    /// The server gave a value of the freshness step already, so another refusal is the answer.
    refreshed: bool,
}

/// What the head of an answer comes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Judged {
    /// Ask again: the request signed a value of the freshness step the server takes no more, and it
    /// gave the one to sign.
    Again,
    /// The upload was taken in: the body is the reference, of this digest where the head states one.
    Uploaded {
        digest: Option<[u8; 32]>,
    },
    /// The bytes follow, from the one asked for on.
    Bytes,
    /// The client's hold ended.
    Released,
    Failed(BlobFailure),
}

impl Transfer {
    pub(super) fn new(way: Way, standing: Standing, wanted: Wanted) -> Result<Self, BlobFailure> {
        if way.instance && standing.incarnation.is_none() {
            return Err(BlobFailure::NoMember);
        }
        match &wanted {
            Wanted::Download {
                reference: Reference { handle, .. },
                ..
            }
            | Wanted::Release { handle } => {
                if !is_handle(handle) {
                    return Err(BlobFailure::NoHandle);
                }
            }
            Wanted::Upload { .. } => {}
        }
        Ok(Transfer {
            way,
            standing,
            wanted,
            asked: None,
            refreshed: false,
        })
    }

    /// The request of `nonce`, but for the fields that sign it, and the URL it goes to. It names its
    /// length among its headers, since a signature covers it; who carries the request writes that
    /// header itself.
    pub(super) fn request(&mut self, nonce: String) -> (String, BlobAsk) {
        let mut headers = Vec::new();
        let mut say = |name: &str, value: String| headers.push((name.to_string(), value));
        let (method, under) = match &self.wanted {
            Wanted::Upload { size, sha256 } => {
                say("Content-Type", BYTES_TYPE.to_string());
                say(CONTENT_LENGTH_HEADER, size.to_string());
                say(CONTENT_DIGEST_HEADER, digest_field(sha256));
                (BlobMethod::Upload, String::new())
            }
            Wanted::Download { reference, offset } => {
                if *offset > 0 {
                    say(RANGE_HEADER, alloc::format!("bytes={offset}-"));
                }
                (
                    BlobMethod::Download,
                    alloc::format!("/{}", reference.handle),
                )
            }
            Wanted::Release { handle } => (BlobMethod::Release, alloc::format!("/{handle}")),
        };
        if let Some(incarnation) = self.standing.incarnation {
            say(IF_MATCH_HEADER, entity_tag(incarnation));
        }
        if self.way.signs {
            if let Some(fresh) = &self.standing.fresh {
                say(FRESH_HEADER, fresh.clone());
            }
        }
        if let Some(authorization) = &self.way.authorization {
            say("Authorization", authorization.clone());
        }
        say(NONCE_HEADER, nonce);
        let asked = BlobAsk {
            method,
            target_uri: alloc::format!("{}/{BLOBS_SEGMENT}{under}", self.way.target_uri),
            headers,
        };
        self.asked = Some(asked.clone());
        (
            alloc::format!("{}/{BLOBS_SEGMENT}{under}", self.way.url),
            asked,
        )
    }

    /// Whether its request is signed by the client's key.
    pub(super) fn signs(&self) -> bool {
        self.way.signs
    }

    /// What an answer of `status`, whose headers `field` reads, comes to.
    pub(super) fn judge(&mut self, status: u16, field: &dyn Fn(&str) -> Option<String>) -> Judged {
        let Some(asked) = self.asked.take() else {
            return Judged::Failed(BlobFailure::Unproved);
        };
        let proved = match &self.way.verify {
            Some(trusted) => verify_blob_answer(trusted, status, field, &asked).is_ok(),
            None => true,
        };
        let made = matches!(
            (&self.wanted, status),
            (_, 200) | (Wanted::Download { .. }, 206)
        );
        if !made {
            return self.refused(status, field, proved);
        }
        if !proved {
            return Judged::Failed(BlobFailure::Unproved);
        }
        match &self.wanted {
            Wanted::Upload { .. } => Judged::Uploaded {
                digest: field(CONTENT_DIGEST_HEADER).and_then(|value| sha256_of_field(&value)),
            },
            Wanted::Release { .. } => Judged::Released,
            Wanted::Download { reference, offset } => {
                // The server may answer a range with the whole, whose first bytes the client has.
                let rest = reference.size.saturating_sub(*offset);
                let as_asked = if status == 206 {
                    rest > 0
                        && field(CONTENT_RANGE_HEADER)
                            == Some(content_range(*offset, rest, reference.size))
                } else {
                    *offset == 0
                };
                let named = field(REPR_DIGEST_HEADER).and_then(|value| sha256_of_field(&value));
                match named {
                    None => Judged::Failed(BlobFailure::Unproved),
                    Some(named) if !as_asked || named != reference.sha256 => {
                        Judged::Failed(BlobFailure::Changed)
                    }
                    Some(_) => Judged::Bytes,
                }
            }
        }
    }

    fn refused(
        &mut self,
        status: u16,
        field: &dyn Fn(&str) -> Option<String>,
        proved: bool,
    ) -> Judged {
        // docs/adr/0117, D4: a request refused for its freshness is given the value to sign.
        let given = (status == 401 && self.way.signs && proved && !self.refreshed)
            .then(|| field(FRESH_HEADER))
            .flatten();
        if given.is_some() {
            self.refreshed = true;
            self.standing.fresh = given;
            return Judged::Again;
        }
        let retry_after = field("Retry-After")
            .and_then(|value| read_retry_after(&value))
            .and_then(|asked| match asked {
                RetryAfter::Delay(wait) => Some(wait),
                // The server of the binding asks for seconds, and the core of a client has no clock.
                RetryAfter::Date(_) => None,
            });
        Judged::Failed(BlobFailure::Refused {
            status,
            retry_after,
            proved,
        })
    }

    /// The reference the body `bytes` of an upload's answer grants, whose digest the head stated as
    /// `digest`. A signature covers the head alone, so the body is held to it.
    pub(super) fn uploaded(
        &self,
        digest: Option<[u8; 32]>,
        bytes: &[u8],
    ) -> Result<Reference, BlobFailure> {
        let held = match digest {
            Some(digest) => digest == <[u8; 32]>::from(Sha256::digest(bytes)),
            None => self.way.verify.is_none(),
        };
        let reference = read_answer(bytes)
            .filter(|_| held)
            .ok_or(BlobFailure::Unproved)?;
        match &self.wanted {
            Wanted::Upload { size, sha256 }
                if (reference.size, &reference.sha256) == (*size, sha256) =>
            {
                Ok(reference)
            }
            _ => Err(BlobFailure::Changed),
        }
    }
}

/// The bytes of a download as they arrive, over as many answers as it takes, held to the size and the
/// digest of the reference.
#[derive(Debug, Clone)]
pub(super) struct Received {
    reference: Reference,
    at: u64,
    hash: Sha256,
}

impl Received {
    pub(super) fn new(reference: Reference) -> Self {
        Received {
            reference,
            at: 0,
            hash: Sha256::new(),
        }
    }

    /// What asks for the bytes that are not here yet.
    pub(super) fn wanted(&self) -> Wanted {
        Wanted::Download {
            reference: self.reference.clone(),
            offset: self.at,
        }
    }

    /// How many bytes are here.
    pub(super) fn at(&self) -> u64 {
        self.at
    }

    /// Count `bytes`, the next to come, in. They are unproved until [`Self::end`].
    pub(super) fn take(&mut self, bytes: &[u8]) -> Result<(), BlobFailure> {
        let at = self.at.saturating_add(bytes.len() as u64);
        if at > self.reference.size {
            return Err(BlobFailure::Changed);
        }
        self.at = at;
        self.hash.update(bytes);
        Ok(())
    }

    /// An answer ended: whether every byte is here, and they are the blob's.
    pub(super) fn end(&self) -> Result<(), BlobFailure> {
        if self.at < self.reference.size {
            return Err(BlobFailure::Cut);
        }
        if <[u8; 32]>::from(self.hash.clone().finalize()) != self.reference.sha256 {
            return Err(BlobFailure::Changed);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::blobs::write_answer;
    use super::super::signature::{content_digest, field_value, ResponseSigner};
    use super::super::ETAG_HEADER;
    use super::*;
    use sce_rust_crypto::ed25519::KeyPair;

    const HANDLE: &str = "blob:00112233445566778899aabbccddeeff";
    const BYTES: &[u8] = b"0123456789";

    fn reference() -> Reference {
        Reference {
            handle: HANDLE.to_string(),
            size: BYTES.len() as u64,
            sha256: Sha256::digest(BYTES).into(),
        }
    }

    fn signer() -> ResponseSigner {
        ResponseSigner::new("server-2026", KeyPair::from_seed(&[3; 32]))
    }

    /// An instance that signs its requests and verifies what it is answered.
    fn way() -> Way {
        let url = "https://cal.example/sce-mesh/2/desk/a1".to_string();
        Way {
            target_uri: url.clone(),
            url,
            authorization: None,
            signs: true,
            verify: Some(alloc::vec![TrustedKey {
                id: "server-2026".to_string(),
                public_key: KeyPair::from_seed(&[3; 32]).public_key(),
            }]),
            instance: true,
        }
    }

    fn standing() -> Standing {
        Standing {
            incarnation: Some(7),
            fresh: Some("old".to_string()),
        }
    }

    fn upload() -> Wanted {
        Wanted::Upload {
            size: BYTES.len() as u64,
            sha256: reference().sha256,
        }
    }

    fn from(offset: u64) -> Wanted {
        Wanted::Download {
            reference: reference(),
            offset,
        }
    }

    /// What `transfer` makes of an answer of `status` with `fields`, signed for its request when
    /// `signed` says so.
    fn answered(
        transfer: &mut Transfer,
        status: u16,
        fields: &[(&str, String)],
        signed: bool,
    ) -> Judged {
        let (_, asked) = transfer.request("AAECAwQFBgcICQoLDA0ODw".to_string());
        let mut headers: Vec<(String, String)> = fields
            .iter()
            .map(|(name, value)| (name.to_string(), value.clone()))
            .collect();
        if signed {
            let signature = signer().sign_blob_answer(status, &headers, &asked);
            headers.extend(signature.expect("a nonce"));
        }
        transfer.judge(status, &|name| field_value(&headers, name))
    }

    fn begun(wanted: Wanted) -> Transfer {
        Transfer::new(way(), standing(), wanted).expect("there is something to ask")
    }

    /// D6: each request says all the server reads of it, and goes to the client's own route.
    #[test]
    fn a_transfer_asks_for_what_is_wanted() {
        let asked = |wanted| begun(wanted).request("n".to_string());
        let (url, ask) = asked(upload());
        assert_eq!(url, "https://cal.example/sce-mesh/2/desk/a1/blobs");
        assert_eq!((ask.method, &ask.target_uri), (BlobMethod::Upload, &url));
        for (name, value) in [
            (CONTENT_LENGTH_HEADER, "10".to_string()),
            (CONTENT_DIGEST_HEADER, content_digest(BYTES)),
            (IF_MATCH_HEADER, entity_tag(7)),
            (FRESH_HEADER, "old".to_string()),
            (NONCE_HEADER, "n".to_string()),
        ] {
            assert_eq!(field_value(&ask.headers, name), Some(value), "{name}");
        }
        let (url, ask) = asked(from(4));
        assert_eq!(
            url,
            alloc::format!("https://cal.example/sce-mesh/2/desk/a1/blobs/{HANDLE}")
        );
        assert_eq!(ask.method, BlobMethod::Download);
        assert_eq!(
            field_value(&ask.headers, RANGE_HEADER).as_deref(),
            Some("bytes=4-")
        );
        assert_eq!(field_value(&asked(from(0)).1.headers, RANGE_HEADER), None);
        let (_, ask) = asked(Wanted::Release {
            handle: HANDLE.to_string(),
        });
        assert_eq!(ask.method, BlobMethod::Release);

        let nobody = Transfer::new(way(), Standing::default(), upload());
        assert_eq!(nobody.err(), Some(BlobFailure::NoMember));
        let release = Wanted::Release {
            handle: "blob:../x".to_string(),
        };
        let other = Transfer::new(way(), standing(), release);
        assert_eq!(other.err(), Some(BlobFailure::NoHandle));
    }

    /// docs/adr/0117, D4: a transfer whose value of the freshness step is taken no more signs the one
    /// it is given, once; only the server gives one. Red if an answer nobody signed makes the client
    /// sign again, or a server that refuses each value is asked for ever.
    #[test]
    fn a_transfer_signs_again_the_value_it_is_given_once() {
        let given = [(FRESH_HEADER, "new".to_string())];
        let mut transfer = begun(upload());
        assert!(matches!(
            answered(&mut transfer, 401, &given, false),
            Judged::Failed(BlobFailure::Refused {
                status: 401,
                proved: false,
                ..
            })
        ));
        let mut transfer = begun(upload());
        assert_eq!(answered(&mut transfer, 401, &given, true), Judged::Again);
        let (_, asked) = transfer.request("n".to_string());
        assert_eq!(
            field_value(&asked.headers, FRESH_HEADER).as_deref(),
            Some("new")
        );
        assert!(matches!(
            answered(&mut transfer, 401, &given, true),
            Judged::Failed(BlobFailure::Refused { proved: true, .. })
        ));
    }

    /// D6: an upload is the server's to grant: the reference is taken from the body its signed head
    /// states the digest of, and names what was sent. Red if an intermediary's answer grants one.
    #[test]
    fn an_upload_is_granted_by_its_server_alone() {
        let body = write_answer(&reference());
        let stated = [(CONTENT_DIGEST_HEADER, content_digest(&body))];
        let mut transfer = begun(upload());
        assert_eq!(
            answered(&mut transfer, 200, &stated, false),
            Judged::Failed(BlobFailure::Unproved)
        );
        let Judged::Uploaded { digest } = answered(&mut transfer, 200, &stated, true) else {
            panic!("the server took it in");
        };
        assert_eq!(transfer.uploaded(digest, &body), Ok(reference()));
        let other = write_answer(&Reference {
            size: 11,
            ..reference()
        });
        assert_eq!(
            transfer.uploaded(digest, &other),
            Err(BlobFailure::Unproved),
            "another body than the one signed"
        );
        let digest = Some(Sha256::digest(&other).into());
        assert_eq!(
            transfer.uploaded(digest, &other),
            Err(BlobFailure::Changed),
            "another blob than the one sent"
        );
        assert_eq!(
            transfer.uploaded(None, &body),
            Err(BlobFailure::Unproved),
            "a body no signature covers"
        );
    }

    /// D6: an answer of bytes is taken where it is of the blob and the part that were asked for.
    #[test]
    fn a_download_takes_the_part_it_asked_for() {
        let of_blob = (REPR_DIGEST_HEADER, digest_field(&reference().sha256));
        let part = |text: &str| (CONTENT_RANGE_HEADER, text.to_string());
        let other = (REPR_DIGEST_HEADER, digest_field(&[0; 32]));
        let changed = Judged::Failed(BlobFailure::Changed);
        for (offset, status, fields, expected) in [
            (0, 200, alloc::vec![of_blob.clone()], Judged::Bytes),
            (
                4,
                206,
                alloc::vec![of_blob.clone(), part("bytes 4-9/10")],
                Judged::Bytes,
            ),
            (
                4,
                206,
                alloc::vec![of_blob.clone(), part("bytes 3-9/10")],
                changed.clone(),
            ),
            (4, 206, alloc::vec![of_blob.clone()], changed.clone()),
            (4, 200, alloc::vec![of_blob.clone()], changed.clone()),
            (0, 200, alloc::vec![other], changed),
            (
                0,
                200,
                alloc::vec![(ETAG_HEADER, "\"x\"".to_string())],
                Judged::Failed(BlobFailure::Unproved),
            ),
        ] {
            let judged = answered(&mut begun(from(offset)), status, &fields, true);
            assert_eq!(judged, expected, "{offset} {status} {fields:?}");
        }
        assert!(matches!(
            answered(
                &mut begun(from(0)),
                503,
                &[("Retry-After", "3".to_string())],
                true
            ),
            Judged::Failed(BlobFailure::Refused {
                status: 503,
                retry_after: Some(wait),
                proved: true,
            }) if wait == Duration::from_secs(3)
        ));
    }

    /// D5: bytes are the blob's once the last is here and their digest is the reference's, over as
    /// many answers as they came in. Red if a byte that changed is not found.
    #[test]
    fn bytes_are_the_blobs_once_all_are_here() {
        let mut received = Received::new(reference());
        received.take(&BYTES[..4]).expect("a part");
        assert_eq!(received.end(), Err(BlobFailure::Cut));
        assert_eq!(received.wanted(), from(4));
        received.take(&BYTES[4..]).expect("the rest");
        assert_eq!(received.end(), Ok(()));
        assert_eq!(
            received.take(&[0]),
            Err(BlobFailure::Changed),
            "one too many"
        );

        let mut received = Received::new(reference());
        received.take(b"0123456780").expect("as many");
        assert_eq!(received.end(), Err(BlobFailure::Changed));
    }
}
