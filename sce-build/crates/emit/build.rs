// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What the printers of the generator compile in beside their own sources: the
//! Jinja2 template tree, the digest of the files a run reads, and the files of
//! the checkout a printer writes out (`checkout_file!` in the core's `lib.rs`).
//!
//! # Template registry
//!
//! The template set has exactly one source of truth: the on-disk tree at
//! `tools/codegen/templates/`. This script walks it and emits an
//! `include_str!` registry so the in-memory template path (WASM, and any
//! caller without a filesystem) cannot carry a hand-maintained copy of
//! that list. A hand-maintained copy is not a hypothetical failure: the
//! `_macros/` family added by the synth 5-O round was never added to the previous
//! hardcoded list, and because `include_str!` only ever names files that
//! *do* exist, nothing rejected the omission at compile time — the
//! templates rendered fine natively and failed only in the browser.
//!
//! Deriving the list removes the ability to state it twice. What it
//! cannot check is that a template's `{% import %}` / `{% include %}`
//! targets resolve, since minijinja binds those at render time; that is
//! the job of `template_registry::tests` in the library crate.

use std::path::PathBuf;

// Included rather than imported: a build script is its own crate and cannot
// depend on a library of the generator. What this one leaves unused of either
// file is no dead code of it.
#[allow(dead_code)]
mod generator_witness {
    include!("../../src/generator_witness.rs");
}
#[allow(dead_code)]
mod build_support {
    include!("../../src/build_support.rs");
}

use build_support::{
    copy_checkout_files, embed_tree, instruct, keep_instructions, package_root, watch, watched_tree,
};
use generator_witness::{
    run_time_digest_hex, Library, RUN_TIME_SCHEMAS, RUN_TIME_TEMPLATE_EXTENSION, RUN_TIME_TREE,
};

fn main() {
    copy_checkout_files(&workspace_root(), Library::Emitter.files());
    emit_template_registry();
    emit_run_time_digest();
    keep_instructions();
}

/// Workspace root, three levels above this crate.
fn workspace_root() -> PathBuf {
    package_root().join("..").join("..").join("..")
}

/// The template tree is the witness's run-time tree
/// ([`generator_witness::RUN_TIME_TREE`]): the directory the witness leaves
/// out because a native run reads it from disk. Named once, there, so the
/// tree embedded here and the tree the witness exempts cannot be two.
fn emit_template_registry() {
    embed_tree(
        "sce-build/crates/emit/build.rs",
        RUN_TIME_TREE,
        &watched_tree(
            &workspace_root(),
            RUN_TIME_TREE,
            RUN_TIME_TEMPLATE_EXTENSION,
        ),
        "EMBEDDED_TEMPLATES",
        "embedded_templates.rs",
    );
}

/// Embed the digest of the files a run reads
/// ([`generator_witness::run_time_digest_hex`]) as
/// `SCE_GENERATOR_RUN_TIME_DIGEST`. Every file it folds is watched one by one, the
/// templates by [`emit_template_registry`] and the schemas, whose copies the core
/// compiles in, here, so the value describes the copies compiled in. Either script
/// refuses a tree without its files, so a failure here is a file that went
/// unreadable between the two reads.
fn emit_run_time_digest() {
    for schema in RUN_TIME_SCHEMAS {
        watch(&workspace_root().join(schema));
    }
    match run_time_digest_hex(&workspace_root()) {
        Ok(digest) => instruct(format!(
            "cargo:rustc-env=SCE_GENERATOR_RUN_TIME_DIGEST={digest}"
        )),
        Err(e) => panic!("the run-time files embedded a moment ago cannot be read: {e}"),
    }
}
