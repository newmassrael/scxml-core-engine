// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Passwords a person chooses, kept as their Argon2id hash in the PHC string format (ADR 0183, D3 to
//! D5).
//!
//! A value a person chooses can be guessed from a dictionary, so it is kept as a slow, salted,
//! memory-hard hash (RFC 9106; OWASP's Password Storage Cheat Sheet), never as a fast digest, which
//! is for a random token (ADR 0109, D3). The hash is written in the PHC string format,
//!
//! ```text
//! $argon2id$v=19$m=<memory KiB>,t=<passes>,p=<lanes>$<salt>$<tag>
//! ```
//!
//! the salt and the tag each in standard base64 without padding, so the cost a hash was made at
//! travels with it and a verification can say that a hash is to be made again at the cost of today.
//!
//! - [`hash`] makes the text of a password under a salt the caller draws, at a [`Cost`];
//! - [`verify`] reads a stored text strictly ([`Phc::parse`]), computes the tag again with the
//!   stored salt and cost, compares it through [`crate::equal::same_secret`], and answers a
//!   [`Verdict`]; a text it cannot use (empty, malformed, of another algorithm or version, or at a
//!   cost past the ceiling it is given) costs a computation at the current cost all the same, and
//!   is no match, so that an unknown user takes as long as a known one.

use argon2::{Algorithm, Argon2, Params, Version};
use base64ct::{Base64Unpadded, Encoding as _};
use zeroize::Zeroizing;

use crate::equal::same_secret;

/// The bytes of the salt [`hash`] writes: RFC 9106 section 3.1's recommended length.
pub const SALT_BYTES: usize = 16;

/// The bytes of the tag [`hash`] writes.
pub const TAG_BYTES: usize = 32;

/// The longest text [`Phc::parse`] reads, and the bound of the records that carry one: a hash of
/// this module at the largest cost [`Cost`] spells is under 110 bytes.
pub const PHC_MAX: usize = 128;

/// The fewest and the most bytes of a salt a stored text may carry (RFC 9106 section 3.1 asks 8 at
/// least; PHC's format bounds it at 64).
const SALT_RANGE: core::ops::RangeInclusive<usize> = 8..=64;

/// The fewest and the most bytes of a tag a stored text may carry.
const TAG_RANGE: core::ops::RangeInclusive<usize> = 16..=64;

/// What one hash costs: Argon2id's memory in KiB, its passes and its lanes (RFC 9106 section 3.1:
/// `m`, `t` and `p`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cost {
    pub memory_kib: u32,
    pub passes: u32,
    pub lanes: u32,
}

impl Cost {
    /// 64 MiB, 3 passes, 1 lane: RFC 9106 section 4's second recommended option at one lane, the
    /// cost a server hashes at unless its program gives another (ADR 0183, D3).
    pub const STANDARD: Cost = Cost {
        memory_kib: 64 * 1024,
        passes: 3,
        lanes: 1,
    };

    /// The most a stored text may ask unless the program gives another ceiling: four times the
    /// standard memory, so a server that lowered its cost still verifies what it hashed before.
    pub const CEILING: Cost = Cost {
        memory_kib: 256 * 1024,
        passes: 16,
        lanes: 16,
    };

    /// Whether Argon2id computes a tag of [`TAG_BYTES`] at this cost: at least 8 KiB of memory a
    /// lane, one pass and one lane.
    pub fn is_computable(self) -> bool {
        self.params(TAG_BYTES).is_some()
    }

    /// Whether this cost asks no more than `ceiling` of any of the three.
    pub fn within(self, ceiling: Cost) -> bool {
        self.memory_kib <= ceiling.memory_kib
            && self.passes <= ceiling.passes
            && self.lanes <= ceiling.lanes
    }

    /// Argon2's parameters for a tag of `tag_bytes` at this cost, or `None` for a cost it does
    /// not compute.
    fn params(self, tag_bytes: usize) -> Option<Params> {
        Params::new(self.memory_kib, self.passes, self.lanes, Some(tag_bytes)).ok()
    }
}

/// Why a hash was not computed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HashError {
    /// The cost is none Argon2id computes ([`Cost::is_computable`]), or the salt or the tag is of
    /// a length it does not take.
    Cost,
    /// The memory the hash asks could not be had.
    Unavailable,
}

/// What a verification found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// The password is the one the text was made of, at the current cost and form.
    Match,
    /// The password is the one the text was made of, at another cost, or with a salt or a tag of
    /// another length than [`hash`] writes: the text is to be made again at the current cost.
    NeedsRehash,
    /// The password is not the one, or the text is none this module can use.
    NoMatch,
}

/// The parts of a PHC string of Argon2id, version 19.
pub struct Phc {
    pub cost: Cost,
    pub salt: Vec<u8>,
    pub tag: Vec<u8>,
}

impl Phc {
    /// The PHC string of these parts.
    pub fn text(&self) -> String {
        format!(
            "$argon2id$v=19$m={},t={},p={}${}${}",
            self.cost.memory_kib,
            self.cost.passes,
            self.cost.lanes,
            Base64Unpadded::encode_string(&self.salt),
            Base64Unpadded::encode_string(&self.tag),
        )
    }

    /// The parts of `text`, read strictly, or `None` for a text that is not one this module
    /// verifies: longer than [`PHC_MAX`]; not `$argon2id$v=19$`; parameters other than `m`,
    /// `t` and `p` in that order, each decimal digits without a leading zero; a salt or a tag
    /// that is not canonical unpadded base64 or is of a length outside the ones taken; a cost
    /// Argon2id does not compute. What it reads, [`Phc::text`] writes back byte for byte.
    pub fn parse(text: &str) -> Option<Phc> {
        if text.len() > PHC_MAX {
            return None;
        }
        let mut parts = text.split('$');
        let (Some(""), Some("argon2id"), Some("v=19"), Some(params), Some(salt), Some(tag), None) = (
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
        ) else {
            return None;
        };
        let mut values = params.split(',');
        let (Some(m), Some(t), Some(p), None) =
            (values.next(), values.next(), values.next(), values.next())
        else {
            return None;
        };
        let cost = Cost {
            memory_kib: decimal(m.strip_prefix("m=")?)?,
            passes: decimal(t.strip_prefix("t=")?)?,
            lanes: decimal(p.strip_prefix("p=")?)?,
        };
        let salt = canonical_base64(salt)?;
        let tag = canonical_base64(tag)?;
        if !SALT_RANGE.contains(&salt.len()) || !TAG_RANGE.contains(&tag.len()) {
            return None;
        }
        cost.params(tag.len())?;
        Some(Phc { cost, salt, tag })
    }
}

/// The number `digits` spells in decimal, with no sign and no leading zero; `None` for anything
/// else or a number past a `u32`.
fn decimal(digits: &str) -> Option<u32> {
    let well_formed = !digits.is_empty()
        && digits.bytes().all(|b| b.is_ascii_digit())
        && (digits.len() == 1 || !digits.starts_with('0'));
    if well_formed {
        digits.parse().ok()
    } else {
        None
    }
}

/// The bytes `text` spells in standard base64 without padding, when it is the one spelling of
/// them (a text whose last digit carries bits past the bytes is another spelling, and is refused).
fn canonical_base64(text: &str) -> Option<Vec<u8>> {
    let bytes = Base64Unpadded::decode_vec(text).ok()?;
    (Base64Unpadded::encode_string(&bytes) == text).then_some(bytes)
}

/// Argon2id, version 19, of `password` under `salt` at `cost`, into `out`, whose length is
/// the tag's (RFC 9106 section 3.1, with no secret and no associated data).
pub fn derive(password: &[u8], salt: &[u8], cost: Cost, out: &mut [u8]) -> Result<(), HashError> {
    let params = cost.params(out.len()).ok_or(HashError::Cost)?;
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password, salt, out)
        .map_err(|error| match error {
            argon2::Error::OutOfMemory => HashError::Unavailable,
            _ => HashError::Cost,
        })
}

/// The PHC string of `password` under `salt` at `cost`, with a tag of [`TAG_BYTES`].
pub fn hash(password: &[u8], salt: &[u8; SALT_BYTES], cost: Cost) -> Result<String, HashError> {
    let mut tag = Zeroizing::new(vec![0u8; TAG_BYTES]);
    derive(password, salt, cost, &mut tag)?;
    Ok(Phc {
        cost,
        salt: salt.to_vec(),
        tag: tag.to_vec(),
    }
    .text())
}

/// Whether `password` is the one `stored` was made of, judged by a host whose cost today is
/// `current` and which computes no stored text past `ceiling` (ADR 0183, D4 and D5).
///
/// A stored text [`Phc::parse`] reads and `ceiling` holds is computed again with its own salt
/// and cost, and its tag compared through [`same_secret`]: [`Verdict::Match`] when it is the
/// one and the text is at `current` with a salt of [`SALT_BYTES`] and a tag of
/// [`TAG_BYTES`], [`Verdict::NeedsRehash`] when it is the one otherwise, and
/// [`Verdict::NoMatch`] when it is not. Any other text, the empty one included, is no match after
/// a computation at `current`, so it costs what a text made today costs and tells nothing of why.
/// An error is the memory, or a `current` Argon2id does not compute.
pub fn verify(
    password: &[u8],
    stored: &str,
    current: Cost,
    ceiling: Cost,
) -> Result<Verdict, HashError> {
    let usable = Phc::parse(stored).filter(|phc| phc.cost.within(ceiling));
    let Some(phc) = usable else {
        decoy(password, current)?;
        return Ok(Verdict::NoMatch);
    };
    let mut tag = Zeroizing::new(vec![0u8; phc.tag.len()]);
    derive(password, &phc.salt, phc.cost, &mut tag)?;
    if !same_secret(&tag, &phc.tag) {
        return Ok(Verdict::NoMatch);
    }
    let current_form =
        phc.cost == current && phc.salt.len() == SALT_BYTES && phc.tag.len() == TAG_BYTES;
    Ok(if current_form {
        Verdict::Match
    } else {
        Verdict::NeedsRehash
    })
}

/// The work of a verification at `current` over a text that has none to do: a tag of
/// `password` under a fixed salt, compared with a fixed tag through [`same_secret`], its
/// answer kept from the optimiser and thrown away.
fn decoy(password: &[u8], current: Cost) -> Result<(), HashError> {
    let mut tag = Zeroizing::new([0u8; TAG_BYTES]);
    derive(password, &[0u8; SALT_BYTES], current, tag.as_mut_slice())?;
    core::hint::black_box(same_secret(tag.as_slice(), &[0u8; TAG_BYTES]));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A cost Argon2id computes in a moment, for the cases that judge no vector.
    const CHEAP: Cost = Cost {
        memory_kib: 64,
        passes: 1,
        lanes: 1,
    };

    #[test]
    fn a_cost_is_computable_only_with_memory_for_its_lanes_and_a_pass() {
        assert!(Cost::STANDARD.is_computable());
        assert!(CHEAP.is_computable());
        for cost in [
            Cost {
                memory_kib: 7,
                ..CHEAP
            },
            Cost { passes: 0, ..CHEAP },
            Cost { lanes: 0, ..CHEAP },
            Cost {
                memory_kib: 8,
                lanes: 2,
                ..CHEAP
            },
        ] {
            assert!(!cost.is_computable(), "{cost:?}");
        }
        assert!(Cost::STANDARD.within(Cost::CEILING));
        assert!(!Cost {
            passes: 17,
            ..Cost::STANDARD
        }
        .within(Cost::CEILING));
    }

    #[test]
    fn a_hash_reads_back_as_its_parts_and_verifies_its_password() {
        let salt = [7u8; SALT_BYTES];
        let text = hash(b"correct horse", &salt, CHEAP).expect("hashes");
        assert!(text.starts_with("$argon2id$v=19$m=64,t=1,p=1$"), "{text}");
        let phc = Phc::parse(&text).expect("its own text reads");
        assert_eq!(phc.cost, CHEAP);
        assert_eq!(phc.salt, salt);
        assert_eq!(phc.tag.len(), TAG_BYTES);
        assert_eq!(phc.text(), text);
        assert_eq!(
            verify(b"correct horse", &text, CHEAP, Cost::CEILING),
            Ok(Verdict::Match)
        );
        assert_eq!(
            verify(b"correct horsf", &text, CHEAP, Cost::CEILING),
            Ok(Verdict::NoMatch)
        );
        let later = Cost {
            memory_kib: 128,
            ..CHEAP
        };
        assert_eq!(
            verify(b"correct horse", &text, later, Cost::CEILING),
            Ok(Verdict::NeedsRehash),
            "a text made at a cost other than today's"
        );
        assert_eq!(
            verify(b"wrong", &text, later, Cost::CEILING),
            Ok(Verdict::NoMatch),
            "a wrong password is no match at any cost"
        );
    }

    #[test]
    fn a_text_past_the_ceiling_is_not_computed_and_is_no_match() {
        let text = hash(b"pw", &[1u8; SALT_BYTES], CHEAP).expect("hashes");
        let below = Cost {
            memory_kib: 32,
            ..CHEAP
        };
        assert_eq!(
            verify(b"pw", &text, CHEAP, below),
            Ok(Verdict::NoMatch),
            "a text asking more memory than the ceiling holds"
        );
    }

    #[test]
    fn every_malformed_text_is_no_match_and_none_panics() {
        let good = hash(b"pw", &[2u8; SALT_BYTES], CHEAP).expect("hashes");
        assert!(Phc::parse(&good).is_some());
        let salt = Base64Unpadded::encode_string(&[2u8; SALT_BYTES]);
        let tag = good.rsplit('$').next().expect("a tag").to_string();
        let long = "a".repeat(PHC_MAX + 1);
        let malformed = [
            String::new(),
            "$".to_string(),
            "argon2id$v=19$m=64,t=1,p=1$".to_string(),
            good.replacen("argon2id", "argon2i", 1),
            good.replacen("argon2id", "argon2d", 1),
            good.replacen("v=19", "v=16", 1),
            good.replacen("$v=19", "", 1),
            good.replacen("m=64,t=1,p=1", "t=1,m=64,p=1", 1),
            good.replacen("m=64,t=1,p=1", "m=64,t=1", 1),
            good.replacen("m=64,t=1,p=1", "m=64,t=1,p=1,keyid=AA", 1),
            good.replacen("m=64", "m=064", 1),
            good.replacen("m=64", "m=-64", 1),
            good.replacen("m=64", "m=4294967296", 1),
            good.replacen("t=1", "t=0", 1),
            good.replacen("p=1", "p=0", 1),
            good.replacen(&salt, "AAAA", 1),
            good.replacen(&salt, &format!("{salt}="), 1),
            good.replacen(&salt, "!!!!!!!!!!!!!!!!!!!!!!", 1),
            good.replacen(&tag, "AAAA", 1),
            format!("{good}$"),
            format!("{good} "),
            long,
        ];
        for text in &malformed {
            assert!(Phc::parse(text).is_none(), "read: {text}");
            assert_eq!(
                verify(b"pw", text, CHEAP, Cost::CEILING),
                Ok(Verdict::NoMatch),
                "{text}"
            );
        }
    }

    #[test]
    fn a_salt_spelled_with_bits_past_its_bytes_is_not_read() {
        // `c29tZXNhbHQ` is `somesalt`; its last digit `Q` carries two bits the bytes end before,
        // and `R` sets one of them: the same bytes, spelled another way.
        let canonical =
            "$argon2id$v=19$m=64,t=1,p=1$c29tZXNhbHQ$CTFhFdXPJO1aFaMaO6Mm5c8y7cJHAph8ArZWb2GRPPc";
        assert!(Phc::parse(canonical).is_some());
        assert!(Phc::parse(&canonical.replacen("bHQ$", "bHR$", 1)).is_none());
    }
}
