// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! `sce:std/hash/sha256` holds its constants as build-time folds of their
//! definitions, not as tables typed in (docs/adr/0187, D4): the first 32 bits
//! of the fractional parts of the cube roots of the first 64 primes, and of the
//! square roots of the first 8. This test holds what the folds compute to the
//! numbers FIPS 180-4 prints (section 4.2.2 and section 5.3.3), so a fold that
//! computes another number is named here, before any lane replays a case.

use std::path::{Path, PathBuf};

use sce_build::generator::Language;
use sce_build::{compile_forge_file, ForgeCompileOptions};

/// FIPS 180-4, section 4.2.2: K0 to K63, as the standard prints them.
const FIPS_ROUND_CONSTANTS: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// FIPS 180-4, section 5.3.3: H0 to H7, as the standard prints them.
const FIPS_INITIAL_HASH: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// Every file the standard document is written as for Rust, joined.
fn rust_unit() -> String {
    let output = compile_forge_file(
        &repo_root().join("stdlib/hash/sha256.scxml"),
        Language::Rust,
        &[],
        &ForgeCompileOptions::default(),
    )
    .unwrap_or_else(|e| panic!("sce:std/hash/sha256 is written for Rust: {}", e.error));
    output.files.into_iter().map(|(_, text)| text).collect()
}

/// The table `name` of `values` as the Rust unit declares a folded array.
fn table(name: &str, values: &[u32]) -> String {
    format!(
        "pub static {name}: [u32; {}] = [{}];",
        values.len(),
        values
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(", ")
    )
}

#[test]
fn the_folded_round_constants_are_the_ones_fips_180_4_prints() {
    let code = rust_unit();
    let expected = table("ROUND_CONSTANTS", &FIPS_ROUND_CONSTANTS);
    assert!(
        code.contains(&expected),
        "the fold computes K0 to K63:\nwanted {expected}\nin:\n{code}"
    );
}

#[test]
fn the_folded_initial_hash_is_the_one_fips_180_4_prints() {
    let code = rust_unit();
    let expected = table("INITIAL_HASH", &FIPS_INITIAL_HASH);
    assert!(
        code.contains(&expected),
        "the fold computes H0 to H7:\nwanted {expected}\nin:\n{code}"
    );
}
