// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

//! The languages the generator emits, their names, and which templates of the
//! tree are whose.
//!
//! The build script compiles this file too, by its path, for what it reads off
//! the templates (`template_names`), and so does the test that holds a new
//! backend to be decided at every site
//! (`a_backend_is_decided_at_every_site_and_listed_once` of
//! `sce-repository-tests`), so it names nothing else of the crate.
//! What else the generator asks of a language is answered in `generator.rs`,
//! which is where the rest of the crate reads `Language` from.

/// Target language for code generation.
///
/// `C11` is the embedded MCU backend. Enum membership lets every dispatch
/// site handle the C11 case explicitly rather than silently routing C11
/// through a more permissive arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Rust,
    Cpp,
    Kotlin,
    Go,
    Python,
    C11,
    Swift,
}

impl Language {
    /// Every backend, in the canonical order used wherever a run spans
    /// all of them (the `check` sweep, the codegen-matrix coverage
    /// tests, the manifest schema's language enum).
    ///
    /// A seventh backend lands here once and every all-backends site
    /// widens with it. The alternative — each site restating the six —
    /// is how a new backend ends up covered by some of them and
    /// silently skipped by the rest.
    pub const ALL: &'static [Language] = &[
        Language::Rust,
        Language::Cpp,
        Language::Kotlin,
        Language::Go,
        Language::Python,
        Language::C11,
        Language::Swift,
    ];

    /// Subdirectory of `tools/codegen/templates/` holding this
    /// language's templates, or `""` when they live at the tree root.
    ///
    /// Single source of truth for template scoping: the filesystem
    /// loader joins it onto the tree root, and
    /// `template_registry::embedded_templates_for` strips it from the
    /// embedded registry's names. Both derive the same scope from this
    /// one match, so a new backend cannot be reachable from one source
    /// and not the other.
    ///
    /// C++ and C11 return the root: every backend shares
    /// `license_header.jinja2` there, while the C11 statechart templates
    /// live under `c/`, so both layers have to be visible in one pass.
    pub fn template_subdir(self) -> &'static str {
        match self {
            Language::Rust => "rust",
            Language::Cpp => "",
            Language::Kotlin => "kotlin",
            Language::Go => "go",
            Language::Python => "python",
            Language::C11 => "",
            Language::Swift => "swift",
        }
    }

    /// The identifier [`FromStr`](std::str::FromStr) accepts for this
    /// language, and the one a caller should present.
    ///
    /// `FromStr` also accepts aliases (`c++`, `kt`, `golang`); this is
    /// the spelling to round-trip through, so a caller enumerating
    /// languages emits something the parser is guaranteed to take back.
    pub fn canonical_name(self) -> &'static str {
        match self {
            Language::Rust => "rust",
            Language::Cpp => "cpp",
            Language::Kotlin => "kotlin",
            Language::Go => "go",
            Language::Python => "python",
            Language::C11 => "c11",
            Language::Swift => "swift",
        }
    }
}

impl std::str::FromStr for Language {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "rust" => Ok(Language::Rust),
            "cpp" | "c++" => Ok(Language::Cpp),
            "kotlin" | "kt" => Ok(Language::Kotlin),
            "go" | "golang" => Ok(Language::Go),
            "python" | "py" => Ok(Language::Python),
            "c11" | "c" => Ok(Language::C11),
            "swift" => Ok(Language::Swift),
            _ => Err(format!("Unknown language: {s}")),
        }
    }
}
