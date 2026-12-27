// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The program of the fixture deployment: it asks the till through the checked caller
//! of its seam, as a machine does.

use till::drawer::Drawer;
use till::generated::till::{TillCaller, TillCalls, TillFault, TillWorld};

/// The world below the till, which makes no call.
struct Counter;

impl TillWorld for Counter {}

fn main() -> Result<(), TillFault> {
    let mut till = TillCaller::new(Drawer, Counter, || 0);
    let owed = till.due(12, 3)?;
    println!("owed {owed}, change {}", till.change(20, owed)?);
    Ok(())
}
