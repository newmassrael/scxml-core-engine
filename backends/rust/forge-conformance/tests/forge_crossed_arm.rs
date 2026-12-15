// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

// The round trip reaches `encode_to_vec`, which is gated on `alloc`, as the
// other generated-codec tests of this crate are.
#![cfg(feature = "alloc")]

//! An arm a build without its feature crosses (docs/adr/0072, amendment of
//! 2026-12-15), compiled and run in both builds.
//!
//! `fixtures/codec_crossed_request.scxml` peeks the low five bits of the next
//! byte: 0x01 to the put arm every build reads, 0x03 to the query arm, its
//! default, and any other tag to its catch-all, whose body is the query too.
//! The query arm and the catch-all name the feature `crossed-arm` with
//! `unbuilt="cross"`, which this crate declares and turns on by default.
//!
//! The request's crossing is printed here, a function per routine of its
//! program (section H of the amendment); `forge_crossed_arm_by_table.rs` runs
//! the same cases (`crossed_arm/cases.rs`) over the request whose crossing is
//! the program's words, read by the runtime's interpreter.
//!
//! `cargo test -p sce-forge-conformance --no-default-features --features alloc
//! --test forge_crossed_arm` builds the request without them. The modules of
//! the query and of every codec only it imports are not compiled in that
//! build: it compiles only if the request names the query's code nowhere
//! outside the items the feature gates, so no code of the query's read or
//! write is in it. There, a frame of the query or of the catch-all is read
//! past by its framing alone, held as its tag and its bytes, and written back
//! as it was read.

mod crossed_codecs {
    pub mod codec_crossed_put {
        include!(concat!(env!("OUT_DIR"), "/codec_crossed_put.rs"));
    }
    pub mod codec_crossed_request {
        include!(concat!(env!("OUT_DIR"), "/codec_crossed_request.rs"));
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
