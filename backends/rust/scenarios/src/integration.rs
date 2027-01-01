// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The `datamodel="sce-static"` machines, the tree `rust-static-datamodel`
//! (docs/adr/0097), read by the compiler as the generator wrote them: the build
//! script writes the tree into OUT_DIR and the declaration of its module beside
//! it, so a change to a fixture or a template reaches this crate with no step of
//! its own. Every crate that runs one of them runs it from here.
//!
//! A machine that reserves more in place than the stack it is held to has no
//! constructor that returns it by value, since each would hold it whole in a
//! frame (docs/adr/0086, section 16.11): `built_where_it_lives`, about 6.5 MB
//! in itself, past the 2 MiB of a thread a program spawns, has neither `new`
//! nor `Default`, and calling either is a compile error.
//!
//! ```compile_fail,E0599
//! use sce_rust_scenarios::integration::static_datamodel::built_where_it_lives_sm::BuiltWhereItLivesPolicy;
//! let _ = BuiltWhereItLivesPolicy::new();
//! ```
//!
//! ```compile_fail,E0277
//! use sce_rust_scenarios::integration::static_datamodel::built_where_it_lives_sm::BuiltWhereItLivesPolicy;
//! let _: BuiltWhereItLivesPolicy = Default::default();
//! ```
//!
//! It is built where it lives, in the box its engine is kept in (docs/adr/0175):
//!
//! ```no_run
//! use sce_rust_scenarios::integration::static_datamodel::built_where_it_lives_sm::BuiltWhereItLivesPolicy;
//! let engine = sce_rust_runtime::Engine::new_boxed_with(|slot| {
//!     Ok::<_, ()>(BuiltWhereItLivesPolicy::new_in_place(slot))
//! })
//! .expect("an initializer that refuses nothing");
//! # drop(engine);
//! ```

// The machines are the generator's, and the replay calls only some of what
// each one offers.
#![allow(clippy::all, dead_code)]

// `#[path]` cannot take `env!("OUT_DIR")`, so the build script writes the
// declaration of `static_datamodel`, of `static_datamodel_ap` (the same
// machines generated for `platform.class: ap`, docs/adr/0086, section 16.3)
// and of `static_datamodel_large` (the signing and sealing machine built with
// its records' bounds moved, docs/adr/0109, D17, and the machine that holds a
// view with a viewer, built with its `max_viewers`, docs/adr/0151, D8), and of
// the machines that answer the requests for the pages of a view
// (`readable_view`, `readable_by_person`, `readable_by_kind` and
// `readable_by_members`, docs/adr/0194, D7), and of `message_text`, the messages
// of a deployment's catalogs (docs/adr/0158, D5), each read from its `mod.rs`
// there.
include!(concat!(env!("OUT_DIR"), "/static_datamodel.rs"));
