// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! How a unit test of a crate of the generator finds the directory of the
//! package `sce-build`: so many directories above its own manifest
//! (docs/adr/0245, D7). Each such crate includes this file by path and counts at
//! its own root.

// The shared module of the integration tests declares it as every file beside
// it is declared, and no integration test asks it: each has the package's
// directory from its own manifest.
#![allow(dead_code)]

/// The directory that holds `directory`, a path as cargo writes one.
pub const fn directory_above(directory: &str) -> &str {
    let bytes = directory.as_bytes();
    let mut end = bytes.len();
    while end > 0 {
        end -= 1;
        if bytes[end] == b'/' || bytes[end] == b'\\' {
            return directory.split_at(end).0;
        }
    }
    panic!("the directory of a manifest is a directory of a checkout")
}
