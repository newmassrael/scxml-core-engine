// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The signal that ended a process the judge ran, where one did, and how a
//! report names it. A run a signal ended answered nothing, and which signal
//! it was tells a run ended from outside, as the kernel's out-of-memory killer
//! ends one that takes more memory than its machine or its cgroup has, from
//! one that failed of itself.

use std::process::ExitStatus;

/// SIGKILL, which no process is given a chance to answer: the process was
/// ended from outside.
pub const SIGKILL: i32 = 9;

/// The name of each signal whose number is the same on Linux, macOS and the
/// BSDs.
const NAMES: [(i32, &str); 12] = [
    (1, "SIGHUP"),
    (2, "SIGINT"),
    (3, "SIGQUIT"),
    (4, "SIGILL"),
    (5, "SIGTRAP"),
    (6, "SIGABRT"),
    (8, "SIGFPE"),
    (SIGKILL, "SIGKILL"),
    (11, "SIGSEGV"),
    (13, "SIGPIPE"),
    (14, "SIGALRM"),
    (15, "SIGTERM"),
];

/// The signal that ended a process of `status`, where one did. A process
/// ends so only on Unix.
pub fn of(status: ExitStatus) -> Option<i32> {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        status.signal()
    }
    #[cfg(not(unix))]
    {
        let _ = status;
        None
    }
}

/// `signal` as a report names it: its number, the name it has where its
/// number is the same everywhere, and of SIGKILL that the process was ended
/// from outside.
pub fn named(signal: i32) -> String {
    match NAMES.iter().find(|(number, _)| *number == signal) {
        Some((SIGKILL, name)) => format!(
            "signal {signal} ({name}: it was ended from outside, as the kernel's \
             out-of-memory killer ends a process)"
        ),
        Some((_, name)) => format!("signal {signal} ({name})"),
        None => format!("signal {signal}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Turns red if SIGKILL is not told as an ending from outside, a signal
    /// the table names is not told by its name, or one it does not name is
    /// given a name.
    #[test]
    fn a_signal_is_told_by_its_number_and_its_name() {
        let killed = named(SIGKILL);
        assert!(killed.starts_with("signal 9 (SIGKILL: "), "{killed}");
        assert!(killed.contains("out-of-memory killer"), "{killed}");
        assert_eq!(named(15), "signal 15 (SIGTERM)");
        assert_eq!(named(64), "signal 64");
    }

    /// Turns red if a status a signal ended is not told by that signal, or
    /// one that exited is given a signal.
    #[cfg(unix)]
    #[test]
    fn the_signal_is_read_from_the_status_it_ended_with() {
        use std::os::unix::process::ExitStatusExt;
        assert_eq!(of(ExitStatus::from_raw(9)), Some(9));
        assert_eq!(of(ExitStatus::from_raw(3 << 8)), None);
    }
}
