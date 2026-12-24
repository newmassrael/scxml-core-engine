// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The key every attempt of an outbound exchange carries (ADR 0150, D6; docs/SCE_HOST_FEATURES.md,
//! section 5).
//!
//! A request a document states the server takes an idempotency key for carries the field
//! `Idempotency-Key` (`draft-ietf-httpapi-idempotency-key-header-07`): a String of RFC 9651
//! holding the base64url (RFC 4648 section 5), without padding, of the HMAC-SHA-256, under the
//! key ring's idempotency key ([`crate::keyring::Keyring::idempotency_tag`]), of the
//! deterministic CBOR array `[session id, incarnation, invoke id, start]`
//! ([`crate::credential::identity_array`]): the identity of the invocation. Every attempt of one
//! invocation sends one key, a restore that starts it again under its number sends it again,
//! another start sends another, and another session never sends it; the key names no session to
//! the server, since the tag reveals nothing of what it tags to one who does not hold the key.
//!
//! An exchange the call of a seam makes for the entry of a journal it carries out (ADR 0243, D6)
//! is named by the entry, the array `["fact", store identity, position, machine, seam, operation]`,
//! so every start of the call for the entry sends one key, a session made again's as well. The
//! engine hands the world of a call its identity as these bytes
//! (`sce_rust_runtime::seam_call_identity`), and [`operation_of`] reads them back.

use base64ct::{Base64UrlUnpadded, Encoding as _};
use sce_forge_runtime::cbor::{
    read_array_len, read_bytes_exact, read_text, read_uint, write_array_head, write_text,
    write_uint,
};
use sce_forge_runtime::codec::{SceCursor, VecSink};
use sce_rust_session_store::{FactIdentity, KeptIdentity, OperationIdentity};

use crate::cose::put;
use crate::credential::identity_array;
use crate::keyring::{KeyError, Keyring};
use crate::random::RandomSource;

/// The name of the field a keyed request carries its key in.
pub const IDEMPOTENCY_KEY_FIELD: &str = "Idempotency-Key";

/// The first member of the identity of a call made for the entry of a journal, which no session id
/// begins an array of that length by.
const FACT: &str = "fact";

/// The message whose tag is the key of the operation `identity`: the array that names it, with
/// nothing after it.
pub fn idempotency_message(identity: &OperationIdentity<'_>) -> Vec<u8> {
    match identity {
        OperationIdentity::Invocation(invocation) => identity_array(invocation, &[]),
        OperationIdentity::Fact(fact) => fact_array(fact),
    }
}

/// The deterministic CBOR array of the identity of a call made for the entry of a journal.
fn fact_array(fact: &FactIdentity<'_>) -> Vec<u8> {
    let mut message = Vec::new();
    let mut w = VecSink::new(&mut message);
    put(write_array_head(&mut w, 6));
    put(write_text(&mut w, FACT));
    put(write_text(&mut w, fact.store));
    put(write_uint(&mut w, fact.position));
    put(write_text(&mut w, fact.machine));
    put(write_text(&mut w, fact.seam));
    put(write_text(&mut w, fact.operation));
    message
}

/// The operation `message` names, as [`idempotency_message`] writes one and the engine hands it to
/// the world of a call of a seam: three members or four an invocation's, six a call's made for the
/// entry of a journal; `None` for bytes that name none.
pub fn operation_of(message: &[u8]) -> Option<KeptIdentity> {
    let mut c = SceCursor::new(message);
    let members = read_array_len(&mut c).ok()?;
    let first = read_text(&mut c, None).ok()?.to_string();
    let identity = match members {
        3 | 4 => KeptIdentity::Invocation {
            session: first,
            incarnation: if members == 4 {
                Some(<[u8; 16]>::try_from(read_bytes_exact(&mut c, 16).ok()?).ok()?)
            } else {
                None
            },
            invoke: read_text(&mut c, None).ok()?.to_string(),
            start: read_uint(&mut c).ok()?,
        },
        6 if first == FACT => KeptIdentity::Fact {
            store: read_text(&mut c, None).ok()?.to_string(),
            position: read_uint(&mut c).ok()?,
            machine: read_text(&mut c, None).ok()?.to_string(),
            seam: read_text(&mut c, None).ok()?.to_string(),
            operation: read_text(&mut c, None).ok()?.to_string(),
        },
        _ => return None,
    };
    (c.remaining() == 0).then_some(identity)
}

/// The value of the field [`IDEMPOTENCY_KEY_FIELD`] every attempt of the operation `identity`
/// carries: the RFC 9651 String, in double quotes, of the base64url without padding of its tag
/// under the idempotency key of `keyring`, which is drawn from `random` at `now_ms` when the
/// store holds none. Its 43 digits are of the base64url alphabet, which a String holds as written.
pub fn idempotency_key(
    keyring: &Keyring,
    identity: &OperationIdentity<'_>,
    now_ms: u64,
    random: &mut dyn RandomSource,
) -> Result<String, KeyError> {
    let tag = keyring.idempotency_tag(&idempotency_message(identity), now_ms, random)?;
    Ok(format!("\"{}\"", Base64UrlUnpadded::encode_string(&tag)))
}

#[cfg(test)]
mod tests {
    use sce_rust_session_store::Identity;

    use super::*;
    use crate::mac::hmac_sha256;
    use crate::random::ScriptedRandom;

    /// The key of an identity is the String of the base64url of its tag under the key the ring
    /// drew, one key for every attempt of the invocation and another for another start or another
    /// incarnation. Red if the field were spelled from another message, padded, or unquoted.
    #[test]
    fn an_invocation_carries_one_key_and_another_invocation_another() {
        let keyring = Keyring::in_memory();
        let drawn = [0x5A; 32];
        let first = Identity {
            session: "s-1",
            incarnation: Some(&[1; 16]),
            invoke: "post",
            start: 1,
        };
        let mut random = ScriptedRandom::new();
        random.set(&drawn);
        let key = idempotency_key(&keyring, &first.into(), 7, &mut random).expect("the first key");
        assert_eq!(random.queued(), 0, "the key's 32 bytes were drawn");
        let tag = hmac_sha256(&drawn, &identity_array(&first, &[]));
        assert_eq!(
            key,
            format!("\"{}\"", Base64UrlUnpadded::encode_string(&tag))
        );
        assert_eq!(key.len(), 45, "43 digits in double quotes");
        assert!(!key.contains('='), "without padding");
        assert_eq!(
            idempotency_key(&keyring, &first.into(), 8, &mut ScriptedRandom::new())
                .expect("the same invocation again"),
            key,
            "every attempt of one invocation sends one key, the key drawn once"
        );
        let next = Identity { start: 2, ..first };
        assert_ne!(
            idempotency_key(&keyring, &next.into(), 8, &mut ScriptedRandom::new())
                .expect("another"),
            key
        );
        let made_again = Identity {
            incarnation: Some(&[2; 16]),
            ..first
        };
        assert_ne!(
            idempotency_key(&keyring, &made_again.into(), 8, &mut ScriptedRandom::new())
                .expect("another incarnation"),
            key
        );
    }

    /// The identity of the call `create` of the seam `tracker` the machine `order_out` makes for
    /// the entry at `position`.
    fn carried(position: u64) -> FactIdentity<'static> {
        FactIdentity {
            store: "s",
            position,
            machine: "order_out",
            seam: "tracker",
            operation: "create",
        }
    }

    /// ADR 0243, D6: the key of a call made for the entry of a journal is drawn from the entry and
    /// the call, so another entry and another operation carry another. Red if a member of the
    /// identity is left out of the message.
    #[test]
    fn a_call_made_for_an_entry_carries_the_entrys_key() {
        let keyring = Keyring::in_memory();
        let mut random = ScriptedRandom::new();
        random.set(&[0x5A; 32]);
        let mut key = |fact: FactIdentity<'_>| {
            idempotency_key(&keyring, &fact.into(), 7, &mut random).expect("a key")
        };
        let first = key(carried(7));
        assert_eq!(key(carried(7)), first, "one key for every start");
        for other in [
            carried(8),
            FactIdentity {
                store: "t",
                ..carried(7)
            },
            FactIdentity {
                machine: "invoice_out",
                ..carried(7)
            },
            FactIdentity {
                seam: "ledger",
                ..carried(7)
            },
            FactIdentity {
                operation: "post",
                ..carried(7)
            },
        ] {
            assert_ne!(key(other), first, "{other:?}");
        }
    }

    /// The bytes the engine hands a world read back as the operation they name, of either form,
    /// and bytes that name none are none. Red if a member is read out of its place, or bytes after
    /// the array are passed over.
    #[test]
    fn an_operation_is_read_back_from_its_identity() {
        let incarnation = [7; 16];
        let mut named: Vec<OperationIdentity<'_>> = vec![carried(300).into()];
        named.extend([None, Some(&incarnation)].map(|incarnation| {
            OperationIdentity::Invocation(Identity {
                session: "fact",
                incarnation,
                invoke: "post",
                start: 300,
            })
        }));
        for identity in named {
            let message = idempotency_message(&identity);
            assert_eq!(
                operation_of(&message).as_ref().map(KeptIdentity::identity),
                Some(identity)
            );
            let mut longer = message.clone();
            longer.push(0);
            assert_eq!(operation_of(&longer), None, "bytes past the array");
            assert_eq!(operation_of(&message[..message.len() - 1]), None, "cut");
        }
        assert_eq!(operation_of(b""), None);
        assert_eq!(operation_of(&[0x81, 0x61, b's']), None, "one member");
    }
}
