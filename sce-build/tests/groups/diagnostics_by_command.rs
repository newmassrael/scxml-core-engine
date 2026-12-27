// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The two sweeps of every fixture that hold what a refusal says: its wire form, and that the fix
//! it offers is one. The lane of no path filter runs them (scripts/gates/tree-hygiene.sh), in a
//! part of its own.

#[path = "../common/mod.rs"]
mod common;

#[path = "../diagnostic_corpus_schema.rs"]
mod diagnostic_corpus_schema;
#[path = "../diagnostic_fix_is_applicable.rs"]
mod diagnostic_fix_is_applicable;
