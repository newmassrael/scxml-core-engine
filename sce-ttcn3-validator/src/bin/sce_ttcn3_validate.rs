// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! `sce-ttcn3-validate [-I <dir>]... <suite.scxml> <export dir>`: validate
//! the TTCN-3 export the directory holds of the suite
//! (docs/SCE_TEST_PROFILE.md §9.4). Each `-I` (or `--include-dir`) is a
//! directory an `<xi:include>` of the suite is looked for in, in the order
//! they are given: the ones the export was written with.
//!
//! Each violation is printed on a line of its own, its code first. The exit
//! status is 0 when there is none, 1 when there is one or more, and 2 when an
//! input cannot be read or is not one the validator reads.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// The include directories `arguments` names, in their order, and its other
/// arguments; `None` where one of the options has no directory after it, or
/// is no option of this command.
fn read(arguments: impl Iterator<Item = String>) -> Option<(Vec<PathBuf>, Vec<String>)> {
    let mut include_dirs = Vec::new();
    let mut named = Vec::new();
    let mut arguments = arguments;
    while let Some(argument) = arguments.next() {
        if argument == "-I" || argument == "--include-dir" {
            include_dirs.push(PathBuf::from(arguments.next()?));
        } else if let Some(dir) = argument
            .strip_prefix("--include-dir=")
            .or_else(|| argument.strip_prefix("-I"))
        {
            include_dirs.push(PathBuf::from(dir));
        } else if argument.starts_with('-') {
            return None;
        } else {
            named.push(argument);
        }
    }
    Some((include_dirs, named))
}

fn main() -> ExitCode {
    let read = read(std::env::args().skip(1));
    let Some((include_dirs, [suite, export])) = read
        .as_ref()
        .map(|(include_dirs, named)| (include_dirs, named.as_slice()))
    else {
        eprintln!("usage: sce-ttcn3-validate [-I <dir>]... <suite.scxml> <export dir>");
        return ExitCode::from(2);
    };
    match sce_ttcn3_validator::validate_directory(Path::new(suite), include_dirs, Path::new(export))
    {
        Ok(violations) if violations.is_empty() => ExitCode::SUCCESS,
        Ok(violations) => {
            for violation in &violations {
                println!("{violation}");
            }
            ExitCode::from(1)
        }
        Err(error) => {
            eprintln!("sce-ttcn3-validate: {error}");
            ExitCode::from(2)
        }
    }
}
