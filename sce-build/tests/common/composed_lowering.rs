// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! Which backends lower which position of a composed value (docs/adr/0086,
//! section 7.3), asked of the one table that decides it
//! (`ComposedLowering::of`, `sce-build/src/forge/event_schema_check.rs`)
//! rather than listed by a suite.
//!
//! A suite that holds every backend to what it lowers of a composed value runs
//! `check -l <backend>` over a document and expects each backend to take it
//! where its row lowers the position and to refuse it by its own name where
//! its row does not. Naming those backends in the suite made every backend's
//! step edit the same lines of every such suite; asking the table makes a
//! step flip one row, and every suite follows. A suite's assertion is still
//! the backend's actual answer, so a row flipped without the backend's
//! lowering turns the suite red.
//!
//! The backends asked are those that lower `datamodel="sce-static"` whole
//! (`lowers_static_datamodel`): a backend that lowers it in part may refuse a
//! document for another construct before it reaches the composed value, so
//! its own suite asks it about each construct it lowers.
//!
//! A `check` judges every document the statechart's imports reach as
//! `generate --with-imports` generates it, with the run's flags
//! (SCE_FORGE.md), and a document that holds a composed value imports the
//! records and enums it is composed of. A Go unit that imports another names
//! its package by the module path the run is given, a Go import path having
//! no bare form, so Go is asked under one, as it is generated under one
//! ([`check_of`]).

#![allow(dead_code)]

use sce_build::forge::event_schema_check::ComposedLowering;
use sce_build::generator::{lowers_static_datamodel, Language};

/// A position of a composed value the table answers for a backend: its
/// `reads`, `copies`, `unions`, `records` or `sends`.
pub type Position = fn(ComposedLowering) -> bool;

/// The module path Go is asked under ([`lane_of`]).
pub const GO_MODULE_PREFIX: &str = "example.test/generated";

/// `-l <backend>`, by the name [`checked_backends`] gives it, with the module
/// path a Go unit names the packages it imports by; every other backend is
/// asked as it is named.
pub fn lane_of(backend: &str) -> Vec<&str> {
    let mut args = vec!["-l", backend];
    if backend == Language::Go.canonical_name() {
        args.extend(["--go-module-prefix", GO_MODULE_PREFIX]);
    }
    args
}

/// `check` [`lane_of`] `backend`: the arguments a suite asks one backend
/// about a document with.
pub fn check_of(backend: &str) -> Vec<&str> {
    let mut args = vec!["check"];
    args.extend(lane_of(backend));
    args
}

/// Each backend a `check -l <name>` judges a whole `sce-static` document for,
/// by the name the command line takes, with its row of the table.
pub fn checked_backends() -> Vec<(&'static str, ComposedLowering)> {
    Language::ALL
        .iter()
        .copied()
        .filter(|language| lowers_static_datamodel(*language))
        .map(|language| (language.canonical_name(), ComposedLowering::of(language)))
        .collect()
}

/// The names of the backends of [`checked_backends`] whose row lowers
/// `position`.
pub fn lowering(position: Position) -> Vec<&'static str> {
    checked_backends()
        .into_iter()
        .filter(|(_, row)| position(*row))
        .map(|(name, _)| name)
        .collect()
}

/// The names of the backends of [`checked_backends`] whose row does not lower
/// `position`, each of which refuses it by its own name.
pub fn refusing(position: Position) -> Vec<&'static str> {
    checked_backends()
        .into_iter()
        .filter(|(_, row)| !position(*row))
        .map(|(name, _)| name)
        .collect()
}

/// [`refusing`], for a suite that shows each backend that does not lower
/// `position` refusing it by its own name: once every backend lowers it, none
/// is left, and the suite `suite` says so on the test's output
/// ([`none_left_to_refuse`]).
pub fn refusing_if_any(position: Position, suite: &str) -> Vec<&'static str> {
    let left = refusing(position);
    if left.is_empty() {
        none_left_to_refuse(
            suite,
            "every backend that lowers sce-static whole lowers this position of a composed \
             value (ComposedLowering::of)",
        );
    }
    left
}

/// Say that `suite` found nothing in the tree that still refuses what it shows
/// being refused, because of `cause`, rather than pass over nothing in silence.
/// An answer about the tree, the same on every machine, and so no skip.
pub fn none_left_to_refuse(suite: &str, cause: &str) {
    eprintln!("none left to refuse: {suite}: {cause}");
}
