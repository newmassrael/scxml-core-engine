// SCE Forge: Auto-generated codec test-vector sidecar (RFC §synth-5-B)
// Companion to codec_zenoh_fragment.rs — do not edit; regenerate from the source SCXML.

use super::codec_zenoh_fragment::*;

#[test]
fn test_vector_codec_zenoh_fragment_l35() {
    let actual = CodecZenohFragment {
        sn: 0x0u64,
        payload: (b"").into(),
    };
    let mut encoded_bytes = [0u8; 1];
    let mut sink = ::sce_forge_runtime::codec::SliceSink::new(&mut encoded_bytes);
    actual.encode(&mut sink).expect(
        "<sce:test-vector> at SCXML L35: encode refused the value or wrote past the 1 bytes the row expects",
    );
    let encoded: &[u8] = sink.into_written();
    let expected: &[u8] = &[0x00u8];
    assert_eq!(
        encoded, expected,
        "<sce:test-vector> at SCXML L35: encode produced {:?}, expected {:?}",
        encoded, expected
    );
    let sized = CodecZenohFragmentWire::size_of(&actual);
    assert_eq!(
        sized, encoded.len(),
        "<sce:test-vector> at SCXML L35: size_of said {} bytes, encode wrote {}",
        sized, encoded.len()
    );
    let mut cursor = ::sce_forge_runtime::codec::SceCursor::new(expected);
    let decoded = CodecZenohFragment::decode(&mut cursor)
        .expect("<sce:test-vector> at SCXML L35: decode failed");
    assert_eq!(
        cursor.remaining(), 0,
        "<sce:test-vector> at SCXML L35: decode left {} bytes unconsumed",
        cursor.remaining()
    );
    assert_eq!(
        decoded.sn, 0x0u64,
        "<sce:test-vector> at SCXML L35: field `sn` mismatch"
    );
    assert_eq!(
        decoded.payload, b"",
        "<sce:test-vector> at SCXML L35: field `payload` mismatch"
    );
    // Owned-projection round-trip (acceptance #2): deep-copy the borrowed
    // decode into its no-alloc owned mirror and assert every field still
    // equals the oracle. An owned bytes or text field held within its bound
    // lends its value with the bounds, which compares against the `&[u8]` /
    // `&str` literal (docs/adr/0077 §3). `try_into_owned` is fallible (the bounded
    // copy re-checks the decode bound); the decode above already proved the
    // value fits, so the projection cannot fail here.
    let owned = CodecZenohFragment::decode(&mut ::sce_forge_runtime::codec::SceCursor::new(expected))
        .expect("<sce:test-vector> at SCXML L35: decode for into_owned failed")
        .try_into_owned()
        .expect("<sce:test-vector> at SCXML L35: try_into_owned exceeded a bounded field");
    assert_eq!(
        owned.sn, 0x0u64,
        "<sce:test-vector> at SCXML L35: into_owned field `sn` mismatch"
    );
    assert_eq!(
        owned.payload.as_bytes(), b"",
        "<sce:test-vector> at SCXML L35: into_owned field `payload` mismatch"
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
        "<sce:test-vector> at SCXML L35: as_borrowed encode refused the value or wrote past the 1 bytes the row expects",
    );
    let reencoded: &[u8] = sink.into_written();
    assert_eq!(
        reencoded, expected,
        "<sce:test-vector> at SCXML L35: as_borrowed re-encode mismatch"
    );
}
#[test]
fn test_vector_codec_zenoh_fragment_l39() {
    let actual = CodecZenohFragment {
        sn: 0x1u64,
        payload: (b"\xca\xfe").into(),
    };
    let mut encoded_bytes = [0u8; 3];
    let mut sink = ::sce_forge_runtime::codec::SliceSink::new(&mut encoded_bytes);
    actual.encode(&mut sink).expect(
        "<sce:test-vector> at SCXML L39: encode refused the value or wrote past the 3 bytes the row expects",
    );
    let encoded: &[u8] = sink.into_written();
    let expected: &[u8] = &[0x01u8, 0xcau8, 0xfeu8];
    assert_eq!(
        encoded, expected,
        "<sce:test-vector> at SCXML L39: encode produced {:?}, expected {:?}",
        encoded, expected
    );
    let sized = CodecZenohFragmentWire::size_of(&actual);
    assert_eq!(
        sized, encoded.len(),
        "<sce:test-vector> at SCXML L39: size_of said {} bytes, encode wrote {}",
        sized, encoded.len()
    );
    let mut cursor = ::sce_forge_runtime::codec::SceCursor::new(expected);
    let decoded = CodecZenohFragment::decode(&mut cursor)
        .expect("<sce:test-vector> at SCXML L39: decode failed");
    assert_eq!(
        cursor.remaining(), 0,
        "<sce:test-vector> at SCXML L39: decode left {} bytes unconsumed",
        cursor.remaining()
    );
    assert_eq!(
        decoded.sn, 0x1u64,
        "<sce:test-vector> at SCXML L39: field `sn` mismatch"
    );
    assert_eq!(
        decoded.payload, b"\xca\xfe",
        "<sce:test-vector> at SCXML L39: field `payload` mismatch"
    );
    // Owned-projection round-trip (acceptance #2): deep-copy the borrowed
    // decode into its no-alloc owned mirror and assert every field still
    // equals the oracle. An owned bytes or text field held within its bound
    // lends its value with the bounds, which compares against the `&[u8]` /
    // `&str` literal (docs/adr/0077 §3). `try_into_owned` is fallible (the bounded
    // copy re-checks the decode bound); the decode above already proved the
    // value fits, so the projection cannot fail here.
    let owned = CodecZenohFragment::decode(&mut ::sce_forge_runtime::codec::SceCursor::new(expected))
        .expect("<sce:test-vector> at SCXML L39: decode for into_owned failed")
        .try_into_owned()
        .expect("<sce:test-vector> at SCXML L39: try_into_owned exceeded a bounded field");
    assert_eq!(
        owned.sn, 0x1u64,
        "<sce:test-vector> at SCXML L39: into_owned field `sn` mismatch"
    );
    assert_eq!(
        owned.payload.as_bytes(), b"\xca\xfe",
        "<sce:test-vector> at SCXML L39: into_owned field `payload` mismatch"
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
        "<sce:test-vector> at SCXML L39: as_borrowed encode refused the value or wrote past the 3 bytes the row expects",
    );
    let reencoded: &[u8] = sink.into_written();
    assert_eq!(
        reencoded, expected,
        "<sce:test-vector> at SCXML L39: as_borrowed re-encode mismatch"
    );
}
#[test]
fn test_vector_codec_zenoh_fragment_l43() {
    let actual = CodecZenohFragment {
        sn: 0x7fu64,
        payload: (b"\xaa\xbb\xcc").into(),
    };
    let mut encoded_bytes = [0u8; 4];
    let mut sink = ::sce_forge_runtime::codec::SliceSink::new(&mut encoded_bytes);
    actual.encode(&mut sink).expect(
        "<sce:test-vector> at SCXML L43: encode refused the value or wrote past the 4 bytes the row expects",
    );
    let encoded: &[u8] = sink.into_written();
    let expected: &[u8] = &[0x7fu8, 0xaau8, 0xbbu8, 0xccu8];
    assert_eq!(
        encoded, expected,
        "<sce:test-vector> at SCXML L43: encode produced {:?}, expected {:?}",
        encoded, expected
    );
    let sized = CodecZenohFragmentWire::size_of(&actual);
    assert_eq!(
        sized, encoded.len(),
        "<sce:test-vector> at SCXML L43: size_of said {} bytes, encode wrote {}",
        sized, encoded.len()
    );
    let mut cursor = ::sce_forge_runtime::codec::SceCursor::new(expected);
    let decoded = CodecZenohFragment::decode(&mut cursor)
        .expect("<sce:test-vector> at SCXML L43: decode failed");
    assert_eq!(
        cursor.remaining(), 0,
        "<sce:test-vector> at SCXML L43: decode left {} bytes unconsumed",
        cursor.remaining()
    );
    assert_eq!(
        decoded.sn, 0x7fu64,
        "<sce:test-vector> at SCXML L43: field `sn` mismatch"
    );
    assert_eq!(
        decoded.payload, b"\xaa\xbb\xcc",
        "<sce:test-vector> at SCXML L43: field `payload` mismatch"
    );
    // Owned-projection round-trip (acceptance #2): deep-copy the borrowed
    // decode into its no-alloc owned mirror and assert every field still
    // equals the oracle. An owned bytes or text field held within its bound
    // lends its value with the bounds, which compares against the `&[u8]` /
    // `&str` literal (docs/adr/0077 §3). `try_into_owned` is fallible (the bounded
    // copy re-checks the decode bound); the decode above already proved the
    // value fits, so the projection cannot fail here.
    let owned = CodecZenohFragment::decode(&mut ::sce_forge_runtime::codec::SceCursor::new(expected))
        .expect("<sce:test-vector> at SCXML L43: decode for into_owned failed")
        .try_into_owned()
        .expect("<sce:test-vector> at SCXML L43: try_into_owned exceeded a bounded field");
    assert_eq!(
        owned.sn, 0x7fu64,
        "<sce:test-vector> at SCXML L43: into_owned field `sn` mismatch"
    );
    assert_eq!(
        owned.payload.as_bytes(), b"\xaa\xbb\xcc",
        "<sce:test-vector> at SCXML L43: into_owned field `payload` mismatch"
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
fn test_vector_codec_zenoh_fragment_l47() {
    let actual = CodecZenohFragment {
        sn: 0x80u64,
        payload: (b"\xde\xad").into(),
    };
    let mut encoded_bytes = [0u8; 4];
    let mut sink = ::sce_forge_runtime::codec::SliceSink::new(&mut encoded_bytes);
    actual.encode(&mut sink).expect(
        "<sce:test-vector> at SCXML L47: encode refused the value or wrote past the 4 bytes the row expects",
    );
    let encoded: &[u8] = sink.into_written();
    let expected: &[u8] = &[0x80u8, 0x01u8, 0xdeu8, 0xadu8];
    assert_eq!(
        encoded, expected,
        "<sce:test-vector> at SCXML L47: encode produced {:?}, expected {:?}",
        encoded, expected
    );
    let sized = CodecZenohFragmentWire::size_of(&actual);
    assert_eq!(
        sized, encoded.len(),
        "<sce:test-vector> at SCXML L47: size_of said {} bytes, encode wrote {}",
        sized, encoded.len()
    );
    let mut cursor = ::sce_forge_runtime::codec::SceCursor::new(expected);
    let decoded = CodecZenohFragment::decode(&mut cursor)
        .expect("<sce:test-vector> at SCXML L47: decode failed");
    assert_eq!(
        cursor.remaining(), 0,
        "<sce:test-vector> at SCXML L47: decode left {} bytes unconsumed",
        cursor.remaining()
    );
    assert_eq!(
        decoded.sn, 0x80u64,
        "<sce:test-vector> at SCXML L47: field `sn` mismatch"
    );
    assert_eq!(
        decoded.payload, b"\xde\xad",
        "<sce:test-vector> at SCXML L47: field `payload` mismatch"
    );
    // Owned-projection round-trip (acceptance #2): deep-copy the borrowed
    // decode into its no-alloc owned mirror and assert every field still
    // equals the oracle. An owned bytes or text field held within its bound
    // lends its value with the bounds, which compares against the `&[u8]` /
    // `&str` literal (docs/adr/0077 §3). `try_into_owned` is fallible (the bounded
    // copy re-checks the decode bound); the decode above already proved the
    // value fits, so the projection cannot fail here.
    let owned = CodecZenohFragment::decode(&mut ::sce_forge_runtime::codec::SceCursor::new(expected))
        .expect("<sce:test-vector> at SCXML L47: decode for into_owned failed")
        .try_into_owned()
        .expect("<sce:test-vector> at SCXML L47: try_into_owned exceeded a bounded field");
    assert_eq!(
        owned.sn, 0x80u64,
        "<sce:test-vector> at SCXML L47: into_owned field `sn` mismatch"
    );
    assert_eq!(
        owned.payload.as_bytes(), b"\xde\xad",
        "<sce:test-vector> at SCXML L47: into_owned field `payload` mismatch"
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
        "<sce:test-vector> at SCXML L47: as_borrowed encode refused the value or wrote past the 4 bytes the row expects",
    );
    let reencoded: &[u8] = sink.into_written();
    assert_eq!(
        reencoded, expected,
        "<sce:test-vector> at SCXML L47: as_borrowed re-encode mismatch"
    );
}
