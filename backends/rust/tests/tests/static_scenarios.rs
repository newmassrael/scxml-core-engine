// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// datamodel="sce-static" (docs/SCE_ACCEPTED_SUBSET.md §2.15) — scenarios
// every backend that lowers the model replays, the twin of the Kotlin
// `StaticScenarioTest`.
//
// A scenario (`sce-build/tests/fixtures/static_datamodel/scenarios/*.json`)
// is data: a list of steps, each an external event with its payload and
// what the machine must hold after it runs to quiescence — its current
// state and any of its variables. What the machine holds is read from its
// saved state, the text every backend saves byte for byte, so one scenario
// judges every backend by the same answer and needs no per-type glue.
//
// The machines are written into OUT_DIR by the crate's build script
// (build.rs, tree `rust-static-datamodel`).
//
// The replay itself is `sce_rust_scenarios::replay`, the one the wasm32 arm runs
// too; this file is what picks each machine and its scenario.

use sce_rust_scenarios::integration::static_datamodel as scenarios_tree;
use sce_rust_tests::integration::static_datamodel as tree;

include!("static_scenarios/replay.rs");
