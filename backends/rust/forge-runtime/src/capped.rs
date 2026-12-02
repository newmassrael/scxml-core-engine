// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The containers of a heap node's policy limit (docs/adr/0077 §7).
//!
//! A deployment on a node with an allocator still states how much it holds of
//! a field: a policy limit, which the ADR counts as a capacity like an inline
//! node's array. These containers grow on the heap as a frame is read and
//! refuse past their limit `N` with [`CodecError::CapacityExceeded`], as
//! `Inline`'s refuse past theirs, so a storing decode reads the frame on past
//! the limit and answers the capacity last on either kind of node.
//!
//! Each is the language's list, byte string or text at the heap storage of
//! `sce-portable-bytes` (docs/adr/0086, section 16.3), whose bound `N` is the
//! limit: a container whose layout that crate states, so a codec's table
//! writes it (docs/adr/0180, D2), and which grows as it fills and never past
//! `N`.
//!
//! [`CodecError::CapacityExceeded`]: crate::codec::CodecError::CapacityExceeded

/// A list on the heap of at most `N` entries.
pub type CappedVec<T, const N: usize> =
    sce_portable_bytes::BoundedList<T, N, sce_portable_bytes::Heap>;

/// A text on the heap of at most `N` bytes.
pub type CappedStr<const N: usize> = sce_portable_bytes::SceString<N, sce_portable_bytes::Heap>;

/// Bytes on the heap, at most `N` of them.
pub type CappedBytes<const N: usize> = sce_portable_bytes::SceBytes<N, sce_portable_bytes::Heap>;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::CodecError;
    use crate::storage::{SceByteBuf, SceList, SceStr};

    #[test]
    fn a_capped_list_grows_to_its_limit_and_refuses_past_it() {
        let mut list = <CappedVec<u8, 3> as SceList<u8>>::empty();
        for n in 0..3 {
            assert_eq!(list.try_push(n), Ok(()));
        }
        assert_eq!(list.try_push(3), Err(CodecError::CapacityExceeded));
        assert_eq!(SceList::as_slice(&list), &[0, 1, 2]);
    }

    #[test]
    fn a_capped_text_holds_its_limit_and_is_as_it_was_past_it() {
        assert_eq!(CappedStr::<4>::from_view("abcd").map(|s| s.len()), Ok(4));
        assert_eq!(
            CappedStr::<4>::from_view("abcde"),
            Err(CodecError::CapacityExceeded)
        );
        let mut text = CappedStr::<4>::from_view("ab").expect("two bytes");
        assert_eq!(
            SceStr::try_push_str(&mut text, "cde"),
            Err(CodecError::CapacityExceeded)
        );
        assert_eq!(text, "ab");
        assert_eq!(SceStr::try_push_str(&mut text, "cd"), Ok(()));
        assert_eq!(text, "abcd");
    }

    #[test]
    fn capped_bytes_hold_their_limit_and_refuse_past_it() {
        assert_eq!(
            <CappedBytes<2> as SceByteBuf>::from_slice(&[1, 2]).map(|b| b.len()),
            Ok(2)
        );
        assert_eq!(
            <CappedBytes<2> as SceByteBuf>::from_slice(&[1, 2, 3]),
            Err(CodecError::CapacityExceeded)
        );
    }

    #[test]
    fn a_limit_past_any_inline_size_is_held_on_the_heap() {
        // 1 MiB fits no array on an MCU stack and is a policy a heap node may
        // state: the container reserves nothing up front.
        let big = CappedStr::<{ 1 << 20 }>::from_view(&"x".repeat(300)).expect("held");
        assert_eq!(big.len(), 300);
    }
}
