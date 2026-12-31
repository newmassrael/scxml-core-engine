// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// A CBOR codec whose entries are called what its generated decode calls its own
// locals (`cursor`, `c`, `count`, `i`, `value`), generated for Rust from
// `sce-build/tests/fixtures/cbor_codec/codec_cbor_generator_names.scxml`: it
// compiles, and it reads and writes the map its document states.
#![cfg(feature = "alloc")]

#[allow(dead_code)]
mod codec_cbor_generator_names {
    include!(concat!(env!("OUT_DIR"), "/codec_cbor_generator_names.rs"));
}

use codec_cbor_generator_names::CodecCborGeneratorNames;
use sce_forge_runtime::codec::{CodecError, SceCursor};

#[test]
fn an_entry_called_as_a_local_of_the_decode_is_read_and_written() {
    let names = CodecCborGeneratorNames {
        cursor: 1,
        c: Some(true),
        count: Some(500),
        i: Some(3),
        value: 4,
    };
    // { 0: 1, 1: true, 2: 500, 3: 3, 4: 4 }
    let bytes = [
        0xa5, 0x00, 0x01, 0x01, 0xf5, 0x02, 0x19, 0x01, 0xf4, 0x03, 0x03, 0x04, 0x04,
    ];
    assert_eq!(names.encode_to_vec(), bytes);
    let mut cursor = SceCursor::new(&bytes);
    assert_eq!(CodecCborGeneratorNames::decode(&mut cursor), Ok(names));
    assert_eq!(cursor.remaining(), 0);

    // The count of entries is the map's: two of them, one missing, one twice.
    let least = [0xa2, 0x00, 0x01, 0x04, 0x04];
    assert_eq!(
        CodecCborGeneratorNames::decode(&mut SceCursor::new(&least)).map(|read| read.count),
        Ok(None)
    );
    for (bytes, refused) in [
        (&[0xa1, 0x00, 0x01][..], CodecError::CborRequiredKeyMissing),
        (
            &[0xa2, 0x00, 0x01, 0x00, 0x01],
            CodecError::CborDuplicateKey,
        ),
    ] {
        assert_eq!(
            CodecCborGeneratorNames::decode(&mut SceCursor::new(bytes)),
            Err(refused)
        );
    }
}
