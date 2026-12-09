// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! How a Rust algorithm spells a call of a codec it imports (docs/adr/0205,
//! D7): the two statements the judgment lets one stand as
//! ([`crate::forge::codec_call`]), each a call of the codec's own unit through
//! the runtime of an algorithm (`sce_forge_runtime::algorithm`).
//!
//! * A decode reads a byte string whole into the type the codec's unit
//!   declares: `decode_whole(bytes, T::decode)?`. The unit's `decode` reads
//!   one frame off the front of a cursor; the runtime holds it to the whole
//!   byte string, and answers the algorithm's failure `codec` for the decode's
//!   own failure and for octets left unread (D2).
//! * An encode writes its frame after what the algorithm's byte buffer holds,
//!   through the buffer as the encode's sink (`BufferSink`), so the frame is
//!   written once, where it is kept (D4). The buffer is the destination the
//!   body builds the byte string it returns in (docs/adr/0210, D8), and the
//!   sink is the room that destination has left. The encode of a codec that can
//!   refuse a value (`sce:encode-may-fail`, docs/adr/0065) answers one failure
//!   for a value it refuses and for a write its sink refused, which
//!   `append_encoded` tells apart: the first is the algorithm's `codec`, the
//!   second its `capacity-exceeded`, as every append past the bound is (D3).
//!
//! Each failure leaves the body by `?`, as a failed call of an algorithm
//! does, into the failure type the function returns
//! (`sce_forge_runtime::algorithm::AlgorithmError`, or `CapacityExceeded` for
//! a body that declares no `may-fail` and writes a codec that refuses none).
//! An encode is an append, and is written as every append of the body is
//! (the generator's `rust_appended`), which a body whose appends are all
//! proven reads through the runtime's `proven::appended` instead.

/// The runtime module the lowering calls.
const RUNTIME: &str = "sce_forge_runtime::algorithm";

/// The value the codec whose unit declares `ty` reads from the whole of the
/// byte string `bytes`, an expression of a `&[u8]`: what a record local of
/// the codec is initialised from. Fails as the algorithm's `codec`.
pub(crate) fn decoded(ty: &str, bytes: &str) -> String {
    format!("{RUNTIME}::decode_whole({bytes}, {ty}::decode)?")
}

/// The frame of `value`, the name of a parameter or a local that holds a
/// codec's value, appended to `buffer`, the name of the byte buffer the
/// algorithm returns, which is the destination its caller hands the body, a
/// `&mut Destination` (docs/adr/0210, D8): the call, whose `Result` the
/// append statement that makes it reads. `may_fail` says whether the codec's
/// encode can refuse a value.
pub(crate) fn encoded(value: &str, buffer: &str, may_fail: bool) -> String {
    if may_fail {
        format!("{RUNTIME}::append_encoded(&mut *{buffer}, |sce_sink| {value}.encode(sce_sink))")
    } else {
        format!("{value}.encode(&mut {RUNTIME}::BufferSink::new(&mut *{buffer}))")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Turns red where the decode is not held to the whole byte string, or
    /// its failure is not passed on.
    #[test]
    fn a_decode_reads_the_whole_byte_string_through_the_runtime() {
        assert_eq!(
            decoded("Hello", "raw"),
            "sce_forge_runtime::algorithm::decode_whole(raw, Hello::decode)?"
        );
    }

    /// Turns red where the encode of a codec that refuses no value goes
    /// through the fold of two failures it does not have, or the one that
    /// can refuse is written without it.
    #[test]
    fn an_encode_is_written_into_the_buffer_by_what_it_can_refuse() {
        assert_eq!(
            encoded("frame", "out", false),
            "frame.encode(&mut sce_forge_runtime::algorithm::BufferSink::new(&mut *out))"
        );
        assert_eq!(
            encoded("frame", "out", true),
            "sce_forge_runtime::algorithm::append_encoded(&mut *out, |sce_sink| \
             frame.encode(sce_sink))"
        );
    }
}
