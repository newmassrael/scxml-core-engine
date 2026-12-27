// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The sweeps of the committed documents by `check --lint` and by the guards and expressions the
//! command refuses. The lane of no path filter runs them (scripts/gates/tree-hygiene.sh), in a part
//! of its own.

#[path = "../common/mod.rs"]
mod common;

#[path = "../cli_expression_refusal.rs"]
mod cli_expression_refusal;
#[path = "../cli_guard_emission.rs"]
mod cli_guard_emission;
#[path = "../cli_lint_sweep.rs"]
mod cli_lint_sweep;
