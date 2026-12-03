// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A seam a statechart calls, and a body of it that is proved (docs/adr/0170,
//! the amendment of order step 6).
//!
//! The seam is `documents/stock.scxml`: a shelf below it, an operation that
//! reserves what is wanted of the shelf and answers what it gave, and one that
//! puts items back. Its Rust unit is generated into `src/generated`, committed
//! as the tree `seam-conformance` (tools/codegen/trees/seam-conformance.toml),
//! which the regeneration step of that name writes.

#![no_std]
