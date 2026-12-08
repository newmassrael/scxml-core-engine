// SCE Forge: Auto-generated codec test-vector sidecar (RFC §synth-5-B)
// Companion to codec_length_ref_uint32_le.rs — do not edit; regenerate from the source SCXML.

use super::codec_length_ref_uint32_le::*;

#[test]
fn test_vector_codec_length_ref_uint32_le_l21() {
    let actual = CodecLengthRefUint32Le {
        payload_len: 0x0u32,
        payload: (b"").into(),
    };
    let mut encoded_bytes = [0u8; 4];
    let mut sink = ::sce_forge_runtime::codec::SliceSink::new(&mut encoded_bytes);
    actual.encode(&mut sink).expect(
        "<sce:test-vector> at SCXML L21: encode refused the value or wrote past the 4 bytes the row expects",
    );
    let encoded: &[u8] = sink.into_written();
    let expected: &[u8] = &[0x00u8, 0x00u8, 0x00u8, 0x00u8];
    assert_eq!(
        encoded, expected,
        "<sce:test-vector> at SCXML L21: encode produced {:?}, expected {:?}",
        encoded, expected
    );
    let sized = CodecLengthRefUint32LeWire::size_of(&actual);
    assert_eq!(
        sized, encoded.len(),
        "<sce:test-vector> at SCXML L21: size_of said {} bytes, encode wrote {}",
        sized, encoded.len()
    );
    let mut cursor = ::sce_forge_runtime::codec::SceCursor::new(expected);
    let decoded = CodecLengthRefUint32Le::decode(&mut cursor)
        .expect("<sce:test-vector> at SCXML L21: decode failed");
    assert_eq!(
        cursor.remaining(), 0,
        "<sce:test-vector> at SCXML L21: decode left {} bytes unconsumed",
        cursor.remaining()
    );
    assert_eq!(
        decoded.payload_len, 0x0u32,
        "<sce:test-vector> at SCXML L21: field `payload_len` mismatch"
    );
    assert_eq!(
        decoded.payload, b"",
        "<sce:test-vector> at SCXML L21: field `payload` mismatch"
    );
    // Owned-projection round-trip (acceptance #2): deep-copy the borrowed
    // decode into its no-alloc owned mirror and assert every field still
    // equals the oracle. An owned bytes or text field held within its bound
    // lends its value with the bounds, which compares against the `&[u8]` /
    // `&str` literal (docs/adr/0077 §3). `try_into_owned` is fallible (the bounded
    // copy re-checks the decode bound); the decode above already proved the
    // value fits, so the projection cannot fail here.
    let owned = CodecLengthRefUint32Le::decode(&mut ::sce_forge_runtime::codec::SceCursor::new(expected))
        .expect("<sce:test-vector> at SCXML L21: decode for into_owned failed")
        .try_into_owned()
        .expect("<sce:test-vector> at SCXML L21: try_into_owned exceeded a bounded field");
    assert_eq!(
        owned.payload_len, 0x0u32,
        "<sce:test-vector> at SCXML L21: into_owned field `payload_len` mismatch"
    );
    assert_eq!(
        owned.payload.as_bytes(), b"",
        "<sce:test-vector> at SCXML L21: into_owned field `payload` mismatch"
    );
    // Owned→borrowed projection round-trip (acceptance #2): re-borrow the
    // owned mirror back into the zero-copy view and assert it re-encodes to
    // the exact oracle bytes — closing the borrowed→owned→borrowed loop so
    // an owned value reaches the borrowed-only `encode`. Every sidecar-
    // eligible codec is scalar / bytes / string (no bounded list reaches
    // this gate), so the projection is infallible.
    let mut reencoded_bytes = [0u8; 4];
    let mut sink = ::sce_forge_runtime::codec::SliceSink::new(&mut reencoded_bytes);
    owned.as_borrowed().encode(&mut sink).expect(
        "<sce:test-vector> at SCXML L21: as_borrowed encode refused the value or wrote past the 4 bytes the row expects",
    );
    let reencoded: &[u8] = sink.into_written();
    assert_eq!(
        reencoded, expected,
        "<sce:test-vector> at SCXML L21: as_borrowed re-encode mismatch"
    );
}
#[test]
fn test_vector_codec_length_ref_uint32_le_l25() {
    let actual = CodecLengthRefUint32Le {
        payload_len: 0x4u32,
        payload: (b"\xaa\xbb\xcc\xdd").into(),
    };
    let mut encoded_bytes = [0u8; 8];
    let mut sink = ::sce_forge_runtime::codec::SliceSink::new(&mut encoded_bytes);
    actual.encode(&mut sink).expect(
        "<sce:test-vector> at SCXML L25: encode refused the value or wrote past the 8 bytes the row expects",
    );
    let encoded: &[u8] = sink.into_written();
    let expected: &[u8] = &[0x04u8, 0x00u8, 0x00u8, 0x00u8, 0xaau8, 0xbbu8, 0xccu8, 0xddu8];
    assert_eq!(
        encoded, expected,
        "<sce:test-vector> at SCXML L25: encode produced {:?}, expected {:?}",
        encoded, expected
    );
    let sized = CodecLengthRefUint32LeWire::size_of(&actual);
    assert_eq!(
        sized, encoded.len(),
        "<sce:test-vector> at SCXML L25: size_of said {} bytes, encode wrote {}",
        sized, encoded.len()
    );
    let mut cursor = ::sce_forge_runtime::codec::SceCursor::new(expected);
    let decoded = CodecLengthRefUint32Le::decode(&mut cursor)
        .expect("<sce:test-vector> at SCXML L25: decode failed");
    assert_eq!(
        cursor.remaining(), 0,
        "<sce:test-vector> at SCXML L25: decode left {} bytes unconsumed",
        cursor.remaining()
    );
    assert_eq!(
        decoded.payload_len, 0x4u32,
        "<sce:test-vector> at SCXML L25: field `payload_len` mismatch"
    );
    assert_eq!(
        decoded.payload, b"\xaa\xbb\xcc\xdd",
        "<sce:test-vector> at SCXML L25: field `payload` mismatch"
    );
    // Owned-projection round-trip (acceptance #2): deep-copy the borrowed
    // decode into its no-alloc owned mirror and assert every field still
    // equals the oracle. An owned bytes or text field held within its bound
    // lends its value with the bounds, which compares against the `&[u8]` /
    // `&str` literal (docs/adr/0077 §3). `try_into_owned` is fallible (the bounded
    // copy re-checks the decode bound); the decode above already proved the
    // value fits, so the projection cannot fail here.
    let owned = CodecLengthRefUint32Le::decode(&mut ::sce_forge_runtime::codec::SceCursor::new(expected))
        .expect("<sce:test-vector> at SCXML L25: decode for into_owned failed")
        .try_into_owned()
        .expect("<sce:test-vector> at SCXML L25: try_into_owned exceeded a bounded field");
    assert_eq!(
        owned.payload_len, 0x4u32,
        "<sce:test-vector> at SCXML L25: into_owned field `payload_len` mismatch"
    );
    assert_eq!(
        owned.payload.as_bytes(), b"\xaa\xbb\xcc\xdd",
        "<sce:test-vector> at SCXML L25: into_owned field `payload` mismatch"
    );
    // Owned→borrowed projection round-trip (acceptance #2): re-borrow the
    // owned mirror back into the zero-copy view and assert it re-encodes to
    // the exact oracle bytes — closing the borrowed→owned→borrowed loop so
    // an owned value reaches the borrowed-only `encode`. Every sidecar-
    // eligible codec is scalar / bytes / string (no bounded list reaches
    // this gate), so the projection is infallible.
    let mut reencoded_bytes = [0u8; 8];
    let mut sink = ::sce_forge_runtime::codec::SliceSink::new(&mut reencoded_bytes);
    owned.as_borrowed().encode(&mut sink).expect(
        "<sce:test-vector> at SCXML L25: as_borrowed encode refused the value or wrote past the 8 bytes the row expects",
    );
    let reencoded: &[u8] = sink.into_written();
    assert_eq!(
        reencoded, expected,
        "<sce:test-vector> at SCXML L25: as_borrowed re-encode mismatch"
    );
}
#[test]
fn test_vector_codec_length_ref_uint32_le_l29() {
    let actual = CodecLengthRefUint32Le {
        payload_len: 0x100u32,
        payload: (b"\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff").into(),
    };
    let mut encoded_bytes = [0u8; 260];
    let mut sink = ::sce_forge_runtime::codec::SliceSink::new(&mut encoded_bytes);
    actual.encode(&mut sink).expect(
        "<sce:test-vector> at SCXML L29: encode refused the value or wrote past the 260 bytes the row expects",
    );
    let encoded: &[u8] = sink.into_written();
    let expected: &[u8] = &[0x00u8, 0x01u8, 0x00u8, 0x00u8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8, 0xffu8];
    assert_eq!(
        encoded, expected,
        "<sce:test-vector> at SCXML L29: encode produced {:?}, expected {:?}",
        encoded, expected
    );
    let sized = CodecLengthRefUint32LeWire::size_of(&actual);
    assert_eq!(
        sized, encoded.len(),
        "<sce:test-vector> at SCXML L29: size_of said {} bytes, encode wrote {}",
        sized, encoded.len()
    );
    let mut cursor = ::sce_forge_runtime::codec::SceCursor::new(expected);
    let decoded = CodecLengthRefUint32Le::decode(&mut cursor)
        .expect("<sce:test-vector> at SCXML L29: decode failed");
    assert_eq!(
        cursor.remaining(), 0,
        "<sce:test-vector> at SCXML L29: decode left {} bytes unconsumed",
        cursor.remaining()
    );
    assert_eq!(
        decoded.payload_len, 0x100u32,
        "<sce:test-vector> at SCXML L29: field `payload_len` mismatch"
    );
    assert_eq!(
        decoded.payload, b"\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff",
        "<sce:test-vector> at SCXML L29: field `payload` mismatch"
    );
    // Owned-projection round-trip (acceptance #2): deep-copy the borrowed
    // decode into its no-alloc owned mirror and assert every field still
    // equals the oracle. An owned bytes or text field held within its bound
    // lends its value with the bounds, which compares against the `&[u8]` /
    // `&str` literal (docs/adr/0077 §3). `try_into_owned` is fallible (the bounded
    // copy re-checks the decode bound); the decode above already proved the
    // value fits, so the projection cannot fail here.
    let owned = CodecLengthRefUint32Le::decode(&mut ::sce_forge_runtime::codec::SceCursor::new(expected))
        .expect("<sce:test-vector> at SCXML L29: decode for into_owned failed")
        .try_into_owned()
        .expect("<sce:test-vector> at SCXML L29: try_into_owned exceeded a bounded field");
    assert_eq!(
        owned.payload_len, 0x100u32,
        "<sce:test-vector> at SCXML L29: into_owned field `payload_len` mismatch"
    );
    assert_eq!(
        owned.payload.as_bytes(), b"\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff",
        "<sce:test-vector> at SCXML L29: into_owned field `payload` mismatch"
    );
    // Owned→borrowed projection round-trip (acceptance #2): re-borrow the
    // owned mirror back into the zero-copy view and assert it re-encodes to
    // the exact oracle bytes — closing the borrowed→owned→borrowed loop so
    // an owned value reaches the borrowed-only `encode`. Every sidecar-
    // eligible codec is scalar / bytes / string (no bounded list reaches
    // this gate), so the projection is infallible.
    let mut reencoded_bytes = [0u8; 260];
    let mut sink = ::sce_forge_runtime::codec::SliceSink::new(&mut reencoded_bytes);
    owned.as_borrowed().encode(&mut sink).expect(
        "<sce:test-vector> at SCXML L29: as_borrowed encode refused the value or wrote past the 260 bytes the row expects",
    );
    let reencoded: &[u8] = sink.into_written();
    assert_eq!(
        reencoded, expected,
        "<sce:test-vector> at SCXML L29: as_borrowed re-encode mismatch"
    );
}
