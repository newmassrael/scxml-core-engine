// SCE Forge: Auto-generated codec test-vector sidecar (RFC §synth-5-B)
// Companion to codec_length_ref_dotted_basic.rs — do not edit; regenerate from the source SCXML.

use super::codec_length_ref_dotted_basic::*;

#[test]
fn test_vector_codec_length_ref_dotted_basic_l41() {
    let actual = CodecLengthRefDottedBasic {
        carrier: 0x0u8,
        payload: (b"").into(),
    };
    let mut encoded_bytes = [0u8; 1];
    let mut sink = ::sce_forge_runtime::codec::SliceSink::new(&mut encoded_bytes);
    actual.encode(&mut sink).expect(
        "<sce:test-vector> at SCXML L41: encode refused the value or wrote past the 1 bytes the row expects",
    );
    let encoded: &[u8] = sink.into_written();
    let expected: &[u8] = &[0x00u8];
    assert_eq!(
        encoded, expected,
        "<sce:test-vector> at SCXML L41: encode produced {:?}, expected {:?}",
        encoded, expected
    );
    let sized = CodecLengthRefDottedBasicWire::size_of(&actual);
    assert_eq!(
        sized, encoded.len(),
        "<sce:test-vector> at SCXML L41: size_of said {} bytes, encode wrote {}",
        sized, encoded.len()
    );
    let mut cursor = ::sce_forge_runtime::codec::SceCursor::new(expected);
    let decoded = CodecLengthRefDottedBasic::decode(&mut cursor)
        .expect("<sce:test-vector> at SCXML L41: decode failed");
    assert_eq!(
        cursor.remaining(), 0,
        "<sce:test-vector> at SCXML L41: decode left {} bytes unconsumed",
        cursor.remaining()
    );
    assert_eq!(
        decoded.carrier, 0x0u8,
        "<sce:test-vector> at SCXML L41: field `carrier` mismatch"
    );
    assert_eq!(
        decoded.payload, b"",
        "<sce:test-vector> at SCXML L41: field `payload` mismatch"
    );
    // Owned-projection round-trip (acceptance #2): deep-copy the borrowed
    // decode into its no-alloc owned mirror and assert every field still
    // equals the oracle. An owned bytes or text field held within its bound
    // lends its value with the bounds, which compares against the `&[u8]` /
    // `&str` literal (docs/adr/0077 §3). `try_into_owned` is fallible (the bounded
    // copy re-checks the decode bound); the decode above already proved the
    // value fits, so the projection cannot fail here.
    let owned = CodecLengthRefDottedBasic::decode(&mut ::sce_forge_runtime::codec::SceCursor::new(expected))
        .expect("<sce:test-vector> at SCXML L41: decode for into_owned failed")
        .try_into_owned()
        .expect("<sce:test-vector> at SCXML L41: try_into_owned exceeded a bounded field");
    assert_eq!(
        owned.carrier, 0x0u8,
        "<sce:test-vector> at SCXML L41: into_owned field `carrier` mismatch"
    );
    assert_eq!(
        owned.payload.as_bytes(), b"",
        "<sce:test-vector> at SCXML L41: into_owned field `payload` mismatch"
    );
    // Owned→borrowed projection round-trip (acceptance #2): re-borrow the
    // owned mirror back into the zero-copy view and assert it re-encodes to
    // the exact oracle bytes — closing the borrowed→owned→borrowed loop so
    // an owned value reaches the borrowed-only `encode`. Every sidecar-
    // eligible codec is scalar / bytes / string (no bounded list reaches
    // this gate), so the projection is infallible.
    let mut reencoded_bytes = [0u8; 1];
    let mut sink = ::sce_forge_runtime::codec::SliceSink::new(&mut reencoded_bytes);
    owned.as_borrowed().encode(&mut sink).expect(
        "<sce:test-vector> at SCXML L41: as_borrowed encode refused the value or wrote past the 1 bytes the row expects",
    );
    let reencoded: &[u8] = sink.into_written();
    assert_eq!(
        reencoded, expected,
        "<sce:test-vector> at SCXML L41: as_borrowed re-encode mismatch"
    );
}
#[test]
fn test_vector_codec_length_ref_dotted_basic_l45() {
    let actual = CodecLengthRefDottedBasic {
        carrier: 0x21u8,
        payload: (b"\xaa\xbb").into(),
    };
    let mut encoded_bytes = [0u8; 3];
    let mut sink = ::sce_forge_runtime::codec::SliceSink::new(&mut encoded_bytes);
    actual.encode(&mut sink).expect(
        "<sce:test-vector> at SCXML L45: encode refused the value or wrote past the 3 bytes the row expects",
    );
    let encoded: &[u8] = sink.into_written();
    let expected: &[u8] = &[0x21u8, 0xaau8, 0xbbu8];
    assert_eq!(
        encoded, expected,
        "<sce:test-vector> at SCXML L45: encode produced {:?}, expected {:?}",
        encoded, expected
    );
    let sized = CodecLengthRefDottedBasicWire::size_of(&actual);
    assert_eq!(
        sized, encoded.len(),
        "<sce:test-vector> at SCXML L45: size_of said {} bytes, encode wrote {}",
        sized, encoded.len()
    );
    let mut cursor = ::sce_forge_runtime::codec::SceCursor::new(expected);
    let decoded = CodecLengthRefDottedBasic::decode(&mut cursor)
        .expect("<sce:test-vector> at SCXML L45: decode failed");
    assert_eq!(
        cursor.remaining(), 0,
        "<sce:test-vector> at SCXML L45: decode left {} bytes unconsumed",
        cursor.remaining()
    );
    assert_eq!(
        decoded.carrier, 0x21u8,
        "<sce:test-vector> at SCXML L45: field `carrier` mismatch"
    );
    assert_eq!(
        decoded.payload, b"\xaa\xbb",
        "<sce:test-vector> at SCXML L45: field `payload` mismatch"
    );
    // Owned-projection round-trip (acceptance #2): deep-copy the borrowed
    // decode into its no-alloc owned mirror and assert every field still
    // equals the oracle. An owned bytes or text field held within its bound
    // lends its value with the bounds, which compares against the `&[u8]` /
    // `&str` literal (docs/adr/0077 §3). `try_into_owned` is fallible (the bounded
    // copy re-checks the decode bound); the decode above already proved the
    // value fits, so the projection cannot fail here.
    let owned = CodecLengthRefDottedBasic::decode(&mut ::sce_forge_runtime::codec::SceCursor::new(expected))
        .expect("<sce:test-vector> at SCXML L45: decode for into_owned failed")
        .try_into_owned()
        .expect("<sce:test-vector> at SCXML L45: try_into_owned exceeded a bounded field");
    assert_eq!(
        owned.carrier, 0x21u8,
        "<sce:test-vector> at SCXML L45: into_owned field `carrier` mismatch"
    );
    assert_eq!(
        owned.payload.as_bytes(), b"\xaa\xbb",
        "<sce:test-vector> at SCXML L45: into_owned field `payload` mismatch"
    );
    // Owned→borrowed projection round-trip (acceptance #2): re-borrow the
    // owned mirror back into the zero-copy view and assert it re-encodes to
    // the exact oracle bytes — closing the borrowed→owned→borrowed loop so
    // an owned value reaches the borrowed-only `encode`. Every sidecar-
    // eligible codec is scalar / bytes / string (no bounded list reaches
    // this gate), so the projection is infallible.
    let mut reencoded_bytes = [0u8; 3];
    let mut sink = ::sce_forge_runtime::codec::SliceSink::new(&mut reencoded_bytes);
    owned.as_borrowed().encode(&mut sink).expect(
        "<sce:test-vector> at SCXML L45: as_borrowed encode refused the value or wrote past the 3 bytes the row expects",
    );
    let reencoded: &[u8] = sink.into_written();
    assert_eq!(
        reencoded, expected,
        "<sce:test-vector> at SCXML L45: as_borrowed re-encode mismatch"
    );
}
#[test]
fn test_vector_codec_length_ref_dotted_basic_l49() {
    let actual = CodecLengthRefDottedBasic {
        carrier: 0xf5u8,
        payload: (b"\x00\x01\x02\x03\x04\x05\x06\x07\x08\x09\x0a\x0b\x0c\x0d\x0e").into(),
    };
    let mut encoded_bytes = [0u8; 16];
    let mut sink = ::sce_forge_runtime::codec::SliceSink::new(&mut encoded_bytes);
    actual.encode(&mut sink).expect(
        "<sce:test-vector> at SCXML L49: encode refused the value or wrote past the 16 bytes the row expects",
    );
    let encoded: &[u8] = sink.into_written();
    let expected: &[u8] = &[0xf5u8, 0x00u8, 0x01u8, 0x02u8, 0x03u8, 0x04u8, 0x05u8, 0x06u8, 0x07u8, 0x08u8, 0x09u8, 0x0au8, 0x0bu8, 0x0cu8, 0x0du8, 0x0eu8];
    assert_eq!(
        encoded, expected,
        "<sce:test-vector> at SCXML L49: encode produced {:?}, expected {:?}",
        encoded, expected
    );
    let sized = CodecLengthRefDottedBasicWire::size_of(&actual);
    assert_eq!(
        sized, encoded.len(),
        "<sce:test-vector> at SCXML L49: size_of said {} bytes, encode wrote {}",
        sized, encoded.len()
    );
    let mut cursor = ::sce_forge_runtime::codec::SceCursor::new(expected);
    let decoded = CodecLengthRefDottedBasic::decode(&mut cursor)
        .expect("<sce:test-vector> at SCXML L49: decode failed");
    assert_eq!(
        cursor.remaining(), 0,
        "<sce:test-vector> at SCXML L49: decode left {} bytes unconsumed",
        cursor.remaining()
    );
    assert_eq!(
        decoded.carrier, 0xf5u8,
        "<sce:test-vector> at SCXML L49: field `carrier` mismatch"
    );
    assert_eq!(
        decoded.payload, b"\x00\x01\x02\x03\x04\x05\x06\x07\x08\x09\x0a\x0b\x0c\x0d\x0e",
        "<sce:test-vector> at SCXML L49: field `payload` mismatch"
    );
    // Owned-projection round-trip (acceptance #2): deep-copy the borrowed
    // decode into its no-alloc owned mirror and assert every field still
    // equals the oracle. An owned bytes or text field held within its bound
    // lends its value with the bounds, which compares against the `&[u8]` /
    // `&str` literal (docs/adr/0077 §3). `try_into_owned` is fallible (the bounded
    // copy re-checks the decode bound); the decode above already proved the
    // value fits, so the projection cannot fail here.
    let owned = CodecLengthRefDottedBasic::decode(&mut ::sce_forge_runtime::codec::SceCursor::new(expected))
        .expect("<sce:test-vector> at SCXML L49: decode for into_owned failed")
        .try_into_owned()
        .expect("<sce:test-vector> at SCXML L49: try_into_owned exceeded a bounded field");
    assert_eq!(
        owned.carrier, 0xf5u8,
        "<sce:test-vector> at SCXML L49: into_owned field `carrier` mismatch"
    );
    assert_eq!(
        owned.payload.as_bytes(), b"\x00\x01\x02\x03\x04\x05\x06\x07\x08\x09\x0a\x0b\x0c\x0d\x0e",
        "<sce:test-vector> at SCXML L49: into_owned field `payload` mismatch"
    );
    // Owned→borrowed projection round-trip (acceptance #2): re-borrow the
    // owned mirror back into the zero-copy view and assert it re-encodes to
    // the exact oracle bytes — closing the borrowed→owned→borrowed loop so
    // an owned value reaches the borrowed-only `encode`. Every sidecar-
    // eligible codec is scalar / bytes / string (no bounded list reaches
    // this gate), so the projection is infallible.
    let mut reencoded_bytes = [0u8; 16];
    let mut sink = ::sce_forge_runtime::codec::SliceSink::new(&mut reencoded_bytes);
    owned.as_borrowed().encode(&mut sink).expect(
        "<sce:test-vector> at SCXML L49: as_borrowed encode refused the value or wrote past the 16 bytes the row expects",
    );
    let reencoded: &[u8] = sink.into_written();
    assert_eq!(
        reencoded, expected,
        "<sce:test-vector> at SCXML L49: as_borrowed re-encode mismatch"
    );
}
