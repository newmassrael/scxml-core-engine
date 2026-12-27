// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The interface version of the `sce-codegen` command line.
//!
//! `sce-codegen --version` prints the generator's revision on its first line
//! and the interface version on a line of its own, `interface <N>`. The
//! number changes when a flag or an answer a consumer relies on changes (a
//! flag removed or given another meaning, a list the program answers with
//! written otherwise); a flag added beside the others does not change it. A
//! build that ran a program whose interface it does not know would read its
//! answers by rules that are not that program's, so it is refused before it
//! is run ([`judge_interface`]).
//!
//! The number is written once, in [`interface_version!`]: the generator
//! prints the line [`interface_line!`] spells, and this crate knows the
//! version that macro states, so the program and its client are one source.

use std::path::Path;

use crate::Error;

/// The interface version of the `sce-codegen` command line, as a string
/// literal, for a `concat!` that prints it.
#[macro_export]
macro_rules! interface_version {
    () => {
        "1"
    };
}

/// The word the line of `sce-codegen --version` that states the interface
/// version begins with.
#[macro_export]
macro_rules! interface_keyword {
    () => {
        "interface"
    };
}

/// The line `sce-codegen --version` states its interface version on:
/// `interface 1`.
#[macro_export]
macro_rules! interface_line {
    () => {
        concat!(
            $crate::interface_keyword!(),
            " ",
            $crate::interface_version!()
        )
    };
}

/// The interface version this crate reads the program's answers by.
pub const INTERFACE_VERSION: u32 = decimal(interface_version!());

/// Every interface version this crate can run a program of.
pub const KNOWN_INTERFACES: &[u32] = &[INTERFACE_VERSION];

/// The value of `text`, a decimal number of ASCII digits; a compile error
/// when it is not one, since it is evaluated where a constant is.
const fn decimal(text: &str) -> u32 {
    let bytes = text.as_bytes();
    assert!(!bytes.is_empty(), "an interface version is a number");
    let mut value: u32 = 0;
    let mut at = 0;
    while at < bytes.len() {
        let digit = bytes[at];
        assert!(digit.is_ascii_digit(), "an interface version is a number");
        value = value * 10 + (digit - b'0') as u32;
        at += 1;
    }
    value
}

/// What `sce-codegen --version` says of the program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    /// The first line without the program's name: the package version and
    /// the digest of the sources of the program that generate.
    pub revision: String,
    /// The interface version, or `None` for a program that states none: one
    /// older than the interface line.
    pub interface: Option<u32>,
}

impl Version {
    /// Read what `sce-codegen --version` printed.
    pub fn parse(text: &str) -> Self {
        let first = text.lines().next().unwrap_or("").trim();
        let revision = first
            .strip_prefix(crate::PROGRAM)
            .unwrap_or(first)
            .trim_start()
            .to_string();
        let interface = text.lines().find_map(|line| {
            let rest = line.trim().strip_prefix(interface_keyword!())?;
            if !rest.starts_with(' ') {
                return None;
            }
            rest.trim().parse::<u32>().ok()
        });
        Self {
            revision,
            interface,
        }
    }
}

/// The interface version `version` states, when this crate knows it; the
/// program that printed it is `program`, named in the refusal.
pub fn judge_interface(program: &Path, version: &Version) -> Result<u32, Error> {
    match version.interface {
        None => Err(Error::NoInterface {
            program: program.to_path_buf(),
            revision: version.revision.clone(),
        }),
        Some(interface) if KNOWN_INTERFACES.contains(&interface) => Ok(interface),
        Some(interface) => Err(Error::UnknownInterface {
            program: program.to_path_buf(),
            interface,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The line the program prints is the keyword and the number this crate
    /// reads, so the two cannot be written apart.
    #[test]
    fn the_line_the_program_prints_states_the_version_this_crate_knows() {
        assert_eq!(
            interface_line!(),
            format!("{} {INTERFACE_VERSION}", interface_keyword!())
        );
        assert!(KNOWN_INTERFACES.contains(&INTERFACE_VERSION));
        assert_eq!(
            Version::parse(concat!(
                "sce-codegen 0.1.0 (abc)\n",
                interface_line!(),
                "\n"
            ))
            .interface,
            Some(INTERFACE_VERSION)
        );
    }

    /// The first line is the revision, the program's name taken off it; the
    /// interface line may come anywhere after it.
    #[test]
    fn a_version_is_read_as_its_revision_and_its_interface() {
        let version = Version::parse("sce-codegen 0.1.0 (0123abcd)\ninterface 7\n");
        assert_eq!(version.revision, "0.1.0 (0123abcd)");
        assert_eq!(version.interface, Some(7));
    }

    /// A program older than the interface line states none, and neither does
    /// a line that only begins with the keyword's letters.
    #[test]
    fn a_program_that_states_no_interface_has_none() {
        assert_eq!(
            Version::parse("sce-codegen 0.1.0 (0123abcd)\n").interface,
            None
        );
        assert_eq!(
            Version::parse("sce-codegen 0.1.0\ninterfaces 2\n").interface,
            None
        );
        assert_eq!(
            Version::parse("sce-codegen 0.1.0\ninterface two\n").interface,
            None
        );
    }

    /// A known version is taken; none, or one this crate does not know, is
    /// refused naming the program.
    #[test]
    fn an_interface_this_crate_does_not_know_is_refused() {
        let program = Path::new("/opt/sce/bin/sce-codegen");
        let known = Version {
            revision: "0.1.0".to_string(),
            interface: Some(INTERFACE_VERSION),
        };
        assert_eq!(
            judge_interface(program, &known).ok(),
            Some(INTERFACE_VERSION)
        );
        let older = Version {
            revision: "0.1.0".to_string(),
            interface: None,
        };
        assert!(matches!(
            judge_interface(program, &older),
            Err(Error::NoInterface { .. })
        ));
        let newer = Version {
            revision: "0.1.0".to_string(),
            interface: Some(INTERFACE_VERSION + 1),
        };
        let refused = judge_interface(program, &newer).expect_err("an unknown interface");
        assert!(
            matches!(refused, Error::UnknownInterface { interface, .. } if interface == INTERFACE_VERSION + 1)
        );
        assert!(
            refused.to_string().contains("/opt/sce/bin/sce-codegen"),
            "{refused}"
        );
    }
}
