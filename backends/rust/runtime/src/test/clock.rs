// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What moves `NOW` of a run (docs/SCE_TEST_PROFILE.md §3.3, §12.4;
//! docs/adr/0247, D10), as the system adapter that starts it says.

/// What moves `NOW` ([`super::SystemAdapter::start`]).
///
/// It has no default: only the adapter knows whether it waits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clock {
    /// The run itself, which goes to the next instant at which something can
    /// happen.
    Virtual,
    /// The monotonic clock of the machine, at its own pace.
    Real {
        /// The UTC at which `NOW` was 0, in microseconds since
        /// 1970-01-01T00:00:00Z: added to an instant of the run it lays the
        /// instant beside a recording made on this machine at the same time.
        utc_us: u64,
    },
}
