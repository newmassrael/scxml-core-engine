// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The `verify-generator` command: this program against the sources of a
//! checkout.

use super::*;

use crate::generator_witness::{
    digest_hex, witness_paths, Scope, DIGEST_UNAVAILABLE, RUN_TIME_TREE,
};

/// Answer whether this binary was built from the sources under `root`.
///
/// Both halves of the comparison come from one function — `build.rs`
/// called [`digest_hex`] at compile time and
/// this calls it again now. A build system asking the question from the
/// outside would have to reimplement the digest, and a reimplementation
/// that drifted would refuse correct builds rather than stale ones, which
/// is how the previous attempt at this check failed.
///
/// Silence on success is deliberate: this runs on every CMake configure,
/// and a line of output per configure trains the reader to skip it. With
/// `list_sources` a current binary prints the members of the witness set
/// ([`witness_paths`]), the files the digest was
/// just taken over, so a build watches the set the comparison reads and no
/// copy of it.
pub(super) fn cmd_verify_generator(
    root: Option<&str>,
    list_sources: bool,
    error_format: ErrorFormat,
) {
    // An explicit `--root` is taken verbatim rather than run through
    // `locate_workspace_root`. That chain validates a candidate by looking
    // for `tools/codegen/templates/` and falls through to the next layer
    // when it is absent — sensible for a hash that needs a template tree,
    // and wrong here: it would answer about a *different* tree than the
    // operator named, and report the answer as if it were about theirs.
    // The witness set does not include the template tree anyway
    // (`crate::generator_witness` says why), so there is nothing for
    // that validation to establish.
    let workspace_root = match root {
        Some(explicit) => PathBuf::from(explicit),
        None => locate_workspace_root(current_workspace_root_override().as_deref(), RUN_TIME_TREE)
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))),
    };
    let shown = workspace_root.display().to_string();

    // The binary's half first. A binary with no witness cannot be judged
    // against any tree, so reading the tree to compare against it would
    // only produce a second fact about a comparison that is not happening.
    if crate::PROGRAM_SOURCE_DIGEST == DIGEST_UNAVAILABLE {
        error_format.emit_and_exit(
            &CliError::GeneratorSourceUnverifiable {
                root: shown,
                reason: "this binary carries no source witness".to_string(),
            },
            "",
        );
    }

    let recomputed = match digest_hex(&workspace_root, Scope::Program) {
        Ok(digest) => digest,
        // The tree, not the binary, is the half that is missing. Reported
        // as "cannot establish" rather than as drift: a tree that cannot
        // be read has not disagreed with anything.
        Err(e) => error_format.emit_and_exit(
            &CliError::GeneratorSourceUnverifiable {
                root: shown,
                reason: e.to_string(),
            },
            "",
        ),
    };

    if recomputed != crate::PROGRAM_SOURCE_DIGEST {
        error_format.emit_and_exit(
            &CliError::GeneratorSourceDrift {
                root: shown,
                embedded_hex: crate::PROGRAM_SOURCE_DIGEST.to_string(),
                recomputed_hex: recomputed,
            },
            "",
        );
    }

    if list_sources {
        let paths = witness_paths(&workspace_root, Scope::Program).unwrap_or_else(|e| {
            error_format.emit_and_exit(
                &CliError::GeneratorSourceUnverifiable {
                    root: shown,
                    reason: e.to_string(),
                },
                "",
            )
        });
        for path in paths {
            println!("{}", path.display());
        }
    }
}
