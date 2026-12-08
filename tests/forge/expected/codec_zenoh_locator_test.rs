// SCE Forge: Auto-generated codec test-vector sidecar (RFC §synth-5-B)
// Companion to codec_zenoh_locator.rs — do not edit; regenerate from the source SCXML.

use super::codec_zenoh_locator::*;

#[test]
fn test_vector_codec_zenoh_locator_l39() {
    let actual = CodecZenohLocator {
        locator_len: 0x0u64,
        locator: ::sce_forge_runtime::codec::Bounded::new(::sce_forge_runtime::codec::FrameText::new("")).expect("<sce:test-vector> at SCXML L39: `locator` within its bound"),
    };
    let mut encoded_bytes = [0u8; 1];
    let mut sink = ::sce_forge_runtime::codec::SliceSink::new(&mut encoded_bytes);
    actual.encode(&mut sink).expect(
        "<sce:test-vector> at SCXML L39: encode refused the value or wrote past the 1 bytes the row expects",
    );
    let encoded: &[u8] = sink.into_written();
    let expected: &[u8] = &[0x00u8];
    assert_eq!(
        encoded, expected,
        "<sce:test-vector> at SCXML L39: encode produced {:?}, expected {:?}",
        encoded, expected
    );
    let sized = CodecZenohLocatorWire::size_of(&actual);
    assert_eq!(
        sized, encoded.len(),
        "<sce:test-vector> at SCXML L39: size_of said {} bytes, encode wrote {}",
        sized, encoded.len()
    );
    let mut cursor = ::sce_forge_runtime::codec::SceCursor::new(expected);
    let decoded = CodecZenohLocator::decode(&mut cursor)
        .expect("<sce:test-vector> at SCXML L39: decode failed");
    assert_eq!(
        cursor.remaining(), 0,
        "<sce:test-vector> at SCXML L39: decode left {} bytes unconsumed",
        cursor.remaining()
    );
    assert_eq!(
        decoded.locator_len, 0x0u64,
        "<sce:test-vector> at SCXML L39: field `locator_len` mismatch"
    );
    assert_eq!(
        decoded.locator, "",
        "<sce:test-vector> at SCXML L39: field `locator` mismatch"
    );
    // Owned-projection round-trip (acceptance #2): deep-copy the borrowed
    // decode into its no-alloc owned mirror and assert every field still
    // equals the oracle. An owned bytes or text field held within its bound
    // lends its value with the bounds, which compares against the `&[u8]` /
    // `&str` literal (docs/adr/0077 §3). `try_into_owned` is fallible (the bounded
    // copy re-checks the decode bound); the decode above already proved the
    // value fits, so the projection cannot fail here.
    let owned = CodecZenohLocator::decode(&mut ::sce_forge_runtime::codec::SceCursor::new(expected))
        .expect("<sce:test-vector> at SCXML L39: decode for into_owned failed")
        .try_into_owned()
        .expect("<sce:test-vector> at SCXML L39: try_into_owned exceeded a bounded field");
    assert_eq!(
        owned.locator_len, 0x0u64,
        "<sce:test-vector> at SCXML L39: into_owned field `locator_len` mismatch"
    );
    assert_eq!(
        owned.locator.as_text(), "",
        "<sce:test-vector> at SCXML L39: into_owned field `locator` mismatch"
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
        "<sce:test-vector> at SCXML L39: as_borrowed encode refused the value or wrote past the 1 bytes the row expects",
    );
    let reencoded: &[u8] = sink.into_written();
    assert_eq!(
        reencoded, expected,
        "<sce:test-vector> at SCXML L39: as_borrowed re-encode mismatch"
    );
}
#[test]
fn test_vector_codec_zenoh_locator_l43() {
    let actual = CodecZenohLocator {
        locator_len: 0x3u64,
        locator: ::sce_forge_runtime::codec::Bounded::new(::sce_forge_runtime::codec::FrameText::new("abc")).expect("<sce:test-vector> at SCXML L43: `locator` within its bound"),
    };
    let mut encoded_bytes = [0u8; 4];
    let mut sink = ::sce_forge_runtime::codec::SliceSink::new(&mut encoded_bytes);
    actual.encode(&mut sink).expect(
        "<sce:test-vector> at SCXML L43: encode refused the value or wrote past the 4 bytes the row expects",
    );
    let encoded: &[u8] = sink.into_written();
    let expected: &[u8] = &[0x03u8, 0x61u8, 0x62u8, 0x63u8];
    assert_eq!(
        encoded, expected,
        "<sce:test-vector> at SCXML L43: encode produced {:?}, expected {:?}",
        encoded, expected
    );
    let sized = CodecZenohLocatorWire::size_of(&actual);
    assert_eq!(
        sized, encoded.len(),
        "<sce:test-vector> at SCXML L43: size_of said {} bytes, encode wrote {}",
        sized, encoded.len()
    );
    let mut cursor = ::sce_forge_runtime::codec::SceCursor::new(expected);
    let decoded = CodecZenohLocator::decode(&mut cursor)
        .expect("<sce:test-vector> at SCXML L43: decode failed");
    assert_eq!(
        cursor.remaining(), 0,
        "<sce:test-vector> at SCXML L43: decode left {} bytes unconsumed",
        cursor.remaining()
    );
    assert_eq!(
        decoded.locator_len, 0x3u64,
        "<sce:test-vector> at SCXML L43: field `locator_len` mismatch"
    );
    assert_eq!(
        decoded.locator, "abc",
        "<sce:test-vector> at SCXML L43: field `locator` mismatch"
    );
    // Owned-projection round-trip (acceptance #2): deep-copy the borrowed
    // decode into its no-alloc owned mirror and assert every field still
    // equals the oracle. An owned bytes or text field held within its bound
    // lends its value with the bounds, which compares against the `&[u8]` /
    // `&str` literal (docs/adr/0077 §3). `try_into_owned` is fallible (the bounded
    // copy re-checks the decode bound); the decode above already proved the
    // value fits, so the projection cannot fail here.
    let owned = CodecZenohLocator::decode(&mut ::sce_forge_runtime::codec::SceCursor::new(expected))
        .expect("<sce:test-vector> at SCXML L43: decode for into_owned failed")
        .try_into_owned()
        .expect("<sce:test-vector> at SCXML L43: try_into_owned exceeded a bounded field");
    assert_eq!(
        owned.locator_len, 0x3u64,
        "<sce:test-vector> at SCXML L43: into_owned field `locator_len` mismatch"
    );
    assert_eq!(
        owned.locator.as_text(), "abc",
        "<sce:test-vector> at SCXML L43: into_owned field `locator` mismatch"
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
        "<sce:test-vector> at SCXML L43: as_borrowed encode refused the value or wrote past the 4 bytes the row expects",
    );
    let reencoded: &[u8] = sink.into_written();
    assert_eq!(
        reencoded, expected,
        "<sce:test-vector> at SCXML L43: as_borrowed re-encode mismatch"
    );
}
#[test]
fn test_vector_codec_zenoh_locator_l47() {
    let actual = CodecZenohLocator {
        locator_len: 0x12u64,
        locator: ::sce_forge_runtime::codec::Bounded::new(::sce_forge_runtime::codec::FrameText::new("tcp/127.0.0.1:7447")).expect("<sce:test-vector> at SCXML L47: `locator` within its bound"),
    };
    let mut encoded_bytes = [0u8; 19];
    let mut sink = ::sce_forge_runtime::codec::SliceSink::new(&mut encoded_bytes);
    actual.encode(&mut sink).expect(
        "<sce:test-vector> at SCXML L47: encode refused the value or wrote past the 19 bytes the row expects",
    );
    let encoded: &[u8] = sink.into_written();
    let expected: &[u8] = &[0x12u8, 0x74u8, 0x63u8, 0x70u8, 0x2fu8, 0x31u8, 0x32u8, 0x37u8, 0x2eu8, 0x30u8, 0x2eu8, 0x30u8, 0x2eu8, 0x31u8, 0x3au8, 0x37u8, 0x34u8, 0x34u8, 0x37u8];
    assert_eq!(
        encoded, expected,
        "<sce:test-vector> at SCXML L47: encode produced {:?}, expected {:?}",
        encoded, expected
    );
    let sized = CodecZenohLocatorWire::size_of(&actual);
    assert_eq!(
        sized, encoded.len(),
        "<sce:test-vector> at SCXML L47: size_of said {} bytes, encode wrote {}",
        sized, encoded.len()
    );
    let mut cursor = ::sce_forge_runtime::codec::SceCursor::new(expected);
    let decoded = CodecZenohLocator::decode(&mut cursor)
        .expect("<sce:test-vector> at SCXML L47: decode failed");
    assert_eq!(
        cursor.remaining(), 0,
        "<sce:test-vector> at SCXML L47: decode left {} bytes unconsumed",
        cursor.remaining()
    );
    assert_eq!(
        decoded.locator_len, 0x12u64,
        "<sce:test-vector> at SCXML L47: field `locator_len` mismatch"
    );
    assert_eq!(
        decoded.locator, "tcp/127.0.0.1:7447",
        "<sce:test-vector> at SCXML L47: field `locator` mismatch"
    );
    // Owned-projection round-trip (acceptance #2): deep-copy the borrowed
    // decode into its no-alloc owned mirror and assert every field still
    // equals the oracle. An owned bytes or text field held within its bound
    // lends its value with the bounds, which compares against the `&[u8]` /
    // `&str` literal (docs/adr/0077 §3). `try_into_owned` is fallible (the bounded
    // copy re-checks the decode bound); the decode above already proved the
    // value fits, so the projection cannot fail here.
    let owned = CodecZenohLocator::decode(&mut ::sce_forge_runtime::codec::SceCursor::new(expected))
        .expect("<sce:test-vector> at SCXML L47: decode for into_owned failed")
        .try_into_owned()
        .expect("<sce:test-vector> at SCXML L47: try_into_owned exceeded a bounded field");
    assert_eq!(
        owned.locator_len, 0x12u64,
        "<sce:test-vector> at SCXML L47: into_owned field `locator_len` mismatch"
    );
    assert_eq!(
        owned.locator.as_text(), "tcp/127.0.0.1:7447",
        "<sce:test-vector> at SCXML L47: into_owned field `locator` mismatch"
    );
    // Owned→borrowed projection round-trip (acceptance #2): re-borrow the
    // owned mirror back into the zero-copy view and assert it re-encodes to
    // the exact oracle bytes — closing the borrowed→owned→borrowed loop so
    // an owned value reaches the borrowed-only `encode`. Every sidecar-
    // eligible codec is scalar / bytes / string (no bounded list reaches
    // this gate), so the projection is infallible.
    let mut reencoded_bytes = [0u8; 19];
    let mut sink = ::sce_forge_runtime::codec::SliceSink::new(&mut reencoded_bytes);
    owned.as_borrowed().encode(&mut sink).expect(
        "<sce:test-vector> at SCXML L47: as_borrowed encode refused the value or wrote past the 19 bytes the row expects",
    );
    let reencoded: &[u8] = sink.into_written();
    assert_eq!(
        reencoded, expected,
        "<sce:test-vector> at SCXML L47: as_borrowed re-encode mismatch"
    );
}
#[test]
fn test_vector_codec_zenoh_locator_l51() {
    let actual = CodecZenohLocator {
        locator_len: 0x6u64,
        locator: ::sce_forge_runtime::codec::Bounded::new(::sce_forge_runtime::codec::FrameText::new("héllo")).expect("<sce:test-vector> at SCXML L51: `locator` within its bound"),
    };
    let mut encoded_bytes = [0u8; 7];
    let mut sink = ::sce_forge_runtime::codec::SliceSink::new(&mut encoded_bytes);
    actual.encode(&mut sink).expect(
        "<sce:test-vector> at SCXML L51: encode refused the value or wrote past the 7 bytes the row expects",
    );
    let encoded: &[u8] = sink.into_written();
    let expected: &[u8] = &[0x06u8, 0x68u8, 0xc3u8, 0xa9u8, 0x6cu8, 0x6cu8, 0x6fu8];
    assert_eq!(
        encoded, expected,
        "<sce:test-vector> at SCXML L51: encode produced {:?}, expected {:?}",
        encoded, expected
    );
    let sized = CodecZenohLocatorWire::size_of(&actual);
    assert_eq!(
        sized, encoded.len(),
        "<sce:test-vector> at SCXML L51: size_of said {} bytes, encode wrote {}",
        sized, encoded.len()
    );
    let mut cursor = ::sce_forge_runtime::codec::SceCursor::new(expected);
    let decoded = CodecZenohLocator::decode(&mut cursor)
        .expect("<sce:test-vector> at SCXML L51: decode failed");
    assert_eq!(
        cursor.remaining(), 0,
        "<sce:test-vector> at SCXML L51: decode left {} bytes unconsumed",
        cursor.remaining()
    );
    assert_eq!(
        decoded.locator_len, 0x6u64,
        "<sce:test-vector> at SCXML L51: field `locator_len` mismatch"
    );
    assert_eq!(
        decoded.locator, "héllo",
        "<sce:test-vector> at SCXML L51: field `locator` mismatch"
    );
    // Owned-projection round-trip (acceptance #2): deep-copy the borrowed
    // decode into its no-alloc owned mirror and assert every field still
    // equals the oracle. An owned bytes or text field held within its bound
    // lends its value with the bounds, which compares against the `&[u8]` /
    // `&str` literal (docs/adr/0077 §3). `try_into_owned` is fallible (the bounded
    // copy re-checks the decode bound); the decode above already proved the
    // value fits, so the projection cannot fail here.
    let owned = CodecZenohLocator::decode(&mut ::sce_forge_runtime::codec::SceCursor::new(expected))
        .expect("<sce:test-vector> at SCXML L51: decode for into_owned failed")
        .try_into_owned()
        .expect("<sce:test-vector> at SCXML L51: try_into_owned exceeded a bounded field");
    assert_eq!(
        owned.locator_len, 0x6u64,
        "<sce:test-vector> at SCXML L51: into_owned field `locator_len` mismatch"
    );
    assert_eq!(
        owned.locator.as_text(), "héllo",
        "<sce:test-vector> at SCXML L51: into_owned field `locator` mismatch"
    );
    // Owned→borrowed projection round-trip (acceptance #2): re-borrow the
    // owned mirror back into the zero-copy view and assert it re-encodes to
    // the exact oracle bytes — closing the borrowed→owned→borrowed loop so
    // an owned value reaches the borrowed-only `encode`. Every sidecar-
    // eligible codec is scalar / bytes / string (no bounded list reaches
    // this gate), so the projection is infallible.
    let mut reencoded_bytes = [0u8; 7];
    let mut sink = ::sce_forge_runtime::codec::SliceSink::new(&mut reencoded_bytes);
    owned.as_borrowed().encode(&mut sink).expect(
        "<sce:test-vector> at SCXML L51: as_borrowed encode refused the value or wrote past the 7 bytes the row expects",
    );
    let reencoded: &[u8] = sink.into_written();
    assert_eq!(
        reencoded, expected,
        "<sce:test-vector> at SCXML L51: as_borrowed re-encode mismatch"
    );
}
