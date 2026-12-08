// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A datamodel variable is a Lua global of the session under its id, and
// `JSON`, `tostring` and `rawset` are ids. The shared runtime holds Lua's
// library and `JSON` in `_sce_engine` when the session is made, and no
// variable's id begins with `_` (docs/adr/0213, step 5c); the engine and the
// runtime's reads go through it. The Go and Python engines are held to the
// same cases.

use sce_rust_lua::LuaEngine;
use sce_rust_runtime::helpers::datamodel_read::read_json;
use sce_rust_runtime::{IScriptEngine, ScriptValue};

fn shadowed_session(engine: &LuaEngine, session: &str) {
    engine
        .create_session(session)
        .expect("the session is created");
    engine
        .execute_script(session, "xs = {1, 2}")
        .expect("an array is set");
    // `rawset` last: the write of a new global went through it.
    for name in ["JSON", "tostring", "rawset"] {
        engine
            .set_variable(session, name, ScriptValue::String(format!("#{name}")))
            .expect("any name is a variable");
    }
}

#[test]
fn the_engine_says_where_it_holds_the_library() {
    assert_eq!(LuaEngine::new().held_language_objects(), "_sce_engine");
}

#[test]
fn a_structured_read_does_not_read_a_variable_named_json() {
    let engine = LuaEngine::new();
    shadowed_session(&engine, "s");
    assert_eq!(
        read_json(&engine, Some("s"), "xs").as_deref(),
        Some("[1,2]")
    );
    // The control: the bare name is the variable, so the read above does
    // not reach the table by it.
    assert!(engine
        .evaluate_expression("s", "JSON.stringify(xs)")
        .is_err());
}

#[test]
fn a_new_global_is_written_with_rawset_taken() {
    let engine = LuaEngine::new();
    shadowed_session(&engine, "s");
    engine
        .execute_script("s", "later = 4")
        .expect("a new global's write read the variable named rawset");
    assert_eq!(
        engine
            .evaluate_expression("s", "_sce_engine.tostring(later)")
            .ok(),
        Some(ScriptValue::String("4".to_string()))
    );
}
