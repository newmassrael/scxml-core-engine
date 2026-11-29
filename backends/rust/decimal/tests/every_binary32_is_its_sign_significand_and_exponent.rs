// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The sign, significand and exponent of every binary32 (docs/adr/0162, D13).
//!
//! The proof of `toDecimal` is stated over a binary number's sign,
//! significand and exponent; that `Binary::parts` reads them out of the bits
//! is what the proof takes as given (`docs/formal/README.md`). This test reads
//! every one of the 2^32 binary32 bit patterns: a NaN and an infinity have no
//! parts, and every other value is exactly `(-1)^negative significand
//! 2^exponent`, its significand below `2^24` and its exponent from `-149`
//! to `104`, checked against the binary64 the value widens to exactly.

use sce_decimal::Binary;

/// `2^exponent` as a binary64, built from its bits: exact for every exponent
/// of a binary32.
fn power_of_two(exponent: i32) -> f64 {
    let biased = u64::try_from(exponent + 1023).expect("a normal binary64 exponent");
    f64::from_bits(biased << 52)
}

fn check(bits: u32) {
    let value = f32::from_bits(bits);
    match value.parts() {
        None => assert!(
            !value.is_finite(),
            "{bits:#010x} is finite and has no parts"
        ),
        Some((negative, significand, exponent)) => {
            assert!(
                value.is_finite(),
                "{bits:#010x} is not finite and has parts"
            );
            assert!(
                significand < 1 << 24 && (-149..=104).contains(&exponent),
                "{bits:#010x}: significand {significand}, exponent {exponent}"
            );
            assert_eq!(negative, value.is_sign_negative(), "{bits:#010x}: sign");
            // A significand below 2^24 is exact in a binary64, and so is its
            // product with a power of two in range.
            let magnitude = significand as f64 * power_of_two(exponent);
            assert_eq!(
                magnitude.to_bits(),
                f64::from(value).abs().to_bits(),
                "{bits:#010x}: {significand} * 2^{exponent}"
            );
        }
    }
}

#[test]
fn every_binary32_is_its_sign_significand_and_exponent() {
    let workers =
        std::thread::available_parallelism().map_or(4, std::num::NonZeroUsize::get) as u64;
    let span = (1u64 << 32).div_ceil(workers);
    std::thread::scope(|scope| {
        for worker in 0..workers {
            scope.spawn(move || {
                let first = worker * span;
                let last = ((worker + 1) * span).min(1 << 32);
                for bits in first..last {
                    check(u32::try_from(bits).expect("a pattern of 32 bits"));
                }
            });
        }
    });
}
