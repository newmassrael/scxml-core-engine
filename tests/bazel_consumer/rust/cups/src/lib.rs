// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The body of the seam `documents/dispenser.scxml`, as a crate of its own.

pub mod cup_dispenser;

/// The interface of the seam, written by the build.
pub mod generated {
    pub mod dispenser;
}
