// SCE Forge: Auto-generated codec test-vector sidecar (RFC §synth-5-B)
// Companion to codec_zenoh_close.rs — do not edit; regenerate from the source SCXML.

use super::codec_zenoh_close::*;

#[test]
fn test_vector_codec_zenoh_close_l27() {
    let actual = CodecZenohClose {
        reason: 0x0u8,
    };
    let mut encoded_bytes = [0u8; 1];
    let mut sink = ::sce_forge_runtime::codec::SliceSink::new(&mut encoded_bytes);
    actual.encode(&mut sink).expect(
        "<sce:test-vector> at SCXML L27: encode refused the value or wrote past the 1 bytes the row expects",
    );
    let encoded: &[u8] = sink.into_written();
    let expected: &[u8] = &[0x00u8];
    assert_eq!(
        encoded, expected,
        "<sce:test-vector> at SCXML L27: encode produced {:?}, expected {:?}",
        encoded, expected
    );
    let sized = CodecZenohCloseWire::size_of(&actual);
    assert_eq!(
        sized, encoded.len(),
        "<sce:test-vector> at SCXML L27: size_of said {} bytes, encode wrote {}",
        sized, encoded.len()
    );
    let mut cursor = ::sce_forge_runtime::codec::SceCursor::new(expected);
    let decoded = CodecZenohClose::decode(&mut cursor)
        .expect("<sce:test-vector> at SCXML L27: decode failed");
    assert_eq!(
        cursor.remaining(), 0,
        "<sce:test-vector> at SCXML L27: decode left {} bytes unconsumed",
        cursor.remaining()
    );
    assert_eq!(
        decoded.reason, 0x0u8,
        "<sce:test-vector> at SCXML L27: field `reason` mismatch"
    );
}
#[test]
fn test_vector_codec_zenoh_close_l30() {
    let actual = CodecZenohClose {
        reason: 0x1u8,
    };
    let mut encoded_bytes = [0u8; 1];
    let mut sink = ::sce_forge_runtime::codec::SliceSink::new(&mut encoded_bytes);
    actual.encode(&mut sink).expect(
        "<sce:test-vector> at SCXML L30: encode refused the value or wrote past the 1 bytes the row expects",
    );
    let encoded: &[u8] = sink.into_written();
    let expected: &[u8] = &[0x01u8];
    assert_eq!(
        encoded, expected,
        "<sce:test-vector> at SCXML L30: encode produced {:?}, expected {:?}",
        encoded, expected
    );
    let sized = CodecZenohCloseWire::size_of(&actual);
    assert_eq!(
        sized, encoded.len(),
        "<sce:test-vector> at SCXML L30: size_of said {} bytes, encode wrote {}",
        sized, encoded.len()
    );
    let mut cursor = ::sce_forge_runtime::codec::SceCursor::new(expected);
    let decoded = CodecZenohClose::decode(&mut cursor)
        .expect("<sce:test-vector> at SCXML L30: decode failed");
    assert_eq!(
        cursor.remaining(), 0,
        "<sce:test-vector> at SCXML L30: decode left {} bytes unconsumed",
        cursor.remaining()
    );
    assert_eq!(
        decoded.reason, 0x1u8,
        "<sce:test-vector> at SCXML L30: field `reason` mismatch"
    );
}
#[test]
fn test_vector_codec_zenoh_close_l33() {
    let actual = CodecZenohClose {
        reason: 0x2u8,
    };
    let mut encoded_bytes = [0u8; 1];
    let mut sink = ::sce_forge_runtime::codec::SliceSink::new(&mut encoded_bytes);
    actual.encode(&mut sink).expect(
        "<sce:test-vector> at SCXML L33: encode refused the value or wrote past the 1 bytes the row expects",
    );
    let encoded: &[u8] = sink.into_written();
    let expected: &[u8] = &[0x02u8];
    assert_eq!(
        encoded, expected,
        "<sce:test-vector> at SCXML L33: encode produced {:?}, expected {:?}",
        encoded, expected
    );
    let sized = CodecZenohCloseWire::size_of(&actual);
    assert_eq!(
        sized, encoded.len(),
        "<sce:test-vector> at SCXML L33: size_of said {} bytes, encode wrote {}",
        sized, encoded.len()
    );
    let mut cursor = ::sce_forge_runtime::codec::SceCursor::new(expected);
    let decoded = CodecZenohClose::decode(&mut cursor)
        .expect("<sce:test-vector> at SCXML L33: decode failed");
    assert_eq!(
        cursor.remaining(), 0,
        "<sce:test-vector> at SCXML L33: decode left {} bytes unconsumed",
        cursor.remaining()
    );
    assert_eq!(
        decoded.reason, 0x2u8,
        "<sce:test-vector> at SCXML L33: field `reason` mismatch"
    );
}
#[test]
fn test_vector_codec_zenoh_close_l36() {
    let actual = CodecZenohClose {
        reason: 0xffu8,
    };
    let mut encoded_bytes = [0u8; 1];
    let mut sink = ::sce_forge_runtime::codec::SliceSink::new(&mut encoded_bytes);
    actual.encode(&mut sink).expect(
        "<sce:test-vector> at SCXML L36: encode refused the value or wrote past the 1 bytes the row expects",
    );
    let encoded: &[u8] = sink.into_written();
    let expected: &[u8] = &[0xffu8];
    assert_eq!(
        encoded, expected,
        "<sce:test-vector> at SCXML L36: encode produced {:?}, expected {:?}",
        encoded, expected
    );
    let sized = CodecZenohCloseWire::size_of(&actual);
    assert_eq!(
        sized, encoded.len(),
        "<sce:test-vector> at SCXML L36: size_of said {} bytes, encode wrote {}",
        sized, encoded.len()
    );
    let mut cursor = ::sce_forge_runtime::codec::SceCursor::new(expected);
    let decoded = CodecZenohClose::decode(&mut cursor)
        .expect("<sce:test-vector> at SCXML L36: decode failed");
    assert_eq!(
        cursor.remaining(), 0,
        "<sce:test-vector> at SCXML L36: decode left {} bytes unconsumed",
        cursor.remaining()
    );
    assert_eq!(
        decoded.reason, 0xffu8,
        "<sce:test-vector> at SCXML L36: field `reason` mismatch"
    );
}
