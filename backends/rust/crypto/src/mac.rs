// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A keyed digest: HMAC (RFC 2104, FIPS 198-1), the whole tag of its hash
//! (docs/SCE_HOST_FEATURES.md section 12; ADR 0109, D6).
//!
//! HMAC-SHA-256 is the digest of every key a host makes. HMAC-SHA-1 is the
//! digest of a MAC key a document imported for it, and of nothing else
//! (ADR 0193, D4): it is reached only as [`MacAlgorithm::HmacSha1`], and this
//! module is the one place of the Rust tree the workspace's `clippy.toml` lets
//! name `sha1::Sha1`.

use hmac::{Hmac, Mac};
use sha2::Sha256;

use crate::equal::same_secret;

/// The bytes of an HMAC-SHA-256 tag: the whole output of SHA-256.
pub const TAG_BYTES: usize = 32;

/// The bytes of an HMAC-SHA-1 tag: the whole output of SHA-1.
pub const SHA1_TAG_BYTES: usize = 20;

/// The algorithm a MAC key tags under, fixed for the key's life (ADR 0193, D2
/// and D3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MacAlgorithm {
    /// HMAC-SHA-256 (RFC 2104 over FIPS 180-4), a tag of [`TAG_BYTES`].
    HmacSha256,
    /// HMAC-SHA-1 (RFC 2104 over FIPS 180-4), a tag of [`SHA1_TAG_BYTES`]: the
    /// digest of HOTP and TOTP (RFC 4226, RFC 6238) under a key imported for it.
    HmacSha1,
}

impl MacAlgorithm {
    /// Every algorithm, in the order of the enum.
    pub const ALL: [Self; 2] = [Self::HmacSha256, Self::HmacSha1];

    /// The name a key store writes the algorithm as.
    pub const fn name(self) -> &'static str {
        match self {
            Self::HmacSha256 => "HMAC-SHA-256",
            Self::HmacSha1 => "HMAC-SHA-1",
        }
    }

    /// The algorithm `name` names, if it names one.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|algorithm| algorithm.name() == name)
    }

    /// The bytes of its tag: the whole output of its hash.
    pub const fn tag_bytes(self) -> usize {
        match self {
            Self::HmacSha256 => TAG_BYTES,
            Self::HmacSha1 => SHA1_TAG_BYTES,
        }
    }

    /// The whole tag of `message` under `key`, a key of any length.
    pub fn tag(self, key: &[u8], message: &[u8]) -> Vec<u8> {
        match self {
            Self::HmacSha256 => hmac_sha256(key, message).to_vec(),
            Self::HmacSha1 => hmac_sha1(key, message).to_vec(),
        }
    }

    /// Whether `tag` is the whole tag of `message` under `key`, compared in
    /// constant time ([`same_secret`]). A tag of another length, a tag of the
    /// other algorithm included, is no tag of this one.
    pub fn verify(self, key: &[u8], message: &[u8], tag: &[u8]) -> bool {
        same_secret(&self.tag(key, message), tag)
    }
}

/// The HMAC-SHA-256 of `message` under `key`, a key of any length.
pub fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; TAG_BYTES] {
    let mut mac =
        <Hmac<Sha256> as Mac>::new_from_slice(key).expect("HMAC takes a key of any length");
    mac.update(message);
    let digest = mac.finalize().into_bytes();
    let mut tag = [0u8; TAG_BYTES];
    tag.copy_from_slice(&digest);
    tag
}

/// Whether `tag` is the HMAC-SHA-256 of `message` under `key`, compared in constant time
/// ([`same_secret`]). A tag that is not 32 bytes long is no tag of this digest.
pub fn verify_hmac_sha256(key: &[u8], message: &[u8], tag: &[u8]) -> bool {
    same_secret(&hmac_sha256(key, message), tag)
}

/// The HMAC-SHA-1 of `message` under `key`, a key of any length: reached only
/// through [`MacAlgorithm::HmacSha1`], the algorithm of a key imported for it.
#[allow(
    clippy::disallowed_types,
    reason = "HMAC-SHA-1 under an imported MAC key is the one use of SHA-1 ADR 0193 D4 allows"
)]
fn hmac_sha1(key: &[u8], message: &[u8]) -> [u8; SHA1_TAG_BYTES] {
    let mut mac =
        <Hmac<sha1::Sha1> as Mac>::new_from_slice(key).expect("HMAC takes a key of any length");
    mac.update(message);
    let digest = mac.finalize().into_bytes();
    let mut tag = [0u8; SHA1_TAG_BYTES];
    tag.copy_from_slice(&digest);
    tag
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bytes_of_hex;

    fn hex(text: &str) -> Vec<u8> {
        bytes_of_hex(text).expect("hexadecimal")
    }

    /// RFC 4231 section 4: test cases 1 to 4, 6 and 7, each a key, a message and the
    /// HMAC-SHA-256 in hexadecimal. Case 5 truncates its tag to 128 bits, which this digest never
    /// does.
    fn rfc_4231() -> Vec<(Vec<u8>, Vec<u8>, &'static str)> {
        let large_key = vec![0xaa; 131];
        vec![
            (
                vec![0x0b; 20],
                b"Hi There".to_vec(),
                "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7",
            ),
            (
                b"Jefe".to_vec(),
                b"what do ya want for nothing?".to_vec(),
                "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843",
            ),
            (
                vec![0xaa; 20],
                vec![0xdd; 50],
                "773ea91e36800e46854db8ebd09181a72959098b3ef8c122d9635514ced565fe",
            ),
            (
                (1..=25).collect(),
                vec![0xcd; 50],
                "82558a389a443c0ea4cc819899f2083a85f0faa3e578f8077a2e3ff46729665b",
            ),
            (
                large_key.clone(),
                b"Test Using Larger Than Block-Size Key - Hash Key First".to_vec(),
                "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54",
            ),
            (
                large_key,
                b"This is a test using a larger than block-size key and a larger than \
                  block-size data. The key needs to be hashed before being used by the HMAC \
                  algorithm."
                    .to_vec(),
                "9b09ffa71b942fcb27635fbcd5b0e944bfdc63644f0713938a7f51535c3a35e2",
            ),
        ]
    }

    #[test]
    fn the_tag_is_the_hmac_sha_256_rfc_4231_gives() {
        let vectors = rfc_4231();
        assert_eq!(vectors.len(), 6, "cases 1 to 4, 6 and 7");
        for (n, (key, message, tag)) in vectors.iter().enumerate() {
            assert_eq!(
                hmac_sha256(key, message).to_vec(),
                hex(tag),
                "RFC 4231 vector {n}"
            );
            assert!(verify_hmac_sha256(key, message, &hex(tag)));
        }
    }

    /// RFC 2202 section 3: the seven test cases of HMAC-SHA-1, each a key, a
    /// message and the whole HMAC-SHA-1 in hexadecimal. Case 5 also gives the
    /// tag truncated to 96 bits, which this digest never answers.
    fn rfc_2202() -> Vec<(Vec<u8>, Vec<u8>, &'static str)> {
        let large_key = vec![0xaa; 80];
        vec![
            (
                vec![0x0b; 20],
                b"Hi There".to_vec(),
                "b617318655057264e28bc0b6fb378c8ef146be00",
            ),
            (
                b"Jefe".to_vec(),
                b"what do ya want for nothing?".to_vec(),
                "effcdf6ae5eb2fa2d27416d5f184df9c259a7c79",
            ),
            (
                vec![0xaa; 20],
                vec![0xdd; 50],
                "125d7342b9ac11cd91a39af48aa17b4f63f175d3",
            ),
            (
                (1..=25).collect(),
                vec![0xcd; 50],
                "4c9007f4026250c6bc8414f9bf50c86c2d7235da",
            ),
            (
                vec![0x0c; 20],
                b"Test With Truncation".to_vec(),
                "4c1a03424b55e07fe7f27be1d58bb9324a9a5a04",
            ),
            (
                large_key.clone(),
                b"Test Using Larger Than Block-Size Key - Hash Key First".to_vec(),
                "aa4ae5e15272d00e95705637ce8a3b55ed402112",
            ),
            (
                large_key,
                b"Test Using Larger Than Block-Size Key and Larger Than One Block-Size Data"
                    .to_vec(),
                "e8e99d0f45237d786d6bbaa7965c7808bbff1a91",
            ),
        ]
    }

    #[test]
    fn the_tag_is_the_hmac_sha_1_rfc_2202_gives() {
        let vectors = rfc_2202();
        assert_eq!(vectors.len(), 7, "cases 1 to 7");
        for (n, (key, message, tag)) in vectors.iter().enumerate() {
            let tag = hex(tag);
            assert_eq!(
                MacAlgorithm::HmacSha1.tag(key, message),
                tag,
                "RFC 2202 case {}",
                n + 1
            );
            assert!(MacAlgorithm::HmacSha1.verify(key, message, &tag));
        }
    }

    /// RFC 4226 Appendix D: under the secret `12345678901234567890`, the
    /// HMAC-SHA-1 of each count 0 to 9 (an 8-byte big-endian counter), the
    /// 31-bit value its dynamic truncation (section 5.3) reads, and the
    /// six-digit HOTP value.
    const RFC_4226_APPENDIX_D: [(&str, u32, u32); 10] = [
        (
            "cc93cf18508d94934c64b65d8ba7667fb7cde4b0",
            1284755224,
            755224,
        ),
        (
            "75a48a19d4cbe100644e8ac1397eea747a2d33ab",
            1094287082,
            287082,
        ),
        (
            "0bacb7fa082fef30782211938bc1c5e70416ff44",
            137359152,
            359152,
        ),
        (
            "66c28227d03a2d5529262ff016a1e6ef76557ece",
            1726969429,
            969429,
        ),
        (
            "a904c900a64b35909874b33e61c5938a8e15ed1c",
            1640338314,
            338314,
        ),
        (
            "a37e783d7b7233c083d4f62926c7a25f238d0316",
            868254676,
            254676,
        ),
        (
            "bc9cd28561042c83f219324d3c607256c03272ae",
            1918287922,
            287922,
        ),
        ("a4fb960c0bc06e1eabb804e5b397cdc4b45596fa", 82162583, 162583),
        (
            "1b3c89f65e6c9e883012052823443f048b4332db",
            673399871,
            399871,
        ),
        (
            "1637409809a679dc698207310c8c7fc07290d9e5",
            645520489,
            520489,
        ),
    ];

    /// RFC 4226 section 5.3: the 31 bits at the offset the low four bits of the
    /// tag's last byte name.
    fn dynamic_truncation(tag: &[u8]) -> u32 {
        let offset = usize::from(tag[tag.len() - 1] & 0x0f);
        u32::from_be_bytes([
            tag[offset] & 0x7f,
            tag[offset + 1],
            tag[offset + 2],
            tag[offset + 3],
        ])
    }

    #[test]
    fn the_hotp_values_of_rfc_4226_appendix_d_are_read_from_the_tag() {
        let secret = b"12345678901234567890";
        for (count, (tag, truncated, hotp)) in RFC_4226_APPENDIX_D.iter().enumerate() {
            let counter = (count as u64).to_be_bytes();
            let computed = MacAlgorithm::HmacSha1.tag(secret, &counter);
            assert_eq!(computed.len(), SHA1_TAG_BYTES);
            assert_eq!(computed, hex(tag), "count {count}");
            assert_eq!(dynamic_truncation(&computed), *truncated, "count {count}");
            assert_eq!(
                dynamic_truncation(&computed) % 1_000_000,
                *hotp,
                "count {count}"
            );
        }
    }

    #[test]
    fn each_algorithm_is_named_and_sized_as_its_hash() {
        for algorithm in MacAlgorithm::ALL {
            assert_eq!(MacAlgorithm::from_name(algorithm.name()), Some(algorithm));
            assert_eq!(
                algorithm.tag(b"key", b"message").len(),
                algorithm.tag_bytes(),
                "{algorithm:?}"
            );
        }
        assert_eq!(MacAlgorithm::from_name("HMAC-SHA-512"), None);
        assert_eq!(
            MacAlgorithm::from_name("hmac_sha1"),
            None,
            "a request's name"
        );
        assert_eq!(
            MacAlgorithm::HmacSha256.tag(b"key", b"message"),
            hmac_sha256(b"key", b"message").to_vec()
        );
    }

    /// ADR 0193, D3: a tag of the other algorithm is an answer, no tag of this one.
    #[test]
    fn a_tag_of_the_other_algorithm_does_not_verify() {
        let (key, message) = (
            b"Jefe".as_slice(),
            b"what do ya want for nothing?".as_slice(),
        );
        let sha256 = MacAlgorithm::HmacSha256.tag(key, message);
        let sha1 = MacAlgorithm::HmacSha1.tag(key, message);
        assert!(!MacAlgorithm::HmacSha1.verify(key, message, &sha256));
        assert!(!MacAlgorithm::HmacSha256.verify(key, message, &sha1));
        assert!(
            !MacAlgorithm::HmacSha256.verify(key, message, &sha256[..SHA1_TAG_BYTES]),
            "the first 20 bytes of an HMAC-SHA-256 tag are no tag"
        );
        let mut flipped = sha1;
        flipped[SHA1_TAG_BYTES - 1] ^= 0x01;
        assert!(!MacAlgorithm::HmacSha1.verify(key, message, &flipped));
    }

    #[test]
    fn a_tag_of_another_key_message_or_length_does_not_verify() {
        let (key, message, tag) = rfc_4231().swap_remove(1);
        let tag = hex(tag);
        let mut flipped = tag.clone();
        flipped[31] ^= 0x80;
        assert!(!verify_hmac_sha256(&key, &message, &flipped));
        assert!(!verify_hmac_sha256(&key, b"another message", &tag));
        assert!(!verify_hmac_sha256(b"another key", &message, &tag));
        assert!(
            !verify_hmac_sha256(&key, &message, &tag[..16]),
            "a truncated tag is no tag of this digest"
        );
    }
}
