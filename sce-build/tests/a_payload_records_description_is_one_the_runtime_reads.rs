// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! How deep the description of a payload record nests is held to what the
//! runtime's reader of JSON takes, by that reader
//! (`sce_build::forge::payload_record::describe`).

use sce_build::forge::model::SceType;
use sce_build::forge::payload_record::describe;
use sce_build::forge::value_type::{Bound, TypeOf, TypeScope};

/// A description nests two containers for each list and one for the number
/// it holds, and is read two containers inside the cases of a journal read:
/// one that nests past what is left of the reader's bound is refused as the
/// document is read. Red if `describe` hands out what no runtime reads.
#[test]
fn a_type_whose_description_no_runtime_would_read_is_refused() {
    let nested = |lists: usize| {
        (0..lists).fold(TypeOf::Scalar(SceType::Uint8), |elem, _| TypeOf::List {
            elem: Box::new(elem),
            max: Bound::of(1),
        })
    };
    let described = describe(&nested(30), &TypeScope::default()).expect("61 containers");
    let read = sce_rust_runtime::json::parse(&format!("[[{described}]]"));
    assert_eq!(read.map(|value| value.depth()), Ok(63));
    let refused = describe(&nested(31), &TypeScope::default()).expect_err("63 containers");
    assert!(
        refused.contains("nests 63 containers, and at most 62 are read"),
        "{refused}"
    );
}
