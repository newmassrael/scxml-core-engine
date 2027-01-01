// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The blob routes of the HTTPS binding (SCE_MESH.md section 22.10; docs/adr/0153, D6): beside the
//! exchange of the name `<name>`, a client uploads to `<name>/blobs` with a `POST`, downloads
//! `<name>/blobs/<handle>` with a `GET`, the whole or from a byte on, and ends its own hold of it
//! with a `DELETE`. This module is what both ends read and write alike.
//!
//! The bytes themselves are the shell's, a piece at a time: no side of the binding holds a blob
//! whole.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use sce_forge_runtime::cbor;
use sce_forge_runtime::codec::{SceCursor, VecSink};
use sce_rust_crypto::blobs::{Reference, HANDLE_PREFIX};

pub use super::transfer::BlobFailure;

/// The segment after a client's name under which its blobs are.
pub const BLOBS_SEGMENT: &str = "blobs";
/// The header of a message's length, which an upload declares (RFC 9110 section 8.6).
pub const CONTENT_LENGTH_HEADER: &str = "Content-Length";
/// The header of the digest of a whole blob, whatever part of it a response carries (RFC 9530
/// section 3).
pub const REPR_DIGEST_HEADER: &str = "Repr-Digest";
/// The header of the bytes a download asks for (RFC 9110 section 14.2).
pub const RANGE_HEADER: &str = "Range";
/// The header of the bytes it is answered with (RFC 9110 section 14.4).
pub const CONTENT_RANGE_HEADER: &str = "Content-Range";
/// The media type of the answer to an upload: the reference, in deterministic CBOR.
pub const ANSWER_TYPE: &str = "application/cbor";
/// The media type a blob's bytes are carried as: the binding knows none of them, and what the sender
/// says the bytes are is in the reference an event carries.
pub const BYTES_TYPE: &str = "application/octet-stream";
/// The most bytes the answer to an upload has: a handle, a size and a digest in CBOR.
pub const MAX_ANSWER_BYTES: usize = 128;

/// What a client asks of a blob route, as HTTP and a signature's `@method` spell it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlobMethod {
    Upload,
    Download,
    Release,
}

impl BlobMethod {
    pub const fn name(self) -> &'static str {
        match self {
            BlobMethod::Upload => "POST",
            BlobMethod::Download => "GET",
            BlobMethod::Release => "DELETE",
        }
    }
}

/// Whether `text` is the text of a handle: one that is not names no blob of anybody's.
pub fn is_handle(text: &str) -> bool {
    text.strip_prefix(HANDLE_PREFIX).is_some_and(|tag| {
        tag.len() == 32 && tag.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    })
}

/// What a path under the binding's version asks: the client's name it is under, and the handle of
/// the one blob it names, if it names one. `None` for a path that is no blob route. An instance
/// may be called `blobs`, so a caller asks of the name whether its server binds it.
pub fn route_of(path: &str) -> Option<(&str, Option<&str>)> {
    let (rest, last) = path.rsplit_once('/')?;
    if last == BLOBS_SEGMENT {
        return Some((rest, None));
    }
    let (name, segment) = rest.rsplit_once('/')?;
    (segment == BLOBS_SEGMENT).then_some((name, Some(last)))
}

/// The `ETag` of the blob of `sha256`: a strong one (RFC 9110 section 8.8.3), since the bytes under
/// an address are the same for as long as there are any.
pub fn blob_tag(sha256: &[u8; 32]) -> String {
    alloc::format!("\"{}\"", sce_rust_crypto::hex(sha256))
}

/// The bytes a download is answered with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// All of them: `200`.
    Whole,
    /// `length` bytes from `offset` on, at least one: `206`.
    Of { offset: u64, length: u64 },
    /// None: the range begins past the end, `416`.
    Outside,
}

/// What `range`, the `Range` of a request, asks of a blob of `size` bytes (RFC 9110 section 14.2).
/// Several ranges, another unit and a text that is no range are answered with the whole, as a
/// server may answer any.
pub fn part_of(range: Option<&str>, size: u64) -> Part {
    let asked = range.and_then(|range| {
        let (unit, set) = range.trim().split_once('=')?;
        if !unit.trim().eq_ignore_ascii_case("bytes") || set.contains(',') {
            return None;
        }
        let (first, last) = set.trim().split_once('-')?;
        let number = |text: &str| -> Option<u64> {
            (!text.is_empty() && text.bytes().all(|b| b.is_ascii_digit()))
                .then(|| text.parse().unwrap_or(u64::MAX))
        };
        Some(if first.is_empty() {
            let length = number(last)?.min(size);
            (size - length, length)
        } else {
            let first = number(first)?;
            let end = match last {
                "" => size,
                last => number(last)
                    .filter(|last| *last >= first)?
                    .saturating_add(1)
                    .min(size),
            };
            (first, end.saturating_sub(first))
        })
    });
    match asked {
        None => Part::Whole,
        Some((_, 0)) => Part::Outside,
        Some((offset, length)) => Part::Of { offset, length },
    }
}

/// The `Content-Range` of an answer with `length` bytes, at least one, from `offset` on of a blob
/// of `size`.
pub fn content_range(offset: u64, length: u64, size: u64) -> String {
    alloc::format!("bytes {offset}-{}/{size}", offset + length - 1)
}

/// The `Content-Range` of a `416` for a blob of `size` bytes.
pub fn content_range_outside(size: u64) -> String {
    alloc::format!("bytes */{size}")
}

/// The answer to an upload: the reference the client is granted, its handle, size and digest, as an
/// array in deterministic CBOR.
pub fn write_answer(reference: &Reference) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(MAX_ANSWER_BYTES);
    let mut w = VecSink::new(&mut bytes);
    let written = cbor::write_array_head(&mut w, 3)
        .and_then(|()| cbor::write_text(&mut w, &reference.handle))
        .and_then(|()| cbor::write_uint(&mut w, reference.size))
        .and_then(|()| cbor::write_bytes(&mut w, &reference.sha256));
    written.unwrap_or_else(|never| match never {});
    bytes
}

/// The reference `bytes` is the whole of ([`write_answer`]).
pub fn read_answer(bytes: &[u8]) -> Option<Reference> {
    let mut c = SceCursor::new(bytes);
    if cbor::read_array_len(&mut c).ok()? != 3 {
        return None;
    }
    let handle = cbor::read_text(&mut c, Some(MAX_ANSWER_BYTES)).ok()?;
    let reference = Reference {
        handle: is_handle(handle).then(|| handle.to_string())?,
        size: cbor::read_uint(&mut c).ok()?,
        sha256: cbor::read_bytes_exact(&mut c, 32).ok()?.try_into().ok()?,
    };
    (c.remaining() == 0).then_some(reference)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HANDLE: &str = "blob:00112233445566778899aabbccddeeff";

    /// A path names the client's blobs or one of them, and everything else is no blob route; an
    /// instance called `blobs` keeps its own exchange, which the caller tells apart by the name.
    #[test]
    fn a_path_names_the_blobs_of_a_client_or_one_of_them() {
        assert_eq!(route_of("phone/blobs"), Some(("phone", None)));
        assert_eq!(route_of("desk/a1/blobs"), Some(("desk/a1", None)));
        assert_eq!(
            route_of(&alloc::format!("desk/a1/blobs/{HANDLE}")),
            Some(("desk/a1", Some(HANDLE)))
        );
        assert_eq!(route_of("desk/blobs/blobs"), Some(("desk/blobs", None)));
        for path in ["phone", "blobs", "desk/a1", "desk/a1/blobs/x/y", ""] {
            assert_eq!(route_of(path), None, "{path}");
        }
        assert!(is_handle(HANDLE));
        for text in [
            "blob:",
            "blob:00112233445566778899AABBCCDDEEFF",
            "blob:00112233445566778899aabbccddeef",
            "00112233445566778899aabbccddeeff",
        ] {
            assert!(!is_handle(text), "{text}");
        }
    }

    /// RFC 9110 section 14: one range of bytes is answered with them, one past the end with `416`,
    /// and everything a server may pass over with the whole.
    #[test]
    fn a_range_is_one_run_of_bytes_or_the_whole() {
        let of = |offset, length| Part::Of { offset, length };
        for (range, expected) in [
            (None, Part::Whole),
            (Some("bytes=0-"), of(0, 10)),
            (Some("bytes=4-"), of(4, 6)),
            (Some("bytes=4-4"), of(4, 1)),
            (Some("bytes=4-99"), of(4, 6)),
            (Some("bytes=4-18446744073709551615"), of(4, 6)),
            (Some("bytes=-3"), of(7, 3)),
            (Some("bytes=-99"), of(0, 10)),
            (Some("Bytes=4-5"), of(4, 2)),
            (Some("bytes=10-"), Part::Outside),
            (Some("bytes=99999999999999999999-"), Part::Outside),
            (Some("bytes=-0"), Part::Outside),
            (Some("bytes=5-4"), Part::Whole),
            (Some("bytes=1-2,4-5"), Part::Whole),
            (Some("items=1-2"), Part::Whole),
            (Some("bytes=-"), Part::Whole),
            (Some("bytes=a-"), Part::Whole),
            (Some("bytes=+1-"), Part::Whole),
        ] {
            assert_eq!(part_of(range, 10), expected, "{range:?}");
        }
        assert_eq!(part_of(Some("bytes=0-"), 0), Part::Outside);
        assert_eq!(part_of(None, 0), Part::Whole);
        assert_eq!(content_range(4, 6, 10), "bytes 4-9/10");
        assert_eq!(content_range_outside(10), "bytes */10");
    }

    /// The answer to an upload reads back as the reference it was written of, and no other bytes do.
    #[test]
    fn the_answer_to_an_upload_is_one_reference() {
        let reference = Reference {
            handle: HANDLE.to_string(),
            size: 4_294_967_296,
            sha256: [7; 32],
        };
        let bytes = write_answer(&reference);
        assert!(bytes.len() <= MAX_ANSWER_BYTES);
        assert_eq!(bytes[..2], [0x83, 0x78]);
        assert_eq!(read_answer(&bytes), Some(reference.clone()));
        let mut longer = bytes.clone();
        longer.push(0);
        assert_eq!(read_answer(&longer), None, "bytes after the answer");
        assert_eq!(read_answer(&bytes[..bytes.len() - 1]), None, "cut");
        let other = write_answer(&Reference {
            handle: "blob:x".to_string(),
            ..reference
        });
        assert_eq!(read_answer(&other), None, "a text that is no handle");
    }

    #[test]
    fn the_tag_of_a_blob_is_a_strong_one() {
        let tag = blob_tag(&[0xab; 32]);
        assert_eq!(tag.len(), 66);
        assert!(tag.starts_with("\"abab") && tag.ends_with('"'));
    }
}
