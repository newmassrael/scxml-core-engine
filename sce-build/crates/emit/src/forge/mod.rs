// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The kinds of SCE Forge as they are printed: the printer of each language, the
// units of a codec, and what the ECMAScript datamodel runs of a document. What a
// document of a kind says and what is decided of it is the core's module of this
// name, which this one gives on.

pub use sce_gen_core::forge::*;

// A module of the core whose name also gives what stands above it, as the root's
// `analyzer` says.
pub mod body_reads {
    pub use crate::forge::set_facts::of_documents;
    pub use sce_gen_core::forge::body_reads::*;
}
// As `body_reads` above.
pub mod cbor_codec {
    pub use crate::forge::cbor_unit::{render, render_rust_owned_origin};
    pub use sce_gen_core::forge::cbor_codec::*;
}
// The unit of a CBOR codec, by the backend it is generated for.
pub mod cbor_unit;
// What the whole read of a codec tells of it beside its document alone. Only a test
// build has it.
#[cfg(test)]
mod codecs_through_the_pipeline;
// As `body_reads` above.
pub mod content_line_codec {
    pub use crate::forge::content_line_unit::render;
    pub use sce_gen_core::forge::content_line_codec::*;
}
// The unit of a content-line codec, by the backend it is generated for.
pub mod content_line_unit;
// Whether what the pipeline raises carries the anchor of its node. Only a test build
// has it.
#[cfg(test)]
mod diagnostic_anchors;
// What the golden records of a family of errors are held to, whichever crate
// raises them (docs/adr/0245, D4): the core's own file, included by its path.
#[cfg(test)]
#[path = "../../../../src/forge/diagnostic_records.rs"]
pub(crate) mod diagnostic_records;
pub mod generator;
// What a machine is generated with whose event schema or enum grew. Only a test
// build has it.
#[cfg(test)]
mod grown_schema_machines;
// Whether a backend writes each unit the unit of a document names.
pub mod named_units;
pub mod queryables;
// What the count of a generated set reads of the Rust generation of each codec.
pub mod set_facts;
pub mod static_js;
pub mod static_js_algorithm;
pub mod variant_default_overlay;
