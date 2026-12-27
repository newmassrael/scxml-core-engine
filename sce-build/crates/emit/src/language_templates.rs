// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What the templates compiled into the generator say of a backend: whether they
//! lower a document's expressions while they render or hand the engine the author's
//! text, for which engine an artifact can be asked for, and which of their sites
//! nobody has judged.
//!
//! Each answer is read off the text of the templates and none is listed, so moving a
//! backend is an edit of its templates. What a language is by itself, its names and
//! the directories of its trees, is [`crate::language`]'s to say.

use crate::language::Language;
use crate::template_lexing::set_bindings as jinja_set_bindings;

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
    /// The same role [`crate::language::Language::ALL`] plays for backends, and it exists for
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
            ScriptEngineTarget::EcmaScript => {
                crate::script_engine_language::SCRIPT_ENGINE_LANGUAGE_ECMASCRIPT
            }
            ScriptEngineTarget::Lua => crate::script_engine_language::SCRIPT_ENGINE_LANGUAGE_LUA,
        }
    }

    /// Parse the flag value. Accepts exactly the wire vocabulary, so a
    /// caller cannot spell the selection one way and read it back another.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            crate::script_engine_language::SCRIPT_ENGINE_LANGUAGE_ECMASCRIPT => {
                Some(ScriptEngineTarget::EcmaScript)
            }
            crate::script_engine_language::SCRIPT_ENGINE_LANGUAGE_LUA => {
                Some(ScriptEngineTarget::Lua)
            }
            _ => None,
        }
    }
}

/// What the templates compiled into the generator say of a backend.
///
/// A trait and no methods of [`Language`] itself: the crate that holds the languages
/// is compiled without the templates (docs/adr/0245).
pub trait LanguageTemplates: Copy {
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
    fn script_engine_language(self) -> &'static str;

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
    ///   [`two_armed_default`] is where it is made, one backend at a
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
    fn default_script_engine_target(self) -> ScriptEngineTarget;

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
    fn can_lower_expressions_on_request(self) -> bool;

    /// Whether this backend's templates lower expressions through the
    /// build-time ECMAScript frontend, rather than emitting the author's
    /// source for an engine to deal with at run time.
    ///
    /// Read off the embedded template tree — the same registry the renderer
    /// uses — so the answer cannot drift from what is actually rendered.
    /// Ownership comes from [`Language::template_owned_subdir`], which is the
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
    fn lowers_expressions_at_build_time(self) -> bool;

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
    fn writes_saved_state(self) -> bool;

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
    fn supports_script_engine_target(self, target: ScriptEngineTarget) -> bool;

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
    fn unmigrated_expression_sites(self) -> Vec<String>;

    /// Sites that mention a model expression, are not prose, and reach a
    /// callee this file does not know.
    ///
    /// ⚠ The escape hatch's escape hatch. A destination in neither
    /// [`crate::language_templates::ENGINE_ENTRY_POINTS`] nor [`crate::language_templates::INERT_DESTINATIONS`] is one nobody has
    /// judged, and judging it by silence would drop it out of the migration
    /// population without a word — which is exactly how the seam document's
    /// own table came to miss five helpers, and how this scan lost the
    /// `<script>` body for a round.
    ///
    /// So the unknown callees are listed rather than assumed benign. Each one
    /// is a decision someone has to make once: it evaluates (add it to
    /// `ENGINE_ENTRY_POINTS`) or it does not (say so where it is used).
    fn unclassified_expression_sites(self) -> Vec<String>;

    /// Template expressions that DO route through the pair filter.
    ///
    /// The independent witness for [`Self::unmigrated_expression_sites`].
    /// "No sites remain" and "the scan found nothing" are the same answer
    /// from that function alone, and a gate that asked it twice would report
    /// a broken scanner as a finished migration — offering the Lua target to
    /// a backend that never moved a line. This counts the other side, so the
    /// two can only agree when the scanner is working.
    fn migrated_expression_sites(self) -> Vec<String>;
}

impl LanguageTemplates for Language {
    fn script_engine_language(self) -> &'static str {
        self.default_script_engine_target().wire_name()
    }

    fn default_script_engine_target(self) -> ScriptEngineTarget {
        match (
            self.lowers_expressions_at_build_time(),
            self.can_lower_expressions_on_request(),
        ) {
            (true, _) => ScriptEngineTarget::Lua,
            (false, false) => ScriptEngineTarget::EcmaScript,
            (false, true) => two_armed_default(self),
        }
    }

    fn can_lower_expressions_on_request(self) -> bool {
        owns_a_template(self)
            && has_an_expression_site(self)
            && self.unmigrated_expression_sites().is_empty()
            && self.unclassified_expression_sites().is_empty()
    }

    fn lowers_expressions_at_build_time(self) -> bool {
        const GUARD_LOWERING_FILTER: &str = "to_lua_guard";

        crate::template_registry::EMBEDDED_TEMPLATES
            .iter()
            .filter(|(name, _)| self.owns_template(name))
            .any(|(_, body)| strip_jinja_comments(body).contains(GUARD_LOWERING_FILTER))
    }

    fn writes_saved_state(self) -> bool {
        const SAVED_SHAPE: &str = "static_saved_shape";

        crate::template_registry::EMBEDDED_TEMPLATES
            .iter()
            .filter(|(name, _)| self.owns_template(name))
            .any(|(_, body)| strip_jinja_comments(body).contains(SAVED_SHAPE))
    }

    fn supports_script_engine_target(self, target: ScriptEngineTarget) -> bool {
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

    fn unmigrated_expression_sites(self) -> Vec<String> {
        expression_sites_with_role(self, ExpressionSiteRole::EngineBound)
    }

    fn unclassified_expression_sites(self) -> Vec<String> {
        expression_sites_with_role(self, ExpressionSiteRole::Unadjudicated)
    }

    fn migrated_expression_sites(self) -> Vec<String> {
        expression_sites_with_role(self, ExpressionSiteRole::Migrated)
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
fn two_armed_default(language: Language) -> ScriptEngineTarget {
    match language {
        Language::Kotlin => ScriptEngineTarget::Lua,
        Language::Cpp => ScriptEngineTarget::EcmaScript,
        Language::Rust | Language::Go | Language::Python | Language::C11 | Language::Swift => {
            unreachable!(
                "{language:?} carries BOTH arms now — it can emit the author's text and it can \
             be asked to lower — so its default stopped being forced and became a \
             choice. Give it an arm here naming the host fact that decides it; falling \
             through to another backend's answer would make the choice by accident."
            )
        }
    }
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
fn has_an_expression_site(language: Language) -> bool {
    !expression_sites(language).is_empty()
}

/// Whether any template in the embedded tree is this backend's.
fn owns_a_template(language: Language) -> bool {
    crate::template_registry::EMBEDDED_TEMPLATES
        .iter()
        .any(|(name, _)| language.owns_template(name))
}

/// Every expression site this backend owns, paired with the role it plays.
///
/// ONE walk, read three ways below. The three answers used to carry three
/// copies of this loop and three transcriptions of the field list, which
/// is the shape that lets a scan and its own independent witness disagree
/// about what they scanned.
fn expression_sites(language: Language) -> Vec<(String, ExpressionSiteRole)> {
    let mut sites = Vec::new();
    for (name, body) in crate::template_registry::EMBEDDED_TEMPLATES.iter() {
        if !language.owns_template(name) {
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
fn expression_sites_with_role(language: Language, role: ExpressionSiteRole) -> Vec<String> {
    expression_sites(language)
        .into_iter()
        .filter(|(_, actual)| *actual == role)
        .map(|(site, _)| site)
        .collect()
}

/// `{# … #}` blocks removed, everything else untouched.
///
/// Used where a template is READ as evidence of what it emits: a comment is
/// documentation, and counting it as behaviour is how a scan reports a
/// backend doing something it only talks about. Unterminated openers swallow
/// the rest of the body, which is the safe direction — a malformed template
/// contributes no evidence rather than false evidence.
pub(crate) fn strip_jinja_comments(body: &str) -> String {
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
pub(crate) enum ExpressionSiteRole {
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
    /// [`crate::language::Language::migrated_expression_sites`] for why counting this side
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
pub(crate) fn template_expression_sites(lines: &[&str]) -> Vec<(String, ExpressionSiteRole)> {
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
pub(crate) fn classify_expression_site(
    lines: &[&str],
    index: usize,
    needle: &str,
) -> ExpressionSiteRole {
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
pub(crate) fn written_by_a_literal_door(needle: &str) -> bool {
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
