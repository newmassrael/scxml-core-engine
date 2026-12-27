// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The languages of the script engines a generated machine may carry, as the
//! manifest and a diagnostic name them.

/// The language a machine's expressions are actually evaluated in.
///
/// A document declares `datamodel="ecmascript"`, and a consumer reasonably
/// reads that attribute as the answer. It is not — but not for the reason
/// this comment used to give, which was "SCE ships no ECMAScript engine:
/// the expression is parsed at generation time and emitted as **Lua**".
/// Measured 2026-08-27 (`docs/SCE_LUA_TRANSLATION_SEAM.md`): SCE ships two
/// ECMAScript engines and both are defaults — QuickJS on C++
/// (`SCE_SCRIPT_ENGINE=quickjs`) and Rhino on Kotlin
/// (`W3CTestBase.DEFAULT_ENGINE`) — and on those two backends the emitted
/// machine hands the engine the author's ECMAScript rather than Lua.
///
/// What is true is narrower and is the reason this field exists: the answer
/// is the TARGET BACKEND's, not the document's. Four backends receive Lua
/// that `sce-build/src/ecmascript/` lowered at generation time
/// (`docs/SCE_ACCEPTED_SUBSET.md` §B.2, "What `ecmascript` currently
/// means"); two receive source.
///
/// Reported on the manifest because that gap cost a downstream consumer a
/// round in 2026-08: their guards were ECMAScript source, they worked, and
/// nothing on any surface said which language would run them — so the
/// consumer had to probe an expression before daring to write it. The
/// prose has said this for a while; what was missing was a place a
/// program reads.
///
/// ⚠ It IS per-backend, and this constant used to deny that. The doc here
/// read "Not per-backend: the lowering happens in `sce-build`, before any
/// backend renders, so every language's generated machine evaluates the
/// same Lua", and `script_engine_language` was hard-coded to Lua for every
/// target. Measured 2026-08-27 and written up in
/// `docs/SCE_LUA_TRANSLATION_SEAM.md`: four backends do receive lowered Lua
/// (`to_lua_guard` / `to_lua_expr` in their templates), and **C++ and Kotlin
/// do not** — they hand the engine the author's ECMAScript source, which is
/// why each carries a runtime rewriter. So a C++ or Kotlin host obeying the
/// manifest supplied a Lua engine for a machine that speaks ECMAScript to
/// it, and both of those backends default to an ECMAScript engine
/// (`SCE_SCRIPT_ENGINE=quickjs`, `W3CTestBase.DEFAULT_ENGINE="rhino"`).
///
/// Which Lua differs among the four (`docs/SCE_ACCEPTED_SUBSET.md` records
/// the go-lua standard-library divergence), and that is a separate question
/// from which language the source was translated into.
///
/// The mapping lives on `LanguageTemplates::script_engine_language`
/// so it has one home, and a test binds it to the templates.
pub const SCRIPT_ENGINE_LANGUAGE_LUA: &str = "lua";

/// The other answer: the engine is handed the author's ECMAScript.
///
/// Spelled here rather than at the two call sites so the wire vocabulary is
/// one list, and so the schema's `enum` can be checked against it.
pub const SCRIPT_ENGINE_LANGUAGE_ECMASCRIPT: &str = "ecmascript";

/// Every value the wire surface admits for `script_engine_language`.
///
/// A test asserts this equals the schema's `enum`, and that every
/// [`crate::language::Language`] maps into it — so a seventh backend, or a
/// third engine language, cannot reach the wire without both lists moving.
pub const SCRIPT_ENGINE_LANGUAGES: &[&str] = &[
    SCRIPT_ENGINE_LANGUAGE_LUA,
    SCRIPT_ENGINE_LANGUAGE_ECMASCRIPT,
];
