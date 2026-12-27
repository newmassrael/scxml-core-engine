// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The keys an identity provider publishes (RFC 7517) and the signatures judged by them, on the
//! verifiers of the server's own cryptography provider: an algorithm of a token names one verifier
//! and one kind of key, so a key is never used under an algorithm of another kind (RFC 8725,
//! section 3.1).

use base64ct::{Base64UrlUnpadded, Encoding as _};
use rustls_pki_types::{alg_id, AlgorithmIdentifier};
use sce_rust_runtime::json::Value;
use sce_rust_tls::CryptoProvider;

/// The algorithms a token may be signed by. None is a MAC, whose key the client would hold, and
/// `none` is not among them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Algorithm {
    Rs256,
    Ps256,
    Es256,
    EdDsa,
}

impl Algorithm {
    pub(super) const ALL: [Self; 4] = [Self::Rs256, Self::Ps256, Self::Es256, Self::EdDsa];

    /// Its name in a token's header and in a provider's document (RFC 7518, section 3.1; RFC 8037).
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Rs256 => "RS256",
            Self::Ps256 => "PS256",
            Self::Es256 => "ES256",
            Self::EdDsa => "EdDSA",
        }
    }

    pub(super) fn named(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|algorithm| algorithm.name() == name)
    }

    fn kind(self) -> Kind {
        match self {
            Self::Rs256 | Self::Ps256 => Kind::Rsa,
            Self::Es256 => Kind::P256,
            Self::EdDsa => Kind::Ed25519,
        }
    }

    fn identifiers(self) -> (AlgorithmIdentifier, AlgorithmIdentifier) {
        match self {
            Self::Rs256 => (alg_id::RSA_ENCRYPTION, alg_id::RSA_PKCS1_SHA256),
            Self::Ps256 => (alg_id::RSA_ENCRYPTION, alg_id::RSA_PSS_SHA256),
            Self::Es256 => (alg_id::ECDSA_P256, alg_id::ECDSA_SHA256),
            Self::EdDsa => (alg_id::ED25519, alg_id::ED25519),
        }
    }

    /// Whether `signature` over `message` is `key`'s under this algorithm, by `provider`.
    pub(super) fn verifies(
        self,
        provider: &CryptoProvider,
        key: &Key,
        message: &[u8],
        signature: &[u8],
    ) -> bool {
        let (key_id, signature_id) = self.identifiers();
        // A token carries an ECDSA signature as its two numbers side by side (RFC 7518, section
        // 3.4), and a verifier reads the DER of them.
        let der;
        let signature = match self {
            Self::Es256 => {
                let Some((r, s)) = signature
                    .split_at_checked(P256_BYTES)
                    .filter(|(_, s)| s.len() == P256_BYTES)
                else {
                    return false;
                };
                der = der_pair(r, s);
                der.as_slice()
            }
            Self::Rs256 | Self::Ps256 | Self::EdDsa => signature,
        };
        self.suits(key)
            && provider
                .signature_verification_algorithms
                .all
                .iter()
                .find(|verifier| {
                    verifier.public_key_alg_id() == key_id
                        && verifier.signature_alg_id() == signature_id
                })
                .is_some_and(|verifier| {
                    verifier
                        .verify_signature(&key.public, message, signature)
                        .is_ok()
                })
    }

    /// Whether `provider` has a verifier of this algorithm.
    pub(super) fn verified_by(self, provider: &CryptoProvider) -> bool {
        let (key_id, signature_id) = self.identifiers();
        provider
            .signature_verification_algorithms
            .all
            .iter()
            .any(|verifier| {
                verifier.public_key_alg_id() == key_id
                    && verifier.signature_alg_id() == signature_id
            })
    }

    /// Whether `key` is of this algorithm's kind, and published for no other.
    pub(super) fn suits(self, key: &Key) -> bool {
        key.kind == self.kind()
            && key
                .algorithm
                .as_deref()
                .is_none_or(|named| named == self.name())
    }
}

/// The bytes of one coordinate of P-256, and of one number of a signature over it.
const P256_BYTES: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Rsa,
    P256,
    Ed25519,
}

/// One key a provider publishes for signatures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Key {
    pub(super) id: Option<String>,
    kind: Kind,
    /// The one algorithm it is published for, when the provider says one.
    algorithm: Option<String>,
    /// The key as a verifier reads it: an RSA key's two numbers in DER, a point uncompressed, the
    /// 32 bytes of an Ed25519 key.
    public: Vec<u8>,
}

/// The most keys of one set that are read. A provider publishes a handful.
const KEYS_MOST: usize = 64;

/// The keys for signatures of a published set. One of a kind or a use this reader has none of is
/// left out, as RFC 7517, section 5, has it. `None` when the text is no set.
pub(super) fn published(set: &Value) -> Option<Vec<Key>> {
    let Some(Value::Array(keys)) = set.member("keys") else {
        return None;
    };
    Some(keys.iter().take(KEYS_MOST).filter_map(key).collect())
}

fn key(jwk: &Value) -> Option<Key> {
    let text = |name: &str| match jwk.member(name) {
        Some(Value::Text(text)) => Some(text.as_str()),
        _ => None,
    };
    let bytes = |name: &str| Base64UrlUnpadded::decode_vec(text(name)?).ok();
    if jwk.member("use").is_some() && text("use") != Some("sig") {
        return None;
    }
    if let Some(operations) = jwk.member("key_ops") {
        let Value::Array(operations) = operations else {
            return None;
        };
        if !operations.contains(&Value::Text("verify".to_string())) {
            return None;
        }
    }
    let (kind, public) = match (text("kty")?, text("crv")) {
        ("RSA", _) => (Kind::Rsa, der_pair(&bytes("n")?, &bytes("e")?)),
        ("EC", Some("P-256")) => {
            let (x, y) = (bytes("x")?, bytes("y")?);
            if x.len() != P256_BYTES || y.len() != P256_BYTES {
                return None;
            }
            let mut point = vec![UNCOMPRESSED];
            point.extend(x);
            point.extend(y);
            (Kind::P256, point)
        }
        ("OKP", Some("Ed25519")) => (Kind::Ed25519, bytes("x")?),
        _ => return None,
    };
    Some(Key {
        id: text("kid").map(str::to_string),
        kind,
        algorithm: text("alg").map(str::to_string),
        public,
    })
}

/// What a point written with both coordinates begins with (SEC 1, section 2.3.3).
const UNCOMPRESSED: u8 = 4;

/// The DER of a sequence of two unsigned numbers, each given in bytes, most significant first:
/// what an RSA public key and an ECDSA signature both are.
fn der_pair(first: &[u8], second: &[u8]) -> Vec<u8> {
    const SEQUENCE: u8 = 0x30;
    let mut numbers = der_unsigned(first);
    numbers.extend(der_unsigned(second));
    der_item(SEQUENCE, &numbers)
}

fn der_unsigned(number: &[u8]) -> Vec<u8> {
    const INTEGER: u8 = 0x02;
    let start = number
        .iter()
        .position(|byte| *byte != 0)
        .unwrap_or(number.len());
    let digits = &number[start..];
    // A number whose first bit is set would read as a negative one, and zero has one byte.
    let mut content = Vec::with_capacity(digits.len() + 1);
    if digits.first().is_none_or(|byte| byte & 0x80 != 0) {
        content.push(0);
    }
    content.extend_from_slice(digits);
    der_item(INTEGER, &content)
}

fn der_item(tag: u8, content: &[u8]) -> Vec<u8> {
    let mut item = vec![tag];
    match u8::try_from(content.len()) {
        Ok(short) if short < 0x80 => item.push(short),
        _ => {
            let length = content.len().to_be_bytes();
            let start = length.iter().position(|byte| *byte != 0).unwrap_or(0);
            let digits = &length[start..];
            // The length of a length: at most 8, the bytes of a `usize`.
            item.push(0x80 | digits.len() as u8);
            item.extend_from_slice(digits);
        }
    }
    item.extend_from_slice(content);
    item
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The DER of X.690: a number whose first bit is set is preceded by a zero byte, leading zeros
    /// are left out, zero is one byte, and a length of 128 or more is written with the count of its
    /// bytes. Red if any of the four is left out: a verifier then refuses every second signature.
    #[test]
    fn two_numbers_are_written_as_der_writes_them() {
        assert_eq!(
            der_pair(&[0, 0, 0x7f], &[0x80]),
            [0x30, 7, 0x02, 1, 0x7f, 0x02, 2, 0, 0x80]
        );
        assert_eq!(der_pair(&[0, 0], &[]), [0x30, 6, 0x02, 1, 0, 0x02, 1, 0]);
        let long = der_pair(&[1; 256], &[1, 0, 1]);
        assert_eq!(long[..4], [0x30, 0x82, 0x01, 0x09]);
        assert_eq!(long[4..8], [0x02, 0x82, 0x01, 0x00]);
        assert_eq!(long.len(), 4 + 0x109);
    }

    fn set(keys: &str) -> Vec<Key> {
        let text = format!(r#"{{"keys":[{keys}]}}"#);
        published(&sce_rust_runtime::json::parse(&text).expect("a set")).expect("keys")
    }

    /// RFC 7517, sections 4.2, 4.3 and 5: a key published to encrypt, one whose operations do not
    /// name verifying, and one of a kind this reader has none of are left out, and one published
    /// for an algorithm is good for that one alone. Red if any is taken.
    #[test]
    fn a_key_published_for_another_use_verifies_nothing() {
        let x = Base64UrlUnpadded::encode_string(&[9; 32]);
        for other in [
            format!(r#"{{"kty":"OKP","crv":"Ed25519","x":"{x}","use":"enc"}}"#),
            format!(r#"{{"kty":"OKP","crv":"Ed25519","x":"{x}","key_ops":["sign"]}}"#),
            format!(r#"{{"kty":"OKP","crv":"X25519","x":"{x}"}}"#),
            format!(r#"{{"kty":"oct","k":"{x}"}}"#),
            format!(r#"{{"kty":"EC","crv":"P-256","x":"{x}","y":"AQ"}}"#),
        ] {
            assert!(set(&other).is_empty(), "{other}");
        }
        let held = set(&format!(
            r#"{{"kty":"RSA","n":"{x}","e":"AQAB","alg":"RS256","use":"sig","kid":"one"}}"#
        ));
        assert_eq!(held.len(), 1);
        assert_eq!(held[0].id.as_deref(), Some("one"));
        assert!(Algorithm::Rs256.suits(&held[0]));
        assert!(
            !Algorithm::Ps256.suits(&held[0]),
            "it is published for RS256"
        );
        assert!(!Algorithm::Es256.suits(&held[0]), "it is no point");
    }

    /// The provider the servers run on by default verifies each of the four. Red if a release of
    /// it drops one, which would refuse everybody of a provider that signs with it.
    #[test]
    fn the_default_provider_verifies_every_algorithm() {
        for algorithm in Algorithm::ALL {
            assert!(
                algorithm.verified_by(&sce_rust_tls::default_provider()),
                "{}",
                algorithm.name()
            );
        }
    }
}
