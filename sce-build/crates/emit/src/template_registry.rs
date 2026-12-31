// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael

//! Compile-time registry of the Jinja2 template tree.
//!
//! `build.rs` derives [`EMBEDDED_TEMPLATES`] from
//! `tools/codegen/templates/`, so the in-memory template path carries no
//! hand-maintained list of what that tree contains. Callers with a
//! filesystem keep using [`crate::generator::load_templates`]; callers
//! without one (WASM) use [`embedded_templates_for`]. Both name
//! templates identically, which is what lets the two sources be compared
//! rather than merely assumed equal.
//!
//! This module is deliberately *not* behind the `wasm` feature. The
//! registry's only previous consumer was, which meant no default build
//! ever compiled it and no test ever rendered from it — a template
//! missing from the list was invisible to every gate the project had.

use crate::generator::Language;
use crate::language::SHARED_MACRO_PREFIX;
use crate::template_lexing::{Route, Syntax};

include!(concat!(env!("OUT_DIR"), "/embedded_templates.rs"));

// `TEMPLATE_ROUTES`: for each of `EMBEDDED_TEMPLATES`, in their order, the routes
// of its text (`literal_text::template_routes`) in each syntax a loader reads it
// in, read by the build script. A syntax its text is refused in has no row.
include!(concat!(env!("OUT_DIR"), "/template_routes.rs"));

/// The routes of `text` read in `syntax`, where it is a template compiled in:
/// what [`crate::literal_text::template_routes`] answers of it, without the
/// reading. `None` for any other text, which is to be read.
///
/// Asked by the text and not by a name: a run reads the templates of a checkout,
/// where one may have been edited since the generator was built, and each loader
/// names a template by its own scope.
pub(crate) fn routes_of(text: &str, syntax: Syntax) -> Option<&'static [Route]> {
    EMBEDDED_TEMPLATES
        .iter()
        .zip(TEMPLATE_ROUTES)
        .filter(|((_, built_with), _)| *built_with == text)
        .flat_map(|(_, routes)| routes.iter())
        .find(|(read_in, _)| *read_in == syntax)
        .map(|(_, routes)| *routes)
}

/// The compiled-in templates a loader scoped to `subdir` reads, a directory
/// named by its path under the template tree's root (`""` for the root),
/// named as the templates of that directory address them.
///
/// This mirrors [`crate::generator::load_templates`] over the tree on disk
/// exactly, and the mirroring is the point: the two must agree for a given
/// tree, or a run that reads the compiled-in copies (WASM, and a run that
/// serves a checkout without the generator's sources) diverges from one that
/// reads the disk:
///
/// - The root (C++ and C11 scope to it) sees the whole tree under full
///   relative names, because the filesystem loader walks from the root.
/// - Any other directory sees its own templates with its prefix stripped,
///   plus `_macros/` unstripped, because the filesystem loader walks the
///   directory and then re-walks `_macros/` with the tree root as its base.
pub fn scope_of(subdir: &str) -> Vec<(&'static str, &'static str)> {
    let subdir = subdir.trim_end_matches('/');
    if subdir.is_empty() {
        return EMBEDDED_TEMPLATES.to_vec();
    }
    let prefix = format!("{subdir}/");
    EMBEDDED_TEMPLATES
        .iter()
        .filter_map(|&(name, content)| {
            if let Some(scoped) = name.strip_prefix(&prefix) {
                Some((scoped, content))
            } else if name.starts_with(SHARED_MACRO_PREFIX) {
                Some((name, content))
            } else {
                None
            }
        })
        .collect()
}

/// The templates visible to `language`, named as that language's
/// templates address them: [`scope_of`] its loader scope
/// ([`Language::template_subdir`]).
pub fn embedded_templates_for(language: Language) -> Vec<(&'static str, &'static str)> {
    scope_of(language.template_subdir())
}

/// Every language the embedded registry can serve.
///
/// Callers that present a language menu should derive it from this
/// rather than restating the list; the WASM visualizer previously
/// restated it and offered a Go button that the dispatcher rejected.
pub const SUPPORTED_LANGUAGES: &[Language] = &[
    Language::Cpp,
    Language::C11,
    Language::Rust,
    Language::Kotlin,
    Language::Go,
    Language::Python,
    Language::Swift,
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Minimal machine that still reaches the templates which import the
    /// shared macros: `state_machine`, `entry_exit_actions` (via
    /// `onentry`) and `process_transition` (via a targeted transition).
    const FIXTURE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="ecmascript" initial="a" name="reg">
  <state id="a">
    <onentry><log expr="'entered a'"/></onentry>
    <transition event="go" target="b"/>
  </state>
  <final id="b"/>
</scxml>
"#;

    /// [`FIXTURE`] as far as a backend that writes a statechart in part lowers
    /// it: the same three templates are reached, through the one action and the
    /// one datamodel it lowers.
    const FIXTURE_IN_PART: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" datamodel="null" initial="a" name="reg">
  <state id="a">
    <onentry><raise event="entered"/></onentry>
    <transition event="go" target="b"/>
  </state>
  <final id="b"/>
</scxml>
"#;

    /// The machine a language's templates are rendered against.
    fn fixture_for(language: Language) -> &'static str {
        if crate::forge::codegen_matrix::ships_in_part(
            crate::forge::model::ForgeKind::Statechart,
            language,
        ) {
            FIXTURE_IN_PART
        } else {
            FIXTURE
        }
    }

    /// The registry is non-empty and every language resolves a set.
    ///
    /// A silently empty registry would turn every generation into a
    /// "template not found" at render time, which is the failure this
    /// module exists to prevent.
    #[test]
    fn every_language_resolves_a_non_empty_template_set() {
        assert!(
            !EMBEDDED_TEMPLATES.is_empty(),
            "embedded template registry is empty — build.rs did not walk the tree"
        );
        for &language in SUPPORTED_LANGUAGES {
            let set = embedded_templates_for(language);
            assert!(
                !set.is_empty(),
                "{language:?} resolves no templates from the embedded registry"
            );
        }
    }

    /// Every `{% import %}` / `{% include %}` / `{% extends %}` target
    /// names a template present in the same set.
    ///
    /// minijinja binds those at render time, so an unresolvable target
    /// costs nothing at compile time and surfaces only when a render
    /// happens to take that branch. This walks the edges directly, which
    /// covers branches no fixture reaches — `mesh/cpp/parallel_final`
    /// sits behind `partition_context_present`, and the render tests
    /// below would never touch it.
    ///
    /// Targets assembled from an expression cannot be resolved to a
    /// single name, so those are checked by prefix instead — see
    /// [`Reference`]. The render tests remain the ground truth.
    ///
    /// Only templates the language *owns* are checked as referrers.
    /// C++ and C11 scope to the tree root, so their environment also
    /// holds every other backend's subdirectory; those templates name
    /// their own siblings unqualified (`go/state_machine.go.jinja2`
    /// includes `license_header.go.jinja2`) and resolve only under the
    /// scope that strips their prefix. They are unreachable from a C++
    /// render, so their presence in that environment is slack rather
    /// than breakage — but it is why referrers are filtered here.
    #[test]
    fn every_template_reference_resolves_within_its_language_set() {
        for &language in SUPPORTED_LANGUAGES {
            let set = embedded_templates_for(language);
            let names: std::collections::HashSet<&str> =
                set.iter().map(|&(name, _)| name).collect();
            for &(name, content) in set.iter().filter(|&&(name, _)| owns(language, name)) {
                let scope = harness_scope(name);
                for reference in template_references(content) {
                    match reference {
                        Reference::Literal(target) => assert!(
                            names.contains(
                                scope
                                    .map_or_else(|| target.clone(), |s| format!("{s}/{target}"))
                                    .as_str()
                            ),
                            "{language:?}: {name} references {target}, \
                             which is absent from that language's template set"
                        ),
                        Reference::DynamicPrefix(prefix) => assert!(
                            names.iter().any(|n| n.starts_with(&prefix)),
                            "{language:?}: {name} builds a template name under {prefix}, \
                             but that language's template set has nothing there"
                        ),
                    }
                }
            }
        }
    }

    /// The directory a numerical conformance harness template renders in,
    /// when `name` is one: `render_harness` loads the templates of
    /// `harness_layout(..).template_subdir` as its root, so a harness
    /// fragment names its siblings (`values.c.jinja2`) relative to that
    /// directory, not to the tree the language's set is keyed by.
    fn harness_scope(name: &str) -> Option<&'static str> {
        Language::ALL
            .iter()
            .map(|&l| crate::conformance::harness_layout(l).template_subdir)
            .find(|subdir| name.starts_with(&format!("{subdir}/")))
    }

    /// Whether `name`, as it appears in `language`'s template set, is a
    /// template that language can render.
    ///
    /// Every name is owned except another backend's subdirectory, which
    /// only the root-scoped languages ever see.
    fn owns(language: Language, name: &str) -> bool {
        !SUPPORTED_LANGUAGES
            .iter()
            .map(|other| other.template_subdir())
            .filter(|subdir| !subdir.is_empty() && *subdir != language.template_subdir())
            .any(|subdir| name.starts_with(&format!("{subdir}/")))
    }

    /// A resolvable target of an `import` / `include` / `extends` tag, or of
    /// the call that prints an action (`crate::action_code`).
    ///
    /// `entry_exit_actions.jinja2` dispatches on the action kind with
    /// `action_code('actions/' + action.type + '.jinja2')`, so not
    /// every target is a name known before render. For those, the
    /// literal head is still checked — it is what makes the difference
    /// between "this directory is missing from the set" and "this one
    /// action kind is missing", and the former is the failure mode this
    /// whole module exists to catch.
    #[derive(Debug)]
    enum Reference {
        Literal(String),
        DynamicPrefix(String),
    }

    /// Extract the target of every `import` / `include` / `extends` tag
    /// in a template body, and of every call that prints an action by the
    /// template of its kind.
    fn template_references(content: &str) -> Vec<Reference> {
        const PRINTS: &str = "action_code(";
        let mut found = Vec::new();
        for (index, _) in content.match_indices(PRINTS) {
            let named = &content[index + PRINTS.len()..];
            // The call of a language that prints by one macro names no
            // template: the environment holds it.
            if named.starts_with(['\'', '"']) {
                found.extend(reference(named));
            }
        }
        for (index, _) in content.match_indices("{%") {
            let tag = &content[index..];
            let Some(end) = tag.find("%}") else { continue };
            let tag = &tag[..end];
            let keyword = tag
                .trim_start_matches("{%")
                .trim_start_matches('-')
                .trim_start();
            if !["import ", "include ", "extends "]
                .iter()
                .any(|k| keyword.starts_with(k))
            {
                continue;
            }
            found.extend(reference(tag));
        }
        found
    }

    /// The target the first text in quotes of `naming` names.
    fn reference(naming: &str) -> Option<Reference> {
        // Both quote styles are legal minijinja; take whichever
        // opens first so a target containing the other is intact.
        let (_, opened) = naming.split_at(naming.find(['\'', '"'])?);
        let mut parts = opened.splitn(3, opened.chars().next()?);
        parts.next();
        let target = parts.next()?;
        // A concatenation operator directly after the closing quote
        // means the literal is a fragment, not the whole name.
        let concatenated = parts
            .next()
            .is_some_and(|rest| rest.trim_start().starts_with(['+', '~']));
        Some(if concatenated {
            Reference::DynamicPrefix(target.to_string())
        } else {
            Reference::Literal(target.to_string())
        })
    }

    /// The registry actually renders, for every language it advertises.
    ///
    /// This is the regression guard for the defect that motivated the
    /// module: `state_machine.jinja2` imported `_macros/sce_map_marker`
    /// while the hand-written WASM list omitted it, so every browser
    /// generation failed with "template not found" while every native
    /// test stayed green.
    #[test]
    fn embedded_registry_renders_for_every_language() {
        for &language in SUPPORTED_LANGUAGES {
            let templates = embedded_templates_for(language);
            let borrowed: Vec<(&str, &str)> = templates.clone();
            crate::compile_from_string_lang(fixture_for(language), "reg", &borrowed, language)
                .unwrap_or_else(|e| {
                    panic!("{language:?} failed to render from the embedded registry: {e}")
                });
        }
    }

    /// The routes the build script wrote are those a reading of the template finds,
    /// for every template in the scope of every backend, and none of them is left
    /// to be read by a run. Turns red when the script reads another text or
    /// another syntax than a loader does, or leaves a template out.
    #[test]
    fn the_routes_the_build_wrote_are_those_a_reading_finds() {
        assert_eq!(
            TEMPLATE_ROUTES.len(),
            EMBEDDED_TEMPLATES.len(),
            "a row for each template"
        );
        let mut routed = 0usize;
        for &language in Language::ALL {
            for (name, text) in embedded_templates_for(language) {
                let syntax = Syntax::of_template(name, language);
                let read = crate::literal_text::template_routes(text, syntax);
                assert_eq!(
                    routes_of(text, syntax),
                    read.as_deref().ok(),
                    "{name} in the scope of {language:?}"
                );
                routed += read.map_or(0, |routes| routes.len());
            }
        }
        assert!(routed > 1000, "the templates write {routed} routed values");
    }

    /// The embedded set and the filesystem set agree, name for name.
    ///
    /// Equality here is what makes the two sources interchangeable; if
    /// they drift, native output and WASM output drift with them.
    ///
    /// The filesystem side is the loader's scope. The environment itself
    /// cannot be asked any more: it reads a template when a render names
    /// it, so right after loading it holds none.
    #[test]
    fn embedded_set_matches_the_filesystem_set() {
        for &language in SUPPORTED_LANGUAGES {
            let dir = crate::find_template_dir_for(language);
            let mut from_disk: Vec<String> = crate::generator::loader_template_files(&dir)
                .into_iter()
                .map(|(name, _)| name)
                .collect();
            let mut from_registry: Vec<String> = embedded_templates_for(language)
                .iter()
                .map(|&(name, _)| name.to_string())
                .collect();
            from_disk.sort();
            from_registry.sort();
            assert_eq!(
                from_disk, from_registry,
                "{language:?}: embedded registry and filesystem tree disagree"
            );
        }
    }

    /// Every template a language's loader can read, loads: the rewrite
    /// accepts it and minijinja compiles it.
    ///
    /// Reading every template up front used to prove this on each run, as a
    /// side effect nobody had to ask for. A template is now read only when a
    /// render names it, so one no fixture renders — `mesh/cpp/parallel_final`
    /// sits behind `partition_context_present` — would carry a broken tag or a
    /// value written into a raw literal until the one render that reaches it.
    /// This is the side effect, asked for.
    #[test]
    fn every_template_in_a_languages_scope_loads() {
        for &language in SUPPORTED_LANGUAGES {
            let dir = crate::find_template_dir_for(language);
            let mut env = crate::generator::new_env();
            crate::generator::load_templates(&mut env, &dir, language)
                .expect("filesystem templates load");
            let scope = crate::generator::loader_template_files(&dir);
            assert!(
                !scope.is_empty(),
                "{language:?} has no templates in scope at {}",
                dir.display()
            );
            for (name, path) in scope {
                if let Err(e) = env.get_template(&name) {
                    panic!(
                        "{language:?}: {name} ({}) does not load: {e:#}",
                        path.display()
                    );
                }
            }
        }
    }
}
