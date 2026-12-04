// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// Gated on `alloc` like the other generated-codec tests of this crate.
#![cfg(feature = "alloc")]

//! A view that holds a gated field and a list read from its frame needs no
//! drop, so the borrow checker does not hold its frame alive for it where it
//! is dropped (docs/adr/0180, D2): the runtime's `Maybe` drops its value as
//! an enum drops its arm and has no `Drop` of its own.
//!
//! [`entries_listed`] is the shape a consumer meets: a function whose body
//! ends in a `match` on a `Result<Option<View<'f>>, CodecError>` that borrows
//! a buffer the body owns. Rust 2021 drops a temporary of a body's tail
//! expression after the body's locals, so where the view needs a drop, that
//! drop may read the buffer after it is gone, and this file does not compile
//! (E0597, the buffer does not live long enough). It compiles once a `Maybe`
//! of a value that needs no drop needs none; while `Maybe` had a `Drop` of
//! its own, it did not.

mod codecs {
    pub mod codec_repeat_elem {
        include!(concat!(env!("OUT_DIR"), "/codec_repeat_elem.rs"));
    }
    pub mod codec_repeat_present_if_basic {
        include!(concat!(
            env!("OUT_DIR"),
            "/codec_repeat_present_if_basic.rs"
        ));
    }
}

use codecs::codec_repeat_present_if_basic::CodecRepeatPresentIfBasicView;
use sce_forge_runtime::codec::{CodecError, SceCursor};

/// The next view `cursor` holds, or none where it holds no byte more.
fn next_view<'f>(
    cursor: &mut SceCursor<'f>,
) -> Result<Option<CodecRepeatPresentIfBasicView<'f>>, CodecError> {
    if cursor.remaining() == 0 {
        return Ok(None);
    }
    CodecRepeatPresentIfBasicView::decode(cursor).map(Some)
}

/// How many entries the list of the frame `wire` holds, read through a view
/// of a copy of it this function owns; none where the frame holds no list or
/// is refused. The temporary the `match` reads is dropped after `frame`.
fn entries_listed(wire: [u8; 6]) -> Option<usize> {
    let frame = wire;
    let mut cursor = SceCursor::new(&frame);
    match next_view(&mut cursor) {
        Ok(Some(view)) => view.elems.as_option().map(|list| list.len()),
        Ok(None) | Err(_) => None,
    }
}

/// A view of a gated count and a gated list needs no drop: each `Maybe`
/// holds a value that needs none.
#[test]
fn a_view_of_gated_fields_and_a_list_needs_no_drop() {
    use core::mem::needs_drop;
    assert!(!needs_drop::<CodecRepeatPresentIfBasicView<'static>>());
}

/// A view read from a buffer its function owns is read to its end before the
/// buffer is: a list of two entries, and a frame whose gate holds none.
#[test]
fn a_view_borrowing_a_buffer_its_function_owns_is_read_in_its_body() {
    assert_eq!(
        entries_listed([0x01, 0x02, 0xBE, 0xEF, 0xFA, 0xCE]),
        Some(2)
    );
    assert_eq!(entries_listed([0x00, 0x00, 0x00, 0x00, 0x00, 0x00]), None);
}
