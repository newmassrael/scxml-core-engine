// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// The round trip reaches `encode_to_vec`, which is gated on `alloc`, as the
// other generated-codec tests of this crate are.
#![cfg(feature = "alloc")]

//! An arm a build without its feature crosses (docs/adr/0072, amendment of
//! 2026-12-15), its crossing the program's words read by the runtime's one
//! interpreter (section H): the table lowering, held to the cases
//! (`crossed_arm/cases.rs`) `forge_crossed_arm.rs` holds the printed lowering
//! to, in both builds.
//!
//! `cargo test -p sce-forge-conformance --no-default-features --features alloc
//! --test forge_crossed_arm_by_table` builds the request without the feature.

mod crossed_codecs {
    pub mod codec_crossed_put {
        include!(concat!(env!("OUT_DIR"), "/codec_crossed_put.rs"));
    }
    pub mod codec_crossed_request {
        include!(concat!(
            env!("OUT_DIR"),
            "/crossed_table/codec_crossed_request.rs"
        ));
    }
    // The query and the codecs only it imports are compiled only where the
    // arm is read: a build without the feature that still named them anywhere
    // would not compile.
    #[cfg(feature = "crossed-arm")]
    pub mod codec_crossed_query {
        include!(concat!(env!("OUT_DIR"), "/codec_crossed_query.rs"));
    }
    #[cfg(feature = "crossed-arm")]
    pub mod codec_zenoh_ext_entry {
        include!(concat!(env!("OUT_DIR"), "/codec_zenoh_ext_entry.rs"));
    }
    #[cfg(feature = "crossed-arm")]
    pub mod codec_zenoh_ext_unit {
        include!(concat!(env!("OUT_DIR"), "/codec_zenoh_ext_unit.rs"));
    }
    #[cfg(feature = "crossed-arm")]
    pub mod codec_zenoh_ext_zint {
        include!(concat!(env!("OUT_DIR"), "/codec_zenoh_ext_zint.rs"));
    }
    #[cfg(feature = "crossed-arm")]
    pub mod codec_zenoh_ext_zbuf {
        include!(concat!(env!("OUT_DIR"), "/codec_zenoh_ext_zbuf.rs"));
    }
}
include!("crossed_arm/cases.rs");
