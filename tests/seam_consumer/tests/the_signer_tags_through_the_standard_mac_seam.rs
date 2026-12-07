// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The statechart `documents/signer.scxml` runs through the standard seam
//! `sce:std/crypto/mac.scxml`, which this crate's build script generated with
//! the records and the enumeration it imports, over the body the crate gives
//! (docs/SCE_SEAMS.md, sections 3 to 5; docs/adr/0170, the amendment of
//! 2026-12-07). The host answers the machine's `SignerSeams` with a
//! `MacCaller` of a body over a keystore, the world below the seam.
//!
//! # What is held
//!
//! - Over the crate's body, a key the keystore holds tags the message: the
//!   machine reads the record's outcome from the completion's
//!   `_event.data.outcome` and ends in `signed`, and the world computed the
//!   MAC once, of the key and the message the machine gave.
//! - A key the keystore does not hold is answered by its outcome, which keeps
//!   the contract, and the machine ends in `refused` with no MAC computed.
//! - A body that hands back a tag with a refusal breaks the postcondition the
//!   caller checks after it, and the machine is told `error.seam.contract`.

use sce_portable_bytes::Inline;
use sce_seam_consumer::generated::mac::{
    Mac, MacBytes32, MacBytesMacMessage, MacCaller, MacCalls, MacText64, MacWorld,
};
use sce_seam_consumer::generated::mac_outcome::MacOutcome;
use sce_seam_consumer::generated::mac_tagged::MacTaggedPayload;
use sce_seam_consumer::generated::signer_sm::{
    SignerActions, SignerPolicy, SignerSeams, SignerState,
};
use sce_seam_consumer::keystore_mac::KeystoreMac;

/// The clock a caller times its calls by, in microseconds.
type Clock = Box<dyn FnMut() -> u64>;

/// The world below the seam: a keystore of the keys it tags with, and every
/// key and message it computed a MAC of.
#[derive(Debug, Clone)]
struct Keystore {
    keys: Vec<&'static str>,
    computed: Vec<(String, Vec<u8>)>,
}

/// A stand-in for a MAC, a function of the key and the message alone: each
/// byte of the tag mixes its index, the key's bytes and the message's.
fn toy_mac(key: &[u8], message: &[u8]) -> [u8; 32] {
    let mut tag = [0_u8; 32];
    for (at, byte) in tag.iter_mut().enumerate() {
        let mut mixed = at as u8;
        for (n, k) in key.iter().chain(message).enumerate() {
            mixed = mixed.rotate_left(3) ^ k.wrapping_add(n as u8);
        }
        *byte = mixed;
    }
    tag
}

impl MacWorld for Keystore {
    fn hmac(&mut self, key_id: &MacText64, message: &MacBytesMacMessage) -> MacBytes32 {
        self.computed
            .push((key_id.as_str().to_string(), message.as_slice().to_vec()));
        MacBytes32::from_slice(&toy_mac(key_id.as_str().as_bytes(), message.as_slice()))
            .expect("a tag of 32 bytes")
    }

    fn key(&mut self, key_id: &MacText64) -> MacOutcome {
        if key_id.as_str().is_empty() {
            MacOutcome::InvalidArgument
        } else if self.keys.iter().any(|held| *held == key_id.as_str()) {
            MacOutcome::Tagged
        } else {
            MacOutcome::UnknownKey
        }
    }
}

/// A body that answers the world's outcome with a tag of one byte whatever
/// the outcome: one the seam's postcondition refuses for any outcome but
/// `tagged`, run here for what the checked caller makes of it.
#[derive(Debug)]
struct Leaking;

impl<W: MacWorld> Mac<W> for Leaking {
    fn tag(
        &mut self,
        world: &mut W,
        key_id: &MacText64,
        _message: &MacBytesMacMessage,
    ) -> MacTaggedPayload<Inline> {
        MacTaggedPayload {
            outcome: world.key(key_id),
            tag: MacBytes32::from_slice(&[1]).expect("a tag of one byte"),
        }
    }
}

/// The machine's host: the checked caller of the seam it imports as `mac`.
struct Host<T: Mac<Keystore>> {
    mac: MacCaller<T, Keystore, Clock>,
}

impl<T: Mac<Keystore>> SignerSeams for Host<T> {
    fn mac(&mut self) -> &mut dyn MacCalls {
        &mut self.mac
    }
}

impl<T: Mac<Keystore> + 'static> SignerActions for Host<T> {}

/// The machine over `body` and a keystore of `keys`, run until it ends: the
/// final state it ended in, and the world as it was left.
fn run<T: Mac<Keystore> + 'static>(
    body: T,
    keys: Vec<&'static str>,
) -> (Option<SignerState>, Keystore) {
    let world = Keystore {
        keys,
        computed: Vec::new(),
    };
    let still: Clock = Box::new(|| 0_u64);
    let host = Host {
        mac: MacCaller::new(body, world, still),
    };
    let mut engine = sce_rust_runtime::Engine::new(SignerPolicy::new(host));
    assert!(engine.initialize().is_ok(), "the machine starts");
    // The call `signing` makes as it is entered answers on the external
    // queue; what follows it is one macrostep.
    for _ in 0..4 {
        if engine.is_in_final_state() {
            break;
        }
        engine.step();
    }
    let world = engine.policy().actions().mac.world().clone();
    (engine.terminal_state(), world)
}

/// Over the crate's body, a key the keystore holds tags the message, and the
/// machine reads the outcome field of the record the operation answered. Red
/// if the start site does not carry the record field by field, so that
/// `_event.data.outcome` is not the body's outcome, or if the body is not
/// called with the key and the message the machine gave.
#[test]
fn a_key_the_keystore_holds_tags_the_message() {
    let (ended, world) = run(KeystoreMac, vec!["licence"]);
    assert_eq!(ended, Some(SignerState::Signed));
    assert_eq!(
        world.computed,
        [("licence".to_string(), b"seat 1".to_vec())],
        "the MAC was computed once, of the machine's key and message"
    );
}

/// A key the keystore does not hold is answered by its outcome and no tag,
/// which keeps the contract. Red if a refusal the contract admits is taken
/// for a breach, or if the completion's outcome is not the body's.
#[test]
fn a_key_the_keystore_lacks_is_refused_by_its_outcome() {
    let (ended, world) = run(KeystoreMac, vec!["another"]);
    assert_eq!(ended, Some(SignerState::Refused));
    assert!(world.computed.is_empty(), "no MAC was computed");
}

/// A tag handed back with a refusal breaks the postcondition
/// `result.outcome === mac_outcome.tagged || len(result.tag) === 0`, which
/// the caller checks after the body ran, and the machine is told
/// `error.seam.contract` in place of the completion. Red if the caller does
/// not check a clause over a field of the record the operation answers.
#[test]
fn a_tag_handed_back_with_a_refusal_breaks_the_contract() {
    let (ended, _) = run(Leaking, vec!["another"]);
    assert_eq!(ended, Some(SignerState::Broken));
}
