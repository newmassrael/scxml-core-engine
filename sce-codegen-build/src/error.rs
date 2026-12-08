// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Why a step of a build did not happen.

use std::fmt;
use std::io;
use std::path::PathBuf;

use crate::{PROGRAM, PROGRAM_VARIABLE};

/// Why a step of a build did not happen.
#[derive(Debug)]
pub enum Error {
    /// A variable Cargo gives a build script is not set: the step was taken
    /// outside one.
    NotABuildScript(&'static str),
    /// No program is named by `SCE_CODEGEN` and none is on `PATH`.
    NotFound,
    /// The program could not be started.
    Spawn {
        /// The program.
        program: PathBuf,
        /// Why it could not be.
        source: io::Error,
    },
    /// The program states no interface version: it is older than the line
    /// that states one.
    NoInterface {
        /// The program.
        program: PathBuf,
        /// The revision it states.
        revision: String,
    },
    /// The program states an interface version this crate does not know.
    UnknownInterface {
        /// The program.
        program: PathBuf,
        /// The version it states.
        interface: u32,
    },
    /// This crate was built from a checkout of the generator's sources, and
    /// the program did not answer that it was built from them: it was built
    /// from other sources, or it cannot tell which it was built from.
    NotFromCheckout {
        /// The program.
        program: PathBuf,
        /// The revision it states: its version and the digest of the sources
        /// it was built from.
        revision: String,
        /// The checkout this crate was built from.
        checkout: PathBuf,
        /// What it answered: the digest of the checkout's sources beside its
        /// own, or why it could not take one.
        said: String,
    },
    /// The program ran and refused, or ended otherwise than its answer allows.
    Refused {
        /// The program.
        program: PathBuf,
        /// The arguments it was run with.
        arguments: Vec<String>,
        /// Its exit status, `None` when a signal ended it.
        status: Option<i32>,
        /// What it wrote to its standard error: its diagnostics.
        said: String,
    },
    /// A file the program wrote could not be read.
    Read {
        /// The file.
        path: PathBuf,
        /// Why.
        source: io::Error,
    },
    /// A file could not be written.
    Write {
        /// The file.
        path: PathBuf,
        /// Why.
        source: io::Error,
    },
    /// A path that is not text, which no `#[path]` attribute can name.
    NotText(PathBuf),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotABuildScript(name) => write!(
                f,
                "{name} is not set: this step is a build script's, and Cargo gives a build \
                 script that variable"
            ),
            Self::NotFound => write!(
                f,
                "no {PROGRAM} found: name the program in {PROGRAM_VARIABLE}, or put it on PATH"
            ),
            Self::Spawn { program, source } => {
                write!(f, "cannot run {}: {source}", program.display())
            }
            Self::NoInterface { program, revision } => write!(
                f,
                "{} ({revision}) states no interface version, so it is older than the command \
                 line this crate runs: use a {PROGRAM} that does",
                program.display()
            ),
            Self::UnknownInterface { program, interface } => write!(
                f,
                "{} states interface version {interface}, which this crate does not know (it \
                 knows {:?}): use a sce-codegen-build of the generator's revision",
                program.display(),
                crate::KNOWN_INTERFACES
            ),
            Self::NotFromCheckout {
                program,
                revision,
                checkout,
                said,
            } => write!(
                f,
                "{} ({revision}) is not the generator of {}, the checkout this crate is built \
                 from, so the code it would write is not the code that checkout's crates are \
                 written for, and it is not run. It answered:\n{said}\nBuild the generator of \
                 that checkout (`cargo build --bin {PROGRAM} --features cli -p sce-build` in \
                 {}) and name it in {PROGRAM_VARIABLE}",
                program.display(),
                checkout.display(),
                checkout.display()
            ),
            Self::Refused {
                program,
                arguments,
                status,
                said,
            } => {
                let ended = match status {
                    Some(code) => format!("exit status {code}"),
                    None => "a signal".to_string(),
                };
                write!(
                    f,
                    "{} {} ended with {ended}:\n{said}",
                    program.display(),
                    arguments.join(" ")
                )
            }
            Self::Read { path, source } => write!(f, "cannot read {}: {source}", path.display()),
            Self::Write { path, source } => {
                write!(f, "cannot write {}: {source}", path.display())
            }
            Self::NotText(path) => write!(
                f,
                "{} is not a path of text, so no #[path] attribute can name it",
                path.display()
            ),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Spawn { source, .. } | Self::Read { source, .. } | Self::Write { source, .. } => {
                Some(source)
            }
            _ => None,
        }
    }
}
