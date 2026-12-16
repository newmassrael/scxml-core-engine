// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The machines `build.rs` generates from `tests/product_line/session.scxml`
//! (docs/adr/0057): [`lifted`], one machine for every build, and the machine of
//! each feature set generated alone. The tests hold the first to the second.
//!
//! And those of `tests/product_line/ledger.scxml` (docs/adr/0234): its machine
//! for every build compiled once for each of its sixteen builds, beside the
//! machine each build generates alone ([`ledger_worlds`]).

#![allow(clippy::all)]

include!(concat!(env!("OUT_DIR"), "/machines.rs"));

// `variant` is the machine this crate's own feature set selects, generated
// alone: what a consumer that built only this configuration would have
// generated. One of the three is compiled, so each stands under the set it names.
#[cfg(feature = "session-unicast-accept")]
pub use variant_accept as variant;
#[cfg(not(feature = "session-unicast"))]
pub use variant_none as variant;
#[cfg(all(feature = "session-unicast", not(feature = "session-unicast-accept")))]
pub use variant_unicast as variant;
