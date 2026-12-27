// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The standard streams of a program a test manager started (docs/adr/0247,
//! D11): the protocol has the two for itself, and whatever else of the process
//! prints or reads does neither to the manager.

use std::io;

#[cfg(unix)]
mod taken {
    use std::fs::File;
    use std::io;
    use std::os::fd::{AsFd, AsRawFd, BorrowedFd, RawFd};

    /// The input and the output of the protocol.
    pub(crate) type Streams = (File, File);

    pub(crate) fn take() -> io::Result<Option<Streams>> {
        // Each on a descriptor of its own that a process started from here on
        // does not inherit.
        let input = File::from(io::stdin().as_fd().try_clone_to_owned()?);
        let output = File::from(io::stdout().as_fd().try_clone_to_owned()?);
        let nothing = File::open("/dev/null")?;
        point(libc::STDIN_FILENO, nothing.as_fd())?;
        point(libc::STDOUT_FILENO, io::stderr().as_fd())?;
        Ok(Some((input, output)))
    }

    /// Has the standard descriptor `standard` name what `at` names, for this
    /// process and for each it starts.
    fn point(standard: RawFd, at: BorrowedFd<'_>) -> io::Result<()> {
        loop {
            // SAFETY: `dup2` reads no memory of this process and writes none.
            // `at` is open while it is borrowed, and `standard` is one of the
            // three standard descriptors, which nobody owns: it is open before
            // and after, and names another file.
            if unsafe { libc::dup2(at.as_raw_fd(), standard) } != -1 {
                return Ok(());
            }
            let error = io::Error::last_os_error();
            if error.kind() != io::ErrorKind::Interrupted {
                return Err(error);
            }
        }
    }
}

#[cfg(not(unix))]
mod taken {
    use std::io;

    /// What would stand for the two, which are never taken here.
    pub(crate) type Streams = (io::Empty, io::Sink);

    pub(crate) fn take() -> io::Result<Option<Streams>> {
        Ok(None)
    }
}

pub(super) use taken::Streams;

/// Takes the standard input and the standard output of the process for the
/// protocol, on handles no process it starts inherits, and leaves it a standard
/// input that is at its end and its standard error for a standard output.
///
/// None where this runtime has no way to move them, which is every system without
/// POSIX descriptors. They are not taken as they are there: whatever a system
/// adapter prints would stand among the frames, and whatever reads the standard
/// input would take the manager's `stop`.
pub(super) fn take() -> io::Result<Option<Streams>> {
    taken::take()
}
