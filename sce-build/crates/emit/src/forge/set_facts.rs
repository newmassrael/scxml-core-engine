// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What the count of a generated set reads of the Rust generation of each of its
//! codecs, asked of the generator.
//!
//! The count is of documents ([`crate::forge::body_reads`]), and what
//! [`RustSetFacts`] holds of a codec is a printer's answer: whether a table
//! states the codec, for one. The count names no printer and is handed the
//! answers; here they are the generator's own, which is what every build of a
//! set reads.

use std::path::{Path, PathBuf};

use crate::compile_options::ForgeCompileOptions;
use crate::forge::body_reads::{BodyReadSites, RustSetFacts};
use crate::forge::error::{ForgeError, Located};

/// The count of the codecs `documents` hold and every codec they import
/// ([`BodyReadSites::of_documents_with`]), each codec's facts its Rust
/// generation's own.
pub fn of_documents(
    documents: &[String],
    include_dirs: &[PathBuf],
    views: impl Fn(&str) -> bool,
) -> BodyReadSites {
    BodyReadSites::of_documents_with(documents, include_dirs, views, rust_facts)
}

/// [`RustSetFacts`] of the codec of the document at `path`. A document whose
/// codec is not read whole is one no table states, so the model counts no
/// table of it, and whose head no other codec writes by; its view is grouped by
/// what its model says alone.
fn rust_facts(path: &Path, include_dirs: &[PathBuf]) -> RustSetFacts {
    let options = ForgeCompileOptions {
        include_dirs: include_dirs.to_vec(),
        ..ForgeCompileOptions::default()
    };
    let unread = |why: String| RustSetFacts {
        table_refused: Some(why),
        head_apart: false,
        grouped: false,
    };
    match codec_set_facts_file(path, include_dirs, &options) {
        Ok(Some(facts)) => facts,
        Ok(None) => unread("its document is no codec".to_string()),
        Err(refused) => unread(format!("its document is refused: {refused}")),
    }
}

/// What the count of a generated set reads of the Rust value of the codec at
/// `path`, the document read once: why no table states it, as
/// [`crate::codec_table_refused_file`] answers, whether its head is printed apart
/// as a body its set may share (docs/adr/0225, D5), and whether it holds a type
/// of its codec's own that a read of its view makes (D4). Read as
/// `compile_forge_file` reads it, its imports resolved. `None` for a document
/// that is not a codec.
fn codec_set_facts_file(
    path: &Path,
    include_dirs: &[PathBuf],
    options: &ForgeCompileOptions,
) -> Result<Option<RustSetFacts>, Located<ForgeError>> {
    crate::read_codec_file(path, include_dirs, options, |model, imports, _| {
        RustSetFacts {
            table_refused: crate::forge::generator::rust_codec_table_refused(&model, imports),
            head_apart: crate::forge::generator::rust_head_written_apart(&model, imports),
            grouped: crate::forge::generator::rust_value_is_grouped(&model, imports),
        }
    })
}
