// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What `forge_table_differential` and `forge_table_round_trip` share
//! (docs/adr/0180, D8): the frames a codec of the catalog is read from, and one
//! type for what an encode answers.
//!
//! `build.rs` generates every codec of the catalog twice, with a list of hot
//! roots that names no codec: every codec printed (`ColdCodecs::Printed`) and
//! every codec a table where a table states its forms (`ColdCodecs::Tables`).
//! Each test includes the trees it reads and one line for each codec the table
//! build lays out.

use sce_forge_runtime::codec::{CodecError, Measured, SourceWrite};

/// What an encode answered, as one type whichever codec gave it: a codec whose
/// encode is total answers with no error of its own (over a `VecSink` the
/// error type is uninhabited, and its `measure` returns the witness itself),
/// and one that can refuse answers with a `CodecError` (docs/adr/0065).
pub trait Answer<T> {
    fn answer(self) -> Result<T, CodecError>;
}

impl<T> Answer<T> for Result<T, CodecError> {
    fn answer(self) -> Result<T, CodecError> {
        self
    }
}

impl<T> Answer<T> for Result<T, core::convert::Infallible> {
    fn answer(self) -> Result<T, CodecError> {
        self.map_err(CodecError::from)
    }
}

impl<'s, C: SourceWrite<S>, S: ?Sized> Answer<Measured<'s, C, S>> for Measured<'s, C, S> {
    fn answer(self) -> Result<Measured<'s, C, S>, CodecError> {
        Ok(self)
    }
}

/// A deterministic byte source: the same frames on every run and every host.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

/// The frames the corpus's byte model writes for the codec `codec`
/// (`tests/forge/conformance/numerical_reference.json`, its `sources`, written
/// by `binary_model.py`): each the canonical frame of a value, the shortest
/// ZInt and every derived number as the content says it. None for a codec the
/// model does not write.
pub fn corpus_frames(codec: &str) -> Vec<Vec<u8>> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../tests/forge/conformance/numerical_reference.json"
    );
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("read {path}: {e}"));
    let reference: serde_json::Value = serde_json::from_str(&text).expect("the reference is JSON");
    reference["codecs"][codec]["sources"]
        .as_array()
        .map(|rows| {
            rows.iter()
                .map(|row| {
                    row["encoded"]
                        .as_array()
                        .expect("a source has its frame")
                        .iter()
                        .map(|b| {
                            b.as_u64()
                                .and_then(|b| u8::try_from(b).ok())
                                .expect("a byte")
                        })
                        .collect()
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Hold `agree` over `given` and seeded random frames drawn from `pool`, and,
/// for each frame it accepts, over every prefix of it and every one-byte change
/// of it to a byte of `pool`, so the values a damaged frame still decodes to
/// are held too. `agree` answers whether the frame decoded. Returns how many
/// of the frames drawn were accepted.
pub fn sweep(pool: &[u8], given: Vec<Vec<u8>>, mut agree: impl FnMut(&[u8]) -> bool) -> usize {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    // Short frames reach the small codecs; longer ones hold a list of several
    // entries.
    let random = (0..500).map(|n| {
        let len = if n < 300 {
            rng.below(17)
        } else {
            rng.below(41)
        };
        (0..len)
            .map(|_| pool[rng.below(pool.len())])
            .collect::<Vec<u8>>()
    });
    let frames: Vec<Vec<u8>> = given.into_iter().chain(random).collect();
    let mut accepted = 0usize;
    for frame in &frames {
        if agree(frame) {
            accepted += 1;
            for cut in 0..frame.len() {
                agree(&frame[..cut]);
            }
            for at in 0..frame.len() {
                for &b in pool {
                    let mut changed = frame.clone();
                    changed[at] = b;
                    agree(&changed);
                }
            }
        }
    }
    accepted
}
