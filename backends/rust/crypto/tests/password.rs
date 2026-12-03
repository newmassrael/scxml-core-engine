// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Argon2id as `sce_rust_crypto::password` computes and writes it (ADR 0183, D3 to D5), held to the
//! known answers of the reference implementation (phc-winner-argon2, `src/test.c`, Argon2id of
//! version 19; the argon2 crate's own known-answer tests carry the same), at 64 MiB and one lane, the
//! memory and the lanes the standard cost asks, and at 256 KiB for the forms that judge the lanes:
//! each tag computed, each PHC string written byte for byte, and each read back by a verification
//! that answers what the host's cost of today makes of it.

use sce_rust_crypto::bytes_of_hex;
use sce_rust_crypto::password::{derive, verify, Cost, Phc, Verdict};

/// One known answer: the cost, the password, the salt, the tag in hexadecimal and the PHC string.
struct Known {
    cost: Cost,
    password: &'static [u8],
    salt: &'static [u8],
    tag: &'static str,
    phc: &'static str,
}

/// The cost of `passes` passes over `memory_kib` KiB in `lanes` lanes.
const fn cost(passes: u32, memory_kib: u32, lanes: u32) -> Cost {
    Cost {
        memory_kib,
        passes,
        lanes,
    }
}

const KNOWN: [Known; 7] = [
    Known {
        cost: cost(2, 65536, 1),
        password: b"password",
        salt: b"somesalt",
        tag: "09316115d5cf24ed5a15a31a3ba326e5cf32edc24702987c02b6566f61913cf7",
        phc:
            "$argon2id$v=19$m=65536,t=2,p=1$c29tZXNhbHQ$CTFhFdXPJO1aFaMaO6Mm5c8y7cJHAph8ArZWb2GRPPc",
    },
    Known {
        cost: cost(1, 65536, 1),
        password: b"password",
        salt: b"somesalt",
        tag: "f6a5adc1ba723dddef9b5ac1d464e180fcd9dffc9d1cbf76cca2fed795d9ca98",
        phc:
            "$argon2id$v=19$m=65536,t=1,p=1$c29tZXNhbHQ$9qWtwbpyPd3vm1rB1GThgPzZ3/ydHL92zKL+15XZypg",
    },
    Known {
        cost: cost(4, 65536, 1),
        password: b"password",
        salt: b"somesalt",
        tag: "9025d48e68ef7395cca9079da4c4ec3affb3c8911fe4f86d1a2520856f63172c",
        phc:
            "$argon2id$v=19$m=65536,t=4,p=1$c29tZXNhbHQ$kCXUjmjvc5XMqQedpMTsOv+zyJEf5PhtGiUghW9jFyw",
    },
    Known {
        cost: cost(2, 65536, 1),
        password: b"differentpassword",
        salt: b"somesalt",
        tag: "0b84d652cf6b0c4beaef0dfe278ba6a80df6696281d7e0d2891b817d8c458fde",
        phc:
            "$argon2id$v=19$m=65536,t=2,p=1$c29tZXNhbHQ$C4TWUs9rDEvq7w3+J4umqA32aWKB1+DSiRuBfYxFj94",
    },
    Known {
        cost: cost(2, 65536, 1),
        password: b"password",
        salt: b"diffsalt",
        tag: "bdf32b05ccc42eb15d58fd19b1f856b113da1e9a5874fdcc544308565aa8141c",
        phc:
            "$argon2id$v=19$m=65536,t=2,p=1$ZGlmZnNhbHQ$vfMrBczELrFdWP0ZsfhWsRPaHppYdP3MVEMIVlqoFBw",
    },
    Known {
        cost: cost(2, 256, 1),
        password: b"password",
        salt: b"somesalt",
        tag: "9dfeb910e80bad0311fee20f9c0e2b12c17987b4cac90c2ef54d5b3021c68bfe",
        phc: "$argon2id$v=19$m=256,t=2,p=1$c29tZXNhbHQ$nf65EOgLrQMR/uIPnA4rEsF5h7TKyQwu9U1bMCHGi/4",
    },
    Known {
        cost: cost(2, 256, 2),
        password: b"password",
        salt: b"somesalt",
        tag: "6d093c501fd5999645e0ea3bf620d7b8be7fd2db59c20d9fff9539da2bf57037",
        phc: "$argon2id$v=19$m=256,t=2,p=2$c29tZXNhbHQ$bQk8UB/VmZZF4Oo79iDXuL5/0ttZwg2f/5U52iv1cDc",
    },
];

#[test]
fn each_known_answer_is_computed_and_written_as_the_reference_writes_it() {
    for known in &KNOWN {
        let want = bytes_of_hex(known.tag).expect("the vector's tag is hexadecimal");
        let mut tag = vec![0u8; want.len()];
        derive(known.password, known.salt, known.cost, &mut tag).expect("the cost computes");
        assert_eq!(tag, want, "{}", known.phc);
        let written = Phc {
            cost: known.cost,
            salt: known.salt.to_vec(),
            tag,
        }
        .text();
        assert_eq!(written, known.phc);
        let read = Phc::parse(known.phc).expect("the reference's string reads");
        assert_eq!(read.cost, known.cost);
        assert_eq!(read.salt, known.salt);
        assert_eq!(read.tag, want);
    }
}

/// A string the reference made verifies its password, and since none of them is at the standard
/// cost with this module's salt of 16 bytes, each answers that it is to be made again; another
/// password is no match.
#[test]
fn a_string_of_another_cost_or_form_verifies_and_is_to_be_made_again() {
    let two_passes = &KNOWN[0];
    assert_eq!(
        two_passes.cost,
        Cost {
            passes: 2,
            ..Cost::STANDARD
        }
    );
    assert_eq!(
        verify(b"password", two_passes.phc, Cost::STANDARD, Cost::CEILING),
        Ok(Verdict::NeedsRehash),
        "64 MiB and one lane, but two passes and a salt of 8 bytes"
    );
    assert_eq!(
        verify(
            b"differentpassword",
            two_passes.phc,
            Cost::STANDARD,
            Cost::CEILING
        ),
        Ok(Verdict::NoMatch)
    );
    let two_lanes = &KNOWN[6];
    assert_eq!(two_lanes.cost.lanes, 2);
    assert_eq!(
        verify(b"password", two_lanes.phc, Cost::STANDARD, Cost::CEILING),
        Ok(Verdict::NeedsRehash),
        "a string of two lanes, which this module does not make"
    );
    // At its own cost, the salt of 8 bytes still asks that it be made again.
    assert_eq!(
        verify(b"password", two_lanes.phc, two_lanes.cost, Cost::CEILING),
        Ok(Verdict::NeedsRehash)
    );
}
