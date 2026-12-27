// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The till of the fixture deployment (docs/adr/0238, order step 4): the interface
//! the build generates from `documents/till.scxml`, and the body of it.

pub mod drawer;

/// The interface of the seam, written by the build.
pub mod generated {
    pub mod till;
}
