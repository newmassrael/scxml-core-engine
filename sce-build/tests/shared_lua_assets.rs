// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
//! The Lua sources every engine loads have exactly one definition.
//!
//! `sce/include/scripting/*.lua` is that definition. Six of the seven
//! backends reach it directly — C++ through a CMake-generated header, Rust
//! through `include_str!`, Kotlin through a Gradle copy, Python through the
//! repository path, C11 through a codegen-time embed, Swift through a link
//! that `embedInCode` compiles into the module — and Go cannot, because
//! `go:embed` refuses paths outside the module. Go therefore keeps a byte
//! copy, and a byte copy with nothing checking it is a second definition
//! waiting to disagree.
//!
//! That matters more for `ecma_semantics.lua` than for anything else here:
//! it defines what `==` and `+` *mean*, so a drifted copy would not crash,
//! it would answer differently on one backend.

use std::path::{Path, PathBuf};

use sce_build::generator::Language;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// Every `(canonical source, copy)` pair a backend maintains.
const COPIES: &[(&str, &str)] = &[
    (
        "sce/include/scripting/json_builtins.lua",
        "backends/go/lua/json_builtins.lua",
    ),
    (
        "sce/include/scripting/ecma_semantics.lua",
        "backends/go/lua/ecma_semantics.lua",
    ),
];

#[test]
fn every_copied_lua_asset_is_byte_identical_to_its_source() {
    for (source, copy) in COPIES {
        let source_path = repo_root().join(source);
        let copy_path = repo_root().join(copy);
        let source_bytes = std::fs::read(&source_path)
            .unwrap_or_else(|e| panic!("read {}: {e}", source_path.display()));
        let copy_bytes = std::fs::read(&copy_path)
            .unwrap_or_else(|e| panic!("read {}: {e}", copy_path.display()));
        assert_eq!(
            source_bytes, copy_bytes,
            "{copy} has drifted from {source}. The copy exists because `go:embed` \
             cannot reach outside the module, not because the two are allowed to \
             differ — copy the source over it rather than editing the copy."
        );
    }
}

/// The file that must reference the semantics asset for `language`, and the
/// token that shows it is loaded rather than merely mentioned.
///
/// One arm per backend, no catch-all: a backend added to `Language::ALL` does
/// not compile here until its loader is named, so it cannot be the one engine
/// this test never looked at.
///
/// `None` is a backend with no Lua engine at all, which has nothing to load
/// the file. Every backend has one now (Swift was the last, until its `SceLua`
/// target landed), and a backend that does not stays `None` here, in the commit
/// that adds it, until its loader is written.
fn loader_of(language: Language) -> Option<(&'static str, &'static str)> {
    match language {
        Language::Rust => Some(("backends/rust/lua/src/lib.rs", "ecma_semantics.lua")),
        Language::Cpp => Some(("sce/src/scripting/LuaEngine.cpp", "ECMA_SEMANTICS_LUA")),
        Language::Kotlin => Some((
            "backends/kotlin/lua/src/main/kotlin/com/sce/scripting/lua/LuaScriptEngine.kt",
            "loadEcmaSemantics()",
        )),
        Language::Go => Some(("backends/go/lua/lua_engine.go", "ecmaSemanticsLua")),
        Language::Python => Some((
            "backends/python/runtime/sce_runtime/scripting/lua_engine.py",
            "ecma_semantics.lua",
        )),
        Language::C11 => Some((
            "tools/codegen/templates/c/scriptengine.jinja2",
            "ecma_semantics_lua_c",
        )),
        Language::Swift => Some((
            "backends/swift/runtime/Sources/SceLua/EcmaScriptLibrary.swift",
            "PackageResources.ecma_semantics_lua",
        )),
    }
}

/// Every engine that runs generated Lua loads the semantics file.
///
/// The emitted code calls `_scxml_add`, `_scxml_eq` and the bit helpers by
/// name. An engine that skips the file does not fail to build — it fails at
/// the first `+` in a document, at runtime, in whatever language embeds it.
/// So the load is asserted from the outside, once, rather than trusted to
/// six separate reviews.
#[test]
fn every_lua_engine_loads_the_shared_semantics() {
    let mut missing = Vec::new();
    for (file, token) in Language::ALL
        .iter()
        .filter_map(|language| loader_of(*language))
    {
        let path = repo_root().join(file);
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        if !text.contains(token) {
            missing.push(format!(
                "{file} does not load the shared semantics ({token})"
            ));
        }
    }
    assert!(
        missing.is_empty(),
        "an engine runs generated Lua without the definitions that Lua calls:\n{}",
        missing.join("\n")
    );
}

/// An interpreter holding both shared assets, loaded the way the generated C11
/// bootstrap loads them: in pieces, one `execute_script` each. The tests below
/// ask it different questions, so the loading is written once.
fn an_engine_loaded_the_way_c11_loads_the_assets(session: &str) -> sce_rust_lua::LuaEngine {
    use sce_build::filters::c11_lua_chunks;
    use sce_rust_runtime::scripting::IScriptEngine;

    let engine = sce_rust_lua::LuaEngine::new();
    engine
        .create_session(session)
        .expect("the session is created");

    // Loaded the way the generated C11 bootstrap loads them: separately, in
    // order, into the one state. `_scxml_truthy` is a per-engine native that
    // `Boolean` calls, and this engine installs it with the session.
    for (name, source) in [
        ("ecma_semantics.lua", sce_build::filters::ECMA_SEMANTICS_LUA),
        ("json_builtins.lua", sce_build::filters::JSON_BUILTINS_LUA),
    ] {
        // Every PARAGRAPH first, one `execute_script` each. This is the worst
        // split the budget can ever produce, and asserting it is what keeps
        // the test from depending on where the boundaries happen to fall
        // today: measured while writing this, a blank line inserted into a
        // function body did not break the shipped chunking, because the
        // budget put the boundary somewhere else. It would break as soon as
        // the file grew. Asked this way, it breaks now.
        for (i, paragraph) in source.split("\n\n").enumerate() {
            if paragraph.trim().is_empty() {
                continue;
            }
            engine
                .execute_script(session, paragraph)
                .unwrap_or_else(|e| {
                    panic!(
                        "{name} paragraph {i} is not a complete Lua chunk: {e}\n\
                     The C11 embed splits this file on blank lines and hands each \
                     piece to a separate luaL_dostring, discarding the result — so \
                     a blank line inside a definition costs that definition, \
                     silently, on that backend only, as soon as the budget puts a \
                     boundary there."
                    )
                });
        }

        // Then the split that actually ships, so a change to the budget or the
        // joining is measured too rather than inferred from the paragraphs.
        for (i, chunk) in c11_lua_chunks(source).iter().enumerate() {
            engine
                .execute_script(session, chunk)
                .unwrap_or_else(|e| panic!("{name} chunk {i} does not load on its own: {e}"));
        }
    }
    engine
}

/// The C11 embed loads the shared assets in pieces — and the pieces work.
///
/// C11 cannot open a file at runtime, so codegen carries the same Lua as a
/// sequence of `luaL_dostring` calls, one per chunk, because ISO C99
/// guarantees only 4095 characters in a string literal. Two things could go
/// wrong there and neither is loud: a boundary could fall inside a function
/// body, and the generated code discards every `luaL_dostring` result, so a
/// chunk that failed to compile would leave its definitions simply absent.
/// The C11 suite would stay green — no W3C fixture calls `'a'.substring(0,1)`
/// — and a consumer's document would fail at runtime instead.
///
/// So the split is executed here rather than reviewed: the chunks go into one
/// interpreter one at a time, in order, and then the definitions are called.
#[test]
fn the_c11_embed_chunks_load_and_define_what_they_claim() {
    use sce_rust_runtime::scripting::{IScriptEngine, ScriptValue};

    let session = "c11-embed-probe";
    let engine = an_engine_loaded_the_way_c11_loads_the_assets(session);

    // Named one by one rather than by counting definitions: what matters is
    // that the call works, and a count would pass against a chunk that
    // defined a function whose body had been cut in half.
    for (expression, expected) in [
        (
            "_scxml_substring('abcdef', 1, 3)",
            ScriptValue::String("bc".into()),
        ),
        ("_scxml_charat('abc', 1)", ScriptValue::String("b".into())),
        (
            "_scxml_tolowercase('AbC')",
            ScriptValue::String("abc".into()),
        ),
        ("#_scxml_split('a,b', ',')", ScriptValue::Int(2)),
        ("String(42)", ScriptValue::String("42".into())),
        ("Number('42')", ScriptValue::Int(42)),
        ("Boolean(0)", ScriptValue::Bool(false)),
        ("JSON.stringify(1)", ScriptValue::String("1".into())),
    ] {
        let answered = engine
            .evaluate_expression(session, expression)
            .unwrap_or_else(|e| panic!("`{expression}` after the chunked load: {e}"));
        assert_eq!(
            answered, expected,
            "`{expression}` answered {answered:?} after the chunks were loaded the \
             way C11 loads them"
        );
    }
}

/// A float the chunked file writes is the one the table says
/// (ARCHITECTURE.md, "JSON Number Text").
///
/// A C11 machine that holds a script engine writes through the `JSON.stringify`
/// of the shared Lua, loaded in the pieces above, and no C11 test reads the
/// table through it. The helpers of the digit search are `JSON._` members rather
/// than file-locals only because of this split, so the split is what is measured
/// here: each double of `tests/json_text/real_text.json`, given as its IEEE 754
/// bits, goes to the chunk-loaded interpreter and what it writes must be the
/// table's text.
#[test]
fn the_c11_embed_chunks_write_a_float_as_ecmascript_spells_it() {
    use sce_rust_runtime::scripting::{IScriptEngine, ScriptValue};

    let session = "c11-embed-real-text";
    let engine = an_engine_loaded_the_way_c11_loads_the_assets(session);
    let table_path = repo_root().join("tests/json_text/real_text.json");
    let table: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(&table_path)
            .unwrap_or_else(|e| panic!("read {}: {e}", table_path.display())),
    )
    .expect("the real-text table is JSON");
    let cases = table["cases"].as_array().expect("the table has cases");
    // A floor, not an equality: adding a case must not have to touch it, but a
    // table that stopped being read must not pass either.
    assert!(cases.len() >= 40, "the table lost cases: {}", cases.len());

    let mut disagreements = Vec::new();
    for case in cases {
        let name = case["name"].as_str().expect("a case has a name");
        let bits = u64::from_str_radix(case["bits"].as_str().expect("a case has bits"), 16)
            .expect("bits are hexadecimal");
        let text = case["text"].as_str().expect("a case has text");
        engine
            .set_variable(session, "v", ScriptValue::Double(f64::from_bits(bits)))
            .unwrap_or_else(|e| panic!("{name}: the value was not handed to the engine: {e}"));
        match engine.evaluate_expression(session, "JSON.stringify(v)") {
            Ok(ScriptValue::String(written)) if written == text => {}
            other => disagreements.push(format!(
                "{name}: JSON.stringify wrote {other:?}, the table says {text}"
            )),
        }
    }
    assert!(
        disagreements.is_empty(),
        "the chunk-loaded JSON.stringify disagrees with the float table:\n{}",
        disagreements.join("\n")
    );
}

/// A value leaves the engine of a C11 or a Swift machine, whose generated chunks write it
/// as text in here, no deeper than any runtime reads a text (docs/adr/0246, D2).
///
/// The question is asked of the chunk-loaded interpreter, as the generated chunk asks it:
/// around the expression, inside the writer. A value at the bound is written; one level
/// more, a level reached beside shallower ones, and a value that holds itself each fail
/// the evaluation, and the sentence names the bound.
#[test]
fn a_value_is_written_out_of_the_engine_to_the_bound() {
    use sce_rust_runtime::json::MAX_DEPTH;
    use sce_rust_runtime::scripting::{IScriptEngine, ScriptValue};

    let session = "c11-embed-depth";
    let engine = an_engine_loaded_the_way_c11_loads_the_assets(session);
    engine
        .execute_script(
            session,
            "function nested(levels) local v = 1; for _ = 1, levels do v = {v} end; return v end \
             held = {}; held.self = held",
        )
        .expect("the values are made");
    let written = |value: &str| {
        engine.evaluate_expression(
            session,
            &format!("_sce_engine.JSON.stringify(_sce_engine.JSON._carried_out(({value})))"),
        )
    };
    let text = |levels: usize| "[".repeat(levels) + "1" + &"]".repeat(levels);

    for levels in [0, 1, MAX_DEPTH] {
        assert_eq!(
            written(&format!("nested({levels})")).expect("a value within the bound is written"),
            ScriptValue::String(text(levels)),
            "{levels} levels"
        );
    }
    for past in [
        format!("nested({})", MAX_DEPTH + 1),
        format!("{{1, {{2}}, {{a = nested({MAX_DEPTH})}}}}"),
        "held".to_string(),
    ] {
        let refused = written(&past).expect_err("a value past the bound is not written");
        assert!(
            refused.to_string().contains(&format!(
                "the value nests deeper than the {MAX_DEPTH} levels a value leaves its script \
                 engine at, or holds itself"
            )),
            "`{past}` is refused for another reason: {refused}"
        );
    }
}
