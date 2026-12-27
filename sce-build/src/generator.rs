// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// Multi-language code generator — renders minijinja templates from SCXMLModel.
// Supports Rust, C++, and Kotlin code generation.

use crate::ecmascript::DocumentScope;
use crate::filters;
use crate::forge::error::GenerateError;
use crate::forge::symbol_mangling;
use crate::model::SCXMLModel;
use crate::run_time_files::TemplateFile;
use crate::template_lexing::Syntax;
use crate::template_names::transition_function_template;
use minijinja::Environment;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// The declarations the ECMAScript filters resolve authored names
/// against, for one document.
///
/// Built here, at the point where a backend's template environment is
/// assembled, because that is the one place every backend passes
/// through — the four that lower the datamodel to Lua share the scope
/// with [`crate::ecmascript_acceptance`], and a `check` that disagreed
/// with a `generate` about which names exist would put two answers on
/// one document.
fn document_scope(model: &SCXMLModel) -> Arc<DocumentScope> {
    Arc::new(DocumentScope::from_model(model))
}

/// Create a minijinja Environment with Python Jinja2 compatibility enabled.
pub fn new_env<'a>() -> Environment<'a> {
    let mut env = shared_env();
    env.set_trim_blocks(true);
    env.set_lstrip_blocks(true);
    // Python Jinja2 compatibility:
    // 1. dict.items(), str.strip(), str.startswith(), etc.
    env.set_unknown_method_callback(minijinja_contrib::pycompat::unknown_method_callback);
    // 2. Undefined attributes propagate as undefined (Chainable) instead of
    //    silently becoming "" (Lenient). This catches template typos while still
    //    allowing optional attribute chains like `model.foo.bar` to work.
    env.set_undefined_behavior(minijinja::UndefinedBehavior::Chainable);
    // The package a Kotlin forge unit is generated into, named by the rule
    // its importers' import lines are written by
    // (`forge::generator::kotlin_forge_package`): a template writes
    // `{{ snake | kotlin_forge_package }}`, never the root itself.
    env.add_filter("kotlin_forge_package", |snake: String| {
        crate::forge::generator::kotlin_forge_package(&snake)
    });
    // The declaration of a Kotlin text constant, which holds a text of any
    // length (`filters::kotlin_string_val`): a template writes
    // `{{ kotlin_string_val("NAME", text) }}`, never `const val NAME: String =
    // "{{ text }}"`, wherever the text is one no generator bounds.
    env.add_function("kotlin_string_val", crate::filters::kotlin_string_val);
    // Whether an `<assign>` names a location it may not write, decided once
    // for every backend that refuses it at build time
    // (`filters::READ_ONLY_LOCATIONS`): `{% if loc is read_only_location %}`.
    env.add_test("read_only_location", |location: String| {
        crate::filters::is_read_only_location(&location)
    });
    env
}

/// What the environment of every template begins as, [`new_env`]'s and the mesh
/// templates', which need no more: a printed value is spelled by
/// [`write_value`], and the artifact vocabulary is published.
pub(crate) fn shared_env<'a>() -> Environment<'a> {
    let mut env = Environment::new();
    env.set_formatter(write_value);
    register_symbol_artifact_global(&mut env);
    env
}

/// Write a value a template prints: a boolean as `true` or `false`, the
/// spelling of every target that takes one bare, and anything else as the
/// template engine does.
///
/// The engine's own spelling of a boolean is no part of what a release
/// promises: minijinja 2.21 prints `true` and 2.24 `True`, and the requirement
/// admits both, so a dependent whose lock holds the later one was given Rust
/// that names a `True` in no scope.
fn write_value(
    out: &mut minijinja::Output,
    state: &minijinja::State,
    value: &minijinja::Value,
) -> Result<(), minijinja::Error> {
    if value.kind() == minijinja::value::ValueKind::Bool {
        out.write_str(if value.is_true() { "true" } else { "false" })?;
        return Ok(());
    }
    minijinja::escape_formatter(out, state, value)
}

/// Publish the artifact vocabulary the SCE-MAP markers name.
///
/// Registered as a template global rather than pushed into each backend's
/// render context so all six backends, the forge per-kind templates, and the
/// mesh templates read one copy — and so no template ever spells an artifact
/// label as a literal, which would fork the vocabulary the sourcemap keys off.
fn register_symbol_artifact_global(env: &mut Environment<'_>) {
    env.add_global(
        "sce_artifact",
        minijinja::Value::from_iter([
            ("machine", symbol_mangling::ARTIFACT_MACHINE),
            ("state_body", symbol_mangling::ARTIFACT_STATE_BODY),
            ("forge_body", symbol_mangling::ARTIFACT_FORGE_BODY),
        ]),
    );
}

/// Which language the generated artifact hands its script engine.
///
/// The seam's codegen input. `datamodel="ecmascript"` is a claim about a
/// language and Lua is not that language, so a backend running the datamodel
/// on Lua has to translate — and there are exactly two places to do it,
/// build time or run time (`docs/SCE_LUA_TRANSLATION_SEAM.md`). This says
/// which one THIS run chose, and the choice is a codegen input rather than a
/// property of the backend because C++ and Kotlin genuinely have both.
///
/// The spellings are the manifest's `script_engine_language` vocabulary, so
/// the value a host reads and the value the run selected cannot become two
/// names for one answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScriptEngineTarget {
    /// Emit the author's ECMAScript and let the engine deal with it —
    /// natively, or through an input adapter it owns.
    EcmaScript,
    /// Emit Lua the build-time frontend produced. The artifact can then only
    /// run on a Lua engine, which is the whole cost of this choice.
    Lua,
}

impl ScriptEngineTarget {
    /// Every script-engine language a backend can be asked to emit for.
    ///
    /// The same role [`Language::ALL`] plays for backends, and it exists for
    /// the same reason: a third target lands here once, and every site that
    /// sweeps the seam widens with it. The alternative — each site restating
    /// the two — is how a new target ends up covered by some of them and
    /// silently skipped by the rest, which on this seam means an emittable
    /// artifact that no lane runs.
    pub const ALL: &'static [ScriptEngineTarget] =
        &[ScriptEngineTarget::EcmaScript, ScriptEngineTarget::Lua];

    /// The wire spelling, shared with `script_engine_language`.
    pub fn wire_name(self) -> &'static str {
        match self {
            ScriptEngineTarget::EcmaScript => crate::manifest::SCRIPT_ENGINE_LANGUAGE_ECMASCRIPT,
            ScriptEngineTarget::Lua => crate::manifest::SCRIPT_ENGINE_LANGUAGE_LUA,
        }
    }

    /// Parse the flag value. Accepts exactly the wire vocabulary, so a
    /// caller cannot spell the selection one way and read it back another.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            crate::manifest::SCRIPT_ENGINE_LANGUAGE_ECMASCRIPT => {
                Some(ScriptEngineTarget::EcmaScript)
            }
            crate::manifest::SCRIPT_ENGINE_LANGUAGE_LUA => Some(ScriptEngineTarget::Lua),
            _ => None,
        }
    }
}

pub use crate::language::Language;

impl Language {
    /// Whether a deployment's capacities size this backend's generated tree
    /// (docs/adr/0077 §7). C11 stores every field in an array its tree
    /// declares, so a C11 tree is one deployment's. A Rust tree takes a storage
    /// profile and serves every deployment in a build, each of which answers
    /// for it from a file of its own. The other backends' containers grow.
    pub fn tree_holds_capacities(self) -> bool {
        matches!(self, Language::C11)
    }

    /// Whether this backend states what each machine it generates needs
    /// linked beside it ([`RuntimeRequirement`]), so that a machine stating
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

    /// The repository tree holding this backend's hand-written runtime.
    ///
    /// The directories inside it that the W3C citation ledger validates are
    /// the enrolment's to name (`docs/spec/scxml/mnemosyne.toml`); this says
    /// only which tree is whose, so a reader asking "which runtime code is
    /// this backend's" takes the directories from the enrolment and the owner
    /// from here, and no list of runtime directories is written twice. C++ is
    /// `sce`, the engine its generated code runs on.
    pub fn runtime_tree(self) -> &'static str {
        match self {
            Language::Rust => "backends/rust",
            Language::Cpp => "sce",
            Language::Kotlin => "backends/kotlin",
            Language::Go => "backends/go",
            Language::Python => "backends/python",
            Language::C11 => "backends/c",
            Language::Swift => "backends/swift",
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
    fn feature_tree_subdir(self) -> &'static str {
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
    pub(crate) fn display_name(self) -> &'static str {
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

    /// Which language the script engine this backend's output needs must
    /// evaluate — the value the manifest reports to a host.
    ///
    /// It is NOT the same on every backend, and the manifest said it was.
    /// Four backends receive Lua that `sce-build`'s ECMAScript frontend
    /// produced at generation time (`to_lua_guard` / `to_lua_expr` in the
    /// templates). Two — C++ and Kotlin — receive the author's ECMAScript
    /// *source* and hand it to the engine as it stands, because their
    /// generated code takes its engine by injection and does not know at
    /// generation time which one arrives. Their defaults are ECMAScript
    /// engines: `SCE_SCRIPT_ENGINE=quickjs` (`sce/CMakeLists.txt`) and
    /// `W3CTestBase.DEFAULT_ENGINE = "rhino"`.
    ///
    /// A host obeying a manifest that said `lua` for those two would supply
    /// a Lua engine for a machine that hands it ECMAScript — the exact
    /// mis-supply the field exists to prevent.
    ///
    /// `docs/SCE_LUA_TRANSLATION_SEAM.md` carries the per-backend table, and
    /// `sce-build/tests/script_engine_language_parity.rs` holds this answer to
    /// what the emitted artifact actually carries.
    ///
    /// **Derived, not listed.** This used to be a `match` naming four
    /// backends on one side and two on the other, which is a second roster
    /// beside the templates and free to disagree with them — the failure this
    /// field already had once, as a hard-coded `"lua"`. It now reads
    /// [`Self::lowers_expressions_at_build_time`], so moving a backend across
    /// the seam is a template edit and nothing else. Same shape as
    /// `mesh_templates_exist_for`, which reads `templates/mesh/<lang>/`
    /// rather than asserting which backends have a generated Mesh router.
    pub fn script_engine_language(self) -> &'static str {
        self.default_script_engine_target().wire_name()
    }

    /// The engine language this backend emits for when nobody asks for
    /// another.
    ///
    /// Three answers, and only the first two are forced by the templates:
    ///
    /// * A backend whose templates lower UNCONDITIONALLY
    ///   ([`Self::lowers_expressions_at_build_time`]) has no arm that emits
    ///   the author's text, so Lua is the only thing it can produce.
    /// * A backend that cannot be asked for Lua
    ///   ([`Self::can_lower_expressions_on_request`]) has no lowered arm, so
    ///   ECMAScript is the only thing it can produce.
    /// * A backend carrying BOTH arms has a genuine choice, and the choice is
    ///   a POLICY about hosts rather than a fact about templates.
    ///   [`Self::two_armed_default`] is where it is made, one backend at a
    ///   time, each arm naming the host fact that decides it.
    ///
    /// ⚠ This used to read the FIRST predicate alone — `if lowers { Lua }
    /// else { EcmaScript }` — and that conflates *can emit the author's text*
    /// with *should, by default*. It was a correct derivation while every
    /// backend had exactly one arm, and the pair filter refuted it: the day
    /// C++ and Kotlin gained a lowered arm, the `else` went on answering
    /// ECMAScript for them without anyone choosing it. A policy nobody stated
    /// is still a policy; what changed here is that it is now stated where it
    /// can be argued with.
    pub fn default_script_engine_target(self) -> ScriptEngineTarget {
        match (
            self.lowers_expressions_at_build_time(),
            self.can_lower_expressions_on_request(),
        ) {
            (true, _) => ScriptEngineTarget::Lua,
            (false, false) => ScriptEngineTarget::EcmaScript,
            (false, true) => self.two_armed_default(),
        }
    }

    /// The default for a backend that can emit EITHER language — the one
    /// answer on this seam the template tree cannot give.
    ///
    /// ⚠ It is about HOSTS. `script_engine_language` is what a host reads to
    /// decide which engine to supply, so the DEFAULT ARTIFACT and the DEFAULT
    /// HOST WIRING have to name the same language. A disagreement is the
    /// mis-supply [`ScriptEngineTarget`] exists to prevent, and it is silent
    /// at build time: a Rhino handed lowered Lua fails at the first guard, in
    /// the host's process, at run time.
    ///
    /// So each arm names the host fact that decides it, and each of those
    /// facts is CHECKED elsewhere rather than asserted here:
    ///
    /// * **C++ → ECMAScript.** `sce/CMakeLists.txt` sets `SCE_SCRIPT_ENGINE`
    ///   to `quickjs` by default, and `cmake/SCECodegen.cmake` is what makes
    ///   a tree generated for one engine and compiled against another fail.
    /// * **Kotlin → Lua.** Kotlin hosts take the engine by injection, and the
    ///   two defaults this tree ships are `W3CTestBase.DEFAULT_ENGINE` and
    ///   the Spring starter's `scxmlScriptEngine` bean. Both name the Lua
    ///   engine, and `scripts/gates/w3c-kotlin.sh` asks THIS function through
    ///   the manifest and refuses a run whose shipped defaults name an engine
    ///   that does not accept the answer — so the two cannot drift apart
    ///   silently, which is the only way this policy could go wrong.
    ///
    /// The one-armed backends are `unreachable!` rather than folded into a
    /// `_`. A `_` would answer for a backend that later grows a second arm,
    /// turning a forced answer into an unexamined policy without a word —
    /// which is exactly the shape this function was split up to stop.
    fn two_armed_default(self) -> ScriptEngineTarget {
        match self {
            Language::Kotlin => ScriptEngineTarget::Lua,
            Language::Cpp => ScriptEngineTarget::EcmaScript,
            Language::Rust | Language::Go | Language::Python | Language::C11 | Language::Swift => {
                unreachable!(
                    "{self:?} carries BOTH arms now — it can emit the author's text and it can \
                 be asked to lower — so its default stopped being forced and became a \
                 choice. Give it an arm here naming the host fact that decides it; falling \
                 through to another backend's answer would make the choice by accident."
                )
            }
        }
    }

    /// Whether this backend's templates can be ASKED for Lua: every
    /// engine-bound site routes through the pair filter, and no site is
    /// unadjudicated.
    ///
    /// BOTH lists, and the second is not a formality. `unmigrated` is the
    /// population this file knows how to classify; `unclassified` is the one
    /// it does NOT — a site mentioning a model expression whose callee is
    /// absent from `ENGINE_ENTRY_POINTS`. Reading the first alone would let
    /// the escape hatch defeat the refusal: measured 2026-08-28, `unmigrated`
    /// reached 0 while 9 sites were still unadjudicated, and any one of them
    /// that turns out to evaluate would make exactly the mixed artifact this
    /// predicate guards against.
    ///
    /// Extracted so [`Self::supports_script_engine_target`] and
    /// [`Self::default_script_engine_target`] read ONE predicate. Two copies
    /// of "both lists are empty" would be free to disagree about what
    /// migrated means, and the default would then offer a language the
    /// refusal was still withholding.
    ///
    /// A backend with no template has no site that could be unmigrated, which
    /// would make this vacuously true: a backend that renders nothing is not
    /// one that can be asked for Lua. It owns a template, or the answer is no.
    pub fn can_lower_expressions_on_request(self) -> bool {
        self.owns_a_template()
            && self.has_an_expression_site()
            && self.unmigrated_expression_sites().is_empty()
            && self.unclassified_expression_sites().is_empty()
    }

    /// Whether any template this backend owns hands a model expression to an
    /// engine, or could.
    ///
    /// Without one there is no second arm to be asked for: both lists above are
    /// empty because there is nothing to list, and reading that as "every site
    /// migrated" would give a backend whose templates lower no expression a
    /// choice between two engines it has no site for. Swift's templates carry
    /// a site now (a guard and a `<data>` initialiser, both lowered to Lua for
    /// the `SceLua` engine), which is what puts it on the lowering side of the
    /// seam.
    fn has_an_expression_site(self) -> bool {
        !self.expression_sites().is_empty()
    }

    /// Whether any template in the embedded tree is this backend's.
    fn owns_a_template(self) -> bool {
        crate::template_registry::EMBEDDED_TEMPLATES
            .iter()
            .any(|(name, _)| self.owns_template(name))
    }

    /// Whether this backend's templates lower expressions through the
    /// build-time ECMAScript frontend, rather than emitting the author's
    /// source for an engine to deal with at run time.
    ///
    /// Read off the embedded template tree — the same registry the renderer
    /// uses — so the answer cannot drift from what is actually rendered.
    /// Ownership comes from [`Self::template_owned_subdir`], which is the
    /// existing single source of truth for "whose templates are these": five
    /// backends own a subdirectory, and C++ owns everything no other backend
    /// claims (the tree root, `actions/`, `mesh/`, `forge/`, `_macros/`).
    ///
    /// The marker is the GUARD filter specifically. `to_lua_guard` is what
    /// wraps a condition in the frontend's truthiness helper, and truthiness
    /// is where the rewriters' divergences from ECMA-262 concentrate, so it
    /// is the filter whose presence decides which engine a host needs.
    ///
    /// ⚠ Jinja comments are stripped before the search. A template is free to
    /// *mention* `to_lua_guard` in a `{# … #}` block while emitting source —
    /// and a scanner that reads comments as code cannot tell a backend's
    /// behaviour from its documentation. That is not hypothetical here: the
    /// C++ tree's only mention of these filters is a comment
    /// (`invoke_methods.jinja2`), and the artifact-side gate for this field
    /// was fooled by exactly this shape on its first run.
    pub fn lowers_expressions_at_build_time(self) -> bool {
        const GUARD_LOWERING_FILTER: &str = "to_lua_guard";

        crate::template_registry::EMBEDDED_TEMPLATES
            .iter()
            .filter(|(name, _)| self.owns_template(name))
            .any(|(_, body)| strip_jinja_comments(body).contains(GUARD_LOWERING_FILTER))
    }

    /// Whether this backend's templates write the save-and-restore surface of
    /// a static data model machine (SCE Accepted Subset §2.15, "Saving and
    /// restoring").
    ///
    /// Read off the embedded tree the way
    /// [`Self::lowers_expressions_at_build_time`] is, and for the same
    /// reason: the surface exists exactly where a backend's own templates
    /// read the saved shape the static lowering computes, and a second list
    /// of the backends that save would be free to disagree with them.
    /// Comments are stripped first, so a template that only mentions the
    /// shape does not count.
    pub fn writes_saved_state(self) -> bool {
        const SAVED_SHAPE: &str = "static_saved_shape";

        crate::template_registry::EMBEDDED_TEMPLATES
            .iter()
            .filter(|(name, _)| self.owns_template(name))
            .any(|(_, body)| strip_jinja_comments(body).contains(SAVED_SHAPE))
    }

    /// Whether this backend can emit an artifact for @p target.
    ///
    /// **Derived, like every other answer on this seam.** A backend always
    /// supports its own default. The other direction is supported only when
    /// its templates can actually produce it — which for the Lua target means
    /// EVERY site that hands the engine the author's text goes through the
    /// pair filter, not merely that some site does.
    ///
    /// That "every" is the load-bearing word, and it is why this is a refusal
    /// rather than a lint. `docs/SCE_LUA_TRANSLATION_SEAM.md` states the
    /// hazard: *"Splitting a subset is not a smaller version of this change:
    /// the engine would receive Lua from some sites and ECMAScript from
    /// others, in one session"* — and the mixed artifact would carry no
    /// diagnostic saying so. A half-migrated backend must therefore refuse the
    /// flag, and the refusal lifts by itself when the last site moves, the way
    /// a backend gains a generated Mesh router when `templates/mesh/<lang>/`
    /// appears.
    pub fn supports_script_engine_target(self, target: ScriptEngineTarget) -> bool {
        if target == self.default_script_engine_target() {
            return true;
        }
        match target {
            // The same predicate `default_script_engine_target` reads to know
            // whether there is a second arm to choose between at all — see
            // `can_lower_expressions_on_request` for why it is BOTH lists and
            // for the measurement that put the second one there.
            ScriptEngineTarget::Lua => self.can_lower_expressions_on_request(),
            // The other direction, DERIVED rather than refused outright.
            //
            // This arm was a flat `false`, on the reading that "a backend that
            // lowers has no arm that emits the author's source". That was true
            // while every backend had exactly one arm, and the pair filters
            // refuted it: a backend whose guard site is
            // `to_script_source_guard` emits `ScriptSource::ecmascript(...)`
            // or `ScriptSource::lua(...)` according to the run's selection, so
            // it has BOTH arms. C++ and Kotlin are that shape today, and what
            // the flat `false` hid is that their support for this target was
            // being answered by the `target == default` line above it — a
            // POLICY, not a capability.
            //
            // The difference is not academic. `runtime-rewriter` in the
            // divergence lists means "the artifact can hand the engine the
            // author's ECMAScript", and reading that off the DEFAULT makes the
            // path vanish the moment a default moves — which would strip the
            // declared path from every entry and demand their deletion while
            // the engine still answered them exactly as before. A count that
            // reaches zero by moving a default is not the count this axis is
            // driving to zero.
            //
            // So: a backend can emit the author's source unless its templates
            // lower UNCONDITIONALLY, which is what the guard-filter scan
            // already answers. Rust, Go, Python and C11 keep `false` — their
            // guard site is `to_lua_guard` and there is no second arm to take.
            ScriptEngineTarget::EcmaScript => !self.lowers_expressions_at_build_time(),
        }
    }

    /// Template expressions that still hand the engine the author's text
    /// without routing it through the `(lowered, source)` pair filter.
    ///
    /// Counted by MODEL FIELD rather than by call shape, which is the lesson
    /// the 38-site count paid for twice. A filter-keyed scan misses a site
    /// that passes `{{ action.array }}` with no filter at all, and an
    /// entry-point-keyed scan misses a helper nobody thought to list; but the
    /// author's text can only reach a template through one of these fields, so
    /// asking which expressions mention one catches both shapes.
    ///
    /// Each entry is `"<template>: <span>"`, so a refusal can name what is
    /// left rather than only how much.
    pub fn unmigrated_expression_sites(self) -> Vec<String> {
        self.expression_sites_with_role(ExpressionSiteRole::EngineBound)
    }

    /// Every expression site this backend owns, paired with the role it plays.
    ///
    /// ONE walk, read three ways below. The three answers used to carry three
    /// copies of this loop and three transcriptions of the field list, which
    /// is the shape that lets a scan and its own independent witness disagree
    /// about what they scanned.
    fn expression_sites(self) -> Vec<(String, ExpressionSiteRole)> {
        let mut sites = Vec::new();
        for (name, body) in crate::template_registry::EMBEDDED_TEMPLATES.iter() {
            if !self.owns_template(name) {
                continue;
            }
            // ⚠ Ownership is not the same question as this one. C++ owns
            // everything no other backend claims, and that complement
            // includes `forge/` — which has its own per-language directories
            // and whose `expr` / `cond` are FORGE AST fields, emitted as
            // native code. Measured 2026-08-28:
            // `forge/cpp/procedure.h.jinja2` renders `if ({{ tr.cond }})`
            // directly and mentions no engine entry point at all. Counting
            // those as script sites would hold the seam's refusal shut over
            // expressions that never reach an engine.
            if name.starts_with("forge/") {
                continue;
            }
            // Comments are stripped first, because a scan that reads them as
            // code cannot tell a backend's behaviour from its documentation —
            // the mistake this seam's first gate made.
            let stripped = strip_jinja_comments(body);
            let lines: Vec<&str> = stripped.lines().collect();
            for (span, role) in template_expression_sites(&lines) {
                sites.push((format!("{name}: {span}"), role));
            }
        }
        sites.sort();
        sites.dedup();
        sites
    }

    /// The sites playing @p role, each named `"<template>: <span>"`.
    fn expression_sites_with_role(self, role: ExpressionSiteRole) -> Vec<String> {
        self.expression_sites()
            .into_iter()
            .filter(|(_, actual)| *actual == role)
            .map(|(site, _)| site)
            .collect()
    }

    /// Sites that mention a model expression, are not prose, and reach a
    /// callee this file does not know.
    ///
    /// ⚠ The escape hatch's escape hatch. A destination in neither
    /// [`ENGINE_ENTRY_POINTS`] nor [`INERT_DESTINATIONS`] is one nobody has
    /// judged, and judging it by silence would drop it out of the migration
    /// population without a word — which is exactly how the seam document's
    /// own table came to miss five helpers, and how this scan lost the
    /// `<script>` body for a round.
    ///
    /// So the unknown callees are listed rather than assumed benign. Each one
    /// is a decision someone has to make once: it evaluates (add it to
    /// `ENGINE_ENTRY_POINTS`) or it does not (say so where it is used).
    pub fn unclassified_expression_sites(self) -> Vec<String> {
        self.expression_sites_with_role(ExpressionSiteRole::Unadjudicated)
    }

    /// Template expressions that DO route through the pair filter.
    ///
    /// The independent witness for [`Self::unmigrated_expression_sites`].
    /// "No sites remain" and "the scan found nothing" are the same answer
    /// from that function alone, and a gate that asked it twice would report
    /// a broken scanner as a finished migration — offering the Lua target to
    /// a backend that never moved a line. This counts the other side, so the
    /// two can only agree when the scanner is working.
    pub fn migrated_expression_sites(self) -> Vec<String> {
        self.expression_sites_with_role(ExpressionSiteRole::Migrated)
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
    /// this backend. See [`Self::lowers_expressions_at_build_time`] for why
    /// C++ is the complement rather than a subdirectory.
    fn owns_template(self, name: &str) -> bool {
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

/// Generated output — may contain multiple files (e.g., a C++ header and its saved unit)
/// plus the canonical paths of every external file the compile consumed
/// (`<xi:include>` targets, `<sce:use>` template fragments,
/// `<sce:import>` forge documents).
///
/// `deps` is the single source of truth for build-system rerun
/// invalidation. Consumers that drive Cargo (`compile_scxml`) or write
/// Make-style depfiles (`sce-codegen --write-deps`) must emit each
/// path so a fragment edit re-fires codegen even if the host SCXML
/// did not change — without this, fragment edits become silent
/// no-ops and downstream artifacts diverge from author source until
/// a clean rebuild (tc8-harness hazard class). `from_string` entry
/// points populate this with `Vec::new()` because they have no
/// filesystem dependencies.
///
/// "Single source of truth" is load-bearing, not decorative: a consumer
/// that reconstructs the list instead of reading this field gets a
/// different answer. `sce-codegen` rebuilt the forge half from
/// `parsed.imports` and so named the *direct* imports only, leaving an
/// `algorithm → codec → codec` chain's leaf undeclared while editing it
/// still changed the compiled document's `source-hash`.
#[derive(Debug, Default)]
pub struct GeneratedOutput {
    pub files: Vec<(String, String)>, // (filename, content)
    /// Canonical paths of the external inputs this compile read.
    ///
    /// On the statechart route these are the preprocessor inputs, from
    /// `Parser::preprocessor_deps()`. On the forge route they are the
    /// transitive `<sce:import>` closure, from the walk
    /// `forge::cross_kind_check::check` already performs, and the element
    /// document of each bounded collection the document imports, which the
    /// import enrichment reads. Empty for `from_string` / in-memory routes.
    pub deps: Vec<PathBuf>,
    /// What the machines of this output need linked beside them
    /// ([`RuntimeRequirement`]): the union over every machine it holds, a
    /// child carried in line among them. Empty for a backend that states
    /// none, and for an output that holds no machine.
    pub requires: BTreeSet<RuntimeRequirement>,
    /// The bodies of the module of shared bodies of the set the output's
    /// document is generated in that its files name (docs/adr/0225, D6): a
    /// Rust codec read or written alike with others of its set calls a body
    /// that module holds, which its generation hands up here and prints in no
    /// file of its own. The set's module is every item its outputs hand up
    /// ([`crate::compile_rust_shared_bodies`]), written beside the codec
    /// modules. Empty for every other output.
    pub shared: Vec<crate::forge::shared_bodies::SharedItem>,
}

/// What a generated machine needs linked beside it that the header-only
/// contracts of its runtime do not provide.
///
/// Which of them a machine needs is the generator's decision, made where the
/// machine is rendered, and nowhere else: the C11 templates include `lua.h`,
/// the DOM binding's header, the HTTP client's header and the clock's
/// exactly when the machine's set names the requirement
/// ([`c11_runtime_requirements`]), so the set is the reason for each include
/// rather than a second account of it. A build reads the set (`sce-codegen
/// --plan --plan-requires`, or the `runtime_requires` field of the generate
/// manifest) and links each requirement with the library of its runtime that
/// implements it (`backends/c/runtime/CMakeLists.txt`,
/// `SCE_C_RUNTIME_REQUIREMENTS`, `sce_c_link_runtime`). A
/// list of the machines that need a library, kept in the build, is a second
/// copy of this decision: the C11 conformance suite kept one as flags on 202
/// hand-written registrations until 2026-11.
///
/// Stated by the C11 backend ([`Language::states_runtime_requirements`]).
/// Every other backend links its engine through libraries a build names for
/// every machine, and states none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RuntimeRequirement {
    /// Lua 5.4 (`lua.h`, `lualib.h`, `lauxlib.h`): the machine embeds the
    /// Lua state its data model is evaluated in
    /// ([`SCXMLModel::needs_script_engine`]).
    Lua,
    /// The Lua binding of the XML DOM (`sce/lua_dom_binding.h`), over the
    /// freestanding DOM parser: the machine embeds the Lua state and can hand
    /// it an XML document, from its own text or in an arriving event's data
    /// ([`SCXMLModel::needs_dom_helper`] of a machine that
    /// [`SCXMLModel::needs_script_engine`]). Every call into the binding
    /// pushes onto that state, so a machine with no engine states none,
    /// whatever XML its document carries.
    Dom,
    /// The BasicHTTP client (`sce/http_client.h`), which a platform tier of
    /// the runtime implements: the machine sends over the BasicHTTP Event
    /// I/O Processor ([`SCXMLModel::needs_http_send`]).
    Http,
    /// The link-time clock (`sce/clock.h`'s `_sce_clock_now_ms`), which a
    /// platform tier of the runtime implements: the machine schedules
    /// delayed events and reads the time through `sce_clock_read`, whose
    /// default is that clock ([`SCXMLModel::needs_event_scheduler`]). A host
    /// that hands every instance a clock of its own may implement it itself.
    Clock,
    /// The log seams (`sce/log.h`'s `_sce_log_write` and `_sce_log_real`),
    /// which a platform tier of the runtime implements (docs/adr/0110, D2):
    /// the machine writes a line, for a `<log>` or one of the runtime's own
    /// diagnostics ([`c11_logs`]).
    Log,
    /// The real-number seams (`sce/real_text.h`'s `_sce_real_text` and
    /// `_sce_real_read`), which the runtime's text unit implements
    /// (docs/adr/0110, D1, D2): the machine's core may write a real as text or
    /// read one out of text, and never formats or parses one itself
    /// ([`c11_hands_reals_to_text`]).
    Real,
    /// The ownership seam (`sce/sample.h`'s `_sce_ownership_trap`), which a
    /// platform tier of the runtime implements (docs/adr/0110, D2): the
    /// machine takes a sample through `<sce:on-sample>`, and its delivery
    /// checks the borrow at the callback boundary and reports a violation to
    /// the seam ([`SCXMLModel::on_sample_links`]). A build that turns both
    /// ownership layers off compiles the check out and references nothing it
    /// links.
    Ownership,
}

impl RuntimeRequirement {
    /// Every requirement a backend can state, in the order a set lists them.
    pub const ALL: [Self; 7] = [
        Self::Lua,
        Self::Dom,
        Self::Http,
        Self::Clock,
        Self::Log,
        Self::Real,
        Self::Ownership,
    ];

    /// The name a plan states the requirement by
    /// (`\trequires\t<generation>\t<name>`), and a build maps to a library.
    pub const fn wire_name(self) -> &'static str {
        match self {
            Self::Lua => "lua",
            Self::Dom => "dom",
            Self::Http => "http",
            Self::Clock => "clock",
            Self::Log => "log",
            Self::Real => "real",
            Self::Ownership => "ownership",
        }
    }

    /// The line a C11 machine includes the requirement's interface with,
    /// spelled as its templates write it: a machine includes it exactly when
    /// its set names the requirement.
    pub const fn c11_include(self) -> &'static str {
        match self {
            Self::Lua => "#include \"lua.h\"",
            Self::Dom => "#include <sce/lua_dom_binding.h>",
            Self::Http => "#include <sce/http_client.h>",
            Self::Clock => "#include <sce/clock.h>",
            Self::Log => "#include <sce/log.h>",
            Self::Real => "#include <sce/real_text.h>",
            Self::Ownership => "#include \"sce/sample.h\"",
        }
    }
}

/// Whether a C11 machine's core may write a real number as text or read one out
/// of text, which it hands to the seams of `sce/real_text.h` (docs/adr/0110, D1):
/// one that writes an event's data through the wire writer (`static_datamodel`,
/// whose writer holds a real's case), one whose events carry a typed payload,
/// which it writes and reads (`typed_payload`), and one that holds a host-run
/// invocation's typed request or result (`typed_host_invoke`). A machine of none
/// of these references neither seam.
fn c11_hands_reals_to_text(
    static_datamodel: bool,
    typed_payload: bool,
    typed_host_invoke: bool,
) -> bool {
    static_datamodel || typed_payload || typed_host_invoke
}

/// What a C11 machine generated from `model` requires
/// ([`RuntimeRequirement`]), read from the facts its templates decide by: the
/// set `render_c11` hands the templates, which include each requirement's
/// interface because the set names it, and states in its output.
pub fn c11_runtime_requirements(model: &SCXMLModel) -> BTreeSet<RuntimeRequirement> {
    let mut requires = BTreeSet::new();
    if model.needs_script_engine {
        requires.insert(RuntimeRequirement::Lua);
    }
    // The binding is Lua's: every call into it pushes onto the machine's Lua
    // state (`sce_lua_dom_*`, scriptengine.jinja2), so a machine with no
    // engine never calls it, whatever its document's XML. Stating it there
    // linked the Lua tier into programs whose machines embed no Lua.
    if model.needs_script_engine && model.needs_dom_helper == Some(true) {
        requires.insert(RuntimeRequirement::Dom);
    }
    if model.needs_http_send {
        requires.insert(RuntimeRequirement::Http);
    }
    if model.needs_event_scheduler == Some(true) {
        requires.insert(RuntimeRequirement::Clock);
    }
    if c11_logs(model) {
        requires.insert(RuntimeRequirement::Log);
    }
    if !model.on_sample_links.is_empty() {
        requires.insert(RuntimeRequirement::Ownership);
    }
    requires
}

/// Whether a C11 machine generated from `model` writes a line through the log
/// seams (`sce/log.h`, docs/adr/0110 D2), which is what its templates and its
/// lowering emit a call of the seam for:
///
/// - a `<log>` anywhere in its executable content, and a
///   `<sce:render>` of a `sce-static` machine, which says what it wrote as a
///   `<log>` would;
/// - a `<sce:lift>` of a `sce-static` machine, which says whether the text
///   read as the record it was lifted into, and why not;
/// - a machine that schedules, whose `_advance_time_ms` says once that a host
///   moved a clock it does not own;
/// - a machine with a script engine, which says when its engine failed to read
///   an event's data or to bind `_event`.
fn c11_logs(model: &SCXMLModel) -> bool {
    if model.needs_event_scheduler == Some(true) || model.needs_script_engine {
        return true;
    }
    let mut logs = false;
    crate::host_processor_analyzer::walk_model_actions(model, &mut |_state, action| {
        logs |= matches!(
            action.action_type.as_str(),
            "log" | "sce_render" | "sce_lift"
        );
    });
    logs
}

/// Return `content` guaranteed to end with a newline.
///
/// POSIX defines a text file as a sequence of lines, each terminated by
/// a newline — a trailing fragment without one is not a line. Consumers
/// enforce it: `clang -Werror -Wnewline-eof` rejects such a header
/// outright, and `-Werror` is a default MCU consumers build with.
///
/// Every template already ends with a newline, but Jinja's
/// `keep_trailing_newline` default strips exactly one from each render.
/// Backends whose pipeline includes a formatter (clang-format for C++,
/// gofmt, rustfmt, ktlint) had it restored downstream and so never
/// showed the defect; C11 has no formatter, so its headers shipped
/// ending in `#endif  /* GUARD */` with no newline at all.
///
/// The rule belongs at the boundary where an artefact becomes a file,
/// not in the template environment. Ending with a newline is a property
/// of a file, not of a render: enabling `keep_trailing_newline` would
/// equally preserve the newline of every included partial and smear
/// blank lines through the middle of the output. Applied at the write
/// boundary it holds once for every backend, including ones that have
/// no formatter and templates not yet written.
///
/// Exposed rather than private to the binary because two write paths
/// need it — `sce-codegen`'s writers and the `compile_scxml` build.rs
/// facade — and any downstream consumer driving [`GeneratedOutput`] to
/// its own files needs the same guarantee.
///
/// An empty artefact stays empty: a zero-byte file is a valid text file
/// and no consumer diagnoses it.
pub fn with_trailing_newline(content: &str) -> std::borrow::Cow<'_, str> {
    if content.is_empty() || content.ends_with('\n') {
        std::borrow::Cow::Borrowed(content)
    } else {
        std::borrow::Cow::Owned(format!("{content}\n"))
    }
}

/// License configuration matching Python license_config.py
fn license_config() -> serde_json::Value {
    serde_json::json!({
        "project": {
            "name": "SCE (SCXML Core Engine)",
            "copyright_year": "2025-2026",
            "copyright_holder": "newmassrael"
        },
        "urls": {
            "license_main": "https://github.com/newmassrael/scxml-core-engine/blob/main/LICENSE"
        },
        "generated_code_header": {
            "copyright_holder": "[Author of input SCXML file]"
        }
    })
}

/// `{# … #}` blocks removed, everything else untouched.
///
/// Used where a template is READ as evidence of what it emits: a comment is
/// documentation, and counting it as behaviour is how a scan reports a
/// backend doing something it only talks about. Unterminated openers swallow
/// the rest of the body, which is the safe direction — a malformed template
/// contributes no evidence rather than false evidence.
fn strip_jinja_comments(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    let mut rest = body;
    while let Some(open) = rest.find("{#") {
        out.push_str(&rest[..open]);
        match rest[open..].find("#}") {
            Some(close) => rest = &rest[open + close + 2..],
            None => return out,
        }
    }
    out.push_str(rest);
    out
}

/// What a template interpolation of a model expression is actually DOING.
///
/// The three roles share one spelling — `{{ param.expr | escape_cpp }}` is
/// the same eleven characters whether it is handed to an engine, printed in a
/// log line, or checked for emptiness — so a scan that reads the spelling
/// alone cannot tell them apart, and one that counted all three could never
/// reach zero. That matters here because the count IS the refusal: if it can
/// never reach zero, `--script-engine lua` can never be offered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum ExpressionSiteRole {
    /// Handed across the boundary for an engine to evaluate. The migration's
    /// population.
    EngineBound,
    /// Interpolated into a diagnostic — a `SCE_LOG_*` / `AOT_DEBUG` format
    /// string, or any C++ string literal carrying other text besides the
    /// expression. The author's own text is exactly what belongs there.
    Message,
    /// Reaches a destination in [`INERT_DESTINATIONS`] — one adjudicated
    /// against the tree as not evaluating. Measured 2026-08-28:
    /// `ForeachValidator::validateForeachAttributes` takes the array text and
    /// only asks whether it is empty (`ForeachValidator.h:27`), so lowering it
    /// would answer a question nobody asked.
    Inert,
    /// Rendered as TARGET-LANGUAGE code rather than handed over as text.
    ///
    /// Derived, not listed: the expression lands OUTSIDE every string literal
    /// on its line, so what the backend's own compiler reads is a program
    /// fragment. `{{ action.array }}.forEach { … }` and
    /// `{{ action.location | to_camel_case }} = {{ action.expr }}` are the
    /// Kotlin backend's "static" arms — the ones a machine with no script
    /// engine takes — and no engine exists in them to be handed two languages.
    ///
    /// ⚠ Ranked BELOW every hand-off, and that ordering is the whole safety
    /// of it: a line that reaches an engine entry point, spells a
    /// `ScriptSource` constructor, or sits inside a literal is classified
    /// there first. What is left is text the compiler must accept as its own
    /// syntax, which the author's ECMAScript is not free to be.
    NativeEmission,
    /// Already routed through the `(lowered, source)` pair filter.
    ///
    /// The independent witness's population — see
    /// [`Language::migrated_expression_sites`] for why counting this side
    /// separately is what keeps a broken scanner from reading as a finished
    /// migration.
    Migrated,
    /// None of the above: the destination is not in either list, so nobody has
    /// yet said whether it evaluates.
    ///
    /// ⚠ Kept distinct from [`Self::Inert`] on purpose. Collapsing the two
    /// makes "we checked and it does not evaluate" indistinguishable from "we
    /// have not looked", and the second silently leaves the migration
    /// population short — which is how this seam lost the `<script>` body for
    /// a whole round.
    Unadjudicated,
}

/// Fields whose value is text some engine will evaluate. Extending the model
/// with another one belongs here in the same commit.
///
/// Module scope rather than function scope because three answers read it and
/// a per-function copy is free to fall behind the others. Public because a
/// fourth reader — the string-literal door's census — asks the same question
/// of the same fields, and a list it kept of its own would be free to fall
/// behind exactly as a per-function copy would.
pub const MODEL_EXPRESSION_FIELDS: &[&str] = &[
    ".cond",
    ".expr",
    ".array",
    ".typeexpr",
    ".targetexpr",
    ".sendidexpr",
    ".delayexpr",
    ".contentexpr",
    ".srcexpr",
    ".eventexpr",
    ".location",
    // ⚠ `<assign>` / `<data>` inline content. Added 2026-08-28 after
    // adjudicating the sites this list had produced: the content arm of
    // `actions/assign.jinja2` renders through `to_author_assign_content` and
    // hands the result to `executeAssignment`, which is every bit the
    // hand-off the `expr` arm beside it is — and this list had no field that
    // matched it, so the scan reported the arm as absent rather than as done.
    ".content",
];

/// What a migrated site routes through. One prefix covers every spelling of
/// the pair filter — guard, expression, script, content, location, assignment.
const PAIR_FILTER_PREFIX: &str = "to_script_source";

/// Callees that evaluate, or hand on to something that does.
///
/// ⚠ Derived from `sce/include/scripting/` and `sce/include/common/` rather
/// than from a document — the seam document's own table missed five helpers by
/// being a list. A callee in neither this list nor [`INERT_DESTINATIONS`]
/// reads as [`ExpressionSiteRole::Unadjudicated`],
/// which is why `unclassified_expression_sites` exists to surface exactly that
/// case instead of letting a missed helper pass as "not a hand-off".
/// Macros that render their arguments into a diagnostic rather than evaluating
/// them. An expression handed to one of these is being *reported*, and the
/// author's own text is exactly what belongs in a report.
const DIAGNOSTIC_MACROS: &[&str] = &["SCE_LOG_", "AOT_DEBUG", "AOT_LOG"];

/// How far back to look for the callee of a multi-line call.
///
/// ⚠ Not zero, and this is a shape this seam has already paid for once:
/// *"A multi-line call. Five sites put the call on one line and the expression
/// on the next … Any line-keyed grep, entry-point or filter, reports 33 rather
/// than 38."* `ForeachHelper::executeForeachWithActions(` sits two lines above
/// its `{{ action.array }}`, so a one-line window reads that array expression
/// as reaching nobody — and a site that reaches nobody is a site the migration
/// never has to move.
const CALL_WINDOW_LINES: usize = 6;

/// Jinja keywords that open, close or switch a branch.
///
/// The window above may not cross one. A callee in a DIFFERENT arm of the same
/// `{% if %}` is not this site's callee, and reading it as one is not a
/// theoretical hazard: measured 2026-08-29, `kotlin/actions/_render.kt.jinja2`
/// renders the engine arm's `evaluateExpr(...)` three lines above the static
/// arm's `println({{ action.expr | to_kotlin_string_expr }})`, and a window
/// that walked past `{% else %}` reported the static arm — a machine with no
/// script engine at all — as an unmigrated hand-off.
const JINJA_BRANCH_KEYWORDS: &[&str] = &[
    "if ", "elif ", "else", "endif", "for ", "endfor", "macro ", "endmacro", "block ", "endblock",
];

/// Destinations that provably do not evaluate, each adjudicated against the
/// tree rather than against its name.
///
/// The mirror of [`ENGINE_ENTRY_POINTS`], and the reason the unknown bucket
/// can shrink to nothing honestly: a site is inert because its DESTINATION is
/// known not to evaluate, not because someone listed the site. An allowlist of
/// sites would be a hole — one more line and anything passes — which is the
/// failure a sibling repository measured on its own exemption list the same
/// day.
const INERT_DESTINATIONS: &[&str] = &[
    // Emptiness / shape checks on the author's text. Measured:
    // `ForeachValidator.h:27` asks only whether the array attribute is empty.
    "validateForeachAttributes",
    "isValidLocation",
    "getInvalidLocationErrorMessage",
    // Inline text children are the content VALUE, not an expression. The
    // template's own comment says it: "no evaluation, no script engine", and
    // the clause it keeps is cited on the helper that implements it.
    "emitContentLiteral",
    // A NAME lookup, not an evaluator (`IScriptEngine.h`). The templates route
    // `delayexpr` / `eventexpr` through it, which means only a bare variable
    // name resolves — a §scxml-6.2 conformance question about C++ codegen that
    // `docs/SCE_LUA_TRANSLATION_SEAM.md` deliberately carved out of this axis,
    // because it is wrong under ANY engine and has nothing to do with which
    // language the string is in.
    "getVariable",
    // Fields of a request handed to a HOST processor / invoker, not to a
    // script engine. The content travels out of the machine.
    "hostRequest.",
    "hostInvoke.",
    // The literal-content arm of an HTTP `<send>`: the body, not an
    // expression. The `contentexpr` arm beside it is the evaluated one and is
    // migrated.
    "httpContent",
    "performHttpSend",
    // The literal `<content>` of a `<send>` becomes the event's data
    // verbatim; `contentData` is where it lands. The evaluated arm goes
    // through `DoneDataHelper::evaluateContent` instead, and that is where
    // the clause is cited.
    "contentData",
    // ── Kotlin ──
    //
    // §scxml-B-2-8-1's ladder, which has no expression rung on the engine a
    // Lua-target artifact actually runs. Adjudicated 2026-08-29 against
    // `LuaScriptEngine.parseDataValueInternal`: XML becomes a DOM, JSON
    // becomes the value, anything else becomes the space-normalized string —
    // the 2026-08-17 round removed the `loadAndCall("return " .. data)` rung
    // for the reason recorded there, that a payload is data and not a program.
    // So the text handed here is never evaluated in the engine's language, and
    // lowering it would answer a question nobody asks.
    //
    // ⚠ The Rhino and QuickJS implementations DO still carry an expression
    // rung ("Step 2: Try as JS expression"), which is a §scxml-B-2-8-1
    // conformance defect in those two engines and NOT a language-seam
    // question: they are ECMAScript engines, so the text they evaluate is the
    // author's own either way. The divergence is recorded in
    // `docs/SCE_LUA_TRANSLATION_SEAM.md` rather than repaired by lowering.
    "parseDataValue",
    // A `<send>`'s literal `<content>` and the HTTP body, on the Kotlin side:
    // the children ARE the value, travelling out of the machine as text.
    "scheduleHttpSend",
    "HostSendRequest",
    // The literal `src` / `<content>` of an `<invoke>` the host runs: fields
    // of the request handed to the host's invoker, travelling out of the
    // machine as text exactly as `HostSendRequest`'s do. The `srcexpr` /
    // `contentexpr` arms beside them go through `to_script_source_expr`.
    "HostInvokeRequest",
    // An event's PAYLOAD. §scxml-B-2's first reading — content that opens with
    // `<` is an XML document — is a value the receiver's binding turns into a
    // DOM, so the source text is what has to arrive; the evaluated arm beside
    // it goes through `evaluateSendContent`, which is an entry point and is
    // checked first.
    "EventMetadata.external(",
];

const ENGINE_ENTRY_POINTS: &[&str] = &[
    // ── C++ (`sce/include/scripting/`, `sce/include/common/`) ──
    "evaluateExpression",
    "executeScript",
    "validateExpression",
    "safeEvaluateGuard",
    "evaluateGuard",
    "initializeVariableFromExpr",
    "executeForeachWithActions",
    "executeForeachWithoutBody",
    "setLoopVariableFromExpr",
    "evaluateForeachArray",
    "resultToString",
    "resultToStringArray",
    "resultToScriptValueArray",
    "executeAssignment",
    "evaluateContent",
    "evaluateParams",
    "executeFinalizeWithEvent",
    // ── Kotlin ──
    //
    // Two populations, and both belong here. The first is
    // `ScxmlScriptEngine`'s own boundary — the methods that take a
    // `ScriptSource` (or the `String` overload that means `ecmascript`) and
    // hand it to an engine. `kotlin_engine_entry_points_are_derived` holds
    // this half to that interface file, so a method that gains a
    // `ScriptSource` parameter and is forgotten here fails rather than
    // silently dropping its sites out of the migration population.
    "evaluateExpr",
    "evaluateCondition",
    ".assign(",
    "executeForeach",
    // The second is the helpers the KOTLIN TEMPLATES generate around it,
    // which are hand-offs by composition: each opens a session and calls one
    // of the four above. They are named here rather than derived because they
    // do not exist until a machine is generated.
    "executeAssign(",
    "executeScriptBlock(",
    "evaluateSendContent(",
];

/// Every expression site in one template, with the role each plays.
///
/// Two shapes reach an engine, and for a whole round this scan could only see
/// the first:
///
/// * a `{{ … }}` interpolation naming a model field, and
/// * a `{% set NAME = … %}` that binds the author's text to a NAME the
///   template emits somewhere else.
///
/// ⚠ The second is not hypothetical and was not cheap. Measured 2026-08-29:
/// `entry_exit_actions.jinja2` binds `donedata_content_source` from
/// `state.donedata.content.text` and emits it into
/// `DoneDataHelper::evaluateContent`, so a `--script-engine lua` C++ artifact
/// carried `ScriptSource::lua("(\"a\" .. \"b\")", …)` on one line and the
/// author's `Var1 + 'z'` on another — the mixed artifact this whole refusal
/// exists to prevent, produced by a backend both scan lists reported as
/// finished. A name is all it took to launder a site out of the population.
///
/// So the scan follows the alias. A binding is a site when its value carries
/// the author's text AND its name is emitted; it is classified over the union
/// of its own line's window and every emission's, because the callee may sit
/// at either end — `evaluateSendContent(` is spelled in the binding, and
/// `DoneDataHelper::evaluateContent(` around the emission.
///
/// A binding whose name is NEVER emitted is not a site, and that is a
/// derivation rather than an exemption: `{% set content_is_xml = (action.content
/// | trim) is startingwith('<') %}` decides which arm renders, and the arms
/// are what this scan already reads.
fn template_expression_sites(lines: &[&str]) -> Vec<(String, ExpressionSiteRole)> {
    let bindings = jinja_set_bindings(lines);
    let laundering = laundering_alias_names(&bindings);
    let emitted = emitted_alias_names(lines, &bindings);

    let mut sites = Vec::new();

    // 1. Direct interpolations.
    for (index, line) in lines.iter().copied().enumerate() {
        if line_is_prose(line) {
            continue;
        }
        for interpolation in jinja_interpolations(line) {
            if !mentions_model_expression(interpolation, MODEL_EXPRESSION_FIELDS) {
                continue;
            }
            let span = format!("{{{{ {} }}}}", interpolation.trim());
            if interpolation.contains(PAIR_FILTER_PREFIX) {
                sites.push((span, ExpressionSiteRole::Migrated));
                continue;
            }
            let needle = format!("{{{{{interpolation}}}}}");
            sites.push((span, classify_expression_site(lines, index, &needle)));
        }
    }

    // 2. Bindings that launder the author's text through a name the template
    //    emits. Judged over both ends, because either can hold the callee.
    for binding in &bindings {
        if !laundering.contains(&binding.name) || !emitted.contains(&binding.name) {
            continue;
        }
        let span = binding.span.trim().to_string();
        if binding.value.contains(PAIR_FILTER_PREFIX) {
            sites.push((span, ExpressionSiteRole::Migrated));
            continue;
        }
        // Where the binding's own verdict is COMPLETE, and where it is not.
        //
        // A binding that CONCATENATES A CALL is composing emitted source: the
        // callee, the quotes and the argument order are all decided on that
        // line, so its verdict is the whole answer, `Unadjudicated` included.
        // Anything else — a bare filter chain, or a choice between two
        // literals — is an alias for a VALUE and says nothing about where the
        // value goes; reading its silence as `Unadjudicated` would paint the
        // site red on the strength of the statement's shape rather than of its
        // destination, which is what `http_target_cpp` measured on 2026-08-29:
        // it mentions `targetexpr` only in a CONDITION and emits a C++
        // variable name, at five call sites that are already adjudicated.
        let mut roles = Vec::new();
        let at_binding = classify_expression_site(lines, binding.line, binding.span);
        let composes_a_call = value_composes_a_call(binding.value);
        if composes_a_call || at_binding != ExpressionSiteRole::Unadjudicated {
            roles.push(at_binding);
        }
        for (index, line) in lines.iter().copied().enumerate() {
            if line_is_prose(line) {
                continue;
            }
            for interpolation in jinja_interpolations(line) {
                if !mentions_name(interpolation, &binding.name) {
                    continue;
                }
                let needle = format!("{{{{{interpolation}}}}}");
                roles.push(classify_expression_site(lines, index, &needle));
            }
        }
        sites.push((span, resolve_alias_role(&roles)));
    }

    sites
}

/// A comment line in the rendered output, which is documentation rather than
/// behaviour. Every backend echoes the author's expression beside the code
/// that uses it, and a scan that read those as hand-offs could never reach
/// zero.
fn line_is_prose(line: &str) -> bool {
    let code = line.trim_start();
    code.starts_with("//") || code.starts_with('*') || code.starts_with("/*")
}

/// One `{% set NAME = VALUE %}` occurrence, read by
/// [`crate::template_lexing::set_bindings`].
///
/// The parser moved there when the string-literal door needed the same
/// answer: a value can acquire its escaper at a binding, and a door that read
/// only the interpolation's own filter chain escaped it a second time.
type JinjaBinding<'a> = crate::template_lexing::SetBinding<'a>;

use crate::template_lexing::set_bindings as jinja_set_bindings;

/// Names bound to a value that carries the author's text, transitively.
///
/// A fixpoint, because a template is free to bind one alias from another —
/// and a scan that followed only one hop would lose the site at the second.
fn laundering_alias_names(bindings: &[JinjaBinding<'_>]) -> std::collections::BTreeSet<String> {
    let mut names: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    loop {
        let before = names.len();
        for binding in bindings {
            if names.contains(&binding.name) {
                continue;
            }
            let carries = mentions_model_expression(binding.value, MODEL_EXPRESSION_FIELDS)
                || names.iter().any(|n| mentions_name(binding.value, n));
            if carries {
                names.insert(binding.name.clone());
            }
        }
        if names.len() == before {
            return names;
        }
    }
}

/// Names that reach the rendered artifact, directly or through another
/// binding that does.
fn emitted_alias_names(
    lines: &[&str],
    bindings: &[JinjaBinding<'_>],
) -> std::collections::BTreeSet<String> {
    let mut emitted: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for line in lines.iter().copied() {
        if line_is_prose(line) {
            continue;
        }
        for interpolation in jinja_interpolations(line) {
            for binding in bindings {
                if mentions_name(interpolation, &binding.name) {
                    emitted.insert(binding.name.clone());
                }
            }
        }
    }
    loop {
        let before = emitted.len();
        for binding in bindings {
            if !emitted.contains(&binding.name) {
                continue;
            }
            for other in bindings {
                if mentions_name(binding.value, &other.name) {
                    emitted.insert(other.name.clone());
                }
            }
        }
        if emitted.len() == before {
            return emitted;
        }
    }
}

/// Whether @p text names @p name at a word boundary.
fn mentions_name(text: &str, name: &str) -> bool {
    if name.is_empty() {
        return false;
    }
    let bytes = text.as_bytes();
    let mut from = 0usize;
    while let Some(at) = text[from..].find(name) {
        let start = from + at;
        let end = start + name.len();
        let before_ok = start == 0 || {
            let c = bytes[start - 1] as char;
            !c.is_alphanumeric() && c != '_' && c != '.'
        };
        let after_ok = end == bytes.len() || {
            let c = bytes[end] as char;
            !c.is_alphanumeric() && c != '_'
        };
        if before_ok && after_ok {
            return true;
        }
        from = end;
    }
    false
}

/// One role for a binding judged at several places.
///
/// `EngineBound` first, because ONE hand-off makes the whole binding one.
/// `Unadjudicated` next, because an unknown destination is red by design and
/// must not be talked out of it by a sibling emission that happens to be
/// benign — rule the same shape as the unclassified list itself. The three
/// benign roles rank below both, and a binding with no emission at all cannot
/// reach here.
fn resolve_alias_role(roles: &[ExpressionSiteRole]) -> ExpressionSiteRole {
    for candidate in [
        ExpressionSiteRole::EngineBound,
        ExpressionSiteRole::Unadjudicated,
        ExpressionSiteRole::Inert,
        ExpressionSiteRole::Message,
    ] {
        if roles.contains(&candidate) {
            return candidate;
        }
    }
    ExpressionSiteRole::NativeEmission
}

/// Which of the roles this expression plays on `line`.
///
/// @p needle is the whole delimited span — `{{ … }}` or `{% set … %}` — so a
/// line search finds exactly what the scan is judging.
fn classify_expression_site(lines: &[&str], index: usize, needle: &str) -> ExpressionSiteRole {
    let line = lines[index];
    // A string literal carrying anything besides the interpolation is prose
    // with a value in it — a log line, an error message, a comment rendered
    // into the artifact. Checked FIRST because a message can sit on the very
    // same line as a hand-off.
    if expression_is_inside_prose(line, needle) {
        return ExpressionSiteRole::Message;
    }

    // ⚠ A template that NAMES the language is an unmigrated hand-off, not a
    // finished one. Spelling `ScriptSource::ecmascript(...)` inline answers
    // the question `--script-engine` exists to ask, so under the Lua target
    // that site would emit ECMAScript while everything around it emitted Lua —
    // the mixed artifact, arriving through a constructor instead of a string.
    // Measured 2026-08-28: the donedata param site did exactly this and read
    // as inert, because the callee on its line was the constructor.
    //
    // Both spellings, because both backends on this side of the seam have one:
    // C++ scopes with `::`, Kotlin with `.`.
    if line.contains("ScriptSource::ecmascript(")
        || line.contains("ScriptSource::lua(")
        || line.contains("ScriptSource.ecmascript(")
        || line.contains("ScriptSource.lua(")
    {
        return ExpressionSiteRole::EngineBound;
    }

    // A diagnostic macro ON THIS LINE is the site's own callee, and it beats
    // an engine entry point further up the window.
    //
    // ⚠ Nearness is the whole rule here, and it is what the window's "an
    // engine entry point anywhere in reach wins" could not express. Measured
    // 2026-09-14 in `actions/log.jinja2`: the error arm reports the
    // expression it FAILED to evaluate —
    // `SCE_LOG_ERROR("… {}", "{{ action.expr }}")` — three lines below the
    // `evaluateExpression` whose failure it is reporting. The window does not
    // stop at the emitted language's `} else {` (it stops at Jinja branches),
    // so the evaluate call was in reach and the report read as a second
    // hand-off. It is not one: nothing on that line evaluates anything.
    //
    // A line carrying BOTH still reads as a hand-off, because the check below
    // sees the same line and the tie goes to the engine — which is the case
    // the window's own rule was written for.
    let start = call_window_start(lines, index);
    let carries_diagnostic =
        line.contains('(') && DIAGNOSTIC_MACROS.iter().any(|name| line.contains(name));
    let engine_on_this_line = ENGINE_ENTRY_POINTS.iter().any(|entry| line.contains(entry));
    if carries_diagnostic && !engine_on_this_line {
        return ExpressionSiteRole::Message;
    }

    // The window: this line and the few above it, which is where a multi-line
    // call keeps its callee. An engine entry point anywhere in reach wins,
    // because a call that both logs and evaluates is still a hand-off.
    if lines[start..=index]
        .iter()
        .any(|l| ENGINE_ENTRY_POINTS.iter().any(|entry| l.contains(entry)))
    {
        return ExpressionSiteRole::EngineBound;
    }

    // A destination known not to evaluate. Checked AFTER the engine entry
    // points so a line carrying both is read as the hand-off it is, and over
    // the SAME window — `emitContentLiteral(` sits a line above its argument
    // exactly as `executeForeachWithActions(` does, and a one-line check here
    // would leave an adjudicated site reading as unjudged forever.
    if lines[start..=index]
        .iter()
        .any(|l| INERT_DESTINATIONS.iter().any(|inert| l.contains(inert)))
    {
        return ExpressionSiteRole::Inert;
    }

    // Outside every string literal on the line, so the backend's own compiler
    // reads it as a program fragment rather than an engine reading it as text.
    // Last of the positive answers, so a hand-off, an adjudicated destination
    // and a diagnostic each claim the site before this can. A value written
    // through the C or C++ literal door stands outside the template's quotes
    // because the door writes the quotes, or the characters of a text too long
    // for them: it is text in the artifact exactly as `"{{ … }}"` is.
    if !expression_is_inside_string_literal(line, needle) && !written_by_a_literal_door(needle) {
        return ExpressionSiteRole::NativeEmission;
    }
    ExpressionSiteRole::Unadjudicated
}

/// The filters that write a value as a complete C or C++ text expression — a
/// string literal while it fits one, the characters of its bytes past that
/// (`crate::filters::c_text_expression` and its siblings).
pub(crate) const LITERAL_DOOR_FILTERS: &[&str] =
    &["c_char_array_init", "c_text_expr", "cpp_text_expr"];

/// Whether `needle`, an interpolation, applies one of [`LITERAL_DOOR_FILTERS`]
/// last, to the whole value, as the template lexer reads a tag's filters.
fn written_by_a_literal_door(needle: &str) -> bool {
    LITERAL_DOOR_FILTERS
        .iter()
        .any(|filter| crate::template_lexing::applies_last_to_the_whole_value(needle, filter))
}

/// Where the callee search may start: [`CALL_WINDOW_LINES`] back, or the top
/// of this template branch, whichever is nearer.
fn call_window_start(lines: &[&str], index: usize) -> usize {
    let floor = index.saturating_sub(CALL_WINDOW_LINES);
    let mut start = index;
    while start > floor {
        let candidate = start - 1;
        if line_opens_a_branch(lines[candidate]) {
            return start;
        }
        start = candidate;
    }
    floor
}

/// Whether this line changes the template's branch context.
///
/// ⚠ Not "mentions a branch keyword". A branch a line OPENS AND CLOSES is
/// still one line of one arm: `target = {% if x %}_rt{% else %}"…"{% endif %},`
/// is a single argument of the call four lines above it, and treating it as a
/// boundary cut that call's own name out of reach — measured 2026-08-29 on
/// `kotlin/actions/send.kt.jinja2`, which left `HostSendRequest`'s `content`
/// argument reporting as a callee nobody had judged.
fn line_opens_a_branch(line: &str) -> bool {
    let mut opens = 0usize;
    let mut closes = 0usize;
    let mut switches = 0usize;
    let mut rest = line;
    while let Some(open) = rest.find("{%") {
        let after = &rest[open + 2..];
        let Some(close) = after.find("%}") else { break };
        let statement = after[..close]
            .trim()
            .trim_start_matches('-')
            .trim_end_matches('-')
            .trim_start();
        for keyword in JINJA_BRANCH_KEYWORDS {
            if !statement.starts_with(keyword) {
                continue;
            }
            if keyword.starts_with("end") {
                closes += 1;
            } else if *keyword == "else" || *keyword == "elif " {
                switches += 1;
            } else {
                opens += 1;
            }
            break;
        }
        rest = &after[close + 2..];
    }
    opens != closes || (switches > 0 && opens == 0)
}

/// Whether a `{% set %}` value composes a CALL in the emitted language.
///
/// The marker is a `(` inside one of the value's own quoted literals: that is
/// text going into the artifact, and a callee spelled there is this binding's
/// callee. A `(` outside the quotes belongs to the template — a filter's
/// argument list, or a parenthesised sub-expression — and says nothing about
/// where the value lands. `'evaluateSendContent(' ~ (x | f) ~ ')'` composes
/// one; `'"' ~ (x | f) ~ '"'` does not, and reading the filter's own
/// parentheses as a call painted the `<send>` XML arm red on 2026-08-29.
fn value_composes_a_call(value: &str) -> bool {
    let mut quote: Option<char> = None;
    for ch in value.chars() {
        match quote {
            None => {
                if ch == '\'' || ch == '"' {
                    quote = Some(ch);
                }
            }
            Some(open) => {
                if ch == open {
                    quote = None;
                } else if ch == '(' {
                    return true;
                }
            }
        }
    }
    false
}

/// Whether the expression sits inside a string literal of the emitted code.
///
/// A `{% set %}` span is never inside one: it is the template's own statement
/// syntax, and the quotes it carries are Jinja's, not the artifact's.
fn expression_is_inside_string_literal(line: &str, needle: &str) -> bool {
    if needle.starts_with("{%") {
        return true;
    }
    let Some(at) = line.find(needle) else {
        return false;
    };
    // An odd number of quotes before it means one opened and has not closed.
    !line[..at].matches('"').count().is_multiple_of(2)
}

/// Whether the expression sits in a string literal that also carries other
/// text.
///
/// `"{{ x }}"` is a value being passed. `"failed: {{ x }}"` is a sentence with
/// a value in it. The difference is whether anything else survives inside the
/// quotes once the expression is removed.
fn expression_is_inside_prose(line: &str, needle: &str) -> bool {
    if !expression_is_inside_string_literal(line, needle) {
        return false;
    }
    let Some(at) = line.find(needle) else {
        return false;
    };
    let before = &line[..at];
    let quote = before.rfind('"');
    let open = quote.map(|i| i + 1).unwrap_or(0);
    let after_start = at + needle.len();
    let close = line[after_start..]
        .find('"')
        .map(|i| after_start + i)
        .unwrap_or(line.len());
    let literal = &line[open..close];
    // ⚠ A C++ RAW string carries its own delimiters INSIDE the quotes, and
    // reading `(` and `)` as "other text in the literal" made every
    // `R"({{ var.content }})"` site report as prose. Measured 2026-08-29:
    // `scriptengine_helpers.jinja2` hands `<data>` inline content to
    // `evaluateExpression` in exactly that form, twice, and both read as log
    // lines — so a `--script-engine lua` artifact evaluated the author's
    // ECMAScript there while the `expr` arm beside it was lowered.
    let raw = quote.is_some_and(|i| line[..i].ends_with('R'));
    let literal = if raw {
        literal
            .strip_prefix('(')
            .and_then(|inner| inner.strip_suffix(')'))
            .unwrap_or(literal)
    } else {
        literal
    };
    // Whatever the literal holds besides this expression. Jinja control
    // blocks do not count — `{% if %}` around a value is still one value.
    let remainder: String = literal.replace(needle, "");
    let remainder = strip_jinja_statements(&remainder);
    !remainder.trim().is_empty()
}

/// Remove `{% … %}` blocks, which are structure rather than emitted text.
fn strip_jinja_statements(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    let mut rest = body;
    while let Some(open) = rest.find("{%") {
        out.push_str(&rest[..open]);
        match rest[open..].find("%}") {
            Some(close) => rest = &rest[open + close + 2..],
            None => return out,
        }
    }
    out.push_str(rest);
    out
}

/// Whether an interpolation reads one of the model's expression-bearing
/// fields, matched at a word boundary.
///
/// The boundary is not decoration: `trans.cond_cpp` is the NATIVELY LOWERED
/// guard — a C++ expression the script engine never sees — and a substring
/// test for `.cond` reports it as an unmigrated script site. Counting a
/// natively lowered guard as engine-bound would keep the seam's refusal
/// standing forever over sites that were never on the wrong side of it.
fn mentions_model_expression(interpolation: &str, fields: &[&str]) -> bool {
    fields.iter().any(|field| {
        let mut rest = interpolation;
        while let Some(at) = rest.find(field) {
            let after = &rest[at + field.len()..];
            let boundary = after
                .chars()
                .next()
                .is_none_or(|c| !c.is_alphanumeric() && c != '_');
            if boundary {
                return true;
            }
            rest = after;
        }
        false
    })
}

/// Every `{{ … }}` interpolation in a template body, without the braces.
///
/// Deliberately not a regex: an interpolation can hold a quoted string with
/// braces in it, and the migration scan above must not miss a site because
/// its filter chain happened to be spelled unusually. Scanning for the
/// delimiters answers the same question with no pattern to get wrong.
fn jinja_interpolations(body: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut rest = body;
    while let Some(open) = rest.find("{{") {
        let after = &rest[open + 2..];
        match after.find("}}") {
            Some(close) => {
                found.push(&after[..close]);
                rest = &after[close + 2..];
            }
            None => break,
        }
    }
    found
}

pub(crate) fn render_error(e: minijinja::Error) -> GenerateError {
    use std::error::Error;
    let mut msg = format!("Template render error: {e}");
    let mut source: Option<&dyn Error> = e.source();
    while let Some(cause) = source {
        msg.push_str(&format!("\n  caused by: {cause}"));
        source = cause.source();
    }
    if let Some(detail) = e.detail() {
        msg.push_str(&format!("\n  detail: {detail}"));
    }
    GenerateError::TemplateRender(msg)
}

// ── Mesh-rpc: who serves it ──────────────────────────────────────
//
// SCE_MESH.md §9.5 `<invoke type="sce:mesh-rpc">` is served on every
// backend, by one of two routes, so the former
// `reject_mesh_rpc_in_unsupported_lang` fail-fast gate is retired — no
// backend can reach its templates with a Mesh request it drops.
//
// - A backend whose embedded tree carries `templates/mesh/<lang>/` (C++)
//   generates its own `TransportRouter`, and its templates lower the
//   invoke into that router's `performMeshInvoke`.
// - Every other backend lowers it to a host-served invoke of the same
//   type (`host_processor_analyzer::lower_mesh`), which the host's Mesh
//   router runs through the runtime's dedicated mesh-rpc door — the
//   route §mesh-19 already gave `<send target="#peer">`.
//
// The gate had been kept, not retired the way `<sce:action>`'s was
// below, because ARCHITECTURE.md Principle 8 made C++-only Mesh a scope
// rule. §mesh-19's host router is the per-backend expansion that rule
// allows on demand; once it served requests as well as sends, the gate
// had nothing left to refuse, and a gate that cannot fire is a claim
// nothing checks.
//
// Removing it is the claim that a path exists, and it is paid for in
// `sce-build/tests/mesh_rpc_backend_contract.rs`: SCE_MESH.md §9.5's
// table (anchor `sce:mesh-rpc-backends`) names each backend's route, and
// the test holds every row to the template tree, to the lowering, and
// to the binary — each backend must generate §9.5's fixture, and a host
// route must say so on its manifest and carry the type in its output.

/// Whether `language` renders Mesh through a generated transport router:
/// its embedded tree carries `templates/mesh/<lang>/`.
pub(crate) fn mesh_templates_exist_for(language: Language) -> bool {
    let prefix = format!("mesh/{}/", language.feature_tree_subdir());
    crate::template_registry::EMBEDDED_TEMPLATES
        .iter()
        .any(|(name, _)| name.starts_with(&prefix))
}

/// The backends whose templates lower `datamodel="sce-static"`: a
/// variable as a native field, every expression through the Forge
/// expression lowerer (docs/SCE_ACCEPTED_SUBSET.md §2.15).
///
/// A backend joins this list in the commit that teaches its templates the
/// model. Until then the document is refused for it here, because the
/// alternative is worse than a refusal: every backend's templates read a
/// `<data>` as a script-engine variable, so an unlisted backend would hand
/// Forge-language expressions to Lua or QuickJS — a document evaluated in a
/// language it never declared, which is what the `datamodel` attribute
/// exists to prevent.
const STATIC_DATAMODEL_BACKENDS: &[Language] = &[
    Language::Kotlin,
    Language::Rust,
    Language::Cpp,
    Language::Go,
    Language::Python,
    Language::C11,
];

/// The backends that lower part of `datamodel="sce-static"` and refuse the rest by
/// name ([`crate::forge::static_lowering::StaticTarget::unsupported`]).
///
/// Apart from [`STATIC_DATAMODEL_BACKENDS`] for the reason `codegen_matrix`'s
/// `ships_in_part` keeps a backend apart from the ones that ship a kind: what is
/// asked of every backend that lowers the model — it generates every document the
/// others do, its scenarios are replayed, it holds every capability — is not yet
/// true of it, and a backend in the list above is held to all of it. A backend moves
/// to that list in the commit that lowers the last construct it refuses.
const STATIC_DATAMODEL_IN_PART: &[Language] = &[Language::Swift];

/// Whether `language` lowers `datamodel="sce-static"` whole: the answer
/// [`STATIC_DATAMODEL_BACKENDS`] gives, for a reader outside this module (the
/// backend parity check) that must ask the registry rather than restate it.
pub fn lowers_static_datamodel(language: Language) -> bool {
    STATIC_DATAMODEL_BACKENDS.contains(&language)
}

/// Whether `language` lowers part of `datamodel="sce-static"`
/// ([`STATIC_DATAMODEL_IN_PART`]).
pub fn lowers_static_datamodel_in_part(language: Language) -> bool {
    STATIC_DATAMODEL_IN_PART.contains(&language)
}

fn reject_static_datamodel_in_unsupported_lang(
    model: &SCXMLModel,
    language: Language,
) -> Result<(), GenerateError> {
    let accepted: Vec<Language> = STATIC_DATAMODEL_BACKENDS
        .iter()
        .chain(STATIC_DATAMODEL_IN_PART)
        .copied()
        .collect();
    reject_static_datamodel_outside(model, language, &accepted)?;
    // docs/adr/0163, "Amendment (2026-12-25)", A5: a backend that serves no JSON
    // object of no schema refuses a document that holds one by name, before it
    // asks what it lowers of the record that does.
    if let Some(refused) = crate::forge::json_object_lanes::refusal_in_statechart(model, language) {
        return Err(refused);
    }
    // docs/adr/0206, D7: a backend that opens no machine with an open value
    // refuses the document for that value before it asks anything of the
    // types the value bounds, which it could hold in no machine it opens.
    if let Some(refused) = crate::forge::open_value_lanes::refusal_in_statechart(model, language) {
        return Err(refused);
    }
    // A graph, or a statement over one, is refused by its name on a backend
    // that lowers none (docs/adr/0165, D7), before anything of the maps the
    // graph reads is asked of this backend.
    if !crate::forge::codegen_matrix::GRAPH_BACKENDS.contains(&language) {
        crate::forge::graph::unlowered(model, language.canonical_name())?;
    }
    // A call that lends an imported algorithm a map is refused for the call on
    // a backend that lowers no algorithm's map, the one refusal every such lane
    // asks first (docs/adr/0108, D6 item 2), before anything of the maps the
    // document holds is asked of this backend.
    // A call that takes a text or a byte string back from an imported
    // algorithm, or lends it a byte string, is refused for the call the same
    // way on a backend that lowers no such call, or not that one.
    let lends_maps = crate::forge::codegen_matrix::ALGORITHM_MAP_BACKENDS.contains(&language);
    let text_calls = crate::forge::static_lowering::TextCalls::of(Some(language));
    let lowers_every_text_call = text_calls == crate::forge::static_lowering::TextCalls::Every;
    if let Some(scope) = crate::forge::type_ctx::StaticScope::of(model)
        .filter(|_| !lends_maps || !lowers_every_text_call)
    {
        if !lends_maps {
            crate::forge::static_lowering::lent_map_unlowered(&scope, language.canonical_name())?;
        }
        crate::forge::static_lowering::text_call_unlowered(
            &scope,
            language.canonical_name(),
            text_calls,
        )?;
    }
    reject_static_invoke_idlocation_outside(model, language, STATIC_INVOKE_IDLOCATION_BACKENDS)?;
    // A composed value (docs/adr/0086) this backend does not lower is refused
    // by name before anything of the model is read, by the one decision keyed
    // by the lowering; the gate every route asked first let through only what
    // some backend lowers.
    crate::forge::event_schema_check::composed_uses_unlowered(
        model,
        crate::forge::event_schema_check::ComposedLowering::of(language),
    )
}

/// The backends that write the id a start of a child session is started under
/// to the `<invoke>`'s `idlocation` under `datamodel="sce-static"`
/// (docs/adr/0045). The others refuse it by name until their format-2 step.
const STATIC_INVOKE_IDLOCATION_BACKENDS: &[Language] = &[
    Language::Rust,
    Language::Kotlin,
    Language::Go,
    Language::Python,
    Language::Cpp,
    Language::C11,
    Language::Swift,
];

/// Refuse a `sce-static` document, or a child written in place in it at any
/// depth, whose child-session `<invoke>` names an `idlocation`, for a backend
/// `lowered` does not name. Asked of the document a run is given, so that
/// `check` refuses what `generate` refuses for a child it writes beside it,
/// rather than a run of a regeneration failing on the child alone.
fn reject_static_invoke_idlocation_outside(
    model: &SCXMLModel,
    language: Language,
    lowered: &[Language],
) -> Result<(), GenerateError> {
    if model.datamodel != crate::model::Datamodel::SceStatic || lowered.contains(&language) {
        return Ok(());
    }
    let children = model
        .inline_child_invokes()
        .into_iter()
        .filter_map(|invoke| invoke.inline_child.as_deref());
    for document in std::iter::once(model).chain(children) {
        if document.datamodel != crate::model::Datamodel::SceStatic {
            continue;
        }
        let mut states: Vec<_> = document.states.values().collect();
        states.sort_by_key(|state| state.document_order);
        for invoke in states.into_iter().flat_map(|state| state.invokes.iter()) {
            let child_session = matches!(
                invoke,
                crate::model::Invoke::Scxml(_) | crate::model::Invoke::Hybrid(_)
            );
            if child_session && !invoke.base().idlocation.is_empty() {
                return Err(GenerateError::unsupported_at(
                    format!(
                        "an <invoke idlocation> under datamodel=\"{}\" in '{}' has no {:?} \
                         lowering yet (lowered for: {})",
                        crate::model::Datamodel::SceStatic.as_str(),
                        document.name,
                        language,
                        lowered
                            .iter()
                            .map(|candidate| candidate.canonical_name())
                            .collect::<Vec<_>>()
                            .join(", "),
                    ),
                    invoke.base().source_location.clone(),
                ));
            }
        }
    }
    Ok(())
}

/// [`reject_static_datamodel_in_unsupported_lang`] against the backends `lowered`
/// names — what a test hands it, since every backend is on the list and the
/// refusal is what the next one to be added stands behind until its templates
/// learn the model.
fn reject_static_datamodel_outside(
    model: &SCXMLModel,
    language: Language,
    lowered: &[Language],
) -> Result<(), GenerateError> {
    if model.datamodel != crate::model::Datamodel::SceStatic || lowered.contains(&language) {
        return Ok(());
    }
    let served: Vec<&'static str> = lowered
        .iter()
        .map(|candidate| candidate.canonical_name())
        .collect();
    Err(GenerateError::unsupported_at(
        format!(
            "datamodel=\"{}\" in '{}' has no {:?} codegen path (lowered for: {})",
            crate::model::Datamodel::SceStatic.as_str(),
            model.name,
            language,
            if served.is_empty() {
                "no backend".to_string()
            } else {
                served.join(", ")
            },
        ),
        model.source_location.clone(),
    ))
}

// §scxml-G-7 `<sce:action>`: every backend (Rust, C++, C11, Kotlin, Go,
// Python) now lowers a native host action to a direct call on a generated host
// interface, so the former `reject_native_actions_in_unsupported_lang`
// fail-fast gate is retired — no backend can reach codegen with an
// un-lowerable `<sce:action>`.
//
// The refusal was never a design constraint. Validation had always been
// language-neutral (placement, argument shape and cross-call-site signature
// consistency are facts about the document), so the only thing missing was the
// per-language emit — which is why the refusal's own comment called it "purely
// a backend-coverage refusal". The typed-guard channel one node over had
// already walked the same path from Rust-only to six backends and retired its
// gate the same way.
//
// Removing it is the claim that a path exists, and a claim made by deleting
// something has to be paid for elsewhere. Here that is
// `sce-build/tests/native_action_backend_parity.rs` — which asserts that every
// backend emits an interface, a host seam and a call site for the same
// document, that the arg-bearing call is guarded by that backend's typed
// payload tag, and that the guard's OTHER arm answers with `error.execution` in
// one shared wording — plus the six runtime channels named on
// `sce-build/tests/fixtures/event_schema/statechart_native_action.scxml`, each
// driving a real host implementation and asserting the effects fired with the
// typed arguments the event carried.
//
// The fifth question was added on 2026-08-24 because the first four passed
// while the six disagreed about the arm nothing takes: five skipped in silence
// and Rust aborted through a `debug_assert!` that `--release` compiled away.
// Emitting the same guard is not the same as agreeing on what it guards
// against.

// §scxml-6.2.5: a host-declared Event I/O Processor lowers to a
// dispatch into a runtime registry, and a backend without one has
// nowhere for the emitted call to reach. Every backend parses and
// analyses the declaration happily — it rides on the model, which is
// language-agnostic — so the refusal has to be stated per backend.
//
// Refusing here rather than emitting is the whole point. The defect
// being repaid is a build that accepts a `<send type>` it cannot
// service and lets the failure surface hours later at run time;
// honouring a declaration on a backend with no registry would rebuild
// that defect one layer up, with the build now actively promising the
// send would be delivered.
//
// §scxml-6.2.5 host-served Event I/O Processor AND §scxml-6.4.1 host-run
// `<invoke>`: every backend (Rust, C++, C11, Go, Python, Kotlin) now lowers
// both declarations to a dispatch into a runtime registry, so both fail-fast
// gates — `reject_host_processors_in_unsupported_lang` and
// `reject_host_invokers_in_unsupported_lang`, and the shared
// `reject_declaration_in_unsupported_lang` they were built from — are retired.
//
// Their removal is the claim that a path exists, and a claim made by deleting
// something has to be paid for elsewhere. For the send half that is the
// per-backend `a_declared_type_emits_a_dispatch_for_*` tests and the six
// runtime channels. For the invoke half it is the six channels named on
// `sce-build/tests/fixtures/host_processor/statechart_host_invoker.scxml`,
// each asserting the four outcomes an invocation's LIFETIME can take: started
// with what the document wrote, cancelled when the state exits, cancelled once
// and only if it started, and reported when nobody ran it. The last two are
// the ones a configuration assertion cannot see — the machine looks correct
// whether or not the host was ever told to stop.
//
// The two were asked separately for as long as a backend had one registry and
// not the other, which C++ started and every other backend then repeated. That
// asymmetry is what ended here; the flags stay separate because the contracts
// are, not because the coverage differs.

/// The native-code prefixes a `cond` may carry, paired with the one
/// backend that lowers each.
///
/// `cpp:` is C++'s and `kt:` is Kotlin's: their templates branch on
/// `is_cpp_condition` / `is_kt_condition` and emit `cond_cpp_transformed`
/// / `cond_kt`, which are the *stripped* bodies. No other backend has
/// that branch.
const NATIVE_COND_PREFIXES: &[(&str, &str)] = &[("cpp:", "C++"), ("kt:", "Kotlin")];

/// The first `cond` in `model` carrying a native prefix this language
/// cannot lower.
/// The refused guard, the backend that owns its prefix, and **where it
/// was written**.
///
/// The position rides with the finding rather than being looked up
/// again later: only this walk knows which of the document's guards it
/// stopped on, and a second search for "the first `cpp:` cond" would be
/// a duplicate of the rule below that can disagree with it.
type UnlowerableCond = (String, String, Option<crate::forge::error::SourceLocation>);

fn first_unlowerable_native_cond(model: &SCXMLModel, language: &str) -> Option<UnlowerableCond> {
    fn scan_actions(actions: &[crate::model::Action], language: &str) -> Option<UnlowerableCond> {
        for action in actions {
            if let Some((cond, owner)) = unlowerable(&action.cond, language) {
                return Some((cond, owner, action.source_location.clone()));
            }
            for block in action.nested_blocks() {
                // The owning `<if>`'s position: an `<elseif>` records
                // none of its own, and the enclosing element is the
                // nearest thing the document actually wrote down.
                if let Some((cond, owner)) = block.cond.and_then(|cond| unlowerable(cond, language))
                {
                    return Some((cond, owner, action.source_location.clone()));
                }
                if let Some(hit) = scan_actions(block.actions, language) {
                    return Some(hit);
                }
            }
        }
        None
    }

    fn unlowerable(cond: &str, language: &str) -> Option<(String, String)> {
        NATIVE_COND_PREFIXES
            .iter()
            .find(|(prefix, owner)| cond.starts_with(prefix) && *owner != language)
            .map(|(_, owner)| (cond.to_string(), (*owner).to_string()))
    }

    // Every block of content, a `<history>`'s default transition at the
    // history's parent, and the guard of each transition.
    for block in model.content_blocks_in_document_order() {
        if let Some(transition) = block.transition() {
            if let Some((cond, owner)) = unlowerable(&transition.cond, language) {
                return Some((cond, owner, transition.source_location.clone()));
            }
        }
        if let Some(hit) = scan_actions(block.actions(), language) {
            return Some(hit);
        }
    }
    None
}

/// §scxml-3.13 native `cond`: a `cpp:` / `kt:` prefix names the language
/// the guard is written in, and only that language's backend has a
/// branch that strips the prefix and emits the body.
///
/// Every other backend used to accept the document and emit something
/// that cannot work, in one of two shapes, both silent:
///
/// * Rust, Go and C11 fall through to the else-branch that emits the
///   `cond` **verbatim** — a branch that is right for a guard which is
///   already a valid expression in the target language (`true`, `1 == 1`)
///   and produces `if cpp:hardware.hasPower() {`, which no compiler
///   accepts, for one that is not. `sce-codegen` reported success and
///   listed the artifact.
/// * Python has no else-branch and lowers the guard through the
///   ECMAScript frontend, which refuses `cpp:…` at the `:`. That
///   compiles, and the guard then raises `error.execution` and reads
///   false on every evaluation — a transition that can never be taken.
///
/// Refused here for the same reason `<sce:action>` is: a construct one
/// backend implements is a backend-axis gap, and the operator who picked
/// the wrong `--lang` should learn it from a diagnostic rather than from
/// a compiler or from a machine that quietly never moves.
fn reject_native_conditions_in_unsupported_lang(
    model: &SCXMLModel,
    language: &'static str,
) -> Result<(), GenerateError> {
    let Some((cond, owner, at)) = first_unlowerable_native_cond(model, language) else {
        return Ok(());
    };
    Err(GenerateError::unsupported_at(
        format!(
            "cond=\"{cond}\" in '{}' is a native {owner} guard and has no {language} \
             codegen path — a native cond is lowered only by the backend whose \
             language it names. Either generate this machine for that backend or \
             write the guard as an ECMAScript expression.",
            model.name
        ),
        at,
    ))
}

/// Refuse, on a backend whose core holds no person an instance acts for, a document that
/// reads one (`<scxml sce:principal>`, docs/adr/0116, D10), by the backend's name, before
/// anything of it is generated. A person is held by the core that binds the instances of an
/// open machine and nowhere else, so the backends that serve an instance's origin are the
/// ones that hold one.
fn reject_principal_in_unsupported_lang(
    model: &SCXMLModel,
    language: Language,
) -> Result<(), GenerateError> {
    if crate::host_processor_analyzer::serves_instance_origins(language) {
        return Ok(());
    }
    crate::forge::principal::refuse_backend(model, language.canonical_name())
}

/// Refuse, on a backend that reads no storage of a single place, a machine whose deployment
/// names one (`variables.<id>.storage`, `events.<event>.storage`; docs/adr/0086, section
/// 16.12, item 2), by the key and the backend's name, before anything of it is generated: a
/// key that is ignored would let a deployment believe what is not so. A C++ machine holds
/// each variable and each payload in the storage its deployment gives it; a Rust machine is
/// one type over one storage profile, and the others hold every value where their runtime
/// does.
fn reject_grown_places_in_unsupported_lang(
    model: &SCXMLModel,
    language: Language,
) -> Result<(), GenerateError> {
    match language {
        Language::Cpp => return Ok(()),
        Language::Rust
        | Language::Kotlin
        | Language::Go
        | Language::Python
        | Language::C11
        | Language::Swift => {}
    }
    let Some(key) = model.grown.named.first() else {
        return Ok(());
    };
    Err(GenerateError::unsupported(format!(
        "the deployment's `{key}` for the machine '{}' has no {} lowering: only a C++ machine \
         holds a variable or an event's payload in a storage of its own (docs/adr/0086, section \
         16.12). Remove the key, or generate the machine with `--lang cpp`",
        model.name,
        language.canonical_name(),
    )))
}

/// Refuse a storage the deployment names for the payload of an event whose data the C++
/// machine holds nowhere, since nothing its document writes reads it: `held` is the events it
/// holds the payload of ([`crate::forge::generator::CppEventPayload::held`]).
fn reject_storage_of_an_unheld_payload(
    model: &SCXMLModel,
    held: &std::collections::BTreeSet<String>,
) -> Result<(), GenerateError> {
    use crate::model::NamedPlace;
    let unheld = model.grown.named.iter().find(|place| match place {
        NamedPlace::Event(event) => !held.contains(event),
        NamedPlace::Variable(_) => false,
    });
    let Some(key) = unheld else {
        return Ok(());
    };
    Err(GenerateError::unsupported(format!(
        "the deployment's `{key}` chooses nothing for the machine '{}': nothing its document \
         writes reads the data of that event, so a C++ machine holds no payload of it \
         (docs/adr/0086, section 16.12). Remove the key",
        model.name,
    )))
}

/// Refuse a `<finalize>` whose body holds an element the script a generated machine runs for it
/// has no statement for, naming the element, its `<invoke>` and the backend.
///
/// Every backend runs a `<finalize>` as one script in the parent's script engine, `_event` bound
/// to the event the child sent, before it selects on that event
/// (`ScxmlInvokeInfo::finalize_content`), and the script is written from the body by
/// [`crate::parser::finalize_script`]. A `<raise>`, a `<send>`, a `<cancel>` or a `<foreach>`
/// has no statement in it, and a machine that ran the rest of the body would compile and not do
/// what the document says: what the body raises or sends would never reach a queue. A child an
/// `<invoke>` computes is started with no `<finalize>` at all, so any `<finalize>` that does
/// something is refused on one. The Interpreter runs the body as executable content, and
/// nothing here applies to it.
fn reject_unscripted_finalize(model: &SCXMLModel, language: Language) -> Result<(), GenerateError> {
    let mut states: Vec<&crate::model::State> = model.states.values().collect();
    states.sort_by_key(|state| state.document_order);
    for state in states {
        for invoke in &state.invokes {
            match invoke {
                crate::model::Invoke::Scxml(info) => {
                    if let Err(element) = crate::parser::finalize_script(&info.finalize_actions) {
                        return Err(GenerateError::unsupported_at(
                            format!(
                                "<{}> in the <finalize> of <invoke id=\"{}\"> in state '{}' has \
                                 no {} codegen path yet: a generated machine runs a <finalize> as \
                                 one script in its script engine, and that script has no \
                                 statement for the element, so what it does would never happen",
                                element.action_type,
                                info.common.base.invoke_id,
                                state.id,
                                language.canonical_name()
                            ),
                            element
                                .source_location
                                .clone()
                                .or_else(|| info.common.base.source_location.clone()),
                        ));
                    }
                }
                crate::model::Invoke::Hybrid(info) if info.finalizes() => {
                    return Err(GenerateError::unsupported_at(
                        format!(
                            "the <finalize> of <invoke id=\"{}\"> in state '{}' has no {} \
                             codegen path yet: a generated machine starts the child an <invoke> \
                             computes (by srcexpr, or by a <content expr>) with no <finalize>, so \
                             what it does would never happen",
                            info.common.base.invoke_id,
                            state.id,
                            language.canonical_name()
                        ),
                        info.common.base.source_location.clone(),
                    ));
                }
                _ => {}
            }
        }
    }
    Ok(())
}

/// Refuse, on a backend whose Mesh core serves no open machine, a document that
/// writes the origin of an instance of one as a `<send target>`,
/// `mesh://<machine>/<instance>` (docs/adr/0113, D2 and D7). Only the Rust host
/// core routes that address; a backend that lowered it as any other target would
/// emit a send that raises `error.execution` every time it runs, so the
/// document is refused by the backend's name instead, at the element that wrote
/// it. A `targetexpr` whose value is such an origin is not known here; the
/// runtime of every other backend answers it as a target it cannot address, and
/// a deployment with an open machine is refused on those backends whole
/// (`mesh/codegen-open-instances-unsupported`).
fn reject_instance_origins_in_unsupported_lang(
    model: &SCXMLModel,
    language: Language,
) -> Result<(), GenerateError> {
    if crate::host_processor_analyzer::serves_instance_origins(language) {
        return Ok(());
    }
    use crate::host_processor_analyzer::{instance_origin, instance_route};
    let mut written: Option<(String, Option<crate::forge::error::SourceLocation>)> = None;
    crate::host_processor_analyzer::walk_model_actions(model, &mut |_, action| {
        if written.is_some() || action.action_type != "send" {
            return;
        }
        // A written target, or a route a computed one is held to (`sce:targets`).
        if action.targetexpr.is_empty() && instance_origin(&action.target).is_some() {
            written = Some((
                format!("<send target=\"{}\">", action.target),
                action.source_location.clone(),
            ));
        } else if let Some(route) = action
            .targets
            .iter()
            .find(|entry| instance_route(entry).is_some() || instance_origin(entry).is_some())
        {
            written = Some((
                format!("<send sce:targets=\"... {route} ...\">"),
                action.source_location.clone(),
            ));
        }
    });
    // A Mesh request to one instance, `<invoke type="sce:mesh-rpc" src="mesh://m/i">`, before
    // or after it is lowered to the host's router.
    if written.is_none() {
        written = model.invokes.iter().find_map(|invoke| {
            let (src, at) = match invoke {
                crate::model::Invoke::MeshRpc(info) => {
                    (info.target.src_literal()?, &info.base.source_location)
                }
                crate::model::Invoke::Unsupported(info)
                    if info.invoke_type == crate::host_processor_analyzer::MESH_RPC_INVOKE_TYPE =>
                {
                    (info.src.as_str(), &info.base.source_location)
                }
                _ => return None,
            };
            instance_origin(src).map(|_| {
                (
                    format!("<invoke type=\"sce:mesh-rpc\" src=\"{src}\">"),
                    at.clone(),
                )
            })
        });
    }
    let Some((element, at)) = written else {
        return Ok(());
    };
    Err(GenerateError::unsupported_at(
        format!(
            "{element} in '{}' addresses an instance of an open machine by its origin, which the \
             {} Mesh core does not route (docs/adr/0113, D2 and D7). Generate this machine with \
             `--lang rust`, whose host core serves an open machine.",
            model.name,
            language.canonical_name()
        ),
        at,
    ))
}

/// Whether `language`'s machine keeps the door's tables of the handles its
/// host holds (docs/adr/0111, D3): the lanes whose runtime holds the table,
/// Rust's `sce_rust_runtime::host_handle` and C11's `sce/host_handle.h`, and
/// whose template writes the door over it. A lane joins in the change that
/// lands its door and the fixtures that drive it.
pub fn serves_host_handles(language: Language) -> bool {
    matches!(language, Language::Rust | Language::C11)
}

/// Refuse, on a backend whose machine keeps no table of host handles, a
/// document that declares a kind of one (docs/adr/0111, D3). A machine that
/// took the document's end events as any others would hold no entry for the
/// host to take and post no end, so the document is refused by the backend's
/// name, at the first declaration.
fn reject_host_handles_in_unsupported_lang(
    model: &SCXMLModel,
    language: Language,
) -> Result<(), GenerateError> {
    if serves_host_handles(language) {
        return Ok(());
    }
    let Some(first) = model.host_handles.first() else {
        return Ok(());
    };
    Err(GenerateError::unsupported_at(
        format!(
            "<sce:host-handle kind=\"{}\"> in '{}' declares a kind of handle its host holds, \
             and the {} machine keeps no table of host handles (docs/adr/0111, D3). Generate \
             this machine with `--lang rust` or `--lang c11`, whose door keeps one.",
            first.kind,
            model.name,
            language.canonical_name()
        ),
        first.source_location.clone(),
    ))
}

/// The lanes whose machine is lent a slot and lends it on (docs/adr/0111, D7):
/// whose runtime holds a view of a lent slot by a hold of the pool's book (Rust's
/// `sce_rust_runtime::portable::FrameBytes`, C11's `sce/lent_bytes.h`, and
/// C++'s `SCE::LentBytes` of the same header, docs/adr/0233, D9 step 2) and
/// whose templates write the member that holds one, the argument that lends it
/// and the drive that hands a lent-on link's frame to its coupling. A lane joins
/// in the change that lands those and the fixtures that drive them.
const LENT_LANES: &[Language] = &[Language::Rust, Language::Cpp, Language::C11];

/// Whether `language`'s machine is lent a slot and lends it on ([`LENT_LANES`]).
pub fn serves_lent(language: Language) -> bool {
    LENT_LANES.contains(&language)
}

/// Refuse, on a backend whose machine holds no view of a lent slot, a document
/// that is lent one (docs/adr/0111, D7): an imported event schema's field that
/// says `sce:lent="true"`, or an `<sce:arg lent="true">`. Such a machine would
/// hold the bytes or a copy of them, which is the copy the document asked not
/// to make, so the document is refused by the backend's name.
fn reject_lent_in_unsupported_lang(
    model: &SCXMLModel,
    language: Language,
) -> Result<(), GenerateError> {
    if serves_lent(language) || !crate::forge::lent::lends(model) {
        return Ok(());
    }
    let lanes: Vec<String> = LENT_LANES
        .iter()
        .map(|lane| format!("`--lang {}`", lane.canonical_name()))
        .collect();
    Err(GenerateError::unsupported_at(
        format!(
            "'{}' is lent a slot of a pool, which it lends on to its host by a view that holds \
             the slot (docs/adr/0111, D7), and the {} machine holds no such view. Generate this \
             machine with a lane that does: {}.",
            model.name,
            language.canonical_name(),
            if lanes.is_empty() {
                "none does yet".to_string()
            } else {
                lanes.join(" or ")
            }
        ),
        model.source_location.clone(),
    ))
}

/// Refuse, on the C11 lane, an event whose schema holds a byte string lent on
/// beside a text (docs/adr/0111, D7). A C11 machine holds a text of an event's
/// data as a pointer to its host's storage, which the typed raise of any other
/// event copies into the event's JSON and the machine reads back where it takes
/// the event; an event that holds a slot lent on has no JSON, so its queued
/// entry would point at storage its host is free to change once the raise
/// returns. Refused by the field's name.
fn reject_lent_beside_a_text_in_c11(model: &SCXMLModel) -> Result<(), GenerateError> {
    use crate::forge::model::{EntryType, SceType};
    let schemas = model.entry_event_schemas();
    for event in crate::forge::lent::lent_fields(model).into_keys() {
        let Some(schema) = schemas.get(&event) else {
            continue;
        };
        if let Some(text) = schema.fields.iter().find(|f| {
            matches!(
                f.sce_type,
                EntryType::Scalar(SceType::String)
                    | EntryType::Optional {
                        elem: SceType::String
                    }
            )
        }) {
            return Err(GenerateError::unsupported_at(
                format!(
                    "'{}' is lent a slot by the event {event}, whose field '{}' is a text: a C11 \
                     machine holds a text of an event's data as a pointer to its host's storage, \
                     which an event that holds a slot lent on writes no copy of (docs/adr/0111, \
                     D7). Declare the field as bytes, or as a text of a schema of its own event.",
                    model.name, text.id
                ),
                model.source_location.clone(),
            ));
        }
    }
    Ok(())
}

/// Whether `language`'s machine keeps the tables of the instances of the links
/// it imports and serves the dials it asks for (docs/adr/0111, D1): the lanes
/// whose runtime holds the table, Rust's `sce_rust_runtime::link_table` and
/// C11's `sce/link_table.h`, which the C++ machine includes as it is
/// (docs/adr/0233, D5), and whose template writes the table's entries over it.
/// A lane joins in the change that lands its table and the fixtures that drive
/// it; what a lane does not print yet it refuses by name
/// (`crate::forge::link_cpp`, docs/adr/0233, D7).
pub fn serves_links(language: Language) -> bool {
    matches!(language, Language::Rust | Language::Cpp | Language::C11)
}

/// Refuse, on a backend whose machine keeps no table of a link's instances, a
/// document that imports a link (docs/adr/0111, D1). A machine that took a
/// dial's completion as any other host-run completion would hold a handle no
/// table minted, so the document is refused by the backend's name, at the
/// first import.
fn reject_links_in_unsupported_lang(
    model: &SCXMLModel,
    language: Language,
) -> Result<(), GenerateError> {
    // A dial of a document read without its imports names a link no table was
    // made for, whatever the lane.
    if model.link_kinds.is_empty() {
        if let Some((info, dial)) = model.link_dials().next() {
            return Err(GenerateError::unsupported_at(
                format!(
                    "<invoke type=\"{}\" id=\"{}\"> dials the link '{}', which was not read, so \
                     the build has no table to mint its handle in: read the document with its \
                     imports (docs/adr/0111, D1)",
                    crate::forge::link_dial::LINK_DIAL_TYPE,
                    info.base.invoke_id,
                    dial.link
                ),
                info.base.source_location.clone(),
            ));
        }
    }
    if serves_links(language) {
        // A dial is a host-run invocation of the type SCE reserves for it, which
        // `declare_host_surfaces` marks served wherever a document asks for one.
        // A model no entry point declared would be written as a machine that
        // starts no dial and hands its dialer nothing, so it is refused by the
        // dial's id instead.
        if let Some((info, _)) = model.link_dials().find(|(info, _)| !info.host_served) {
            return Err(GenerateError::unsupported_at(
                format!(
                    "<invoke type=\"{}\" id=\"{}\"> is a dial no host serves: the model was \
                     written without `host_processor_analyzer::declare_host_surfaces`, which \
                     serves every dial a document asks for (docs/adr/0111, D1)",
                    crate::forge::link_dial::LINK_DIAL_TYPE,
                    info.base.invoke_id,
                ),
                info.base.source_location.clone(),
            ));
        }
        return Ok(());
    }
    let Some(first) = model.link_kinds.first() else {
        return Ok(());
    };
    Err(GenerateError::unsupported_at(
        format!(
            "<sce:import kind=\"link\" as=\"{}\"> in '{}' imports a link whose instances the \
             machine keeps a table of, and the {} machine keeps no such table (docs/adr/0111, \
             D1). Generate this machine with `--lang rust`, `--lang c11` or `--lang cpp`, \
             whose runtime keeps one.",
            first.alias,
            model.name,
            language.canonical_name()
        ),
        first.line.map(|line| crate::forge::error::SourceLocation {
            file: model
                .source_location
                .as_ref()
                .map(|at| at.file.clone())
                .unwrap_or_default(),
            line: Some(line),
            col: None,
        }),
    ))
}

/// The first `cond` that would reach a backend's constant-fold arm while
/// not actually being constant.
///
/// ⚠ Every `<if>` template ends in an arm that prints the author's `cond`
/// as a comment and emits `if (true)` / `if (false)` from
/// `cond_constant`. That arm is correct for a cond the frontend decided
/// (`cond="1"`), and **silently wrong for one it could not**: an
/// unrecognised `cond` has `cond_constant == None`, which the arm renders
/// as `false`. The branch body becomes dead code and any `<else>` beside
/// it runs unconditionally.
///
/// That is exactly how `<if cond="cpp:…">` failed until the native arm
/// was added (2026-09-16): the admission landed on `<transition>` and the
/// second door already had a fallback, so nothing said anything. Adding
/// the arm fixes the case; this check is what makes the NEXT one loud —
/// a new prefix, or a new cond kind, that some template has no arm for.
fn first_silently_folded_cond(model: &SCXMLModel) -> Option<UnlowerableCond> {
    fn unlowered(
        cond: &str,
        constant: Option<bool>,
        pure_in: bool,
        native: bool,
        model: &SCXMLModel,
    ) -> bool {
        // The arms a cond can legitimately reach, in the order the
        // templates branch on them.
        !cond.trim().is_empty()
            && !native
            && !pure_in
            && !model.needs_script_engine
            && constant.is_none()
    }

    fn scan_actions(
        actions: &[crate::model::Action],
        model: &SCXMLModel,
    ) -> Option<UnlowerableCond> {
        for action in actions {
            if unlowered(
                &action.cond,
                action.cond_constant,
                action.is_pure_in_predicate,
                action.cond_is_native(),
                model,
            ) {
                return Some((
                    action.cond.clone(),
                    "<if>".to_string(),
                    action.source_location.clone(),
                ));
            }
            // Through `nested_blocks`, which is the single definition of
            // what lies inside an action (row S1 of the NL→IR closure
            // ledger). Reading the branch list directly here re-opened
            // that row, and the ledger caught it before the commit.
            for block in action.nested_blocks() {
                if let Some(cond) = block.cond {
                    if unlowered(
                        cond,
                        block.cond_constant,
                        block.cond_is_pure_in,
                        block.cond_is_native,
                        model,
                    ) {
                        return Some((
                            cond.to_string(),
                            "<elseif>".to_string(),
                            action.source_location.clone(),
                        ));
                    }
                }
                if let Some(hit) = scan_actions(block.actions, model) {
                    return Some(hit);
                }
            }
        }
        None
    }

    // Every block of content, the `<initial>`'s and each `<history>`'s
    // default transition's included.
    for block in model.content_blocks_in_document_order() {
        if let Some(hit) = scan_actions(block.actions(), model) {
            return Some(hit);
        }
    }
    None
}

/// Refuse a `cond` no template arm can lower, rather than folding it to
/// `false` — see [`first_silently_folded_cond`].
fn reject_silently_folded_conds(model: &SCXMLModel) -> Result<(), GenerateError> {
    // A `sce-static` condition reaches the native arm by construction: a
    // backend that lowers the model rewrites every one into it
    // (`crate::forge::static_lowering`), and one that does not refused the
    // document before this runs (`reject_static_datamodel_in_unsupported_lang`).
    if model.datamodel == crate::model::Datamodel::SceStatic {
        return Ok(());
    }
    let Some((cond, site, at)) = first_silently_folded_cond(model) else {
        return Ok(());
    };
    Err(GenerateError::unsupported_at(
        format!(
            "cond=\"{cond}\" on {site} in '{}' reaches no lowering arm: it is not a \
             native guard, not an In() predicate, not a constant, and this machine \
             declares no script engine. Emitting it would print `if (false)` and run \
             any else-branch unconditionally, so generation stops here instead.",
            model.name
        ),
        at,
    ))
}

/// The backend that can emit `action`'s body, when the body is not
/// ECMAScript — the [`NATIVE_COND_PREFIXES`] question for `<script>`.
///
/// A `<script><cpp>…</cpp></script>` body is C++ source and a
/// `<script><kt>…</kt></script>` body is Kotlin source; the parser
/// records which by setting `is_cpp_function` / `is_kt_function`, and
/// only those two backends have a branch that emits the body as code.
///
/// A function rather than the table its `cond` sibling uses, because the
/// discriminator here is a field on the action rather than a prefix on a
/// string: there is no data to tabulate.
fn native_script_owner(action: &crate::model::Action) -> Option<&'static str> {
    if action.action_type != "script" {
        return None;
    }
    if action.is_cpp_function {
        return Some("C++");
    }
    if action.is_kt_function {
        return Some("Kotlin");
    }
    None
}

/// The first `<script>` in `model` written in a language this backend
/// cannot emit.
fn first_unlowerable_native_script(
    model: &SCXMLModel,
    language: &str,
) -> Option<(String, Option<crate::forge::error::SourceLocation>)> {
    type Hit = (String, Option<crate::forge::error::SourceLocation>);

    fn owner(action: &crate::model::Action, language: &str) -> Option<Hit> {
        native_script_owner(action)
            .filter(|owner| *owner != language)
            .map(|owner| (owner.to_string(), action.source_location.clone()))
    }

    fn scan(actions: &[crate::model::Action], language: &str) -> Option<Hit> {
        for action in actions {
            if let Some(hit) = owner(action, language) {
                return Some(hit);
            }
            for block in action.nested_blocks() {
                if let Some(hit) = scan(block.actions, language) {
                    return Some(hit);
                }
            }
        }
        None
    }

    // Every block of content, a `<history>`'s default transition at the
    // history's parent.
    for block in model.content_blocks_in_document_order() {
        if let Some(hit) = scan(block.actions(), language) {
            return Some(hit);
        }
    }
    None
}

/// A native `<script>`: the same rule
/// [`reject_native_conditions_in_unsupported_lang`] enforces for `cond`,
/// for the element one node over.
///
/// The two had drifted. A native `cond` was refused on the backends that
/// cannot lower it; a native `<script>` was not, and the four backends
/// that run the datamodel on Lua piped its C++ body straight through the
/// ECMAScript frontend. That produced a Lua chunk calling
/// `aim.onDisabled()` on a session where `aim` is a C++ object and no Lua
/// value at all — nil, at run time, with `sce-codegen` reporting success.
///
/// Found by giving the frontend the document's declarations: `aim` is
/// declared by `<sce:context>` for the C++ backend and by nothing for the
/// others, so the refusal that had been invisible became a message. The
/// message is right and the lowering is what was wrong.
fn reject_native_scripts_in_unsupported_lang(
    model: &SCXMLModel,
    language: &'static str,
) -> Result<(), GenerateError> {
    let Some((owner, at)) = first_unlowerable_native_script(model, language) else {
        return Ok(());
    };
    Err(GenerateError::unsupported_at(
        format!(
            "<script><{}>…</{}></script> in '{}' is a native {owner} body and has no \
             {language} codegen path — a native script is lowered only by the backend \
             whose language it names. Either generate this machine for that backend or \
             write the script as ECMAScript.",
            if owner == "C++" { "cpp" } else { "kt" },
            if owner == "C++" { "cpp" } else { "kt" },
            model.name
        ),
        at,
    ))
}

// EventSchema MCU native lowering: every backend
// (Rust, C11, C++, Kotlin, Go, Python) now lowers a typed `_event.data`
// transition guard to a script-engine-free native comparison, so the former
// `reject_typed_native_guard_unsupported` fail-fast gate is retired — no
// backend can reach codegen with an un-lowerable typed guard.

// ── §16.5 L3500 barrier-timeout observability gate ────────────────
//
// A deploy.yaml `barrier_timeout_ms:` on a Root partition is a signal
// that the author wants to **observe** the `error.communication`
// (reason `parallelBarrierTimeout`) raise when regions fail to
// converge in time. If the author's SCXML carries no transition for
// `error.communication`, the raised event falls into the default
// microstep path and is silently discarded — the knob is set but has
// no observable consequence, the `feedback_silently_broken_hooks`
// anti-pattern verbatim. Refuse at codegen instead so the gap
// surfaces with the SCXML in hand rather than as a post-deploy
// observation that "the timeout does nothing".
//
// The check is local to the machine currently being codegen'd. A
// distributed `<parallel>` whose Root lives in a different machine
// has `partition_barrier_timeouts` empty here (only Root-owning
// machines carry an entry); NonRoot machines never reach this gate.
fn reject_barrier_timeout_without_handler(model: &SCXMLModel) -> Result<(), GenerateError> {
    if model.partition_barrier_timeouts.is_empty() {
        return Ok(());
    }
    if model.events.contains("error.communication") {
        return Ok(());
    }
    let parallels: Vec<String> = model.partition_barrier_timeouts.keys().cloned().collect();
    // The first `<parallel>` the message names. This rejection is
    // about that element carrying a `barrier_timeout_ms:` the document
    // cannot observe, so it belongs on the element rather than on the
    // document — the anchor a reader wants is whichever spec paragraph
    // governs that region.
    let at = parallels
        .first()
        .and_then(|id| model.states.get(id))
        .and_then(|state| state.source_location.clone());
    Err(GenerateError::unsupported_at(
        format!(
            "machine '{}' declares `barrier_timeout_ms:` on a Root partition \
             for <parallel id=\"{}\"> but the SCXML has no transition for \
             event `error.communication`. SCE_MESH.md §16.5 raises \
             `error.communication` (reason parallelBarrierTimeout) when \
             the barrier elapses — without a transition the raise is \
             silently discarded and the timeout has no observable effect. \
             Add a `<transition event=\"error.communication\">` handler \
             (optionally guarded on `_event.data.reason == \
             'parallelBarrierTimeout'`) or drop `barrier_timeout_ms:` \
             from the partition declaration.",
            model.name,
            parallels.join(", ")
        ),
        at,
    ))
}

// ── §16.4 / §16.7 liveness observability gate ────────────────────
//
// Symmetric to `reject_barrier_timeout_without_handler` for the
// liveness raise paths. `deploy.yaml`'s `liveliness:` block drives
// two §16.7 rows that both surface as `error.communication`:
//   - row 8 `peerPartitioned` — fires on DROP of a machine-level
//     `sce/live/<machine>` token, i.e. on every machine that
//     declares `liveliness:` regardless of partitioning.
//   - row 13 `regionPartitioned` — fires on DROP of a partition
//     token `sce/live/<machine>/<partition>` — partitioned machines
//     only.
// Without a matching `<transition event="error.communication">`
// either raise sinks into the default microstep path and is
// silently discarded, which is exactly the
// `feedback_silently_broken_hooks` anti-pattern. A single gate
// covers both rows because the model flag is set whenever the
// machine declares `liveliness:` — there is no `liveliness:` shape
// that produces row 13 without also authorizing row 8.
fn reject_liveliness_without_handler(model: &SCXMLModel) -> Result<(), GenerateError> {
    if !model.machine_liveliness_opt_in {
        return Ok(());
    }
    if model.events.contains("error.communication") {
        return Ok(());
    }
    Err(GenerateError::unsupported_at(
        format!(
            "machine '{}' declares `liveliness:` but the SCXML has no \
             transition for event `error.communication`. SCE_MESH.md \
             §16.4 / §16.7 rows 8 and 13 raise `error.communication` \
             (reason peerPartitioned or regionPartitioned) when a \
             peer's Zenoh liveliness token drops — without a transition \
             the raise is silently discarded and the signal has no \
             observable effect. Add a `<transition \
             event=\"error.communication\">` handler (optionally guarded \
             on `_event.data.reason`) or drop `liveliness:` from the \
             machine declaration.",
            model.name
        ),
        // The `<scxml>` root, and this one is genuinely document-scoped
        // rather than a fallback: what is wrong is that the document
        // declares NO handler anywhere, so no inner element is the
        // subject. Pointing at an arbitrary inner node would be the
        // confident-wrong-anchor failure `with_enclosing_anchor` warns
        // about — the root is the innermost node that actually encloses
        // an absence.
        model.source_location.clone(),
    ))
}

// ── Rust generator ───────────────────────────────────────────────

/// Caller-facing knobs for the statechart Rust codegen. Defaults
/// reproduce the pre-options behaviour byte-for-byte (std build, no
/// extra derives), so every caller routing through [`generate`] is
/// unaffected.
#[derive(Default, Clone, Debug)]
pub struct StatechartCodegenOptions {
    /// `no_std` codegen mode (SCE Protocol-Synthesis RFC §synth-5-J-2): emits
    /// `#![no_std]` at the crate root and switches
    /// `parent_external_queue` + microstep `HashSet` to heapless
    /// variants. Default `false` keeps std-coupled output for the
    /// existing 200+ AOT W3C fixtures byte-identical.
    pub no_std: bool,
    /// Extra derive arguments appended verbatim to the generated
    /// `{machine}State` enum (e.g. `"serde::Serialize"`,
    /// `"my_crate::MyStateDerive"`). Deduped against the SSOT
    /// defaults ([`crate::rust_derive_policy::RustDeriveCategory::StatechartState`]).
    /// Empty ⇒ no change. The consuming crate must have the named
    /// traits / derive-macros in scope; SCE forwards the paths
    /// unresolved and takes on no dependency for them.
    pub state_extra_derives: Vec<String>,
    /// As above, for the generated `{machine}Event` enum
    /// ([`crate::rust_derive_policy::RustDeriveCategory::StatechartEvent`]).
    pub event_extra_derives: Vec<String>,
    /// Event I/O Processor `type` values the calling host serves
    /// (§scxml-6.2.5 makes the identifier extensible). The library
    /// equivalent of `sce-codegen --host-processor`.
    ///
    /// A `<send>` naming one of these lowers to a dispatch into
    /// `sce_rust_runtime::EngineState::register_event_processor`'s registry instead of the
    /// §scxml-6.2 `error.execution` refusal. Empty ⇒ unchanged
    /// behaviour, which is why the default reproduces every existing
    /// caller byte-for-byte.
    ///
    /// Honoured by every backend. It was Rust-only, with
    /// `reject_host_processors_in_unsupported_lang` refusing the other
    /// five by name so a declaration could not have the build promise a
    /// delivery nothing performs; all six grew a registry and that gate
    /// retired — see the note above, which this line contradicted until
    /// 2026-08-24. What pays for the deletion is the per-backend
    /// `a_declared_type_emits_a_dispatch_for_*` tests and the six runtime
    /// channels.
    pub host_processor_types: Vec<String>,
    /// `<invoke type="...">` values the calling host can run
    /// (§scxml-6.4.1 leaves the invokable set to the platform). The
    /// library equivalent of `sce-codegen --host-invoker`.
    ///
    /// Separate from [`Self::host_processor_types`] because they are
    /// separate contracts; see that field. Empty ⇒ unchanged behaviour.
    pub host_invoker_types: Vec<String>,
    /// docs/adr/0086, section 16.3: the `platform.class` the machine is
    /// generated for where no deployment is given, which chooses where a Rust
    /// machine keeps its collections (`Inline` on `mcu` and with none,
    /// `Heap` on `ap`). The library equivalent of `sce-codegen generate
    /// --platform-class`. A deployment that places the machine states its
    /// class itself ([`crate::apply_deploy_model_mutations`]), and is what is
    /// read where both are given.
    pub platform_class: Option<crate::mesh::deploy::PlatformClass>,
}

/// Generate Rust code from an analyzed SCXMLModel (filesystem-based).
///
/// See [`StatechartCodegenOptions::no_std`] for the `no_std` toggle.
/// Thin delegate over [`generate_with_options`] for callers that only
/// need the `no_std` knob (the `--no-std` CLI flag, the AOT harness).
pub fn generate(
    model: &SCXMLModel,
    template_dir: &Path,
    no_std: bool,
) -> Result<String, GenerateError> {
    generate_with_options(
        model,
        template_dir,
        &StatechartCodegenOptions {
            no_std,
            ..Default::default()
        },
    )
}

/// Generate Rust code from an analyzed SCXMLModel (filesystem-based),
/// with full [`StatechartCodegenOptions`]. This is the base entry;
/// [`generate`] delegates here. Downstream consumers that need to
/// inject extra derives on the generated `State` / `Event` enums
/// (serde, an a11y / RPC-introspect proc-macro derive) route through
/// [`crate::compile_scxml_with_derives`], which reaches this via
/// [`crate::compile_scxml_lang_typed_with_section`].
pub fn generate_with_options(
    model: &SCXMLModel,
    template_dir: &Path,
    options: &StatechartCodegenOptions,
) -> Result<String, GenerateError> {
    generate_rust_within(
        model,
        template_dir,
        options,
        &RustBounds::of(model),
        &crate::forge::extern_unit::ExternUnits::default(),
    )
}

/// The sizes a Rust machine's buffers are given: what the microstep holds
/// (ADR 0056) and the longest id a `<send>` is sent under (ADR 0050).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RustBounds {
    microstep: crate::microstep_bounds::MicrostepBounds,
    send_id: usize,
}

impl RustBounds {
    /// The bounds of `model` as the Rust backend renders it, after the mesh
    /// lowering every Rust render applies.
    pub fn of(model: &SCXMLModel) -> Self {
        let lowered = crate::host_processor_analyzer::lower_mesh(model, Language::Rust);
        RustBounds {
            microstep: crate::microstep_bounds::MicrostepBounds::of(&lowered),
            send_id: crate::send_id_bound::send_id_max_bytes(&lowered),
        }
    }
}

/// A number a Rust machine's tables hold as a `u16`, or the refusal that
/// names what it counts (docs/adr/0064).
fn rust_table_number(count: usize, what: &str) -> Result<u16, GenerateError> {
    u16::try_from(count).map_err(|_| {
        GenerateError::unsupported(format!(
            "the document needs {count} {what}, and a Rust machine's tables number at most {} \
             (a u16 each, docs/adr/0064)",
            u16::MAX
        ))
    })
}

/// An optional id of the runtime's tables as the Rust expression a row holds it
/// in: `None`, or `Some(<id_type>(<number>))`. Written here rather than in the
/// template, so a row's text is one value and the template asks nothing of it.
fn rust_optional_id(id_type: &str, id: Option<u16>) -> String {
    match id {
        Some(number) => format!("Some({id_type}({number}))"),
        None => "None".to_string(),
    }
}

/// The named events of a Rust machine, in the order its event enum numbers
/// them; the null event is numbered after the last (docs/adr/0068). The
/// template declares the enum, its `ID_<variant>` numbers, `EVENTS`, the name
/// tables and the tables' `error_events` from this list, and the selection
/// rows are made from it (docs/adr/0127), so what is numbered and what the
/// rows are made from are one list.
///
/// The order is the one the template's `sort` filter gave the events before
/// the list was made here, so no machine's numbers moved: the names compared
/// with their ASCII letters folded to lower case, and names that compare equal
/// so in the set's own order, by a stable sort.
pub fn rust_numbered_events(model: &SCXMLModel) -> Vec<&str> {
    let mut events: Vec<&str> = model.events.iter().map(String::as_str).collect();
    events.sort_by_key(|name| name.to_ascii_lowercase());
    events
}

/// The journals the states of `model` take (docs/adr/0243, D5), each by its name with the ids of
/// the states whose `sce:takes` names it, in document order: what a policy's `TAKES` lists. In
/// the order of the journals' names; empty for a document whose states name none.
fn takes_table(model: &SCXMLModel) -> Vec<(String, Vec<String>)> {
    let mut states: Vec<&crate::model::State> = model
        .states
        .values()
        .filter(|state| !state.takes.is_empty())
        .collect();
    states.sort_by_key(|state| state.document_order);
    let mut table: std::collections::BTreeMap<String, Vec<String>> =
        std::collections::BTreeMap::new();
    for state in states {
        for journal in &state.takes {
            table
                .entry(journal.clone())
                .or_default()
                .push(state.id.clone());
        }
    }
    table.into_iter().collect()
}

/// The journals for whose entries the calls of `model` are made (`sce:for`, docs/adr/0243, D6),
/// each once, in the order of their names: what a policy's `CARRIES` lists.
fn carried_journals(model: &SCXMLModel) -> std::collections::BTreeSet<String> {
    crate::forge::standard_host::host_invokes(model)
        .filter_map(|info| info.seam_call.as_deref())
        .filter_map(|call| call.made_for.clone())
        .collect()
}

/// What a Rust machine's template writes its tables from (docs/adr/0064): the
/// rows [`crate::document_tables::DocumentTables::of`] computes for `model`, in
/// the order the runtime numbers them, the sizes its buffers take from
/// `bounds`, the `TransitionId` of each written transition by its source
/// state and its index there (`written`), the walk its microsteps form
/// their sets by, with the entry rows the row walk reads (docs/adr/0125), the
/// events its enum numbers (`events`, [`rust_numbered_events`]) and what
/// enables each transition, as numbers of those events (`selection`,
/// docs/adr/0127).
///
/// The rows are `model`'s own; the sizes are `bounds`, which a product line
/// gives every variant from the whole document (ADR 0057 §9), so that a
/// variant's buffers and the numbers its tables state are the same.
fn rust_tables(
    model: &SCXMLModel,
    bounds: &crate::microstep_bounds::MicrostepBounds,
) -> Result<serde_json::Value, GenerateError> {
    use crate::document_tables::{
        DocumentTables, PathStep, StateKind, TargetRef, TransitionOrigin,
    };

    let tables = DocumentTables::of(model).map_err(|refusal| {
        GenerateError::unsupported(format!("the Rust machine's tables: {refusal}"))
    })?;
    // The event enum's `Null` is numbered after every event the document
    // names, so it too is a `u16`.
    let events = rust_numbered_events(model);
    rust_table_number(events.len(), "events before its null event")?;
    let max_configuration = rust_table_number(bounds.configuration, "states in one configuration")?;
    let max_enabled = rust_table_number(bounds.enabled, "transitions in one selection")?;
    let max_history_defaults =
        rust_table_number(bounds.history_defaults, "history defaults in one microstep")?;
    let max_walk = rust_table_number(bounds.entry_walk, "steps of the entry walk")?;

    let id_of_state = |number: u16| tables.states[usize::from(number)].id.as_str();
    let states: Vec<serde_json::Value> = tables
        .states
        .iter()
        .map(|row| {
            // The variant of the runtime's `StateKind` of the same name.
            let kind = match row.kind {
                StateKind::Atomic => "Atomic",
                StateKind::Compound => "Compound",
                StateKind::Parallel => "Parallel",
                StateKind::Final => "Final",
            };
            serde_json::json!({
                "id": row.id,
                "parent": rust_optional_id("StateId", row.parent),
                "kind": kind,
                "last_descendant": row.last_descendant,
                "initial": rust_optional_id("TransitionId", row.initial),
            })
        })
        .collect();
    let histories: Vec<serde_json::Value> = tables
        .histories
        .iter()
        .map(|row| {
            serde_json::json!({
                "id": row.id,
                "parent": row.parent,
                "deep": row.deep,
                "default": row.default,
            })
        })
        .collect();
    // A target as the runtime's `Target` spells it.
    let rust_target = |target: &TargetRef| match *target {
        TargetRef::State(state) => format!("Target::state(StateId({state}))"),
        TargetRef::History(history) => format!("Target::history(HistoryId({history}))"),
    };
    // A target's name, for the comment before it: the element it names.
    let target_name = |target: &TargetRef| match *target {
        TargetRef::State(state) => rust_comment_text(id_of_state(state)),
        TargetRef::History(history) => {
            rust_comment_text(&tables.histories[usize::from(history)].id)
        }
    };
    // What each transition row is, by what no build of a product line changes
    // (docs/adr/0234): the comment over its row and before each entry of the
    // other tables that names it.
    let transition_names: Vec<String> = tables
        .transitions
        .iter()
        .map(|row| rust_comment_text(&rust_transition_name(model, &tables, row)))
        .collect();
    // The pool of the runtime's tables holds only the lists of transitions with
    // more than one target, each its length followed by its targets; a row holds
    // its only target itself (docs/adr/0067).
    let mut pool: Vec<String> = Vec::new();
    let mut pool_names: Vec<String> = Vec::new();
    let mut written: std::collections::BTreeMap<&str, Vec<usize>> =
        std::collections::BTreeMap::new();
    let mut transitions: Vec<serde_json::Value> = Vec::with_capacity(tables.transitions.len());
    for (number, row) in tables.transitions.iter().enumerate() {
        let row_targets = &tables.targets[row.targets.range()];
        let targets = match row_targets {
            [] => "Target::NONE".to_string(),
            [only] => rust_target(only),
            _ => {
                let position = pool.len();
                pool.push(format!("Target::count({})", row_targets.len()));
                pool_names.push(transition_names[number].clone());
                pool.extend(row_targets.iter().map(rust_target));
                pool_names.extend(row_targets.iter().map(target_name));
                format!("Target::list({position})")
            }
        };
        if let (TransitionOrigin::Written { .. }, Some(source)) = (row.origin, row.source) {
            // Rows of one source are numbered in the order they are written
            // there, so the list grows by its index.
            written.entry(id_of_state(source)).or_default().push(number);
        }
        transitions.push(serde_json::json!({
            "origin": transition_names[number],
            "source": rust_optional_id("StateId", row.source),
            "targets": targets,
            "internal": row.internal,
            "has_content": row.has_content,
        }));
    }
    // A list's position is a 14-bit id field of its row, as a state's id is.
    if pool.len() > crate::document_tables::MAX_IDS {
        return Err(GenerateError::unsupported(format!(
            "the document's transitions with more than one target need {} entries in the \
             pool of target lists, and a Rust machine's tables hold at most {} \
             (docs/adr/0067)",
            pool.len(),
            crate::document_tables::MAX_IDS
        )));
    }
    // How the machine's microsteps form their sets (docs/adr/0125): read from
    // entry rows when the document fixes them, computed by the general walk
    // otherwise. Each distinct path is in the pool once, its length first, and
    // every transition that enters it names it by its position, a 14-bit id
    // field as a list of targets' is.
    let entry_paths = tables.entry_paths();
    let mut entry_pool: Vec<String> = Vec::new();
    let mut entry_pool_names: Vec<String> = Vec::new();
    let mut entry_rows: Vec<String> = Vec::new();
    if let Some(paths) = &entry_paths {
        let mut positions: std::collections::BTreeMap<&[PathStep], usize> =
            std::collections::BTreeMap::new();
        for path in paths {
            if path.is_empty() {
                entry_rows.push("EntryRow::NONE".to_string());
                continue;
            }
            let position = *positions.entry(path.as_slice()).or_insert_with(|| {
                let position = entry_pool.len();
                entry_pool.push(format!("EntryStep::count({})", path.len()));
                // A path is named by the states it enters, as each of its
                // steps by its own.
                let states: Vec<&str> = path.iter().map(|step| id_of_state(step.state)).collect();
                entry_pool_names.push(rust_comment_text(&format!(
                    "entering {}",
                    states.join(", ")
                )));
                entry_pool.extend(path.iter().map(|step| {
                    format!(
                        "EntryStep::new(StateId({}), {})",
                        step.state, step.by_default
                    )
                }));
                entry_pool_names.extend(states.iter().copied().map(rust_comment_text));
                position
            });
            entry_rows.push(format!("EntryRow::at({position})"));
        }
    }
    if entry_pool.len() > crate::document_tables::MAX_IDS {
        return Err(GenerateError::unsupported(format!(
            "the document's entry paths need {} entries in the pool of entry paths, and a \
             Rust machine's tables hold at most {} (docs/adr/0125)",
            entry_pool.len(),
            crate::document_tables::MAX_IDS
        )));
    }
    let row_walk = entry_paths.is_some();
    let walk = if row_walk { "ROW_WALK" } else { "GENERAL_WALK" };
    // What enables each written transition (docs/adr/0127), and for a
    // document the row walk serves the same lists fused over each atomic
    // state's ancestors (docs/adr/0135): the template writes the candidate
    // rows for such a document and the selection rows for any other, so its
    // tables carry what its walk's selection reads and nothing else.
    let (selection, candidates) =
        rust_selection_rows(model, &tables, &events, &transition_names, row_walk)?;
    // Each entry of the tables that names a state, a transition, an event or a
    // list carries that name in a comment before it (docs/adr/0234): what no
    // build of a product line changes, so the merge of the variants aligns the
    // entries of one element across them.
    let entry_row_names: Vec<&String> = if entry_rows.is_empty() {
        Vec::new()
    } else {
        transition_names.iter().collect()
    };
    Ok(serde_json::json!({
        "states": states,
        "histories": histories,
        "transitions": transitions,
        "targets": pool,
        "target_names": pool_names,
        "entry_row_names": entry_row_names,
        "entry_path_names": entry_pool_names,
        "initial": tables.initial,
        "history": tables.uses_history(),
        "parallel": tables.uses_parallel(),
        "row_walk": row_walk,
        "walk": walk,
        "entry_rows": entry_rows,
        "entry_paths": entry_pool,
        "max_configuration": max_configuration,
        "max_enabled": max_enabled,
        "max_history_defaults": max_history_defaults,
        "max_walk": max_walk,
        "written": written,
        "events": events,
        "selection": selection,
        "candidates": candidates,
    }))
}

/// The selection rows of a Rust machine's tables (docs/adr/0127), as the
/// runtime's `SelectionRows` spells them: each state's first written
/// transition and one past the last (`first_written`), each transition's
/// list of events (`triggers`), and the lists (`trigger_events`), each its
/// length first, each distinct list in the pool once. With them, for a
/// document the row walk serves (`row_walk`), its candidate rows
/// ([`rust_candidate_rows`], docs/adr/0135), made from the same lists;
/// `null` for any other document.
///
/// The events each transition answers are asked of the names the machine's
/// `get_event_name` answers for `events`, the list its enum numbers, so they
/// are the names the descriptor match of a machine's run would have read.
fn rust_selection_rows(
    model: &SCXMLModel,
    tables: &crate::document_tables::DocumentTables,
    events: &[&str],
    transition_names: &[String],
    row_walk: bool,
) -> Result<(serde_json::Value, serde_json::Value), GenerateError> {
    let names: Vec<String> = events
        .iter()
        .map(|event| filters::event_wire_name((*event).to_string()))
        .collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let selection = tables.selection(model, &names).map_err(|refusal| {
        GenerateError::unsupported(format!("the Rust machine's selection rows: {refusal}"))
    })?;
    // An event's name for the comment before an entry that names it, the null
    // event numbered after the named ones.
    let event_name = |event: u16| {
        rust_comment_text(
            events
                .get(usize::from(event))
                .copied()
                .unwrap_or("the null event"),
        )
    };
    let mut pool: Vec<String> = Vec::new();
    let mut pool_names: Vec<String> = Vec::new();
    let mut positions: std::collections::BTreeMap<&[u16], usize> =
        std::collections::BTreeMap::new();
    let triggers: Vec<String> = selection
        .triggers
        .iter()
        .map(|list| {
            if list.is_empty() {
                return "TriggerRow::NONE".to_string();
            }
            let position = *positions.entry(list.as_slice()).or_insert_with(|| {
                let position = pool.len();
                pool.push(format!("TriggerEvent::count({})", list.len()));
                let names: Vec<String> = list.iter().map(|&event| event_name(event)).collect();
                pool_names.push(names.join(", "));
                pool.extend(
                    list.iter()
                        .map(|event| format!("TriggerEvent::new(EventId({event}))")),
                );
                pool_names.extend(names);
                position
            });
            format!("TriggerRow::at({position})")
        })
        .collect();
    // A list's position is a 14-bit id field of its row, as a list of targets'
    // is.
    if pool.len() > crate::document_tables::MAX_IDS {
        return Err(GenerateError::unsupported(format!(
            "the document's transitions need {} entries in the pool of the events that \
             enable them, and a Rust machine's tables hold at most {} (docs/adr/0127)",
            pool.len(),
            crate::document_tables::MAX_IDS
        )));
    }
    let first_written: Vec<String> = selection
        .first_written
        .iter()
        .map(|number| format!("TransitionId({number})"))
        .collect();
    let rows = serde_json::json!({
        "first_written": first_written,
        "first_written_names": rust_state_range_names(tables, first_written.len()),
        "triggers": triggers,
        "trigger_names": transition_names,
        "trigger_events": pool,
        "trigger_event_names": pool_names,
    });
    // The null event is numbered after the named events, which `rust_tables`
    // has held to a `u16`.
    let candidates = if row_walk {
        let null_event = rust_table_number(events.len(), "events before its null event")?;
        rust_candidate_rows(
            tables,
            &selection,
            null_event,
            &event_name,
            transition_names,
        )?
    } else {
        serde_json::Value::Null
    };
    Ok((rows, candidates))
}

/// The candidate rows of a Rust machine the row walk serves (docs/adr/0135),
/// as the runtime's `CandidateRows` spells them: each state's first cell and
/// one past the last (`first_cell`), each cell an event and the position of
/// its list (`cells`), and the lists (`candidates`), each its length first,
/// each distinct list in the pool once. The lists are
/// [`DocumentTables::candidates`](crate::document_tables::DocumentTables::candidates),
/// made from `selection`, the machine's selection rows.
fn rust_candidate_rows(
    tables: &crate::document_tables::DocumentTables,
    selection: &crate::document_tables::Selection,
    null_event: u16,
    event_name: &dyn Fn(u16) -> String,
    transition_names: &[String],
) -> Result<serde_json::Value, GenerateError> {
    let mut first_cell: Vec<usize> = Vec::with_capacity(tables.states.len() + 1);
    let mut cells: Vec<String> = Vec::new();
    let mut cell_names: Vec<String> = Vec::new();
    let mut pool: Vec<String> = Vec::new();
    let mut pool_names: Vec<String> = Vec::new();
    let mut positions: std::collections::BTreeMap<Vec<u16>, usize> =
        std::collections::BTreeMap::new();
    for (state, state_cells) in tables
        .candidates(selection, null_event)
        .into_iter()
        .enumerate()
    {
        first_cell.push(cells.len());
        for cell in state_cells {
            let position =
                *positions
                    .entry(cell.candidates)
                    .or_insert_with_key(|candidates| {
                        let position = pool.len();
                        pool.push(format!("Candidate::count({})", candidates.len()));
                        // A list is named by the transitions it holds, as each
                        // of its entries by its own.
                        let names: Vec<&str> = candidates
                            .iter()
                            .map(|&transition| transition_names[usize::from(transition)].as_str())
                            .collect();
                        pool_names.push(names.join("; "));
                        pool.extend(candidates.iter().map(|transition| {
                            format!("Candidate::new(TransitionId({transition}))")
                        }));
                        pool_names.extend(names.iter().copied().map(String::from));
                        position
                    });
            cells.push(format!(
                "CandidateCell::new(EventId({}), {position})",
                cell.event
            ));
            cell_names.push(format!(
                "{} on {}",
                rust_comment_text(&tables.states[state].id),
                event_name(cell.event)
            ));
        }
    }
    first_cell.push(cells.len());
    // A cell's position and a list's are `u16`s of the runtime's rows, held to
    // the bound every pool of the tables keeps (docs/adr/0067).
    for (count, what) in [
        (cells.len(), "cells"),
        (pool.len(), "entries in the pool of candidates"),
    ] {
        if count > crate::document_tables::MAX_IDS {
            return Err(GenerateError::unsupported(format!(
                "the document's selection needs {count} {what}, and a Rust machine's tables \
                 hold at most {} (docs/adr/0135)",
                crate::document_tables::MAX_IDS
            )));
        }
    }
    Ok(serde_json::json!({
        "first_cell": first_cell,
        "first_cell_names": rust_state_range_names(tables, first_cell.len()),
        "cells": cells,
        "cell_names": cell_names,
        "candidates": pool,
        "candidate_names": pool_names,
    }))
}

/// The names of the entries of a table indexed by state with one entry past the
/// last (`first_written`, `first_cell`), for the comment before each: each
/// state's id, and `end` for the one past the last (docs/adr/0234).
fn rust_state_range_names(
    tables: &crate::document_tables::DocumentTables,
    entries: usize,
) -> Vec<String> {
    (0..entries)
        .map(|entry| {
            tables
                .states
                .get(entry)
                .map_or_else(|| "end".to_string(), |state| rust_comment_text(&state.id))
        })
        .collect()
}

/// What a transition row of a Rust machine's tables is, by what no build of a
/// product line changes (docs/adr/0234): a written `<transition>` by its
/// source and the line and column it is written at, which every variant's
/// text keeps, since a variant blanks what it leaves out in place
/// ([`crate::product_line::ProductLine::derive`]); a compound state's initial
/// transition and a `<history>`'s default by the element they belong to. A
/// written transition the parser read no position of is named by its index in
/// its source, which a build may move.
fn rust_transition_name(
    model: &SCXMLModel,
    tables: &crate::document_tables::DocumentTables,
    row: &crate::document_tables::TransitionRow,
) -> String {
    use crate::document_tables::TransitionOrigin;
    let state = |number: u16| tables.states[usize::from(number)].id.as_str();
    match (row.origin, row.source) {
        (TransitionOrigin::Written { index_in_source }, Some(source)) => {
            let id = state(source);
            let at = model
                .states
                .get(id)
                .and_then(|written| written.transitions.get(usize::from(index_in_source)))
                .and_then(|transition| transition.source_location.as_ref())
                .and_then(|location| location.line.zip(location.col));
            match at {
                Some((line, col)) => format!("{id}, transition at {line}:{col}"),
                None => format!("{id}, transition {index_in_source}"),
            }
        }
        (TransitionOrigin::Initial, Some(source)) => format!("{}, initial", state(source)),
        (TransitionOrigin::HistoryDefault(history), _) => {
            format!("{}, default", tables.histories[usize::from(history)].id)
        }
        _ => "the document's initial transition".to_string(),
    }
}

/// `text` as a Rust comment may hold it: a `*/` would end a block comment.
fn rust_comment_text(text: &str) -> String {
    text.replace("*/", "* /")
}

/// The positions of `lists` in a pool that holds each distinct list once, its
/// length first, after the entries already in `pool`: for each list its
/// position, or `None` for an empty list, which no row names. Each entry is
/// written by `entry`. The pools of the engine's tables (docs/adr/0224).
fn engine_pooled_lists<T: Ord + Clone>(
    lists: &[Vec<T>],
    pool: &mut Vec<String>,
    entry: impl Fn(&T) -> String,
) -> Vec<Option<usize>> {
    let mut positions: std::collections::BTreeMap<Vec<T>, usize> =
        std::collections::BTreeMap::new();
    lists
        .iter()
        .map(|list| {
            if list.is_empty() {
                return None;
            }
            Some(*positions.entry(list.clone()).or_insert_with(|| {
                let position = pool.len();
                pool.push(format!("{}U", list.len()));
                pool.extend(list.iter().map(&entry));
                position
            }))
        })
        .collect()
}

/// Refuse a pool of a `backend` machine's tables whose positions do not fit
/// the 14-bit field a row names them by (docs/adr/0067, 0224).
fn engine_pool_fits(pool: &[String], what: &str, backend: &str) -> Result<(), GenerateError> {
    if pool.len() > crate::document_tables::MAX_IDS {
        return Err(GenerateError::unsupported(format!(
            "the document's {what} need {} entries in their pool, and a {backend} machine's tables \
             hold at most {} (docs/adr/0224)",
            pool.len(),
            crate::document_tables::MAX_IDS
        )));
    }
    Ok(())
}

/// What a C11 machine's template writes its tables from (docs/adr/0224): the
/// rows [`engine_tables`] spells, each event written as the enumerator the
/// header declares for it: `event_prefix` (`<PREFIX><MACHINE>_EVENT_`), then
/// its name.
fn c11_engine_tables(
    model: &SCXMLModel,
    bounds: &crate::microstep_bounds::MicrostepBounds,
    event_prefix: &str,
) -> Result<serde_json::Value, GenerateError> {
    engine_tables(model, bounds, "C11", |event| match event {
        None => format!("{event_prefix}NONE"),
        Some(name) => format!("{event_prefix}{}", filters::to_c11_upper_ident(name.into())),
    })
}

/// What a C++ machine's policy writes its tables from (docs/adr/0064, decision
/// 8; docs/adr/0242, order step 1): the rows [`engine_tables`] spells, which
/// the C11 machine of the same document writes in the same text, each event
/// written as the policy's `Event` enumerator for it, read as the engine's
/// number of it.
fn cpp_engine_tables(
    model: &SCXMLModel,
    bounds: &crate::microstep_bounds::MicrostepBounds,
) -> Result<serde_json::Value, GenerateError> {
    engine_tables(model, bounds, "C++", |event| {
        let variant = event.map_or_else(
            || "NONE".to_string(),
            |name| filters::to_cpp_event_variant(name.into()),
        );
        format!("static_cast<sce_event_id_t>(Event::{variant})")
    })
}

/// The rows of a machine that runs on the one engine of `sce/engine/tables.h`
/// (docs/adr/0224): the rows
/// [`crate::document_tables::DocumentTables::of`] computes for `model`, the
/// rows the Rust machine's tables hold ([`rust_tables`]), spelled as the C
/// engine's initializers, with the sizes of the workspace a call of the engine
/// works in from `bounds`. Every backend that runs on that engine prints what
/// this answers, so a document is one set of rows in each.
///
/// The machine's enumerations are declared from these lists, so a state's
/// enumerator is its `StateId`, a `<history>`'s is numbered by its
/// `HistoryId`, and an event's is its number in [`rust_numbered_events`]
/// plus one (the null event, which selects eventless transitions, is 0). The
/// selection rows and the candidate rows are made from the Rust machine's
/// lists and numbered so, each event written by `spell_event`: the
/// enumerator the machine declares for it (`None` for the null event), so the
/// compiler holds each row to the machine's enumeration. Only those entries
/// differ between two backends; `backend` names the machine a refusal is of.
fn engine_tables(
    model: &SCXMLModel,
    bounds: &crate::microstep_bounds::MicrostepBounds,
    backend: &str,
    spell_event: impl Fn(Option<&str>) -> String,
) -> Result<serde_json::Value, GenerateError> {
    use crate::document_tables::{DocumentTables, StateKind, TargetRef, TransitionOrigin};

    let tables = DocumentTables::of(model).map_err(|refusal| {
        GenerateError::unsupported(format!("the {backend} machine's tables: {refusal}"))
    })?;
    let events = rust_numbered_events(model);
    // The machine numbers the null event 0 and each named event one past its
    // number in the list, so the null event, numbered after the last, is 0.
    let null = u16::try_from(events.len()).map_err(|_| {
        GenerateError::unsupported(format!(
            "the document names {} events, and a {backend} machine's tables number at most {} \
             (docs/adr/0224)",
            events.len(),
            u16::MAX
        ))
    })?;
    let c_event = |event: u16| if event == null { 0 } else { event + 1 };
    // An event stands in the rows as the machine's enumerator for it, its
    // number, so the compiler holds each row to the enumeration the machine
    // declares.
    let enumerator = |event: u16| match event.checked_sub(1) {
        None => spell_event(None),
        Some(named) => spell_event(Some(events[usize::from(named)])),
    };
    // docs/adr/0236, D1: every number in the rows is an unsigned literal, as
    // the 16-bit fields that hold it are.
    let id = |number: Option<u16>| {
        number.map_or_else(|| "SCE_ENGINE_ABSENT".to_string(), |n| format!("{n}U"))
    };

    let states: Vec<serde_json::Value> = tables
        .states
        .iter()
        .map(|row| {
            let kind = match row.kind {
                StateKind::Atomic => "SCE_STATE_KIND_ATOMIC",
                StateKind::Compound => "SCE_STATE_KIND_COMPOUND",
                StateKind::Parallel => "SCE_STATE_KIND_PARALLEL",
                StateKind::Final => "SCE_STATE_KIND_FINAL",
            };
            serde_json::json!({
                "id": row.id,
                "row": format!(
                    "SCE_STATE_ROW({}, {kind}, {}U, {})",
                    id(row.parent),
                    row.last_descendant,
                    id(row.initial)
                ),
            })
        })
        .collect();
    let histories: Vec<serde_json::Value> = tables
        .histories
        .iter()
        .map(|row| {
            serde_json::json!({
                "id": row.id,
                "row": format!(
                    "SCE_HISTORY_ROW({}U, {}U, {}U)",
                    row.parent,
                    row.default,
                    u8::from(row.deep)
                ),
            })
        })
        .collect();
    let c_target = |target: &TargetRef| match *target {
        TargetRef::State(state) => format!("SCE_TARGET_STATE({state}U)"),
        TargetRef::History(history) => format!("SCE_TARGET_HISTORY({history}U)"),
    };
    // A row holds its only target itself, and the pool the lists of the
    // transitions with more than one, each its length first (docs/adr/0067).
    let mut pool: Vec<String> = Vec::new();
    let mut written: Vec<serde_json::Value> = Vec::new();
    let mut transitions: Vec<serde_json::Value> = Vec::with_capacity(tables.transitions.len());
    for (number, row) in tables.transitions.iter().enumerate() {
        let row_targets = &tables.targets[row.targets.range()];
        let targets = match row_targets {
            [] => "SCE_TARGET_NONE".to_string(),
            [only] => c_target(only),
            _ => {
                let position = pool.len();
                pool.push(format!("SCE_TARGET_COUNT({}U)", row_targets.len()));
                pool.extend(row_targets.iter().map(c_target));
                format!("SCE_TARGET_LIST({position}U)")
            }
        };
        let source_id = row
            .source
            .map(|source| tables.states[usize::from(source)].id.as_str());
        let origin = match (row.origin, source_id) {
            (TransitionOrigin::Written { index_in_source }, Some(source)) => {
                written.push(serde_json::json!({
                    "id": number,
                    "source": source,
                    "index": index_in_source,
                }));
                format!("{source}, transition {index_in_source}")
            }
            (TransitionOrigin::Initial, Some(source)) => format!("{source}, initial"),
            (TransitionOrigin::HistoryDefault(history), _) => {
                format!("{}, default", tables.histories[usize::from(history)].id)
            }
            _ => "the document's initial transition".to_string(),
        };
        transitions.push(serde_json::json!({
            "origin": origin,
            "row": format!(
                "SCE_TRANSITION_ROW({}, {targets}, {}U, {}U)",
                id(row.source),
                u8::from(row.internal),
                u8::from(row.has_content)
            ),
        }));
    }
    engine_pool_fits(&pool, "transitions with more than one target", backend)?;

    // The row walk's entry rows (docs/adr/0125), each distinct path once.
    let entry_paths = tables.entry_paths();
    let row_walk = entry_paths.is_some();
    let mut entry_pool: Vec<String> = Vec::new();
    let entry_rows: Vec<String> = match &entry_paths {
        Some(paths) => {
            let steps: Vec<Vec<(u16, bool)>> = paths
                .iter()
                .map(|path| {
                    path.iter()
                        .map(|step| (step.state, step.by_default))
                        .collect()
                })
                .collect();
            engine_pooled_lists(&steps, &mut entry_pool, |&(state, by_default)| {
                format!("SCE_ENTRY_STEP({state}U, {}U)", u8::from(by_default))
            })
            .into_iter()
            .map(|position| position.map_or_else(|| id(None), |p| format!("{p}U")))
            .collect()
        }
        None => Vec::new(),
    };
    engine_pool_fits(&entry_pool, "entry paths", backend)?;

    // What enables each written transition (docs/adr/0127), asked of the names
    // the machine numbers, renumbered as the machine numbers its events.
    let names: Vec<String> = events
        .iter()
        .map(|event| filters::event_wire_name((*event).to_string()))
        .collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let selection = tables.selection(model, &names).map_err(|refusal| {
        GenerateError::unsupported(format!("the {backend} machine's selection rows: {refusal}"))
    })?;
    let walk = if row_walk {
        "sce_engine_row_walk"
    } else {
        "sce_engine_general_walk"
    };
    let (selection_rows, candidate_rows) = if row_walk {
        // The row walk's candidate rows (docs/adr/0135): each atomic state's
        // cells in ascending order of the C machine's numbers.
        let mut first_cell: Vec<usize> = Vec::with_capacity(tables.states.len() + 1);
        let mut cells: Vec<(u16, Vec<u16>)> = Vec::new();
        for state_cells in tables.candidates(&selection, null) {
            first_cell.push(cells.len());
            let mut renumbered: Vec<(u16, Vec<u16>)> = state_cells
                .into_iter()
                .map(|cell| (c_event(cell.event), cell.candidates))
                .collect();
            renumbered.sort_by_key(|(event, _)| *event);
            cells.extend(renumbered);
        }
        first_cell.push(cells.len());
        let lists: Vec<Vec<u16>> = cells.iter().map(|(_, list)| list.clone()).collect();
        let mut candidate_pool: Vec<String> = Vec::new();
        let positions = engine_pooled_lists(&lists, &mut candidate_pool, |n| format!("{n}U"));
        let cells: Vec<String> = cells
            .iter()
            .zip(positions)
            .map(|((event, _), position)| {
                format!("{{{}, {}U}}", enumerator(*event), position.unwrap_or(0))
            })
            .collect();
        engine_pool_fits(&cells, "selection cells", backend)?;
        engine_pool_fits(&candidate_pool, "candidate lists", backend)?;
        (
            serde_json::Value::Null,
            serde_json::json!({
                "first_cell": first_cell
                    .iter()
                    .map(|first| format!("{first}U"))
                    .collect::<Vec<_>>(),
                "cells": cells,
                "candidates": candidate_pool,
            }),
        )
    } else {
        let triggers: Vec<Vec<u16>> = selection
            .triggers
            .iter()
            .map(|list| {
                let mut renumbered: Vec<u16> = list.iter().copied().map(c_event).collect();
                renumbered.sort_unstable();
                renumbered
            })
            .collect();
        let mut trigger_pool: Vec<String> = Vec::new();
        let rows: Vec<String> =
            engine_pooled_lists(&triggers, &mut trigger_pool, |&event| enumerator(event))
                .into_iter()
                .map(|position| position.map_or_else(|| id(None), |p| format!("{p}U")))
                .collect();
        engine_pool_fits(&trigger_pool, "events that enable the transitions", backend)?;
        (
            serde_json::json!({
                "first_written": selection
                    .first_written
                    .iter()
                    .map(|first| format!("{first}U"))
                    .collect::<Vec<_>>(),
                "triggers": rows,
                "trigger_events": trigger_pool,
            }),
            serde_json::Value::Null,
        )
    };

    Ok(serde_json::json!({
        "states": states,
        "histories": histories,
        "transitions": transitions,
        "targets": pool,
        "initial": tables.initial,
        "history": tables.uses_history(),
        "parallel": tables.uses_parallel(),
        // Some state has a parent state: a state of the document has child
        // states, so a walk of a subtree can meet one.
        "nests": tables.states.iter().any(|row| row.parent.is_some()),
        "walk": walk,
        "entry_rows": entry_rows,
        "entry_paths": entry_pool,
        "selection": selection_rows,
        "candidates": candidate_rows,
        "events": events,
        "written": written,
        "max_enabled": bounds.enabled.max(1),
        "max_walk": bounds.entry_walk.max(1),
        "max_history_defaults": bounds.history_defaults.max(1),
    }))
}

/// The machine of a document of the compiled class as the Rust template prints
/// it beside `Engine<P>` (docs/adr/0159): the plan of its effects
/// ([`EffectPlan`](crate::effect_plan::EffectPlan)), made from the tables
/// [`rust_tables`] writes and over the events [`rust_numbered_events`]
/// numbers, spelled by the ids and names the template declares; `None` for a
/// document outside the class, whose machine is `Engine<P>` alone.
///
/// The rows and the events are `model`'s, as [`rust_tables`] reads them, so
/// every event a cell names is a variant of the machine's enum. The class is
/// judged on `lowered`, the model the template renders, whose guards and
/// `<sce:action>` calls the backend has lowered, so it is judged on what is
/// printed. Each state's onentry, onexit and initial content, and each
/// transition's guard and content, is one function of the policy, and each
/// distinct exit chain and entry path of two of those calls or more is one
/// function of the machine (docs/adr/0168, decision 2): the lists of those
/// functions say which are written, and an effect names only the ones that
/// have something to run, and a hook itself where its chain or its path would
/// call that hook alone. The effects whose calls are the same but for their
/// content are one function, a shell (`shells`), told its content by a
/// selector where it has more than one (docs/adr/0168, the amendment of
/// 2026-12-19); an effect (`effects`) names its shell and its arm.
/// A guard may read the typed payload of the event its transition takes
/// (docs/adr/0168, stage 2): each guard function is handed the data the door
/// delivered, as the policy's `guard_holds` is.
/// A machine that keeps time (`timed`,
/// [`EffectPlan::keeps_time`](crate::effect_plan::EffectPlan::keeps_time)) arms or
/// cancels a delayed send, or samples a turn (docs/adr/0172, D5): its run keeps
/// a clock and the delayed-send queue, and each of the policy's content
/// functions is handed it as the engine's hooks are handed the engine.
/// A machine that completes a macrostep (`macrostep`,
/// [`EffectPlan::macrostep`](crate::effect_plan::EffectPlan::macrostep)) takes
/// eventless transitions or raises events for itself (docs/adr/0168, stage 2):
/// each state's cell of the null event is written apart (`eventless`), for the
/// macrostep to ask, and among its cells, for a delivery of the null event
/// itself (`null`), and its run keeps the internal
/// queue and the macrostep's budget, which its content is handed as well.
/// The entry of a `<final>` whose entry raises a done event or evaluates
/// `<donedata>` ([`EffectPlan::finals`](crate::effect_plan::EffectPlan::finals))
/// is a function of the policy whatever its `<onentry>` holds (`final`), and
/// a machine one of whose top-level `<final>`s carries `<donedata>` keeps the
/// run's done data in its run (`done_data`), which its content is handed too
/// (docs/adr/0168, stage 2, step 4).
/// A state that invokes ([`EffectPlan::invoking`](crate::effect_plan::EffectPlan::invoking))
/// defers its invocations in its entry, after its `<initial>` content (`invokes`
/// of an entry), and cancels them in its exit function, after its `<onexit>`
/// (`cancels`); a machine with one (`invokes`) starts them once each
/// macrostep is complete, takes what its children send off its run's external
/// queue, forwarding each external event to an `autoforward` child
/// (`autoforward`), as the engine's main loop does (docs/adr/0168, stage 2,
/// step 5).
/// A document with a `<parallel>` or a `<history>` is planned by its
/// configuration ([`Plan::Configured`](crate::effect_plan::Plan::Configured))
/// and spelled by [`rust_configured_machine`] (docs/adr/0168, stage 3); one
/// with neither is planned as before it and spelled by [`rows_machine`].
fn rust_compiled_machine(model: &SCXMLModel, lowered: &SCXMLModel) -> Option<serde_json::Value> {
    use crate::effect_plan::Plan;

    let compiled = CompiledPlan::of(model, lowered)?;
    match &compiled.plan {
        Plan::Rows(plan) => rows_machine(
            lowered,
            &compiled.tables,
            plan,
            &compiled.events,
            compiled.null_event,
        ),
        Plan::Configured(plan) => rust_configured_machine(
            lowered,
            &compiled.tables,
            plan,
            &compiled.events,
            compiled.null_event,
        ),
    }
}

/// The plan of a document's machine as every backend that prints it as its
/// own transitions reads it (docs/adr/0168, decision 2): the tables
/// [`DocumentTables::of`](crate::document_tables::DocumentTables::of) makes
/// of the model, the events [`rust_numbered_events`] numbers, the null
/// event numbered after them, and the
/// [`Plan`](crate::effect_plan::Plan) of the lowered model, so a backend
/// judges its class on the one plan the others print and never analyses a
/// document again.
struct CompiledPlan<'m> {
    tables: crate::document_tables::DocumentTables,
    events: Vec<&'m str>,
    null_event: u16,
    plan: crate::effect_plan::Plan,
}

impl<'m> CompiledPlan<'m> {
    /// The plan of `model`'s machine, judged on `lowered`, the model the
    /// backend renders after lowering its guards and its `<sce:action>`
    /// calls; `None` for a document outside the compiled class.
    fn of(model: &'m SCXMLModel, lowered: &SCXMLModel) -> Option<Self> {
        use crate::document_tables::DocumentTables;
        use crate::effect_plan::Plan;

        // docs/adr/0111, D3: the door's tables are told what the machine takes
        // and when its queue is drained by the engine's run loop, which a
        // printed body does not run.
        if !model.host_handles.is_empty() {
            return None;
        }
        // docs/adr/0111, D1: the link table is told of each event the machine
        // takes and discards by the same run loop, and a restore closes its
        // entries there.
        if !model.link_kinds.is_empty() {
            return None;
        }

        let tables = DocumentTables::of(model).ok()?;
        let events = rust_numbered_events(model);
        let names: Vec<String> = events
            .iter()
            .map(|event| filters::event_wire_name((*event).to_string()))
            .collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let selection = tables.selection(model, &names).ok()?;
        let null_event = u16::try_from(events.len()).ok()?;
        let plan = Plan::of(lowered, &tables, &selection, null_event).ok()?;
        Some(Self {
            tables,
            events,
            null_event,
            plan,
        })
    }
}

/// A plan of rows ([`EffectPlan`](crate::effect_plan::EffectPlan)) spelled
/// for a template, by the ids and names the template declares: the keys
/// [`rust_compiled_machine`] lists, which the Rust and the C11 templates both
/// print (docs/adr/0168, step 8), and for each state the states active while
/// it is the atomic one (`active`).
fn rows_machine(
    lowered: &SCXMLModel,
    tables: &crate::document_tables::DocumentTables,
    plan: &crate::effect_plan::EffectPlan,
    events: &[&str],
    null_event: u16,
) -> Option<serde_json::Value> {
    use crate::effect_plan::{
        content_configuration, ids, in_predicate, Effect, EntriesCall, EntryCall, ExitsCall,
        PlanCell, ShellCall, Shells,
    };
    use serde_json::Value;

    let id = |state: u16| tables.states[usize::from(state)].id.as_str();
    // The functions of the policy that ask `In()`, each printed once for each
    // set of answers the configurations it runs in give it (docs/adr/0168, the
    // amendment of 2026-12-17).
    let guard_variants: std::cell::RefCell<InVariants> = std::cell::RefCell::default();
    let mut content_variants = InVariants::default();
    let acts = CompiledActs {
        hooks: crate::effect_plan::StateHooks {
            model: lowered,
            tables,
            finals: &plan.finals,
            invoking: &plan.invoking,
        },
    };
    // What an effect's content is printed as: the function of the policy that
    // runs it, the one printed for the configuration it runs in where it asks
    // `In()`, and what it does, by what no build of a product line changes
    // (docs/adr/0234).
    let content_of = |effect: &Effect| -> Option<PrintedContent> {
        let transition = effect.content?;
        let asked = crate::effect_plan::written(lowered, tables, transition)
            .map(|written| in_predicate::asked_by_content(&written.actions))
            .unwrap_or_default();
        let active = ids(tables, &content_configuration(tables, effect));
        let function = match content_variants.function(transition, &asked, &active) {
            Value::String(name) => name,
            number => number.to_string(),
        };
        let written = tables
            .transitions
            .get(usize::from(transition))
            .map(|row| rust_transition_name(lowered, tables, row))
            .unwrap_or_default();
        let answered = function
            .split_once("_in_")
            .map(|(_, answers)| format!(", In() {answers}"))
            .unwrap_or_default();
        Some(PrintedContent {
            described: format!("{written}{answered}"),
            function,
        })
    };
    // The functions of the effects, the chains and the paths, and the call
    // that takes each effect, as the plan shares them (docs/adr/0168, decision
    // 2 and the amendment of 2026-12-19).
    let shells = Shells::of(plan, &acts.hooks, content_of);
    // What a chain of exits or a path of entries does, by the ids no build of
    // a product line changes: what the function it is printed as is named by
    // (docs/adr/0234), as a shell is by what it does.
    let exits_text = |states: &[u16]| {
        states
            .iter()
            .map(|&state| id(state))
            .collect::<Vec<&str>>()
            .join(" ")
    };
    let entries_text = |path: &[EntryCall]| {
        path.iter()
            .map(|entry| {
                format!(
                    "{} (enter {}, initial {}, invokes {})",
                    id(entry.state),
                    entry.enter,
                    entry.initial,
                    entry.invokes
                )
            })
            .collect::<Vec<String>>()
            .join(" ")
    };
    let exited = |call: Option<ExitsCall>| {
        call.map(|call| exits_text(&shells.exited(call)))
            .unwrap_or_default()
    };
    let entered = |call: Option<EntriesCall>| {
        call.map(|call| entries_text(&shells.entered(call)))
            .unwrap_or_default()
    };
    // A call of exits or of entries as the template prints it: the hook of
    // the one state that runs one (`hook`; `enter`, `initial`), or the
    // function of a chain or a path by its place in its pool (`chain`, `path`).
    let exits_json = |call: Option<ExitsCall>| match call {
        None => Value::Null,
        Some(ExitsCall::Hook(state)) => serde_json::json!({ "hook": state, "chain": null }),
        Some(ExitsCall::Chain(chain)) => serde_json::json!({ "hook": null, "chain": chain }),
    };
    let entries_json = |call: Option<EntriesCall>| match call {
        None => Value::Null,
        Some(EntriesCall::Enter(state)) => {
            serde_json::json!({ "enter": state, "initial": null, "path": null })
        }
        Some(EntriesCall::Initial(state)) => {
            serde_json::json!({ "enter": null, "initial": state, "path": null })
        }
        Some(EntriesCall::Path(path)) => {
            serde_json::json!({ "enter": null, "initial": null, "path": path })
        }
    };
    // Each shell is named by what it does (docs/adr/0234): one of one arm as
    // its effect was, and one of more by each content it may run.
    let descriptions: Vec<String> = shells
        .shells
        .iter()
        .map(|shell| {
            let runs = match shell.arms.as_slice() {
                [arm] => format!(
                    "runs [{}]",
                    arm.as_ref()
                        .map_or("", |content| content.described.as_str())
                ),
                arms => format!(
                    "runs one of [{}]",
                    arms.iter()
                        .map(|arm| {
                            arm.as_ref()
                                .map_or("nothing", |content| content.described.as_str())
                        })
                        .collect::<Vec<&str>>()
                        .join("; ")
                ),
            };
            format!(
                "exits [{}], {runs}, enters [{}], is in {}{}",
                exited(shell.exits),
                entered(shell.entries),
                id(shell.next),
                if shell.ends {
                    format!(", ends, exits [{}]", exited(shell.end_exits))
                } else {
                    String::new()
                }
            )
        })
        .collect();
    let names = rust_identity_names(&descriptions);
    // The variant of a shell's selector that runs `content`: `T` and the
    // function's name, or `Nothing` for no content.
    let variant = |content: &Option<PrintedContent>| match content {
        Some(content) => format!("T{}", content.function.replace("_in_", "In")),
        None => "Nothing".to_owned(),
    };
    let shells_json: Vec<Value> = shells
        .shells
        .iter()
        .zip(&descriptions)
        .zip(&names)
        .map(|((shell, description), name)| {
            let selects = shell.selects();
            let arms = selects.then(|| {
                shell
                    .arms
                    .iter()
                    .map(|arm| {
                        serde_json::json!({
                            "variant": variant(arm),
                            "content": arm.as_ref().map(|content| content.function.as_str()),
                        })
                    })
                    .collect::<Vec<Value>>()
            });
            let content = shell
                .arms
                .first()
                .filter(|_| !selects)
                .and_then(Option::as_ref)
                .map(|content| content.function.as_str());
            serde_json::json!({
                "name": name,
                "description": description,
                "exits": exits_json(shell.exits),
                "content": content,
                "arms": arms,
                "entries": entries_json(shell.entries),
                "next": id(shell.next),
                "ends": shell.ends,
                "end_exits": exits_json(shell.end_exits),
            })
        })
        .collect();
    // The call that takes an effect: its shell by its place (`shell`) and by
    // its name (`name`), and, for a shell that selects, its arm by its place
    // (`arm`) and by its variant (`variant`).
    let call_json = |call: &ShellCall| {
        let shell = &shells.shells[call.shell];
        let arm = shell.selects().then_some(call.arm);
        serde_json::json!({
            "shell": call.shell,
            "name": names[call.shell],
            "arm": arm,
            "variant": arm.map(|arm| variant(&shell.arms[arm])),
        })
    };
    // Each effect of the plan, by its place in the plan, and the initial entry
    // after them.
    let mut effects: Vec<Value> = shells.effects.iter().map(call_json).collect();
    let initial_effect = effects.len();
    effects.push(call_json(&shells.initial));
    let candidates_of = |cell: &PlanCell, active: &[&str]| -> Vec<Value> {
        cell.candidates
            .iter()
            .map(|candidate| {
                // A guard that asks `In()` and is not settled by it is the
                // function printed for this state's answers.
                let guard = candidate.guarded.then(|| {
                    let asked = crate::effect_plan::written(lowered, tables, candidate.transition)
                        .map(in_predicate::asked_by_guard)
                        .unwrap_or_default();
                    guard_variants
                        .borrow_mut()
                        .function(candidate.transition, &asked, active)
                });
                serde_json::json!({
                    "guard": guard,
                    "transition": candidate.transition,
                    "source": id(candidate.source),
                    "index": candidate.index_in_source,
                    "guarded": candidate.guarded,
                    "effect": candidate.effect,
                })
            })
            .collect()
    };
    let states: Vec<Value> = plan
        .states
        .iter()
        .zip(&shells.stops)
        .map(|(state, &stop)| {
            // The states active while it is the atomic one: it and its
            // ancestors, in exit order, each by its id.
            let active = ids(tables, &state.stop_exits);
            // The null event's cell among them: a host may deliver the null
            // event itself, and the engine selects for it what it selects for
            // no event, the eventless transitions (docs/adr/0168, stage 2).
            let cells: Vec<Value> = state
                .cells
                .iter()
                .map(|cell| {
                    if cell.event == null_event {
                        serde_json::json!({
                            "null": true,
                            "candidates": candidates_of(cell, &active),
                        })
                    } else {
                        serde_json::json!({
                            "event": events[usize::from(cell.event)],
                            "candidates": candidates_of(cell, &active),
                        })
                    }
                })
                .collect();
            // The cell of the null event: the eventless transitions the
            // macrostep asks for after each microstep, in the order asked.
            let eventless: Vec<Value> = state
                .cells
                .iter()
                .find(|cell| cell.event == null_event)
                .map(|cell| candidates_of(cell, &active))
                .unwrap_or_default();
            serde_json::json!({
                "id": id(state.state),
                "cells": cells,
                "eventless": eventless,
                "stop_exits": exits_json(stop),
                "active": active,
            })
        })
        .collect();
    let mut eventless_candidates = plan
        .states
        .iter()
        .flat_map(|state| &state.cells)
        .filter(|cell| cell.event == null_event)
        .flat_map(|cell| &cell.candidates)
        .peekable();
    let eventless = eventless_candidates.peek().is_some();
    let eventless_guarded = eventless_candidates.any(|candidate| candidate.guarded);
    let mut functions = acts.functions()?;
    // The functions that ask `In()` are the variants something calls: none for
    // a guard every state that asks it settles.
    functions.guards = guard_variants
        .into_inner()
        .of(functions.guards, |function| {
            crate::effect_plan::written(lowered, tables, function)
                .is_some_and(|written| !in_predicate::asked_by_guard(written).is_empty())
        });
    functions.contents = content_variants.of(functions.contents, |function| {
        crate::effect_plan::written(lowered, tables, function)
            .is_some_and(|written| !in_predicate::asked_by_content(&written.actions).is_empty())
    });
    // The functions of the chains and the paths, each named by what it does,
    // in the order of their names, which no build of a product line changes
    // (docs/adr/0234); `exit_chain_names` and `entry_path_names` name each by
    // its number in its pool.
    let exit_chain_names = rust_identity_names(
        &shells
            .exit_chains
            .iter()
            .map(|chain| exits_text(chain.as_slice()))
            .collect::<Vec<String>>(),
    );
    let entry_path_names = rust_identity_names(
        &shells
            .entry_paths
            .iter()
            .map(|path| entries_text(path.as_slice()))
            .collect::<Vec<String>>(),
    );
    // Each entry of a path as the template prints it.
    let entry_paths: Vec<Vec<Value>> = shells
        .entry_paths
        .iter()
        .map(|path| {
            path.iter()
                .map(|entry| {
                    serde_json::json!({
                        "state": entry.state,
                        "id": id(entry.state),
                        "enter": entry.enter,
                        "initial": entry.initial,
                        "invokes": entry.invokes,
                    })
                })
                .collect()
        })
        .collect();
    let functions_of = |names: &[String], bodies: Vec<serde_json::Value>| {
        let by_name: std::collections::BTreeMap<&String, serde_json::Value> =
            names.iter().zip(bodies).collect();
        by_name
            .into_iter()
            .map(|(name, body)| serde_json::json!({ "name": name, "body": body }))
            .collect::<Vec<serde_json::Value>>()
    };
    let exit_chain_functions = functions_of(
        &exit_chain_names,
        shells
            .exit_chains
            .iter()
            .map(|chain| serde_json::json!(chain))
            .collect(),
    );
    let entry_path_functions = functions_of(
        &entry_path_names,
        entry_paths
            .iter()
            .map(|path| serde_json::json!(path))
            .collect(),
    );
    Some(serde_json::json!({
        "timed": plan.keeps_time,
        "dues": rust_due_slots(tables, &plan.delayed_sends),
        "keeps_scheduler": kept_scheduler(&plan.delayed_sends),
        "macrostep": plan.macrostep,
        "done_data": plan.keeps_done_data,
        "invokes": !plan.invoking.is_empty(),
        "autoforward": plan.autoforward,
        "eventless": eventless,
        "eventless_guarded": eventless_guarded,
        "states": states,
        "shells": shells_json,
        "effects": effects,
        "initial_effect": initial_effect,
        "enter": functions.enter,
        "exit": functions.exit,
        "initial": functions.initial,
        "guards": functions.guards,
        "contents": functions.contents,
        "exit_chains": shells.exit_chains,
        "entry_paths": entry_paths,
        "exit_chain_names": exit_chain_names,
        "entry_path_names": entry_path_names,
        "exit_chain_functions": exit_chain_functions,
        "entry_path_functions": entry_path_functions,
    }))
}

/// The content an effect of a machine of rows runs, as its shell prints it:
/// the function of the policy that runs it (`sce_content_<function>`), and
/// what it does, by the transition it is written in and the `In()` answers it
/// is printed for. Ordered by the function, which orders a shell's arms.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct PrintedContent {
    function: String,
    described: String,
}

/// The functions of the policy that ask `In()` as a printed body calls them:
/// for each transition whose guard or content asks, and each set of answers it
/// is run under, the states active in the configuration that gave them.
#[derive(Default)]
struct InVariants(std::collections::BTreeMap<(u16, String), Vec<String>>);

impl InVariants {
    /// The function of `transition`, whose guard or content asks `In()` of
    /// `asked`, for the configuration `active`, as the template names it: the
    /// transition's number, followed by the answers where it asks any.
    fn function(
        &mut self,
        transition: u16,
        asked: &BTreeSet<String>,
        active: &[&str],
    ) -> serde_json::Value {
        if asked.is_empty() {
            return serde_json::json!(transition);
        }
        let answers = crate::effect_plan::in_predicate::answers(asked, active);
        let name = Self::name(transition, &answers);
        self.0
            .entry((transition, answers))
            .or_insert_with(|| active.iter().map(|id| (*id).to_string()).collect());
        serde_json::json!(name)
    }

    fn name(transition: u16, answers: &str) -> String {
        format!("{transition}_in_{answers}")
    }

    /// `functions`, each one `asks` says asks `In()` in the variants named.
    fn of(
        &self,
        functions: Vec<serde_json::Value>,
        asks: impl Fn(u16) -> bool,
    ) -> Vec<serde_json::Value> {
        functions
            .into_iter()
            .flat_map(|function| {
                let number = function["number"]
                    .as_u64()
                    .and_then(|number| u16::try_from(number).ok());
                let Some(number) = number.filter(|&number| asks(number)) else {
                    return vec![function];
                };
                self.0
                    .iter()
                    .filter(|((transition, _), _)| *transition == number)
                    .map(|((_, answers), active)| {
                        let mut variant = function.clone();
                        variant["name"] = serde_json::json!(Self::name(number, answers));
                        variant["active"] = serde_json::json!(active);
                        variant
                    })
                    .collect()
            })
            .collect()
    }
}

/// The slots of a machine's delayed sends as the Rust template prints them
/// (docs/adr/0168, the amendment of 2026-12-17), or none for a machine that
/// keeps no slots: how many there are (`count`); the slot each `<send>` arms,
/// by its id and its event with a space between (`arm`); the slots a
/// `<cancel>` of an id empties (`cancel`); and, for each slot, the events it
/// sends, each with the states it may wait in, by id (`slots`): one event for a
/// slot that sends the same whatever the state, and more than one only where
/// each waits in some state, and no two in one.
fn rust_due_slots(
    tables: &crate::document_tables::DocumentTables,
    sends: &crate::effect_plan::DelayedSends,
) -> Option<serde_json::Value> {
    let crate::effect_plan::DelayedSends::Slots(slots) = sends else {
        return None;
    };
    let arm: std::collections::BTreeMap<String, usize> = slots
        .names
        .iter()
        .map(|name| (format!("{} {}", name.id, name.event), name.slot))
        .collect();
    let cancel: std::collections::BTreeMap<&str, BTreeSet<usize>> = slots
        .names
        .iter()
        .map(|name| (name.id.as_str(), slots.of_id(&name.id)))
        .collect();
    let events: Vec<serde_json::Value> = (0..slots.count)
        .map(|slot| {
            let mut by_event: Vec<(&str, BTreeSet<u16>)> = Vec::new();
            for name in slots.names.iter().filter(|name| name.slot == slot) {
                match by_event.iter_mut().find(|(event, _)| *event == name.event) {
                    Some((_, states)) => states.extend(&name.waits_in),
                    None => {
                        by_event.push((&name.event, name.waits_in.iter().copied().collect()));
                    }
                }
            }
            // An event that waits in no state is cancelled in the microstep that
            // arms it, so its slot never sends it.
            if by_event.iter().any(|(_, states)| !states.is_empty()) {
                by_event.retain(|(_, states)| !states.is_empty());
            } else {
                by_event.truncate(1);
            }
            by_event
                .into_iter()
                .map(|(event, states)| {
                    let states: Vec<u16> = states.into_iter().collect();
                    serde_json::json!({
                        "event": event,
                        "states": crate::effect_plan::ids(tables, &states),
                    })
                })
                .collect()
        })
        .collect();
    Some(serde_json::json!({
        "count": slots.count,
        "arm": arm,
        "cancel": cancel,
        "slots": events,
    }))
}

/// Why a machine that arms delayed sends keeps the runtime's scheduler, in the
/// words its documentation repeats, or none for one that does not.
fn kept_scheduler(sends: &crate::effect_plan::DelayedSends) -> Option<String> {
    match sends {
        crate::effect_plan::DelayedSends::Scheduler(kept) => Some(kept.to_string()),
        _ => None,
    }
}

/// The name of each function of a compiled machine that `descriptions`
/// describe, one each, for a Rust machine to print it under (docs/adr/0234):
/// the first 64 bits of the SHA-256 of its description, in hexadecimal, or the
/// whole digest for two whose first 64 bits are alike, so the names are
/// distinct where the descriptions are. A description spells what a function
/// does by the ids and names no build of a product line changes, so every
/// build that prints a function names it alike, and the merge of the builds
/// writes it once.
fn rust_identity_names(descriptions: &[String]) -> Vec<String> {
    rust_names_by_digest(descriptions, 16)
}

/// [`rust_identity_names`] with names of `width` hexadecimal digits of the
/// digest, where no other description's digest begins alike.
fn rust_names_by_digest(descriptions: &[String], width: usize) -> Vec<String> {
    use sha2::{Digest, Sha256};

    let digests: Vec<String> = descriptions
        .iter()
        .map(|description| format!("{:x}", Sha256::digest(description.as_bytes())))
        .collect();
    let short = |digest: &str| digest[..width].to_string();
    digests
        .iter()
        .map(|digest| {
            let alike = digests
                .iter()
                .filter(|other| short(other) == short(digest))
                .count();
            if alike > 1 {
                digest.clone()
            } else {
                short(digest)
            }
        })
        .collect()
}

/// The machine of a document of the compiled class with a `<parallel>` or a
/// `<history>` as the Rust template prints it (docs/adr/0168, stage 3): the
/// plan of its configuration
/// ([`ConfiguredPlan`](crate::effect_plan::ConfiguredPlan)), spelled by the ids
/// and names the template declares, beside the policy's functions
/// [`rust_compiled_machine`] spells for a plan of rows (`enter`, `exit`,
/// `initial`, `guards`, `contents`) and one for each `<history>`'s default
/// content (`histories_content`).
///
/// What the printed body does with the configuration is under `configured`.
/// Every set of states, and every set of `<history>` elements, is a mask of the
/// unsigned integer the run keeps it in (`bits`), written in hexadecimal, or
/// `null` for the empty set, against which the template tests nothing:
/// `selection`, each event's atomic states (`bit`) and the candidates each
/// asks; `conflicts`, the pairs of
/// [`ConfiguredPlan::conflicts`](crate::effect_plan::ConfiguredPlan::conflicts);
/// `observed`, the row an observer is told of each transition; `contents`,
/// the transitions with content; `scopes`, the exit scope of each transition
/// that exits; `entries`, what each transition with targets enters, fixed or
/// through a `<history>`; `initial`, the entry into the initial
/// configuration; `record`, what each `<history>` records as its parent is
/// exited; `restores`, what a record restores below its parent; `exits` and
/// `enters`, the states with something to run as they are exited, in exit
/// order, or entered, in entry order, each with the states exited after it
/// (`after`) or entered up to it (`upto`); `top_finals`, the `<final>`s
/// whose entry ends the run; and `in_final`, isInFinalState of each compound
/// state and `<parallel>` that can be in a final state.
fn rust_configured_machine(
    lowered: &SCXMLModel,
    tables: &crate::document_tables::DocumentTables,
    plan: &crate::effect_plan::ConfiguredPlan,
    events: &[&str],
    null_event: u16,
) -> Option<serde_json::Value> {
    use crate::effect_plan::{PlanEntry, TransitionEntry};
    use serde_json::Value;

    let id = |state: u16| tables.states[usize::from(state)].id.as_str();
    let acts = CompiledActs {
        hooks: crate::effect_plan::StateHooks {
            model: lowered,
            tables,
            finals: &plan.finals,
            invoking: &plan.invoking,
        },
    };
    let mask = |set: u128| -> Value {
        if set == 0 {
            Value::Null
        } else {
            Value::String(format!("{set:#x}"))
        }
    };
    let bit = |number: u16| 1u128 << number;
    // Every number up to `number`, included.
    let upto = |number: u16| {
        if number >= 127 {
            u128::MAX
        } else {
            (1u128 << (number + 1)) - 1
        }
    };
    let every_state = u16::try_from(tables.states.len())
        .ok()
        .and_then(|count| count.checked_sub(1))
        .map_or(0, upto);
    let entry_json = |entry: &PlanEntry| {
        serde_json::json!({
            "enter": mask(entry.enter),
            "by_default": mask(entry.by_default),
            "owed": mask(entry.owed),
            "from": mask(entry.from),
        })
    };
    let bits = match plan.width {
        8 => "u8",
        16 => "u16",
        32 => "u32",
        64 => "u64",
        _ => "u128",
    };
    let numbers = |count: usize| (0..count).filter_map(|number| u16::try_from(number).ok());

    // Each `<history>` whose default transition has content, run after its
    // parent's entry when it is taken with nothing recorded.
    let history_content = |history: u16| {
        tables
            .histories
            .get(usize::from(history))
            .and_then(|row| lowered.history_states.get(&row.id))
            .is_some_and(|info| !info.default_actions.is_empty())
    };
    let histories_content: Vec<Value> = numbers(tables.histories.len())
        .filter(|&history| history_content(history))
        .map(|history| {
            serde_json::json!({
                "number": history,
                "id": tables.histories[usize::from(history)].id,
            })
        })
        .collect();

    let selection: Vec<Value> = plan
        .cells
        .iter()
        .map(|cell| {
            let asks: Vec<Value> = cell
                .asks
                .iter()
                .map(|ask| {
                    let candidates: Vec<Value> = ask
                        .candidates
                        .iter()
                        .map(|candidate| {
                            serde_json::json!({
                                "transition": candidate.transition,
                                "guarded": candidate.guarded,
                            })
                        })
                        .collect();
                    serde_json::json!({ "bit": mask(bit(ask.state)), "candidates": candidates })
                })
                .collect();
            // The null event's cell among them: a host may deliver the null
            // event itself, and the engine selects for it what it selects for
            // no event, the eventless transitions.
            if cell.event == null_event {
                serde_json::json!({ "null": true, "asks": asks })
            } else {
                serde_json::json!({ "event": events[usize::from(cell.event)], "asks": asks })
            }
        })
        .collect();
    let eventless = plan.cells.iter().any(|cell| cell.event == null_event);
    let conflicts: Vec<Value> = plan
        .conflicts
        .iter()
        .map(|pair| {
            serde_json::json!({
                "kept": pair.kept,
                "candidate": pair.candidate,
                "kept_wins": pair.kept_wins,
            })
        })
        .collect();
    let observed: Vec<Value> = plan
        .transitions
        .iter()
        .map(|transition| {
            serde_json::json!({
                "transition": transition.transition,
                "source": id(transition.source),
                "index": transition.index_in_source,
            })
        })
        .collect();
    let contents: Vec<u16> = plan
        .transitions
        .iter()
        .filter(|transition| transition.content)
        .map(|transition| transition.transition)
        .collect();
    let scopes: Vec<Value> = plan
        .transitions
        .iter()
        .filter(|transition| transition.exits != 0)
        .map(|transition| {
            serde_json::json!({
                "transition": transition.transition,
                "exits": mask(transition.exits),
            })
        })
        .collect();
    let mut restored: Vec<u16> = Vec::new();
    let entries: Vec<Value> = plan
        .transitions
        .iter()
        .filter_map(|transition| match &transition.entry {
            TransitionEntry::Nothing => None,
            TransitionEntry::Fixed(entry) => Some(serde_json::json!({
                "transition": transition.transition,
                "fixed": entry_json(entry),
            })),
            TransitionEntry::History {
                history,
                default,
                above,
            } => {
                if !restored.contains(history) {
                    restored.push(*history);
                }
                Some(serde_json::json!({
                    "transition": transition.transition,
                    "history": {
                        "number": history,
                        "default": entry_json(default),
                        "above": entry_json(above),
                    },
                }))
            }
        })
        .collect();
    restored.sort_unstable();
    let record: Vec<Value> = plan
        .histories
        .iter()
        .filter(|history| history.records != 0)
        .map(|history| {
            serde_json::json!({
                "number": history.history,
                "parent": mask(bit(history.parent)),
                "mask": mask(history.records),
            })
        })
        .collect();
    let restores: Vec<Value> = plan
        .histories
        .iter()
        .filter(|history| restored.contains(&history.history))
        .map(|history| {
            let steps: Vec<Value> = history
                .restore
                .iter()
                .map(|step| {
                    serde_json::json!({
                        "when": mask(step.when),
                        "enter": mask(step.enter),
                        "by_default": mask(step.by_default),
                    })
                })
                .collect();
            serde_json::json!({ "number": history.history, "steps": steps })
        })
        .collect();
    // The states with something to run as they are exited, in exit order:
    // last first.
    let exits: Vec<Value> = numbers(tables.states.len())
        .rev()
        .filter(|&state| acts.hooks.exits(state))
        .map(|state| {
            serde_json::json!({
                "number": state,
                "bit": mask(bit(state)),
                "after": mask(every_state & !upto(state)),
            })
        })
        .collect();
    // The states with something to run as they are entered, in entry order.
    let enters: Vec<Value> = numbers(tables.states.len())
        .filter_map(|state| {
            let histories: Vec<Value> = numbers(tables.histories.len())
                .filter(|&history| {
                    tables.histories[usize::from(history)].parent == state
                        && history_content(history)
                })
                .map(|history| serde_json::json!({ "number": history, "bit": mask(bit(history)) }))
                .collect();
            let acting = acts.hooks.enters(state)
                || acts.hooks.initial(state)
                || acts.hooks.invokes(state)
                || !histories.is_empty();
            acting.then(|| {
                serde_json::json!({
                    "number": state,
                    "id": id(state),
                    "bit": mask(bit(state)),
                    "upto": mask(upto(state)),
                    "enter": acts.hooks.enters(state),
                    "initial": acts.hooks.initial(state),
                    "invokes": acts.hooks.invokes(state),
                    "histories": histories,
                })
            })
        })
        .collect();
    let in_final: Vec<Value> = plan
        .in_final
        .iter()
        .filter_map(|state| {
            let groups: Vec<Value> = state
                .groups
                .as_ref()?
                .iter()
                .map(|&group| mask(group))
                .collect();
            Some(serde_json::json!({ "id": id(state.state), "groups": groups }))
        })
        .collect();
    let functions = acts.functions()?;
    Some(serde_json::json!({
        "timed": plan.keeps_time,
        "macrostep": plan.macrostep,
        "done_data": plan.keeps_done_data,
        "invokes": !plan.invoking.is_empty(),
        "autoforward": plan.autoforward,
        "eventless": eventless,
        "enter": functions.enter,
        "exit": functions.exit,
        "initial": functions.initial,
        "guards": functions.guards,
        "contents": functions.contents,
        "histories_content": histories_content,
        "configured": {
            "bits": bits,
            "records": plan.histories.len(),
            "capacity": plan.capacity,
            "atomic": mask(plan.atomic),
            "selection": selection,
            "conflicts": conflicts,
            "observed": observed,
            "contents": contents,
            "scopes": scopes,
            "entries": entries,
            "initial": entry_json(&plan.initial),
            "record": record,
            "restores": restores,
            "exits": exits,
            "enters": enters,
            "top_finals": mask(plan.top_finals),
            "in_final": in_final,
        },
    }))
}

/// What each state and each written transition of a machine printed as its
/// own transition body has to run, spelled for the template: the hooks each
/// state runs as the plan reads them ([`StateHooks`]), one reading for both
/// plans (docs/adr/0168, stages 2 and 3), so the policy's functions of either
/// are chosen alike.
///
/// [`StateHooks`]: crate::effect_plan::StateHooks
struct CompiledActs<'m> {
    hooks: crate::effect_plan::StateHooks<'m>,
}

/// The policy's functions a printed body calls, as the template names them:
/// one for each state's onentry, onexit and initial content that has a call,
/// and for each written transition's guard and content.
struct PolicyFunctions {
    /// Each state's entry function, with whether it ends in what a `<final>`'s
    /// entry does after its `<onentry>` (`final`).
    enter: Vec<serde_json::Value>,
    /// Each state's exit function, with whether it ends in the cancel of the
    /// invocations the state holds (`cancels`).
    exit: Vec<serde_json::Value>,
    /// Each compound state's initial content.
    initial: Vec<serde_json::Value>,
    /// Each written transition's guard.
    guards: Vec<serde_json::Value>,
    /// Each written transition's content.
    contents: Vec<serde_json::Value>,
}

impl<'m> CompiledActs<'m> {
    fn id(&self, state: u16) -> &'m str {
        self.hooks.tables.states[usize::from(state)].id.as_str()
    }

    /// The states active while the entry, the initial content or the exit of
    /// `state` runs in a machine whose configuration is one path down the tree:
    /// it and its ancestors, since no state below it is entered before it or
    /// left after it. What the template answers an `In()` of that content from
    /// (`in_configuration`); a document whose configuration is more than one path
    /// is of the class only where it asks none.
    fn active(&self, state: u16) -> Vec<&'m str> {
        crate::effect_plan::ids(
            self.hooks.tables,
            &crate::effect_plan::active_from(self.hooks.tables, state),
        )
    }

    /// The policy's functions; `None` for tables of more transitions than a
    /// `TransitionId` numbers. A guard and a content are each named by the number
    /// of their transition (`name`).
    fn functions(&self) -> Option<PolicyFunctions> {
        use crate::document_tables::TransitionOrigin;

        let states =
            || (0..self.hooks.tables.states.len()).filter_map(|number| u16::try_from(number).ok());
        let enter = states()
            .filter(|&number| self.hooks.enters(number))
            .map(|number| {
                serde_json::json!({
                    "number": number,
                    "id": self.id(number),
                    "active": self.active(number),
                    "final": self.hooks.finishes(number),
                })
            })
            .collect();
        let exit = states()
            .filter(|&number| self.hooks.exits(number))
            .map(|number| {
                serde_json::json!({
                    "number": number,
                    "id": self.id(number),
                    "active": self.active(number),
                    "cancels": self.hooks.invokes(number),
                })
            })
            .collect();
        let initial = states()
            .filter(|&number| self.hooks.initial(number))
            .map(|number| {
                serde_json::json!({
                    "number": number,
                    "id": self.id(number),
                    "active": self.active(number),
                })
            })
            .collect();
        let mut guards: Vec<serde_json::Value> = Vec::new();
        let mut contents: Vec<serde_json::Value> = Vec::new();
        for (number, row) in self.hooks.tables.transitions.iter().enumerate() {
            let (TransitionOrigin::Written { index_in_source }, Some(source)) =
                (row.origin, row.source)
            else {
                continue;
            };
            let function = || {
                serde_json::json!({
                    "number": number,
                    "name": number,
                    "active": [],
                    "source": self.id(source),
                    "index": index_in_source,
                })
            };
            let transition = u16::try_from(number).ok()?;
            if crate::effect_plan::is_guarded(self.hooks.model, self.hooks.tables, transition) {
                guards.push(function());
            }
            if row.has_content {
                contents.push(function());
            }
        }
        Some(PolicyFunctions {
            enter,
            exit,
            initial,
            guards,
            contents,
        })
    }
}

/// `text`, a condition or a statement of a Rust machine, with each test of
/// whether a state is active (`In()`) asked of the engine, which keeps the
/// configuration (docs/adr/0064), and the state resolved here to its variant
/// of `<machine_name>State`.
///
/// Two spellings reach it: a pure `In()` condition as the parser writes it
/// (`this->isStateActive("s")`) and a sce-static expression as
/// `forge::static_lowering` lowers it (`self.is_state_active("s")`). A name
/// that is no state of the document, a `<history>` among them, is never in a
/// configuration, so its test is `false`.
fn rust_in_predicate(text: &str, machine_name: &str, states: &BTreeSet<String>) -> String {
    crate::effect_plan::in_predicate::IN_STATE
        .replace_all(text, |caps: &regex::Captures<'_>| {
            let id = &caps[1];
            if states.contains(id) {
                format!(
                    "engine.is_active({machine_name}State::{})",
                    filters::to_state_variant(id.to_string())
                )
            } else {
                "false".to_string()
            }
        })
        .into_owned()
}

/// `body`, a function of the policy that a machine printed as its own
/// transition body calls, with each `In()` [`rust_in_predicate`] asks of the
/// engine answered from `active`, the states of the configuration the function
/// runs in (docs/adr/0168, the amendment of 2026-12-17). Each state asked is one
/// constant at the head of the body, so what is written there stays the
/// document's condition and the compiler folds it.
fn in_configuration(body: &str, machine_name: &str, active: &[String]) -> String {
    let asks = format!("engine.is_active({machine_name}State::");
    let mut pieces = body.split(asks.as_str());
    let mut answered = pieces.next().unwrap_or_default().to_string();
    let mut asked: BTreeSet<&str> = BTreeSet::new();
    for piece in pieces {
        let (state, rest) = piece.split_once(')').unwrap_or((piece, ""));
        asked.insert(state);
        answered.push_str("SCE_IN_");
        answered.push_str(state);
        answered.push_str(rest);
    }
    let active: BTreeSet<String> = active
        .iter()
        .map(|id| filters::to_state_variant(id.clone()))
        .collect();
    let constants: String = asked
        .into_iter()
        .map(|state| {
            format!(
                "        #[allow(non_upper_case_globals)]\n        const SCE_IN_{state}: bool = {};\n",
                active.contains(state)
            )
        })
        .collect();
    constants + &answered
}

/// The filters a Rust machine's templates read that depend on its document:
/// `rust_in_predicate` ([`rust_in_predicate`]) and `in_configuration`
/// ([`in_configuration`]).
fn register_rust_dynamic_filters(env: &mut Environment, model: &SCXMLModel, machine_name: &str) {
    let states: BTreeSet<String> = model.states.keys().cloned().collect();
    let machine = machine_name.to_string();
    env.add_filter("rust_in_predicate", move |text: String| -> String {
        rust_in_predicate(&text, &machine, &states)
    });
    let machine = machine_name.to_string();
    env.add_filter(
        "in_configuration",
        move |body: String, active: Vec<String>| -> String {
            in_configuration(&body, &machine, &active)
        },
    );
}

/// [`generate_with_options`] with the buffers sized by `bounds` rather than by
/// `model`'s own: a variant of a product line generated for the machine of
/// every build is given the document's, which hold each variant (ADR 0057 §9).
/// Each unit of `externs` is named by the path the build names for it, and held
/// to the digest of the document the machine read (docs/adr/0174, as amended
/// 2026-12-22).
pub fn generate_rust_within(
    model: &SCXMLModel,
    template_dir: &Path,
    options: &StatechartCodegenOptions,
    bounds: &RustBounds,
    externs: &crate::forge::extern_unit::ExternUnits,
) -> Result<String, GenerateError> {
    let lowered = crate::host_processor_analyzer::lower_mesh(model, Language::Rust);
    let model = lowered.as_ref();
    reject_static_datamodel_in_unsupported_lang(model, Language::Rust)?;
    reject_instance_origins_in_unsupported_lang(model, Language::Rust)?;
    reject_host_handles_in_unsupported_lang(model, Language::Rust)?;
    reject_links_in_unsupported_lang(model, Language::Rust)?;
    reject_lent_in_unsupported_lang(model, Language::Rust)?;
    reject_principal_in_unsupported_lang(model, Language::Rust)?;
    reject_grown_places_in_unsupported_lang(model, Language::Rust)?;
    reject_unscripted_finalize(model, Language::Rust)?;
    reject_native_conditions_in_unsupported_lang(model, "Rust")?;
    reject_native_scripts_in_unsupported_lang(model, "Rust")?;
    reject_silently_folded_conds(model)?;
    let mut env = new_env();
    load_templates(&mut env, template_dir, Language::Rust)?;
    filters::register_filters(&mut env, &document_scope(model));
    render_rust(&mut env, model, options, bounds, externs)
}

/// Render the `mod.rs` module index for a generated Rust state-machine
/// directory.
///
/// Separate from [`generate_with_options`] because it is a separate
/// artifact with its own drift header, but it goes through the same
/// template environment so its SCE-MAP marker is rendered by the one
/// macro that owns the marker shape —
/// and points at the machine's real source location rather than a
/// hand-written guess.
pub fn generate_rust_module_index(
    model: &SCXMLModel,
    template_dir: &Path,
    module_stem: &str,
) -> Result<String, GenerateError> {
    let mut env = new_env();
    load_templates(&mut env, template_dir, Language::Rust)?;
    filters::register_filters(&mut env, &document_scope(model));
    let tmpl = env
        .get_template("module_index.rs.jinja2")
        .map_err(|e| GenerateError::TemplateLoad(e.to_string()))?;
    tmpl.render(minijinja::context! {
        model => minijinja::Value::from_serialize(model),
        module_stem => module_stem,
    })
    .map_err(|e| GenerateError::TemplateRender(e.to_string()))
}

/// The module index an `OUT_DIR` artifact needs, where the module file is
/// not a sibling of the source that names it.
///
/// Same two lines [`generate_rust_module_index`] emits, from the same
/// template, with a `#[path]` naming `module_file` absolutely. The
/// consumer `include!`s the result; `include!` accepts it because every
/// line is an item or an outer attribute, and the `mod` then loads the
/// generated machine as a module **file**, where its inner attributes and
/// inner doc comments are legal.
///
/// That is the whole point of the indirection. The generated machine
/// opens with an audited suppression budget spelled as inner attributes;
/// `include!`ing the machine directly puts those attributes in expansion
/// position, where rustc refuses them, so consumers stripped the lines
/// and replaced the budget with a blanket `#![allow(warnings)]` of their
/// own. Two independent consumers reached that same workaround
/// byte-for-byte. Through this shim they delete nothing and the budget
/// arrives as SCE audited it.
///
/// `unit` is the machine's text, whose own `SCE-MAP:` marker the declaration
/// carries ([`declared_marker`]).
pub fn generate_rust_include_shim(
    template_dir: &Path,
    module_stem: &str,
    module_file: &Path,
    unit: &str,
) -> Result<String, GenerateError> {
    render_path_shim(
        template_dir,
        "module_index.rs.jinja2",
        unit,
        minijinja::context! {
            module_stem => module_stem,
            module_path => rust_path_literal(module_file),
        },
    )
}

/// The declaration `generate --emit include` writes beside a unit that is
/// no statechart's machine (docs/adr/0111, D6): `#[path = "<module_file>"]
/// pub mod <module_name>;`, which a consumer `include!`s where it would
/// declare the module. It is read for the reason
/// [`generate_rust_include_shim`] gives: the unit is loaded as a module
/// file, its inner attributes intact. A unit is declared as its module rather
/// than re-exported as a machine is, so two units that name an item alike
/// stay apart where both are included. `unit` is the unit's text, whose own
/// `SCE-MAP:` marker the declaration carries ([`declared_marker`]).
pub fn generate_rust_module_shim(
    template_dir: &Path,
    module_name: &str,
    module_file: &Path,
    unit: &str,
) -> Result<String, GenerateError> {
    render_module_shim(template_dir, module_name, module_file, unit, false)
}

/// The declaration `generate --emit include --test-vectors` writes beside a
/// unit's tests, `<unit>_test.rs` (docs/adr/0111, D6): `#[cfg(test)]
/// #[path = "<module_file>"] mod <module_name>;`, which a consumer
/// `include!`s beside the unit's own declaration. The tests read the unit
/// through `super`, so the two are declared in one module, and only a test
/// build compiles them; the module is private, as a crate's tests are.
pub fn generate_rust_test_module_shim(
    template_dir: &Path,
    module_name: &str,
    module_file: &Path,
    unit: &str,
) -> Result<String, GenerateError> {
    render_module_shim(template_dir, module_name, module_file, unit, true)
}

/// `module_shim.rs.jinja2` for the module `module_name` read from
/// `module_file`, the tests of a unit when `test`.
fn render_module_shim(
    template_dir: &Path,
    module_name: &str,
    module_file: &Path,
    unit: &str,
    test: bool,
) -> Result<String, GenerateError> {
    render_path_shim(
        template_dir,
        "module_shim.rs.jinja2",
        unit,
        minijinja::context! {
            module_name => module_name,
            module_path => rust_path_literal(module_file),
            test => test,
        },
    )
}

/// The marker a declaration of `unit` carries: the first `SCE-MAP:` marker
/// the unit carries, read back ([`crate::forge::sourcemap::read_marker`]),
/// as the arguments of the marker macro (`marker_loc`, `marker_state`,
/// `marker_artifact`). A declaration is generated code, and every generated
/// file carries a marker (ARCHITECTURE.md, "Traceability Ownership
/// Boundary"); the one it carries names the symbol it declares, at the
/// location the unit states for it, so there is no second derivation of
/// that location to drift. A unit that carries none gives none.
fn declared_marker(unit: &str) -> minijinja::Value {
    let marker = unit
        .lines()
        .find_map(|line| crate::forge::sourcemap::read_marker(line).and_then(Result::ok));
    let Some(marker) = marker else {
        return minijinja::context! {};
    };
    let mut attribution = marker.attribution;
    // The artifact is the last field and the state, when there is one, the
    // field before it (`crate::forge::sourcemap::SourceMarker`).
    let artifact = attribution.pop().unwrap_or_default();
    let state = attribution.pop().unwrap_or_default();
    minijinja::context! {
        marker_loc => minijinja::context! {
            file => marker.scxml_file,
            line => marker.scxml_line,
        },
        marker_state => state,
        marker_artifact => artifact,
    }
}

/// A declaration of a module by its file's path, rendered from the Rust
/// template `template` with `context` and the marker of `unit`
/// ([`declared_marker`]): the one environment the declarations of
/// [`generate_rust_include_shim`] and [`generate_rust_module_shim`] are
/// rendered in.
fn render_path_shim(
    template_dir: &Path,
    template: &str,
    unit: &str,
    context: minijinja::Value,
) -> Result<String, GenerateError> {
    let mut env = new_env();
    load_templates(&mut env, template_dir, Language::Rust)?;
    // No document, and none is needed: a declaration renders items naming a
    // path, and the one thing a scope decides — which identifiers an
    // authored expression may read — has no expression here to decide it
    // for.
    filters::register_filters(&mut env, &Arc::new(DocumentScope::installed()));
    let tmpl = env
        .get_template(template)
        .map_err(|e| GenerateError::TemplateLoad(e.to_string()))?;
    tmpl.render(minijinja::context! { ..context, ..declared_marker(unit) })
        .map_err(|e| GenerateError::TemplateRender(e.to_string()))
}

/// `module_file` as a Rust string literal. Rust's own `Debug` for `str` is
/// the escaper: it produces a valid literal for any path the filesystem can
/// name, including the backslashes a Windows `OUT_DIR` carries.
fn rust_path_literal(module_file: &Path) -> String {
    format!("{:?}", module_file.to_string_lossy())
}

/// The files a document declaring `sce:transition-function="emit"` is
/// generated with beside its machine, in `language` (SCE Accepted Subset
/// §2.21, `docs/SCE_TRANSITION_FUNCTION.md`); none for a document that does
/// not declare it.
///
/// The seam every backend's function goes through. Each language is one arm
/// of [`TransitionFunctionTarget::of`]: a template that renders
/// [`crate::model::TransitionFunction`] and nothing else, the file it writes,
/// and the names the file is spelled under. The value is the generator's
/// ([`crate::model::SCXMLModel::emitted_transition_function`], set where the
/// run's digest is known), so a backend is an arm and a template and leaves
/// the producer alone.
///
/// `naming` is the run's choice of where the MACHINE's names live — the
/// prefixes `--cpp-namespace-prefix`, `--kotlin-package-prefix` and
/// `--c-symbol-prefix` set — which the function follows, so that the two
/// files of one machine share one root wherever the run put it.
///
/// A declared document reached without the value gets no file in any backend.
/// Only `check` reaches here so, and it renders nothing it keeps: a route that
/// keeps what it renders and computes no digest refuses the declaration first
/// (`crate::bind_run_digest` is how a route that has one sets the value), and
/// what the declaration does not admit is refused before this, whoever asks.
pub fn transition_function_files(
    model: &SCXMLModel,
    templates: TemplateSource<'_>,
    input_stem: &str,
    language: Language,
    naming: TransitionFunctionNaming<'_>,
) -> Result<Vec<(String, String)>, GenerateError> {
    if !model.transition_function_declared || model.emitted_transition_function.is_none() {
        return Ok(Vec::new());
    }
    let target = TransitionFunctionTarget::of(model, input_stem, language, naming);
    let mut env = new_env();
    templates.load(&mut env, language)?;
    let scope = document_scope(model);
    match language {
        Language::Rust => filters::register_filters(&mut env, &scope),
        Language::Cpp => filters::register_cpp_filters(&mut env, &scope),
        Language::C11 => filters::register_c11_filters(&mut env, &scope),
        Language::Go => filters::register_go_filters(&mut env, &scope),
        Language::Kotlin => filters::register_kotlin_filters(&mut env, &scope),
        Language::Python => filters::register_python_filters(&mut env, &scope),
        Language::Swift => filters::register_swift_filters(&mut env, &scope),
    }
    let code = render_transition_function(&mut env, model, &target)?;
    Ok(vec![(target.file, code)])
}

/// Where the run put the machine's names, which the transition function
/// generated beside it follows (see [`transition_function_files`]). `None`
/// in a field is that backend's default root, as it is for the machine.
#[derive(Debug, Clone, Copy, Default)]
pub struct TransitionFunctionNaming<'a> {
    /// `--cpp-namespace-prefix`: the machine is `SCE::Generated::<prefix>::<name>`.
    pub cpp_namespace_prefix: Option<&'a str>,
    /// `--kotlin-package-prefix`: the machine's package is `<prefix>.<name>`.
    pub kotlin_package_prefix: Option<&'a str>,
    /// `--c-symbol-prefix`: every C11 symbol of the machine is `<prefix>_<name>_…`.
    pub c_symbol_prefix: Option<&'a str>,
}

/// What C11 writes after `<machine>` and before every symbol of a machine's
/// transition function (`<machine>_transition_function_<name>`). A reader C11
/// gives a variable is `<machine>_<variable>`, so a variable spelled with this
/// infix would land among the function's symbols, and
/// [`crate::reader_names::reserved`] holds it off them.
pub(crate) const TRANSITION_FUNCTION_C_INFIX: &str = "_transition_function";

/// One backend's transition function: the template that renders it, the file
/// it is written to (relative to the output directory), and the names the
/// template is handed, each computed here once.
///
/// The names are the language's own root for the function, chosen so that it
/// and the machine never declare the same name in one build unit: Rust,
/// Python, Go and Kotlin put it in a module, package directory or package of
/// its own named `<machine>_transition_function`; C++ nests a
/// `transition_function` namespace in the machine's; C, which has no
/// namespace, prefixes every symbol with `<machine>_transition_function_`,
/// where every symbol of the machine is `<machine>_` followed by something
/// else (`docs/SCE_TRANSITION_FUNCTION.md`).
struct TransitionFunctionTarget {
    template: &'static str,
    file: String,
    names: minijinja::Value,
}

impl TransitionFunctionTarget {
    fn of(
        model: &SCXMLModel,
        input_stem: &str,
        language: Language,
        naming: TransitionFunctionNaming<'_>,
    ) -> Self {
        let template = transition_function_template(language);
        match language {
            Language::Rust => Self {
                template,
                file: format!("{input_stem}_transition_function.rs"),
                // The machine's own state and event derives, without a
                // caller's extras: an extra names a crate
                // (`serde::Serialize`), and this file names none.
                names: minijinja::context! {
                    state_derives_attr =>
                        crate::rust_derive_policy::RustDeriveCategory::StatechartState.derives_attr(),
                    event_derives_attr =>
                        crate::rust_derive_policy::RustDeriveCategory::StatechartEvent.derives_attr(),
                },
            },
            Language::Cpp => {
                let cpp_namespace = format!(
                    "SCE::Generated::{}{}::transition_function",
                    cpp_namespace_segment(naming.cpp_namespace_prefix),
                    model.name
                );
                Self {
                    template,
                    file: format!("{input_stem}_transition_function.h"),
                    names: minijinja::context! {
                        header_guard => cpp_include_guard(&cpp_namespace, ""),
                        cpp_namespace => cpp_namespace,
                    },
                }
            }
            Language::C11 => Self {
                template,
                file: format!("{input_stem}_transition_function.h"),
                names: minijinja::context! {
                    c_prefix => format!(
                        "{}{}{TRANSITION_FUNCTION_C_INFIX}",
                        c_symbol_segment(naming.c_symbol_prefix),
                        model.name
                    ),
                },
            },
            Language::Go => {
                // A Go package is a directory, so the function's package is
                // one of its own inside the machine's output directory, named
                // as the machine's package is (`to_snake_case`, which the
                // machine template applies to the same name).
                let package = format!("{}_transition_function", go_machine_package(&model.name));
                Self {
                    template,
                    file: format!(
                        "{package}/{}",
                        crate::go_file_name::go_file_name(input_stem, "_transition_function")
                    ),
                    names: minijinja::context! { go_package => package },
                }
            }
            Language::Kotlin => Self {
                template,
                file: format!("{input_stem}TransitionFunction.kt"),
                names: minijinja::context! {
                    kotlin_package => format!(
                        "{}_transition_function",
                        kotlin_machine_package(naming.kotlin_package_prefix, &model.name)
                    ),
                },
            },
            Language::Python => Self {
                template,
                file: format!("{input_stem}_transition_function.py"),
                names: minijinja::context! {},
            },
            // A Swift module is the build unit every machine of a target shares, so the
            // function's names live in a caseless enum of their own, named for the machine
            // as the machine's types are (`<Machine>State`) and ending in the function.
            Language::Swift => Self {
                template,
                file: format!("{input_stem}_transition_function.swift"),
                names: minijinja::context! {
                    swift_namespace => format!(
                        "{}TransitionFunction",
                        filters::to_pascal_case(model.name.clone())
                    ),
                },
            },
        }
    }
}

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
    filters::to_snake_case(name.to_string())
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

/// The `<prefix>::` segment `--cpp-namespace-prefix` nests a machine's
/// namespace under (`SCE::Generated::<prefix>::<name>`), empty when unset.
fn cpp_namespace_segment(prefix: Option<&str>) -> String {
    match prefix {
        Some(p) if !p.is_empty() => format!("{p}::"),
        _ => String::new(),
    }
}

/// The include guard of a C++ header whose declarations live in `namespace`
/// (`SCE::Generated::<prefix>::<name>`), `part` naming the header among those
/// of the namespace (`_SM`, `_SM_SAVED`). A header is guarded by the identity
/// of what it declares and not by its path, so the same header written into two
/// output directories is one definition where both are included
/// (docs/adr/0236, D1).
pub fn cpp_include_guard(namespace: &str, part: &str) -> String {
    let stem: Vec<String> = namespace
        .split("::")
        .filter(|segment| !segment.is_empty())
        .map(str::to_uppercase)
        .collect();
    format!("{}{part}_H", stem.join("_"))
}

/// The `<prefix>_` `--c-symbol-prefix` writes before every C11 symbol of a
/// machine, empty when unset.
fn c_symbol_segment(prefix: Option<&str>) -> String {
    match prefix {
        Some(p) if !p.is_empty() => format!("{p}_"),
        _ => String::new(),
    }
}

/// Where a render reads its templates: the tree on disk, or the strings a
/// caller with no filesystem hands over (the embedded registry, WASM).
#[derive(Clone, Copy)]
pub enum TemplateSource<'a> {
    /// A template directory, read through [`load_templates`].
    Directory(&'a Path),
    /// Named template texts, as [`crate::template_registry::embedded_templates_for`]
    /// returns them.
    Strings(&'a [(&'a str, &'a str)]),
}

impl TemplateSource<'_> {
    /// Register this source's templates for `backend` in `env`.
    fn load(self, env: &mut Environment<'_>, backend: Language) -> Result<(), GenerateError> {
        match self {
            TemplateSource::Directory(dir) => load_templates(env, dir, backend),
            TemplateSource::Strings(templates) => load_template_strings(env, templates, backend),
        }
    }
}

/// One backend's transition function file: the model the templates read the
/// value through, the license header's configuration, and the target's names.
fn render_transition_function(
    env: &mut Environment,
    model: &SCXMLModel,
    target: &TransitionFunctionTarget,
) -> Result<String, GenerateError> {
    let tmpl = env
        .get_template(target.template)
        .map_err(|e| GenerateError::TemplateLoad(format!("Template load error: {e}")))?;
    // The marker names the machine's position as the machine's own marker
    // does, in the coordinates a generated file carries.
    let mut model_artifact = model.clone();
    model_artifact.into_artifact_coordinates();
    let ctx = minijinja::context! {
        model => minijinja::Value::from_serialize(&model_artifact),
        license_config => minijinja::Value::from_serialize(license_config()),
        ..target.names.clone()
    };
    tmpl.render(ctx).map_err(render_error)
}

/// Generate Rust code using pre-loaded template strings (WASM-compatible).
///
/// See [`StatechartCodegenOptions::no_std`] for `no_std` semantics. The
/// WASM surface exposes only the `no_std` knob today (no consumer
/// injects extra derives through the in-memory template path).
pub fn generate_with_templates(
    model: &SCXMLModel,
    templates: &[(&str, &str)],
    no_std: bool,
) -> Result<String, GenerateError> {
    let bounds = RustBounds::of(model);
    let lowered = crate::host_processor_analyzer::lower_mesh(model, Language::Rust);
    let model = lowered.as_ref();
    reject_static_datamodel_in_unsupported_lang(model, Language::Rust)?;
    reject_instance_origins_in_unsupported_lang(model, Language::Rust)?;
    reject_host_handles_in_unsupported_lang(model, Language::Rust)?;
    reject_links_in_unsupported_lang(model, Language::Rust)?;
    reject_lent_in_unsupported_lang(model, Language::Rust)?;
    reject_principal_in_unsupported_lang(model, Language::Rust)?;
    reject_grown_places_in_unsupported_lang(model, Language::Rust)?;
    reject_unscripted_finalize(model, Language::Rust)?;
    reject_native_conditions_in_unsupported_lang(model, "Rust")?;
    reject_native_scripts_in_unsupported_lang(model, "Rust")?;
    reject_silently_folded_conds(model)?;
    let mut env = new_env();
    load_template_strings(&mut env, templates, Language::Rust)?;
    filters::register_filters(&mut env, &document_scope(model));
    render_rust(
        &mut env,
        model,
        &StatechartCodegenOptions {
            no_std,
            ..Default::default()
        },
        &bounds,
        &crate::forge::extern_unit::ExternUnits::default(),
    )
}

/// The code `language`'s generator adds to a machine for `model` beside what
/// its templates render: the `<sce:action>` interface, the typed payload
/// channel, and a typed host-run invoke's interface — each from the same
/// builder the render calls, with the same inputs.
///
/// Read by [`crate::reader_names::assign`], which must not give a reader a
/// name these define: the template scan cannot see them, because they are
/// spelled in Rust rather than in a template.
///
/// ⚠ A typed invoke's interface is emitted only once the host declares its
/// type, and that happens after analysis names the readers. So here every
/// typed invoke counts as declared: a name reserved for an interface that is
/// never emitted costs one reader, while one missed is generated code that
/// does not compile.
pub fn emitted_beside_templates(model: &SCXMLModel, language: Language) -> String {
    // Swift has no emitter, so nothing is written for it beside templates that
    // do not exist; the Swift builders join the match below with its emitter.
    if language == Language::Swift {
        return String::new();
    }
    // A declaration is per `type`, so it serves the type's untyped invokes
    // too — which is what gives the adapter its fallback.
    let mut model = model.clone();
    let typed_types: std::collections::BTreeSet<String> = model
        .states
        .values()
        .flat_map(|s| s.invokes.iter())
        .filter_map(|invoke| match invoke {
            crate::model::Invoke::Unsupported(info)
                if !info.request_record().is_empty() || !info.result_record().is_empty() =>
            {
                Some(info.invoke_type.clone())
            }
            _ => None,
        })
        .collect();
    for state in model.states.values_mut() {
        for invoke in &mut state.invokes {
            if let crate::model::Invoke::Unsupported(info) = invoke {
                if typed_types.contains(&info.invoke_type) {
                    info.host_served = true;
                }
            }
        }
    }
    let machine_name = filters::to_pascal_case(model.name.clone());
    let mut lowered = model.clone();
    // C11 names its types after the document's own name, as its render does.
    let native_name = if language == Language::C11 {
        model.name.clone()
    } else {
        machine_name.clone()
    };
    let native = crate::forge::native_action::render(&mut lowered, &native_name, language);
    let mut out = native.interface_def.clone();
    // A machine a lane refuses for an enum field of a typed request is never
    // generated there (docs/adr/0109, D0), so no interface of it is emitted, and
    // the lane's renderer, which holds no such field, is not asked for one.
    let emits_interface = crate::forge::standard_host::refuse_enum_request_fields(
        &model,
        crate::forge::standard_host::HostLane::Generated(language),
    )
    .is_ok();
    match language {
        Language::Rust => {
            let payload = crate::forge::generator::build_rust_event_payload(
                &model,
                &machine_name,
                &native.payload_events,
                "",
                "",
                false,
                &[],
            );
            for part in [payload.defs, payload.entries, payload.lift, payload.admit] {
                out.push_str(&part);
            }
            if let Some(static_enums) = request_field_enums(&model, &machine_name, language) {
                out.push_str(&crate::forge::host_invoker_interface::render_rust(
                    &model,
                    &machine_name,
                    "",
                    "",
                    false,
                    &static_enums,
                ));
            }
        }
        Language::Cpp => {
            let payload = crate::forge::generator::build_cpp_event_payload(
                &model,
                &native.payload_events,
                &[],
            );
            for part in [payload.defs, payload.policy_members, payload.inject_methods] {
                out.push_str(&part);
            }
            if let Some(static_enums) = request_field_enums(&model, &machine_name, language) {
                let host = crate::forge::host_invoker_interface::render_cpp(&model, &static_enums);
                out.push_str(&host.defs);
                out.push_str(&host.members);
            }
        }
        Language::C11 => {
            let payload = crate::forge::generator::build_c11_event_payload(
                &model,
                &native.payload_events,
                "",
                &[],
            );
            for part in [
                payload.defs,
                payload.entry_decls,
                payload.entry_defs,
                payload.lift_storage,
                payload.lift_decl,
                payload.lift_def,
            ] {
                out.push_str(&part);
            }
            // A record the render refuses (an optional text with no bound) is
            // refused again where the machine is generated, so nothing is
            // reserved for an interface that is never emitted.
            // The enums of the machine are handed to the completion of a call of
            // a seam alone, which is made under `sce-static`: a document with no
            // reader to name (`analyzer::readable_variables`), which is not
            // asked here.
            if let Some(Ok(host)) = emits_interface.then(|| {
                crate::forge::host_invoker_interface::render_c11(
                    &model,
                    &model.name,
                    &crate::forge::generator::c11_data_len("", &model.name),
                    &[],
                )
            }) {
                out.push_str(&host.decls);
                out.push_str(&host.defs);
            }
        }
        Language::Go => {
            let payload = crate::forge::generator::build_go_event_payload(
                &model,
                &native.payload_events,
                &[],
            );
            for part in [
                payload.defs,
                payload.policy_fields,
                payload.populate,
                payload.lift,
            ] {
                out.push_str(&part);
            }
            if emits_interface {
                out.push_str(&crate::forge::host_invoker_interface::render_go(
                    &model,
                    &machine_name,
                ));
            }
        }
        Language::Kotlin => {
            // The render's payload events are the native actions' and the
            // static datamodel's together; a document the static lowering
            // refuses is refused at render, and reserves only the rest here.
            let mut payload_events = native.payload_events.clone();
            let mut static_enums = Vec::new();
            if let Ok(lowering) =
                crate::forge::static_lowering::lower_kotlin(&mut lowered, &machine_name)
            {
                payload_events.extend(lowering.payload_events);
                out.push_str(&lowering.type_defs.join("\n"));
                static_enums = lowering.enums;
            }
            let payload = crate::forge::generator::build_kotlin_event_payload(
                &model,
                &payload_events,
                &static_enums,
            );
            for part in [
                payload.defs,
                payload.policy_fields,
                payload.populate,
                payload.inject_methods,
            ] {
                out.push_str(&part);
            }
            if emits_interface {
                let host =
                    crate::forge::host_invoker_interface::render_kotlin(&model, &machine_name);
                out.push_str(&host.defs);
                out.push_str(&host.members);
            }
        }
        Language::Python => {
            let payload = crate::forge::generator::build_python_event_payload(
                &model,
                &native.payload_events,
                &[],
            );
            for part in [payload.defs, payload.init, payload.populate, payload.inject] {
                out.push_str(&part);
            }
            if emits_interface {
                out.push_str(&crate::forge::host_invoker_interface::render_python(&model));
            }
        }
        // The Swift machine declares everything it needs in the templates' own
        // text; nothing is emitted ahead of them yet.
        Language::Swift => {}
    }
    out
}

/// The enums [`emitted_beside_templates`] hands the Rust or C++ host interface
/// ([`crate::forge::host_invoker_interface::render_rust`],
/// [`crate::forge::host_invoker_interface::render_cpp`]): those the static
/// lowering of `language` declares, read only for a machine whose typed
/// request holds an enum field, the one record that names them; empty for any
/// other. `None` when that lowering refuses the machine, which its render
/// refuses as well, so no interface of it is ever emitted.
fn request_field_enums(
    model: &SCXMLModel,
    machine_name: &str,
    language: Language,
) -> Option<Vec<crate::forge::static_lowering::StaticEnumType>> {
    if !crate::forge::host_invoker_interface::requests_hold_an_enum(model) {
        return Some(Vec::new());
    }
    let mut lowered = model.clone();
    let lowering = match language {
        Language::Rust => crate::forge::static_lowering::lower_rust(&mut lowered, machine_name),
        Language::Cpp => crate::forge::static_lowering::lower_cpp(&mut lowered, machine_name),
        // Only the Rust and C++ host interfaces are handed the enums; no other
        // backend's interface renders here.
        Language::Kotlin | Language::Go | Language::Python | Language::C11 | Language::Swift => {
            return Some(Vec::new())
        }
    };
    lowering.ok().map(|lowering| lowering.enums)
}

/// The machine's table of answer schemas (docs/adr/0087, section 4.1, item 2)
/// as every backend's template declares it: one row per schema the document
/// names with `sce:answer`, its `id`, its `json_schema` and its `gbnf`, the
/// texts [`SCXMLModel::answer_schemas`] holds, written by the payload grammar's
/// one fold. C and C++ hold each text in an array of its characters, whose
/// initializer is `json_schema_chars` and `gbnf_chars`, since no string literal
/// of either holds a text of any length (`forge::generator::c_text_initializer`);
/// C++'s is the `std::array` `json_schema_array` and `gbnf_array` name
/// (`forge::generator::cpp_text_array_type`). Empty for a machine that names
/// none, which declares no table.
fn answer_schemas_context(model: &SCXMLModel, lang: Language) -> minijinja::Value {
    let chars = matches!(lang, Language::C11 | Language::Cpp);
    let rows: Vec<serde_json::Value> = model
        .answer_schemas
        .iter()
        .map(|entry| {
            let mut row = serde_json::json!({
                "id": entry.id,
                "json_schema": entry.json_schema,
                "gbnf": entry.gbnf,
            });
            if chars {
                row["json_schema_chars"] =
                    crate::forge::generator::c_text_initializer(&entry.json_schema).into();
                row["gbnf_chars"] = crate::forge::generator::c_text_initializer(&entry.gbnf).into();
                row["json_schema_array"] =
                    crate::forge::generator::cpp_text_array_type(&entry.json_schema).into();
                row["gbnf_array"] =
                    crate::forge::generator::cpp_text_array_type(&entry.gbnf).into();
            }
            row
        })
        .collect();
    minijinja::Value::from_serialize(&rows)
}

/// docs/SCE_TEST_PROFILE.md §12.3: the component the profile's runtime drives
/// builds its machine itself when it starts, from its type alone
/// (`MachineFactory`), and a machine that declares `<sce:action>`s
/// (`declares_actions`) takes its host as `host`, a value the component is
/// given by nothing. So such a component is refused by name rather than built
/// around a host made up for it, on every backend whose machine takes its host
/// so.
fn refuse_a_test_component_host(
    model: &SCXMLModel,
    declares_actions: bool,
    host: &str,
) -> Result<(), GenerateError> {
    if declares_actions && model.test_component.is_some() {
        return Err(GenerateError::unsupported_at(
            format!(
                "test-component '{}' declares <sce:action>, whose host is {host} that the \
                 component the profile's runtime builds has no value of \
                 (docs/SCE_TEST_PROFILE.md §12.6)",
                model.name
            ),
            model.source_location.clone(),
        ));
    }
    Ok(())
}

fn render_rust(
    env: &mut Environment,
    model: &SCXMLModel,
    options: &StatechartCodegenOptions,
    bounds: &RustBounds,
    externs: &crate::forge::extern_unit::ExternUnits,
) -> Result<String, GenerateError> {
    // What the Rust backend does not lower of a composed value is refused by
    // name (docs/adr/0086, section 7.3), on every profile alike: the types it
    // holds one in are inline where there is no allocator (section 7.4).
    crate::forge::event_schema_check::composed_uses_unlowered(
        model,
        crate::forge::event_schema_check::ComposedLowering::of(Language::Rust),
    )?;
    let machine_name = filters::to_pascal_case(model.name.clone());

    // EventSchema MCU native lowering (step 2) —
    // the typed `_event.data` payload sum, its `type Payload` spelling, and
    // the per-transition native `matches!(…)` guards. The per-machine defs /
    // type / inject seams ride in the render context (no IR home); the
    // per-transition guards ride home on the transition's
    // `native_guard` via a single-language clone — co-located with
    // their owning transition so a per-state `transition_index` cannot
    // collide them across states.
    let mut model_lowered = model.clone();
    // Stamp each transition with the
    // symbol identity the sourcemap keys off, before any analysis pass
    // clones or serialises the transitions.
    symbol_mangling::stamp_symbol_attribution(&mut model_lowered);
    // §scxml-G-7: lower `<sce:action>` Custom Action Elements to native
    // host-trait dispatch (engine-free). Mutates each native action's
    // rendered call site on `model_lowered` and returns the generated
    // `Actions` trait plus the payload events those actions activate. When
    // the document has no native actions every output below collapses to the
    // empty string, so the emitted code is byte-identical to the pre-feature
    // baseline (the generic `Policy<A>` never appears).
    let native =
        crate::forge::native_action::render(&mut model_lowered, &machine_name, Language::Rust);
    // A Rust machine that declares `<sce:action>`s is a policy over its host.
    refuse_a_test_component_host(model, native.any, "a type parameter of the Rust machine")?;
    // SCE Accepted Subset §2.15: a `sce-static` document's every expression
    // lowered to Rust — its variables as the policy's fields — before the
    // payload channel is built, since the events whose payload a lowered
    // expression reads are ones that channel must carry.
    // docs/adr/0174, as amended 2026-12-22: an import line of a unit the build
    // names by its path names that path, through the one resolution the C++
    // machine reads too.
    let static_lowering = crate::forge::static_lowering::lower_rust_naming(
        &mut model_lowered,
        &machine_name,
        externs,
    )?;
    // The host `Actions` type parameter is `'static`: a host impl is a plain
    // owned type the engine keeps. A machine that holds a map over the runs
    // its opener lends (docs/adr/0206, D3 and D4) borrows them, so its policy
    // carries their life, first, and the compiler refuses any use of the
    // machine past them; one whose open values bound no such map borrows
    // nothing.
    let open_lifetime = static_lowering
        .fields
        .iter()
        .any(|field| field.open.is_some())
        .then_some(crate::forge::static_lowering::OPEN_LIFETIME);
    let (policy_generics_decl, policy_generics_use) = {
        let mut decl: Vec<String> = open_lifetime.iter().map(|l| l.to_string()).collect();
        let mut used = decl.clone();
        if native.any {
            decl.push(format!("A: {} + 'static", native.interface_name));
            used.push("A".to_string());
        }
        let generics = |parts: Vec<String>| {
            if parts.is_empty() {
                String::new()
            } else {
                format!("<{}>", parts.join(", "))
            }
        };
        (generics(decl), generics(used))
    };
    // docs/adr/0116, D3: the person behind an instance rides an event's metadata, whose
    // text fields a `no_std` runtime does not carry; such a machine is refused by name,
    // whether its document reads the person or its deployment proves one to it, whose
    // acts are then recorded as that person's (D7).
    if options.no_std {
        if let Some(alias) = model_lowered.principal.as_deref() {
            return Err(GenerateError::unsupported(format!(
                "`<scxml sce:principal=\"{alias}\">`: a no_std Rust machine holds no person an \
                 instance acts for, which an event carries as text (docs/adr/0116, D3)"
            )));
        }
        if model_lowered.principal_proved {
            return Err(GenerateError::unsupported(format!(
                "machine '{}': its deployment proves to it the person an instance acts for, \
                 whose acts it records as theirs, and a no_std Rust machine holds no person, \
                 which an event carries as text (docs/adr/0116, D7 and D10)",
                model.name
            )));
        }
    }
    // docs/adr/0109, D12: the values a deployment supplies are read from the
    // JSON of its configuration by the runtime's payload reader, which a
    // `no_std` build does not carry; such a machine is refused by name rather
    // than built with no way to read what it is built from.
    if options.no_std {
        if let Some(deployment) = &static_lowering.deployment {
            let first = deployment
                .values
                .first()
                .map(|value| value.id.as_str())
                .unwrap_or_default();
            return Err(GenerateError::unsupported(format!(
                "<data id=\"{first}\" sce:from=\"deployment\">: a no_std Rust machine has no \
                 reader of the JSON its deployment's configuration is written in \
                 (docs/adr/0109, D12)"
            )));
        }
        // docs/adr/0114, D1: an entry of the event journal is made by the
        // runtime's record codec and kept for the host core's write, neither of
        // which a `no_std` build carries.
        if let Some(event) = crate::forge::journal::first_journal_event(model) {
            return Err(GenerateError::unsupported(format!(
                "<send type=\"sce:journal\" event=\"{event}\">: a no_std Rust machine keeps no \
                 event journal, which the host core's write of its checkpoint appends \
                 (docs/adr/0114, D1)"
            )));
        }
        // docs/adr/0238, step 8: a revocation is sent to a processor the keyed pool
        // serves, through the registry of the engine's `std` profile.
        if let Some(send) = crate::forge::revocation::first(model) {
            return Err(GenerateError::unsupported(format!(
                "<send type=\"{}\" event=\"{}\">: a no_std Rust machine is no session of a keyed \
                 pool, whose write ends what the send names (docs/adr/0238, step 8)",
                crate::forge::revocation::SEND_TYPE,
                send.event
            )));
        }
        // docs/adr/0170, the amendment of order step 6, item 5: a breach of a
        // seam's contract is raised with the JSON that names what broke, built
        // by the runtime's `SeamBreach`, which a `no_std` build does not carry.
        if let Some(imported) = model.imported_seams.values().next() {
            return Err(GenerateError::unsupported(format!(
                "<sce:import kind=\"seam\" as=\"{}\">: a no_std Rust machine calls no seam, \
                 since the breach of a call's contract is raised with the JSON that names what \
                 broke, which a no_std runtime does not build (docs/adr/0170, the amendment of \
                 order step 6, item 5)",
                imported.alias
            )));
        }
        // docs/adr/0111, D1: the table of a link's instances is kept by the
        // engine's `std` profile, which runs the host-run invocations a dial
        // is and writes the JSON of the records its events carry.
        if let Some(kind) = model.link_kinds.first() {
            return Err(GenerateError::unsupported(format!(
                "<sce:import kind=\"link\" as=\"{}\">: a no_std Rust machine keeps no table of \
                 a link's instances, which the runtime's std profile keeps (docs/adr/0111, D1)",
                kind.alias
            )));
        }
    }
    let payload_events: std::collections::BTreeSet<String> = native
        .payload_events
        .iter()
        .chain(static_lowering.payload_events.iter())
        .cloned()
        .collect();
    let payload = crate::forge::generator::build_rust_event_payload(
        model,
        &machine_name,
        &payload_events,
        &policy_generics_decl,
        &policy_generics_use,
        options.no_std,
        &static_lowering.enums,
    );
    // docs/adr/0086, section 16.3: the class the machine is generated for, a
    // deployment's where one places it, which chooses where it keeps its
    // collections.
    let platform_class = model.platform_class.or(options.platform_class);
    let keeps_inline = crate::forge::composed_lowering::rust_machine_keeps_inline(platform_class);
    // docs/adr/0086, section 16.11: every use of the payload of an event the
    // machine's channel carries holds it whole in a frame, so a payload that
    // reserves more in place than the stack the machine's threads are given
    // overflows the first time it is made, and is refused here rather than
    // written.
    if let Some((held, budget)) =
        crate::forge::inline_size::first_payload_over_budget(model, keeps_inline, &payload.events)
    {
        let value = match &held.part {
            Some(part) => format!(
                "{} (its largest part `{}`, of type `{}`, at least {} bytes)",
                held.what, part.name, part.ty, part.bytes
            ),
            None => held.what.clone(),
        };
        // A machine nothing places keeps its collections in itself by default, so
        // its platform is what is missing, where every payload fits once the heap
        // holds them. One placed on a microcontroller is where it belongs.
        let fits_on_the_heap = || {
            crate::forge::inline_size::first_payload_over_budget(model, false, &payload.events)
                .is_none()
        };
        let unplaced = match platform_class {
            None if fits_on_the_heap() => Some(
                model
                    .deployed_as
                    .clone()
                    .unwrap_or_else(|| model.name.clone()),
            ),
            None
            | Some(
                crate::mesh::deploy::PlatformClass::Ap | crate::mesh::deploy::PlatformClass::Mcu,
            ) => None,
        };
        return Err(GenerateError::CodegenInlineValueOverStackBudget(Box::new(
            crate::forge::error::InlineValueOverStackBudget {
                document: model.name.clone(),
                value,
                bytes: held.bytes,
                budget,
                inline: keeps_inline,
                unplaced,
                at: model.source_location.clone(),
            },
        )));
    }
    // Under `sce-static` the static lowering wrote every guard; the typed
    // guards lowered here would be a second writer of the same slot.
    if model.datamodel != crate::model::Datamodel::SceStatic {
        crate::forge::generator::apply_native_guard_writes(
            &mut model_lowered,
            &payload.guard_writes,
        );
    }
    let static_published: Vec<&crate::forge::static_lowering::StaticField> = static_lowering
        .fields
        .iter()
        .filter(|f| f.published)
        .collect();
    // A Rust machine is one file: the units its types name (of the records and
    // the enums its maps hold in their units' types, docs/adr/0108, D6 item 4)
    // are imported beside every other, each once and in order.
    let static_imports: Vec<&String> = static_lowering
        .imports
        .iter()
        .chain(&static_lowering.header_imports)
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    // docs/adr/0174, D2: each unit the build names by its path among the
    // documents the machine reaches, held to the digest of the document the
    // machine read. A path from the crate's root is reachable from the
    // machine's module whether or not a line brings it in, so every unit
    // reached is checked, the units only an imported unit names among them.
    let static_extern_checks = externs.rust_checks();
    // SCE Accepted Subset §2.12: a typed host-run invoke's records, its
    // host's interface and the adapter onto the generic invoker registry,
    // plus what the start site holds each request field to. Both empty for
    // a document with no typed invoke.
    let host_invoker_interface = crate::forge::host_invoker_interface::render_rust(
        model,
        &machine_name,
        &policy_generics_decl,
        &policy_generics_use,
        options.no_std,
        &static_lowering.enums,
    );
    let host_invoke_request_checks =
        crate::forge::host_invoker_interface::rust_request_checks(model);
    // docs/adr/0170, the amendment of order step 6, items 4 to 6: what the start
    // site of each call of a seam calls, by the invocation's id; empty for a
    // document that calls no seam.
    let seam_call_sites = crate::forge::seam_call::rust_call_sites(model, &machine_name);
    // docs/adr/0111, D3: the door of the host handles the document declares, in
    // the types the typed channel holds their ends' data in; none for a document
    // that declares no kind.
    let host_door =
        crate::forge::host_handle::rust_door(model, &machine_name, &static_lowering.enums)?;
    // docs/adr/0111, D1: the table of the links the document imports, each
    // named by the type a host registers its dialer and hands its instances
    // under; none for a document that imports no link.
    let links = crate::forge::link_dial::table_context(
        model,
        "Rust",
        &static_lowering.enums,
        |alias| crate::forge::link_dial::rust_kind_type(&machine_name, alias),
        // The enum's own `sce_name`, which answers the name its document
        // declares for a value.
        |_| "listener.sce_name()".to_string(),
        // docs/adr/0111, D3: a link the document sends over is named by the
        // sibling convention, as its coupling names it.
        crate::forge::link_coupling::rust_sibling,
    )?;
    // docs/adr/0111, D2: the coupling of the links whose rows raise events,
    // through which a host hands the machine each event a pump raises and each
    // frame it refused; none for a document that imports no such link.
    let link_coupling = crate::forge::link_coupling::rust_coupling(
        model,
        &machine_name,
        !payload.row_wire.is_empty(),
        &static_lowering.enums,
    )?;

    // An `In()` is asked of the engine, which keeps the configuration.
    register_rust_dynamic_filters(env, model, &machine_name);
    let tmpl = env
        .get_template("state_machine.rs.jinja2")
        .map_err(|e| GenerateError::TemplateLoad(format!("Template load error: {e}")))?;
    // State/Event enum derives flow through the shared Rust
    // derive-policy SSOT: the category defaults plus any caller-injected
    // extras (serde, an a11y / RPC-introspect proc-macro derive),
    // deduped. Empty extras render byte-identical to the pre-SSOT
    // hardcoded `#[derive(...)]` lines.
    let state_derives_attr = crate::rust_derive_policy::render_derives_attr(
        crate::rust_derive_policy::RustDeriveCategory::StatechartState.derives(),
        &options.state_extra_derives,
    );
    let event_derives_attr = crate::rust_derive_policy::render_derives_attr(
        crate::rust_derive_policy::RustDeriveCategory::StatechartEvent.derives(),
        &options.event_extra_derives,
    );

    // The state whose variant carries `#[default]`, so the `Default`
    // derive on `{Machine}State` and `initial_state()` resolve to the
    // SAME `<scxml initial>` state from ONE computation: first whitespace
    // token of `model.initial` that is a real state, else the first
    // sorted state key. This guarantees exactly one `#[default]` marker
    // (the invariant `#[derive(Default)]` requires) and is robust to a
    // multi-token (parallel-root) initial. The template consumes it for
    // both the marker and the tables' `default_state`, which
    // `initial_state()` and the engine read, so the two can never
    // disagree. The externally-drivable surface is the analyzer's
    // structural fact `model.externally_drivable_events` (published;
    // emitted as the `{Machine}Event::EXTERNALLY_DRIVABLE_EVENTS` const),
    // consumed verbatim below — codegen re-derives no partition.
    let default_state_id = model
        .initial
        .split_whitespace()
        .find(|t| model.states.contains_key(*t))
        .map(str::to_string)
        .or_else(|| model.states.keys().next().cloned())
        .unwrap_or_default();
    let externally_drivable_events: Vec<&String> =
        model.externally_drivable_events.iter().collect();

    // What the state tree bounds: the sizes of the buffers the runtime's
    // microstep holds, written on the policy so each is this document's own.
    let microstep_bounds = bounds.microstep;
    // The document's tables (docs/adr/0064), the one source of every row the
    // machine writes and of the numbers its states, histories and transitions
    // are known by in the runtime.
    let tables = rust_tables(model, &microstep_bounds)?;
    // How deep the internal queue must be (docs/adr/0076), and the case or the
    // reason the policy states beside it. Read from the lowered model and per
    // rendered model, unlike the buffers above: which statement and which
    // guard can fail is known only once the static lowering has lowered them,
    // and it lowers each model it renders.
    let internal_queue = crate::internal_queue_bound::InternalQueueBound::of(&model_lowered);
    let internal_queue_depth = internal_queue.depth();
    let internal_queue_basis = internal_queue.basis_lines();
    // docs/adr/0076, the amendment of 2026-12-09 (fourth): a bare-metal queue of
    // fixed capacity stops the program on a push past it, so a bare-metal machine
    // takes only a depth proven from its document. The external queue's declared
    // capacity states what the host delivers, and the runtime's default is a
    // guess; neither sizes this queue there.
    if let (true, crate::internal_queue_bound::InternalQueueBound::NotProven { reason, .. }) =
        (options.no_std, &internal_queue)
    {
        return Err(GenerateError::CodegenNoStdInternalQueueUnbounded {
            document: model.name.clone(),
            reason: reason.clone(),
            at: model.source_location.clone(),
        });
    }
    // How many delayed events the delayed-send queue holds at once
    // (docs/adr/0132), proven from the lowered model for the reason the
    // internal queue's depth is: which statement can fail, and so end a block
    // before a `<cancel>`, is known only once the static lowering has lowered
    // it. A proven capacity is used even where the document declares one; the
    // declared one sizes the queue where none is proven. A bare-metal machine
    // that keeps a queue and has neither is refused: its ring of fixed
    // capacity is a claim about every run, and no number is guessed for it.
    let scheduler = crate::scheduler_bound::SchedulerBound::of(&model_lowered);
    let scheduler_bound = scheduler.bound();
    let scheduler_capacity = scheduler_bound.or_else(|| {
        model
            .scheduler_capacity
            .and_then(|declared| usize::try_from(declared).ok())
    });
    let scheduler_queue = if model.needs_event_scheduler != Some(true) || scheduler_bound == Some(0)
    {
        // Nothing this document does can leave a delayed event waiting.
        "none"
    } else if scheduler_capacity.is_some() {
        "sized"
    } else {
        "growable"
    };
    if let (true, "growable", crate::scheduler_bound::SchedulerBound::NotProven { reason, at }) =
        (options.no_std, scheduler_queue, &scheduler)
    {
        return Err(GenerateError::CodegenNoStdSchedulerUnbounded {
            document: model.name.clone(),
            reason: reason.clone(),
            at: at.clone().or_else(|| model.source_location.clone()),
        });
    }
    let scheduler_basis = scheduler.basis_lines();
    // docs/adr/0159: a document of the compiled class is printed as its own
    // transition body beside `Engine<P>`, from the plan of its effects; any
    // other is printed over its tables alone.
    let compiled = rust_compiled_machine(model, &model_lowered);
    model_lowered.into_artifact_coordinates();
    // docs/adr/0235: a compiled machine whose host has an empty host (no child's
    // host, seam or duty) is printed with its run apart from its host as well,
    // which each call lends. A machine that invokes holds children typed by its
    // host, and one that holds a map over the runs its opener lends carries
    // their life, so both own their host as before.
    let lent_form = compiled
        .as_ref()
        .is_some_and(|plan| !plan["invokes"].as_bool().unwrap_or(false))
        && !native.empty_host_def.is_empty()
        && open_lifetime.is_none();
    let ctx = minijinja::context! {
        model => minijinja::Value::from_serialize(&model_lowered),
        machine_name => machine_name,
        license_config => minijinja::Value::from_serialize(license_config()),
        no_std => options.no_std,
        rust_storage => crate::forge::composed_lowering::rust_machine_storage(platform_class),
        keeps_inline => keeps_inline,
        // docs/adr/0086, section 16.11: a machine past the stack as a value is
        // written with no constructor that returns it by value, so no frame
        // holds it whole; it is built only where it lives (docs/adr/0175).
        built_only_in_place => !crate::forge::inline_size::machine_fits_stack(model, keeps_inline),
        max_configuration => microstep_bounds.configuration,
        tables => minijinja::Value::from_serialize(&tables),
        compiled => minijinja::Value::from_serialize(&compiled),
        max_send_id => bounds.send_id,
        internal_queue_depth => internal_queue_depth,
        internal_queue_basis => &internal_queue_basis,
        // docs/adr/0132: `none` (the zero-size queue), `sized` (a ring of
        // `scheduler_capacity`), or `growable` (the hosted profile's queue,
        // where no capacity is proven or declared).
        scheduler_queue => scheduler_queue,
        scheduler_capacity => scheduler_capacity.unwrap_or(0),
        scheduler_proven => scheduler_bound.is_some(),
        scheduler_basis => &scheduler_basis,
        state_derives_attr => &state_derives_attr,
        event_derives_attr => &event_derives_attr,
        default_state_id => &default_state_id,
        externally_drivable_events => &externally_drivable_events,
        // docs/adr/0156, D17: the events whose data the machine's run trace
        // says, those whose data the document's model gives a type.
        trace_data_events => crate::forge::held_kinds::events_with_data(model),
        event_payload_defs => &payload.defs,
        event_payload_type => &payload.type_name,
        event_data_type => &payload.data_type,
        event_data_param_type => &payload.data_param_type,
        event_payload_entries => &payload.entries,
        host_door => minijinja::Value::from_serialize(&host_door),
        links => minijinja::Value::from_serialize(&links),
        link_coupling => minijinja::Value::from_serialize(&link_coupling),
        event_payload_row_wire => &payload.row_wire,
        event_payload_lift => &payload.lift,
        event_payload_admit => &payload.admit,
        // docs/adr/0111, D7: whether a queued payload holds a byte string lent
        // on, which a saved state leaves out.
        event_payload_queued_lent => &payload.queued_lent,
        // docs/adr/0156, D17: the data a run trace says of each event the model
        // gives data, written from the data every reader reads.
        event_payload_trace_data => &payload.trace_data,
        event_payload_compiled_lends => &payload.compiled_lends,
        event_payload_compiled_lends_in => &payload.compiled_lends_in,
        host_invoker_interface => &host_invoker_interface,
        host_invoke_request_checks => &host_invoke_request_checks,
        seam_call_sites => &seam_call_sites,
        // docs/adr/0243, D1: whether the machine calls an operation that
        // waits, whose calls a host serves with the bodies the machine writes,
        // over the host the machine holds shared with them, and how the
        // policy's content reaches that host.
        waiting_seam_calls => crate::forge::seam_call::makes_waiting_calls(model),
        // docs/adr/0243, D5: each journal a state takes, with the states that take it.
        takes => minijinja::Value::from_serialize(takes_table(model)),
        // docs/adr/0243, D6: the journals for whose entries the document's calls are made.
        carries => minijinja::Value::from_serialize(carried_journals(model)),
        host_receiver => crate::forge::native_action::rust_host_receiver(model),
        answer_schemas => answer_schemas_context(model, Language::Rust),
        has_native_actions => native.any,
        has_native_duties => native.has_duty,
        native_actions_defs => &native.interface_def,
        native_actions_interface => &native.interface_name,
        native_actions_recording => &native.recording_def,
        native_actions_empty_host => &native.empty_host_def,
        lent_form => lent_form,
        policy_generics_decl => &policy_generics_decl,
        policy_generics_use => &policy_generics_use,
        static_datamodel => model.datamodel == crate::model::Datamodel::SceStatic,
        static_fields => minijinja::Value::from_serialize(&static_lowering.fields),
        // docs/adr/0151, D9: each view the machine holds, with the circuit that keeps it.
        static_views => minijinja::Value::from_serialize(&static_lowering.views),
        // docs/adr/0165, D6: the working storage the machine keeps for its graphs, if any.
        static_graph_store => minijinja::Value::from_serialize(&static_lowering.graph_store),
        // docs/adr/0116, D3: the person behind an instance the machine reads, if any.
        static_principal => minijinja::Value::from_serialize(&static_lowering.principal),
        // docs/adr/0116, D3, D7 and D10: the machine holds the person its events and
        // runs are said for where its document reads one or its deployment proves one
        // to it, and a slot of no size everywhere else.
        holds_principal => static_lowering.principal.is_some() || model_lowered.principal_proved,
        static_published => minijinja::Value::from_serialize(&static_published),
        static_type_defs => static_lowering.type_defs.join("\n\n"),
        static_adapter_defs => static_lowering.adapter_defs.join("\n\n"),
        static_imports => &static_imports,
        static_extern_checks => &static_extern_checks,
        static_records => minijinja::Value::from_serialize(&static_lowering.records),
        static_enums => minijinja::Value::from_serialize(&static_lowering.enums),
        static_unions => minijinja::Value::from_serialize(&static_lowering.unions),
        static_saved_shape => &static_lowering.saved_shape,
        // docs/adr/0109, D12: the values the deployment supplies, which the
        // machine is built from; none for a machine that declares none.
        deployment => minijinja::Value::from_serialize(&static_lowering.deployment),
        // docs/adr/0206, D1 and D3: the values the machine reads when it is
        // opened, which it is opened with; none for a machine that declares
        // none, which is built by its constructors as before.
        open_values => minijinja::Value::from_serialize(&static_lowering.open),
        open_lifetime => open_lifetime.unwrap_or_default(),
        // docs/adr/0172, D2 and D3: what the policy samples as each turn opens;
        // none for a machine with no input that reads no `_x.now_ms`.
        turn_sample => minijinja::Value::from_serialize(&static_lowering.turn_sample),
        // docs/adr/0116, "Amendment of 2026-12-25": the policy holds the position
        // its session has taken in, which `_x.position` reads.
        reads_position => static_lowering.reads_position,
        // docs/adr/0108, D8: the machine keeps a seed for the algorithms it
        // calls that build a map local with no map to draw one from.
        static_seeds_algorithms => static_lowering.seeds_algorithms,
        // docs/SCE_TEST_PROFILE.md §12.3: the doors a test component's machine
        // reaches its runtime through, which the component the runtime drives
        // registers and delivers the snapshot by.
        test_port_processor => crate::test_component::TEST_PORT_PROCESSOR,
        test_component_invoke_type => crate::test_component::TEST_COMPONENT_INVOKE_TYPE,
        snapshot_event => crate::test_component::SNAPSHOT_EVENT,
    };
    tmpl.render(ctx).map_err(render_error)
}

/// What a format-2 saved state of the machine is bound to and names its enums
/// by (docs/adr/0045, section 2), for the templates of a backend that declares
/// these texts as constants of their own rather than reading the whole saved
/// shape; none for a machine with no saved state. Computed once here, so each
/// backend's constant is the text every other backend's is.
fn format2_keys(lowering: &crate::forge::static_lowering::StaticLowering) -> minijinja::Value {
    minijinja::Value::from_serialize(
        lowering
            .saved_shape
            .as_ref()
            .map(crate::forge::static_lowering::SavedShape::format2_keys),
    )
}

// ── C++ generator ────────────────────────────────────────────────

/// Generate C++ code from an analyzed SCXMLModel (filesystem-based).
pub fn generate_cpp(
    model: &SCXMLModel,
    template_dir: &Path,
    input_stem: &str,
    cpp_namespace_prefix: Option<&str>,
) -> Result<GeneratedOutput, GenerateError> {
    generate_cpp_for_engine(
        model,
        template_dir,
        input_stem,
        cpp_namespace_prefix,
        Language::Cpp.default_script_engine_target(),
        &crate::forge::extern_unit::ExternUnits::default(),
    )
}

/// [`generate_cpp`] with the run's engine selection named, and the units its
/// build names by their path (docs/adr/0174, D1), which the machine includes
/// from there and holds to the documents it read.
///
/// The seam's codegen input reaches the templates here and nowhere else: the
/// filters close over it, so a template cannot ask — and therefore cannot ask
/// inconsistently within one artifact.
pub fn generate_cpp_for_engine(
    model: &SCXMLModel,
    template_dir: &Path,
    input_stem: &str,
    cpp_namespace_prefix: Option<&str>,
    script_engine: ScriptEngineTarget,
    externs: &crate::forge::extern_unit::ExternUnits,
) -> Result<GeneratedOutput, GenerateError> {
    let mut env = new_env();
    load_templates(&mut env, template_dir, Language::Cpp)?;
    filters::register_cpp_filters_for_engine(&mut env, &document_scope(model), script_engine);
    render_cpp(&mut env, model, input_stem, cpp_namespace_prefix, externs)
}

/// Generate C++ code using pre-loaded template strings (WASM-compatible).
pub fn generate_cpp_with_templates(
    model: &SCXMLModel,
    templates: &[(&str, &str)],
    input_stem: &str,
) -> Result<GeneratedOutput, GenerateError> {
    let mut env = new_env();
    load_template_strings(&mut env, templates, Language::Cpp)?;
    filters::register_cpp_filters(&mut env, &document_scope(model));
    render_cpp(
        &mut env,
        model,
        input_stem,
        None,
        &crate::forge::extern_unit::ExternUnits::default(),
    )
}

fn render_cpp(
    env: &mut Environment,
    model: &SCXMLModel,
    input_stem: &str,
    cpp_namespace_prefix: Option<&str>,
    externs: &crate::forge::extern_unit::ExternUnits,
) -> Result<GeneratedOutput, GenerateError> {
    reject_static_datamodel_in_unsupported_lang(model, Language::Cpp)?;
    reject_instance_origins_in_unsupported_lang(model, Language::Cpp)?;
    reject_host_handles_in_unsupported_lang(model, Language::Cpp)?;
    reject_links_in_unsupported_lang(model, Language::Cpp)?;
    reject_lent_in_unsupported_lang(model, Language::Cpp)?;
    reject_principal_in_unsupported_lang(model, Language::Cpp)?;
    reject_grown_places_in_unsupported_lang(model, Language::Cpp)?;
    reject_unscripted_finalize(model, Language::Cpp)?;
    reject_barrier_timeout_without_handler(model)?;
    reject_liveliness_without_handler(model)?;
    // Neither host refusal here: the C++ AOT engine carries both registries
    // (`StaticExecutionEngine::registerEventProcessor` for §scxml-6.2.5 and
    // `registerInvoker` for §scxml-6.4.1), and the templates emit the `<send>`
    // dispatch and the `<invoke>` start/cancel pair into them. The invoker half
    // landed second because it is the wider of the two: an invocation has a
    // lifetime the exit chain has to end.
    reject_native_conditions_in_unsupported_lang(model, "C++")?;
    reject_native_scripts_in_unsupported_lang(model, "C++")?;
    reject_silently_folded_conds(model)?;
    // docs/adr/0236, D3: the machine's saved unit, which a host that saves or
    // restores the machine, or turns its trace port on, includes.
    let saved_filename = format!("{input_stem}_sm_saved.h");
    // §scxml-5.3: base_path is the directory containing the SCXML file,
    // used by DataModelInitHelper for resolving file: URIs in data src attributes.
    // Python codegen uses Path(output_dir).name; we use scxml_base_path which is
    // the parent directory of the SCXML file (set by analyzer::compute_scxml_base_path).
    let base_path = model.scxml_base_path.clone();

    // EventSchema native lowering — the C++ typed
    // `_event.data` payload channel: a tag enum + per-event payload structs,
    // the policy fields / `populateTypedPayload` hook that lift the dequeued
    // event's std::any-carried payload, the per-event `raise<Event>` inject
    // seams, and the per-transition native guard (`(pendingPayloadTag_ == …) &&
    // (…)`). The per-machine defs ride in the render context; the
    // per-transition guards ride home on the transition's
    // `native_guard` via a single-language clone (same SSOT guard
    // selection as every backend).
    let mut model_lowered = model.clone();
    // Stamp each transition with the
    // symbol identity the sourcemap keys off, before any analysis pass
    // clones or serialises the transitions.
    symbol_mangling::stamp_symbol_attribution(&mut model_lowered);
    // §scxml-G-7: lower `<sce:action>` Custom Action Elements to native host
    // dispatch (engine-free) — same call every backend makes.
    let native_machine_name = filters::to_pascal_case(model.name.clone());
    // Suite namespace: when set, this is the ready-to-prepend `<prefix>::`
    // segment (empty when unset) that nests the emitted machine namespace
    // under `SCE::Generated::<prefix>::<name>` so identically-named
    // machines from different catalogs coexist in one binary. Computed
    // once here and prepended at every `::SCE::Generated::` site (the `.h`
    // declarations and the methods' invoke/child-send refs, and the interface of
    // a child's host that a parent's host names) — the same
    // Rust-computed-prepend shape as the C11 backend's `csym_prefix`,
    // rather than a conditional repeated at each template site. Empty =
    // the historical un-nested shape (byte-identical).
    let cpp_ns_prefix = cpp_namespace_segment(cpp_namespace_prefix);
    // docs/adr/0236, D1: the machine's headers are guarded by the namespace
    // they declare in, a partition's included.
    let machine_namespace = format!(
        "SCE::Generated::{cpp_ns_prefix}{}{}",
        model.name,
        model
            .partition_self_name
            .as_ref()
            .map_or_else(String::new, |partition| format!("::P_{partition}"))
    );
    let native = crate::forge::native_action::render_in_namespace(
        &mut model_lowered,
        &native_machine_name,
        Language::Cpp,
        &cpp_ns_prefix,
    );
    // SCE Accepted Subset §2.15: a `sce-static` document's every expression
    // lowered to C++ — its variables as members of the policy — before the
    // payload channel is built, as every backend that lowers one does. A unit
    // the build names by its path is included from there (docs/adr/0174, D1),
    // and held after every include to the document the machine read (D2).
    let static_lowering = crate::forge::static_lowering::lower_cpp_naming(
        &mut model_lowered,
        &native_machine_name,
        externs,
    )?;
    let static_extern_checks =
        crate::forge::static_lowering::cpp_extern_checks(externs, &static_lowering.imports);
    // The events whose typed payload a lowered expression reads are ones the
    // payload channel must carry, besides those a native action reads; and
    // each event a row of a link raises, whose record the coupling of the link
    // makes in the channel (docs/adr/0233, D5).
    let payload_events: std::collections::BTreeSet<String> = native
        .payload_events
        .iter()
        .chain(static_lowering.payload_events.iter())
        .chain(model.link_kinds.iter().flat_map(|kind| kind.rows.iter()))
        .cloned()
        .collect();
    let payload = crate::forge::generator::build_cpp_event_payload(
        model,
        &payload_events,
        &static_lowering.enums,
    );
    reject_storage_of_an_unheld_payload(model, &payload.held)?;
    // docs/adr/0086, section 16.12, item 4: each value the machine holds is in place, so
    // what stands on one stack at once, the payload its host hands it among it, is held
    // to the stack its threads are given, and one past it is refused here rather than
    // written.
    let stands = crate::forge::stack_sum::Stands::of(model, &payload.held);
    if let Some(refused) = stands.over_budget(model) {
        return Err(refused);
    }
    // docs/adr/0111, D1 to D3; docs/adr/0233, D4 and D5: the links the
    // document imports, from the plan every lane writes their tables from,
    // each named in the members a host reaches it by after its alias; none for
    // a document that imports no link.
    let links = crate::forge::link_dial::table_context(
        model,
        "C++",
        &static_lowering.enums,
        crate::forge::link_cpp::kind_name,
        // The name the enum's declaration answers for a value
        // (`static_lowering`, `sceLogName`), the empty text for a value no
        // variant names.
        |_| "sceLogName(listener)".to_string(),
        // docs/adr/0111, D3: a link the document sends over is named by the
        // sibling convention, as its coupling names it.
        |link| filters::to_pascal_case(link.to_string()),
    )?;
    let cpp_links = crate::forge::link_cpp::machine_links(
        model,
        &native_machine_name,
        links,
        &static_lowering.enums,
        &payload.record_data,
    )?;
    // Under `sce-static` the static lowering wrote every guard; the typed
    // guards lowered here would be a second writer of the same slot.
    if model.datamodel != crate::model::Datamodel::SceStatic {
        crate::forge::generator::apply_native_guard_writes(
            &mut model_lowered,
            &payload.guard_writes,
        );
    }
    let static_published: Vec<&crate::forge::static_lowering::StaticField> = static_lowering
        .fields
        .iter()
        .filter(|f| f.published)
        .collect();
    // SCE Accepted Subset §2.12: the typed host-run invoke interface and what
    // the start site holds each request field to; all empty without one.
    let host_invoker =
        crate::forge::host_invoker_interface::render_cpp(model, &static_lowering.enums);
    let host_invoke_request_checks =
        crate::forge::host_invoker_interface::cpp_request_checks(model);
    // docs/adr/0170, the amendment for a C++ machine that calls a seam: the site
    // that starts each call the machine makes as an invocation, written from
    // the document as it was parsed, whose `<param>`s are still the expressions
    // the author wrote, and the entries of the seams' C11 headers the machine
    // declares and calls through.
    let seam_call_sites = crate::forge::seam_call::cpp_call_sites(
        model,
        &native_machine_name,
        model.events.contains("error.execution"),
    )?;
    let seam_entry_decls = crate::forge::seam_call::cpp_entry_decls(model);

    let header_tmpl = env
        .get_template("state_machine.jinja2")
        .map_err(|e| GenerateError::TemplateLoad(format!("Template load error: {e}")))?;
    let methods_tmpl = env
        .get_template("state_machine_inl.jinja2")
        .map_err(|e| GenerateError::TemplateLoad(format!("Template load error: {e}")))?;
    let saved_tmpl = env
        .get_template("state_machine_saved.jinja2")
        .map_err(|e| GenerateError::TemplateLoad(format!("Template load error: {e}")))?;

    // docs/adr/0064, decision 8; docs/adr/0242, order step 1: the rows the one
    // engine reads, from the model the templates render, as the C11 machine of
    // the document writes them; they number the machine's enumerations, and the
    // policy answers the document's structure from them.
    let engine = minijinja::Value::from_serialize(cpp_engine_tables(
        &model_lowered,
        &crate::microstep_bounds::MicrostepBounds::of(&model_lowered),
    )?);
    model_lowered.into_artifact_coordinates();
    let model_val = minijinja::Value::from_serialize(&model_lowered);
    let license_val = minijinja::Value::from_serialize(license_config());

    // docs/adr/0236, D1: the policy's methods, rendered on a context of their
    // own and written in the policy's class body in the machine's header, since a
    // file is never included into a class body.
    let methods_ctx = minijinja::context! {
        model => &model_val,
        base_path => &base_path,
        license_config => &license_val,
        host_invoke_request_checks => &host_invoke_request_checks,
        // docs/adr/0170: the calls of a seam the machine makes, by the id of the
        // invocation each is made as.
        seam_call_sites => &seam_call_sites,
        has_native_actions => native.any,
        has_native_duties => native.has_duty,
        native_actions_interface => &native.interface_name,
        static_fields => minijinja::Value::from_serialize(&static_lowering.fields),
        static_saved_shape => &static_lowering.saved_shape,
        // The enum naming which event's typed payload the channel holds
        // (`build_cpp_event_payload`), for content that reads one.
        cpp_payload_tag => format!("{native_machine_name}PayloadTag"),
        // Mirrored from the header's context: the methods' invoke/child-send
        // bodies reference sibling machines via `::SCE::Generated::<child>` and
        // must carry the same prefix as the header's child-member declarations.
        cpp_ns_prefix => &cpp_ns_prefix,
        // The rows the policy holds, which its answers about the document's
        // structure read.
        engine => &engine,
    };
    let policy_methods =
        postprocess_cpp_policy_methods(&methods_tmpl.render(methods_ctx).map_err(render_error)?);

    let header_ctx = minijinja::context! {
        model => &model_val,
        base_path => &base_path,
        license_config => &license_val,
        policy_methods => &policy_methods,
        // docs/adr/0086, section 16.12, item 6: what an object of the machine reserves
        // at least, and the stack one past which has no place in a function's frame; a
        // child on its parent's stack is held to its parent's.
        object_bytes => stands.object(),
        stack_budget => (!model.runs_on_its_parents_stack)
            .then(|| crate::forge::stack_sum::stack_budget(model)),
        // docs/adr/0064, decision 8: the rows the policy holds, from which the
        // machine's enumerations are declared.
        engine => &engine,
        event_payload_defs => &payload.defs,
        event_payload_active => payload.active,
        event_payload_policy_members => &payload.policy_members,
        event_payload_inject_methods => &payload.inject_methods,
        host_invoker_defs => &host_invoker.defs,
        host_invoker_members => &host_invoker.members,
        // docs/adr/0233, D5: the links the machine imports, as its policy keeps
        // their tables and its class hands their events on; none for a machine
        // that imports no link.
        cpp_links => minijinja::Value::from_serialize(&cpp_links),
        // docs/adr/0111, D7; docs/adr/0233, D9 step 2: the machine holds a
        // byte string lent on, or lends one to its host, as the view of
        // `sce/lent_bytes.h`.
        lends => crate::forge::lent::lends(model),
        // docs/adr/0170: the entries of the seams the machine imports, declared
        // before its namespace; empty for a machine that imports none.
        seam_entry_decls => &seam_entry_decls,
        // docs/adr/0109, D9: a record a signing or a seal carries by name is
        // written, and one a verification or an opening reads back is read, by
        // the runtime's record codec.
        reads_payload_records => crate::forge::payload_record::machine_reads_records(model),
        answer_schemas => answer_schemas_context(model, Language::Cpp),
        has_native_actions => native.any,
        has_native_duties => native.has_duty,
        native_actions_defs => &native.interface_def,
        native_actions_interface => &native.interface_name,
        // docs/adr/0156, D17: the host a machine whose trace port is set calls
        // in place of its own, which tells each act to the step that makes it,
        // and the events whose data its run trace says.
        native_actions_trace_calls => &native.trace_calls_def,
        trace_data_events => crate::forge::held_kinds::events_with_data(model),
        cpp_ns_prefix => &cpp_ns_prefix,
        static_fields => minijinja::Value::from_serialize(&static_lowering.fields),
        static_published => minijinja::Value::from_serialize(&static_published),
        static_type_defs => static_lowering.type_defs.join("\n\n"),
        // docs/adr/0236, D3: the saved form of each type the machine declares,
        // written in the saved unit, or in the machine's header for a test
        // component that reads its module parameters by them
        // (docs/SCE_TEST_PROFILE.md §11.5).
        static_saved_defs => static_lowering.saved_defs.join("\n\n"),
        saved_forms_in_machine => reads_module_parameters(model.test_component.as_ref()),
        machine_header => format!("{input_stem}_sm.h"),
        saved_filename => &saved_filename,
        header_guard => cpp_include_guard(&machine_namespace, "_SM"),
        saved_guard => cpp_include_guard(&machine_namespace, "_SM_SAVED"),
        static_adapter_defs => static_lowering.adapter_defs.join("\n\n"),
        static_imports => &static_lowering.imports,
        static_extern_checks => &static_extern_checks,
        static_format2_shape => format2_keys(&static_lowering),
        static_saved_shape => &static_lowering.saved_shape,
        // SCE_FORGE.md §3.4, "Typing convention": a value crosses as the text
        // of a byte string, which `SCE::Latin1Bytes` spells, whether or not the
        // machine holds a byte string.
        static_wires_bytes => static_lowering.wires_bytes,
        // docs/adr/0109, D12: the values the deployment supplies, which the
        // machine is built from; none for a machine that declares none.
        deployment => minijinja::Value::from_serialize(&static_lowering.deployment),
        // docs/adr/0172, D2 and D3: what the policy samples as each turn opens.
        turn_sample => minijinja::Value::from_serialize(&static_lowering.turn_sample),
        // docs/SCE_TEST_PROFILE.md §12.3: the doors a test component's machine
        // reaches its runtime through, which the component the runtime drives
        // registers and delivers the snapshot by.
        test_port_processor => crate::test_component::TEST_PORT_PROCESSOR,
        test_component_invoke_type => crate::test_component::TEST_COMPONENT_INVOKE_TYPE,
        snapshot_event => crate::test_component::SNAPSHOT_EVENT,
    };
    let header_code = header_tmpl.render(&header_ctx).map_err(render_error)?;
    let header_code = postprocess_cpp_header(&header_code);
    let saved_code = saved_tmpl.render(&header_ctx).map_err(render_error)?;
    let saved_code = postprocess_cpp_header(&saved_code);

    // Every C++ statechart writes its saved unit, one that declares nothing
    // included, so a host includes the saved unit of each machine it saves by
    // one rule and a build plans the same files for every machine.
    Ok(GeneratedOutput {
        files: vec![
            (format!("{input_stem}_sm.h"), header_code),
            (saved_filename, saved_code),
        ],
        ..Default::default()
    })
}

// ── C11 generator ────────────────────────────────────────────────
//
// RFC §synth-5-J-1 — downstream consumer (MCU AOT backend). Mirrors the
// C++ render shape (`generate_cpp` above) but emits a `.h` + `.c`
// translation unit, the machine's code defined in a unit of its own, because
// C11 has no in-class definitions to write in the header.
//
// Mesh patterns are out-of-scope for C11 per the RFC — we still call
// the mesh-shape rejectors so an SCXML carrying mesh markings fails
// loud here rather than producing a half-rendered translation unit.

/// Generate C11 code from an analyzed SCXMLModel (filesystem-based).
pub fn generate_c11(
    model: &SCXMLModel,
    template_dir: &Path,
    input_stem: &str,
    c_symbol_prefix: Option<&str>,
) -> Result<GeneratedOutput, GenerateError> {
    let mut env = new_env();
    load_templates(&mut env, template_dir, Language::C11)?;
    filters::register_c11_filters(&mut env, &document_scope(model));
    render_c11(&mut env, model, input_stem, c_symbol_prefix)
}

/// Generate C11 code using pre-loaded template strings (WASM-compatible).
pub fn generate_c11_with_templates(
    model: &SCXMLModel,
    templates: &[(&str, &str)],
    input_stem: &str,
) -> Result<GeneratedOutput, GenerateError> {
    let mut env = new_env();
    load_template_strings(&mut env, templates, Language::C11)?;
    filters::register_c11_filters(&mut env, &document_scope(model));
    render_c11(&mut env, model, input_stem, None)
}

/// Whether a `sce-static` machine's state is one the C11 backend saves and restores whole
/// (SCE Accepted Subset §2.15; docs/adr/0045): one whose state the saved-state shape can hold
/// whole, a tree of sessions included, and that holds no script engine. A machine the shape
/// cannot hold has no save API, on any backend.
fn c11_saves(model: &SCXMLModel) -> bool {
    !model.needs_script_engine
}

/// The machine of a document the C11 backend prints as its own transitions
/// beside its tables (docs/adr/0168, step 8), from the plan [`CompiledPlan`]
/// makes; `None` for a document outside the compiled class, whose machine is
/// its tables alone, and for one that asks `In()`, which only the Rust backend
/// prints. A delayed send waits in the runtime's scheduler whatever slots the
/// plan allocates ([`DelayedSends`](crate::effect_plan::DelayedSends)), which
/// the Rust backend alone prints too.
///
/// A document of the class the plan was first built for is printed as a
/// machine of its own ([`c11_reactive_machine`], `lean`). Any other document
/// of the class is printed as a walk over the struct of its tables' machine
/// (`lean` false): the selection and the effects its plan names, a plan of rows
/// by [`c11_rows_walk`] and a plan of a configuration by
/// [`c11_configured_walk`], run inside the one engine's main event loop the
/// tables' machine runs (`c/main_event_loop.jinja2`, whose hooks
/// `c/loop_hooks.jinja2` writes once), so the two forms share every statement,
/// guard, queue, clock, done event and invocation, and differ only in how a
/// transition is selected and taken.
fn c11_compiled_machine(
    model: &SCXMLModel,
    lowered: &SCXMLModel,
    carries_payload: bool,
    holds_storage: bool,
) -> Option<serde_json::Value> {
    use crate::effect_plan::Plan;

    // The plan answers an `In()` of a document whose configuration is one path
    // down the tree; the C11 templates print none of the functions per answer
    // the Rust template does, so such a document is outside this backend's
    // class and its machine is its tables.
    if model.uses_in_predicate {
        return None;
    }
    let compiled = CompiledPlan::of(model, lowered)?;
    if let Some(lean) = c11_reactive_machine(&compiled, lowered, carries_payload, holds_storage) {
        return Some(lean);
    }
    match &compiled.plan {
        Plan::Rows(plan) => c11_rows_walk(
            &compiled.tables,
            plan,
            &compiled.events,
            compiled.null_event,
        ),
        Plan::Configured(plan) => c11_configured_walk(
            &compiled.tables,
            plan,
            &compiled.events,
            compiled.null_event,
        ),
    }
}

/// The machine of a document of the class the plan was first built for
/// (docs/adr/0159, decision 1), printed by the C11 backend as a machine of its
/// own, which keeps no queue, no clock and no variable: the plan of rows
/// spelled by [`rows_machine`] as the Rust template's is, marked `lean`.
/// `None` for any other document.
///
/// The class: a plan of rows whose machine keeps no time, completes no
/// macrostep, raises no done event, keeps no done data and starts nothing,
/// every `<final>` of it a child of the `<scxml>` element, and whose content is
/// host calls alone ([`c11_runs_host_calls_alone`]). A machine that reads a
/// typed payload (`carries_payload`), or holds a variable of the static data
/// model or the buffer its joins of strings are written into
/// (`holds_storage`, docs/adr/0175, D11), reads or writes what the struct of
/// its tables keeps, which the lean machine keeps none of.
fn c11_reactive_machine(
    compiled: &CompiledPlan<'_>,
    lowered: &SCXMLModel,
    carries_payload: bool,
    holds_storage: bool,
) -> Option<serde_json::Value> {
    use crate::document_tables::StateKind;
    use crate::effect_plan::Plan;

    if carries_payload || holds_storage {
        return None;
    }
    let Plan::Rows(plan) = &compiled.plan else {
        return None;
    };
    let reacts = !plan.keeps_time
        && !plan.macrostep
        && plan.finals.is_empty()
        && !plan.keeps_done_data
        && plan.invoking.is_empty();
    let ends_at_the_top = compiled
        .tables
        .states
        .iter()
        .all(|row| row.kind != StateKind::Final || row.parent.is_none());
    if !reacts || !ends_at_the_top || !c11_runs_host_calls_alone(lowered) {
        return None;
    }
    let mut machine = rows_machine(
        lowered,
        &compiled.tables,
        plan,
        &compiled.events,
        compiled.null_event,
    )?;
    machine
        .as_object_mut()?
        .insert("lean".to_owned(), serde_json::Value::Bool(true));
    Some(machine)
}

/// The position of `item` in `pool`, which it joins at the end when it is not
/// there yet: the pooled chains, paths and effect classes of a printed walk,
/// each printed once however many effects name it.
fn c11_pooled<T: PartialEq>(pool: &mut Vec<T>, item: T) -> usize {
    match pool.iter().position(|known| *known == item) {
        Some(position) => position,
        None => {
            pool.push(item);
            pool.len() - 1
        }
    }
}

/// A plan of rows ([`EffectPlan`](crate::effect_plan::EffectPlan)) spelled
/// for the C11 walk printed over the struct of the tables' machine
/// (`c/compiled_walk.jinja2`, docs/adr/0168, stage 2), by the ids and names
/// the template declares.
///
/// Every state an effect exits or enters is named, not only those with
/// something to run: the walk keeps the configuration the tables' machine
/// keeps, and tells the trace port of every exit and entry, as the tables'
/// walk does. `exit_chains` are the distinct exit sequences, in exit order;
/// `entry_paths` the distinct entry paths, in entry order, each state with
/// whether it is entered by default (`default`) and whether its entry ends the
/// run (`ends`); `effects` the distinct effects, each by its exit chain, the
/// transition whose content runs and its entry path, with the atomic state the
/// machine is in afterwards (`next`); `states` each atomic state that answers
/// an event, with the candidates of each event it answers, the null event's
/// among them; and `stops` the exit chain of each state the machine can be in.
/// `None` for a plan whose content names a transition that is not written.
fn c11_rows_walk(
    tables: &crate::document_tables::DocumentTables,
    plan: &crate::effect_plan::EffectPlan,
    events: &[&str],
    null_event: u16,
) -> Option<serde_json::Value> {
    use crate::document_tables::{StateKind, TransitionOrigin};
    use serde_json::Value;

    let id = |state: u16| tables.states[usize::from(state)].id.as_str();
    // A `<final>` child of the `<scxml>` element, whose entry ends the run.
    let ends = |state: u16| {
        let row = &tables.states[usize::from(state)];
        row.kind == StateKind::Final && row.parent.is_none()
    };
    // The source of a written transition and its row among the source's own
    // transitions, by which the tables' machine runs its content.
    let written = |transition: u16| -> Option<Value> {
        let row = tables.transitions.get(usize::from(transition))?;
        match (row.origin, row.source) {
            (TransitionOrigin::Written { index_in_source }, Some(source)) => {
                Some(serde_json::json!({ "source": id(source), "index": index_in_source }))
            }
            _ => None,
        }
    };
    let mut exit_chains: Vec<Vec<&str>> = Vec::new();
    let mut entry_paths: Vec<Vec<Value>> = Vec::new();
    let mut effects: Vec<Value> = Vec::new();
    let mut classes: Vec<usize> = Vec::with_capacity(plan.effects.len() + 1);
    for effect in plan.effects.iter().chain(std::iter::once(&plan.initial)) {
        let exits = (!effect.exits.is_empty()).then(|| {
            c11_pooled(
                &mut exit_chains,
                effect.exits.iter().map(|&state| id(state)).collect(),
            )
        });
        let content = match effect.content {
            Some(transition) => Some(written(transition)?),
            None => None,
        };
        let entries = (!effect.entries.is_empty()).then(|| {
            let path: Vec<Value> = effect
                .entries
                .iter()
                .map(|step| {
                    serde_json::json!({
                        "id": id(step.state),
                        "default": step.by_default,
                        "ends": ends(step.state),
                    })
                })
                .collect();
            c11_pooled(&mut entry_paths, path)
        });
        let printed = serde_json::json!({
            "exits": exits,
            "content": content,
            "entries": entries,
            "next": id(effect.next),
        });
        classes.push(c11_pooled(&mut effects, printed));
    }
    let initial_effect = classes.pop()?;
    let states: Vec<Value> = plan
        .states
        .iter()
        .filter(|state| !state.cells.is_empty())
        .map(|state| {
            let cells: Vec<Value> = state
                .cells
                .iter()
                .map(|cell| {
                    let candidates: Vec<Value> = cell
                        .candidates
                        .iter()
                        .map(|candidate| {
                            serde_json::json!({
                                "source": id(candidate.source),
                                "index": candidate.index_in_source,
                                "guarded": candidate.guarded,
                                "effect": classes[candidate.effect],
                            })
                        })
                        .collect();
                    // The null event's cell is the eventless selection's, and a
                    // host that delivers the null event itself is answered by it.
                    if cell.event == null_event {
                        serde_json::json!({ "null": true, "candidates": candidates })
                    } else {
                        serde_json::json!({
                            "event": events[usize::from(cell.event)],
                            "candidates": candidates,
                        })
                    }
                })
                .collect();
            serde_json::json!({ "id": id(state.state), "cells": cells })
        })
        .collect();
    let stops: Vec<Value> = plan
        .states
        .iter()
        .map(|state| {
            let chain = c11_pooled(
                &mut exit_chains,
                state.stop_exits.iter().map(|&s| id(s)).collect(),
            );
            serde_json::json!({ "id": id(state.state), "exits": chain })
        })
        .collect();
    Some(serde_json::json!({
        "lean": false,
        "configured": false,
        "capacity": 1,
        "states": states,
        "stops": stops,
        "effects": effects,
        "initial_effect": initial_effect,
        "exit_chains": exit_chains,
        "entry_paths": entry_paths,
    }))
}

/// A plan of a configuration ([`ConfiguredPlan`](crate::effect_plan::ConfiguredPlan))
/// spelled for the C11 walk printed over the struct of the tables' machine
/// (`c/compiled_walk.jinja2`, docs/adr/0168, stage 3), by the ids the template
/// declares. A set of states is the list of their ids, which the template
/// spells as a mask of the tables' machine's bitmap, whose bits follow its own
/// numbering of the states; a set of `<history>` elements owed their default
/// content is the list of their `HistoryId`s, a mask the walk alone reads.
///
/// `order` is every state in document order, with whether it is atomic,
/// whether its entry ends the run (`ends`) and the `<history>` elements
/// declared in it; `selection` each event's atomic states, each with the
/// candidates it asks; `transitions` what each transition a selection can
/// enable exits and enters; `conflicts` the pairs of
/// removeConflictingTransitions, keyed by the pair (`key`); `histories` what
/// each `<history>` records, and an entry to one what its record restores; and `initial` the entry into the
/// initial configuration. An entry names the states it enters, those among
/// them entered by default, the histories whose default content it owes, and
/// the atomic states the machine's current state is read from afterwards
/// (`current`). `None` for a document of more states or `<history>`
/// elements than the bitmap holds, or one whose selection names a transition
/// the plan does not take.
fn c11_configured_walk(
    tables: &crate::document_tables::DocumentTables,
    plan: &crate::effect_plan::ConfiguredPlan,
    events: &[&str],
    null_event: u16,
) -> Option<serde_json::Value> {
    use crate::effect_plan::{PlanEntry, PlanHistory, TransitionEntry};
    use serde_json::Value;

    // The tables' machine keeps its configuration, and each record, in a
    // `uint32_t`.
    if tables.states.len() > 32 || tables.histories.len() > 32 {
        return None;
    }
    let id = |state: u16| tables.states[usize::from(state)].id.as_str();
    let state_numbers = (0..tables.states.len()).filter_map(|number| u16::try_from(number).ok());
    let history_numbers =
        (0..tables.histories.len()).filter_map(|number| u16::try_from(number).ok());
    // The states of a set, in document order.
    let states_of = |set: u128| {
        state_numbers
            .clone()
            .filter(|&state| set & (1u128 << state) != 0)
            .map(id)
            .collect::<Vec<&str>>()
    };
    let histories_of = |set: u128| -> Vec<u16> {
        history_numbers
            .clone()
            .filter(|&history| set & (1u128 << history) != 0)
            .collect()
    };
    let entry_json = |entry: &PlanEntry| {
        serde_json::json!({
            "enter": states_of(entry.enter),
            "by_default": states_of(entry.by_default),
            "owed": histories_of(entry.owed),
            "current": states_of(entry.from & plan.atomic),
        })
    };
    let history_id = |history: u16| {
        tables
            .histories
            .get(usize::from(history))
            .map(|row| row.id.as_str())
    };
    let order: Vec<Value> = state_numbers
        .clone()
        .map(|state| {
            let histories: Vec<Value> = history_numbers
                .clone()
                .filter(|&history| tables.histories[usize::from(history)].parent == state)
                .map(|history| {
                    serde_json::json!({
                        "id": tables.histories[usize::from(history)].id,
                        "number": history,
                    })
                })
                .collect();
            serde_json::json!({
                "id": id(state),
                "atomic": plan.atomic & (1u128 << state) != 0,
                "ends": plan.top_finals & (1u128 << state) != 0,
                "histories": histories,
            })
        })
        .collect();
    let mut selection: Vec<Value> = Vec::with_capacity(plan.cells.len());
    for cell in &plan.cells {
        let mut asks: Vec<Value> = Vec::with_capacity(cell.asks.len());
        for ask in &cell.asks {
            let mut candidates: Vec<Value> = Vec::with_capacity(ask.candidates.len());
            for candidate in &ask.candidates {
                // The source a candidate is written in and its row among the
                // source's own transitions, by which its guard is written and
                // the observer is told.
                let taken = plan
                    .transitions
                    .iter()
                    .find(|transition| transition.transition == candidate.transition)?;
                candidates.push(serde_json::json!({
                    "transition": candidate.transition,
                    "source": id(taken.source),
                    "index": taken.index_in_source,
                    "guarded": candidate.guarded,
                }));
            }
            asks.push(serde_json::json!({ "state": id(ask.state), "candidates": candidates }));
        }
        selection.push(if cell.event == null_event {
            serde_json::json!({ "null": true, "asks": asks })
        } else {
            serde_json::json!({ "event": events[usize::from(cell.event)], "asks": asks })
        });
    }
    // What a `<history>`'s record restores below its parent: each step whose
    // `when` meets the record enters its states.
    let restore_json = |history: &PlanHistory| -> Vec<Value> {
        history
            .restore
            .iter()
            .map(|step| {
                serde_json::json!({
                    "when": states_of(step.when),
                    "enter": states_of(step.enter),
                    "by_default": states_of(step.by_default),
                })
            })
            .collect()
    };
    let mut transitions: Vec<Value> = Vec::with_capacity(plan.transitions.len());
    for transition in &plan.transitions {
        let entry = match &transition.entry {
            TransitionEntry::Nothing => Value::Null,
            TransitionEntry::Fixed(entry) => serde_json::json!({ "fixed": entry_json(entry) }),
            TransitionEntry::History {
                history,
                default,
                above,
            } => serde_json::json!({
                "history": {
                    "id": history_id(*history)?,
                    "default": entry_json(default),
                    "above": entry_json(above),
                    "restore": restore_json(
                        plan.histories
                            .iter()
                            .find(|record| record.history == *history)?,
                    ),
                },
            }),
        };
        transitions.push(serde_json::json!({
            "transition": transition.transition,
            "exits": states_of(transition.exits),
            "entry": entry,
        }));
    }
    let conflicts: Vec<Value> = plan
        .conflicts
        .iter()
        .map(|pair| {
            serde_json::json!({
                "key": (u32::from(pair.kept) << 16) | u32::from(pair.candidate),
                "kept": pair.kept,
                "candidate": pair.candidate,
                "kept_wins": pair.kept_wins,
            })
        })
        .collect();
    let mut histories: Vec<Value> = Vec::with_capacity(plan.histories.len());
    for history in &plan.histories {
        histories.push(serde_json::json!({
            "id": history_id(history.history)?,
            "parent": id(history.parent),
            "records": states_of(history.records),
        }));
    }
    Some(serde_json::json!({
        "lean": false,
        "configured": true,
        "capacity": plan.capacity,
        "order": order,
        "selection": selection,
        "transitions": transitions,
        "conflicts": conflicts,
        "histories": histories,
        "initial": entry_json(&plan.initial),
    }))
}

/// Whether every statement of `lowered`'s content is an `<sce:action>` call,
/// which the C11 printed body runs through the call site the backend lowered
/// for it (`Action::native_action_rendered`), and every guard of it is one the
/// build decided (`Transition::cond_constant`): what a body that keeps no
/// variable, no queue and no payload can run (docs/adr/0168, step 8).
fn c11_runs_host_calls_alone(lowered: &SCXMLModel) -> bool {
    let decided = lowered
        .states
        .values()
        .flat_map(|state| &state.transitions)
        .all(|transition| {
            transition.cond.is_empty()
                || (transition.native_guard.is_empty() && transition.cond_constant.is_some())
        });
    let calls = lowered
        .content_blocks()
        .iter()
        .flat_map(|block| block.actions())
        .all(|action| action.action_type == "native_action");
    decided && calls
}

fn render_c11(
    env: &mut Environment,
    model: &SCXMLModel,
    input_stem: &str,
    c_symbol_prefix: Option<&str>,
) -> Result<GeneratedOutput, GenerateError> {
    let lowered = crate::host_processor_analyzer::lower_mesh(model, Language::C11);
    let model = lowered.as_ref();
    reject_static_datamodel_in_unsupported_lang(model, Language::C11)?;
    reject_instance_origins_in_unsupported_lang(model, Language::C11)?;
    reject_host_handles_in_unsupported_lang(model, Language::C11)?;
    reject_links_in_unsupported_lang(model, Language::C11)?;
    reject_lent_in_unsupported_lang(model, Language::C11)?;
    reject_lent_beside_a_text_in_c11(model)?;
    reject_principal_in_unsupported_lang(model, Language::C11)?;
    reject_grown_places_in_unsupported_lang(model, Language::C11)?;
    reject_unscripted_finalize(model, Language::C11)?;
    // Neither host refusal here: the C11 backend carries
    // `sce_host_processor_registry_t` for §scxml-6.2.5 and
    // `sce_host_invoker_registry_t` + `sce_host_invocation_set_t` for
    // §scxml-6.4.1 on the generated struct, and the templates emit the
    // `<send>` dispatch and the `<invoke>` start/cancel pair into them. Both
    // are bounded arrays rather than maps, because the freestanding profile
    // has no allocator.
    reject_native_conditions_in_unsupported_lang(model, "C11")?;
    reject_native_scripts_in_unsupported_lang(model, "C11")?;
    reject_silently_folded_conds(model)?;
    reject_barrier_timeout_without_handler(model)?;
    reject_liveliness_without_handler(model)?;
    let base_path = model.scxml_base_path.clone();
    // docs/adr/0086, section 8.6 (b): the book of every reason this machine
    // raises, opened before the lowerings and the templates emit one and
    // sealed once the source is rendered, when its longest reason becomes an
    // input of the slot the header declares.
    let _reasons = crate::forge::c11_reasons::scope();
    // A host may refuse a host-run invocation's start with a text of its own,
    // which the machine copies into its answer and raises whole; the host ABI
    // bounds it (`SCE_HOST_INVOKE_REFUSAL_MAX_LEN`), so it is a reason the
    // build knows the length of, and the machine checks the bound.
    if !model.host_invoker_types.is_empty() {
        crate::forge::c11_reasons::HOST_INVOKE_REFUSED
            .hold(
                &[],
                &[crate::forge::c11_reasons::Quote::Published(
                    crate::forge::c11_reasons::HOST_INVOKE_REFUSAL,
                )],
            )
            .map_err(|e| GenerateError::TemplateRender(e.to_string()))?;
    }

    // EventSchema MCU native lowering — the C11 typed `_event.data`
    // payload channel: a tagged
    // union `<name>_payload_t`, the per-transition native guard
    // (`sm->pending_payload.tag == … && (…)`), and the `type_name` used by
    // the `event_with_meta`/`pending_payload` fields and the
    // `raise_external_typed` seam. The per-machine defs ride in the render
    // context; the per-transition guards ride home on the transition's
    // `native_guard` via a single-language clone (same SSOT guard
    // selection as every backend).
    let mut model_lowered = model.clone();
    // Stamp each transition with the
    // symbol identity the sourcemap keys off, before any analysis pass
    // clones or serialises the transitions.
    symbol_mangling::stamp_symbol_attribution(&mut model_lowered);
    // Suite symbol prefix: C has no namespace, so every emitted symbol is
    // `<name>_…`. When set, this is the ready-to-prepend `<prefix>_` string
    // (empty when unset) that nests every self/child symbol — including the
    // struct tag and UPPER macro/enum names — under the suite prefix so
    // identically-named machines from different catalogs link into one binary
    // without an ODR clash. The C11 peer of `--cpp-namespace-prefix`.
    // Empty = the historical un-prefixed shape (byte-identical). Filenames,
    // SCE-MAP markers, and the Lua session-id string keep the logical name.
    //
    // ⚠ Resolved HERE rather than beside the render context, because the
    // payload channel's symbols must carry it too: its inject seams call
    // `<prefix><name>_raise_external`, and a prefixed build where they did not
    // would not link. Both this and the guard writes must happen before
    // `model_lowered` is serialised — a guard attached after that never
    // reaches the template.
    let csym_prefix = c_symbol_segment(c_symbol_prefix);
    // SCE Accepted Subset §2.15: a `sce-static` document's every expression
    // lowered to C — its variables as members of the policy — before the
    // payload channel is built, as every backend that lowers one does. The
    // walk is handed the suite prefix, which the symbols it raises the error
    // through are spelled from, beside the machine's name the payload channel's
    // constants are.
    //
    // Before the native actions are rendered, unlike the hosted backends: this
    // is where a construct C does not lower yet is refused by name, and a host
    // action is one — rendering it first would ask the walk for the typed
    // arguments of a call it is about to refuse
    // ([`crate::forge::native_action`] reaches only what a backend lowers).
    let static_lowering =
        crate::forge::static_lowering::lower_c11(&mut model_lowered, &csym_prefix)?;
    // docs/adr/0172, D3: `_x.now_ms` reads the clock reading a turn opens at, which
    // a C machine takes from the clock its scheduler holds, so a machine that reads it
    // holds that clock whether or not it delays a send.
    if static_lowering
        .turn_sample
        .as_ref()
        .is_some_and(|sample| sample.reads_instant)
    {
        model_lowered.needs_event_scheduler = Some(true);
    }
    // A machine opens a turn (`begin_turn`) to read the clock once for it, and to
    // sample its inputs once for it (docs/adr/0172, D2).
    let takes_turns =
        model_lowered.needs_event_scheduler == Some(true) || static_lowering.turn_sample.is_some();
    // docs/SCE_TEST_PROFILE.md §11.5: what each module parameter of a test
    // component starts at before the component reads the suite's value into it.
    let module_parameter_starts =
        crate::forge::generator::c11_module_parameter_starts(&static_lowering)?;
    // §scxml-G-7: lower `<sce:action>` Custom Action Elements to native host
    // dispatch (engine-free). The C11 token is the raw snake stem — the same
    // one `build_c11_event_payload` names its types after — not the PascalCase
    // machine name the hosted backends use.
    let native = crate::forge::native_action::render_with_symbol_prefix(
        &mut model_lowered,
        &model.name,
        Language::C11,
        &csym_prefix,
    );
    // A C11 machine that declares `<sce:action>`s takes its host where it is
    // initialized (`<machine>_init_with_actions`, `c/state_machine.c.jinja2`).
    refuse_a_test_component_host(
        model,
        native.any,
        "the table of acts `<machine>_init_with_actions` takes",
    )?;
    // The events whose typed payload a lowered expression reads are ones the
    // payload channel must carry, besides those a native action reads.
    let payload_events: std::collections::BTreeSet<String> = native
        .payload_events
        .iter()
        .chain(static_lowering.payload_events.iter())
        .cloned()
        .collect();
    let payload = crate::forge::generator::build_c11_event_payload(
        model,
        &payload_events,
        &csym_prefix,
        &static_lowering.enums,
    );
    // docs/adr/0111, D3: the door of the host handles the machine keeps, named
    // after the types its typed channel holds each end's data in.
    let host_door =
        crate::forge::host_handle::c11_door(model, &csym_prefix, &static_lowering.enums)?;
    // docs/adr/0111, D1: the table of the links the document imports, each
    // named in the functions a host registers its dialer and hands its
    // instances through by its alias as a C identifier; none for a document
    // that imports no link.
    let links = crate::forge::link_dial::table_context(
        model,
        "C11",
        &static_lowering.enums,
        |alias| crate::filters::to_c11_lower_ident(alias.into()),
        // The function the enum's declaration answers the name its document
        // declares for a value by, NULL for a value no variant names.
        |document| {
            format!(
                "{}_declared_name(listener)",
                crate::forge::enum_naming::c11_function_prefix(document)
            )
        },
        // docs/adr/0111, D3: the prefix the symbols of a link's header carry.
        |link| crate::filters::to_snake_case(link.to_string()),
    )?;
    // docs/adr/0111, D3: the links the document sends over, each with the rows
    // it sends, as the machine writes the sender its host registers for the
    // link and the function each send of a row calls; none for a document that
    // sends over no link.
    let link_sends = crate::forge::link_send::c11_senders(model, &csym_prefix)?;
    // docs/adr/0111, D2: the coupling of the links whose rows raise events,
    // through which a host hands the machine each event a pump raises; none
    // for a document that imports no such link.
    let link_coupling =
        crate::forge::link_coupling::c11_coupling(model, &csym_prefix, &static_lowering.enums)?;
    // An event carries the token of what posted it where a host-run
    // invocation's completion is checked by it, or a link's handle event is
    // claimed by it (docs/adr/0111, D1).
    let event_tokens = !model.host_invoker_types.is_empty() || links.is_some();
    // docs/adr/0111, D4 and D7: an entry of an event holds slots a pool lent,
    // which the machine releases where the entry ends: the slot of a posted
    // row's frame, or the slot of each byte string lent on of an event a host
    // made of views that hold their slots.
    let holds_slots = link_coupling
        .as_ref()
        .is_some_and(|coupling| !coupling.framed.is_empty())
        || !payload.lent_tags.is_empty();
    // Under `sce-static` the static lowering wrote every guard; the typed
    // guards lowered here would be a second writer of the same slot.
    if model.datamodel != crate::model::Datamodel::SceStatic {
        crate::forge::generator::apply_native_guard_writes(
            &mut model_lowered,
            &payload.guard_writes,
        );
    }
    let static_published: Vec<&crate::forge::static_lowering::StaticField> = static_lowering
        .fields
        .iter()
        .filter(|f| f.published)
        .collect();
    // SCE Accepted Subset §2.15: what a saved state of the machine is bound to, for a machine
    // whose state the C11 backend saves and restores (`c11_saves`).
    let static_saved_shape = static_lowering
        .saved_shape
        .as_ref()
        .filter(|_| c11_saves(&model_lowered));
    // SCE Accepted Subset §2.15: a final's `<donedata>` pairs, lowered to native
    // values, are written as JSON into a buffer the machine holds, which a host
    // reads and a compound final's done event is built from. So is an inline
    // `<content>`, finished at build time as the text it spells, and a
    // `<content expr>` that names one value, read from the fields. Under
    // another data model a machine with no engine holds its done data there
    // too, an inline `<content>` finished at build time as the text the data
    // model reads it as (`SCXMLModel::holds_done_data_outside_engine`).
    let static_done_data = model_lowered.holds_done_data_outside_engine()
        || model_lowered.states.values().any(|state| {
            state.donedata.as_ref().is_some_and(|done| {
                !done.native_content.is_empty()
                    || !done.native_content_value.is_empty()
                    || done.params.iter().any(|p| !p.native_value.is_empty())
            })
        });
    // §scxml-6.4: a machine whose session can end with done data answers it
    // through `_done_data_wire`, from that buffer when it holds one and from
    // its script engine's state otherwise, so a parent asks every child the
    // same way (`SCXMLModel::ends_with_done_data`).
    let ends_with_done_data = model_lowered.ends_with_done_data();
    // docs/adr/0086, section 8.1: the bytes the machine's slot of `_event.data`
    // takes, computed from the schemas of the events it receives, which every
    // place of the machine that holds an event's data is declared at.
    let mut data_slot = crate::forge::generator::c11_data_slot(model, &csym_prefix)?;
    // docs/adr/0086, section 8.6 (c): a slot that holds the data a host hands
    // an event no schema declares is sized by the bound the host ABI declares
    // for it, which the machine checks against the header it compiles with.
    if data_slot.untyped > 0 {
        crate::forge::c11_reasons::hold_bound(crate::forge::c11_reasons::UNTYPED_EVENT_DATA)
            .map_err(|e| GenerateError::TemplateRender(e.to_string()))?;
    }
    // docs/adr/0086, section 8.6 (c): the data the machine's sends and its done
    // data write is an input of the slot, and the share it hands its parent is
    // what its header publishes for a parent's slot; a `sce-static` machine's is
    // measured where it is lowered, any other's where it is a literal.
    let (sent, to_parent) = if model.datamodel == crate::model::Datamodel::SceStatic {
        (static_lowering.sent_data, static_lowering.parent_data)
    } else {
        crate::forge::generator::c11_literal_sent_data(model, &document_scope(model))?
    };
    data_slot.hold_sent(sent, to_parent);
    // docs/adr/0170, the amendment for a C11 machine that calls a seam: the data
    // a call that broke its operation's contract is delivered with is an input
    // of the slot too, at the longest clause of the seams the machine imports.
    data_slot.hold_seam_breaches(crate::forge::seam_call::c11_breach_max_len(model));
    // The texts the reason a host-run invocation's unreadable deadline quotes,
    // each at the bound the build knows of it.
    data_slot.deadline_quotes =
        crate::forge::generator::c11_deadline_quotes(model, static_lowering.deadline_text)?;
    // SCE Accepted Subset §2.12: the typed host-run invoke interface and what
    // the start site holds each request field to; all empty without one.
    let host_invoker = crate::forge::host_invoker_interface::render_c11(
        model,
        &format!("{csym_prefix}{}", model.name),
        &data_slot.name,
        &static_lowering.enums,
    )?;
    let host_invoke_request_checks =
        crate::forge::host_invoker_interface::c11_request_checks(model);
    // docs/adr/0170, the amendment for a C11 machine that calls a seam: the site
    // that starts each call the machine makes as an invocation, written from
    // the document as it was parsed, whose `<param>`s are still the expressions
    // the author wrote, and before the source is rendered, since a site whose
    // argument can fail raises a reason of the machine's book.
    let seam_call_sites = crate::forge::seam_call::c11_call_sites(
        model,
        &format!("{csym_prefix}{}", model.name),
        model.events.contains("error.execution"),
    )?;
    let seam_includes = crate::forge::seam_call::c11_includes(model);
    // docs/adr/0175, D11: the one buffer the machine's statements, its host's
    // calls and its seams' starts write their joins of strings into, each
    // statement from its start, as long as the most any one of them takes.
    let joined = static_lowering
        .joined
        .max(native.joined)
        .max(seam_call_sites.joined);
    // docs/adr/0175, D11: what each call of a seam is handed and answers,
    // held in the machine's scratch.
    let seam_calls = crate::forge::seam_call::c11_seam_calls_member(model, &seam_call_sites);
    let static_scratch_members: Vec<String> = static_lowering
        .scratch
        .as_ref()
        .map(|scratch| scratch.members.clone())
        .unwrap_or_default()
        .into_iter()
        .chain(crate::forge::static_lowering::c11_joined_member(joined))
        .chain(seam_calls.clone())
        .collect();

    let header_tmpl = env
        .get_template("c/state_machine.h.jinja2")
        .map_err(|e| GenerateError::TemplateLoad(format!("Template load error: {e}")))?;
    let source_tmpl = env
        .get_template("c/state_machine.c.jinja2")
        .map_err(|e| GenerateError::TemplateLoad(format!("Template load error: {e}")))?;

    // The same bound the Rust policy carries (`MAX_ENABLED`), read from the one
    // function that derives it, so the two backends cannot disagree on how many
    // transitions a selection holds.
    let microstep_bounds = crate::microstep_bounds::MicrostepBounds::of(&model_lowered);
    // docs/adr/0224: the rows the one engine reads, from the model the
    // templates render, which also number the machine's enumerations.
    let engine = minijinja::Value::from_serialize(c11_engine_tables(
        &model_lowered,
        &microstep_bounds,
        &format!(
            "{}{}_EVENT_",
            csym_prefix.to_uppercase(),
            model_lowered.name.to_uppercase()
        ),
    )?);
    // What the machine needs linked, decided once, from the model the
    // templates render: they include each requirement's interface because
    // this set names it, and the output states the same set to the build.
    let mut requires = c11_runtime_requirements(&model_lowered);
    // docs/adr/0110, D1 and D2: a machine whose core may write a real as text
    // or read one out of text hands it to the seams of `sce/real_text.h`,
    // which its build links the text unit for. Its core writes an event's
    // data through the wire writer (`sce-static`), writes and reads a typed
    // payload, or holds a host-run invocation's typed request and result.
    if c11_hands_reals_to_text(
        model.datamodel == crate::model::Datamodel::SceStatic,
        payload.active,
        !host_invoker.defs.is_empty() || !host_invoke_request_checks.is_empty(),
    ) {
        requires.insert(RuntimeRequirement::Real);
    }
    let runtime_requires: Vec<&str> = requires
        .iter()
        .copied()
        .map(RuntimeRequirement::wire_name)
        .collect();
    // docs/adr/0168, step 8: a document of the class is printed as its own
    // transitions beside its tables, from the plan of its effects; any other
    // is printed over its tables alone.
    // A value the deployment supplies is a variable the machine holds as much as
    // one of its own (docs/adr/0109, D12), and the buffer for joins and what a
    // call of a seam is handed are storage of its scratch (docs/adr/0175, D11),
    // which the lean machine keeps none of.
    let compiled = c11_compiled_machine(
        model,
        &model_lowered,
        payload.active,
        !static_lowering.fields.is_empty()
            || static_lowering.deployment.is_some()
            || joined > 0
            || seam_calls.is_some(),
    );
    model_lowered.into_artifact_coordinates();
    let model_val = minijinja::Value::from_serialize(&model_lowered);
    let license_val = minijinja::Value::from_serialize(license_config());

    // The source is rendered first: it emits every reason the machine raises,
    // and the header declares the slot that holds the longest of them
    // (docs/adr/0086, section 8.6 (b)).
    let source_ctx = minijinja::context! {
        model => &model_val,
        base_path => &base_path,
        license_config => &license_val,
        runtime_requires => &runtime_requires,
        max_enabled => microstep_bounds.enabled,
        engine => &engine,
        event_payload_type => &payload.type_name,
        event_payload_active => payload.active,
        event_data_type => &payload.data_type,
        event_lends => payload.lends,
        // docs/adr/0111, D7: the tags of the events whose schema holds a byte
        // string lent on, and whether an entry holds any slot a pool lent.
        event_payload_lent_tags => &payload.lent_tags,
        holds_slots => holds_slots,
        event_payload_entry_defs => &payload.entry_defs,
        event_payload_lift_decl => &payload.lift_decl,
        event_payload_lift_def => &payload.lift_def,
        host_door => minijinja::Value::from_serialize(&host_door),
        links => minijinja::Value::from_serialize(&links),
        link_sends => minijinja::Value::from_serialize(&link_sends),
        link_coupling => minijinja::Value::from_serialize(&link_coupling),
        event_tokens => event_tokens,
        has_native_actions => native.any,
        has_native_duties => native.has_duty,
        native_actions_interface => &native.interface_name,
        native_action_ops => &native.operation_names,
        // docs/adr/0156, D17: what the trace port says of each step's data: the
        // calls of the host, through the table the machine calls in their
        // place, and the data of the events whose data the model gives a type.
        native_actions_trace_calls => &native.trace_calls_def,
        trace_data_events => crate::forge::held_kinds::events_with_data(model),
        csym_prefix => &csym_prefix,
        compiled => minijinja::Value::from_serialize(&compiled),
        data_slot => &data_slot,
        host_invoker_defs => &host_invoker.defs,
        // docs/adr/0055: the wire writer a result's optional field is written
        // with, included whatever the data model.
        host_invoker_source_includes => &host_invoker.source_includes,
        host_invoke_request_checks => &host_invoke_request_checks,
        // docs/adr/0170: the calls of a seam the machine makes, the record each
        // completes with, and whether it imports a seam at all, whose breach
        // it then writes.
        seam_call_sites => &seam_call_sites.sites,
        seam_results => &host_invoker.seam_results,
        // docs/adr/0055: what a completion's field that may be absent is held
        // in and written with.
        seam_result_includes => &host_invoker.seam_result_includes,
        calls_seams => !model.imported_seams.is_empty(),
        answer_schemas => answer_schemas_context(model, Language::C11),
        static_done_data => static_done_data,
        ends_with_done_data => ends_with_done_data,
        static_datamodel => model.datamodel == crate::model::Datamodel::SceStatic,
        static_fields => minijinja::Value::from_serialize(&static_lowering.fields),
        static_published => minijinja::Value::from_serialize(&static_published),
        static_imports => &static_lowering.imports,
        static_adapter_defs => static_lowering.adapter_defs.join("\n\n"),
        static_saved_shape => &static_saved_shape,
        // docs/adr/0109, D12: the values the deployment supplies, which every
        // construction takes and the machine's reader of its configuration reads.
        deployment => minijinja::Value::from_serialize(&static_lowering.deployment),
        // docs/adr/0108, D8: the machine keeps its seed for the algorithms it
        // calls that take their caller's, whether or not it holds a map.
        static_seeds_algorithms => static_lowering.seeds_algorithms,
        module_parameter_starts => &module_parameter_starts,
        // docs/adr/0172, D2 and D3: what the machine samples as each turn opens.
        turn_sample => minijinja::Value::from_serialize(&static_lowering.turn_sample),
        takes_turns => takes_turns,
        // docs/SCE_TEST_PROFILE.md §12.3: the doors a test component's machine
        // reaches its runtime through, which the component the runtime drives
        // registers and delivers the snapshot by.
        test_port_processor => crate::test_component::TEST_PORT_PROCESSOR,
        test_component_invoke_type => crate::test_component::TEST_COMPONENT_INVOKE_TYPE,
        snapshot_event => crate::test_component::SNAPSHOT_EVENT,
    };
    let source_code = source_tmpl.render(&source_ctx).map_err(render_error)?;
    // docs/adr/0110, D2: a machine whose state a saved state holds is saved and
    // restored by a unit of its own, rendered from the source's context and
    // before the book of reasons is sealed, since a restore raises the reasons a
    // start would.
    let saved_source = match static_saved_shape {
        Some(_) => Some(
            env.get_template("c/saved.c.jinja2")
                .map_err(|e| GenerateError::TemplateLoad(format!("Template load error: {e}")))?
                .render(&source_ctx)
                .map_err(render_error)?,
        ),
        None => None,
    };
    data_slot.hold_reasons(crate::forge::c11_reasons::seal());

    let header_ctx = minijinja::context! {
        model => &model_val,
        base_path => &base_path,
        license_config => &license_val,
        runtime_requires => &runtime_requires,
        engine => &engine,
        answer_schemas => answer_schemas_context(model, Language::C11),
        event_payload_defs => &payload.defs,
        event_payload_type => &payload.type_name,
        event_payload_active => payload.active,
        event_data_type => &payload.data_type,
        event_lends => payload.lends,
        event_payload_lent_tags => &payload.lent_tags,
        event_payload_entry_decls => &payload.entry_decls,
        event_payload_lift_storage => &payload.lift_storage,
        host_door => minijinja::Value::from_serialize(&host_door),
        links => minijinja::Value::from_serialize(&links),
        link_sends => minijinja::Value::from_serialize(&link_sends),
        link_coupling => minijinja::Value::from_serialize(&link_coupling),
        event_tokens => event_tokens,
        has_native_actions => native.any,
        has_native_duties => native.has_duty,
        native_actions_defs => &native.interface_def,
        native_actions_interface => &native.interface_name,
        native_action_ops => &native.operation_names,
        // docs/adr/0156, D17: whether the machine keeps its host's table beside
        // the one it calls in its place while its trace port is on.
        native_actions_trace_calls => &native.trace_calls_def,
        csym_prefix => &csym_prefix,
        compiled => minijinja::Value::from_serialize(&compiled),
        data_slot => &data_slot,
        host_invocation_peak => crate::host_processor_analyzer::host_invocation_peak(model),
        host_invoker_decls => &host_invoker.decls,
        // docs/adr/0055: what a result's optional field is held in, included
        // ahead of the declarations that hold it, whatever the data model.
        host_invoker_includes => &host_invoker.header_includes,
        // docs/adr/0170: the header of each seam the machine imports, which
        // declares the checked caller its host's table answers.
        seam_includes => &seam_includes,
        static_fields => minijinja::Value::from_serialize(&static_lowering.fields),
        static_published => minijinja::Value::from_serialize(&static_published),
        static_type_defs => static_lowering.type_defs.join("\n\n"),
        // docs/adr/0109, D12: the values the deployment supplies, declared in the
        // struct every construction takes, and the reader of its configuration.
        deployment => minijinja::Value::from_serialize(&static_lowering.deployment),
        // The units whose types the header names: of the storage the machine holds
        // for its calls of algorithms (docs/adr/0082), and of the records its maps
        // hold (docs/adr/0108, D6 item 4).
        static_header_imports => &static_lowering.header_imports,
        // docs/adr/0082: the storage the machine holds for its calls of algorithms.
        static_scratch_defs => static_lowering
            .scratch
            .as_ref()
            .map(|scratch| scratch.defs.join("\n\n"))
            .unwrap_or_default(),
        // The members of the machine's one scratch record that hold it, beside the
        // roles of its slot (docs/adr/0086, section 8.5 (d)).
        static_scratch_members => &static_scratch_members,
        static_format2_shape => format2_keys(&static_lowering),
        static_saved_shape => &static_saved_shape,
        // docs/adr/0110, D2: the saved form of each type the machine declares,
        // which its saved header declares and its own header does not.
        static_saved_defs => static_lowering.saved_defs.join("\n\n"),
        static_seeds_algorithms => static_lowering.seeds_algorithms,
        static_done_data => static_done_data,
        ends_with_done_data => ends_with_done_data,
        static_datamodel => model.datamodel == crate::model::Datamodel::SceStatic,
        // docs/adr/0055: the runtime's optional type, which the policy, a record
        // and a payload of a machine that holds an optional value name, included
        // by the header that declares them.
        static_optional_include => static_lowering
            .imports
            .iter()
            .find(|line| line.as_str() == crate::forge::static_lowering::C11_OPTIONAL_INCLUDE)
            .cloned()
            .unwrap_or_default(),
        // docs/adr/0172, D2 and D3: what the machine samples as each turn opens.
        turn_sample => minijinja::Value::from_serialize(&static_lowering.turn_sample),
        takes_turns => takes_turns,
    };
    let header_code = header_tmpl.render(&header_ctx).map_err(render_error)?;

    let mut files = vec![
        (format!("{input_stem}_sm.h"), header_code),
        (format!("{input_stem}_sm.c"), source_code),
    ];
    // docs/adr/0110, D2: the saved unit's header, for a machine that is saved
    // and for a test component that reads its module parameters by the readers
    // of a saved value (docs/SCE_TEST_PROFILE.md §11.5), and its source for the
    // first alone.
    if static_saved_shape.is_some() || reads_module_parameters(model.test_component.as_ref()) {
        let saved_header = env
            .get_template("c/saved.h.jinja2")
            .map_err(|e| GenerateError::TemplateLoad(format!("Template load error: {e}")))?
            .render(&header_ctx)
            .map_err(render_error)?;
        files.push((format!("{input_stem}_saved.h"), saved_header));
    }
    if let Some(saved_source) = saved_source {
        files.push((format!("{input_stem}_saved.c"), saved_source));
    }

    Ok(GeneratedOutput {
        files,
        requires,
        ..Default::default()
    })
}

/// Whether a machine is a test component that reads its module parameters,
/// which it reads by the readers of a saved value of their types
/// (docs/SCE_TEST_PROFILE.md §11.5): what puts the saved forms of its types
/// where its own code reads them, in a C11 machine's saved header
/// (`<machine>_saved.h`, docs/adr/0110, D2) and in a C++ machine's header
/// (docs/adr/0236, D3).
fn reads_module_parameters(
    test_component: Option<&crate::test_component::TestComponentProfile>,
) -> bool {
    test_component.is_some_and(|component| !component.module_parameters.is_empty())
}

// ── Kotlin generator ─────────────────────────────────────────────

/// Generate Kotlin code from an analyzed SCXMLModel (filesystem-based).
///
/// `package_prefix` overrides the emitted `package` header's prefix. `None`
/// keeps the default `com.sce.generated` used by every W3C IRP fixture;
/// callers that emit into a non-W3C namespace (e.g. integration fixtures
/// under `com.sce.integration`) pass `Some(prefix)`.
pub fn generate_kotlin(
    model: &SCXMLModel,
    template_dir: &Path,
    package_prefix: Option<&str>,
) -> Result<String, GenerateError> {
    generate_kotlin_for_engine(
        model,
        template_dir,
        package_prefix,
        Language::Kotlin.default_script_engine_target(),
    )
}

/// [`generate_kotlin`] with the run's engine selection named.
///
/// The seam's codegen input reaches the templates here and nowhere else, for
/// the same reason it does on the C++ side: the filters close over it, so a
/// template cannot ask — and therefore cannot ask inconsistently within one
/// artifact.
pub fn generate_kotlin_for_engine(
    model: &SCXMLModel,
    template_dir: &Path,
    package_prefix: Option<&str>,
    script_engine: ScriptEngineTarget,
) -> Result<String, GenerateError> {
    let lowered = crate::host_processor_analyzer::lower_mesh(model, Language::Kotlin);
    let model = lowered.as_ref();
    reject_static_datamodel_in_unsupported_lang(model, Language::Kotlin)?;
    reject_instance_origins_in_unsupported_lang(model, Language::Kotlin)?;
    reject_host_handles_in_unsupported_lang(model, Language::Kotlin)?;
    reject_links_in_unsupported_lang(model, Language::Kotlin)?;
    reject_lent_in_unsupported_lang(model, Language::Kotlin)?;
    reject_principal_in_unsupported_lang(model, Language::Kotlin)?;
    reject_grown_places_in_unsupported_lang(model, Language::Kotlin)?;
    reject_unscripted_finalize(model, Language::Kotlin)?;
    // Neither host refusal here: the Kotlin runtime carries
    // `StateMachineEngine.registerEventProcessor` for §scxml-6.2.5 and
    // `registerInvoker` for §scxml-6.4.1, and the templates emit the `<send>`
    // dispatch and the `<invoke>` start/cancel pair into them.
    reject_native_conditions_in_unsupported_lang(model, "Kotlin")?;
    reject_native_scripts_in_unsupported_lang(model, "Kotlin")?;
    reject_silently_folded_conds(model)?;
    let mut env = new_env();
    load_templates(&mut env, template_dir, Language::Kotlin)?;
    filters::register_kotlin_filters_for_engine(&mut env, &document_scope(model), script_engine);
    register_kotlin_dynamic_filters(&mut env, model);
    render_kotlin(&mut env, model, package_prefix)
}

/// Generate Kotlin code using pre-loaded template strings (WASM-compatible).
///
/// `package_prefix` matches [`generate_kotlin`]'s semantics.
pub fn generate_kotlin_with_templates(
    model: &SCXMLModel,
    templates: &[(&str, &str)],
    package_prefix: Option<&str>,
) -> Result<String, GenerateError> {
    let lowered = crate::host_processor_analyzer::lower_mesh(model, Language::Kotlin);
    let model = lowered.as_ref();
    reject_static_datamodel_in_unsupported_lang(model, Language::Kotlin)?;
    reject_instance_origins_in_unsupported_lang(model, Language::Kotlin)?;
    reject_host_handles_in_unsupported_lang(model, Language::Kotlin)?;
    reject_links_in_unsupported_lang(model, Language::Kotlin)?;
    reject_lent_in_unsupported_lang(model, Language::Kotlin)?;
    reject_principal_in_unsupported_lang(model, Language::Kotlin)?;
    reject_grown_places_in_unsupported_lang(model, Language::Kotlin)?;
    reject_unscripted_finalize(model, Language::Kotlin)?;
    // See `generate_kotlin` above: the Kotlin backend carries both host
    // registries.
    reject_native_conditions_in_unsupported_lang(model, "Kotlin")?;
    reject_native_scripts_in_unsupported_lang(model, "Kotlin")?;
    reject_silently_folded_conds(model)?;
    let mut env = new_env();
    load_template_strings(&mut env, templates, Language::Kotlin)?;
    filters::register_kotlin_filters(&mut env, &document_scope(model));
    register_kotlin_dynamic_filters(&mut env, model);
    render_kotlin(&mut env, model, package_prefix)
}

/// Register model-dependent Kotlin filters (event refs).
///
/// A `<parallel>`'s completion is no longer one of them: the generated
/// machine asks the runtime's Appendix D `isInFinalState`, which is recursive
/// over nested `<parallel>` regions where the expression this used to render
/// was not.
fn register_kotlin_dynamic_filters(env: &mut Environment, model: &SCXMLModel) {
    use crate::kotlin;

    let event_tree = kotlin::build_event_tree(&model.events);
    let branch_events = kotlin::collect_branch_events(&event_tree, "");

    env.add_filter("to_event_ref", move |name: String| -> String {
        kotlin::to_event_ref(&name, &branch_events)
    });
}

fn render_kotlin(
    env: &mut Environment,
    model: &SCXMLModel,
    package_prefix: Option<&str>,
) -> Result<String, GenerateError> {
    use crate::{analyzer, kotlin};

    // EventSchema MCU native lowering — the Kotlin typed
    // `_event.data` payload channel: top-level payload data classes, the
    // nullable `pending<Event>Payload` fields + `populateTypedPayload` override
    // that lift the dequeued event's typed carrier, the per-event `raise<Event>`
    // inject seams, and the per-transition native guard (`pending<Event>Payload
    // != null && (…)`). The per-machine defs ride in the render context; the
    // per-transition guards ride home on the transition's
    // `native_guard` via a single-language clone (same SSOT guard
    // selection as every backend).
    let mut model_lowered = model.clone();
    // Stamp each transition with the
    // symbol identity the sourcemap keys off, before any analysis pass
    // clones or serialises the transitions.
    symbol_mangling::stamp_symbol_attribution(&mut model_lowered);
    // §scxml-G-7: lower `<sce:action>` Custom Action Elements to native host
    // dispatch (engine-free) — same call every backend makes.
    let native_machine_name = filters::to_pascal_case(model.name.clone());
    let native = crate::forge::native_action::render(
        &mut model_lowered,
        &native_machine_name,
        Language::Kotlin,
    );
    // A Kotlin machine that declares `<sce:action>`s is constructed with its
    // host (`kotlin/state_machine.kt.jinja2`).
    refuse_a_test_component_host(
        model,
        native.any,
        "a constructor parameter of the Kotlin machine",
    )?;
    // SCE Accepted Subset §2.15: a `sce-static` machine's expressions are
    // lowered to native Kotlin on this clone, into the slots the templates
    // already render natively; its variables come back as field
    // declarations. An enum a variable is declared as is declared in the
    // unit; the statechart imports no enum document's own.
    let static_lowering =
        crate::forge::static_lowering::lower_kotlin(&mut model_lowered, &native_machine_name)?;
    // docs/SCE_TEST_PROFILE.md §11.5: what each module parameter of a test
    // component starts at before the component reads the suite's value into it.
    let module_parameter_starts =
        crate::forge::generator::kotlin_module_parameter_starts(&static_lowering)?;
    let payload_events: std::collections::BTreeSet<String> = native
        .payload_events
        .union(&static_lowering.payload_events)
        .cloned()
        .collect();
    let payload = crate::forge::generator::build_kotlin_event_payload(
        model,
        &payload_events,
        &static_lowering.enums,
    );
    crate::forge::generator::apply_native_guard_writes(&mut model_lowered, &payload.guard_writes);
    // SCE Accepted Subset §2.12: the typed host-run invoke interface and what
    // the start site holds each request field to; all empty without one.
    let host_invoker = crate::forge::host_invoker_interface::render_kotlin(
        model,
        &filters::to_pascal_case(model.name.clone()),
    );
    let host_invoke_request_checks =
        crate::forge::host_invoker_interface::kotlin_request_checks(model);
    model_lowered.into_artifact_coordinates();
    let model = &model_lowered;

    let machine_name = filters::to_pascal_case(model.name.clone());

    // Shared analysis (language-agnostic, from analyzer). The structure the
    // runtime's Appendix D procedures read — child states, initial targets,
    // history defaults, each transition's targets as written — the templates
    // take from the model itself; nothing here resolves a target to a leaf or
    // routes a transition through its ancestors, because the runtime does both.
    let parent_map = analyzer::compute_parent_map(model);

    // Kotlin-specific analysis (serde_json output for template rendering)
    let invoke_entries = kotlin::compute_invoke_entries(model);

    // Event tree for sealed interface hierarchy
    let event_tree = kotlin::build_event_tree(&model.events);
    let leaf_events = kotlin::collect_leaf_events(&event_tree, "");

    // Pre-render event tree as Kotlin sealed interfaces
    let event_members =
        kotlin::render_event_tree(&event_tree, &format!("{machine_name}Event"), "    ");

    // What bounds every generated method by construction, below the 65,535
    // bytes of code one JVM method holds
    // (`tools/codegen/templates/kotlin/dispatch.kt.jinja2`): how many items one
    // method holds, the packing of weighed items into parts of at most that
    // many, and the holder each transition's constant is declared in.
    env.add_global(
        "kotlin_method_items",
        minijinja::Value::from(kotlin::METHOD_ITEMS),
    );
    // The most values one data class takes in its primary constructor, below
    // the 255 argument slots of one JVM method (`kotlin::DATA_CLASS_VALUES`).
    env.add_global(
        "kotlin_data_class_values",
        minijinja::Value::from(kotlin::DATA_CLASS_VALUES),
    );
    env.add_function("kotlin_parts", |weights: Vec<usize>| {
        kotlin::pack_parts(&weights, kotlin::METHOD_ITEMS)
    });
    let transition_parts = kotlin::transition_parts(model);

    let tmpl = env
        .get_template("state_machine.kt.jinja2")
        .map_err(|e| GenerateError::TemplateLoad(format!("Template load error: {e}")))?;

    let ctx = minijinja::context! {
        model => minijinja::Value::from_serialize(model),
        machine_name => machine_name,
        event_tree => minijinja::Value::from_serialize(&event_tree),
        event_members => event_members,
        leaf_events => minijinja::Value::from_serialize(&leaf_events),
        license_config => minijinja::Value::from_serialize(license_config()),
        kotlin_package_prefix => package_prefix.unwrap_or(KOTLIN_DEFAULT_PACKAGE_PREFIX),
        parent_map => minijinja::Value::from_serialize(&parent_map),
        invoke_entries => minijinja::Value::from_serialize(&invoke_entries),
        transition_parts => minijinja::Value::from_serialize(&transition_parts.holders),
        transition_part_of => minijinja::Value::from_serialize(&transition_parts.holder_of),
        event_payload_active => payload.active,
        event_payload_defs => &payload.defs,
        event_payload_policy_fields => &payload.policy_fields,
        event_payload_populate => &payload.populate,
        event_payload_inject => &payload.inject_methods,
        host_invoker_defs => &host_invoker.defs,
        host_invoker_members => &host_invoker.members,
        host_invoke_request_checks => &host_invoke_request_checks,
        answer_schemas => answer_schemas_context(model, Language::Kotlin),
        static_fields => minijinja::Value::from_serialize(&static_lowering.fields),
        // The `sce:direction="out"` variables — what the host reads and the
        // snapshot carries (SCE Accepted Subset §2.15).
        static_published => minijinja::Value::from_serialize(
            static_lowering
                .fields
                .iter()
                .filter(|f| f.published)
                .collect::<Vec<_>>()
        ),
        static_type_defs => static_lowering.type_defs.join("\n"),
        static_adapter_defs => static_lowering.adapter_defs.join("\n"),
        static_file_annotations => &static_lowering.file_annotations,
        static_imports => &static_lowering.imports,
        static_records => minijinja::Value::from_serialize(&static_lowering.records),
        static_saved_shape => &static_lowering.saved_shape,
        // docs/adr/0172, D2 and D3: the sample the machine takes as each turn opens.
        turn_sample => minijinja::Value::from_serialize(&static_lowering.turn_sample),
        module_parameter_starts => &module_parameter_starts,
        has_native_actions => native.any,
        has_native_duties => native.has_duty,
        accepts_simulated_host => native.has_duty || model.any_child_states_duties(),
        native_actions_defs => &native.interface_def,
        native_actions_interface => &native.interface_name,
        // docs/adr/0156, D17: the host a machine whose trace port is set calls
        // in place of its own, which tells each act to the step that makes it,
        // and the events whose data its run trace says.
        native_actions_trace_calls => &native.trace_calls_def,
        trace_data_events => crate::forge::held_kinds::events_with_data(model),
        // docs/SCE_TEST_PROFILE.md §12.3: the doors a test component's machine
        // reaches its runtime through, which the component the runtime drives
        // registers and delivers the snapshot by.
        test_port_processor => crate::test_component::TEST_PORT_PROCESSOR,
        test_component_invoke_type => crate::test_component::TEST_COMPONENT_INVOKE_TYPE,
        snapshot_event => crate::test_component::SNAPSHOT_EVENT,
    };

    let output = tmpl.render(ctx).map_err(render_error)?;
    // Template leaves class body open; we close it here (implicit contract with state_machine.kt.jinja2)
    Ok(output.trim_end().to_string() + "\n}\n")
}

// ── Go generator ────────────────────────────────────────────────

/// Generate Go code from an analyzed SCXMLModel (filesystem-based).
pub fn generate_go(model: &SCXMLModel, template_dir: &Path) -> Result<String, GenerateError> {
    generate_go_for_module(model, template_dir, None)
}

/// [`generate_go`] for a machine whose generated siblings live under the Go
/// module path `go_module_prefix` (`--go-module-prefix`). A `sce-static`
/// machine that calls an imported algorithm imports its package by that path,
/// so it is required exactly then.
pub fn generate_go_for_module(
    model: &SCXMLModel,
    template_dir: &Path,
    go_module_prefix: Option<&str>,
) -> Result<String, GenerateError> {
    let lowered = crate::host_processor_analyzer::lower_mesh(model, Language::Go);
    let model = lowered.as_ref();
    reject_static_datamodel_in_unsupported_lang(model, Language::Go)?;
    reject_instance_origins_in_unsupported_lang(model, Language::Go)?;
    reject_host_handles_in_unsupported_lang(model, Language::Go)?;
    reject_links_in_unsupported_lang(model, Language::Go)?;
    reject_lent_in_unsupported_lang(model, Language::Go)?;
    reject_principal_in_unsupported_lang(model, Language::Go)?;
    reject_grown_places_in_unsupported_lang(model, Language::Go)?;
    reject_unscripted_finalize(model, Language::Go)?;
    // Neither host refusal here any more: the Go runtime carries
    // `Engine.RegisterEventProcessor` for §scxml-6.2.5 and
    // `Engine.RegisterInvoker` for §scxml-6.4.1, and the templates emit the
    // `<send>` dispatch and the `<invoke>` start/cancel pair into them. The
    // invoker half is the wider of the two — an invocation has a lifetime the
    // exit chain has to end — which is why it landed second.
    reject_native_conditions_in_unsupported_lang(model, "Go")?;
    reject_native_scripts_in_unsupported_lang(model, "Go")?;
    let mut env = new_env();
    load_templates(&mut env, template_dir, Language::Go)?;
    filters::register_go_filters(&mut env, &document_scope(model));
    render_go(&mut env, model, go_module_prefix)
}

/// Generate Go code using pre-loaded template strings (WASM-compatible).
pub fn generate_go_with_templates(
    model: &SCXMLModel,
    templates: &[(&str, &str)],
) -> Result<String, GenerateError> {
    let lowered = crate::host_processor_analyzer::lower_mesh(model, Language::Go);
    let model = lowered.as_ref();
    reject_static_datamodel_in_unsupported_lang(model, Language::Go)?;
    reject_instance_origins_in_unsupported_lang(model, Language::Go)?;
    reject_host_handles_in_unsupported_lang(model, Language::Go)?;
    reject_links_in_unsupported_lang(model, Language::Go)?;
    reject_lent_in_unsupported_lang(model, Language::Go)?;
    reject_principal_in_unsupported_lang(model, Language::Go)?;
    reject_grown_places_in_unsupported_lang(model, Language::Go)?;
    reject_unscripted_finalize(model, Language::Go)?;
    // See `generate_go` above: the Go backend carries both host registries.
    reject_native_conditions_in_unsupported_lang(model, "Go")?;
    reject_native_scripts_in_unsupported_lang(model, "Go")?;
    let mut env = new_env();
    load_template_strings(&mut env, templates, Language::Go)?;
    filters::register_go_filters(&mut env, &document_scope(model));
    render_go(&mut env, model, None)
}

// ── Swift generator ─────────────────────────────────────────────
//
// The Swift backend generates a statechart as a final class conforming to the
// runtime's `StatePolicy` (`backends/swift/runtime`, module `SceRuntime`), driven
// by its `Engine`. It is built up by the constructs it lowers, and refuses by
// name the ones it does not yet ([`reject_swift_unsupported_features`]): a
// document it accepts produces a machine that runs, and one it does not is told
// which construct stands in the way.

/// Generate Swift code from an analyzed SCXMLModel (filesystem-based).
pub fn generate_swift(model: &SCXMLModel, template_dir: &Path) -> Result<String, GenerateError> {
    // SCE_MESH.md §19: a Mesh send is a host-served `sce:mesh` send on a backend whose router is
    // the host's, as every backend but C++ carries it.
    let model = crate::host_processor_analyzer::lower_mesh(model, Language::Swift);
    let model = &*model;
    reject_static_datamodel_in_unsupported_lang(model, Language::Swift)?;
    reject_instance_origins_in_unsupported_lang(model, Language::Swift)?;
    reject_host_handles_in_unsupported_lang(model, Language::Swift)?;
    reject_links_in_unsupported_lang(model, Language::Swift)?;
    reject_lent_in_unsupported_lang(model, Language::Swift)?;
    reject_principal_in_unsupported_lang(model, Language::Swift)?;
    reject_grown_places_in_unsupported_lang(model, Language::Swift)?;
    reject_unscripted_finalize(model, Language::Swift)?;
    reject_swift_unsupported_features(model)?;
    let mut env = new_env();
    load_templates(&mut env, template_dir, Language::Swift)?;
    filters::register_swift_filters(&mut env, &document_scope(model));
    render_swift(&mut env, model)
}

/// Generate Swift code using pre-loaded template strings (WASM-compatible).
pub fn generate_swift_with_templates(
    model: &SCXMLModel,
    templates: &[(&str, &str)],
) -> Result<String, GenerateError> {
    let model = crate::host_processor_analyzer::lower_mesh(model, Language::Swift);
    let model = &*model;
    reject_static_datamodel_in_unsupported_lang(model, Language::Swift)?;
    reject_instance_origins_in_unsupported_lang(model, Language::Swift)?;
    reject_host_handles_in_unsupported_lang(model, Language::Swift)?;
    reject_links_in_unsupported_lang(model, Language::Swift)?;
    reject_lent_in_unsupported_lang(model, Language::Swift)?;
    reject_principal_in_unsupported_lang(model, Language::Swift)?;
    reject_grown_places_in_unsupported_lang(model, Language::Swift)?;
    reject_unscripted_finalize(model, Language::Swift)?;
    reject_swift_unsupported_features(model)?;
    let mut env = new_env();
    load_template_strings(&mut env, templates, Language::Swift)?;
    filters::register_swift_filters(&mut env, &document_scope(model));
    render_swift(&mut env, model)
}

/// The refusal for a construct the Swift backend does not lower yet.
fn swift_unsupported(
    what: impl std::fmt::Display,
    at: Option<crate::forge::error::SourceLocation>,
) -> GenerateError {
    GenerateError::unsupported_at(format!("{what} has no Swift codegen path yet"), at)
}

/// What of an `<invoke>` the Swift statechart templates do not lower yet, in the
/// words the refusal names it by; `None` for one they do.
///
/// A static child session is lowered (§scxml-6.4): one the document carries or names
/// by a file, started when its state is entered, driven by its parent, forwarded
/// what the parent receives when it autoforwards, and cancelled when the state exits.
/// What the invocation hands the child (`<param>`, `namelist`) is lowered for a
/// `sce-static` document, whose static lowering writes each value, and so is the
/// `idlocation` the id of each start is written to. What the child hands back through
/// `<finalize>` and every other way of running one are not, and each is named.
pub(crate) fn swift_invoke_unlowered(
    invoke: &crate::model::Invoke,
    statically_lowered: bool,
    is_ecma: bool,
) -> Option<String> {
    let info = match invoke {
        crate::model::Invoke::Scxml(info) => info,
        crate::model::Invoke::Hybrid(info) => {
            return swift_hybrid_invoke_unlowered(info, statically_lowered, is_ecma)
        }
        crate::model::Invoke::MeshRpc(_) => {
            return Some("a Mesh remote-procedure <invoke>".to_string())
        }
        crate::model::Invoke::Unsupported(info) => {
            return swift_host_invoke_unlowered(info, statically_lowered, is_ecma)
        }
    };
    if info.remote_mesh_target.is_some() {
        return Some("an <invoke> of a Mesh peer".to_string());
    }
    // What the invocation hands the child is a value the static lowering writes
    // (`Param::native_seed`). An `ecmascript` parent reads every argument as the invocation
    // starts, and hands a child that runs a script engine every value it read, which the
    // child's top-level `<data>` of that name takes in place of its own (§scxml-6.4); a
    // child that runs none has no variable to take it, so its values are read for their
    // errors and not given.
    let hands_values = !info.common.base.params.is_empty() || !info.namelist.is_empty();
    if !statically_lowered && hands_values && !is_ecma {
        return Some("an <invoke> with a <param> or a namelist".to_string());
    }
    // An `ecmascript` parent writes the id of the invocation to the location `idlocation`
    // names when the invocation starts; a `sce-static` one holds the id in a string variable of
    // its own, by the statement the static lowering writes (`native_idlocation`, docs/adr/0045),
    // which refuses by name the variable that cannot hold it. This is asked before that lowering
    // runs, so a document under any other data model is the one named here.
    if !is_ecma && !statically_lowered && !info.common.base.idlocation.is_empty() {
        return Some("an <invoke idlocation>".to_string());
    }
    // What the child hands back is a script an `ecmascript` parent runs in its own data model,
    // with `_event` the event the child sent, before it selects on that event.
    if !is_ecma && info.finalizes() {
        return Some("an <invoke> with a <finalize>".to_string());
    }
    // A child that runs a script engine links the engine of its own, which is only the
    // machine an `ecmascript` parent is.
    if !is_ecma && info.common.child_needs_script_engine {
        return Some("an <invoke> of a child that runs a script engine".to_string());
    }
    // A child that declares acts is built with the host its parent's host answers
    // (`native_action::lower_child_hosts`). A child that states a duty is built under the
    // parent's own statement about a simulated host, which the parent's policy does not
    // hold yet.
    if info.common.child_declares_host_duties {
        return Some("an <invoke> of a child that states a duty".to_string());
    }
    None
}

/// What of an `<invoke>` a host runs the Swift templates do not lower yet, in the words
/// the refusal names it by; `None` for one they do.
///
/// One a host declared (the standard host features' types are declared by every host)
/// is started when its state is entered and cancelled when the state exits, and what
/// the host completes it with is a typed record. Its `<param>`s are the fields of the
/// request record when it types one, and the text the host is handed otherwise; a
/// `_sce_deadline_ms` among them is the engine's, which arms it and does not hand it on.
/// Its `src` and `<content>` are the request's, as written or, for a `sce-static` document,
/// as the string the expression computes when the invocation starts, and for an `ecmascript` one
/// as the engine computes it, which also reads its `<param>`s, its namelist and the `idlocation`
/// it writes the id to. What else the request carries is not lowered yet: a `namelist` of a
/// `sce-static` document, and any of these under a data model with no engine, each is named.
fn swift_host_invoke_unlowered(
    info: &crate::model::UnsupportedInvokeInfo,
    statically_lowered: bool,
    is_ecma: bool,
) -> Option<String> {
    let type_name = &info.invoke_type;
    if !info.host_served {
        // §scxml-6.4.1: `type` names no processor this platform implements and no host
        // declared, which classifies on `type` alone: one error.execution when the invoke
        // would have started, and nothing of the request is read. Only an `idlocation` is
        // named, because whether the id is written for an invoke that never ran is not
        // something the clause says.
        return (!info.base.idlocation.is_empty()).then(|| "an <invoke idlocation>".to_string());
    }
    // A `sce-static` document's request is native code its static lowering writes, which has no
    // namelist; the engine of an `ecmascript` one reads the namelist with the rest.
    if statically_lowered && !info.namelist.is_empty() {
        return Some(format!(
            "an <invoke type=\"{type_name}\"> a host runs with a namelist"
        ));
    }
    // A `src` and a `<content>` the document writes are the request's, as written. One an
    // expression computes is a string of the machine's fields for a `sce-static` document,
    // whose static lowering writes it, and the engine's for an `ecmascript` one; a document
    // of neither has nothing to compute it with.
    if !statically_lowered && !is_ecma {
        for (written, what) in [
            (&info.namelist, "a namelist"),
            (&info.srcexpr, "a srcexpr a script engine computes"),
            (
                &info.contentexpr,
                "a <content expr> a script engine computes",
            ),
        ] {
            if !written.is_empty() {
                return Some(format!(
                    "an <invoke type=\"{type_name}\"> a host runs with {what}"
                ));
            }
        }
    }
    // The id the invocation starts under is written to the location by the engine of an
    // `ecmascript` document; a static one writes it by native code the host-run start does not
    // carry yet.
    if !is_ecma && !info.base.idlocation.is_empty() {
        return Some("an <invoke idlocation>".to_string());
    }
    None
}

/// The first `<sce:action>` of `state` whose argument reads the data of the event being
/// processed, which the Swift host call does not carry yet: the typed payload a call
/// reads is bound by a guard of the call's own, written per backend
/// (`native_action::guard_payload`), and Swift has none. Named with the argument and
/// where the document wrote the action.
fn first_swift_unlowered_host_argument(
    blocks: &[crate::model::ContentBlock<'_>],
    state: &str,
) -> Option<(String, Option<crate::forge::error::SourceLocation>)> {
    fn walk(
        actions: &[crate::model::Action],
    ) -> Option<(String, Option<crate::forge::error::SourceLocation>)> {
        for action in actions {
            if action.action_type == "native_action" {
                if let Some(arg) = action
                    .params
                    .iter()
                    .find(|p| crate::forge::expr::references_event_data_lexically(&p.expr))
                {
                    return Some((
                        format!(
                            "the <sce:arg name=\"{}\"> of the <sce:action name=\"{}\"> reads the \
                             data of the event",
                            arg.name, action.native_action_name
                        ),
                        action.source_location.clone(),
                    ));
                }
            }
            for block in action.nested_blocks() {
                if let Some(hit) = walk(block.actions) {
                    return Some(hit);
                }
            }
        }
        None
    }
    blocks
        .iter()
        .filter(|block| block.state == state)
        .find_map(|block| walk(block.actions()))
}

/// What of an `<invoke srcexpr>` the Swift templates do not lower yet, in the words the
/// refusal names it by; `None` for one they do (§scxml-6.4, docs/SCE_ACCEPTED_SUBSET.md
/// §2.13).
///
/// The value `srcexpr` computes names, by its document stem, one of the candidates the
/// invoke declares, and the build writes a child for each: so an invoke with no declared
/// candidate has nothing to start, a `contentexpr` computes a document the build never
/// saw, and a document under another data model has no lowered value to read.
fn swift_hybrid_invoke_unlowered(
    info: &crate::model::HybridInvokeInfo,
    statically_lowered: bool,
    is_ecma: bool,
) -> Option<String> {
    if !info.contentexpr.is_empty() {
        return Some("an <invoke> whose child a contentexpr computes".to_string());
    }
    // §scxml-6.4: with no candidates declared the child is the stub the build writes beside the
    // machine (an immediate `<final>`, [`crate::model::HybridInvokeInfo::stub_document`]); the
    // expression is read to classify its errors, and the stub is what starts. Only an engine
    // reads an expression, so a document of another data model has nothing to evaluate it with.
    if info.candidates.is_empty() && (!is_ecma || info.common.child_name.is_empty()) {
        return Some("an <invoke srcexpr> that declares no sce:candidates".to_string());
    }
    // §scxml-6.4: an `ecmascript` parent reads the `srcexpr` with its engine as the invocation
    // starts, hands the arguments to the candidate the value names as it does to a fixed child,
    // and writes the id to the `idlocation`. A `sce-static` one computes the value from its own
    // fields, and any other model has no language to write the expression in.
    if !statically_lowered && !is_ecma {
        return Some(
            "an <invoke srcexpr> in a document that is neither datamodel=\"sce-static\" nor \
             \"ecmascript\""
                .to_string(),
        );
    }
    // The `idlocation` is the id of each start, written by a `sce-static` parent to a string
    // variable of its own (docs/adr/0045) and by an `ecmascript` one through its engine: the
    // check above already refused every other data model.
    // A candidate that runs an engine of its own is a child an `ecmascript` parent hands its
    // values to as JSON; a `sce-static` parent has no way to give it one.
    if info
        .candidates
        .iter()
        .any(|c| (!is_ecma && c.child_needs_script_engine) || c.child_declares_host_duties)
    {
        return Some(
            "an <invoke srcexpr> with a candidate that runs a script engine or states a duty"
                .to_string(),
        );
    }
    None
}

/// Whether the Swift templates lower an executable element of this type outside
/// `datamodel="sce-static"`, whose actions are the static lowering's to judge.
///
/// `<raise>`, and a `<send>` or `<cancel>` of literals: the event, target, delay, `<param>`s
/// and `<content>` the document writes as text are read by the template, and need no engine.
/// What an expression would compute (`eventexpr`, `targetexpr`, `delayexpr`, `typeexpr`,
/// `idlocation`, a `<param expr>` that is not a string literal, a `namelist`, a `<content
/// expr>`, a `<cancel sendidexpr>`) is a cause the analyzer names, and
/// [`swift_ecmascript_cause_unlowered`] refuses each by name for an `ecmascript` document; a
/// `null` one has no expression language to write them in.
///
/// An `<assign>` too, for an `ecmascript` document: its location and its expression are lowered to
/// Lua and run by the engine. A `null` document has no location language to name a variable in, so
/// the assign it could not write is not one the template is asked to drop.
///
/// An `<if>` too, for the same documents: each `cond` of the chain is lowered to Lua and run by the
/// engine, and a branch it cannot run is false and ends the block. A `null` document has no
/// condition language, so a cond the build could not decide is not one the template can print.
///
/// An inline `<script>` too: its body is lowered to Lua and run by the engine, and a body that fails
/// raises `error.execution` and ends the block. A `null` document has no language to write one in.
///
/// A `<log>` too: its expression is lowered to Lua and shown as ECMAScript converts it to a string,
/// and an expression that fails raises `error.execution` and ends the block.
///
/// A `<foreach>` too: the engine reads its array once, and a native loop binds the item and the
/// index to each element in turn; a body element that raised its own error, and an array the engine
/// cannot walk, end the block that holds the loop.
fn swift_lowers_action_type(action_type: &str, is_ecma: bool) -> bool {
    match action_type {
        "raise" | "send" | "cancel" => true,
        "assign" | "if" | "script" | "log" | "foreach" => is_ecma,
        _ => false,
    }
}

/// The attribute of a `<send>` an expression computes that the Swift templates do not lower, named.
///
/// For an `ecmascript` document the event, the target, the delay, the `idlocation` and the
/// `<content expr>` are lowered to Lua and run by the engine, and so are the `<param>`s and the
/// namelist (their causes are lowered in [`swift_ecmascript_cause_unlowered`]); so is the processor
/// type an expression computes, which the machine checks when the send runs and which does not
/// change the route the element was lowered for. A BasicHTTP send's body is the form its
/// `<param>`s make, so a `<content expr>` there has nowhere to go. A `null` document has no
/// expression language to write any of them in.
///
/// A BasicHTTP send is judged by the rule a `sce-static` document's is
/// ([`crate::forge::static_lowering::SwiftTarget::unlowered_http_send`]), whatever the data model:
/// the template posts it to the URL the document writes, or an `ecmascript` document's engine
/// computes, with its `<param>`s as the form, at once or when the delay is over. A `<content>` body
/// and the other axes that rule names are not lowered. Without the rule a body would be dropped,
/// which is the answer the document did not ask for.
fn swift_send_unlowered(send: &crate::model::Action, is_ecma: bool) -> Option<String> {
    // A processor the host serves owns the whole send, whatever the data model: the template
    // hands the request the document wrote to the host and delivers nothing locally. It is
    // judged by the rule a `sce-static` document's is; the expressions it reads are judged below,
    // as any send's are.
    if send.send_type_host_served {
        if let Some(what) = crate::forge::static_lowering::SwiftTarget::unlowered_host_send(send) {
            return Some(what);
        }
    }
    let over_http = send.send_type.contains("BasicHTTPEventProcessor");
    let expression = [
        ("<send typeexpr>", &send.typeexpr, true),
        ("<send contentexpr>", &send.contentexpr, !over_http),
        ("<send eventexpr>", &send.eventexpr, true),
        ("<send targetexpr>", &send.targetexpr, true),
        ("<send delayexpr>", &send.delayexpr, true),
        ("<send idlocation>", &send.idlocation, true),
    ]
    .into_iter()
    .find(|(_, expr, lowered_for_ecma)| !expr.is_empty() && !(is_ecma && *lowered_for_ecma))
    .map(|(what, _, _)| what.to_string());
    expression.or_else(|| {
        (over_http && send.types.is_empty())
            .then(|| {
                crate::forge::static_lowering::SwiftTarget::unlowered_http_send(send, true, is_ecma)
            })
            .flatten()
    })
}

/// Whether `actions` hold, at any depth, an executable element the Swift
/// templates do not lower: the first one's type and position.
fn first_unlowered_swift_action(
    actions: &[crate::model::Action],
    is_ecma: bool,
) -> Option<(String, Option<crate::forge::error::SourceLocation>)> {
    for action in actions {
        if action.action_type == "send" {
            if let Some(what) = swift_send_unlowered(action, is_ecma) {
                return Some((what, action.source_location.clone()));
            }
        }
        if !swift_lowers_action_type(&action.action_type, is_ecma) {
            return Some((
                format!("<{}>", action.action_type.replace('_', ":")),
                action.source_location.clone(),
            ));
        }
        for block in action.nested_blocks() {
            if let Some(hit) = first_unlowered_swift_action(block.actions, is_ecma) {
                return Some(hit);
            }
        }
    }
    None
}

/// Refuse a document that holds a construct the Swift templates do not lower,
/// naming it and where the document wrote it.
///
/// Asked before a template runs, because the alternative is worse than a
/// refusal: a template reads an element it has no arm for as nothing, and the
/// machine it produced would compile and not do what the document said.
fn reject_swift_unsupported_features(model: &SCXMLModel) -> Result<(), GenerateError> {
    // A `sce-static` document's expressions and executable content are the static
    // lowering's to judge ([`crate::forge::static_lowering::SwiftTarget`]), which
    // names what it does not spell yet; a `null` one has none, and the guards and
    // content its templates read are the ones below. An `ecmascript` one is lowered
    // to Lua at build time and run by the `SceLua` engine
    // (docs/SCE_LUA_TRANSLATION_SEAM.md), for the constructs
    // [`swift_ecmascript_unlowered`] does not name.
    let (is_static, is_ecma) = match model.datamodel {
        crate::model::Datamodel::Null => (false, false),
        crate::model::Datamodel::SceStatic => (true, false),
        crate::model::Datamodel::EcmaScript => (false, true),
    };
    let blocks = model.content_blocks();
    let mut states: Vec<&crate::model::State> = model.states.values().collect();
    states.sort_by_key(|state| state.document_order);
    for state in states {
        for invoke in &state.invokes {
            if let Some(what) = swift_invoke_unlowered(invoke, is_static, is_ecma) {
                return Err(swift_unsupported(
                    format!("{what} in state '{}'", state.id),
                    invoke.base().source_location.clone(),
                ));
            }
        }
        // A `sce-static` document's <donedata> is native code the lowering has finished
        // (SCE Accepted Subset §2.15), and an `ecmascript` one is read by the engine. A `null`
        // document's can only be inline `<content>`, since a `<param>` needs an `expr` or a
        // `location` the parser refuses under it, and that text is finished at build time
        // (`filters::inline_content_reading`, which reads no expression in it), so every
        // data model's <donedata> is lowered.
        if is_static {
            // The host call is rendered before the static lowering judges the rest, so an
            // argument it cannot spell is named here, where a renderer has not run.
            if let Some((what, at)) = first_swift_unlowered_host_argument(&blocks, &state.id) {
                return Err(swift_unsupported(what, at));
            }
            continue;
        }
        for transition in &state.transitions {
            if !transition.cond.is_empty() && !transition.is_pure_in_predicate {
                if !is_ecma {
                    return Err(swift_unsupported(
                        format!(
                            "cond=\"{}\" in state '{}' (only an In() predicate is a guard of a \
                             datamodel=\"null\" document)",
                            transition.cond, state.id
                        ),
                        transition.source_location.clone(),
                    ));
                }
                // The engine runs ECMAScript lowered to Lua; a guard written in another
                // language is not lowered by anything here.
                if transition.is_cpp_condition || transition.is_kt_condition {
                    return Err(swift_unsupported(
                        format!(
                            "cond=\"{}\" in state '{}' (a native guard of another language)",
                            transition.cond, state.id
                        ),
                        transition.source_location.clone(),
                    ));
                }
            }
            if let Some((what, at)) = first_unlowered_swift_action(&transition.actions, is_ecma) {
                return Err(swift_unsupported(
                    format!("{what} in a transition of state '{}'", state.id),
                    at.or_else(|| transition.source_location.clone()),
                ));
            }
        }
        // The state's own eventless content; a `<history>`'s default
        // transition is refused whole below.
        let own = blocks.iter().filter(|block| {
            block.state == state.id
                && matches!(
                    block.site,
                    crate::model::ContentSite::Entry(_)
                        | crate::model::ContentSite::Exit(_)
                        | crate::model::ContentSite::Initial
                )
        });
        for block in own {
            if let Some((what, at)) = first_unlowered_swift_action(block.actions(), is_ecma) {
                return Err(swift_unsupported(
                    format!("{what} in state '{}'", state.id),
                    at.or_else(|| state.source_location.clone()),
                ));
            }
        }
    }
    for (id, history) in &model.history_states {
        if !history.default_actions.is_empty() {
            return Err(swift_unsupported(
                format!("the default content of <history> '{id}'"),
                history.source_location.clone(),
            ));
        }
    }
    if is_ecma {
        if let Some((what, at)) = swift_ecmascript_unlowered(model) {
            return Err(swift_unsupported(what, at));
        }
    }
    Ok(())
}

/// What a `datamodel="ecmascript"` document holds that the Swift templates do not lower yet,
/// named, and where the document wrote it; `None` for a document the engine can run whole.
///
/// What is lowered is the `<data>` initialiser that is an expression, top level or in a state
/// (declared at load under early binding, on the state's first entry under late binding), the
/// `cond` of a transition, and an `<assign>`. Every other reason a document needs the
/// engine is a [`crate::script_engine_analyzer::ScriptEngineCauseKind`], and each is decided by
/// [`swift_ecmascript_cause_unlowered`], which has no default arm: a cause added there is a
/// compile error here before it is a construct that quietly runs without its engine call.
fn swift_ecmascript_unlowered(
    model: &SCXMLModel,
) -> Option<(String, Option<crate::forge::error::SourceLocation>)> {
    crate::script_engine_analyzer::analyze(model)
        .into_iter()
        .find_map(|cause| {
            swift_ecmascript_cause_unlowered(&cause.kind).map(|what| (what, cause.location))
        })
}

/// The words a refusal names one reason a document needs the engine by, or `None` for a reason
/// the Swift templates lower. Exhaustive on purpose.
fn swift_ecmascript_cause_unlowered(
    kind: &crate::script_engine_analyzer::ScriptEngineCauseKind,
) -> Option<String> {
    use crate::script_engine_analyzer::ScriptEngineCauseKind as Cause;
    let named = |what: &str, at: &str| Some(format!("{what} in '{at}'"));
    match kind {
        Cause::DatamodelVariableInit { .. }
        | Cause::TransitionGuard { .. }
        | Cause::AssignAction { .. }
        | Cause::IfCondition { .. }
        | Cause::ElseIfCondition { .. }
        | Cause::InlineScriptAction { .. }
        | Cause::LogExpr { .. }
        // One cause for every attribute of a `<send>` an expression computes; the ones the
        // templates do not lower are named where the actions are read
        // ([`swift_send_unlowered`]), which can tell them apart.
        | Cause::SendDynamicAttr { .. }
        // The data of a `<send>`: each `<param>` and each name of a namelist is a value the engine
        // reads and the pair carries with its type (`evaluateJSON`).
        | Cause::SendNamelist { .. }
        | Cause::SendParamExpr { .. }
        // The inline text of a `<content>` that reads as an expression is evaluated as the send
        // runs (`evaluateJSON`) and fails as a `<content expr>` does.
        | Cause::SendContentExpr { .. }
        | Cause::ForeachAction { .. }
        // The data of a final state's done event: each `<param>` and the `<content>` are values
        // the engine reads as the state is entered (`evaluateJSON`).
        | Cause::DonedataParam { .. }
        | Cause::DonedataContent { .. }
        // The id a `<cancel sendidexpr>` names is a value the engine reads as the action runs
        // (`evaluateText`); one that cannot be read is the action's `error.execution`.
        | Cause::CancelExpr { .. }
        // What an invocation hands its child, and a child that runs an engine of its own, are
        // decided where the invoke is read (`swift_invoke_unlowered`), which knows the data
        // model of the parent: an `ecmascript` one hands each value to the child as JSON.
        | Cause::StaticInvokeNamelist { .. }
        | Cause::ChildInvokeNeedsScriptEngine { .. }
        // A `srcexpr` is read by the engine as the invocation starts, and the candidates the
        // document declares are what it can name; what a hybrid invoke cannot lower (a
        // `contentexpr`, no declared candidates, a candidate that states a duty) is refused
        // where the invoke is read, by `swift_hybrid_invoke_unlowered`.
        | Cause::HybridInvoke { .. }
        | Cause::GlobalScript => None,
        Cause::UnresolvedExternalScript => {
            Some("a top-level <script src> it could not read".to_string())
        }
        // The request of an `<invoke>` a host runs is read by the engine as the invocation starts: its `src`
        // and `<content>`, the namelist and each `<param>` (`evaluateWire`), and one that cannot be read is
        // the element's `error.execution`. A Mesh request is such an invoke once the build has lowered it to
        // the host-served invoke of the same type, so the cause it costs is this one.
        Cause::HostInvokeExpr { .. } => None,
        Cause::MeshRpcSrcExpr { invoke_id } | Cause::MeshRpcRequestExpr { invoke_id } => {
            named("a Mesh <invoke> evaluated at its start", invoke_id)
        }
    }
}

fn render_swift(env: &mut Environment, model: &SCXMLModel) -> Result<String, GenerateError> {
    let machine_name = filters::to_pascal_case(model.name.clone());
    let mut model_lowered = model.clone();
    // Stamp each transition with the symbol identity the sourcemap keys off, before
    // any analysis pass clones or serialises the transitions.
    symbol_mangling::stamp_symbol_attribution(&mut model_lowered);
    // §scxml-G-7: lower `<sce:action>` to a call of the machine's host, as every
    // backend does, before the static lowering reads the rest of the document.
    let native =
        crate::forge::native_action::render(&mut model_lowered, &machine_name, Language::Swift);
    // A Swift machine that declares `<sce:action>`s takes its host where its policy
    // is constructed (`<Machine>Policy(actions:)`, `swift/state_machine.swift.jinja2`).
    refuse_a_test_component_host(
        model,
        native.any,
        "a parameter of the Swift policy's initializer",
    )?;
    // SCE Accepted Subset §2.15: a `sce-static` document's every expression lowered
    // to Swift — its variables as properties of the policy. Nothing for any other
    // data model.
    let static_lowering =
        crate::forge::static_lowering::lower_swift(&mut model_lowered, &machine_name)?;
    // docs/SCE_TEST_PROFILE.md §11.5: what each module parameter of a test
    // component starts at before the component reads the suite's value into it.
    let module_parameter_starts =
        crate::forge::generator::swift_module_parameter_starts(&static_lowering)?;
    let static_published: Vec<&crate::forge::static_lowering::StaticField> = static_lowering
        .fields
        .iter()
        .filter(|f| f.published)
        .collect();
    // The typed `_event.data` channel of the events a lowered expression reads a
    // field of (NL-to-IR Item C1 Path A).
    let payload = crate::forge::generator::build_swift_event_payload(
        model,
        &static_lowering.payload_events,
        &static_lowering.enums,
    );
    // The typed records a host-run `<invoke>` completes with, and the interface a host
    // registers to run them.
    let host_invokers =
        crate::forge::host_invoker_interface::render_swift(&model_lowered, &machine_name);
    model_lowered.into_artifact_coordinates();
    let model = &model_lowered;

    let tmpl = env
        .get_template("state_machine.swift.jinja2")
        .map_err(|e| GenerateError::TemplateLoad(format!("Template load error: {e}")))?;
    let ctx = minijinja::context! {
        model => minijinja::Value::from_serialize(model),
        machine_name => machine_name,
        // Whether the document's expressions are ECMAScript, which a script engine reads: the
        // text of a `<send>`'s `<content>` then travels as written for the receiver's engine to
        // read by the order the payload clause of Appendix B gives its readings, where under any
        // other data model it is the last of them taken at build time.
        ecmascript_datamodel => matches!(model.datamodel, crate::model::Datamodel::EcmaScript),
        license_config => minijinja::Value::from_serialize(license_config()),
        has_native_actions => native.any,
        has_native_duties => native.has_duty,
        native_actions_defs => &native.interface_def,
        native_actions_interface => &native.interface_name,
        // docs/adr/0156, D17: the host a machine whose trace port is set calls
        // in place of its own, which tells each act to the step that makes it,
        // and the events whose data its run trace says.
        native_actions_trace_calls => &native.trace_calls_def,
        trace_data_events => crate::forge::held_kinds::events_with_data(model),
        static_fields => minijinja::Value::from_serialize(&static_lowering.fields),
        static_published => minijinja::Value::from_serialize(&static_published),
        static_type_defs => static_lowering.type_defs.join("\n\n"),
        static_adapter_defs => static_lowering.adapter_defs.join("\n\n"),
        // The shape a saved state of this machine is bound to, for a machine the Swift runtime
        // saves; absent for one it does not yet, which is generated without the save API.
        static_saved_shape => swift_saved_shape(model, &static_lowering),
        // docs/adr/0172, D2 and D3: the sample the policy takes as each turn opens.
        turn_sample => minijinja::Value::from_serialize(&static_lowering.turn_sample),
        module_parameter_starts => &module_parameter_starts,
        event_payload_active => payload.active,
        event_payload_defs => &payload.defs,
        event_payload_policy_fields => &payload.policy_fields,
        event_payload_populate => &payload.populate,
        event_payload_lift => &payload.lift,
        event_payload_clear => &payload.clear,
        event_payload_raise_seams => &payload.raise_seams,
        host_invoker_defs => &host_invokers,
        answer_schemas => answer_schemas_context(model, Language::Swift),
        // docs/SCE_TEST_PROFILE.md §12.3: the doors a test component's machine
        // reaches its runtime through, which the component the runtime drives
        // registers and delivers the snapshot by, and the runtime's module, by the
        // one name the lowering and a template's unit call it by.
        test_port_processor => crate::test_component::TEST_PORT_PROCESSOR,
        test_component_invoke_type => crate::test_component::TEST_COMPONENT_INVOKE_TYPE,
        snapshot_event => crate::test_component::SNAPSHOT_EVENT,
        test_runtime => crate::std_imports::SWIFT_TEST_RUNTIME_MODULE,
    };
    tmpl.render(ctx).map_err(render_error)
}

/// The scalar `sce:type`s the Swift runtime saves and restores a variable of (`SavedValues`): the numbers,
/// the truth value, the bounded text and the byte string (its Latin-1 text).
const SWIFT_SAVED_SCALARS: &[&str] = &[
    "uint8", "uint16", "uint32", "uint64", "int8", "int16", "int32", "int64", "float32", "float64",
    "bool", "string", "bytes",
];

/// The shape a Swift machine's saved state is bound to, or `None` for a machine the Swift runtime does not save
/// yet. The generator computes the shape of every machine whose state a saved state can hold whole
/// ([`crate::forge::static_lowering::StaticLowering::saved_shape`]); what Swift adds is what its runtime holds
/// of that state so far: every variable a scalar of [`SWIFT_SAVED_SCALARS`], an enum, a record, a list, or one
/// of those that may be absent (see [`swift_saves_field`]), and a tree of child sessions of such
/// machines ([`crate::forge::static_lowering::a_swift_tree_can_hold`]).
/// A machine past that is generated without the save API
/// rather than with one that would silently drop part of its state, as the generator does for a machine whose
/// state no backend can hold.
fn swift_saved_shape(
    model: &SCXMLModel,
    lowering: &crate::forge::static_lowering::StaticLowering,
) -> Option<crate::forge::static_lowering::SavedShape> {
    let shape = lowering.saved_shape.as_ref()?;
    let holds_every_field = lowering.fields.iter().all(swift_saves_field);
    // What the document starts, and what every child of it starts, is a session the Swift runtime saves too.
    if !crate::forge::static_lowering::a_swift_tree_can_hold(model) || !holds_every_field {
        return None;
    }
    Some(shape.clone())
}

/// Whether the Swift runtime saves and restores a variable of this kind.
fn swift_saves_field(field: &crate::forge::static_lowering::StaticField) -> bool {
    let scalar = SWIFT_SAVED_SCALARS.contains(&field.saved_type.as_str());
    match (field.saved_kind, field.saved_elem) {
        ("scalar", _) => scalar,
        ("enum", _) => true,
        // A list of numbers, truth values, texts or byte strings, and a record, a list of them: the record
        // type writes and reads itself (`StaticTarget::record_def`).
        ("list", _) => scalar,
        ("record" | "record_list", _) => true,
        // A union writes and reads itself as its tag beside the fields of its case, as a record does
        // (docs/adr/0092, section 6.1 item 7).
        ("union", _) => true,
        // A value that may be absent is saved as `null` or as its present value: a scalar, an enum, a record
        // or a union.
        ("optional", Some("scalar")) => scalar,
        ("optional", Some("enum" | "record" | "union")) => true,
        _ => false,
    }
}

// ── Python generator ────────────────────────────────────────────
//
// Python AOT backend: atomic + compound + parallel + history states,
// basic + eventless transitions, onentry/onexit, transition guards and
// actions, `<data>` early-binding datamodel with `<assign>` updates,
// `<raise>` for internal events, `<send>`/`<cancel>`, and
// `<invoke type="scxml">`. Generated `*_sm.py`
// modules depend on `sce-python-runtime` (pure-Python W3C SCXML engine) —
// analogous to how the Go backend depends on `sce-go-runtime` and Kotlin on
// its runtime package. The pybind11 channel under `sce-python/` is a
// separate (interpreter-mode) integration and is not used here.

/// Generate Python code from an analyzed SCXMLModel (filesystem-based).
pub fn generate_python(model: &SCXMLModel, template_dir: &Path) -> Result<String, GenerateError> {
    let lowered = crate::host_processor_analyzer::lower_mesh(model, Language::Python);
    let model = lowered.as_ref();
    reject_static_datamodel_in_unsupported_lang(model, Language::Python)?;
    reject_instance_origins_in_unsupported_lang(model, Language::Python)?;
    reject_host_handles_in_unsupported_lang(model, Language::Python)?;
    reject_links_in_unsupported_lang(model, Language::Python)?;
    reject_lent_in_unsupported_lang(model, Language::Python)?;
    reject_principal_in_unsupported_lang(model, Language::Python)?;
    reject_grown_places_in_unsupported_lang(model, Language::Python)?;
    reject_unscripted_finalize(model, Language::Python)?;
    // Neither host refusal here: the Python runtime carries
    // `Engine.register_event_processor` for §scxml-6.2.5 and
    // `Engine.register_invoker` for §scxml-6.4.1, and the templates emit the
    // `<send>` dispatch and the `<invoke>` start/cancel pair into them.
    reject_native_conditions_in_unsupported_lang(model, "Python")?;
    reject_native_scripts_in_unsupported_lang(model, "Python")?;
    reject_python_unsupported_features(model)?;
    let mut env = new_env();
    load_templates(&mut env, template_dir, Language::Python)?;
    filters::register_python_filters(&mut env, &document_scope(model));
    render_python(&mut env, model)
}

/// Generate Python code using pre-loaded template strings (WASM-compatible).
pub fn generate_python_with_templates(
    model: &SCXMLModel,
    templates: &[(&str, &str)],
) -> Result<String, GenerateError> {
    let lowered = crate::host_processor_analyzer::lower_mesh(model, Language::Python);
    let model = lowered.as_ref();
    reject_static_datamodel_in_unsupported_lang(model, Language::Python)?;
    reject_instance_origins_in_unsupported_lang(model, Language::Python)?;
    reject_host_handles_in_unsupported_lang(model, Language::Python)?;
    reject_links_in_unsupported_lang(model, Language::Python)?;
    reject_lent_in_unsupported_lang(model, Language::Python)?;
    reject_principal_in_unsupported_lang(model, Language::Python)?;
    reject_grown_places_in_unsupported_lang(model, Language::Python)?;
    reject_unscripted_finalize(model, Language::Python)?;
    // See `generate_python` above: the Python backend carries both host
    // registries.
    reject_native_conditions_in_unsupported_lang(model, "Python")?;
    reject_native_scripts_in_unsupported_lang(model, "Python")?;
    reject_python_unsupported_features(model)?;
    let mut env = new_env();
    load_template_strings(&mut env, templates, Language::Python)?;
    filters::register_python_filters(&mut env, &document_scope(model));
    render_python(&mut env, model)
}

/// Explicitly reject features the Python codegen does not implement.
/// Failing loudly here keeps generated `*_sm.py` honest: every accepted
/// document produces a working module instead of a silently degraded
/// one. `<parallel>`, `<history>`, the executable-content set, and
/// `<invoke type="scxml">` are all accepted; the rejects below cover
/// action elements outside the supported set, and `<send>` forms with no
/// supported transport or event identifier. A written target that names a
/// session, by its id or by the location it publishes, is a supported
/// transport: the template routes it as the value a `targetexpr` computes.
///
/// `<invoke type="sce:mesh-rpc">` is not refused here. §scxml-6.4:
/// `<invoke type="scxml">` (static src=/inline) and `<invoke
/// srcexpr/contentexpr>` (hybrid) lower the same way — the hybrid stub
/// `generate_hybrid_child_scxmls` writes produces a child whose immediate
/// `<final>` raises `done.invoke.<id>`. A mesh-rpc invoke has been lowered
/// to a host-served invoke before this runs (`host_processor_analyzer::
/// lower_mesh`, SCE_MESH.md §mesh-19), which Python runs like any other.
fn reject_python_unsupported_features(model: &SCXMLModel) -> Result<(), GenerateError> {
    // §scxml-5.3 — Python AOT used to reject `<data id>` names that
    // collide with Python keywords (`class`, `lambda`, …) because the
    // pre-Lua datamodel stored values as bare Python identifiers parsed
    // by `eval` directly. Post-Lua-migration the datamodel lives inside
    // the `IScriptEngine` session and is accessed exclusively via
    // string-keyed `declare_variable` / `set_variable` / `<assign
    // location>` calls; user expressions go through the
    // ECMAScript→Lua transformer (`to_lua_expr` / `to_lua_guard` /
    // `to_lua_script`) so the SCXML author's identifier never reaches
    // a Python parser. No keyword reject is needed.
    // §scxml-3.13 — `<transition event="*">` matches every external
    // event except the eventless NULL sentinel; the codegen lowers it to
    // `if event != Event.NULL` in `process_transition.py.jinja2`. Prefix
    // (`event="foo.*"`) and multi-event (`event="foo bar"`) descriptors
    // lower through the `_event_name_matches` helper in the same
    // template (W3C 3.13 token-prefix match); no reject is needed.
    // Dynamic `<send>` expressions are accepted: eventexpr / delayexpr
    // evaluate against the datamodel at action time, payload
    // marshalling runs through `_eval_send_payload`, and `idlocation`
    // is written back by `_resolve_send_id`. Only `<send target>`
    // values outside the supported transport set (`#_…`, a session's
    // location `sce://scxml/…`, the `!` sentinel, `http(s)://…`) are
    // reject-walled below.
    fn check_actions(
        actions: &[crate::model::Action],
        context: &str,
        static_model: bool,
    ) -> Result<(), GenerateError> {
        // §scxml-G-7 `native_action` is on this list because the Python
        // backend now lowers `<sce:action>` to a direct call on the generated
        // `<Machine>Actions` Protocol — see `_actions.py.jinja2`'s dispatch
        // arm. It is listed here rather than special-cased ahead of the walk
        // because this list is what the walk consults, and a construct the
        // emitter handles but the list omits is refused for a reason that
        // stopped being true.
        const SUPPORTED_ACTIONS: &[&str] = &[
            "script",
            "assign",
            "raise",
            "log",
            "if",
            "foreach",
            "send",
            "cancel",
            "native_action",
        ];
        // SCE Accepted Subset §2.15: a list a `sce-static` document fills and
        // empties, and a text it lifts into a record (docs/adr/0087), are
        // lowered to native statements by the static lowering
        // (`static_lowering::PythonTarget`), which refuses by name what it
        // does not spell; under any other data model the element is not
        // lowered and stays refused here.
        // ... and so is a text template a `sce-static` document renders into a
        // string variable (`<sce:render>`, docs/adr/0087), and each statement
        // of a test component (docs/SCE_TEST_PROFILE.md §12.3: a verdict and a
        // timer's start and stop), which `PythonTarget::test_statement` spells
        // as a call on the component's context.
        const STATIC_ACTIONS: &[&str] = &[
            "sce_append",
            "sce_clear",
            "sce_lift",
            "sce_render",
            "sce_dynamic_error",
            "sce_setverdict",
            "sce_start_timer",
            "sce_stop_timer",
        ];
        for action in actions {
            let static_lowered =
                static_model && STATIC_ACTIONS.contains(&action.action_type.as_str());
            if !static_lowered && !SUPPORTED_ACTIONS.contains(&action.action_type.as_str()) {
                return Err(GenerateError::InvalidConfig(format!(
                    "Python codegen does not yet support <{}> in {}; deferred to Atomic γ",
                    action.action_type, context
                )));
            }
            if action.action_type == "send" {
                // Accepted `<send>` target forms: the simple in-machine
                // form (empty target) with dynamic exprs + payload +
                // idlocation; `target="#_parent"` (child-to-parent) and
                // `target="#_<invoke_id>"` (parent-to-child via
                // `Invoke.forward_event`); a session named by its id,
                // `target="#_scxml_<id>"`, or by the location it publishes,
                // `target="sce://scxml/<id>"` (docs/adr/0214, the amendment
                // of 2026-12-09), which the template reads as the same value
                // a `targetexpr` computes and hands to
                // `engine.send_to_target`: it reaches this session, its
                // parent or a running child, and any other id, an empty one
                // or one that decodes to no text included, raises
                // error.communication at the send (§scxml-6.2.4);
                // `target="!…"` (the SCXML
                // test-suite's deliberate-invalid sentinel — W3C 6.2:
                // dispatch failure raises `error.execution`); and
                // absolute http:// / https:// targets +
                // `targetexpr` (runtime URL resolution) +
                // `send_type="BasicHTTPEventProcessor"` (W3C C.2). All
                // three lower through `engine.perform_http_send`.
                //
                // A host-served send is outside this list: §scxml-6.2.4
                // leaves a target's meaning to the processor that serves
                // the send, and the generated code hands it to that
                // processor uninterpreted — a Mesh send's `#peer` among
                // them (`host_processor_analyzer::lower_mesh`).
                if !action.send_type_host_served
                    && !action.target.is_empty()
                    && !action.target.starts_with("#_")
                    && !action
                        .target
                        .starts_with(crate::host_processor_analyzer::SESSION_LOCATION_PREFIX)
                    && !action.target.starts_with('!')
                    && !action.target.starts_with("http://")
                    && !action.target.starts_with("https://")
                {
                    return Err(GenerateError::InvalidConfig(format!(
                        "Python codegen `<send target=\"{}\">` in {} is not a supported \
                         transport (expected `#_internal`, `#_parent`, `#_scxml_<session>`, \
                         `#_<invoke>`, `sce://scxml/<session>`, `!sentinel`, or \
                         `http(s)://...`)",
                        action.target, context
                    )));
                }
                // `targetexpr` resolves at action time to one of the
                // supported transport schemas; the codegen emits a runtime
                // dispatch table covering `#_internal` / `#_parent` /
                // `#_scxml_<session>` / `sce://scxml/<session>` /
                // `#_<invoke>` / `!sentinel` / `http(s)://...` (W3C C.1).
                // Empty / undefined resolutions raise `error.communication`.
                // The codegen accepts `<send eventexpr>`,
                // `<send delayexpr>`, `<send idlocation>`, and
                // `<param>` / `<content>` / namelist payload
                // marshalling — those rejects are intentionally absent.
                //
                // HTTP-targeted sends (`target="http(s)://…"` or
                // `type=BasicHTTPEventProcessor`) carry the event name
                // in the form payload (`_scxmleventname` param) or
                // default to `HTTP.POST` (W3C C.2). The `event` /
                // `eventexpr` attribute is therefore optional for the
                // HTTP transport; the reject applies only to
                // SCXML-internal/external dispatches that need a
                // static or computed event identifier.
                let is_http_send = action.target.starts_with("http://")
                    || action.target.starts_with("https://")
                    || action.send_type == "http://www.w3.org/TR/scxml/#BasicHTTPEventProcessor";
                if action.event.is_empty() && action.eventexpr.is_empty() && !is_http_send {
                    return Err(GenerateError::InvalidConfig(format!(
                        "Python codegen `<send>` in {} requires `event` or `eventexpr`",
                        context
                    )));
                }
            }
            // Walk into <if>/<foreach> bodies so a nested unsupported
            // action (e.g. <send> inside an <if>) is rejected at the
            // same fail-loud surface as a top-level <send>. Which bodies
            // those are is `Action::nested_blocks`, which already lists
            // both shapes, so no `action_type` test is needed here.
            for block in action.nested_blocks() {
                check_actions(block.actions, context, static_model)?;
            }
        }
        Ok(())
    }
    let static_model = model.datamodel == crate::model::Datamodel::SceStatic;
    // Every block of content, the `<initial>`'s and each `<history>`'s
    // default transition's included.
    for block in model.content_blocks() {
        let state_id = block.state;
        let context = match block.site {
            crate::model::ContentSite::Entry(_) => format!("onentry of `{state_id}`"),
            crate::model::ContentSite::Exit(_) => format!("onexit of `{state_id}`"),
            crate::model::ContentSite::Initial => format!("initial transition of `{state_id}`"),
            crate::model::ContentSite::HistoryDefault(history) => {
                format!("default transition of history `{history}` of `{state_id}`")
            }
            crate::model::ContentSite::Transition(_) => format!("transition from `{state_id}`"),
        };
        check_actions(block.actions(), &context, static_model)?;
    }
    Ok(())
}

fn render_python(env: &mut Environment, model: &SCXMLModel) -> Result<String, GenerateError> {
    let machine_name = filters::to_pascal_case(model.name.clone());

    // EventSchema native lowering — the Python typed
    // `_event.data` payload channel: module-level payload dataclasses, the
    // `_pending_<event>_payload` __init__ fields + `set_current_event` lift that
    // carries the dequeued event's typed payload, the per-event `raise_<event>`
    // inject seams, and the per-transition native guard (`self._pending_<event>
    // _payload is not None and (…)`). The per-machine defs ride in the render
    // context; the per-transition guards ride home on the transition's
    // `native_guard` via a single-language clone (same SSOT selection
    // as every backend).
    let mut model_lowered = model.clone();
    // Stamp each transition with the
    // symbol identity the sourcemap keys off, before any analysis pass
    // clones or serialises the transitions.
    symbol_mangling::stamp_symbol_attribution(&mut model_lowered);
    // §scxml-G-7: lower `<sce:action>` Custom Action Elements to native host
    // dispatch (engine-free) — same call every backend makes.
    let native =
        crate::forge::native_action::render(&mut model_lowered, &machine_name, Language::Python);
    // A Python machine that declares `<sce:action>`s takes its host where its
    // policy is constructed (`<Machine>Policy(actions)`,
    // `python/state_machine.py.jinja2`).
    refuse_a_test_component_host(
        model,
        native.any,
        "a parameter of the Python policy's constructor",
    )?;
    // SCE Accepted Subset §2.15: a `sce-static` document's every expression
    // lowered to Python — its variables as attributes of the policy — before
    // the payload channel is built, as every backend that lowers one does.
    let static_lowering =
        crate::forge::static_lowering::lower_python(&mut model_lowered, &machine_name)?;
    // docs/SCE_TEST_PROFILE.md §11.5: what each module parameter of a test
    // component starts at before the component reads the suite's value into it.
    let module_parameter_starts =
        crate::forge::generator::python_module_parameter_starts(&static_lowering)?;
    let payload_events: std::collections::BTreeSet<String> = native
        .payload_events
        .iter()
        .chain(static_lowering.payload_events.iter())
        .cloned()
        .collect();
    let payload = crate::forge::generator::build_python_event_payload(
        model,
        &payload_events,
        &static_lowering.enums,
    );
    // Under `sce-static` the static lowering wrote every guard; the typed
    // guards lowered here would be a second writer of the same slot.
    if model.datamodel != crate::model::Datamodel::SceStatic {
        crate::forge::generator::apply_native_guard_writes(
            &mut model_lowered,
            &payload.guard_writes,
        );
    }
    let static_published: Vec<&crate::forge::static_lowering::StaticField> = static_lowering
        .fields
        .iter()
        .filter(|f| f.published)
        .collect();
    // SCE Accepted Subset §2.12: the typed host-run invoke interface and what
    // the start site holds each request field to; both empty without one.
    let host_invoker_interface = crate::forge::host_invoker_interface::render_python(model);
    let host_invoke_request_checks =
        crate::forge::host_invoker_interface::python_request_checks(model);
    model_lowered.into_artifact_coordinates();
    let model = &model_lowered;

    let tmpl = env
        .get_template("state_machine.py.jinja2")
        .map_err(|e| GenerateError::TemplateLoad(format!("Template load error: {e}")))?;
    let ctx = minijinja::context! {
        model => minijinja::Value::from_serialize(model),
        machine_name => machine_name,
        license_config => minijinja::Value::from_serialize(license_config()),
        event_payload_active => payload.active,
        event_payload_defs => &payload.defs,
        event_payload_init => &payload.init,
        event_payload_populate => &payload.populate,
        event_payload_inject => &payload.inject,
        host_invoker_interface => &host_invoker_interface,
        host_invoke_request_checks => &host_invoke_request_checks,
        answer_schemas => answer_schemas_context(model, Language::Python),
        has_native_actions => native.any,
        has_native_duties => native.has_duty,
        accepts_simulated_host => native.has_duty || model.any_child_states_duties(),
        native_actions_defs => &native.interface_def,
        native_actions_interface => &native.interface_name,
        // docs/adr/0156, D17: the host a machine whose trace port is set calls
        // in place of its own, which tells each act to the step that makes it,
        // and the events whose data its run trace says.
        native_actions_trace_calls => &native.trace_calls_def,
        trace_data_events => crate::forge::held_kinds::events_with_data(model),
        static_fields => minijinja::Value::from_serialize(&static_lowering.fields),
        static_published => minijinja::Value::from_serialize(&static_published),
        static_type_defs => static_lowering.type_defs.join("\n\n"),
        static_adapter_defs => static_lowering.adapter_defs.join("\n\n"),
        static_imports => &static_lowering.imports,
        static_format2_shape => format2_keys(&static_lowering),
        static_saved_shape => &static_lowering.saved_shape,
        // docs/adr/0172, D2 and D3: what the policy samples as each turn opens.
        turn_sample => minijinja::Value::from_serialize(&static_lowering.turn_sample),
        // A `<log>` that writes a value shows it through `_sce_log_name`, which
        // the module declares wherever one does, a machine with no variable
        // among them.
        static_logs_a_value => static_lowering.logs_a_value,
        module_parameter_starts => &module_parameter_starts,
        // docs/SCE_TEST_PROFILE.md §12.3: the doors a test component's machine
        // reaches its runtime through, which the component the runtime drives
        // registers and delivers the snapshot by, and the runtime's module,
        // under the one name the lowering calls it by.
        test_port_processor => crate::test_component::TEST_PORT_PROCESSOR,
        test_component_invoke_type => crate::test_component::TEST_COMPONENT_INVOKE_TYPE,
        snapshot_event => crate::test_component::SNAPSHOT_EVENT,
        test_runtime => crate::forge::static_lowering::PYTHON_TEST_RUNTIME,
        test_runtime_path => crate::std_imports::PYTHON_TEST_RUNTIME_PATH,
    };
    tmpl.render(ctx).map_err(render_error)
}

// ── Go generator ────────────────────────────────────────────────

fn render_go(
    env: &mut Environment,
    model: &SCXMLModel,
    go_module_prefix: Option<&str>,
) -> Result<String, GenerateError> {
    let machine_name = filters::to_pascal_case(model.name.clone());

    // EventSchema MCU native lowering — the Go typed
    // `_event.data` payload channel: a tag enum + per-event payload structs,
    // the policy fields / populate type-switch that lift the dequeued event's
    // typed payload, the per-event `<Machine>Raise<Event>` inject seams, and
    // the per-transition native guard (`p.pendingPayloadTag == … && (…)`). The
    // per-machine defs ride in the render context; the per-transition guards
    // ride home on the transition's `native_guard` via a
    // single-language clone (same SSOT guard selection as every backend).
    let mut model_lowered = model.clone();
    // Stamp each transition with the
    // symbol identity the sourcemap keys off, before any analysis pass
    // clones or serialises the transitions.
    symbol_mangling::stamp_symbol_attribution(&mut model_lowered);
    // §scxml-G-7: lower `<sce:action>` Custom Action Elements to native host
    // dispatch (engine-free). Same call as every other backend makes — the
    // rendered call site lands on each action, the interface and the
    // payload-event union come back. Empty everywhere when the document has no
    // native actions, so the emitted code is byte-identical to the
    // pre-feature baseline.
    let native =
        crate::forge::native_action::render(&mut model_lowered, &machine_name, Language::Go);
    // A Go machine that declares `<sce:action>`s takes its host where its policy
    // is constructed (`New<Machine>Policy(actions)`, `go/state_machine.go.jinja2`).
    refuse_a_test_component_host(
        model,
        native.any,
        "a parameter of the Go policy's constructor",
    )?;
    // SCE Accepted Subset §2.15: a `sce-static` document's every expression
    // lowered to Go — its variables as fields of the policy — before the
    // payload channel is built, as every backend that lowers one does.
    let static_lowering = crate::forge::static_lowering::lower_go(
        &mut model_lowered,
        &machine_name,
        go_module_prefix,
    )?;
    // docs/SCE_TEST_PROFILE.md §11.5: what each module parameter of a test
    // component starts at before the component reads the suite's value into it.
    let module_parameter_starts =
        crate::forge::generator::go_module_parameter_starts(&static_lowering)?;
    let payload_events: std::collections::BTreeSet<String> = native
        .payload_events
        .iter()
        .chain(static_lowering.payload_events.iter())
        .cloned()
        .collect();
    let payload = crate::forge::generator::build_go_event_payload(
        model,
        &payload_events,
        &static_lowering.enums,
    );
    // Under `sce-static` the static lowering wrote every guard; the typed
    // guards lowered here would be a second writer of the same slot.
    if model.datamodel != crate::model::Datamodel::SceStatic {
        crate::forge::generator::apply_native_guard_writes(
            &mut model_lowered,
            &payload.guard_writes,
        );
    }
    let static_published: Vec<&crate::forge::static_lowering::StaticField> = static_lowering
        .fields
        .iter()
        .filter(|f| f.published)
        .collect();
    // SCE Accepted Subset §2.12: the typed host-run invoke interface and what
    // the start site holds each request field to; both empty without one.
    let host_invoker_interface =
        crate::forge::host_invoker_interface::render_go(model, &machine_name);
    let host_invoke_request_checks = crate::forge::host_invoker_interface::go_request_checks(model);
    model_lowered.into_artifact_coordinates();
    let model = &model_lowered;

    let tmpl = env
        .get_template("state_machine.go.jinja2")
        .map_err(|e| GenerateError::TemplateLoad(format!("Template load error: {e}")))?;
    let render_with = |static_imports: &[String]| {
        let ctx = minijinja::context! {
            model => minijinja::Value::from_serialize(model),
            machine_name => &machine_name,
            license_config => minijinja::Value::from_serialize(license_config()),
            event_payload_defs => &payload.defs,
            event_payload_active => payload.active,
            event_payload_policy_fields => &payload.policy_fields,
            event_payload_populate => &payload.populate,
            event_payload_lift => &payload.lift,
            event_payload_clear => &payload.clear,
            host_invoker_interface => &host_invoker_interface,
            host_invoke_request_checks => &host_invoke_request_checks,
            answer_schemas => answer_schemas_context(model, Language::Go),
            has_native_actions => native.any,
            has_native_duties => native.has_duty,
            accepts_simulated_host => native.has_duty || model.any_child_states_duties(),
            native_actions_defs => &native.interface_def,
            native_actions_interface => &native.interface_name,
            // docs/adr/0156, D17: the host a machine whose trace port is on
            // calls in place of its own, which tells each act to the step that
            // makes it, and the events whose data its run trace says.
            native_actions_trace_calls => &native.trace_calls_def,
            trace_data_events => crate::forge::held_kinds::events_with_data(model),
            static_fields => minijinja::Value::from_serialize(&static_lowering.fields),
            static_published => minijinja::Value::from_serialize(&static_published),
            static_type_defs => static_lowering.type_defs.join("\n\n"),
        static_adapter_defs => static_lowering.adapter_defs.join("\n\n"),
            static_imports => static_imports,
            static_format2_shape => format2_keys(&static_lowering),
            static_saved_shape => &static_lowering.saved_shape,
            // docs/adr/0172, D2 and D3: what the policy samples as each turn opens.
            turn_sample => minijinja::Value::from_serialize(&static_lowering.turn_sample),
            module_parameter_starts => &module_parameter_starts,
            // docs/SCE_TEST_PROFILE.md §12.3: the doors a test component's
            // machine reaches its runtime through, which the component the
            // runtime drives registers and delivers the snapshot by, and the
            // runtime's package, under the one name the lowering calls it by.
            test_port_processor => crate::test_component::TEST_PORT_PROCESSOR,
            test_component_invoke_type => crate::test_component::TEST_COMPONENT_INVOKE_TYPE,
            snapshot_event => crate::test_component::SNAPSHOT_EVENT,
            test_runtime => crate::forge::static_lowering::GO_TEST_RUNTIME,
            test_runtime_path => crate::std_imports::GO_TEST_RUNTIME_PATH,
        };
        tmpl.render(ctx).map_err(render_error)
    };
    // A typed host-run result whose field may be absent holds it in the forge
    // runtime's `optional.Of[T]` (docs/adr/0055), in a machine of any data model:
    // the lowering of a `sce-static` machine lists the package where it holds an
    // optional value, and the interface of any other is read for the name.
    let mut base_imports = static_lowering.imports.clone();
    let optional_import = format!("\t\"{}\"", crate::std_imports::GO_FORGE_OPTIONAL_PATH);
    if crate::std_imports::go_uses_optional(&host_invoker_interface)
        && !base_imports.contains(&optional_import)
    {
        base_imports.push(optional_import);
    }
    let first = render_with(&base_imports)?;
    // A Go file that names a package it does not import does not compile, and
    // what a `sce-static` machine names is a fact about the text its lowering
    // wrote — `strconv.FormatUint` for a string joined to a number — which no
    // template can know before it exists: the machine is rendered, the standard
    // packages its own text reaches for and does not import are read from it, and
    // it is rendered again with them listed.
    let unimported = crate::std_imports::go_unimported_in(&first);
    // The converse holds too: a package the lowering imported for a call is
    // refused when the text no longer names it, which is the case when the only
    // call stood after an element that always ends its block — the templates
    // emit nothing there.
    let named = crate::std_imports::go_imports_named_in(&first, &base_imports);
    if unimported.is_empty() && named.len() == base_imports.len() {
        return Ok(first);
    }
    let mut imports = named;
    imports.extend(unimported.iter().map(|package| format!("\t\"{package}\"")));
    render_with(&imports)
}

// ── Template loading helpers ─────────────────────────────────────

/// Register one template with `env`, encoding every value it writes into a
/// comment.
///
/// The one door into a template environment, so that no template reaches
/// minijinja without [`crate::comment_text::encode_template_comments`] having
/// read it: a value a template renders inside a comment of the language it
/// emits is routed through `comment_text`, and an author's `*/` or line break
/// cannot leave that comment. `backend` is the backend this environment
/// renders for; it decides the syntax of a template whose name carries no
/// language extension ([`Syntax::of_template`]).
///
/// The source text is rewritten once, here, rather than the values being
/// escaped at render time, because where a value lands is a fact about the
/// template's text and not about the value — the same fact for every render.
///
/// Fails when the template writes a value into a raw string literal whose
/// closing sequence ordinary text carries (`r#"…"#`, `R"d(…)d"`, `"""…"""`).
/// That is a defect in the template rather than in any document, so it is
/// reported here, once, against the template that holds it — see
/// [`crate::literal_text`] for why a guard would be the wrong answer there.
pub fn register_template(
    env: &mut Environment<'_>,
    name: String,
    content: &str,
    backend: Language,
) -> Result<(), minijinja::Error> {
    let syntax = Syntax::of_template(&name, backend);
    register_template_in(env, name, content, syntax)
}

/// [`register_template`] for a template whose syntax is known without a
/// backend: one that writes a language no backend emits, as the TTCN-3
/// export's do ([`Syntax::Ttcn3`], docs/SCE_TEST_PROFILE.md §9.5). The same
/// door, so the same rewrite reads it.
pub fn register_template_in(
    env: &mut Environment<'_>,
    name: String,
    content: &str,
    syntax: Syntax,
) -> Result<(), minijinja::Error> {
    install_rewrite_filters(env, syntax);
    let encoded = rewritten_template(&name, content, syntax)?;
    env.add_template_owned(name, encoded.to_string())
}

/// The filters [`rewritten_template`] writes calls to, for a template of
/// `syntax`.
///
/// The rewrite writes the filter, so the door that writes it registers it.
/// Every environment that renders a template has come through here, which
/// `new_env` alone could not promise: mesh builds its own environment, and
/// there the rewritten header would have failed to render with an unknown
/// filter.
fn install_rewrite_filters(env: &mut Environment<'_>, syntax: Syntax) {
    env.add_filter(crate::comment_text::FILTER, crate::comment_text::filter);
    env.add_filter(
        crate::comment_text::DIRECTIVE_GUARD,
        crate::comment_text::directive_guard,
    );
    // Same door, second class of place. A value landing in a COMMENT is
    // encoded for the comment; a value landing in a STRING LITERAL is escaped
    // for the literal, or guarded where the literal is raw and admits no
    // escape. The two never overlap — a character is in one class or the
    // other — so the passes compose and order does not matter.
    crate::filters::register_literal_escaper(env, syntax);
    env.add_filter(crate::literal_text::GUARD, crate::literal_text::guard);
}

/// Every rewritten template text this process has produced, by the syntax
/// it was rewritten for and then by the text it was rewritten from.
type RewrittenTemplates = HashMap<Syntax, HashMap<String, Arc<str>>>;

/// A template's text as [`register_template`] hands it to minijinja: every
/// value written into a comment encoded for the comment, every value written
/// into a string literal escaped or guarded for it.
///
/// Computed once per process for each text and syntax. The rewrite is a
/// function of those two alone — the property [`register_template`]'s own
/// paragraph rests on — and it is the costly part of loading a template, which
/// reads every character of it. `generate-w3c` builds a
/// fresh environment for each of its 202 documents, and `forge_conformance`
/// one for each of its compiles, so recomputing it paid that cost once per
/// document for text that had not changed. Measured 2026-09-24 with a debug
/// `sce-codegen` on one tree: `generate-w3c -l rust` took 800s before this
/// and [`load_templates`] reading on demand, and 35s after, writing the same
/// bytes.
fn rewritten_template(
    name: &str,
    content: &str,
    syntax: Syntax,
) -> Result<Arc<str>, minijinja::Error> {
    static REWRITTEN: OnceLock<Mutex<RewrittenTemplates>> = OnceLock::new();
    let memo = REWRITTEN.get_or_init(Default::default);
    let known = memo
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&syntax)
        .and_then(|texts| texts.get(content))
        .cloned();
    if let Some(text) = known {
        return Ok(text);
    }

    let encoded = crate::literal_text::encode_template(content, syntax).map_err(|sites| {
        minijinja::Error::new(
            minijinja::ErrorKind::InvalidOperation,
            format!(
                "{name} writes a value into a raw string literal:\n  {}",
                sites
                    .iter()
                    .map(|s| s.to_string())
                    .collect::<Vec<_>>()
                    .join("\n  ")
            ),
        )
    })?;
    let text: Arc<str> = Arc::from(encoded.as_ref());
    memo.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .entry(syntax)
        .or_default()
        .insert(content.to_owned(), Arc::clone(&text));
    Ok(text)
}

/// Load templates from pre-loaded string pairs (WASM-compatible).
fn load_template_strings(
    env: &mut Environment<'_>,
    templates: &[(&str, &str)],
    backend: Language,
) -> Result<(), GenerateError> {
    for (name, content) in templates {
        register_template(env, name.to_string(), content, backend).map_err(|e| {
            GenerateError::TemplateLoad(format!("Template parse error in {name}: {e}"))
        })?;
    }
    Ok(())
}

/// Make every .jinja2 template under a directory loadable by `env`.
///
/// SCE Protocol-Synthesis RFC §synth-5-O (generated-source traceability) — the
/// scope also holds the workspace-shared `_macros/` directory (one level up
/// from the per-backend template root) so cross-backend shared macros like
/// `_macros/sce_map_marker.jinja2` are visible to every language
/// that calls `find_template_dir_for`. Cpp / C11 already pass the
/// template root (their `subdir = ""`); Rust / Kotlin / Go / Python
/// pass a per-language subdir, so without the shared-macro scope
/// they would lose access to the cross-backend macro family. The
/// shared scope is simply absent when `_macros/` is (vendored
/// builds without the macro tree).
///
/// A template is read when a render first names it — by `get_template` or by
/// another template's `import` / `include` — and not before, so a backend pays
/// for the templates it renders rather than for everything its scope can see.
/// That difference is most of a C++ or C11 run: both scope to the tree root,
/// so reading everything up front put all 288 templates of every backend,
/// forge and mesh through [`register_template`]'s rewrite for a render that
/// uses a few dozen — measured 2026-09-24 on a one-state document with a debug
/// `sce-codegen`, 19.6s for C++ and 15.9s for C11 against 1.5s for Go. Read on
/// demand, the same document takes 2.7s for C++ and 3.8s for C11.
///
/// The scope is [`template_scope`], the list the depfile writer reports, so
/// what a depfile names and what a render can read are one list. It is read
/// from the tree this run reads ([`crate::run_time_files`]): the directory on
/// disk, or the copy compiled into the binary, addressed by the same path.
///
/// `backend` is the backend the environment renders for. Every template goes
/// through the rewrite [`register_template`] applies, which needs it to read a
/// template whose name carries no language extension.
pub fn load_templates(
    env: &mut Environment<'_>,
    dir: &Path,
    backend: Language,
) -> Result<(), GenerateError> {
    let mut scope: HashMap<String, TemplateFile> = HashMap::new();
    for (name, file) in template_scope(dir)? {
        if let Some(earlier) = scope.insert(name.clone(), file.clone()) {
            // Reading everything up front let the later file win in silence;
            // which one a render reads must not depend on walk order.
            return Err(GenerateError::TemplateLoad(format!(
                "two templates answer to {name}: {earlier} and {file}"
            )));
        }
    }
    // The loader runs inside a render and cannot reach the environment, so
    // every filter a rewritten template may call is installed now — the same
    // set reading everything up front installed.
    let syntaxes: BTreeSet<Syntax> = scope
        .keys()
        .map(|name| Syntax::of_template(name, backend))
        .collect();
    for syntax in syntaxes {
        install_rewrite_filters(env, syntax);
    }
    env.set_loader(move |name| {
        let Some(file) = scope.get(name) else {
            return Ok(None);
        };
        let content = file.read().map_err(|e| {
            minijinja::Error::new(
                minijinja::ErrorKind::InvalidOperation,
                format!("Cannot read template {file}: {e}"),
            )
        })?;
        let text = rewritten_template(name, &content, Syntax::of_template(name, backend))?;
        Ok(Some(text.to_string()))
    });
    Ok(())
}

/// Every template [`load_templates`] can read for `dir`, by the name it
/// registers: the loader's scope itself. A run that reads the tree on disk
/// reads [`loader_template_files`]; a run that reads the copies compiled in
/// reads [`crate::template_registry::scope_of`] the directory `dir` names
/// under the tree's root, the same scope over the same names.
pub fn template_scope(dir: &Path) -> Result<Vec<(String, TemplateFile)>, GenerateError> {
    let compiled_in = crate::run_time_files::RunTimeFiles::of_this_run()
        .map_err(|e| GenerateError::TemplateLoad(e.to_string()))
        .and_then(|run_time| {
            crate::run_time_files::compiled_in_name(run_time, dir)
                .map_err(GenerateError::TemplateLoad)
        })?;
    if let Some(subdir) = compiled_in {
        if !crate::run_time_files::is_template_directory(dir) {
            return Err(GenerateError::TemplateLoad(format!(
                "Template directory not found in the templates compiled into this generator: {}",
                dir.display()
            )));
        }
        return Ok(crate::template_registry::scope_of(&subdir)
            .into_iter()
            .map(|(name, text)| (name.to_string(), TemplateFile::CompiledIn(text)))
            .collect());
    }
    if !dir.exists() {
        return Err(GenerateError::TemplateLoad(format!(
            "Template directory not found: {}",
            dir.display()
        )));
    }
    Ok(loader_template_files(dir)
        .into_iter()
        .map(|(name, path)| (name, TemplateFile::Disk(path)))
        .collect())
}

/// Where the workspace-shared `_macros/` tree sits relative to `dir`, as
/// `(base_dir, macro_dir)`.
///
/// `_macros/` lives at `<workspace>/tools/codegen/templates/_macros/`.
/// For per-backend roots like `rust/` that is one level up; for per-kind
/// forge roots like `forge/rust/`, two. The parent chain is walked until
/// it appears, so adding a third-level template tree later does not
/// regress the inheritance. `None` when the tree is absent (vendored
/// builds without the macro family).
fn shared_macro_dir(dir: &Path) -> Option<(PathBuf, PathBuf)> {
    let mut current = dir;
    while let Some(parent) = current.parent() {
        let shared_macros = parent.join("_macros");
        if shared_macros.is_dir() && shared_macros != dir.join("_macros") {
            return Some((parent.to_path_buf(), shared_macros));
        }
        current = parent;
    }
    None
}

/// Every template file [`load_templates`] can read for `dir`, as
/// `(registered name, path on disk)` — the loader's scope itself, not a
/// description of it.
///
/// Exists so a depfile can state what the render could read without
/// re-deriving the loader's scope. Deriving it separately is not a
/// stylistic difference: the depfile writer used to walk `dir` alone,
/// which silently dropped the shared `_macros/` family for every
/// backend whose scope is a subdirectory (rust / kotlin / go / python).
/// Editing `_macros/sce_map_marker.jinja2` therefore left their output
/// stale while the build reported success.
///
/// The name is the one [`load_templates`] answers to — root-relative,
/// `/`-separated, and the spelling a template's own `{% import %}` uses.
/// A directory the walk cannot read contributes nothing, so a render that
/// needs a template under it fails naming that template. It is returned rather than left
/// for the caller to reconstruct because reconstruction is what broke:
/// the depfile writer matched `Language::foreign_template_prefixes`,
/// which are relative by definition, against each template's *absolute*
/// path. Under a checkout whose prefix contains a backend's directory
/// name (`/home/go/…`, `/srv/c/…`) every template matched as foreign and
/// the depfile came out empty, on all six backends and both pipelines.
///
/// Order is deterministic, so a depfile does not churn between runs.
pub fn loader_template_files(dir: &Path) -> Vec<(String, PathBuf)> {
    fn collect(base: &Path, current: &Path, out: &mut Vec<(String, PathBuf)>) {
        let Ok(entries) = std::fs::read_dir(current) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect(base, &path, out);
            } else if path.extension().and_then(|e| e.to_str()) == Some("jinja2") {
                let Ok(rel) = path.strip_prefix(base) else {
                    continue;
                };
                out.push((rel.to_string_lossy().replace('\\', "/"), path));
            }
        }
    }

    let mut found = Vec::new();
    if dir.exists() {
        collect(dir, dir, &mut found);
        if let Some((macro_base, macro_dir)) = shared_macro_dir(dir) {
            // Named from the parent, so entries read `_macros/…` exactly
            // as `load_templates` registers them and as the importing
            // templates spell them.
            collect(&macro_base, &macro_dir, &mut found);
        }
    }
    found.sort();
    found.dedup();
    found
}

// ── C++ post-processing ────────────────────────────────────────
//
// Responsibility: structural corrections that templates cannot express
// (dedent, include sort, blank-line collapse, orphaned-line re-indent).
//
// Style-level formatting (pointer alignment, line wrapping, macro alignment,
// brace insertion) is delegated to clang-format, which the `sce-codegen`
// binary runs by default with its major pinned (`formatter::CLANG_FORMAT_MAJOR`,
// docs/SCE_CODEGEN_DETERMINISM.md §9); the library's own output stops here.
// This keeps a clean separation: codegen → structure → style.

/// Post-process generated C++ header (.h) to match clang-format style.
fn postprocess_cpp_header(code: &str) -> String {
    let lines: Vec<&str> = code.lines().collect();
    let mut out = Vec::with_capacity(lines.len());

    // Sort include blocks and fix preprocessor indentation.
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];

        // Sort contiguous #include blocks alphabetically.
        if line.trim_start().starts_with("#include") {
            let mut include_block = vec![line.to_string()];
            i += 1;
            while i < lines.len() && lines[i].trim_start().starts_with("#include") {
                include_block.push(lines[i].to_string());
                i += 1;
            }
            include_block.sort();
            for inc in include_block {
                out.push(inc);
            }
            continue;
        }

        // Strip indent inside #ifndef preprocessor guards.
        if line.starts_with("    #define ") || line.starts_with("    #define\t") {
            out.push(line.trim_start().to_string());
            i += 1;
            continue;
        }
        if line == "    // Debug logging disabled in release builds" {
            out.push(line.trim_start().to_string());
            i += 1;
            continue;
        }

        // Namespace closing: `} //` → `}  //`
        if line.starts_with("} // namespace") {
            out.push(line.replacen("} // ", "}  // ", 1));
            i += 1;
            continue;
        }

        out.push(line.to_string());
        i += 1;
    }

    // Collapse consecutive blank lines, remove trailing blanks.
    collapse_blank_lines(&out)
}

/// Collapse consecutive blank lines to single blank line, trim trailing.
fn collapse_blank_lines(lines: &[String]) -> String {
    let mut result = String::new();
    let mut prev_blank = false;
    for line in lines {
        let is_blank = line.trim().is_empty();
        if is_blank && prev_blank {
            continue;
        }
        prev_blank = is_blank;
        result.push_str(line);
        result.push('\n');
    }
    let trimmed = result.trim_end();
    if trimmed.is_empty() {
        return String::new();
    }
    format!("{trimmed}\n")
}

/// Post-process the policy's methods (`state_machine_inl.jinja2`) for the class
/// body of the machine's header, where they are written (docs/adr/0236, D1: a
/// file is never included into a class body).
///
/// The template writes them at the class body's 4-space indent. Additionally,
/// action templates (raise, script, etc.) emit code at column 0 regardless of
/// their nesting context (Jinja2 limitation).
///
/// This function:
/// 1. Strips the 4-space base indent from all lines (the template's class-level indent).
/// 2. Re-indents orphaned lines (lines at 0 indent inside a nested block) by
///    tracking brace depth — a lightweight structural re-indenter.
/// 3. Gives every line the class body's indent back, but a preprocessor
///    directive at the class body's own level, which stays at column 0.
/// 4. Collapses consecutive blank lines to one.
fn postprocess_cpp_policy_methods(code: &str) -> String {
    // The template uses 4-space indent for all class-level code.
    const BASE_INDENT_STR: &str = "    ";

    let mut lines: Vec<String> = Vec::new();
    let mut brace_depth: i32 = 0;

    for raw_line in code.lines() {
        let is_blank = raw_line.trim().is_empty();
        if is_blank {
            lines.push(String::new());
            continue;
        }

        // Strip the base indent from lines that have it.
        //
        // `strip_prefix` on the literal indent, not `raw_line[..BASE_INDENT]`:
        // `len()` and range indexing are BYTE-based, so a line whose first
        // non-space character is multi-byte (`// §scxml-6.4.1 …` puts `§` at
        // bytes 3..5) made the slice land inside a char and panic. Comment text
        // is author-controlled and now carries `§` citations, so any
        // fixed-width byte slice here is a latent crash; prefix-stripping is
        // both panic-free and exactly the intended operation.
        let line = match raw_line.strip_prefix(BASE_INDENT_STR) {
            Some(rest) => rest.to_string(),
            // Fewer leading spaces than the base indent (e.g. orphaned action
            // code at col 0). Re-indented below from brace depth.
            None => raw_line.to_string(),
        };

        let trimmed = line.trim().to_string();
        if trimmed.is_empty() {
            lines.push(String::new());
            continue;
        }

        // Count braces to track nesting depth, excluding braces in string
        // literals and comments.
        let opens: i32 = count_braces(&trimmed, '{');
        let closes: i32 = count_braces(&trimmed, '}');

        // A line starting with '}' reduces depth BEFORE indentation.
        let effective_depth = if trimmed.starts_with('}') {
            (brace_depth - closes + opens).max(0)
        } else {
            brace_depth
        };

        // The line's own indent (after base stripping).
        let line_indent = line.len() - trimmed.len();

        // If this line is at 0 indent but should be deeper (orphaned action code),
        // re-indent it to match the current brace depth.
        let output_line = if line_indent == 0 && effective_depth > 0 {
            let indent_str: String = " ".repeat(effective_depth as usize * 4);
            format!("{indent_str}{trimmed}")
        } else {
            line
        };

        lines.push(if output_line.starts_with('#') {
            output_line
        } else {
            format!("{BASE_INDENT_STR}{output_line}")
        });

        // Update brace depth for the NEXT line.
        if trimmed.starts_with('}') {
            brace_depth = (brace_depth - closes + opens).max(0);
        } else {
            brace_depth = (brace_depth + opens - closes).max(0);
        }
    }

    collapse_blank_lines(&lines)
}

/// Count occurrences of a brace character, skipping string literals and comments.
fn count_braces(line: &str, brace: char) -> i32 {
    let mut count = 0i32;
    let mut in_string = false;
    let mut in_char = false;
    let mut prev = '\0';
    let bytes = line.as_bytes();

    for (i, &b) in bytes.iter().enumerate() {
        let c = b as char;
        if in_string {
            if c == '"' && prev != '\\' {
                in_string = false;
            }
        } else if in_char {
            if c == '\'' && prev != '\\' {
                in_char = false;
            }
        } else {
            // Check for line comment
            if c == '/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                break; // Rest of line is comment
            }
            if c == '"' {
                in_string = true;
            } else if c == '\'' {
                in_char = true;
            } else if c == brace {
                count += 1;
            }
        }
        prev = c;
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::SCXMLParser;

    /// A value the C or C++ literal door writes stands outside the template's
    /// quotes and is still text in the artifact: the census gives it the role
    /// `"{{ … }}"` has, and only a bare interpolation outside the quotes is
    /// code the backend's compiler reads.
    #[test]
    fn a_value_written_by_the_literal_door_is_text_not_code() {
        let role = |line: &str, needle: &str| classify_expression_site(&[line], 0, needle);
        let door = "{{ action.content | cpp_text_expr }}";
        assert_eq!(
            role(&format!("    hostRequest.content = {door};"), door),
            ExpressionSiteRole::Inert
        );
        assert_eq!(
            role(&format!("    unknownCallee({door});"), door),
            role(
                "    unknownCallee(\"{{ action.content }}\");",
                "{{ action.content }}"
            ),
        );
        assert_eq!(
            role(
                "    unknownCallee({{ action.content }});",
                "{{ action.content }}"
            ),
            ExpressionSiteRole::NativeEmission
        );
        for filter in LITERAL_DOOR_FILTERS {
            assert!(written_by_a_literal_door(&format!(
                "{{{{ x | {filter} }}}}"
            )));
        }
        assert!(!written_by_a_literal_door("{{ x | escape_c }}"));
    }

    /// Prints what the seam still owes, so the migration has a number that
    /// comes from the tree rather than from a document.
    #[test]
    fn report_unmigrated_expression_sites() {
        let sites = Language::Cpp.unmigrated_expression_sites();
        eprintln!("cpp unmigrated expression sites: {}", sites.len());
        for site in &sites {
            eprintln!("  {site}");
        }
        let unknown = Language::Cpp.unclassified_expression_sites();
        eprintln!("cpp unclassified (callee unknown): {}", unknown.len());
        for site in &unknown {
            eprintln!("  ? {site}");
        }
    }

    const STATIC_DOCUMENT: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="sce-static" name="m">
  <datamodel><data id="count" sce:type="uint32" expr="0"/></datamodel>
  <state id="s"/>
</scxml>"#;

    /// A backend not on the list refuses a `sce-static` document by name and by
    /// the backends that do lower it, rather than hand its expressions to a
    /// script engine. Every backend is on the list now, so the refusal is what
    /// the next one to be added stands behind: asked of a shorter list.
    #[test]
    fn a_backend_that_does_not_lower_the_static_model_refuses_it() {
        let model = SCXMLParser::new()
            .parse_string(STATIC_DOCUMENT, "m")
            .expect("parses");
        let refusal = reject_static_datamodel_outside(
            &model,
            Language::C11,
            &[Language::Kotlin, Language::Rust],
        )
        .expect_err("a backend outside the list refuses");
        let text = refusal.to_string();
        assert!(
            text.contains("sce-static") && text.contains("kotlin, rust"),
            "the refusal names the data model and who lowers it: {text}"
        );
        reject_static_datamodel_outside(
            &model,
            Language::Rust,
            &[Language::Kotlin, Language::Rust],
        )
        .expect("a backend on the list lowers it");
    }

    #[test]
    fn trailing_newline_is_added_only_when_missing() {
        // The defect: a C11 header ends at its include guard.
        assert_eq!(
            with_trailing_newline("#endif  /* SCE_GUARD_H */"),
            "#endif  /* SCE_GUARD_H */\n",
        );
        // Already conformant input is returned untouched, so backends
        // whose formatter already guarantees this produce byte-identical
        // output and their committed trees do not churn.
        assert!(matches!(
            with_trailing_newline("int main(void) { return 0; }\n"),
            std::borrow::Cow::Borrowed(_),
        ));
        // A deliberate blank final line is preserved, not collapsed.
        assert_eq!(with_trailing_newline("body\n\n"), "body\n\n");
        // A zero-byte artefact is a valid text file; adding a newline
        // would turn "nothing was emitted" into a one-line file.
        assert_eq!(with_trailing_newline(""), "");
        // Carriage returns are not newlines: a CRLF file already ends
        // with `\n`, a lone `\r` does not.
        assert_eq!(with_trailing_newline("line\r\n"), "line\r\n");
        assert_eq!(with_trailing_newline("line\r"), "line\r\n");
    }

    /// Document with a single `<invoke type="sce:mesh-rpc">` site —
    /// triggers `model.has_mesh_rpc_invoke()` and exercises each
    /// backend's route for it.
    const MESH_RPC_SCXML: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
       datamodel="ecmascript" name="brake" initial="idle">
  <state id="idle">
    <invoke type="sce:mesh-rpc" src="#motor">
      <param name="_mesh_event" expr="'service.request.compute_force'"/>
    </invoke>
  </state>
</scxml>"##;

    /// §scxml-6.4.1: `type` names no processor SCE implements. The spec
    /// defines the case (raise `error.execution`), so the document parses
    /// and carries an [`crate::model::Invoke::Unsupported`].
    const UNSUPPORTED_INVOKE_SCXML: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
       datamodel="null" name="brake" initial="idle">
  <state id="idle">
    <invoke type="urn:sce:test:no-such-processor"/>
    <transition event="error.execution" target="done"/>
  </state>
  <final id="done"/>
</scxml>"##;

    fn parse(content: &str) -> SCXMLModel {
        let mut p = SCXMLParser::new();
        p.parse_string(content, "brake").expect("parse")
    }

    /// docs/adr/0113, D2 and D7: a written `<send target="mesh://<machine>/<instance>">`
    /// is generated for Rust, whose host core routes it, and refused by name on every other
    /// backend, at the element that wrote it; a `#peer` is refused on none. Red if a backend is
    /// added to the ones that route the origin, or the refusal is skipped.
    #[test]
    fn an_instance_origin_is_refused_on_every_backend_but_rust() {
        let written = |target: &str| {
            parse(&format!(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
                     <state id="s"><onentry><send target="{target}" event="pong"/></onentry></state>
                   </scxml>"#
            ))
        };
        let origin = written("mesh://phone/a1");
        let peer = written("#phone");
        // A `sce-static` server that answers an instance at its origin, held to the one route
        // over every instance of `phone`, and a Mesh request to one instance.
        let routed = parse(include_str!(
            "../tests/fixtures/host_processor/statechart_static_answers_an_instance.scxml"
        ));
        let requested = parse(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
                 <state id="s">
                   <invoke id="ask" type="sce:mesh-rpc" src="mesh://phone/a1">
                     <param name="_mesh_event" expr="'service.request.force'"/>
                   </invoke>
                 </state>
               </scxml>"#,
        );
        for &language in Language::ALL {
            let refused = reject_instance_origins_in_unsupported_lang(&origin, language);
            if language == Language::Rust {
                assert!(refused.is_ok(), "{language:?}: {refused:?}");
            } else {
                match refused {
                    Err(GenerateError::UnsupportedFeature { detail, .. }) => {
                        assert!(
                            detail.contains("mesh://phone/a1")
                                && detail.contains(language.canonical_name()),
                            "{language:?}: {detail}"
                        );
                    }
                    other => panic!("{language:?}: expected a refusal, got {other:?}"),
                }
            }
            assert!(
                reject_instance_origins_in_unsupported_lang(&peer, language).is_ok(),
                "{language:?}"
            );
            for (model, said) in [
                (&routed, "mesh://phone/{instance}"),
                (&requested, "src=\"mesh://phone/a1\""),
            ] {
                let refused = reject_instance_origins_in_unsupported_lang(model, language);
                if language == Language::Rust {
                    assert!(refused.is_ok(), "{language:?}: {refused:?}");
                } else {
                    let detail = match &refused {
                        Err(GenerateError::UnsupportedFeature { detail, .. }) => detail.as_str(),
                        other => panic!("{language:?}: expected a refusal, got {other:?}"),
                    };
                    assert!(detail.contains(said), "{language:?}: {detail}");
                }
            }
        }
    }

    /// A parent whose `<finalize>` writes `body`, for an in-line child that
    /// ends at once.
    fn finalizing(body: &str) -> SCXMLModel {
        parse(&format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
                      datamodel="ecmascript" initial="s">
                 <datamodel><data id="seen" expr="0"/></datamodel>
                 <state id="s">
                   <invoke type="scxml" id="kid">
                     <content>
                       <scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
                              datamodel="ecmascript" initial="f"><final id="f"/></scxml>
                     </content>
                     <finalize>{body}</finalize>
                   </invoke>
                   <transition event="back" target="done"/>
                 </state>
                 <final id="done"/>
               </scxml>"#
        ))
    }

    /// A `<raise>` in a `<finalize>` has no statement in the script every
    /// backend runs the body as, so each refuses the document by the element
    /// and its invoke, nested in an `<if>` as it is here. Red if the script
    /// leaves the raise out again and the machine is generated without it.
    #[test]
    fn a_finalize_that_raises_is_refused_on_every_backend() {
        let model = finalizing(r#"<if cond="true"><raise event="back"/></if>"#);
        for &language in Language::ALL {
            match reject_unscripted_finalize(&model, language) {
                Err(GenerateError::UnsupportedFeature { detail, at }) => {
                    assert!(
                        detail.contains("<raise>")
                            && detail.contains("<invoke id=\"kid\">")
                            && detail.contains(language.canonical_name()),
                        "{language:?}: {detail}"
                    );
                    assert!(at.is_some(), "{language:?}: the refusal has a place");
                }
                other => panic!("{language:?}: expected a refusal, got {other:?}"),
            }
        }
    }

    /// A body the script says whole is generated as before (W3C 233's shape).
    /// Red if the refusal is asked of every `<finalize>`.
    #[test]
    fn a_finalize_that_assigns_is_not_refused() {
        let model = finalizing(r#"<assign location="seen" expr="_event.data"/>"#);
        for &language in Language::ALL {
            assert!(
                reject_unscripted_finalize(&model, language).is_ok(),
                "{language:?}"
            );
        }
    }

    /// A child an `<invoke>` computes is started with no `<finalize>`, which
    /// the model used to leave off the invoke without a word. Red if a
    /// `<finalize>` of such an invoke is dropped again.
    #[test]
    fn a_finalize_of_a_computed_child_is_refused_on_every_backend() {
        let model = parse(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
                      datamodel="ecmascript" initial="s">
                 <datamodel><data id="seen" expr="0"/></datamodel>
                 <state id="s">
                   <invoke type="scxml" id="kid" srcexpr="'child.scxml'">
                     <finalize><assign location="seen" expr="1"/></finalize>
                   </invoke>
                 </state>
               </scxml>"#,
        );
        for &language in Language::ALL {
            match reject_unscripted_finalize(&model, language) {
                Err(GenerateError::UnsupportedFeature { detail, .. }) => {
                    assert!(
                        detail.contains("<finalize> of <invoke id=\"kid\">")
                            && detail.contains(language.canonical_name()),
                        "{language:?}: {detail}"
                    );
                }
                other => panic!("{language:?}: expected a refusal, got {other:?}"),
            }
        }
    }

    /// Each backend's entry asks the refusal before it renders, whichever way
    /// its templates are found: the template-string entry of every backend, and
    /// the template-directory one of each backend that refuses before it loads
    /// templates. Red if an entry is left without the refusal.
    #[test]
    fn every_entry_refuses_a_finalize_that_sends() {
        let model = finalizing(r##"<send target="#_kid" event="ack"/>"##);
        let nowhere = Path::new("no-template-directory");
        let entries: [(&str, Option<GenerateError>); 12] = [
            ("rust", generate_with_templates(&model, &[], false).err()),
            ("rust dir", generate(&model, nowhere, false).err()),
            (
                "cpp",
                generate_cpp_with_templates(&model, &[], "fixture").err(),
            ),
            (
                "c11",
                generate_c11_with_templates(&model, &[], "fixture").err(),
            ),
            (
                "kotlin",
                generate_kotlin_with_templates(&model, &[], None).err(),
            ),
            ("kotlin dir", generate_kotlin(&model, nowhere, None).err()),
            ("go", generate_go_with_templates(&model, &[]).err()),
            ("go dir", generate_go(&model, nowhere).err()),
            ("python", generate_python_with_templates(&model, &[]).err()),
            ("python dir", generate_python(&model, nowhere).err()),
            ("swift", generate_swift_with_templates(&model, &[]).err()),
            ("swift dir", generate_swift(&model, nowhere).err()),
        ];
        for (entry, refused) in entries {
            match refused {
                Some(GenerateError::UnsupportedFeature { detail, .. }) => {
                    assert!(detail.contains("<send>"), "{entry}: {detail}");
                }
                other => panic!("{entry}: expected the <send> refused, got {other:?}"),
            }
        }
    }

    /// The parser must keep the `<invoke>` rather than dropping it. This is
    /// the guard on the original defect: `parse_invoke` used to answer
    /// `Ok(None)` for an unsupported type, so the element vanished from the
    /// model and every backend emitted a machine in which the `<invoke>`
    /// simply did not exist.
    #[test]
    fn unsupported_invoke_type_survives_parsing() {
        let model = parse(UNSUPPORTED_INVOKE_SCXML);
        assert!(
            model.has_unsupported_invoke(),
            "an unsupported <invoke type> must reach the model, not be dropped"
        );
        assert!(
            model.events.contains("error.execution"),
            "the analyzer must register error.execution so the generated enum \
             resolves Event::Error_execution without an author handler"
        );
    }

    /// §scxml-6.4.1 on the one backend that lowers it: the emitted machine
    /// must contain the raise. A backend that "accepts" the document while
    /// emitting nothing is the same silent drop in a new place.
    #[test]
    fn cpp_generate_emits_error_execution_for_unsupported_invoke() {
        let model = parse(UNSUPPORTED_INVOKE_SCXML);
        // Real templates: the sibling reject tests can pass `&[]` because
        // they fail before any template loads, but an *emission* assertion
        // has to render the actual `.jinja2` sources.
        let templates = crate::find_template_base();
        match generate_cpp(&model, &templates, "fixture", None) {
            Err(e) => panic!("C++ must lower the §6.4.1 raise, got {e:?}"),
            Ok(out) => {
                let joined: String = out.files.iter().map(|(_, c)| c.as_str()).collect();
                assert!(
                    joined.contains(
                        "<invoke type='urn:sce:test:no-such-processor'> names an \
                         external service this platform does not support"
                    ),
                    "generated C++ must raise error.execution naming the refused type, \
                     in the one wording all seven emitters share"
                );
                assert!(
                    joined.contains("deferInvoke"),
                    "the raise must ride the §scxml-6.4 defer queue, not fire from onentry"
                );
            }
        }
    }

    #[test]
    fn rust_generate_emits_error_execution_for_unsupported_invoke() {
        let model = parse(UNSUPPORTED_INVOKE_SCXML);
        // The Rust generator loads from the per-language subdirectory,
        // unlike `generate_cpp` which takes the shared base.
        let templates = crate::find_template_base().join("rust");
        let joined = generate(&model, &templates, false).expect("Rust must lower the §6.4.1 raise");
        assert!(
            joined.contains("defer_invoke"),
            "the raise must ride the §scxml-6.4 defer queue, not fire from onentry"
        );
        assert!(
            joined.contains("6.4.1: unsupported `type`"),
            "generated Rust must carry the §6.4.1 raise at the execute step"
        );
    }

    /// Every backend must LOWER the §6.4.1 raise, not merely accept the
    /// document. A backend that renders without the raise reproduces the
    /// original defect one layer down — measured directly during this work:
    /// wiring C++ alone left five backends emitting zero raise sites while
    /// reporting success.
    #[test]
    fn every_backend_lowers_error_execution_for_unsupported_invoke() {
        let model = parse(UNSUPPORTED_INVOKE_SCXML);
        let base = crate::find_template_base();

        let kt = generate_kotlin(&model, &base.join("kotlin"), None).expect("kotlin");
        assert!(kt.contains("deferInvoke"), "kotlin defers");
        assert!(
            kt.contains("Error.Execution"),
            "kotlin raises error.execution"
        );

        let go_src = generate_go(&model, &base.join("go")).expect("go");
        assert!(go_src.contains("DeferInvoke"), "go defers");
        assert!(go_src.contains("6.4.1: unsupported `type`"), "go raises");

        let py_src = generate_python(&model, &base.join("python")).expect("python");
        assert!(py_src.contains("_pending_invokes.append"), "python defers");
        assert!(
            py_src.contains("6.4.1: unsupported `type`"),
            "python raises"
        );

        // A C11 machine is generated from an analyzed model, as the CLI
        // hands it one; `parse()` alone does not analyze.
        let mut c11_model = parse(UNSUPPORTED_INVOKE_SCXML);
        crate::analyzer::analyze(&mut c11_model, "unsupported_invoke.scxml");
        let c11 = generate_c11(&c11_model, &base, "fixture", None).expect("c11");
        let c_src: String = c11.files.iter().map(|(_, c)| c.as_str()).collect();
        assert!(c_src.contains("sce_invoke_pending_push"), "c11 defers");
        assert!(c_src.contains("6.4.1: unsupported `type`"), "c11 raises");
    }

    /// Every list of executable content the Go templates render, each with an
    /// element the build has already decided will raise, and elements after
    /// it. The elements raising `never` can never run; `first`, `kept` and
    /// `looped` stand where the block still reaches them.
    const ENDED_BLOCKS_SCXML: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
       datamodel="ecmascript" name="refusals" initial="s0">
  <datamodel>
    <data id="n" expr="0"/>
    <data id="items" expr="[1, 2]"/>
  </datamodel>
  <state id="s0">
    <initial>
      <transition target="s1">
        <raise event="first"/>
        <send event="x" target="!invalid"/>
        <raise event="never"/>
      </transition>
    </initial>
    <history id="h">
      <transition target="s1">
        <send event="x" target="!invalid"/>
        <raise event="never"/>
      </transition>
    </history>
    <state id="s1">
      <onentry>
        <send event="x" delay="5"/>
        <raise event="never"/>
      </onentry>
      <onentry>
        <assign location="_sessionid" expr="1"/>
        <raise event="never"/>
      </onentry>
      <onentry>
        <send event="x" type="urn:sce:test:no-such-processor"/>
        <raise event="never"/>
      </onentry>
      <onentry>
        <send event="x" target="#_nobody"/>
        <raise event="never"/>
      </onentry>
      <onentry>
        <send event="x" type="http://www.w3.org/TR/scxml/#BasicHTTPEventProcessor"/>
        <raise event="never"/>
      </onentry>
      <onentry>
        <if cond="n == 1">
          <send event="x" target="!invalid"/>
          <raise event="never"/>
        <elseif cond="n == 2"/>
          <assign location="_name" expr="1"/>
          <raise event="never"/>
        <else/>
          <assign location="_event" expr="1"/>
          <raise event="never"/>
        </if>
        <raise event="never"/>
      </onentry>
      <onentry>
        <if cond="n == 3">
          <assign location="_ioprocessors" expr="1"/>
          <raise event="never"/>
        </if>
        <raise event="kept"/>
      </onentry>
      <onentry>
        <foreach array="items" item="item">
          <assign location="_sessionid" expr="1"/>
          <raise event="never"/>
        </foreach>
        <raise event="looped"/>
      </onentry>
      <onexit>
        <assign location="_sessionid" expr="1"/>
        <raise event="never"/>
      </onexit>
      <transition event="go" target="s0">
        <send event="x" target="!invalid"/>
        <raise event="never"/>
      </transition>
    </state>
  </state>
</scxml>"##;

    /// An element the build has already decided will raise ends its block with
    /// a `return` no condition guards, and the Go list it is rendered into
    /// emits nothing after it: `go vet` reported every element written there
    /// as unreachable code (test159, test194, test199, test286, test322,
    /// test326, test346 and two integration fixtures, measured 2026-10-21).
    /// What runs is unchanged — each refusal still raises and ends its block,
    /// what stands before it is still emitted, and an `<if>` or `<foreach>`
    /// that can be passed over still lets the block go on.
    #[test]
    fn go_emits_nothing_after_an_element_that_always_ends_its_block() {
        let mut model = parse(ENDED_BLOCKS_SCXML);
        crate::analyzer::analyze(&mut model, "");
        let go = generate_go(&model, &crate::find_template_base().join("go")).expect("go");

        let unreachable = crate::unreachable_statements::unreachable_statements(
            &go,
            crate::template_lexing::Syntax::Go,
        );
        assert!(
            unreachable.is_empty(),
            "statements after a terminating statement: {unreachable:?}\n{go}"
        );

        let raises = |event: &str| {
            go.lines()
                .filter(|line| line.contains("Raise(") && line.contains(event))
                .count()
        };
        assert_eq!(raises("EventNever)"), 0, "an element after a refusal\n{go}");
        assert_eq!(raises("EventFirst)"), 1, "an element before one\n{go}");
        assert_eq!(
            raises("EventKept)"),
            1,
            "after an <if> without <else>\n{go}"
        );
        assert_eq!(raises("EventLooped)"), 1, "after a <foreach>\n{go}");

        // Fourteen refusals: two `<send target="!invalid">` in the <initial>
        // and <history> content, five in the onentry blocks, three in the
        // <if> whose branches all end, one in the <if> without <else>, one in
        // the <foreach> body, one in the onexit and one in the transition.
        let block_ends = go
            .lines()
            .map(str::trim)
            .filter(|line| {
                line.starts_with("return  //") && line.ends_with("the error ends the block")
            })
            .count();
        assert_eq!(block_ends, 14, "each refusal still ends its block\n{go}");

        // The <if> whose branches all end is the end of its block, so no check
        // of a failed cond follows it; the one without <else> keeps its check.
        assert_eq!(go.matches("ifCondFailed := false").count(), 2, "{go}");
        assert_eq!(go.matches("if ifCondFailed {").count(), 1, "{go}");
    }

    /// How many raises of one event a generated machine writes: the lines
    /// that hold both the raising `call` and the event as `spelled` there.
    fn raises_of(source: &str, call: &str, spelled: &str) -> usize {
        source
            .lines()
            .filter(|line| line.contains(call) && line.contains(spelled))
            .count()
    }

    /// docs/adr/0175, D8: every event a Rust machine raises is built by the
    /// engine's call that queues it (`raise_event`, `raise_with`,
    /// `raise_external_with`, `raise_platform_error` and its `_for_send`),
    /// which a build with debug assertions keeps out of line. An
    /// `EventWithMetadata` holds the machine's whole payload sum, and one built
    /// in the content that raises it is a slot of that content's frame, one for
    /// each raise in a debug build: the record list's transition content held
    /// 308 KB of them.
    #[test]
    fn no_rust_template_builds_the_event_it_raises() {
        let mut dirs = vec![crate::find_template_base().join("rust")];
        let mut scanned = 0;
        let mut built = Vec::new();
        while let Some(dir) = dirs.pop() {
            for entry in std::fs::read_dir(&dir).expect("the Rust templates") {
                let path = entry.expect("a template entry").path();
                if path.is_dir() {
                    dirs.push(path);
                    continue;
                }
                let text = std::fs::read_to_string(&path).expect("a template");
                scanned += 1;
                for (at, line) in text.lines().enumerate() {
                    if line.contains("EventWithMetadata::new(")
                        || line.contains("EventWithMetadata::platform_error(")
                    {
                        built.push(format!("{}:{}", path.display(), at + 1));
                    }
                }
            }
        }
        assert!(
            scanned > 20,
            "the scan read {scanned} templates: it is looking in the wrong place"
        );
        assert!(
            built.is_empty(),
            "an event built in the frame of the content that raises it:\n{built:#?}"
        );
    }

    /// The Rust list a refusal is rendered into emits nothing after its
    /// `break 'action_block`, which rustc reports as unreachable code, and
    /// neither does the refusing element itself: the read of `send_id` that
    /// followed the `break` moves before it. The Rust templates refuse a
    /// read-only `<assign>` at build time too, so the Go fixture holds every
    /// arm. What runs is unchanged — each refusal still raises and ends its
    /// block, and an `<if>` or `<foreach>` that can be passed over still lets
    /// the block go on.
    #[test]
    fn rust_emits_nothing_after_an_element_that_always_ends_its_block() {
        let mut model = parse(ENDED_BLOCKS_SCXML);
        crate::analyzer::analyze(&mut model, "");
        let rust =
            generate(&model, &crate::find_template_base().join("rust"), false).expect("rust");

        let unreachable = crate::unreachable_statements::unreachable_statements(
            &rust,
            crate::template_lexing::Syntax::Rust,
        );
        assert!(
            unreachable.is_empty(),
            "statements after a terminating statement: {unreachable:?}\n{rust}"
        );

        let raises = |spelled: &str| raises_of(&rust, "raise_event(", spelled);
        assert_eq!(
            raises("Event::Never)"),
            0,
            "an element after a refusal\n{rust}"
        );
        assert_eq!(raises("Event::First)"), 1, "an element before one\n{rust}");
        assert_eq!(
            raises("Event::Kept)"),
            1,
            "after an <if> without <else>\n{rust}"
        );
        assert_eq!(raises("Event::Looped)"), 1, "after a <foreach>\n{rust}");

        // Each refusal is still rendered: the eight `<send>`s each read their
        // id before the `break`, and the six `<assign>`s to a read-only
        // location each say so.
        assert_eq!(
            rust.matches("let _ = send_id;  // the refusal may carry no error event to name it")
                .count(),
            8,
            "each refused <send> still ends its block\n{rust}"
        );
        assert_eq!(
            rust.matches("Invalid or read-only location").count(),
            6,
            "each refused <assign> still ends its block\n{rust}"
        );
        // A refused <assign> reads nothing from the script engine, so it binds
        // none of it: from the brace that opens the element to its refusal,
        // no `sid` or `se` is written for nothing to read.
        let lines: Vec<&str> = rust.lines().map(str::trim).collect();
        let refusals: Vec<usize> = lines
            .iter()
            .enumerate()
            .filter(|(_, line)| line.contains("Invalid or read-only location"))
            .map(|(at, _)| at)
            .collect();
        assert_eq!(refusals.len(), 6, "{rust}");
        for at in refusals {
            let opened = lines[..at]
                .iter()
                .rposition(|line| *line == "{")
                .unwrap_or_else(|| panic!("the refused <assign> at line {at} opens a block"));
            let arm = &lines[opened..=at];
            assert!(
                !arm.iter().any(|line| {
                    line.starts_with("let sid ")
                        || line.starts_with("let se ")
                        || line.starts_with("let se:")
                        || line.starts_with("self.assert_script_session()")
                }),
                "a refused <assign> binds what it never reads:\n{}",
                arm.join("\n")
            );
        }

        // The <if> whose branches all end is the end of its block, so no check
        // of a failed cond follows it; the one without <else> keeps its check.
        assert_eq!(
            rust.matches("let mut if_cond_failed = false;").count(),
            2,
            "{rust}"
        );
        assert_eq!(rust.matches("if if_cond_failed {").count(), 1, "{rust}");
    }

    /// Three `<foreach>`es over one array: two whose body ends its block on
    /// every path — after a `<raise>` that still runs — one with an `index`
    /// and one without, and one whose body can reach a second item.
    const FOREACH_BODY_ENDS_SCXML: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
       datamodel="ecmascript" name="foreach_ends" initial="s0">
  <datamodel>
    <data id="items" expr="[1, 2]"/>
  </datamodel>
  <state id="s0">
    <onentry>
      <foreach array="items" item="item" index="at">
        <raise event="body"/>
        <send event="x" target="!invalid"/>
        <raise event="never"/>
      </foreach>
      <raise event="looped"/>
    </onentry>
    <onentry>
      <foreach array="items" item="item">
        <raise event="body"/>
        <assign location="_sessionid" expr="1"/>
        <raise event="never"/>
      </foreach>
      <raise event="looped"/>
    </onentry>
    <onentry>
      <foreach array="items" item="item">
        <raise event="walked"/>
      </foreach>
    </onentry>
  </state>
</scxml>"##;

    /// A Rust `<foreach>` body that ends its block on every path never reaches
    /// a second item, and clippy refuses a loop around it (`never_loop`), so it
    /// runs under an `if let` over the array's first item instead: the item
    /// and the index are assigned before it, an empty array runs nothing, and
    /// an array that is not one is still error.execution. A body that can
    /// reach a second item keeps its loop.
    #[test]
    fn rust_runs_a_foreach_body_that_always_ends_its_block_for_the_first_item_only() {
        let mut model = parse(FOREACH_BODY_ENDS_SCXML);
        crate::analyzer::analyze(&mut model, "");
        let rust =
            generate(&model, &crate::find_template_base().join("rust"), false).expect("rust");

        let unreachable = crate::unreachable_statements::unreachable_statements(
            &rust,
            crate::template_lexing::Syntax::Rust,
        );
        assert!(
            unreachable.is_empty(),
            "statements after a terminating statement: {unreachable:?}\n{rust}"
        );
        assert_eq!(
            rust.matches("for (_idx, item_val) in arr.into_iter().enumerate() {")
                .count(),
            1,
            "only the body that can reach a second item loops\n{rust}"
        );
        assert_eq!(
            rust.matches("if let Some(item_val) = arr.into_iter().next() {")
                .count(),
            2,
            "each body that ends runs for the first item\n{rust}"
        );
        assert!(
            rust.contains("\"at\", sce_rust_runtime::ScriptValue::Int(0))"),
            "the first item's index is assigned before its body\n{rust}"
        );
        assert_eq!(
            rust.matches("\"<foreach array='items'> is not an array\"")
                .count(),
            3,
            "an array that is not one is still error.execution\n{rust}"
        );

        let raises = |spelled: &str| raises_of(&rust, "raise_event(", spelled);
        assert_eq!(raises("Event::Body)"), 2, "what precedes the end\n{rust}");
        assert_eq!(raises("Event::Never)"), 0, "what follows it\n{rust}");
        assert_eq!(raises("Event::Looped)"), 2, "after the <foreach>\n{rust}");
        assert_eq!(raises("Event::Walked)"), 1, "a body that loops\n{rust}");
    }

    /// The same two shapes in a `sce-static` document, whose `<foreach>` is a
    /// native loop over a list variable: one body that ends its block, with an
    /// `index` and without, and one that can reach a second element.
    const STATIC_FOREACH_BODY_ENDS_SCXML: &str = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="sce-static" name="static_foreach_ends">
  <datamodel>
    <data id="picked" sce:type="list&lt;uint8&gt;" sce:capacity="4"/>
    <data id="total" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="s">
    <onentry>
      <foreach array="picked" item="v" index="i">
        <assign location="total" expr="total + i"/>
        <send event="x" target="!invalid"/>
        <raise event="never"/>
      </foreach>
      <foreach array="picked" item="v">
        <send event="x" target="!invalid"/>
      </foreach>
      <foreach array="picked" item="v">
        <assign location="total" expr="total + v"/>
      </foreach>
      <raise event="looped"/>
    </onentry>
  </state>
</scxml>"##;

    /// A `sce-static` machine with a `<foreach>` inside another, whose copies
    /// the C11 machine holds in its scratch, one union per depth of loop
    /// (docs/adr/0082).
    const STATIC_NESTED_FOREACH_SCXML: &str = r##"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="sce-static" name="nested_loops">
  <datamodel>
    <data id="picked" sce:type="list&lt;uint8&gt;[4]"/>
    <data id="crossings" sce:type="uint32" expr="0"/>
  </datamodel>
  <state id="s">
    <onentry>
      <foreach array="picked" item="v">
        <foreach array="picked" item="w">
          <assign location="crossings" expr="crossings + 1"/>
        </foreach>
      </foreach>
    </onentry>
  </state>
</scxml>"##;

    /// A C11 machine declares one member `scratch`, of its one scratch record
    /// (docs/adr/0086, section 8.5 (d)), which holds the unions of its loops'
    /// copies (docs/adr/0082) beside the colours of its slot's roles; the code
    /// reaches a loop's copy through that record.
    #[test]
    fn c11_holds_its_loop_storage_in_its_one_scratch_record() {
        let mut model = parse(STATIC_NESTED_FOREACH_SCXML);
        crate::analyzer::analyze(&mut model, "");
        let output =
            generate_c11(&model, &crate::find_template_base(), "nested_loops", None).expect("c11");
        // The files are named by the stem; the C names inside are the machine's, which
        // `parse` gives as `brake`.
        let header = output
            .files
            .iter()
            .find(|(name, _)| name.ends_with("nested_loops_sm.h"))
            .map(|(_, text)| text.as_str())
            .expect("the machine's header");
        // The text of `header` from `open` to the first `close` after it.
        fn between<'h>(header: &'h str, open: &str, close: &str) -> &'h str {
            let start = header
                .find(open)
                .unwrap_or_else(|| panic!("`{open}` in:\n{header}"));
            let end = start
                + header[start..]
                    .find(close)
                    .unwrap_or_else(|| panic!("`{close}` after `{open}` in:\n{header}"));
            &header[start..end]
        }
        let record = between(
            header,
            "typedef struct brake_scratch {",
            "} brake_scratch_t;",
        );
        for depth in ["loop_0", "loop_1"] {
            assert_eq!(
                record.matches(format!("    }} {depth};").as_str()).count(),
                1,
                "the scratch record holds the union `{depth}`:\n{record}"
            );
        }
        let machine = between(header, "typedef struct brake {", "} brake_t;");
        let scratches: Vec<&str> = machine
            .lines()
            .map(str::trim)
            .filter(|line| line.ends_with(" scratch;"))
            .collect();
        assert_eq!(
            scratches,
            vec!["brake_scratch_t scratch;"],
            "the machine has one scratch:\n{machine}"
        );
        let c: String = output.files.iter().map(|(_, text)| text.as_str()).collect();
        assert!(c.contains("sm->scratch.loop_0."), "{c}");
        assert!(c.contains("sm->scratch.loop_1."), "{c}");
    }

    /// The native loop of a `sce-static` `<foreach>` whose body ends its block
    /// on every path is the head the lowering gave for the first element
    /// (`Action::native_loop_first`), not a `for` clippy refuses as one that
    /// never loops; a body that can reach a second element keeps its `for`.
    /// No body writes the list, so every loop walks it where it stands and
    /// none copies it.
    #[test]
    fn rust_runs_a_native_foreach_body_that_always_ends_its_block_for_the_first_element_only() {
        let mut model = parse(STATIC_FOREACH_BODY_ENDS_SCXML);
        crate::analyzer::analyze(&mut model, "");
        let rust =
            generate(&model, &crate::find_template_base().join("rust"), false).expect("rust");

        let unreachable = crate::unreachable_statements::unreachable_statements(
            &rust,
            crate::template_lexing::Syntax::Rust,
        );
        assert!(
            unreachable.is_empty(),
            "statements after a terminating statement: {unreachable:?}\n{rust}"
        );
        assert_eq!(
            rust.matches("if let Some(sce_position_of_i) = (0..self.v_picked.len()).next() {")
                .count(),
            1,
            "the indexed body that ends runs for the first element\n{rust}"
        );
        assert_eq!(
            rust.matches("if let Some(sce_position_of_v) = (0..self.v_picked.len()).next() {")
                .count(),
            1,
            "the body without an index that ends runs for the first element\n{rust}"
        );
        assert_eq!(
            rust.lines()
                .map(str::trim)
                .filter(|line| line.starts_with("for ") && line.contains("self.v_picked"))
                .collect::<Vec<_>>(),
            ["for sce_position_of_v in 0..self.v_picked.len() {"],
            "the body that can reach a second element keeps its loop, and the others none\n{rust}"
        );
        assert_eq!(
            rust.matches("self.v_picked.clone()").count(),
            0,
            "a list no body writes is never copied\n{rust}"
        );
        let raises = |spelled: &str| raises_of(&rust, "raise_event(", spelled);
        assert_eq!(raises("Event::Never)"), 0, "what follows the end\n{rust}");
        assert_eq!(raises("Event::Looped)"), 1, "after the <foreach>\n{rust}");
    }

    /// A machine whose entry sends to its parent, with elements before and
    /// after the `<send>`.
    const SEND_TO_PARENT_SCXML: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
       name="orphan" initial="s0">
  <state id="s0">
    <onentry>
      <raise event="first"/>
      <send event="x" target="#_parent"/>
      <raise event="never"/>
    </onentry>
    <transition event="x" target="done"/>
  </state>
  <final id="done"/>
</scxml>"##;

    /// Under `no_std` a machine is never invoked, so a `<send target="#_parent">`
    /// reaches nobody: it raises error.communication and ends its block with
    /// a `break` no condition guards. Nothing after it is written — not the
    /// next element, and not the element's own reads of `event_data` and
    /// `send_id`, which move before the `break`.
    #[test]
    fn a_no_std_rust_send_to_the_parent_is_the_last_statement_of_its_block() {
        let mut model = parse(SEND_TO_PARENT_SCXML);
        crate::analyzer::analyze(&mut model, "");
        let rust = generate(&model, &crate::find_template_base().join("rust"), true).expect("rust");

        let unreachable = crate::unreachable_statements::unreachable_statements(
            &rust,
            crate::template_lexing::Syntax::Rust,
        );
        assert!(
            unreachable.is_empty(),
            "statements after a terminating statement: {unreachable:?}\n{rust}"
        );
        assert!(
            rust.contains("has no parent session to reach"),
            "the send still raises\n{rust}"
        );
        let raises = |spelled: &str| raises_of(&rust, "raise_event(", spelled);
        assert_eq!(
            raises("Event::Never)"),
            0,
            "an element after the send\n{rust}"
        );
        assert_eq!(raises("Event::First)"), 1, "an element before it\n{rust}");
    }

    /// Every list of executable content a statechart template renders, each
    /// with a `<send>` the build has already refused — the refusals every
    /// backend decides at build time, where an `<assign>` to a read-only
    /// location is refused by some at build time and by others at run time —
    /// and elements after it. The elements raising `never` can never run;
    /// `first`, `kept` and `looped` stand where the block still reaches them.
    const ENDED_BY_A_SEND_SCXML: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
       datamodel="ecmascript" name="send_refusals" initial="s0">
  <datamodel>
    <data id="n" expr="0"/>
    <data id="items" expr="[1, 2]"/>
  </datamodel>
  <state id="s0">
    <initial>
      <transition target="s1">
        <raise event="first"/>
        <send event="x" target="!invalid"/>
        <raise event="never"/>
      </transition>
    </initial>
    <history id="h">
      <transition target="s1">
        <send event="x" target="!invalid"/>
        <raise event="never"/>
      </transition>
    </history>
    <state id="s1">
      <onentry>
        <send event="x" delay="5"/>
        <raise event="never"/>
      </onentry>
      <onentry>
        <send event="x" type="urn:sce:test:no-such-processor"/>
        <raise event="never"/>
      </onentry>
      <onentry>
        <send event="x" target="#_nobody"/>
        <raise event="never"/>
      </onentry>
      <onentry>
        <send event="x" type="http://www.w3.org/TR/scxml/#BasicHTTPEventProcessor"/>
        <raise event="never"/>
      </onentry>
      <onentry>
        <if cond="n == 1">
          <send event="x" target="!invalid"/>
          <raise event="never"/>
        <elseif cond="n == 2"/>
          <send event="x" delay="5"/>
          <raise event="never"/>
        <else/>
          <send event="x" type="urn:sce:test:no-such-processor"/>
          <raise event="never"/>
        </if>
        <raise event="never"/>
      </onentry>
      <onentry>
        <if cond="n == 3">
          <send event="x" target="!invalid"/>
          <raise event="never"/>
        </if>
        <raise event="kept"/>
      </onentry>
      <onentry>
        <foreach array="items" item="item">
          <send event="x" target="!invalid"/>
          <raise event="never"/>
        </foreach>
        <raise event="looped"/>
      </onentry>
      <onexit>
        <send event="x" target="!invalid"/>
        <raise event="never"/>
      </onexit>
      <transition event="go" target="s0">
        <send event="x" target="!invalid"/>
        <raise event="never"/>
      </transition>
    </state>
  </state>
</scxml>"##;

    /// An `<assign>` with no location, in a block and in a `<foreach>` body:
    /// the refusal the Kotlin templates decide at build time.
    const ASSIGN_WITH_NO_LOCATION_SCXML: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
       datamodel="ecmascript" name="no_location" initial="s0">
  <datamodel>
    <data id="items" expr="[1, 2]"/>
  </datamodel>
  <state id="s0">
    <onentry>
      <assign location="" expr="1"/>
      <raise event="never"/>
    </onentry>
    <onentry>
      <foreach array="items" item="item">
        <assign location="" expr="1"/>
        <raise event="never"/>
      </foreach>
      <raise event="looped"/>
    </onentry>
  </state>
</scxml>"##;

    /// The Kotlin list a refusal is rendered into emits nothing after it. A
    /// Kotlin refusal ends its block through `if (run send@{ ...; true })`,
    /// which kotlinc does not read as unconditional, so it reported nothing:
    /// the elements written after it were code that could never run. The
    /// `<if>` whose branches all end is the end of its block too, and keeps
    /// the check of its failure flag, which is what reads the flag. What runs
    /// is unchanged.
    #[test]
    fn kotlin_emits_nothing_after_an_element_that_always_ends_its_block() {
        let template_dir = crate::find_template_base().join("kotlin");
        let mut model = parse(ENDED_BY_A_SEND_SCXML);
        crate::analyzer::analyze(&mut model, "");
        let kotlin = generate_kotlin(&model, &template_dir, None).expect("kotlin");

        let unreachable = crate::unreachable_statements::unreachable_statements(
            &kotlin,
            crate::template_lexing::Syntax::Kotlin,
        );
        assert!(
            unreachable.is_empty(),
            "statements after a terminating statement: {unreachable:?}\n{kotlin}"
        );
        let raises = |spelled: &str| raises_of(&kotlin, "raiseInternal(", spelled);
        assert_eq!(
            raises("Event.Never)"),
            0,
            "an element after a refusal\n{kotlin}"
        );
        assert_eq!(raises("Event.First)"), 1, "an element before one\n{kotlin}");
        assert_eq!(
            raises("Event.Kept)"),
            1,
            "after an <if> without <else>\n{kotlin}"
        );
        assert_eq!(raises("Event.Looped)"), 1, "after a <foreach>\n{kotlin}");
        // Thirteen refusals, each still rendered.
        assert_eq!(
            kotlin.matches("if (run send@{").count(),
            13,
            "each refused <send> still ends its block\n{kotlin}"
        );
        assert_eq!(
            kotlin
                .lines()
                .filter(|line| line.trim_start().starts_with("if (ifCondFailed"))
                .count(),
            2,
            "both <if>s check their failure flag\n{kotlin}"
        );

        let mut model = parse(ASSIGN_WITH_NO_LOCATION_SCXML);
        crate::analyzer::analyze(&mut model, "");
        let kotlin = generate_kotlin(&model, &template_dir, None).expect("kotlin");
        let unreachable = crate::unreachable_statements::unreachable_statements(
            &kotlin,
            crate::template_lexing::Syntax::Kotlin,
        );
        assert!(
            unreachable.is_empty(),
            "statements after a terminating statement: {unreachable:?}\n{kotlin}"
        );
        let raises = |spelled: &str| raises_of(&kotlin, "raiseInternal(", spelled);
        assert_eq!(
            raises("Event.Never)"),
            0,
            "an element after a refusal\n{kotlin}"
        );
        assert_eq!(raises("Event.Looped)"), 1, "after a <foreach>\n{kotlin}");
        assert!(
            kotlin.contains("<assign> has an invalid or read-only location")
                && kotlin.contains("Empty assign location"),
            "both refusals still raise\n{kotlin}"
        );
    }

    /// The Python list a refusal is emitted into emits nothing after its
    /// `raise _ActionAbort`: the statements written there could never run.
    /// The `<if>` whose branches all end is the end of its block, so no check
    /// of its failure flag follows it, and the one without `<else>` keeps its
    /// check. What runs is unchanged — each refusal still raises and ends its
    /// block, and an `<if>` or `<foreach>` that can be passed over still lets
    /// the block go on.
    #[test]
    fn python_emits_nothing_after_an_element_that_always_ends_its_block() {
        let mut model = parse(ENDED_BY_A_SEND_SCXML);
        crate::analyzer::analyze(&mut model, "");
        let python =
            generate_python(&model, &crate::find_template_base().join("python")).expect("python");

        let unreachable = crate::unreachable_statements::unreachable_statements(
            &python,
            crate::template_lexing::Syntax::Python,
        );
        assert!(
            unreachable.is_empty(),
            "statements after a terminating statement: {unreachable:?}\n{python}"
        );
        let raises = |spelled: &str| raises_of(&python, "raise_internal(", spelled);
        assert_eq!(
            raises("Event.NEVER)"),
            0,
            "an element after a refusal\n{python}"
        );
        assert_eq!(raises("Event.FIRST)"), 1, "an element before one\n{python}");
        assert_eq!(
            raises("Event.KEPT)"),
            1,
            "after an <if> without <else>\n{python}"
        );
        assert_eq!(raises("Event.LOOPED)"), 1, "after a <foreach>\n{python}");

        // Thirteen refusals, each still ending its block.
        assert_eq!(
            python
                .lines()
                .map(str::trim)
                .filter(|line| {
                    line.starts_with("raise _ActionAbort  #")
                        && line.ends_with("the error ends the block")
                })
                .count(),
            13,
            "each refusal still ends its block\n{python}"
        );
        let flags = |shape: &str| {
            python
                .lines()
                .filter(|line| line.trim_start().starts_with(shape))
                .count()
        };
        assert_eq!(flags("_if_cond_failed_"), 2, "{python}");
        assert_eq!(flags("if _if_cond_failed_"), 1, "{python}");
    }

    /// docs/adr/0214, the amendment of 2026-12-09: a written target that names
    /// a session, by its id or by the location it publishes, is generated for
    /// Python as the value a `targetexpr` computes would be, handed to
    /// `engine.send_to_target` once, with the failure that ends the block when
    /// it reaches nothing. A location whose id is empty or decodes to no text is
    /// generated too: the runtime reads it as a session it cannot reach,
    /// error.communication. Red if the Python build refuses a session's location
    /// again, or routes a written session target by any other arm.
    #[test]
    fn python_routes_a_written_session_target_as_a_computed_one() {
        const TARGETS: [&str; 6] = [
            "#_scxml_",
            "#_scxml_nosuch",
            "sce://scxml/nosuch",
            "sce://scxml/%C3%A9t%C3%A9",
            "sce://scxml/%FF",
            "sce://scxml/",
        ];
        let blocks: String = TARGETS
            .iter()
            .map(|target| format!(r#"<onentry><send target="{target}" event="lost"/></onentry>"#))
            .collect();
        let mut model = parse(&format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
                      datamodel="ecmascript" name="session_targets" initial="s">
                 <datamodel><data id="misses" expr="0"/></datamodel>
                 <state id="s">
                   {blocks}
                   <transition event="error.communication">
                     <assign location="misses" expr="misses + 1"/>
                   </transition>
                   <transition event="lost" target="done"/>
                 </state>
                 <final id="done"/>
               </scxml>"#
        ));
        crate::analyzer::analyze(&mut model, "");
        let python = generate_python(&model, &crate::find_template_base().join("python"))
            .expect("a written session target is a supported Python transport");
        for target in TARGETS {
            let routed = format!(
                "_routed = engine.send_to_target(self.resolve_event_by_name(_evt_name), \
                 _evt_name, \"{target}\", 0, _sid, _data)"
            );
            assert_eq!(
                python.matches(&routed).count(),
                1,
                "{target} is routed as a computed target\n{python}"
            );
        }
        assert_eq!(
            python
                .matches("\"<send> target names a session this processor cannot reach\"")
                .count(),
            TARGETS.len(),
            "each written session target reports error.communication\n{python}"
        );
    }

    /// The statements after a terminating statement in each file of a
    /// generated C or C++ machine, with the file they stand in.
    fn unreachable_in_files(output: &GeneratedOutput) -> Vec<(String, usize, String)> {
        output
            .files
            .iter()
            .flat_map(|(name, text)| {
                crate::unreachable_statements::unreachable_statements(
                    text,
                    crate::template_lexing::Syntax::CFamily,
                )
                .into_iter()
                .map(move |(line, statement)| (name.clone(), line, statement))
            })
            .collect()
    }

    /// The C++ list a refusal is rendered into emits nothing after its
    /// `return`, and neither does the case or the history content that list
    /// ends: the `break` or `return` that closed it could never run. The
    /// `<if>` whose branches all end is the end of its block, so no check of
    /// its failure flag follows it, and the one without `<else>` keeps its
    /// check. What runs is unchanged — each refusal still raises and ends its
    /// block, and an `<if>` or `<foreach>` that can be passed over still lets
    /// the block go on.
    #[test]
    fn cpp_emits_nothing_after_an_element_that_always_ends_its_block() {
        let mut model = parse(ENDED_BY_A_SEND_SCXML);
        crate::analyzer::analyze(&mut model, "");
        let output =
            generate_cpp(&model, &crate::find_template_base(), "send_refusals", None).expect("cpp");
        let cpp: String = output.files.iter().map(|(_, text)| text.as_str()).collect();

        let unreachable = unreachable_in_files(&output);
        assert!(
            unreachable.is_empty(),
            "statements after a terminating statement: {unreachable:?}\n{cpp}"
        );
        let raises = |spelled: &str| raises_of(&cpp, "engine.raise(", spelled);
        assert_eq!(
            raises("(Event::Never)"),
            0,
            "an element after a refusal\n{cpp}"
        );
        assert_eq!(raises("(Event::First)"), 1, "an element before one\n{cpp}");
        assert_eq!(
            raises("(Event::Kept)"),
            1,
            "after an <if> without <else>\n{cpp}"
        );
        assert_eq!(raises("(Event::Looped)"), 1, "after a <foreach>\n{cpp}");
        // Thirteen refusals, each still rendered.
        assert_eq!(
            cpp.matches("std::string sendId = ::SCE::SendHelper::generateSendId();")
                .count(),
            13,
            "each refused <send> is still written\n{cpp}"
        );
        assert_eq!(cpp.matches("bool condFailed = false;").count(), 2, "{cpp}");
        assert_eq!(cpp.matches("if (condFailed) {").count(), 1, "{cpp}");
    }

    /// C++ refuses an `<assign>` to a read-only location when the machine is
    /// built, as the other backends do, rather than asking at run time whether
    /// a literal is writable: the refusal raises error.execution and ends its
    /// block on every path, so the list it stands in emits nothing after it —
    /// in an `<if>` branch, which then ends the `<if>`, and in a `<foreach>`
    /// body, which then neither checks nor declares the iteration's `success`.
    #[test]
    fn cpp_refuses_an_assign_to_a_read_only_location_when_it_is_built() {
        let mut model = parse(ENDED_BLOCKS_SCXML);
        crate::analyzer::analyze(&mut model, "");
        let output =
            generate_cpp(&model, &crate::find_template_base(), "refusals", None).expect("cpp");
        let cpp: String = output.files.iter().map(|(_, text)| text.as_str()).collect();

        let unreachable = unreachable_in_files(&output);
        assert!(
            unreachable.is_empty(),
            "statements after a terminating statement: {unreachable:?}\n{cpp}"
        );
        assert_eq!(
            cpp.matches("AssignHelper::isValidLocation(").count(),
            0,
            "the location is decided when the machine is built\n{cpp}"
        );
        // Six refusals: the onentry block, the two <if> branches that end with
        // one, the <if> without <else>, the <foreach> body and the onexit.
        assert_eq!(
            cpp.matches("\"<assign> has an invalid or read-only location '")
                .count(),
            6,
            "each refused <assign> still raises\n{cpp}"
        );
        let raises = |spelled: &str| raises_of(&cpp, "engine.raise(", spelled);
        assert_eq!(
            raises("(Event::Never)"),
            0,
            "an element after a refusal\n{cpp}"
        );
        assert_eq!(raises("(Event::First)"), 1, "an element before one\n{cpp}");
        assert_eq!(
            raises("(Event::Kept)"),
            1,
            "after an <if> without <else>\n{cpp}"
        );
        assert_eq!(raises("(Event::Looped)"), 1, "after a <foreach>\n{cpp}");
        // Eight <send>s are refused beside them, each still written.
        assert_eq!(
            cpp.matches("std::string sendId = ::SCE::SendHelper::generateSendId();")
                .count(),
            8,
            "{cpp}"
        );
        // The <if> whose branches all end — a <send> and two <assign>s — is the
        // end of its block, so no check of a failed cond follows it.
        assert_eq!(cpp.matches("bool condFailed = false;").count(), 2, "{cpp}");
        assert_eq!(cpp.matches("if (condFailed) {").count(), 1, "{cpp}");
        assert_eq!(
            cpp.matches("bool success = false;  // Shared by all assign actions in this iteration")
                .count(),
            0,
            "a <foreach> body whose <assign> was refused reads no `success`\n{cpp}"
        );
    }

    /// A delayed send to the parent of a machine a mesh peer invokes is a C++
    /// refusal that is not one of the build-time ones every backend shares: it
    /// ends its block on every path, so nothing after it is written — not the
    /// delivery, not the check of a `<param>` that could not be read, and not
    /// the list's next element. A `#_scxml_<id>` session, which a machine
    /// with no script engine once refused whatever its id, is routed by
    /// `engine.sendToTarget` as a `targetexpr` is (docs/adr/0214, the
    /// amendment of 2026-12-09): its refusal is a run-time answer, so the
    /// element after it is written, and nothing is written after a
    /// terminating statement either way.
    #[test]
    fn cpp_writes_nothing_after_a_send_no_route_reaches() {
        let session = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
       datamodel="null" name="other_session" initial="s0">
  <state id="s0">
    <onentry>
      <send event="x" target="#_scxml_other"/>
      <raise event="never"/>
    </onentry>
  </state>
</scxml>"##;
        let mut model = parse(session);
        crate::analyzer::analyze(&mut model, "");
        let output =
            generate_cpp(&model, &crate::find_template_base(), "other_session", None).expect("cpp");
        let cpp: String = output.files.iter().map(|(_, text)| text.as_str()).collect();
        let unreachable = unreachable_in_files(&output);
        assert!(
            unreachable.is_empty(),
            "statements after a terminating statement: {unreachable:?}\n{cpp}"
        );
        assert!(
            cpp.contains("<send> target names a session this processor cannot reach"),
            "the send still raises when the session is not reached\n{cpp}"
        );
        assert!(
            cpp.lines()
                .any(|line| line.contains("engine.sendToTarget(")
                    && line.contains("\"#_scxml_other\"")),
            "the written session target is routed as a computed one\n{cpp}"
        );
        assert_eq!(
            raises_of(&cpp, "engine.raise(", "(Event::Never)"),
            1,
            "the element after a send whose refusal is a run-time answer\n{cpp}"
        );

        let delayed = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
       datamodel="ecmascript" name="remote_child" initial="s0">
  <state id="s0">
    <onentry>
      <send event="x" target="#_parent" delay="1s">
        <param name="p" expr="1"/>
      </send>
      <raise event="never"/>
    </onentry>
  </state>
</scxml>"##;
        let mut model = parse(delayed);
        crate::analyzer::analyze(&mut model, "");
        // What a deploy that names a mesh peer invoking this machine sets.
        model.is_remote_invoke_target = true;
        model.needs_parent_template = false;
        let output =
            generate_cpp(&model, &crate::find_template_base(), "remote_child", None).expect("cpp");
        let cpp: String = output.files.iter().map(|(_, text)| text.as_str()).collect();
        let unreachable = unreachable_in_files(&output);
        assert!(
            unreachable.is_empty(),
            "statements after a terminating statement: {unreachable:?}\n{cpp}"
        );
        assert!(
            cpp.contains("with a delay has no mesh path to the parent"),
            "the send still raises\n{cpp}"
        );
        assert!(
            !cpp.contains("if (paramFailed) {"),
            "no check follows the refusal\n{cpp}"
        );
        assert_eq!(
            raises_of(&cpp, "engine.raise(", "(Event::Never)"),
            0,
            "an element after the send\n{cpp}"
        );
    }

    /// The C11 list a refusal is emitted into emits nothing after its
    /// `return`, and neither does the `case` that list stands in: the `break`
    /// that closed it could never run. The C11 templates refuse a read-only
    /// `<assign>` at build time too, so the Go fixture holds every arm. The
    /// `<if>` whose branches all end is the end of its block, so no check of
    /// `_if_cond_failed` follows it, and the flag is read where it is declared
    /// instead; the one without `<else>` keeps its check. A delivery C11 has
    /// no route for — a BasicHTTP post from a `<foreach>` body — ends its
    /// block the same way. What runs is unchanged.
    #[test]
    fn c11_emits_nothing_after_an_element_that_always_ends_its_block() {
        let base = crate::find_template_base();
        let mut model = parse(ENDED_BLOCKS_SCXML);
        crate::analyzer::analyze(&mut model, "");
        let output = generate_c11(&model, &base, "refusals", None).expect("c11");
        let c: String = output.files.iter().map(|(_, text)| text.as_str()).collect();

        let unreachable = unreachable_in_files(&output);
        assert!(
            unreachable.is_empty(),
            "statements after a terminating statement: {unreachable:?}\n{c}"
        );
        let raises = |spelled: &str| raises_of(&c, "evt.event =", spelled);
        assert_eq!(
            raises("_EVENT_NEVER;"),
            0,
            "an element after a refusal\n{c}"
        );
        assert_eq!(raises("_EVENT_FIRST;"), 1, "an element before one\n{c}");
        assert_eq!(
            raises("_EVENT_KEPT;"),
            1,
            "after an <if> without <else>\n{c}"
        );
        assert_eq!(raises("_EVENT_LOOPED;"), 1, "after a <foreach>\n{c}");

        // Each refusal is still written: the eight `<send>`s, and the six
        // `<assign>`s to a read-only location.
        assert_eq!(
            c.matches(": <send event=\"x\"").count(),
            8,
            "each refused <send> is still written\n{c}"
        );
        assert_eq!(
            c.matches("\"<assign> has an invalid or read-only location '")
                .count(),
            6,
            "each refused <assign> still raises\n{c}"
        );
        assert_eq!(c.matches("bool _if_cond_failed = false;").count(), 2, "{c}");
        assert_eq!(c.matches("if (_if_cond_failed) {").count(), 1, "{c}");
        assert_eq!(c.matches("(void)_if_cond_failed;").count(), 1, "{c}");

        let no_route = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
       datamodel="ecmascript" name="no_route" initial="s0">
  <datamodel>
    <data id="items" expr="[1, 2]"/>
  </datamodel>
  <state id="s0">
    <onentry>
      <foreach array="items" item="item">
        <send event="x" type="http://www.w3.org/TR/scxml/#BasicHTTPEventProcessor"
              target="http://localhost:1/"/>
        <raise event="never"/>
      </foreach>
      <raise event="looped"/>
    </onentry>
  </state>
</scxml>"##;
        let mut model = parse(no_route);
        crate::analyzer::analyze(&mut model, "");
        let output = generate_c11(&model, &base, "no_route", None).expect("c11");
        let c: String = output.files.iter().map(|(_, text)| text.as_str()).collect();
        let unreachable = unreachable_in_files(&output);
        assert!(
            unreachable.is_empty(),
            "statements after a terminating statement: {unreachable:?}\n{c}"
        );
        assert!(
            c.contains("a combination of attributes this backend cannot emit"),
            "the send still raises\n{c}"
        );
        let raises = |spelled: &str| raises_of(&c, "evt.event =", spelled);
        assert_eq!(raises("_EVENT_NEVER;"), 0, "an element after the send\n{c}");
        assert_eq!(raises("_EVENT_LOOPED;"), 1, "after the <foreach>\n{c}");
    }

    /// `docs/SCE_ACCEPTED_SUBSET.md` §2.12 is the surface a consumer reads to
    /// learn which engines honour the §6.4.1 raise, and nothing was reading
    /// it. The table shipped claiming five AOT backends refuse the document
    /// while the generator lowered the raise on all six, and every suite
    /// stayed green: a doc-as-contract with no test is prose.
    #[test]
    fn accepted_subset_2_12_documents_every_lowering_backend() {
        const DOC: &str = include_str!("../../docs/SCE_ACCEPTED_SUBSET.md");

        // The label §2.12's AOT row uses for a backend. Exhaustive on
        // purpose: a seventh backend does not compile here until someone
        // decides what the accepted-subset table calls it.
        fn label(language: Language) -> &'static str {
            match language {
                Language::Cpp => "C++",
                Language::Rust => "Rust",
                Language::Kotlin => "Kotlin",
                Language::Go => "Go",
                Language::Python => "Python",
                Language::C11 => "C11",
                Language::Swift => "Swift",
            }
        }

        let section = DOC
            .split("### §2.12 ")
            .nth(1)
            .expect("§2.12 heading present in the accepted-subset doc")
            .split("\n### ")
            .next()
            .expect("§2.12 section body");

        let aot_rows: Vec<&str> = section
            .lines()
            .filter(|l| l.trim_start().starts_with("| AOT"))
            .collect();
        assert_eq!(
            aot_rows.len(),
            1,
            "§2.12 must describe one AOT behaviour rather than splitting the \
             backends across rows — they all lower the same raise. Rows: {aot_rows:?}"
        );

        for language in
            crate::forge::codegen_matrix::emitting(crate::forge::model::ForgeKind::Statechart)
        {
            assert!(
                aot_rows[0].contains(label(language)),
                "§2.12's AOT row does not name {}, yet the generator lowers the \
                 §6.4.1 raise there (see \
                 `every_backend_lowers_error_execution_for_unsupported_invoke`). Row: {}",
                label(language),
                aot_rows[0]
            );
        }

        // The §6.4.1 construct, a type no processor implements, is what the
        // section's own text describes before its first subsection. The
        // subsections (`--host-invoker TYPE`, the typed interface) describe
        // SCE extensions a lane may refuse by name, which are not valid SCXML
        // that the refusal would reject.
        let unsupported_type = section
            .split("\n#### ")
            .next()
            .expect("§2.12 text before its first subsection");
        assert!(
            !unsupported_type.contains("unsupported-feature"),
            "§2.12 still documents a `generate/unsupported-feature` refusal of an \
             unsupported invoke type. §6.4.1 assigns the construct a meaning \
             instead of declaring it malformed, so refusing it at build time \
             refuses valid SCXML"
        );
    }

    /// `postprocess_cpp_policy_methods` must not index a line by byte offset.
    ///
    /// The base-indent strip used `raw_line[..4]` while `4` counted BYTES, so a
    /// line whose 4th byte fell inside a multi-byte character panicked with
    /// "not a char boundary". `§scxml-<id>` citations put `§` at bytes 3..5 of
    /// `// §…`, and templates carry those citations, so this crashed real
    /// codegen rather than a synthetic input. Each case below has a multi-byte
    /// character straddling the byte-4 boundary at a different indent depth.
    #[test]
    fn postprocess_cpp_policy_methods_handles_multibyte_at_indent_boundary() {
        for line in [
            "// §scxml-6.4.1 autoforward",    // § at bytes 3..5, no base indent
            "    // §scxml-3.13 transitions", // base indent present, § later
            "/* §scxml-5.10 */",              // § at bytes 3..5, block comment
            "   §scxml-4.6",                  // 3 spaces then multi-byte
        ] {
            let out = postprocess_cpp_policy_methods(line);
            assert!(
                out.contains("scxml-"),
                "citation text must survive postprocessing: {line:?} -> {out:?}"
            );
        }
    }

    /// docs/adr/0236, D1: the policy's methods are written in its class body, at
    /// the class body's indent, a line an action template wrote at column 0
    /// re-indented to its braces, and a directive between two methods kept at
    /// column 0.
    #[test]
    fn the_policy_methods_are_written_at_the_class_bodys_indent() {
        let out = postprocess_cpp_policy_methods(
            "    void f() {\nx();\n    }\n#line 3 \"a.scxml\"\n    void g() {}\n",
        );
        assert_eq!(
            out,
            "    void f() {\n        x();\n    }\n#line 3 \"a.scxml\"\n    void g() {}\n"
        );
    }

    // ── Language enum / FromStr drift guards ────────────────────
    //
    // RFC §synth-5-J-1 (downstream consumer, M1 foundation): the C11 enum
    // variant was added without a working emitter. These tests pin the
    // boundary contract so future edits cannot silently drop "c11"/"c"
    // recognition (which would silently route C11 callers to
    // UnknownLanguage at the CLI) and so the M2+ vertical slice has a
    // signal when adding a real C11 generator path.

    #[test]
    fn language_fromstr_accepts_c11_and_c_aliases() {
        use std::str::FromStr;
        assert_eq!(Language::from_str("c11").unwrap(), Language::C11);
        assert_eq!(Language::from_str("c").unwrap(), Language::C11);
    }

    #[test]
    fn language_fromstr_rejects_unknown_strings() {
        use std::str::FromStr;
        assert!(Language::from_str("c99").is_err());
        assert!(Language::from_str("C11").is_err()); // case-sensitive, matches prior precedent
        assert!(Language::from_str("").is_err());
    }

    #[test]
    fn language_c11_distinct_from_other_variants() {
        // Distinct enum membership is the reason to add the variant
        // before the emitter exists — matches gain a pinned arm so M2+
        // implementation changes are visible in diff review.
        assert_ne!(Language::C11, Language::Cpp);
        assert_ne!(Language::C11, Language::Rust);
        assert_ne!(Language::C11, Language::Kotlin);
        assert_ne!(Language::C11, Language::Go);
        assert_ne!(Language::C11, Language::Python);
    }

    /// The tests below asserted the OPPOSITE until the Mesh request joined
    /// §mesh-19's host route: that Rust, Kotlin, Go and C11 each refused
    /// this document with `generate/unsupported-feature`. Re-aimed, as the
    /// native-action tests further down were, at what is true at THIS
    /// layer: with an empty template list the document reaches each
    /// backend's emitter, and whatever stops it there is about a missing
    /// template, never about the construct. The positive half, with real
    /// templates, is `sce-build/tests/mesh_rpc_backend_contract.rs`.
    #[test]
    fn rust_generate_reaches_the_emitter_for_a_mesh_request() {
        let model = parse(MESH_RPC_SCXML);
        let err = generate_with_templates(&model, &[], false).unwrap_err();
        assert_reaches_the_emitter(err, "Rust", "sce:mesh-rpc");
    }

    #[test]
    fn kotlin_generate_reaches_the_emitter_for_a_mesh_request() {
        let model = parse(MESH_RPC_SCXML);
        let err = generate_kotlin_with_templates(&model, &[], None).unwrap_err();
        assert_reaches_the_emitter(err, "Kotlin", "sce:mesh-rpc");
    }

    #[test]
    fn go_generate_reaches_the_emitter_for_a_mesh_request() {
        let model = parse(MESH_RPC_SCXML);
        let err = generate_go_with_templates(&model, &[]).unwrap_err();
        assert_reaches_the_emitter(err, "Go", "sce:mesh-rpc");
    }

    #[test]
    fn python_generate_reaches_the_emitter_for_a_mesh_request() {
        let model = parse(MESH_RPC_SCXML);
        let err = generate_python_with_templates(&model, &[]).unwrap_err();
        assert_reaches_the_emitter(err, "Python", "sce:mesh-rpc");
    }

    #[test]
    fn c11_generate_reaches_the_emitter_for_a_mesh_request() {
        let model = parse(MESH_RPC_SCXML);
        match generate_c11_with_templates(&model, &[], "fixture") {
            Ok(_) => panic!("an empty template list cannot produce output"),
            Err(e) => assert_reaches_the_emitter(e, "C11", "sce:mesh-rpc"),
        }
    }

    /// Every backend serves a Mesh request by exactly one route: a generated
    /// router (`templates/mesh/<lang>/`) or the host's (the request lowered
    /// to a host-served invoke). Neither is the silent drop the retired gate
    /// refused; both is a request two routers would each think is theirs.
    #[test]
    fn every_backend_serves_a_mesh_request_by_exactly_one_route() {
        let model = parse(MESH_RPC_SCXML);
        let (mut generated, mut hosted) = (0usize, 0usize);
        for &language in Language::ALL {
            let arm = language.feature_tree_subdir();
            let router_tree = mesh_templates_exist_for(language);
            let host = crate::host_processor_analyzer::routes_mesh_through_host(language);
            assert!(
                router_tree != host,
                "{language:?}: templates/mesh/{arm}/ present = {router_tree}, host route = \
                 {host} — a Mesh request needs exactly one router"
            );
            let lowered = crate::host_processor_analyzer::lower_mesh(&model, language);
            assert_eq!(
                lowered.has_mesh_rpc_invoke(),
                router_tree,
                "{language:?}: a Mesh request must reach the templates as one only where a \
                 generated router takes it"
            );
            generated += usize::from(router_tree);
            hosted += usize::from(host);
        }
        // Both bounds, because either side alone makes the partition vacuous.
        assert!(
            generated >= 1,
            "no backend has a generated router — this case read nothing"
        );
        assert!(
            hosted >= 1,
            "no backend routes through the host — this case read nothing"
        );
    }

    // §scxml-G-7 `<sce:action>` is lowered by EVERY backend. A no-argument
    // action needs no schema, so the document parses without an
    // `<sce:import>`.
    const NATIVE_ACTION_SCXML: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="s">
  <state id="s"><transition event="e" target="s"><sce:action name="do_effect" effect="notice"/></transition></state>
</scxml>"##;

    /// The five tests below asserted the OPPOSITE until 2026-08-24: that C++,
    /// Kotlin, Go, Python and C11 each refused this document with
    /// `generate/unsupported-feature`. That refusal was backend coverage
    /// rather than a design constraint, and retiring it left five tests whose
    /// whole subject was the gap — the shape that keeps reading as a pass
    /// while measuring nothing.
    ///
    /// So they are re-aimed at what is still true at THIS layer. These
    /// entry points are handed an EMPTY template list, so the furthest they
    /// can get is template loading — and that is exactly the assertion: the
    /// document reaches each backend's emitter, and whatever stops it there
    /// is about a missing template, never about the construct. The positive
    /// half, with real templates, is
    /// `sce-build/tests/native_action_backend_parity.rs`.
    fn assert_reaches_the_emitter(err: GenerateError, lang: &str, construct: &str) {
        match err {
            // Template loading is as far as an empty template list goes.
            GenerateError::TemplateLoad(_) | GenerateError::TemplateRender(_) => {}
            GenerateError::UnsupportedFeature { detail: msg, .. } if msg.contains(construct) => {
                panic!(
                    "{lang} still refuses {construct} as an unsupported feature. That \
                 refusal was retired when every backend grew a path for it; a refusal \
                 here means one of them lost it: {msg}"
                )
            }
            other => panic!(
                "{lang}: expected to reach template loading, got {other:?} — the \
                 document stopped somewhere before the emitter"
            ),
        }
    }

    #[test]
    fn cpp_generate_reaches_the_emitter_for_a_native_action() {
        let model = parse(NATIVE_ACTION_SCXML);
        // `GeneratedOutput` is not `Debug`, so match rather than `unwrap_err`.
        match generate_cpp_with_templates(&model, &[], "fixture") {
            Ok(_) => panic!("an empty template list cannot produce output"),
            Err(e) => assert_reaches_the_emitter(e, "C++", "sce:action"),
        }
    }

    #[test]
    fn kotlin_generate_reaches_the_emitter_for_a_native_action() {
        let model = parse(NATIVE_ACTION_SCXML);
        let err = generate_kotlin_with_templates(&model, &[], None).unwrap_err();
        assert_reaches_the_emitter(err, "Kotlin", "sce:action");
    }

    #[test]
    fn go_generate_reaches_the_emitter_for_a_native_action() {
        let model = parse(NATIVE_ACTION_SCXML);
        let err = generate_go_with_templates(&model, &[]).unwrap_err();
        assert_reaches_the_emitter(err, "Go", "sce:action");
    }

    #[test]
    fn python_generate_reaches_the_emitter_for_a_native_action() {
        let model = parse(NATIVE_ACTION_SCXML);
        let err = generate_python_with_templates(&model, &[]).unwrap_err();
        assert_reaches_the_emitter(err, "Python", "sce:action");
    }

    #[test]
    fn c11_generate_reaches_the_emitter_for_a_native_action() {
        let model = parse(NATIVE_ACTION_SCXML);
        match generate_c11_with_templates(&model, &[], "fixture") {
            Ok(_) => panic!("an empty template list cannot produce output"),
            Err(e) => assert_reaches_the_emitter(e, "C11", "sce:action"),
        }
    }

    /// SCE_MESH.md §14 rule 12 / §16.5 shape assertion. With the
    /// semantic payload landed, the C++ codegen output diverges by
    /// role — Root emits a `ParallelCompletionTracker` member and
    /// `onParallelRegionDone` dispatch method; NonRoot emits a
    /// `sendParallelRegionDone` method with a wire-21 envelope
    /// constructor; SinglePartition (empty role map or absent
    /// partition_context) asks the engine's own isInFinalState.
    ///
    /// The P0 byte-identical carve-out has retired — `partition_context_present`
    /// alone (role map empty) still reproduces the pre-mesh output
    /// because `parallel_final.jinja2` falls through to the
    /// SinglePartition branch, but toggling a Role per-`<parallel>`
    /// in `partition_parallel_roles` intentionally perturbs the
    /// generated SM.
    const PARALLEL_FINAL_SCXML: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
       datamodel="null" name="pf_fixture" initial="root">
  <parallel id="root">
    <state id="left" initial="left_run">
      <state id="left_run">
        <transition event="finish_left" target="left_done"/>
      </state>
      <final id="left_done"/>
    </state>
    <state id="right" initial="right_run">
      <state id="right_run">
        <transition event="finish_right" target="right_done"/>
      </state>
      <final id="right_done"/>
    </state>
  </parallel>
</scxml>"##;

    fn render_with_role(role: Option<crate::model::PartitionRole>) -> String {
        let mut model = parse(PARALLEL_FINAL_SCXML);
        crate::analyzer::analyze(&mut model, "pf_fixture.scxml");
        if let Some(role) = role {
            model.partition_context_present = true;
            model
                .partition_parallel_roles
                .insert("root".to_string(), role);
        }
        let template_dir = Path::new(crate::PACKAGE_DIR)
            .parent()
            .expect("workspace root")
            .join("tools")
            .join("codegen")
            .join("templates");
        let out = generate_cpp(&model, &template_dir, "pf_fixture", None).expect("render");
        out.files
            .into_iter()
            .map(|(_, body)| body)
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Variant of [`PARALLEL_FINAL_SCXML`] that adds an
    /// `error.communication` handler so the §16.5 L3500 barrier-
    /// timeout runtime can emit without tripping
    /// [`reject_barrier_timeout_without_handler`]. The transition
    /// target (`timeout_failed`) is a dedicated final state so the
    /// raise path is authoring-observable in E2E tests too.
    const PARALLEL_FINAL_WITH_TIMEOUT_HANDLER_SCXML: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
       datamodel="null" name="pf_fixture" initial="root">
  <parallel id="root">
    <state id="left" initial="left_run">
      <state id="left_run">
        <transition event="finish_left" target="left_done"/>
      </state>
      <final id="left_done"/>
    </state>
    <state id="right" initial="right_run">
      <state id="right_run">
        <transition event="finish_right" target="right_done"/>
      </state>
      <final id="right_done"/>
    </state>
    <transition event="error.communication" target="timeout_failed"/>
  </parallel>
  <final id="timeout_failed"/>
</scxml>"##;

    fn render_root_with_barrier_timeout(timeout_ms: Option<u32>) -> String {
        let mut model = parse(PARALLEL_FINAL_WITH_TIMEOUT_HANDLER_SCXML);
        crate::analyzer::analyze(&mut model, "pf_fixture.scxml");
        model.partition_context_present = true;
        model
            .partition_parallel_roles
            .insert("root".to_string(), crate::model::PartitionRole::Root);
        if let Some(ms) = timeout_ms {
            model
                .partition_barrier_timeouts
                .insert("root".to_string(), ms);
        }
        let template_dir = Path::new(crate::PACKAGE_DIR)
            .parent()
            .expect("workspace root")
            .join("tools")
            .join("codegen")
            .join("templates");
        let out = generate_cpp(&model, &template_dir, "pf_fixture", None).expect("render");
        out.files
            .into_iter()
            .map(|(_, body)| body)
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn partition_role_root_emits_tracker_and_handlers() {
        let body = render_with_role(Some(crate::model::PartitionRole::Root));
        assert!(
            body.contains("tracker_root_"),
            "Root role must emit ParallelCompletionTracker member `tracker_root_`; body was:\n{body}"
        );
        assert!(
            body.contains("onParallelRegionDone"),
            "Root role must emit the `onParallelRegionDone` wire-21 receiver method"
        );
        // §16.5 wire-21 typed envelope — receiver dispatches on the typed
        // `env.parallel_id` / `env.region_id` (CBOR keys 16/17) without
        // string concat/split. The earlier `subject = "pid/rid"` +
        // `subject.find('/')` + `substr` path is retired.
        assert!(
            body.contains("env.parallel_id.has_value()") && body.contains("env.region_id.has_value()"),
            "Root wire-21 receiver must gate on both typed optional fields `parallel_id` and `region_id`; body was:\n{body}"
        );
        assert!(
            !body.contains("env.subject.has_value()"),
            "Root wire-21 receiver must not read `env.subject` — migrated to typed fields (§16.5)"
        );
        assert!(
            !body.contains("subject.find('/')") && !body.contains("subject.substr"),
            "Root wire-21 receiver must not string-parse a `subject` field — dispatch is on typed fields"
        );
        // §16.5 dispatch path: `parallel_final.jinja2` calls
        // `engine.triggerParallelRegionLocalComplete(parallel_id, region_id)`
        // (a base StaticExecutionEngine method); the SM ctor's
        // `setParallelRegionLocalCompleteCallback` closure routes that
        // through `tracker_<pid>_.onLocalRegionComplete(region_id)`.
        // Asserting both call sites pins the full dispatch path.
        assert!(
            body.contains("triggerParallelRegionLocalComplete(\"root\", \"left\")"),
            "Root region-final branch must dispatch via `engine.triggerParallelRegionLocalComplete`; body was:\n{body}"
        );
        assert!(
            body.contains("setParallelRegionLocalCompleteCallback"),
            "Root SM ctor must install the local-complete callback on the base via `setParallelRegionLocalCompleteCallback`"
        );
        assert!(
            body.contains("tracker_root_.onLocalRegionComplete(region_id)"),
            "Root SM ctor closure must terminate the dispatch in `tracker_root_.onLocalRegionComplete(region_id)`"
        );
        assert!(
            !body.contains("sendParallelRegionDone"),
            "Root role must NOT emit the non-root sender hook — the region is local"
        );
    }

    #[test]
    fn partition_role_non_root_emits_wire21_sender_only() {
        let body = render_with_role(Some(crate::model::PartitionRole::NonRoot));
        assert!(
            body.contains("sendParallelRegionDone"),
            "NonRoot role must emit the `sendParallelRegionDone` wire-21 sender method"
        );
        assert!(
            body.contains("PatternKind::ParallelRegionDone"),
            "NonRoot sender body must construct the wire-21 envelope"
        );
        // §16.5 wire-21 typed envelope — sender assigns BOTH typed fields
        // (`env.parallel_id`, `env.region_id`) on every outbound, replacing
        // the earlier `env.subject = parallel_id + "/" + region_id` concat.
        assert!(
            body.contains("env.parallel_id = parallel_id"),
            "NonRoot sender must set typed `env.parallel_id` on the wire-21 envelope; body was:\n{body}"
        );
        assert!(
            body.contains("env.region_id = region_id"),
            "NonRoot sender must set typed `env.region_id` on the wire-21 envelope"
        );
        assert!(
            !body.contains("env.subject = parallel_id"),
            "NonRoot sender must not populate `env.subject` for wire-21 — migrated to typed fields (§16.5)"
        );
        // §16.5 dispatch path mirrors the Root assertions: the
        // `parallel_final.jinja2` body calls
        // `engine.triggerParallelRegionRemoteSend(parallel_id, region_id, donedata)`,
        // and the SM ctor's `setParallelRegionRemoteSendCallback`
        // closure terminates the dispatch in `sendParallelRegionDone`.
        assert!(
            body.contains("triggerParallelRegionRemoteSend"),
            "NonRoot region-final branch must dispatch via `engine.triggerParallelRegionRemoteSend`; body was:\n{body}"
        );
        assert!(
            body.contains("setParallelRegionRemoteSendCallback"),
            "NonRoot SM ctor must install the remote-send callback on the base via `setParallelRegionRemoteSendCallback`"
        );
        assert!(
            !body.contains("tracker_root_"),
            "NonRoot role must NOT emit a tracker — aggregation is the root's job"
        );
        assert!(
            !body.contains("onParallelRegionDone"),
            "NonRoot role must NOT emit the receiver hook — envelopes land on the root"
        );
        assert!(
            !body.contains("engineRun_.isInFinalState(ENGINE_TABLES, "),
            "NonRoot must not ask for the completion itself: its root does"
        );
    }

    #[test]
    fn partition_context_absent_falls_back_to_single_partition() {
        // `partition_context_present=false` → template's outer `{% if %}`
        // does not include the delegate; single-partition AOT path is
        // byte-identical to pre-mesh legacy.
        let body = render_with_role(None);
        assert!(
            body.contains("engineRun_.isInFinalState(ENGINE_TABLES, "),
            "A machine with no partition asks the engine for the completion itself"
        );
        assert!(
            !body.contains("tracker_root_"),
            "Default path must not emit mesh tracker members"
        );
        assert!(
            !body.contains("sendParallelRegionDone"),
            "Default path must not emit mesh sender hooks"
        );
    }

    #[test]
    fn partition_role_single_partition_preserves_legacy_path() {
        // A partitioned machine whose `<parallel>` lives entirely in one
        // partition (SinglePartition role) asks the engine for the completion itself.
        let body = render_with_role(Some(crate::model::PartitionRole::SinglePartition));
        assert!(
            body.contains("engineRun_.isInFinalState(ENGINE_TABLES, "),
            "SinglePartition role asks the engine for the completion itself"
        );
        assert!(
            !body.contains("tracker_root_"),
            "SinglePartition role must not emit mesh tracker members"
        );
    }

    // ── §16.5 L3500 barrier-timeout shape + observability gate ───

    #[test]
    fn partition_barrier_timeout_absent_emits_no_timer_machinery() {
        // Root role without `partition_barrier_timeouts` ⇒ W3C
        // normative infinity ⇒ no TimerHooks, no scheduler call,
        // no `parallelBarrierTimeout` string.
        let body = render_root_with_barrier_timeout(None);
        assert!(
            body.contains("tracker_root_"),
            "Root role must still emit the tracker member"
        );
        assert!(
            !body.contains("TimerHooks"),
            "infinity (no barrier_timeout_ms) must not emit `TimerHooks`; body was:\n{body}"
        );
        assert!(
            !body.contains("ParallelBarrierTimeout"),
            "infinity must not emit the §16.7 row 6 ReasonCode raise path"
        );
        assert!(
            !body.contains("__sce_barrier_timeout_"),
            "infinity must not emit the deterministic timer send-id constant"
        );
    }

    #[test]
    fn partition_barrier_timeout_present_emits_timer_hooks_and_raise() {
        // Root role with a finite `barrier_timeout_ms` ⇒ TimerHooks
        // block populated, arm/cancel call through `scheduleEvent` /
        // `cancelEvent` with the deterministic send-id, payload shaped
        // by `CommunicationError::toJsonBytes`.
        let body = render_root_with_barrier_timeout(Some(3500));
        assert!(
            body.contains("ParallelCompletionTracker::TimerHooks"),
            "finite barrier_timeout_ms must emit the TimerHooks aggregate; body was:\n{body}"
        );
        assert!(
            body.contains("ReasonCode::ParallelBarrierTimeout"),
            "finite barrier_timeout_ms must pin the §16.7 row 6 ReasonCode raise path"
        );
        assert!(
            body.contains("__sce_barrier_timeout_root"),
            "arm/cancel must route through a deterministic per-parallel send-id"
        );
        assert!(
            body.contains("CommunicationError"),
            "JSON payload must be shaped via CommunicationError::toJsonBytes"
        );
        assert!(
            body.contains("PolicyType::Event::Error_communication"),
            "timer-fire event must be the W3C-bridged Event::Error_communication"
        );
        assert!(
            body.contains("Error_communication") && body.contains("scheduleEvent"),
            "arm callback must call the base engine's scheduleEvent with the error event"
        );
        assert!(
            body.contains("3500"),
            "timeout_ms must be baked in verbatim from deploy.yaml"
        );
    }

    #[test]
    fn partition_barrier_timeout_without_error_handler_rejects() {
        // Same fixture but WITHOUT the `error.communication` transition
        // — codegen must refuse so the silent-broken observability
        // gap (`feedback_silently_broken_hooks`) is closed at build
        // time instead of as a mysterious no-op at runtime.
        let mut model = parse(PARALLEL_FINAL_SCXML);
        crate::analyzer::analyze(&mut model, "pf_fixture.scxml");
        model.partition_context_present = true;
        model
            .partition_parallel_roles
            .insert("root".to_string(), crate::model::PartitionRole::Root);
        model
            .partition_barrier_timeouts
            .insert("root".to_string(), 1000);
        let template_dir = Path::new(crate::PACKAGE_DIR)
            .parent()
            .expect("workspace root")
            .join("tools")
            .join("codegen")
            .join("templates");
        let res = generate_cpp(&model, &template_dir, "pf_fixture", None);
        let err = match res {
            Ok(_) => panic!("barrier_timeout_ms without error.communication handler must reject"),
            Err(e) => e,
        };
        match err {
            GenerateError::UnsupportedFeature { detail: msg, .. } => {
                assert!(
                    msg.contains("barrier_timeout_ms"),
                    "msg cites the knob: {msg}"
                );
                assert!(
                    msg.contains("error.communication"),
                    "msg names the missing handler: {msg}"
                );
                assert!(
                    msg.contains("parallelBarrierTimeout"),
                    "msg names §16.7 row 6 reason: {msg}"
                );
                // Machine name is whatever the test parser assigned via
                // `parse_string(..., "brake")`; the assertion only cares
                // that SOME machine identifier is surfaced.
                assert!(
                    msg.contains("machine"),
                    "msg names the compiled machine: {msg}"
                );
                assert!(msg.contains("root"), "msg names the parallel id: {msg}");
            }
            other => panic!("expected UnsupportedFeature, got {other:?}"),
        }
    }

    #[test]
    fn machine_liveliness_without_error_handler_rejects() {
        // Symmetric to `partition_barrier_timeout_without_error_handler_rejects`
        // for the §16.4 / §16.7 liveness raise paths. `machine_liveliness_opt_in=true`
        // with no `<transition event="error.communication">` in the SCXML
        // must be refused at codegen — the `feedback_silently_broken_hooks`
        // gate covers both row 8 (`peerPartitioned`, non-partitioned) and
        // row 13 (`regionPartitioned`, partitioned) because both rows
        // surface through `error.communication` and share the same
        // silent-broken failure mode. Partitioned and non-partitioned
        // fixtures both probed so the gate is never dead for either axis.
        for &(context_present, label) in &[(true, "partitioned"), (false, "non-partitioned")] {
            let mut model = parse(PARALLEL_FINAL_SCXML);
            crate::analyzer::analyze(&mut model, "pf_fixture.scxml");
            model.partition_context_present = context_present;
            if context_present {
                model
                    .partition_parallel_roles
                    .insert("root".to_string(), crate::model::PartitionRole::Root);
            }
            model.machine_liveliness_opt_in = true;
            let template_dir = Path::new(crate::PACKAGE_DIR)
                .parent()
                .expect("workspace root")
                .join("tools")
                .join("codegen")
                .join("templates");
            let res = generate_cpp(&model, &template_dir, "pf_fixture", None);
            let err = match res {
                Ok(_) => panic!(
                    "machine_liveliness_opt_in without error.communication handler must reject \
                     ({label})"
                ),
                Err(e) => e,
            };
            match err {
                GenerateError::UnsupportedFeature { detail: msg, .. } => {
                    assert!(
                        msg.contains("liveliness"),
                        "{label}: msg cites the knob: {msg}"
                    );
                    assert!(
                        msg.contains("error.communication"),
                        "{label}: msg names the missing handler: {msg}"
                    );
                    // Gate speaks for both rows; pin both reason codes so
                    // a future narrowing (e.g. re-splitting the gate) has
                    // to update the test intentionally rather than drift.
                    assert!(
                        msg.contains("peerPartitioned"),
                        "{label}: msg names §16.7 row 8 reason: {msg}"
                    );
                    assert!(
                        msg.contains("regionPartitioned"),
                        "{label}: msg names §16.7 row 13 reason: {msg}"
                    );
                    // Machine name is whatever `<scxml name=...>` carries
                    // in PARALLEL_FINAL_SCXML — the assertion only pins
                    // that SOME machine identifier is surfaced, not the
                    // exact string.
                    assert!(
                        msg.contains("machine"),
                        "{label}: msg names the compiled machine: {msg}"
                    );
                }
                other => panic!("{label}: expected UnsupportedFeature, got {other:?}"),
            }
        }
    }

    /// Models without mesh-rpc invokes must NOT be rejected — the gate
    /// is feature-specific, not a blanket non-C++ block.
    #[test]
    fn rust_generate_accepts_plain_scxml() {
        let plain = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
       datamodel="null" name="plain" initial="s">
  <state id="s"><transition event="e" target="s2"/></state>
  <state id="s2"/>
</scxml>"##;
        let model = parse(plain);
        // We only care that the gate doesn't reject; the actual
        // template render needs the full template set, which this
        // unit test deliberately omits to keep it focused. The gate
        // runs FIRST, so its early-return on Ok(()) lets the call
        // proceed to the (failing-without-templates) render path —
        // any error here other than UnsupportedFeature proves the
        // gate is not the blocker.
        let templates: &[(&str, &str)] = &[];
        // Anything other than UnsupportedFeature (Ok / template error / etc.)
        // means the gate let the model through, which is the contract.
        if let Err(GenerateError::UnsupportedFeature { .. }) =
            generate_with_templates(&model, templates, false)
        {
            panic!("plain SCXML must not trip the mesh-rpc gate")
        }
    }

    /// A `<send>` `<param>` whose `expr` is a quoted string literal, on a
    /// machine that emits no script engine. Both the immediate and the
    /// delayed send path carry a params block, and each had its own copy
    /// of the emission, so both are exercised here.
    const STATIC_PARAM_SCXML: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
       datamodel="ecmascript" name="sp_fixture" initial="idle">
  <state id="idle">
    <onentry>
      <send event="now.fired">
        <param name="corner" expr="'front_left'"/>
      </send>
      <send event="later.fired" delay="10ms">
        <param name="wheel" expr="'rear_right'"/>
      </send>
    </onentry>
    <transition event="now.fired" target="done"/>
    <transition event="later.fired" target="done"/>
  </state>
  <final id="done"/>
</scxml>"##;

    /// A static string literal `<param>` must be emitted as its value.
    ///
    /// The regression it guards: with no script engine on the machine,
    /// both params blocks pasted `expr` verbatim into
    /// `std::to_string(...)`, so `expr="'front_left'"` became
    /// `std::to_string('front_left')` — a C++ multi-character literal.
    /// That is a *number* (`'42'` is 13362), and for a literal longer
    /// than an `int` it is "character constant too long for its type",
    /// which `-Werror` rejects outright. Four sibling param blocks in
    /// `send.jinja2` already read `static_value`; these two did not.
    ///
    /// Asserted at the render layer rather than only through the DDS pool
    /// runtime test that found it, because that test needs CycloneDDS and
    /// this path has nothing to do with any transport.
    #[test]
    fn static_literal_send_param_emits_its_value_not_a_char_literal() {
        let mut model = parse(STATIC_PARAM_SCXML);
        crate::analyzer::analyze(&mut model, "sp_fixture.scxml");
        assert!(
            !model.needs_script_engine,
            "fixture precondition: a static-literal param must not pull in the script \
             engine, or the branch under test is not the one being rendered"
        );
        let template_dir = Path::new(crate::PACKAGE_DIR)
            .parent()
            .expect("workspace root")
            .join("tools")
            .join("codegen")
            .join("templates");
        let out = generate_cpp(&model, &template_dir, "sp_fixture", None).expect("render");
        let body = out
            .files
            .into_iter()
            .map(|(_, body)| body)
            .collect::<Vec<_>>()
            .join("\n");

        assert!(
            body.contains(r#"params["corner"].push_back("front_left")"#),
            "the immediate send's static literal param must emit its value; body was:\n{body}"
        );
        assert!(
            body.contains(r#"params["wheel"].push_back("rear_right")"#),
            "the delayed send's static literal param must emit its value; body was:\n{body}"
        );
        // The shape of the defect, independent of which param tripped it:
        // no `<send>` param value may reach C++ inside a character
        // literal, whatever the emission around it looks like.
        assert!(
            !body.contains("std::to_string('"),
            "a param expr was pasted into a C++ character literal; body was:\n{body}"
        );
    }

    /// Every dynamic `<send>` attribute must force the script engine.
    ///
    /// `send.jinja2` renders each of these attributes through the engine
    /// and leaves a `#error` on the other side of the branch, because the
    /// alternative — pasting the author's SCXML expression into C++ — is
    /// what made the static-literal `<param>` above emit a character
    /// literal. Those `#error`s are only correct while this invariant
    /// holds, so the invariant is asserted here rather than assumed:
    /// `send_has_dynamic_attr` names the same six attributes, and a
    /// future exemption (the shape the `<param>` path took, via
    /// `is_static_literal`) would turn a `#error` into a build break on
    /// valid input.
    #[test]
    fn every_dynamic_send_attribute_forces_the_script_engine() {
        // `contentexpr` is the sixth attribute `send_has_dynamic_attr`
        // names; it has no C++ paste site, so the five with one are
        // covered here and `idlocation` rides along as an attribute
        // rather than an expression.
        for (label, attrs) in [
            (
                "typeexpr",
                r#"typeexpr="'http://www.w3.org/TR/scxml/#SCXMLEventProcessor'" event="e.x""#,
            ),
            ("targetexpr", r#"targetexpr="'#_internal'" event="e.x""#),
            ("delayexpr", r#"delayexpr="'10ms'" event="e.x""#),
            ("eventexpr", r#"eventexpr="'e.x'""#),
            ("idlocation", r#"event="e.x" idlocation="slot""#),
        ] {
            let doc = format!(
                r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0"
       datamodel="ecmascript" name="dyn_fixture" initial="idle">
  <state id="idle">
    <onentry><send {attrs}/></onentry>
    <transition event="e.x" target="done"/>
  </state>
  <final id="done"/>
</scxml>"##
            );
            let mut model = parse(&doc);
            crate::analyzer::analyze(&mut model, "dyn_fixture.scxml");
            assert!(
                model.needs_script_engine,
                "`{label}` did not force the script engine — send.jinja2's `#error` for it \
                 would now fire on valid input"
            );
        }
    }

    const FUNCTION_DOCUMENT: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:transition-function="emit" version="1.0" initial="idle" name="lamp" datamodel="null">
  <state id="idle"><transition event="on" target="lit"/></state>
  <state id="lit"><transition event="off.hard" target="done"/><transition event="off" target="idle"/></state>
  <final id="done"/>
</scxml>"#;

    fn transition_function_model(declared: bool, with_value: bool) -> SCXMLModel {
        let text = if declared {
            FUNCTION_DOCUMENT.to_string()
        } else {
            FUNCTION_DOCUMENT.replace(r#"sce:transition-function="emit""#, "")
        };
        let mut model = SCXMLParser::new()
            .parse_string(&text, "lamp")
            .expect("parse");
        crate::analyzer::analyze(&mut model, "lamp.scxml");
        if with_value {
            model.emitted_transition_function = Some(crate::model::EmittedTransitionFunction {
                source_hash: "ef".repeat(32),
                function: crate::model::TransitionFunction::of(&model),
            });
        }
        model
    }

    fn function_files(
        model: &SCXMLModel,
        language: Language,
    ) -> Result<Vec<(String, String)>, GenerateError> {
        named_function_files(model, language, TransitionFunctionNaming::default())
    }

    fn named_function_files(
        model: &SCXMLModel,
        language: Language,
        naming: TransitionFunctionNaming<'_>,
    ) -> Result<Vec<(String, String)>, GenerateError> {
        let templates = crate::template_registry::embedded_templates_for(language);
        transition_function_files(
            model,
            TemplateSource::Strings(&templates),
            "lamp",
            language,
            naming,
        )
    }

    /// The one file `language` writes for the lamp, and its text.
    fn the_function_file(language: Language) -> (String, String) {
        let model = transition_function_model(true, true);
        let mut files = function_files(&model, language)
            .unwrap_or_else(|e| panic!("{language:?} renders the function: {e:?}"));
        assert_eq!(files.len(), 1, "{language:?} writes one file");
        files.remove(0)
    }

    /// Every line of `expected` is in `code`, and none of `forbidden` is.
    fn holds(language: Language, code: &str, expected: &[&str], forbidden: &[&str]) {
        for line in expected {
            assert!(
                code.contains(line),
                "{language:?}: missing `{line}` in:\n{code}"
            );
        }
        for word in forbidden {
            assert!(
                !code.contains(word),
                "{language:?}: the file names `{word}`:\n{code}"
            );
        }
    }

    /// A document that declares nothing gets nothing, in every backend.
    #[test]
    fn an_undeclared_document_gets_no_transition_function() {
        let model = transition_function_model(false, false);
        for &language in Language::ALL {
            assert!(
                function_files(&model, language)
                    .expect("nothing to refuse")
                    .is_empty(),
                "{language:?}"
            );
        }
    }

    /// Every backend writes the function for a declared document where the run
    /// built the value, one file under the name the reference doc gives it,
    /// carrying the run's hash; and nothing where the run built none.
    #[test]
    fn every_backend_writes_the_function_when_the_run_built_it() {
        let without = transition_function_model(true, false);
        let hash = "ef".repeat(32);
        for language in crate::forge::codegen_matrix::emitting_in_part(
            crate::forge::model::ForgeKind::Statechart,
        ) {
            assert!(
                function_files(&without, language)
                    .expect("nothing to refuse")
                    .is_empty(),
                "{language:?} wrote a function the run built no value for"
            );
            let (name, code) = the_function_file(language);
            let expected_name = match language {
                Language::Rust => "lamp_transition_function.rs",
                Language::Cpp | Language::C11 => "lamp_transition_function.h",
                Language::Go => "lamp_transition_function/lamp_transition_function.go",
                Language::Kotlin => "lampTransitionFunction.kt",
                Language::Python => "lamp_transition_function.py",
                Language::Swift => "lamp_transition_function.swift",
            };
            assert_eq!(name, expected_name, "{language:?}");
            assert!(code.contains(&hash), "{language:?}: no hash in:\n{code}");
        }
    }

    /// Swift, which writes a statechart in part, writes the function whole: a caseless enum
    /// of its own beside the machine, in a file named for the document, so that two machines
    /// of one module never meet in a name.
    #[test]
    fn swift_writes_the_function_in_a_caseless_enum_of_its_own() {
        let declared = transition_function_model(true, true);
        let files = named_function_files(
            &declared,
            Language::Swift,
            TransitionFunctionNaming::default(),
        )
        .expect("Swift writes the function");
        assert_eq!(files.len(), 1, "one file");
        let (name, code) = &files[0];
        assert_eq!(name, "lamp_transition_function.swift");
        for needle in [
            "public enum LampTransitionFunction {",
            "public enum State: Hashable, Sendable {",
            "public enum Event: Hashable, Sendable {",
            "public static func transition(_ state: State, _ event: Event) -> State? {",
        ] {
            assert!(code.contains(needle), "no `{needle}` in:\n{code}");
        }
    }

    /// C++: a header in a namespace nested in the machine's, `constexpr`
    /// throughout, including the standard library alone.
    #[test]
    fn cpp_writes_the_function_in_a_namespace_nested_in_the_machines() {
        let (_, code) = the_function_file(Language::Cpp);
        let hash_line = format!(
            "inline constexpr std::string_view SOURCE_HASH = \"{}\";",
            "ef".repeat(32)
        );
        holds(
            Language::Cpp,
            &code,
            &[
                "namespace SCE::Generated::lamp::transition_function {",
                "enum class State {\n    Idle,\n    Lit,\n    Done,\n};",
                "enum class Event {\n    On,\n    Off_hard,\n    Off,\n};",
                "inline constexpr State INITIAL = State::Idle;",
                hash_line.as_str(),
                "    case State::Idle:\n        switch (event) {\n        case Event::On:\n            return State::Lit;",
                "        case Event::Off_hard:\n            return State::Done;",
                "        case Event::Off:\n            return State::Idle;",
                "    case State::Done:\n        return std::nullopt;",
                "return state == State::Done;",
                "    case State::Lit:\n        return Configuration{detail::CONFIGURATION_IDS.data() + 1, 1};",
                "    if (name == \"off.hard\") {\n        return Event::Off_hard;",
            ],
            &["#include \"", "SCE::Core", "SCE::Common"],
        );
        let suite = transition_function_model(true, true);
        let (_, prefixed) = named_function_files(
            &suite,
            Language::Cpp,
            TransitionFunctionNaming {
                cpp_namespace_prefix: Some("suite"),
                ..Default::default()
            },
        )
        .expect("C++ renders it")
        .remove(0);
        assert!(
            prefixed.contains("namespace SCE::Generated::suite::lamp::transition_function {"),
            "{prefixed}"
        );
    }

    /// C11: one header of `static inline` functions, every symbol under a
    /// prefix no symbol of the machine begins with, nothing allocated.
    #[test]
    fn c11_writes_the_function_under_a_prefix_of_its_own() {
        let (_, code) = the_function_file(Language::C11);
        let hash_line = format!(
            "#define LAMP_TRANSITION_FUNCTION_SOURCE_HASH \"{}\"",
            "ef".repeat(32)
        );
        holds(
            Language::C11,
            &code,
            &[
                "#ifndef SCE_GENERATED_LAMP_TRANSITION_FUNCTION_H",
                "enum lamp_transition_function_state_e {\n    LAMP_TRANSITION_FUNCTION_STATE_IDLE,\n    LAMP_TRANSITION_FUNCTION_STATE_LIT,\n    LAMP_TRANSITION_FUNCTION_STATE_DONE,\n    LAMP_TRANSITION_FUNCTION_NUM_STATES\n};",
                "    LAMP_TRANSITION_FUNCTION_EVENT_OFF_HARD,",
                "#define LAMP_TRANSITION_FUNCTION_INITIAL LAMP_TRANSITION_FUNCTION_STATE_IDLE",
                hash_line.as_str(),
                "        case LAMP_TRANSITION_FUNCTION_EVENT_OFF_HARD:\n            *next = LAMP_TRANSITION_FUNCTION_STATE_DONE;\n            return true;",
                "    case LAMP_TRANSITION_FUNCTION_STATE_DONE:\n        return false;",
                "return state == LAMP_TRANSITION_FUNCTION_STATE_DONE;",
                "static inline bool lamp_transition_function_state_from_name(const char *name, lamp_transition_function_state_t *out) {",
                "    if (strcmp(name, \"off.hard\") == 0) {\n        *out = LAMP_TRANSITION_FUNCTION_EVENT_OFF_HARD;",
            ],
            &["#include \"", "malloc", "calloc"],
        );
        let suite = transition_function_model(true, true);
        let (_, prefixed) = named_function_files(
            &suite,
            Language::C11,
            TransitionFunctionNaming {
                c_symbol_prefix: Some("suite"),
                ..Default::default()
            },
        )
        .expect("C11 renders it")
        .remove(0);
        assert!(
            prefixed.contains("enum suite_lamp_transition_function_state_e {")
                && prefixed.contains("    SUITE_LAMP_TRANSITION_FUNCTION_STATE_IDLE,"),
            "{prefixed}"
        );
    }

    /// Go: a package of its own, in a directory of its own, importing nothing.
    #[test]
    fn go_writes_the_function_as_a_package_of_its_own() {
        let (_, code) = the_function_file(Language::Go);
        let hash_line = format!("const SourceHash = \"{}\"", "ef".repeat(32));
        holds(
            Language::Go,
            &code,
            &[
                "package lamp_transition_function\n",
                "\tStateIdle State = 0\n\tStateLit State = 1\n\tStateDone State = 2\n",
                "\tEventOffHard Event = 1\n",
                "const Initial = StateIdle",
                hash_line.as_str(),
                "\tcase StateLit:\n\t\tswitch event {\n\t\tcase EventOffHard:\n\t\t\treturn StateDone, true\n\t\tcase EventOff:\n\t\t\treturn StateIdle, true\n\t\t}",
                "\tswitch state {\n\tcase StateDone:\n\t\treturn true\n\t}",
                "\tcase StateLit:\n\t\treturn []string{\"lit\"}",
                "\tcase \"off.hard\":\n\t\treturn EventOffHard, true",
            ],
            &["\nimport"],
        );
    }

    /// Kotlin: a package of its own, under the machine's prefix, importing
    /// nothing.
    #[test]
    fn kotlin_writes_the_function_as_a_package_of_its_own() {
        let (_, code) = the_function_file(Language::Kotlin);
        let hash_line = format!("const val SOURCE_HASH: String = \"{}\"", "ef".repeat(32));
        holds(
            Language::Kotlin,
            &code,
            &[
                "package com.sce.generated.lamp_transition_function\n",
                "enum class State(val scxmlName: String) {\n    Idle(\"idle\"),\n    Lit(\"lit\"),\n    Done(\"done\"),\n}",
                "    OffHard(\"off.hard\"),",
                "val INITIAL: State = State.Idle",
                hash_line.as_str(),
                "    State.Lit -> when (event) {\n        Event.OffHard -> State.Done\n        Event.Off -> State.Idle\n        else -> null\n    }",
                "    State.Done -> null",
                "fun isFinal(state: State): Boolean = state == State.Done\n",
                "    State.Lit -> listOf(\"lit\")",
                "    \"off.hard\" -> Event.OffHard",
            ],
            &["\nimport"],
        );
        let suite = transition_function_model(true, true);
        let (_, prefixed) = named_function_files(
            &suite,
            Language::Kotlin,
            TransitionFunctionNaming {
                kotlin_package_prefix: Some("com.example"),
                ..Default::default()
            },
        )
        .expect("Kotlin renders it")
        .remove(0);
        assert!(
            prefixed.contains("package com.example.lamp_transition_function\n"),
            "{prefixed}"
        );
    }

    /// Python: a module of its own that imports the standard library alone.
    #[test]
    fn python_writes_the_function_as_a_module_of_its_own() {
        let (_, code) = the_function_file(Language::Python);
        let hash_line = format!("SOURCE_HASH: str = \"{}\"", "ef".repeat(32));
        holds(
            Language::Python,
            &code,
            &[
                "class State(Enum):",
                "    IDLE = \"idle\"\n    LIT = \"lit\"\n    DONE = \"done\"\n",
                "    OFF_HARD = \"off.hard\"\n",
                "INITIAL: State = State.IDLE",
                hash_line.as_str(),
                "    (State.LIT, Event.OFF_HARD): State.DONE,\n    (State.LIT, Event.OFF): State.IDLE,\n",
                "        State.DONE,\n",
                "    State.LIT: (\"lit\", ),\n",
                "    \"off.hard\": Event.OFF_HARD,\n",
            ],
            &[],
        );
        let imports: Vec<&str> = code
            .lines()
            .filter(|line| line.starts_with("import ") || line.starts_with("from "))
            .collect();
        assert_eq!(
            imports,
            [
                "from __future__ import annotations",
                "from enum import Enum",
                "from typing import Dict, FrozenSet, Optional, Tuple",
            ],
            "{code}"
        );
    }

    /// Rust renders the value into its own module file, and renders nothing
    /// where the run built no value.
    #[test]
    fn rust_writes_the_function_beside_the_machine_when_the_run_built_it() {
        let without = transition_function_model(true, false);
        assert!(function_files(&without, Language::Rust)
            .expect("nothing to refuse")
            .is_empty());

        let model = transition_function_model(true, true);
        let files = function_files(&model, Language::Rust).expect("rust renders it");
        assert_eq!(files.len(), 1);
        let (name, code) = &files[0];
        assert_eq!(name, "lamp_transition_function.rs");
        let hash_line = format!("pub const SOURCE_HASH: &str = \"{}\";", "ef".repeat(32));
        for expected in [
            "pub enum State {",
            "pub enum Event {",
            "pub const INITIAL: State = State::Idle;",
            hash_line.as_str(),
            "(State::Idle, Event::On) => Some(State::Lit),",
            "(State::Lit, Event::OffHard) => Some(State::Done),",
            "matches!(state, State::Done)",
            "State::Lit => &[\"lit\"],",
            "\"off.hard\" => Some(Event::OffHard),",
            "_ => None,",
        ] {
            assert!(code.contains(expected), "missing `{expected}` in:\n{code}");
        }
        // `off.hard` is written first in `lit`, so `off`'s descriptor, which
        // matches `off.hard` too, takes only `off`.
        assert!(
            code.contains("(State::Lit, Event::Off) => Some(State::Idle),"),
            "{code}"
        );
        for forbidden in ["sce_rust_runtime", "extern crate", "std::", "alloc::"] {
            assert!(
                !code.contains(forbidden),
                "the module names `{forbidden}`:\n{code}"
            );
        }
    }

    /// The function's state and event enums are held in `u8` while their
    /// variants number at most 256 and in `u16` past that, so all-zero bytes
    /// are the first of each (docs/adr/0130 §4); an event enum of no variant
    /// takes no representation, which such an enum cannot have.
    #[test]
    fn rust_function_enums_take_the_smallest_repr_that_holds_them() {
        let model = transition_function_model(true, true);
        let files = function_files(&model, Language::Rust).expect("rust renders it");
        let code = &files[0].1;
        assert!(code.contains("#[repr(u8)]\npub enum State {"), "{code}");
        assert!(code.contains("#[repr(u8)]\npub enum Event {"), "{code}");

        let mut eventless = transition_function_model(true, true);
        let emitted = eventless
            .emitted_transition_function
            .as_mut()
            .expect("the run built the value");
        emitted.function.events.clear();
        for state in &mut emitted.function.states {
            state.next.clear();
        }
        let files = function_files(&eventless, Language::Rust).expect("rust renders it");
        let code = &files[0].1;
        let lines: Vec<&str> = code.lines().collect();
        let at = lines
            .iter()
            .position(|l| *l == "pub enum Event {")
            .unwrap_or_else(|| panic!("no event enum:\n{code}"));
        assert!(
            !lines[at - 1].starts_with("#[repr"),
            "an event enum of no variant takes a repr:\n{code}"
        );

        let mut states = String::new();
        for i in 0..256 {
            states.push_str(&format!(
                "<state id=\"s{i}\"><transition event=\"go\" target=\"s{}\"/></state>",
                i + 1
            ));
        }
        let wide = format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:transition-function="emit" version="1.0" initial="s0" name="wide" datamodel="null">{states}<final id="s256"/></scxml>"#
        );
        let mut model = SCXMLParser::new()
            .parse_string(&wide, "wide")
            .expect("parse");
        crate::analyzer::analyze(&mut model, "wide.scxml");
        model.emitted_transition_function = Some(crate::model::EmittedTransitionFunction {
            source_hash: "ef".repeat(32),
            function: crate::model::TransitionFunction::of(&model),
        });
        let files = function_files(&model, Language::Rust).expect("rust renders it");
        let code = &files[0].1;
        assert!(
            code.contains("#[repr(u16)]\npub enum State {"),
            "257 states:\n{code}"
        );
        assert!(
            code.contains("#[repr(u8)]\npub enum Event {"),
            "one event:\n{code}"
        );
    }

    /// The representation written before each `pub enum <Machine><kind>` of
    /// `code`, for `kind` among a machine's state, history and event enums.
    fn machine_enum_reprs(code: &str) -> Vec<(&'static str, String)> {
        let lines: Vec<&str> = code.lines().collect();
        let mut found = Vec::new();
        for (at, line) in lines.iter().enumerate().skip(1) {
            let Some(name) = line
                .strip_prefix("pub enum ")
                .and_then(|rest| rest.strip_suffix(" {"))
            else {
                continue;
            };
            let Some(repr) = lines[at - 1]
                .strip_prefix("#[repr(")
                .and_then(|rest| rest.strip_suffix(")]"))
            else {
                continue;
            };
            if let Some(kind) = ["State", "History", "Event"]
                .into_iter()
                .find(|kind| name.ends_with(kind))
            {
                found.push((kind, repr.to_string()));
            }
        }
        found
    }

    /// The machine's state, history and event enums are held in `u8` while
    /// their variants number at most 256 and in `u16` past that, so all-zero
    /// bytes are the first of each (docs/adr/0130 §4). The event enum counts
    /// the null event with the document's.
    #[test]
    fn rust_machine_enums_take_the_smallest_repr_that_holds_them() {
        let templates = crate::template_registry::embedded_templates_for(Language::Rust);
        let lamp = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="idle" name="lamp" datamodel="null">
  <state id="idle"><transition event="on" target="h"/></state>
  <state id="lit" initial="dim">
    <history id="h"><transition target="dim"/></history>
    <state id="dim"><transition event="up" target="bright"/></state>
    <state id="bright"/>
    <transition event="off" target="idle"/>
  </state>
</scxml>"#;
        let code = crate::compile_from_string_typed(lamp, "lamp", &templates)
            .unwrap_or_else(|e| panic!("the lamp generates: {e}"));
        assert_eq!(
            machine_enum_reprs(&code),
            vec![
                ("State", "u8".to_string()),
                ("History", "u8".to_string()),
                ("Event", "u8".to_string()),
            ]
        );

        // 300 states in a ring, each left by an event of its own: 300 states,
        // and 301 events with the null event.
        let mut states = String::new();
        for i in 0..300 {
            states.push_str(&format!(
                "<state id=\"s{i}\"><transition event=\"e{i}\" target=\"s{}\"/></state>",
                (i + 1) % 300
            ));
        }
        let ring = format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s0" name="ring" datamodel="null">{states}</scxml>"#
        );
        let code = crate::compile_from_string_typed(&ring, "ring", &templates)
            .unwrap_or_else(|e| panic!("the ring generates: {e}"));
        assert_eq!(
            machine_enum_reprs(&code),
            vec![("State", "u16".to_string()), ("Event", "u16".to_string())]
        );
    }

    /// An `In()` in a Rust machine is asked of the engine, which keeps the
    /// configuration (docs/adr/0064), with the state resolved to its variant
    /// when the machine is generated: in the parser's spelling of a pure
    /// `In()` condition and in the sce-static lowering's alike. A name that is
    /// no state of the document, a `<history>` among them, is never active.
    #[test]
    fn rust_in_predicate_asks_the_engine_for_each_state_the_document_has() {
        let states: BTreeSet<String> = ["counting", "s.one"]
            .into_iter()
            .map(str::to_string)
            .collect();
        assert_eq!(
            rust_in_predicate(
                r#"this->isStateActive("counting") && !this->isStateActive("s.one")"#,
                "Lamp",
                &states
            ),
            "engine.is_active(LampState::Counting) && !engine.is_active(LampState::SOne)"
        );
        assert_eq!(
            rust_in_predicate(
                r#"(self.count < 10) && self.is_state_active("counting")"#,
                "Lamp",
                &states
            ),
            "(self.count < 10) && engine.is_active(LampState::Counting)"
        );
        assert_eq!(
            rust_in_predicate(r#"isStateActive("h_resume")"#, "Lamp", &states),
            "false"
        );
        assert_eq!(
            rust_in_predicate("self.count < 10", "Lamp", &states),
            "self.count < 10",
            "text with no In() is left as it is"
        );
    }

    /// A Rust machine's tables are the rows `DocumentTables::of` computes,
    /// with the sizes of the bounds it was given, and the number of each
    /// written transition by its source and index.
    #[test]
    fn rust_tables_number_each_written_transition_by_its_source_and_index() {
        let model = SCXMLParser::new()
            .parse_string(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="idle">
  <state id="idle"><transition event="go" target="busy"/></state>
  <state id="busy">
    <transition event="back" target="idle"/>
    <transition event="stay"/>
  </state>
</scxml>"#,
                "rust_tables",
            )
            .expect("parse");
        let mut bounds = crate::microstep_bounds::MicrostepBounds::of(&model);
        bounds.entry_walk = 40;
        let tables = rust_tables(&model, &bounds).expect("tables");
        assert_eq!(tables["written"]["idle"], serde_json::json!([0]));
        assert_eq!(tables["written"]["busy"], serde_json::json!([1, 2]));
        assert_eq!(tables["initial"], 3);
        // docs/adr/0234: a written transition is named by its source and the
        // line and column it is written at, which no build of a product line
        // moves, where its index in the tables and in its source may.
        assert_eq!(
            tables["transitions"][2]["origin"], "busy, transition at 5:5",
            "a row is named for the comment beside it"
        );
        assert_eq!(
            tables["transitions"][3]["origin"],
            "the document's initial transition"
        );
        assert_eq!(tables["max_walk"], 40, "the sizes are the bounds given");
        assert_eq!(tables["states"][1]["kind"], "Atomic");
        // Flat, with one target a transition: the document fixes its sets, so
        // its microsteps are walked from entry rows (docs/adr/0125). Each
        // distinct path is in the pool once, and the document's initial
        // transition shares `back`'s; the targetless `stay` has none.
        assert_eq!(tables["row_walk"], true);
        assert_eq!(tables["walk"], "ROW_WALK");
        assert_eq!(
            tables["entry_rows"],
            serde_json::json!([
                "EntryRow::at(0)",
                "EntryRow::at(2)",
                "EntryRow::NONE",
                "EntryRow::at(2)"
            ])
        );
        assert_eq!(
            tables["entry_paths"],
            serde_json::json!([
                "EntryStep::count(1)",
                "EntryStep::new(StateId(1), false)",
                "EntryStep::count(1)",
                "EntryStep::new(StateId(0), false)"
            ])
        );
        // Each entry row is named by its transition, and each path by the
        // states it enters, as each of its steps by its own.
        assert_eq!(
            tables["entry_row_names"],
            serde_json::json!([
                "idle, transition at 2:20",
                "busy, transition at 4:5",
                "busy, transition at 5:5",
                "the document's initial transition"
            ])
        );
        assert_eq!(
            tables["entry_path_names"],
            serde_json::json!(["entering busy", "busy", "entering idle", "idle"])
        );

        bounds.entry_walk = usize::from(u16::MAX) + 1;
        match rust_tables(&model, &bounds) {
            Err(GenerateError::UnsupportedFeature { detail, .. }) => {
                assert!(detail.contains("steps of the entry walk"), "{detail}");
                assert!(detail.contains("65535"), "{detail}");
            }
            other => panic!("a walk past a u16 is refused, got {other:?}"),
        }
    }

    /// A boolean a template prints is `true` or `false` whatever the engine
    /// spells it, alone, in a list and out of a macro's capture alike. With the
    /// engine the workspace locks this holds without [`write_value`] too; the
    /// `latest-dependencies` gate runs it with the newest one the requirement
    /// admits, where it does not.
    #[test]
    fn a_printed_boolean_is_spelled_by_the_generator_and_not_by_the_engine() {
        for env in [new_env(), shared_env()] {
            let printed = env
                .render_str(
                    "{{ yes }} {{ no }}{% for v in [yes, no] %} {{ v }}{% endfor %}\
                     {% set held %} {{ yes }}{% endset %}{{ held }} {{ 1 }} {{ 'True' }}",
                    minijinja::context! { yes => true, no => false },
                )
                .expect("render");
            assert_eq!(printed, "true false true false true 1 True");
        }
    }

    /// docs/adr/0127: the events a Rust machine numbers are listed in the order
    /// the template's `sort` filter gave them before the list was made in
    /// Rust, so no machine's numbers moved: letters folded, ties in the set's
    /// own order.
    #[test]
    fn rust_numbered_events_are_the_order_the_template_sorted_them_in() {
        let model = SCXMLModel {
            events: [
                "go", "Go", "gO", "Zeta", "alpha", "error.x", "_b", "1a", "Error",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
            ..SCXMLModel::default()
        };
        let env = minijinja::Environment::new();
        let sorted = env
            .render_str(
                "{% for event in events | sort %}{{ event }}\n{% endfor %}",
                minijinja::context! { events => &model.events },
            )
            .expect("render");
        let by_template: Vec<&str> = sorted.lines().collect();
        assert_eq!(rust_numbered_events(&model), by_template);
        assert_eq!(
            rust_numbered_events(&model),
            ["1a", "_b", "alpha", "Error", "error.x", "Go", "gO", "go", "Zeta"]
        );
    }

    /// docs/adr/0127: a Rust machine's tables state what enables each written
    /// transition, as numbers of the events its enum numbers: each state's
    /// first written transition and one past the last, and each transition's
    /// list, each distinct list once in the pool, its length first. A
    /// descriptor is matched by the runtime's own match against each event's
    /// name, an eventless transition answers the null event alone, and a
    /// transition no selection returns has no list.
    #[test]
    fn rust_tables_state_what_enables_each_written_transition() {
        let model = SCXMLParser::new()
            .parse_string(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="idle">
  <state id="idle">
    <onentry><raise event="Zeta"/><raise event="alpha"/><raise event="error.platform.x"/></onentry>
    <transition event="go" target="busy"/>
    <transition event="error.*" target="idle"/>
  </state>
  <state id="busy">
    <transition target="idle"/>
    <transition event="*" target="busy"/>
  </state>
</scxml>"#,
                "rust_selection_rows",
            )
            .expect("parse");
        let bounds = crate::microstep_bounds::MicrostepBounds::of(&model);
        let tables = rust_tables(&model, &bounds).expect("tables");
        // Letters folded: `alpha` before `Zeta`. The null event is 4.
        assert_eq!(
            tables["events"],
            serde_json::json!(["alpha", "error.platform.x", "go", "Zeta"])
        );
        let selection = &tables["selection"];
        assert_eq!(
            selection["first_written"],
            serde_json::json!(["TransitionId(0)", "TransitionId(2)", "TransitionId(4)"])
        );
        assert_eq!(
            selection["triggers"],
            serde_json::json!([
                "TriggerRow::at(0)",
                "TriggerRow::at(2)",
                "TriggerRow::at(4)",
                "TriggerRow::at(6)",
                "TriggerRow::NONE"
            ])
        );
        assert_eq!(
            selection["trigger_events"],
            serde_json::json!([
                "TriggerEvent::count(1)",
                "TriggerEvent::new(EventId(2))",
                "TriggerEvent::count(1)",
                "TriggerEvent::new(EventId(1))",
                "TriggerEvent::count(1)",
                "TriggerEvent::new(EventId(4))",
                "TriggerEvent::count(4)",
                "TriggerEvent::new(EventId(0))",
                "TriggerEvent::new(EventId(1))",
                "TriggerEvent::new(EventId(2))",
                "TriggerEvent::new(EventId(3))"
            ])
        );
        // docs/adr/0234: each entry is named by what no build moves: a state
        // by its id (`end` one past the last), a transition by its source and
        // where it is written, an event by its name, a list by what it holds.
        assert_eq!(
            selection["first_written_names"],
            serde_json::json!(["idle", "busy", "end"])
        );
        assert_eq!(
            selection["trigger_names"],
            serde_json::json!([
                "idle, transition at 4:5",
                "idle, transition at 5:5",
                "busy, transition at 8:5",
                "busy, transition at 9:5",
                "the document's initial transition"
            ])
        );
        assert_eq!(
            selection["trigger_event_names"],
            serde_json::json!([
                "go",
                "go",
                "error.platform.x",
                "error.platform.x",
                "the null event",
                "the null event",
                "alpha, error.platform.x, go, Zeta",
                "alpha",
                "error.platform.x",
                "go",
                "Zeta"
            ])
        );
    }

    /// A document with a `<parallel>` does not fix its microsteps' sets, so its
    /// tables carry the general walk and no entry rows (docs/adr/0125).
    #[test]
    fn rust_tables_of_a_document_with_a_parallel_carry_the_general_walk() {
        let model = SCXMLParser::new()
            .parse_string(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="p">
  <parallel id="p">
    <state id="a"><transition event="go" target="b"/></state>
    <state id="b"/>
  </parallel>
</scxml>"#,
                "rust_tables_parallel",
            )
            .expect("parse");
        let bounds = crate::microstep_bounds::MicrostepBounds::of(&model);
        let tables = rust_tables(&model, &bounds).expect("tables");
        assert_eq!(tables["row_walk"], false);
        assert_eq!(tables["walk"], "GENERAL_WALK");
        assert_eq!(tables["entry_rows"], serde_json::json!([]));
        assert_eq!(tables["entry_paths"], serde_json::json!([]));
        // Its selection is the general walk's, over the selection rows, so it
        // has no candidate rows (docs/adr/0135).
        assert!(tables["candidates"].is_null(), "{}", tables["candidates"]);
        assert!(tables["selection"].is_object(), "{}", tables["selection"]);
    }

    /// docs/adr/0135: a document the row walk serves selects from candidate
    /// rows, made from the selection rows' lists: for each atomic state and
    /// each event the transitions the selection tries, the state's own as
    /// written then each ancestor's, each list once in the pool, its length
    /// first, and the cells of a state in ascending order of the event.
    #[test]
    fn rust_tables_of_a_document_of_the_class_carry_its_candidate_rows() {
        let model = SCXMLParser::new()
            .parse_string(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="first">
  <state id="outer">
    <transition event="tick" target="gone"/>
    <transition event="go" target="first"/>
    <state id="first">
      <transition event="tick" target="second"/>
      <transition target="second"/>
    </state>
    <state id="second"/>
  </state>
  <state id="gone"/>
</scxml>"#,
                "rust_candidate_rows",
            )
            .expect("parse");
        let bounds = crate::microstep_bounds::MicrostepBounds::of(&model);
        let tables = rust_tables(&model, &bounds).expect("tables");
        assert_eq!(tables["walk"], "ROW_WALK");
        // `go` is 0, `tick` 1 and the null event 2. `outer` (0) is not
        // atomic and `gone` (3) answers nothing, so neither has a cell;
        // `first` (1) tries its own `tick` (2) before `outer`'s (0), and
        // `second` (2) only `outer`'s.
        assert_eq!(tables["events"], serde_json::json!(["go", "tick"]));
        let candidates = &tables["candidates"];
        assert_eq!(candidates["first_cell"], serde_json::json!([0, 0, 3, 5, 5]));
        assert_eq!(
            candidates["cells"],
            serde_json::json!([
                "CandidateCell::new(EventId(0), 0)",
                "CandidateCell::new(EventId(1), 2)",
                "CandidateCell::new(EventId(2), 5)",
                "CandidateCell::new(EventId(0), 0)",
                "CandidateCell::new(EventId(1), 7)"
            ])
        );
        assert_eq!(
            candidates["candidates"],
            serde_json::json!([
                "Candidate::count(1)",
                "Candidate::new(TransitionId(1))",
                "Candidate::count(2)",
                "Candidate::new(TransitionId(2))",
                "Candidate::new(TransitionId(0))",
                "Candidate::count(1)",
                "Candidate::new(TransitionId(3))",
                "Candidate::count(1)",
                "Candidate::new(TransitionId(0))"
            ])
        );
        // docs/adr/0234: each entry is named by what no build moves: a state
        // by its id (`end` one past the last), a cell by its state and event,
        // a list by the transitions it holds, as each of them by its own.
        assert_eq!(
            candidates["first_cell_names"],
            serde_json::json!(["outer", "first", "second", "gone", "end"])
        );
        assert_eq!(
            candidates["cell_names"],
            serde_json::json!([
                "first on go",
                "first on tick",
                "first on the null event",
                "second on go",
                "second on tick"
            ])
        );
        assert_eq!(
            candidates["candidate_names"],
            serde_json::json!([
                "outer, transition at 4:5",
                "outer, transition at 4:5",
                "first, transition at 6:7; outer, transition at 3:5",
                "first, transition at 6:7",
                "outer, transition at 3:5",
                "first, transition at 7:7",
                "first, transition at 7:7",
                "outer, transition at 3:5",
                "outer, transition at 3:5"
            ])
        );
    }

    /// docs/adr/0234: each function a compiled Rust machine prints an effect, a
    /// chain of exits or a path of entries as is named by what it does, by the
    /// ids of the states it exits and enters, and not by its number: a state
    /// written before them, which a build of a product line may hold or not,
    /// moves every number and no name. Red if a name is made from a number of
    /// the build (a class's place in its pool, a state's number).
    #[test]
    fn rust_compiled_functions_are_named_by_what_they_do_not_by_their_number() {
        let machine = |before: &str| {
            let mut model = parse(&format!(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="idle" datamodel="null">
  {before}
  <state id="idle" initial="resting">
    <onexit><log label="out"/></onexit>
    <transition event="open" target="busy"/>
    <state id="resting"><onexit><log label="rested"/></onexit></state>
  </state>
  <state id="busy" initial="working">
    <onentry><log label="in"/></onentry>
    <transition event="close" target="idle"/>
    <state id="working"><onentry><log label="working"/></onentry></state>
  </state>
</scxml>"#
            ));
            crate::analyzer::analyze(&mut model, "");
            rust_compiled_machine(&model, &model).expect("of the class")
        };
        // The effect of the first candidate of a state's cell for an event,
        // and the names of the chain and the path it calls.
        let names = |compiled: &serde_json::Value, state: &str, event: &str| {
            let cell = compiled["states"]
                .as_array()
                .expect("states")
                .iter()
                .find(|s| s["id"] == state)
                .and_then(|s| {
                    s["cells"]
                        .as_array()
                        .expect("cells")
                        .iter()
                        .find(|c| c["event"] == event)
                        .cloned()
                })
                .unwrap_or_else(|| panic!("no cell of `{state}` for `{event}` in {compiled}"));
            let class = cell["candidates"][0]["effect"].as_u64().expect("an effect");
            let effect = &compiled["effects"][usize::try_from(class).expect("an index")];
            let shell = effect["shell"].as_u64().expect("a shell");
            let shell = &compiled["shells"][usize::try_from(shell).expect("an index")];
            let pooled = |key: &str, function: &str, pool: &str| match shell[key][function].as_u64()
            {
                Some(number) => compiled[pool][usize::try_from(number).expect("an index")].clone(),
                None => serde_json::Value::Null,
            };
            (
                effect["name"].clone(),
                pooled("exits", "chain", "exit_chain_names"),
                pooled("entries", "path", "entry_path_names"),
            )
        };
        let alone = machine("");
        let after = machine(r#"<state id="audit"><transition event="go" target="idle"/></state>"#);
        let (open, idle_exits, busy_entries) = names(&alone, "resting", "open");
        assert_eq!(
            open.as_str().map(str::len),
            Some(16),
            "64 bits of a digest, in hexadecimal: {open}"
        );
        assert!(
            idle_exits.is_string(),
            "`resting` and `idle` run their exits: {alone}"
        );
        assert!(
            busy_entries.is_string(),
            "`busy` and `working` run their entries: {alone}"
        );
        assert_eq!(
            names(&after, "resting", "open"),
            (open.clone(), idle_exits, busy_entries),
            "a state written before moves no name"
        );
        let (close, ..) = names(&alone, "working", "close");
        assert_ne!(close, open, "two effects that do two things have two names");
        assert_eq!(names(&after, "working", "close").0, close);
        // Each function is printed in the order of the names.
        for key in ["exit_chain_functions", "entry_path_functions"] {
            let printed: Vec<&str> = alone[key]
                .as_array()
                .expect("functions")
                .iter()
                .map(|function| function["name"].as_str().expect("a name"))
                .collect();
            let mut sorted = printed.clone();
            sorted.sort_unstable();
            assert_eq!(printed, sorted, "{key}");
        }
    }

    /// docs/adr/0168, the amendment of 2026-12-19: the effects of a compiled
    /// Rust machine that differ only in their content are spelled as one
    /// shell, whose arms the template prints as the variants of its selector,
    /// each naming the content it runs, and each effect names the shell and
    /// the variant it takes; the exit of `idle` and the entry of `busy` are
    /// each one state's hook, called as that hook. A shell of one arm takes no
    /// selector. Red if `rows_machine` spells a shell for each effect, or a
    /// selector for a shell of one arm.
    #[test]
    fn rust_compiled_effects_alike_but_for_content_share_a_shell_told_its_arm() {
        let mut model = parse(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="idle" datamodel="null">
  <state id="idle">
    <onexit><log label="out"/></onexit>
    <transition event="one" target="busy"><log label="first"/></transition>
    <transition event="two" target="busy"><log label="second"/></transition>
    <transition event="three" target="busy"/>
  </state>
  <state id="busy">
    <onentry><log label="in"/></onentry>
    <transition event="close" target="idle"/>
  </state>
</scxml>"#,
        );
        crate::analyzer::analyze(&mut model, "");
        let compiled = rust_compiled_machine(&model, &model).expect("of the class");
        let effect_of = |state: &str, event: &str| {
            let cell = compiled["states"]
                .as_array()
                .expect("states")
                .iter()
                .find(|s| s["id"] == state)
                .and_then(|s| {
                    s["cells"]
                        .as_array()
                        .expect("cells")
                        .iter()
                        .find(|c| c["event"] == event)
                        .cloned()
                })
                .unwrap_or_else(|| panic!("no cell of `{state}` for `{event}` in {compiled}"));
            let class = cell["candidates"][0]["effect"].as_u64().expect("an effect");
            compiled["effects"][usize::try_from(class).expect("an index")].clone()
        };
        let shell_of = |effect: &serde_json::Value| {
            let shell = effect["shell"].as_u64().expect("a shell");
            compiled["shells"][usize::try_from(shell).expect("an index")].clone()
        };
        let taken = ["one", "two", "three"].map(|event| effect_of("idle", event));
        assert!(
            taken
                .iter()
                .all(|effect| effect["name"] == taken[0]["name"]),
            "one shell: {taken:?}"
        );
        let shell = shell_of(&taken[0]);
        let variants: Vec<&str> = shell["arms"]
            .as_array()
            .expect("the arms of a shell that selects")
            .iter()
            .map(|arm| arm["variant"].as_str().expect("a variant"))
            .collect();
        assert_eq!(variants.len(), 3, "{shell}");
        assert!(
            variants.contains(&"Nothing"),
            "`three` runs no content: {shell}"
        );
        let mut selected: Vec<&str> = taken
            .iter()
            .map(|effect| effect["variant"].as_str().expect("a variant"))
            .collect();
        selected.sort_unstable();
        let mut printed = variants.clone();
        printed.sort_unstable();
        assert_eq!(selected, printed, "each effect selects its own arm");
        assert!(shell["content"].is_null(), "{shell}");
        assert_eq!(shell["exits"]["hook"], serde_json::json!(0), "{shell}");
        assert_eq!(shell["entries"]["enter"], serde_json::json!(1), "{shell}");
        assert!(
            shell["description"]
                .as_str()
                .is_some_and(|description| description.contains("runs one of [")),
            "{shell}"
        );
        assert_eq!(compiled["entry_paths"], serde_json::json!([]), "{compiled}");
        assert_eq!(compiled["exit_chains"], serde_json::json!([]), "{compiled}");
        let close = effect_of("busy", "close");
        assert!(close["variant"].is_null(), "{close}");
        assert!(close["arm"].is_null(), "{close}");
        assert!(shell_of(&close)["arms"].is_null(), "{close}");
    }

    /// docs/adr/0168, the amendment of 2026-12-19: where effects differ only
    /// in their content, the Rust template prints one shell with an enum of a
    /// variant for each arm, which its callers name and its `match` runs, and
    /// the lean C11 template one function taking the arm as a number, which a
    /// `switch` runs; the lone exit and entry hooks are called in place of a
    /// chain or a path. Red if either template prints a body for each effect,
    /// or stops telling a shell its arm.
    #[test]
    fn a_shell_and_its_selector_are_printed_by_the_rust_and_the_c11_templates() {
        const SHARED: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext" version="1.0" initial="idle" datamodel="null">
  <state id="idle">
    <onexit><sce:action name="left" effect="notice"/></onexit>
    <transition event="one" target="busy"><sce:action name="first" effect="notice"/></transition>
    <transition event="two" target="busy"><sce:action name="second" effect="notice"/></transition>
    <transition event="three" target="busy"/>
  </state>
  <state id="busy">
    <onentry><sce:action name="arrived" effect="notice"/></onentry>
    <transition event="close" target="idle"/>
  </state>
</scxml>"#;
        let squeezed =
            |code: &str| -> String { code.chars().filter(|c| !c.is_whitespace()).collect() };
        let mut model = parse(SHARED);
        crate::analyzer::analyze(&mut model, "");
        let rust = squeezed(
            &generate(&model, &crate::find_template_base().join("rust"), false).expect("rust"),
        );
        // The machine's name, the shell's and the selector's variants.
        let selector =
            regex::Regex::new(r"enum([A-Za-z0-9]+)Content([0-9a-f]+)\{([A-Za-z0-9,]*)\}")
                .expect("the pattern of a selector");
        let selectors: Vec<(String, String, String)> = selector
            .captures_iter(&rust)
            .map(|found| {
                (
                    found[1].to_string(),
                    found[2].to_string(),
                    found[3].to_string(),
                )
            })
            .collect();
        assert_eq!(
            selectors.len(),
            1,
            "one shell selects: {selectors:?}\n{rust}"
        );
        let (machine, shell, variants) = &selectors[0];
        let variants: Vec<&str> = variants.split(',').filter(|v| !v.is_empty()).collect();
        assert_eq!(variants.len(), 3, "{variants:?}");
        assert!(variants.contains(&"Nothing"), "{variants:?}");
        assert!(
            rust.contains(&format!("sce_content:{machine}Content{shell})")),
            "the shell takes its arm:\n{rust}"
        );
        assert!(rust.contains("matchsce_content{"), "{rust}");
        assert_eq!(
            rust.matches(&format!("self.sce_effect_{shell}(")).count(),
            3,
            "each of the three candidates calls the shell:\n{rust}"
        );
        for hook in ["self.policy.sce_exit_0(", "self.policy.sce_enter_1("] {
            assert!(rust.contains(hook), "`{hook}` called in place:\n{rust}");
        }
        for function in ["fnsce_exits_", "fnsce_entries_"] {
            assert!(!rust.contains(function), "no `{function}`:\n{rust}");
        }

        let (_, source) = c11_machine_of(SHARED);
        let c = squeezed(&source);
        let shells =
            regex::Regex::new(r"voidcompiled_effect_([0-9]+)\(brake_compiled_t\*sm,uint32_tarm\)")
                .expect("the pattern of a shell");
        let selecting: Vec<String> = shells
            .captures_iter(&c)
            .map(|found| found[1].to_string())
            .collect();
        assert_eq!(
            selecting.len(),
            1,
            "one shell selects: {selecting:?}\n{source}"
        );
        assert!(c.contains("switch(arm){case0u:break;"), "{source}");
        assert_eq!(
            c.matches(&format!("compiled_effect_{}(sm,", selecting[0]))
                .count(),
            3,
            "each of the three candidates names its arm:\n{source}"
        );
        assert!(c.contains("compiled_enter_1(sm);"), "{source}");
        for function in ["voidcompiled_exits_", "voidcompiled_entries_"] {
            assert!(!c.contains(function), "no `{function}`:\n{source}");
        }
    }

    /// docs/adr/0234: two descriptions whose digests begin alike are each named
    /// by the whole digest, so the names are distinct where the descriptions
    /// are. Seventeen descriptions named by one hexadecimal digit share one at
    /// least. Red if the names of two such descriptions are cut alike.
    #[test]
    fn rust_names_by_digest_are_distinct_where_two_digests_begin_alike() {
        let descriptions: Vec<String> = (0..17).map(|n| format!("description {n}")).collect();
        let names = rust_names_by_digest(&descriptions, 1);
        let distinct: std::collections::BTreeSet<&String> = names.iter().collect();
        assert_eq!(distinct.len(), descriptions.len(), "{names:?}");
        assert!(
            names.iter().any(|name| name.len() == 64),
            "a shared first digit names by the whole digest: {names:?}"
        );
        for name in names.iter().filter(|name| name.len() == 1) {
            assert_eq!(
                names
                    .iter()
                    .filter(|other| other.starts_with(name.as_str()))
                    .count(),
                1,
                "{name} begins no other name: {names:?}"
            );
        }
        assert_eq!(
            rust_identity_names(&descriptions[..1])[0].len(),
            16,
            "a name that begins no other is 64 bits of its digest"
        );
    }

    /// docs/adr/0224: a C11 machine's tables are the rows `DocumentTables::of`
    /// computes, the Rust machine's, spelled as the C engine's initializers. A
    /// flat document is served by the row walk: its entry rows, each distinct
    /// path once in the pool, its length first, and its candidate rows, each
    /// event the machine's enumerator for it, each state's cells in ascending
    /// order of the enumerators' values (`_EVENT_NONE` 0, each named event one
    /// past its number in `rust_numbered_events`). Red if a row's spelling,
    /// the order of the cells or the pooling moves.
    #[test]
    fn c11_engine_tables_spell_the_rows_and_number_the_events_from_one() {
        let model = SCXMLParser::new()
            .parse_string(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="idle">
  <state id="idle"><transition event="go" target="busy"/></state>
  <state id="busy">
    <transition event="back" target="idle"/>
    <transition event="stay"/>
  </state>
</scxml>"#,
                "c11_engine_tables",
            )
            .expect("parse");
        let mut bounds = crate::microstep_bounds::MicrostepBounds::of(&model);
        bounds.entry_walk = 40;
        let tables = c11_engine_tables(&model, &bounds, "M_EVENT_").expect("tables");
        assert_eq!(
            tables["states"],
            serde_json::json!([
                {"id": "idle", "row": "SCE_STATE_ROW(SCE_ENGINE_ABSENT, SCE_STATE_KIND_ATOMIC, 0U, SCE_ENGINE_ABSENT)"},
                {"id": "busy", "row": "SCE_STATE_ROW(SCE_ENGINE_ABSENT, SCE_STATE_KIND_ATOMIC, 1U, SCE_ENGINE_ABSENT)"}
            ])
        );
        let rows: Vec<&serde_json::Value> = tables["transitions"]
            .as_array()
            .expect("transitions")
            .iter()
            .map(|transition| &transition["row"])
            .collect();
        assert_eq!(
            rows,
            [
                "SCE_TRANSITION_ROW(0U, SCE_TARGET_STATE(1U), 0U, 0U)",
                "SCE_TRANSITION_ROW(1U, SCE_TARGET_STATE(0U), 0U, 0U)",
                "SCE_TRANSITION_ROW(1U, SCE_TARGET_NONE, 0U, 0U)",
                "SCE_TRANSITION_ROW(SCE_ENGINE_ABSENT, SCE_TARGET_STATE(0U), 0U, 0U)"
            ]
        );
        assert_eq!(tables["transitions"][2]["origin"], "busy, transition 1");
        assert_eq!(
            tables["written"],
            serde_json::json!([
                {"id": 0, "source": "idle", "index": 0},
                {"id": 1, "source": "busy", "index": 0},
                {"id": 2, "source": "busy", "index": 1}
            ])
        );
        assert_eq!(tables["initial"], 3);
        assert_eq!(tables["targets"], serde_json::json!([]));
        assert_eq!(tables["walk"], "sce_engine_row_walk");
        assert_eq!(
            tables["entry_rows"],
            serde_json::json!(["0U", "2U", "SCE_ENGINE_ABSENT", "2U"])
        );
        assert_eq!(
            tables["entry_paths"],
            serde_json::json!([
                "1U",
                "SCE_ENTRY_STEP(1U, 0U)",
                "1U",
                "SCE_ENTRY_STEP(0U, 0U)"
            ])
        );
        // `back` is 1, `go` 2 and `stay` 3; `idle` answers `go` and `busy`
        // `back` and `stay`.
        assert_eq!(tables["events"], serde_json::json!(["back", "go", "stay"]));
        assert!(tables["selection"].is_null(), "{}", tables["selection"]);
        let candidates = &tables["candidates"];
        assert_eq!(
            candidates["first_cell"],
            serde_json::json!(["0U", "1U", "3U"])
        );
        assert_eq!(
            candidates["cells"],
            serde_json::json!([
                "{M_EVENT_GO, 0U}",
                "{M_EVENT_BACK, 2U}",
                "{M_EVENT_STAY, 4U}"
            ])
        );
        assert_eq!(
            candidates["candidates"],
            serde_json::json!(["1U", "0U", "1U", "1U", "1U", "2U"])
        );
        assert_eq!(tables["max_walk"], 40, "the sizes are the bounds given");
        assert_eq!(tables["history"], false);
        assert_eq!(tables["parallel"], false);
        assert_eq!(tables["nests"], false, "both states are the document's own");
    }

    /// docs/adr/0224: a document with a `<parallel>` and a `<history>` is
    /// served by the general walk: a transition with two targets holds a list
    /// of the pool, the history's row names its parent and its default
    /// transition, and the selection rows name each event by the machine's
    /// enumerator for it, so an eventless transition answers `_EVENT_NONE`.
    /// Red if the null event stops being `_EVENT_NONE` or a list stops being
    /// pooled.
    #[test]
    fn c11_engine_tables_of_the_general_walk_pool_lists_and_select_eventless_by_zero() {
        let model = SCXMLParser::new()
            .parse_string(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="p">
  <parallel id="p">
    <history id="h"><transition target="a"/></history>
    <state id="a">
      <transition event="go" target="a b"/>
      <transition target="a"/>
    </state>
    <state id="b"/>
  </parallel>
</scxml>"#,
                "c11_engine_tables_general",
            )
            .expect("parse");
        let bounds = crate::microstep_bounds::MicrostepBounds::of(&model);
        let tables = c11_engine_tables(&model, &bounds, "M_EVENT_").expect("tables");
        assert_eq!(tables["walk"], "sce_engine_general_walk");
        assert_eq!(tables["history"], true);
        assert_eq!(tables["parallel"], true);
        assert_eq!(tables["nests"], true, "a and b are the parallel's children");
        assert_eq!(
            tables["states"][0]["row"],
            "SCE_STATE_ROW(SCE_ENGINE_ABSENT, SCE_STATE_KIND_PARALLEL, 2U, SCE_ENGINE_ABSENT)"
        );
        assert_eq!(
            tables["histories"],
            serde_json::json!([{"id": "h", "row": "SCE_HISTORY_ROW(0U, 2U, 0U)"}])
        );
        assert_eq!(
            tables["transitions"][0]["row"],
            "SCE_TRANSITION_ROW(1U, SCE_TARGET_LIST(0U), 0U, 0U)"
        );
        assert_eq!(tables["transitions"][2]["origin"], "h, default");
        assert_eq!(
            tables["targets"],
            serde_json::json!([
                "SCE_TARGET_COUNT(2U)",
                "SCE_TARGET_STATE(1U)",
                "SCE_TARGET_STATE(2U)"
            ])
        );
        assert_eq!(tables["entry_rows"], serde_json::json!([]));
        assert!(tables["candidates"].is_null(), "{}", tables["candidates"]);
        let selection = &tables["selection"];
        assert_eq!(
            selection["first_written"],
            serde_json::json!(["0U", "0U", "2U", "2U"])
        );
        assert_eq!(
            selection["triggers"],
            serde_json::json!(["0U", "2U", "SCE_ENGINE_ABSENT", "SCE_ENGINE_ABSENT"])
        );
        // `go` is 1, and the eventless transition answers the null event, 0.
        assert_eq!(
            selection["trigger_events"],
            serde_json::json!(["1U", "M_EVENT_GO", "1U", "M_EVENT_NONE"])
        );
    }

    /// docs/adr/0064, decision 8; docs/adr/0242, order step 1: a C++
    /// machine's rows are the C11 machine's, character for character, but for
    /// the spelling of an event, which is the policy's `Event` enumerator for
    /// it read as the engine's number of it. Red if the two backends stop
    /// spelling the rows by one function, or the C++ spelling of an event
    /// stops naming the enumerator its number is.
    #[test]
    fn cpp_engine_tables_are_the_c11_rows_with_each_event_its_enumerator() {
        let model = SCXMLParser::new()
            .parse_string(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="idle">
  <state id="idle"><transition event="go" target="busy"/></state>
  <state id="busy">
    <transition event="back" target="idle"/>
    <transition event="stay"/>
  </state>
</scxml>"#,
                "cpp_engine_tables",
            )
            .expect("parse");
        let bounds = crate::microstep_bounds::MicrostepBounds::of(&model);
        let cpp = cpp_engine_tables(&model, &bounds).expect("C++ tables");
        let c11 = c11_engine_tables(&model, &bounds, "M_EVENT_").expect("C11 tables");
        for rows in [
            "states",
            "histories",
            "transitions",
            "targets",
            "entry_rows",
            "entry_paths",
        ] {
            assert_eq!(cpp[rows], c11[rows], "the {rows} of both machines");
        }
        assert_eq!(
            cpp["candidates"]["cells"],
            serde_json::json!([
                "{static_cast<sce_event_id_t>(Event::Go), 0U}",
                "{static_cast<sce_event_id_t>(Event::Back), 2U}",
                "{static_cast<sce_event_id_t>(Event::Stay), 4U}"
            ])
        );
        assert_eq!(
            cpp["candidates"]["first_cell"],
            c11["candidates"]["first_cell"]
        );
        assert_eq!(
            cpp["candidates"]["candidates"],
            c11["candidates"]["candidates"]
        );
        assert_eq!(cpp["events"], serde_json::json!(["back", "go", "stay"]));
    }

    /// docs/adr/0064, decision 8: the general walk's selection rows of a C++
    /// machine name the null event as `Event::NONE`, the enumerator 0, where
    /// the C11 machine names `_EVENT_NONE`. Red if an eventless transition
    /// stops answering the null event in the C++ rows.
    #[test]
    fn cpp_engine_tables_select_an_eventless_transition_by_event_none() {
        let model = SCXMLParser::new()
            .parse_string(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="p">
  <parallel id="p">
    <history id="h"><transition target="a"/></history>
    <state id="a">
      <transition event="go" target="a b"/>
      <transition target="a"/>
    </state>
    <state id="b"/>
  </parallel>
</scxml>"#,
                "cpp_engine_tables_general",
            )
            .expect("parse");
        let bounds = crate::microstep_bounds::MicrostepBounds::of(&model);
        let tables = cpp_engine_tables(&model, &bounds).expect("tables");
        assert_eq!(tables["walk"], "sce_engine_general_walk");
        assert_eq!(
            tables["selection"]["trigger_events"],
            serde_json::json!([
                "1U",
                "static_cast<sce_event_id_t>(Event::Go)",
                "1U",
                "static_cast<sce_event_id_t>(Event::NONE)"
            ])
        );
    }

    /// The header C++ writes of `content`.
    fn cpp_machine_of(content: &str) -> String {
        let mut model = parse(content);
        crate::analyzer::analyze(&mut model, "");
        let output =
            generate_cpp(&model, &crate::find_template_base(), "compiled", None).expect("cpp");
        output
            .files
            .iter()
            .find(|(name, _)| name.ends_with("compiled_sm.h"))
            .map(|(_, text)| text.clone())
            .expect("the machine's header")
    }

    /// docs/adr/0064, decision 8; docs/adr/0242, order step 1: a C++ machine
    /// declares its states in document order and its events in the order the
    /// rows number them, each enumerator its id or number in the rows its
    /// policy holds, includes the engine's procedures, and answers a
    /// state's parent and whether it is a `<final>` from its row. Red if the
    /// header goes back to sorting its states by name, or the policy stops
    /// holding the rows, in a `std::array` each (docs/adr/0236, D1), or reading
    /// them.
    #[test]
    fn cpp_machine_declares_its_enumerations_from_the_rows_its_policy_holds() {
        let header = cpp_machine_of(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="zeta" datamodel="null">
  <state id="zeta">
    <transition event="go" target="alpha"/>
    <transition event="back" target="mid"/>
  </state>
  <state id="mid"><state id="inner"/></state>
  <final id="alpha"/>
</scxml>"#,
        );
        for written in [
            "#include \"sce/engine/procedures.h\"",
            "Zeta = 0,",
            "Mid = 1,",
            "Inner = 2,",
            "NONE = 0,",
            "Back = 1,",
            "Go = ",
            "static constexpr std::array<sce_state_row_t, 4> ENGINE_STATES{ {",
            "SCE_STATE_ROW(SCE_ENGINE_ABSENT, SCE_STATE_KIND_ATOMIC, 0U, SCE_ENGINE_ABSENT), /* zeta */",
            "SCE_STATE_ROW(1U, SCE_STATE_KIND_ATOMIC, 2U, SCE_ENGINE_ABSENT), /* inner */",
            "ENGINE_STATES.data(),",
            "static constexpr sce_document_tables_t ENGINE_TABLES = {",
            "static_cast<std::uint16_t>(4U),",
            "static_cast<sce_event_id_t>(Event::NONE),",
            "return sce_tables_is_final(&ENGINE_TABLES, static_cast<sce_state_id_t>(state));",
            "const sce_state_id_t parent = sce_tables_parent(&ENGINE_TABLES, static_cast<sce_state_id_t>(state));",
            "return sce_tables_is_parallel(&ENGINE_TABLES, static_cast<sce_state_id_t>(state));",
            "return static_cast<std::int32_t>(state);",
        ] {
            assert!(header.contains(written), "`{written}` in:\n{header}");
        }
        assert!(
            !header.contains("ENGINE_STATES[]"),
            "the rows are a std::array (docs/adr/0236, D1):\n{header}"
        );
        let alpha = header.find("Alpha = 3").expect("alpha is the fourth state");
        let inner = header.find("Inner = 2,").expect("inner is the third state");
        assert!(inner < alpha, "the states in document order:\n{header}");
        // docs/adr/0242, the amendment of 2026-12-21: a document of the row
        // walk's class names the row walk, and nothing of a <history> or a
        // <parallel>; its policy holds the run store the walk writes and asks
        // no guard, since none is written.
        for written in [
            "&::SCE::Engine::sce_engine_row_walk,",
            "using EngineRun = ::SCE::Static::EngineRunStore<4, 0>;",
            "static constexpr std::uint16_t ENGINE_MAX_SELECTED = ",
        ] {
            assert!(header.contains(written), "`{written}` in:\n{header}");
        }
        for absent in [
            "sce_engine_general_walk",
            "&::SCE::Engine::sce_engine_history",
            "&::SCE::Engine::sce_engine_parallel",
            "guardHolds(",
            "firstEnabledTransition",
        ] {
            assert!(!header.contains(absent), "no `{absent}` in:\n{header}");
        }
    }

    /// docs/adr/0242, the amendment of 2026-12-21: a C++ machine runs the walk
    /// the C11 machine of the same document runs, chosen by
    /// `DocumentTables::of`: a document with a `<parallel>` and a
    /// `<history>` names the general walk and the procedures of both, its
    /// policy holds a record for the `<history>` in its run store, and it
    /// answers a written guard in `guardHolds`, by the transition's id. Red
    /// if the C++ tables go back to naming no procedure, or the policy to
    /// selecting its transitions itself.
    #[test]
    fn cpp_machine_names_the_walk_and_procedures_its_document_needs() {
        let header = cpp_machine_of(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="p" datamodel="ecmascript">
  <parallel id="p">
    <state id="a">
      <history id="h"><transition target="a1"/></history>
      <state id="a1"><transition event="go" cond="true" target="a2"/></state>
      <state id="a2"/>
    </state>
    <state id="b"/>
  </parallel>
</scxml>"#,
        );
        for written in [
            "#include \"sce/engine/procedures.h\"",
            "#include \"static/EngineRunStore.h\"",
            "&::SCE::Engine::sce_engine_general_walk,",
            "&::SCE::Engine::sce_engine_history,",
            "&::SCE::Engine::sce_engine_parallel,",
            "using EngineRun = ::SCE::Static::EngineRunStore<5, 1>;",
            "bool guardHolds(sce_transition_id_t transition, [[maybe_unused]] Engine& engine) {",
            "U: {  // a1, transition 0",
        ] {
            assert!(header.contains(written), "`{written}` in:\n{header}");
        }
        for absent in [
            "sce_engine_row_walk",
            "firstEnabledTransition",
            "activeStates_",
        ] {
            assert!(!header.contains(absent), "no `{absent}` in:\n{header}");
        }
    }

    /// docs/adr/0086, section 16.12: what a C++ machine's content asks of its
    /// configuration, it reads in the run store the engine writes: `In()` a bit
    /// of it, and a `<parallel>`'s completion through the engine's own
    /// isInFinalState. Red if either goes back to asking for the list of the
    /// active states, which the machine then declares and nothing in it calls.
    #[test]
    fn cpp_machine_reads_in_and_a_parallels_completion_in_its_run_store() {
        let header = cpp_machine_of(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="p" datamodel="null">
  <parallel id="p">
    <state id="a">
      <state id="a1"><transition event="go" cond="In('b1')" target="a2"/></state>
      <final id="a2"/>
    </state>
    <state id="b">
      <state id="b1"><transition event="go" target="b2"/></state>
      <final id="b2"/>
    </state>
    <transition event="done.state.p" target="over"/>
  </parallel>
  <final id="over"/>
</scxml>"#,
        );
        for written in [
            "const bool result = named.has_value() && (stateId == getStateName(*named)) &&",
            "engineRun_.contains(static_cast<sce_state_id_t>(*named));",
            "if (engineRun_.isInFinalState(ENGINE_TABLES, static_cast<sce_state_id_t>(parallelState))) {",
        ] {
            assert!(header.contains(written), "`{written}` in:\n{header}");
        }
        assert_eq!(
            header.matches("getActiveStates()").count(),
            1,
            "the active states are declared and nothing in the machine asks for them:\n{header}"
        );
    }

    /// docs/adr/0086, section 16.12: a C++ machine's policy answers no list of
    /// its document that nothing reads, and its header includes no helper over
    /// such lists: Appendix D is the engine's, over the rows. Red if one of the
    /// answers comes back, whose list would be built at each call, or one of
    /// the headers, which a machine would compile and never call.
    #[test]
    fn cpp_machine_answers_no_list_of_its_document_that_nothing_reads() {
        let header = cpp_machine_of(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="p" datamodel="null">
  <parallel id="p">
    <state id="a">
      <initial><transition target="a1"/></initial>
      <history id="h" type="deep"><transition target="a2"/></history>
      <state id="a1"><onentry><raise event="x"/></onentry><transition event="go" target="a2"/></state>
      <state id="a2"/>
    </state>
    <state id="b"/>
  </parallel>
</scxml>"#,
        );
        for absent in [
            "getChildStates",
            "getInitialTargets",
            "getDocumentInitialTargets",
            "getHistoryDefaultTargets",
            "isDescendantOf",
            "EntryTarget",
            "core/TransitionHelper.h",
            "core/HistoryHelper.h",
            "core/ParallelTransitionHelper.h",
            "core/HierarchicalStateHelper.h",
            "core/ConflictResolutionHelper.h",
        ] {
            assert!(!header.contains(absent), "no `{absent}` in:\n{header}");
        }
        for written in [
            "#include \"core/EntryExitHelper.h\"",
            "static State getHistoryParent(",
            "getParallelRegions(State state)",
        ] {
            assert!(header.contains(written), "`{written}` in:\n{header}");
        }
    }

    /// docs/adr/0086, section 16.12: the lists of states a C++ machine's policy
    /// does answer allocate nothing: the configuration and what a `<history>`
    /// recorded are held in place, with room for every state of the document,
    /// and a `<parallel>`'s regions are a view of a constant table, which a
    /// `<parallel>` with none has not. Red if any of them goes back to a
    /// `std::vector`, or a region is left out of the table.
    #[test]
    fn cpp_machine_answers_its_states_in_place_and_its_regions_from_a_table() {
        let header = cpp_machine_of(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="p" datamodel="null">
  <parallel id="p">
    <state id="a">
      <history id="h"><transition target="a1"/></history>
      <state id="a1"/>
    </state>
    <state id="b"/>
    <parallel id="c"/>
  </parallel>
</scxml>"#,
        );
        for written in [
            "#include <sce/forge/span.h>",
            "EngineRun::States<State> getActiveStates() const {",
            "::std::optional<EngineRun::States<State>> historyValue(History history) const {",
            "static constexpr std::array<State, 3> REGIONS_OF_P{ { State::A, State::B, State::C } };",
            "static ::SCE::Forge::Span<const State> getParallelRegions(State state) noexcept {",
            "return ::SCE::Forge::Span<const State>(REGIONS_OF_P);",
        ] {
            assert!(header.contains(written), "`{written}` in:\n{header}");
        }
        for absent in ["vector<State>", "REGIONS_OF_C"] {
            assert!(!header.contains(absent), "no `{absent}` in:\n{header}");
        }

        let plain = cpp_machine_of(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="a" datamodel="null">
  <state id="a"/>
</scxml>"#,
        );
        for absent in ["vector<State>", "getParallelRegions", "sce/forge/span.h"] {
            assert!(!plain.contains(absent), "no `{absent}` in:\n{plain}");
        }
    }

    /// docs/adr/0224: a C11 machine declares its states in document order, so
    /// a state's enumerator is the id the engine reads it by; it includes the
    /// engine, writes its tables for it and answers its guards in
    /// `guard_holds`, by the transition's id, in place of a selection of its
    /// own. Red if the header goes back to sorting its states, or the source
    /// to a microstep of its own.
    #[test]
    fn c11_machine_declares_its_states_in_document_order_and_runs_on_the_engine() {
        let (header, source) = c11_machine_of(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="zeta" datamodel="null">
  <state id="zeta"><transition event="go" cond="In('zeta')" target="alpha"/></state>
  <state id="alpha"/>
</scxml>"#,
        );
        let states = &header[header.find("_state_e {").expect("the state enum")..];
        let zeta = states.find("BRAKE_STATE_ZETA,").expect("zeta is declared");
        let alpha = states
            .find("BRAKE_STATE_ALPHA,")
            .expect("alpha is declared");
        assert!(zeta < alpha, "the states in document order:\n{header}");
        for written in [
            "#include <sce/engine/engine.h>",
            "SCE_STATE_ROW(SCE_ENGINE_ABSENT, SCE_STATE_KIND_ATOMIC, 0U, SCE_ENGINE_ABSENT), /* zeta */",
            "static const sce_document_tables_t k_engine_tables = {",
            "&sce_engine_row_walk,",
            "{BRAKE_EVENT_GO, 0U}",
            "SCE_SM_FN static bool guard_holds(void *machine, sce_transition_id_t transition) {",
            "case 0u: { /* zeta, transition 0 */",
            "static const sce_behaviour_ops_t k_engine_ops = {",
            "sce_engine_microstep(&k_engine_tables, &behaviour, transitions, (uint16_t)count, &workspace)",
        ] {
            assert!(source.contains(written), "`{written}` in:\n{source}");
        }
        assert!(
            !source.contains("first_enabled_transition("),
            "a machine selects through the engine, not a selection of its own"
        );
    }

    /// docs/adr/0224: a C11 machine walks a state's subtree for its children
    /// only where some state has a parent state. A document of one state has
    /// no child state, and a walk of its subtree would name a row past its
    /// last, which a compiler that checks an array's bounds refuses though the
    /// walk never reaches it (the C11 MCU gate); a document one of whose states
    /// holds another walks the subtree. Red if `nests` holds for a flat
    /// document, or the template writes the walk whatever it says.
    #[test]
    fn c11_machine_walks_a_state_s_children_only_where_a_state_has_a_parent() {
        let children = |source: &str| -> String {
            let start = source
                .find("SCE_C_UNUSED uint32_t state_children(")
                .unwrap_or_else(|| panic!("state_children is written:\n{source}"));
            let end = start + source[start..].find("\n}\n").expect("state_children ends");
            source[start..end].to_string()
        };
        let (_, flat) = c11_machine_of(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="only" datamodel="null">
  <state id="only"><transition event="go" cond="In('only')"/></state>
</scxml>"#,
        );
        let flat = children(&flat);
        assert!(flat.contains("{\n    (void)s;\n    return 0u;"), "{flat}");
        assert!(!flat.contains("sce_tables_parent("), "{flat}");
        let (_, nested) = c11_machine_of(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="outer" datamodel="null">
  <state id="outer">
    <state id="inner"><transition event="go" cond="In('inner')"/></state>
  </state>
</scxml>"#,
        );
        let nested = children(&nested);
        assert!(
            nested.contains(
                "if (sce_tables_parent(&k_engine_tables, (sce_state_id_t)c) == (sce_state_id_t)s) {"
            ),
            "{nested}"
        );
        assert!(!nested.contains("(void)s;"), "{nested}");
    }

    /// A document whose content is host calls alone, with no eventless
    /// transition and its one `<final>` a child of the `<scxml>`: the compiled
    /// class of the C11 backend (docs/adr/0168, step 8).
    const C11_HOST_CALLS_SCXML: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext" version="1.0" initial="idle" datamodel="null">
  <state id="idle">
    <onentry><sce:action name="note_idle" effect="notice"/></onentry>
    <transition event="open" target="busy"><sce:action name="dial" effect="notice"/></transition>
  </state>
  <state id="busy" initial="inner">
    <onexit><sce:action name="hang_up" effect="notice"/></onexit>
    <transition event="close" target="done"/>
    <state id="inner"/>
  </state>
  <final id="done"/>
</scxml>"#;

    /// The header and the source C11 writes of `content`, a machine named `brake`.
    fn c11_machine_of(content: &str) -> (String, String) {
        let mut model = parse(content);
        crate::analyzer::analyze(&mut model, "");
        let output =
            generate_c11(&model, &crate::find_template_base(), "compiled", None).expect("c11");
        let file = |suffix: &str| {
            output
                .files
                .iter()
                .find(|(name, _)| name.ends_with(suffix))
                .map(|(_, text)| text.clone())
                .unwrap_or_else(|| panic!("no file ending {suffix}"))
        };
        (file("compiled_sm.h"), file("compiled_sm.c"))
    }

    /// docs/adr/0168, step 8, and docs/adr/0159, decision 4: a document of the
    /// class is printed a second time as its own transitions, and the alias a
    /// host builds against names that form; its host calls are the ones the
    /// tables' machine makes, written by the same `emit_action`, and the
    /// question of which state is active is answered from the atomic state.
    /// Red if `render_c11` stops handing the templates the plan, or the
    /// class refuses a document of host calls.
    #[test]
    fn c11_prints_a_document_of_host_calls_as_its_own_transitions() {
        let (header, source) = c11_machine_of(C11_HOST_CALLS_SCXML);
        for declared in [
            "#define BRAKE_FORM SCE_MACHINE_FORM_COMPILED",
            "} brake_compiled_t;",
            "typedef brake_compiled_t brake_machine_t;",
            "#define brake_machine_init_with_actions brake_compiled_init_with_actions",
            "#define brake_machine_process_event brake_compiled_process_event",
        ] {
            assert!(header.contains(declared), "`{declared}` in:\n{header}");
        }
        assert!(
            source.contains(
                "SCE_SM_FN void brake_compiled_process_event(brake_compiled_t *sm, brake_event_t event) {"
            ),
            "{source}"
        );
        assert!(
            source.contains("return s == BRAKE_STATE_INNER || s == BRAKE_STATE_BUSY;"),
            "the states active under `inner`:\n{source}"
        );
        // Each call is written once for the tables' hooks and once for the
        // printed machine's content.
        for act in [
            "sm->actions.note_idle(",
            "sm->actions.dial(",
            "sm->actions.hang_up(",
        ] {
            assert!(
                source.matches(act).count() >= 2,
                "`{act}` in both forms:\n{source}"
            );
        }
    }

    /// docs/adr/0168, stage 2: a document of the C11 compiled class outside the
    /// class of a lean machine is printed as a walk over the struct of its
    /// tables' machine, which its alias names: the doors `_compiled_*` run the
    /// main event loop over the printed selection and effects, and the readers
    /// are the tables' machine's. One that raises an event, one with an
    /// eventless transition, and one whose `<final>` is a child of a compound
    /// state. Red if the class stops taking any of them, or the walk stops being
    /// printed over the tables' machine's loop.
    ///
    /// The raise is a transition's content, which the microstep of the event it
    /// raises does not run again. A raise in the `<onentry>` of the state that
    /// event's transition leaves would not run again either: the queue bound
    /// counts entry content only for the states a microstep can enter
    /// (`InternalQueueBound`, docs/adr/0076), and that microstep only exits it.
    #[test]
    fn c11_prints_a_document_of_the_class_as_a_walk_over_its_tables_machine() {
        let walked = [
            (
                "a raise",
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="a" datamodel="null">
  <state id="a">
    <transition event="start" target="b"><raise event="go"/></transition>
  </state>
  <state id="b"><transition event="go" target="c"/></state>
  <state id="c"/>
</scxml>"#,
                "case BRAKE_EVENT_GO:",
            ),
            (
                "an eventless transition",
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="a" datamodel="null">
  <state id="a"><transition target="b"/></state>
  <state id="b"><transition event="back" target="a"/></state>
</scxml>"#,
                "case BRAKE_EVENT_NONE:",
            ),
            (
                "a nested final",
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="p" datamodel="null">
  <state id="p" initial="f">
    <final id="f"/>
    <transition event="done.state.p" target="q"/>
  </state>
  <state id="q"/>
</scxml>"#,
                "execute_entry_actions(sm, BRAKE_STATE_F);",
            ),
        ];
        for (what, content, printed) in walked {
            let (header, source) = c11_machine_of(content);
            for declared in [
                "#define BRAKE_FORM SCE_MACHINE_FORM_COMPILED",
                "typedef brake_t brake_compiled_t;",
                "typedef brake_compiled_t brake_machine_t;",
                "#define brake_machine_init brake_compiled_init",
                "#define brake_machine_process_event brake_compiled_process_event",
                "#define brake_machine_step brake_compiled_step",
                "#define brake_compiled_in_state brake_in_state",
                "#define brake_machine_observe_transition brake_observe_transition",
            ] {
                assert!(
                    header.contains(declared),
                    "{what}: `{declared}` in:\n{header}"
                );
            }
            for defined in [
                "brake_compiled_step(brake_t *sm)",
                "static const sce_loop_t k_compiled_loop = {&k_compiled_loop_ops, &k_loop_layout};",
                "compiled_select_transitions(sm, (brake_event_t)event, enabled, &count)",
                "brake_compiled_selected_t enabled[BRAKE_COMPILED_MAX_SELECTED] = {0};",
                printed,
            ] {
                assert!(
                    source.contains(defined),
                    "{what}: `{defined}` in:\n{source}"
                );
            }
            assert!(
                !header.contains("} brake_compiled_t;"),
                "{what}: a lean machine of a document outside its class"
            );
        }
    }

    /// docs/adr/0168, step 8: a document outside the C11 compiled class is its
    /// tables' machine alone, which its alias names, and whose
    /// `_machine_process_event` raises the event and steps the machine: one
    /// whose guard asks `In()` of the configuration, which no plan takes. Red if
    /// the class stops refusing it.
    #[test]
    fn c11_prints_a_document_outside_the_class_over_its_tables_alone() {
        let (header, source) = c11_machine_of(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="a" datamodel="null">
  <state id="a"><transition event="go" cond="In('a')" target="b"/></state>
  <state id="b"/>
</scxml>"#,
        );
        for declared in [
            "#define BRAKE_FORM SCE_MACHINE_FORM_TABLES",
            "typedef brake_t brake_machine_t;",
            "SCE_C_UNUSED static inline void brake_machine_process_event(brake_t *sm, brake_event_t event) {",
            "#define brake_machine_step brake_step",
        ] {
            assert!(header.contains(declared), "`{declared}` in:\n{header}");
        }
        assert!(
            !header.contains("brake_compiled_t") && !source.contains("brake_compiled_"),
            "a printed machine outside the class"
        );
    }

    /// docs/adr/0168, step 8: the plan the C11 template prints names, for each
    /// atomic state, the states active while it is the one the run is in, in
    /// exit order; a document that reads a typed payload or holds a variable
    /// of the static data model is outside the class, whatever its plan. Red
    /// if `rows_machine` stops listing `active`, or the class stops refusing
    /// either.
    #[test]
    fn c11_compiled_machine_names_the_states_active_under_each_atomic_one() {
        let mut model = parse(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="idle" datamodel="null">
  <state id="idle"><transition event="open" target="busy"/></state>
  <state id="busy" initial="inner">
    <transition event="close" target="idle"/>
    <state id="inner"><transition event="deeper" target="deep"/></state>
    <state id="mid" initial="deep"><state id="deep"/></state>
  </state>
</scxml>"#,
        );
        crate::analyzer::analyze(&mut model, "");
        let compiled = c11_compiled_machine(&model, &model, false, false).expect("of the class");
        let active = |id: &str| {
            compiled["states"]
                .as_array()
                .expect("states")
                .iter()
                .find(|state| state["id"] == id)
                .map(|state| state["active"].clone())
                .unwrap_or_else(|| panic!("no state `{id}` in {compiled}"))
        };
        assert_eq!(active("idle"), serde_json::json!(["idle"]));
        assert_eq!(active("inner"), serde_json::json!(["inner", "busy"]));
        assert_eq!(active("deep"), serde_json::json!(["deep", "mid", "busy"]));
        assert_eq!(compiled["lean"], true);
    }

    /// docs/adr/0168, the amendment of 2026-12-17: the plan answers an `In()`
    /// of a document whose configuration is one path, and the Rust backend
    /// prints a function for each answer; the C11 backend prints none, so it
    /// keeps such a document on its tables. Red if it prints one as if the
    /// plan's answers were its own.
    #[test]
    fn c11_keeps_a_document_that_asks_in_on_its_tables() {
        let document = |cond: &str| {
            let mut model = parse(&format!(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="idle" datamodel="null">
  <state id="idle"><transition event="open"{cond} target="busy"/></state>
  <state id="busy"><transition event="close" target="idle"/></state>
</scxml>"#
            ));
            crate::analyzer::analyze(&mut model, "");
            model
        };
        let plain = document("");
        assert!(c11_compiled_machine(&plain, &plain, false, false).is_some());
        let asking = document(r#" cond="In('idle')""#);
        assert!(
            CompiledPlan::of(&asking, &asking).is_some(),
            "the plan itself takes the document"
        );
        assert!(c11_compiled_machine(&asking, &asking, false, false).is_none());
    }

    /// docs/adr/0168, stage 2: a document of the class that reads a typed
    /// payload or holds a variable of the static data model is printed as a
    /// walk over its tables' machine, whose plan names every state an effect
    /// exits and enters, in order, each with whether it is entered by default,
    /// and the exits that stop the run in each state. Red if the walk stops
    /// naming a state with nothing to run, or the lean class takes either.
    #[test]
    fn c11_rows_walk_names_every_state_an_effect_exits_and_enters() {
        let mut model = parse(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="idle" datamodel="null">
  <state id="idle"><transition event="open" target="busy"/></state>
  <state id="busy" initial="inner">
    <transition event="close" target="idle"/>
    <state id="inner"/>
  </state>
</scxml>"#,
        );
        crate::analyzer::analyze(&mut model, "");
        for (carries_payload, holds_variables) in [(true, false), (false, true)] {
            let walk = c11_compiled_machine(&model, &model, carries_payload, holds_variables)
                .expect("of the class");
            assert_eq!(walk["lean"], false, "{walk}");
            let effect_of = |state: &str, event: &str| {
                let cell = walk["states"]
                    .as_array()
                    .expect("states")
                    .iter()
                    .find(|s| s["id"] == state)
                    .and_then(|s| {
                        s["cells"]
                            .as_array()
                            .expect("cells")
                            .iter()
                            .find(|c| c["event"] == event)
                            .cloned()
                    })
                    .unwrap_or_else(|| panic!("no cell of `{state}` for `{event}` in {walk}"));
                let class = cell["candidates"][0]["effect"].as_u64().expect("an effect");
                walk["effects"][usize::try_from(class).expect("an index")].clone()
            };
            let chain = |effect: &serde_json::Value, key: &str, pool: &str| {
                let number = effect[key].as_u64().expect("a pooled chain");
                walk[pool][usize::try_from(number).expect("an index")].clone()
            };
            let close = effect_of("inner", "close");
            assert_eq!(
                chain(&close, "exits", "exit_chains"),
                serde_json::json!(["inner", "busy"])
            );
            assert_eq!(
                chain(&close, "entries", "entry_paths"),
                serde_json::json!([{ "id": "idle", "default": false, "ends": false }])
            );
            let open = effect_of("idle", "open");
            assert_eq!(
                chain(&open, "entries", "entry_paths"),
                serde_json::json!([
                    { "id": "busy", "default": true, "ends": false },
                    { "id": "inner", "default": false, "ends": false },
                ])
            );
            assert_eq!(open["next"], "inner");
            let stop = walk["stops"]
                .as_array()
                .expect("stops")
                .iter()
                .find(|s| s["id"] == "inner")
                .map(|s| s["exits"].as_u64().expect("a chain"))
                .expect("a stop of `inner`");
            assert_eq!(
                walk["exit_chains"][usize::try_from(stop).expect("an index")],
                serde_json::json!(["inner", "busy"])
            );
        }
    }

    /// A document with a `<parallel>` and a `<history>`, the stage 3 shape.
    const C11_CONFIGURED: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s" datamodel="null">
  <state id="s" initial="p">
    <history id="h" type="deep"><transition target="p"/></history>
    <parallel id="p">
      <state id="r1" initial="a1">
        <state id="a1">
          <transition event="go" target="b1"/>
          <transition event="stop" target="q"/>
        </state>
        <state id="b1"/>
      </state>
      <state id="r2" initial="a2">
        <state id="a2">
          <transition event="go" target="b2"/>
          <transition event="stop" target="q"/>
        </state>
        <state id="b2"/>
      </state>
    </parallel>
    <transition event="out" target="q"/>
  </state>
  <state id="q"><transition event="back" target="h"/></state>
</scxml>"#;

    /// docs/adr/0168, stage 3: a document with a `<parallel>` and a
    /// `<history>` is printed as a walk over its tables' machine whose plan
    /// names, by state id, what each region's atomic state asks, the conflict
    /// of two regions' transitions that both leave the `<parallel>`, what the
    /// deep history records, and the entry into the initial configuration.
    /// Red if `c11_compiled_machine` stops routing a plan of a configuration
    /// to `c11_configured_walk`, or the walk misnames a set.
    #[test]
    fn c11_configured_walk_names_the_sets_of_a_parallel_and_a_history() {
        let mut model = parse(C11_CONFIGURED);
        crate::analyzer::analyze(&mut model, "");
        let walk = c11_compiled_machine(&model, &model, false, false).expect("of the class");
        assert_eq!(walk["lean"], false, "{walk}");
        assert_eq!(walk["configured"], true, "{walk}");
        assert_eq!(walk["capacity"], 2, "{walk}");
        let go = walk["selection"]
            .as_array()
            .expect("selection")
            .iter()
            .find(|cell| cell["event"] == "go")
            .unwrap_or_else(|| panic!("no cell for `go` in {walk}"));
        let asked: Vec<(&str, &str)> = go["asks"]
            .as_array()
            .expect("asks")
            .iter()
            .map(|ask| {
                (
                    ask["state"].as_str().expect("a state"),
                    ask["candidates"][0]["source"].as_str().expect("a source"),
                )
            })
            .collect();
        assert_eq!(asked, [("a1", "a1"), ("a2", "a2")], "{walk}");
        assert_eq!(
            walk["initial"]["enter"],
            serde_json::json!(["s", "p", "r1", "a1", "r2", "a2"]),
            "{walk}"
        );
        let by_default = walk["initial"]["by_default"]
            .as_array()
            .expect("by_default");
        for region in ["r1", "r2"] {
            assert!(by_default.contains(&serde_json::json!(region)), "{walk}");
        }
        assert_eq!(
            walk["histories"],
            serde_json::json!([{
                "id": "h",
                "parent": "s",
                "records": ["a1", "b1", "a2", "b2"],
            }]),
            "{walk}"
        );
        let conflicts = walk["conflicts"].as_array().expect("conflicts");
        assert!(
            conflicts.iter().any(|pair| pair["kept_wins"] == true
                && pair["key"].as_u64()
                    == Some(
                        (pair["kept"].as_u64().expect("kept") << 16)
                            | pair["candidate"].as_u64().expect("candidate")
                    )),
            "{walk}"
        );
        let back = walk["transitions"]
            .as_array()
            .expect("transitions")
            .iter()
            .find(|transition| transition["entry"]["history"]["id"] == "h")
            .unwrap_or_else(|| panic!("no entry to `h` in {walk}"));
        assert!(
            !back["entry"]["history"]["restore"]
                .as_array()
                .expect("restore")
                .is_empty(),
            "{walk}"
        );
    }

    /// docs/adr/0168, stage 3: the walk of a plan of a configuration is printed
    /// over the tables' machine's loop with its own selection, the removal of
    /// conflicts, the history's record and its owed default content. Red if
    /// the template stops printing the configured branch.
    #[test]
    fn c11_prints_a_document_with_a_parallel_and_a_history_as_a_walk() {
        let (header, source) = c11_machine_of(C11_CONFIGURED);
        for declared in [
            "#define BRAKE_FORM SCE_MACHINE_FORM_COMPILED",
            "typedef brake_t brake_compiled_t;",
            "#define brake_machine_step brake_compiled_step",
        ] {
            assert!(header.contains(declared), "`{declared}` in:\n{header}");
        }
        for defined in [
            "static const sce_loop_t k_compiled_loop = {&k_compiled_loop_ops, &k_loop_layout};",
            "compiled_conflict(out[k].transition, candidate.transition) == BRAKE_COMPILED_KEPT_WINS",
            "sm->policy.history_records[BRAKE_HIST_H - 1u] = before & ",
            "sm->policy.history_recorded[BRAKE_HIST_H - 1u] = true;",
            "execute_history_default_content(sm, BRAKE_HIST_H);",
            "compiled_exit(sm, sm->active);",
            "case BRAKE_EVENT_GO:",
        ] {
            assert!(source.contains(defined), "`{defined}` in:\n{source}");
        }
    }
}
