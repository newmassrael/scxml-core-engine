// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What the unit generated from a statechart is named in each target language, and
//! the directory it is written in.

use crate::language::Language;
use crate::letter_case;
use std::path::PathBuf;

/// What C11 writes after `<machine>` and before every symbol of a machine's
/// transition function (`<machine>_transition_function_<name>`). A reader C11
/// gives a variable is `<machine>_<variable>`, so a variable spelled with this
/// infix would land among the function's symbols, and
/// [`crate::reader_names::reserved`] holds it off them.
pub const TRANSITION_FUNCTION_C_INFIX: &str = "_transition_function";

/// The package a generated Kotlin machine lives under when the run names no
/// `--kotlin-package-prefix`: `<this>.<machine name>`.
pub const KOTLIN_DEFAULT_PACKAGE_PREFIX: &str = "com.sce.generated";

/// The Kotlin package of the machine named `name`, under `prefix` or
/// [`KOTLIN_DEFAULT_PACKAGE_PREFIX`]: the name lower-cased, as the machine
/// template writes it (`{{ model.name | lower }}`), and the package its
/// transition function's own package is named beside.
pub fn kotlin_machine_package(prefix: Option<&str>, name: &str) -> String {
    format!(
        "{}.{}",
        prefix.unwrap_or(KOTLIN_DEFAULT_PACKAGE_PREFIX),
        name.to_lowercase()
    )
}

/// The Go package of the machine named `name`: the name snake-cased, as the
/// machine template writes it (`{{ model.name | to_snake_case }}`).
pub fn go_machine_package(name: &str) -> String {
    letter_case::to_snake_case(name.to_string())
}

/// Where the machine named `name` is generated, as a directory below the root a
/// tree of generated units shares: its package, one directory per segment, for
/// the two languages whose packages are directories — Kotlin
/// ([`kotlin_machine_package`]) and Go ([`go_machine_package`]) — and the root
/// itself for the four that name their units by file or module beside one
/// another. A child generated into its parent's package is placed by the
/// parent's name.
pub fn machine_unit_dir(
    name: &str,
    lang: Language,
    kotlin_package_prefix: Option<&str>,
) -> PathBuf {
    match lang {
        Language::Kotlin => {
            let package = kotlin_machine_package(kotlin_package_prefix, name);
            package.split('.').collect()
        }
        Language::Go => PathBuf::from(go_machine_package(name)),
        Language::Cpp | Language::Rust | Language::Python | Language::C11 | Language::Swift => {
            PathBuf::new()
        }
    }
}
