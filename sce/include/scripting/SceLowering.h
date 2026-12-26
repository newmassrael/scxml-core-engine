// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

#pragma once

#include <cstddef>

/**
 * @file SceLowering.h
 * @brief The C surface over `sce-build`'s ECMAScript frontend.
 *
 * The other half of this contract is `sce-build/crates/facade/ffi.rs`. The two are
 * hand-written and therefore able to drift, which is why
 * `ffi_header_matches_surface` compares them: a header that promises an
 * entry point the library no longer exports is a clean compile and a
 * link error, and one whose signature has silently changed is worse than
 * that.
 *
 * ## Why the engine calls this at all
 *
 * Because there is nothing else left to call. `EcmaScriptToLuaTransformer`
 * rewrote the author's ECMAScript into Lua as TEXT, without parsing it, so
 * it could not say where an operand ended; the frontend behind this header
 * parses. It is no longer the FIRST of two answers — it is the only one,
 * and text it refuses is refused (§scxml-5.9.1) rather than guessed at.
 * `docs/SCE_LUA_TRANSLATION_SEAM.md` is why, and its `retire-rewriter` row
 * is what holds the engine to it.
 *
 * How MANY is deliberately not written here. That file is the one thing
 * that knows, its suite is red in both directions, and the number moved
 * three times on 2026-08-29 alone — a count restated beside the file
 * that owns it is the defect the whole D1 ledger was written against.
 *
 * The owner's decision on 2026-08-29 was to link it and retire the
 * rewriter. This header is the first half of that: the rewriter is still
 * here and still the fallback.
 *
 * ## Refusal is an answer
 *
 * Every `sce_lower_*` returns NULL when the frontend will not lower the
 * text — it did not parse, or it names something the scope does not
 * declare. A caller is expected to have a path for that; `LuaEngine`
 * falls back to the rewriter, which is what lets this be adopted one
 * class of expression at a time instead of all at once.
 *
 * ## The stack it takes
 *
 * These functions work on the stack of the thread that calls them, and go a
 * call deeper for each level the text nests. How deep a text may nest is
 * bounded: past 256 levels it is refused, as any text the frontend does not
 * read is (docs/SCE_ACCEPTED_SUBSET.md §3.10). So what they take is bounded
 * too, and a thread that calls one has `SCE_LOWERING_STACK_KIB` left.
 *
 * That number is of the build cmake/SCEBuildLowering.cmake makes, which is
 * optimised, and is more than twice what the deepest text takes on Linux on
 * x86-64 (2.1 MiB): the rest is for the frames of another system and another
 * processor. A library built without optimisation takes several times as much,
 * and no number is stated for one.
 *
 * The first thread of a program has 8 MiB on Linux and macOS and 1 MiB on
 * Windows. A thread that is started has what its starter gives it, which is
 * 1 MiB for one of Java and 128 KiB for one of musl where nobody says.
 *
 * ## Ownership
 *
 * A non-NULL result is the caller's, and is released exactly once with
 * `sce_lower_free`. A scope handle is the caller's from `sce_scope_new`
 * to `sce_scope_free`.
 */

/// The KiB of stack a thread that calls `sce_scope_declare_chunk` or an
/// `sce_lower_*` of an optimised build has left.
/// `sce-build/tests/ffi_header_parity.rs` holds the deepest text to half of it.
#define SCE_LOWERING_STACK_KIB 6144

extern "C" {

/// An opaque handle to the set of names the frontend may resolve.
///
/// The scope is the SELECTOR, not configuration: the frontend refuses
/// any expression naming something the scope has not been told about,
/// so how much a caller declares is exactly how much it gets answered.
/// An EMPTY scope is therefore a meaningful question rather than a
/// degenerate one — it asks whether the expression can be answered
/// without the caller naming anything, which admits the CLOSED
/// expressions and nothing else. `LuaEngine` began there and now
/// declares what its session holds; `SCE::LoweringScope` is the C++
/// side of that, and the only caller of this surface in the engine.
struct SceLoweringScope;

/// Open a scope with nothing declared.
SceLoweringScope *sce_scope_new(void);

/// Declare one name, as a `<data id>` does.
void sce_scope_declare(SceLoweringScope *scope, const char *name);

/// Declare whatever a chunk's top level introduces, as a document-level
/// `<script>` does at load time (W3C SCXML, §scxml-5.8).
void sce_scope_declare_chunk(SceLoweringScope *scope, const char *source);

/// Release a scope. NULL is accepted.
void sce_scope_free(SceLoweringScope *scope);

/// Lower a value expression. NULL if the frontend refuses.
char *sce_lower_value(const char *source, const SceLoweringScope *scope);

/// Lower a condition — the result is a Lua boolean.
char *sce_lower_condition(const char *source, const SceLoweringScope *scope);

/// Lower a statement sequence.
char *sce_lower_script(const char *source, const SceLoweringScope *scope);

/// Lower an assignment target. No scope: a location names what it writes.
char *sce_lower_location(const char *source);

/// Release what an `sce_lower_*` returned. NULL is accepted.
void sce_lower_free(char *text);

}  // extern "C"
