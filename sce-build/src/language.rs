// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

//! The languages the generator emits, their names, and which templates of the
//! tree are whose.
//!
//! The build scripts of the core and of the emitter compile this file too, by its
//! path, for what they read off the templates (`template_names`,
//! `literal_text::template_routes`), and so does the test that holds a new
//! backend to be decided at every site
//! (`a_backend_is_decided_at_every_site_and_listed_once` of
//! `sce-repository-tests`), so it names nothing else of the crate.
//! What the templates say of a language is asked above it, where they are
//! compiled in (`LanguageTemplates` of `language_templates.rs`).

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

/// The directory of the macros every backend's templates share, under the root of
/// the template tree. Every loader reads it by this name, whatever its own scope.
pub const SHARED_MACRO_PREFIX: &str = "_macros/";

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

    /// Whether the loader of this language's templates reads `template`, a path
    /// under the root of the tree: those of [`Self::template_subdir`], and the
    /// macros every backend shares.
    pub fn loads_template(self, template: &str) -> bool {
        let scope = self.template_subdir();
        scope.is_empty()
            || template.starts_with(SHARED_MACRO_PREFIX)
            || template
                .strip_prefix(scope)
                .is_some_and(|rest| rest.starts_with('/'))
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

    /// Whether a deployment's capacities size this backend's generated tree
    /// (docs/adr/0077 §7). C11 stores every field in an array its tree
    /// declares, so a C11 tree is one deployment's. A Rust tree takes a storage
    /// profile and serves every deployment in a build, each of which answers
    /// for it from a file of its own. The other backends' containers grow.
    pub fn tree_holds_capacities(self) -> bool {
        matches!(self, Language::C11)
    }

    /// Whether this backend states what each machine it generates needs
    /// linked beside it (`RuntimeRequirement` of `generator.rs`), so that a machine stating
    /// nothing needs nothing beyond the header-only runtime. C11 alone: every
    /// other backend links its engine through libraries a build names for
    /// every machine, and its empty statement says nothing.
    pub fn states_runtime_requirements(self) -> bool {
        matches!(self, Language::C11)
    }

    /// Whether this backend keeps a product line's variability in one output
    /// for every build (docs/adr/0057 §9 and §10), so that a gated document is
    /// generated without a selection. Every other backend generates one
    /// variant, named by `--features`. Swift's reader is native code behind
    /// the `swift-reader` feature, and a build without it is such a backend.
    pub fn keeps_variability(self) -> bool {
        match self {
            Language::Rust | Language::C11 | Language::Cpp => true,
            Language::Swift => cfg!(feature = "swift-reader"),
            Language::Kotlin | Language::Go | Language::Python => false,
        }
    }

    /// Subdirectory this language's own templates live in, as opposed to
    /// the scope it loads.
    ///
    /// The two differ, and conflating them is a live defect rather than
    /// a hypothetical: [`Self::template_subdir`] is a *loader scope*, so
    /// C11 returns the root to reach the shared `license_header.jinja2`
    /// even though its statechart templates are under `c/`. Anything
    /// asking "whose templates are these?" — dependency filtering,
    /// registry ownership — needs this instead, and asking the loader
    /// scope leaves `c/` owned by nobody, so every language claims it.
    ///
    /// `None` means the language's templates sit at the tree root, which
    /// only C++ does. Root-level templates are consequently not
    /// attributable to one backend by path alone; separating them is a
    /// larger change than this axis, and until it happens a C11 build
    /// still lists the root C++ templates among its inputs.
    pub fn template_owned_subdir(self) -> Option<&'static str> {
        match self {
            Language::Rust => Some("rust"),
            Language::Cpp => None,
            Language::Kotlin => Some("kotlin"),
            Language::Go => Some("go"),
            Language::Python => Some("python"),
            Language::C11 => Some("c"),
            Language::Swift => Some("swift"),
        }
    }

    /// Directory under `templates/forge/` holding this language's forge
    /// templates — the scope `forge::generator::generate_*` loads.
    ///
    /// Separate from [`Self::template_subdir`] because the forge tree
    /// names every backend, including C++, which has no directory of its
    /// own in the statechart tree. `C11` is `c` there as it is here.
    ///
    /// The `generate_*` functions still spell their own path inline,
    /// each being single-language. That duplication is bounded by
    /// `codegen_depfile_content`, and measured rather than assumed to
    /// be: renaming `forge/kotlin` to `forge/kt` and pointing only the
    /// loader at it still renders — the gate turns red anyway, because
    /// the scope named here no longer resolves and the depfile comes out
    /// empty. A divergence that renders is exactly the silent kind.
    pub fn forge_template_subdir(self) -> &'static str {
        self.feature_tree_subdir()
    }

    /// The per-language directory name a *feature* template tree uses.
    ///
    /// `templates/forge/` and `templates/mesh/` both address backends by
    /// this name, and they have to: a feature arm exists for a language
    /// exactly when `<tree>/<name>/` does, so a second spelling would
    /// make one tree's coverage unreadable from the other's shape.
    /// Distinct from [`Self::template_subdir`], which is a *loader
    /// scope* and answers the root for C++.
    pub fn feature_tree_subdir(self) -> &'static str {
        match self {
            Language::Rust => "rust",
            Language::Cpp => "cpp",
            Language::Kotlin => "kotlin",
            Language::Go => "go",
            Language::Python => "python",
            Language::C11 => "c",
            Language::Swift => "swift",
        }
    }

    /// Path prefixes belonging to *other* backends, relative to the
    /// template tree root.
    ///
    /// Derived from the language registry rather than written out, so a
    /// new backend cannot be forgotten here. It was: the depfile writer
    /// carried a hand-kept `rust`/`kotlin`/`go` list, and when `python/`
    /// and `c/` were added nothing updated it, so a C++ build declared a
    /// dependency on 18 templates it cannot render and a C11 build on
    /// 65 — meaning a Rust template edit regenerated every C11 output.
    ///
    /// Read from [`Language::ALL`], not from the languages the dispatcher can
    /// generate: a backend whose templates have not landed owns the directory
    /// they will land in, and a C++ build must not claim it in the meantime.
    pub fn foreign_template_prefixes(self) -> Vec<&'static str> {
        Language::ALL
            .iter()
            .filter(|other| **other != self)
            .filter_map(|other| other.template_owned_subdir())
            .filter(|subdir| Some(*subdir) != self.template_owned_subdir())
            .collect()
    }

    /// The name a diagnostic calls the language by.
    pub fn display_name(self) -> &'static str {
        match self {
            Language::Rust => "Rust",
            Language::Cpp => "C++",
            Language::Kotlin => "Kotlin",
            Language::Go => "Go",
            Language::Python => "Python",
            Language::C11 => "C11",
            Language::Swift => "Swift",
        }
    }

    /// Whether `name` (a template path relative to the tree root) is one of
    /// this backend's templates in any tree: its directory under each
    /// feature tree (`forge/`, `mesh/`, `mesh_router/`, by
    /// [`Self::feature_tree_subdir`]), and otherwise its statechart templates
    /// ([`Self::owns_template`]). The shared macros (`_macros/`) are every
    /// backend's and so no one backend's.
    ///
    /// [`Self::owns_template`] alone answers a narrower question — which
    /// statechart templates a backend's renderer reads — and its C++ arm is
    /// the complement of the others, so it also claims `forge/go/` and
    /// `mesh_router/rust/`. A reader attributing a template to the backend
    /// that writes it, as the backend parity check does, asks this instead.
    pub fn authors_template(self, name: &str) -> bool {
        for tree in ["forge", "mesh", "mesh_router"] {
            if let Some(rest) = name.strip_prefix(tree).and_then(|r| r.strip_prefix('/')) {
                return rest.starts_with(&format!("{}/", self.feature_tree_subdir()));
            }
        }
        !name.starts_with("_macros/") && self.owns_template(name)
    }

    /// Whether `name` (a template path relative to the tree root) belongs to
    /// this backend. Five backends own a subdirectory
    /// ([`Self::template_owned_subdir`]), and C++ owns everything no other backend
    /// claims: the tree root, `actions/`, `mesh/`, `forge/`, `_macros/`.
    pub fn owns_template(self, name: &str) -> bool {
        match self.template_owned_subdir() {
            Some(dir) => name.starts_with(&format!("{dir}/")),
            // The complement of every other backend's directory, Swift's
            // included before it has a template in it.
            None => Language::ALL
                .iter()
                .filter_map(|other| other.template_owned_subdir())
                .all(|dir| !name.starts_with(&format!("{dir}/"))),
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
