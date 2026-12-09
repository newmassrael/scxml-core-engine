// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

//! §scxml-C-2: URL encoding/decoding utilities.
//!
//! 1:1 port of `sce/include/common/UrlEncodingHelper.h`. Provides RFC 3986
//! percent-encoding for `application/x-www-form-urlencoded` format used by
//! the BasicHTTP Event I/O Processor.
//!
//! SCE Protocol-Synthesis RFC §synth-5-J-2: whole-module gated to
//! `!no_std` because the only intended consumer is the BasicHTTP Event I/O
//! Processor, which is itself `!no_std`-gated (the
//! `codegen/no-std-http-not-supported` validator rejects HTTP `<send>`
//! up-front so URL encoding is unreachable from generated no_std code).
//! Mirrors the `event_data.rs` precedent (B-γ2d-1) for HTTP-coupled helpers
//! with no no_std consumer.

#![cfg(feature = "std")]

/// §scxml-C-2: Percent-encode a string for URL transmission.
///
/// RFC 3986: Unreserved characters (`A-Za-z0-9-._~`) are not encoded.
/// All other characters are percent-encoded as `%XX`.
///
/// Ports C++ `UrlEncodingHelper::urlEncode`.
///
/// # Examples
///
/// ```
/// use sce_rust_runtime::helpers::url_encoding::url_encode;
///
/// assert_eq!(url_encode("hello world"), "hello%20world");
/// assert_eq!(url_encode("test@example.com"), "test%40example.com");
/// assert_eq!(url_encode("param1"), "param1");
/// ```
pub fn url_encode(input: &str) -> String {
    let mut encoded = String::with_capacity(input.len());

    for byte in input.bytes() {
        if is_unreserved(byte) {
            encoded.push(byte as char);
        } else {
            encoded.push('%');
            encoded.push(HEX_CHARS[(byte >> 4) as usize] as char);
            encoded.push(HEX_CHARS[(byte & 0x0F) as usize] as char);
        }
    }

    encoded
}

/// §scxml-C-2: Decode a percent-encoded URL string.
///
/// Reverses the encoding applied by [`url_encode`]: RFC 3986 reads each escape
/// as the one octet it spells and every other character as its own UTF-8
/// octets ([`crate::helpers::send::percent_decoded_octets`]), and the octets
/// are the text when they are UTF-8. `None` when they are not: an escape of
/// half a character names no text, and is not read as some other one. A `%`
/// without two hex digits behind it is kept as it is.
pub fn url_decode(input: &str) -> Option<String> {
    String::from_utf8(crate::helpers::send::percent_decoded_octets(input).collect()).ok()
}

/// RFC 3986: Check if a byte is an unreserved character.
///
/// Unreserved = ALPHA / DIGIT / "-" / "." / "_" / "~"
#[inline]
fn is_unreserved(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'.' || byte == b'_' || byte == b'~'
}

/// Hex character lookup table.
const HEX_CHARS: &[u8; 16] = b"0123456789ABCDEF";
