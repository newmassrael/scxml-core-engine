// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// datamodel="sce-static" (docs/SCE_ACCEPTED_SUBSET.md §2.15): every scenario
// tests/static_scenarios.rs replays, replayed again on the machines generated
// for a machine of `platform.class: ap` (docs/adr/0086, section 16.3), which
// keep each text, byte string, list and map they hold on the heap, grown and
// never past its bound (`SceStorage = Heap`), where those of
// tests/static_scenarios.rs keep it in themselves (`Inline`). One scenario
// is one answer under both: a storage decides where a collection keeps its
// elements and never how many there may be, so one saved state means one thing
// on every storage.
//
// The machines are written into OUT_DIR by the crate's build script (build.rs,
// tree `rust-static-datamodel`, the module `static_datamodel_ap`).

use sce_rust_scenarios::integration::static_datamodel as scenarios_tree;
use sce_rust_tests::integration::static_datamodel_ap as tree;

include!("static_scenarios/replay.rs");
