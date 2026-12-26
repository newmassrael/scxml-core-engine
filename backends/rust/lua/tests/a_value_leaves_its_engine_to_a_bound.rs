// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// How deep a value leaves the script engine that holds it (docs/adr/0246, D2).
//
// A script nests a value with no text at all: `a = {a}` in a loop, or
// `a.self = a`, which has no end. The engine copies it out by recursion, and
// past the thread's stack that ends a Rust process, which no caller catches.
// The Kotlin, C++, Go and Python engines are held to the same cases.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use sce_rust_lua::LuaEngine;
use sce_rust_runtime::json::MAX_DEPTH;
use sce_rust_runtime::scripting::NativeMethod;
use sce_rust_runtime::{IScriptEngine, ScriptValue};

/// A session holding values nested to the bound and one past it, by arrays and
/// by objects, and one that holds itself.
fn nested_session(engine: &LuaEngine, session: &str) {
    engine
        .create_session(session)
        .expect("the session is created");
    engine
        .execute_script(
            session,
            &format!(
                "atTheBound = {{}} pastIt = {{{{}}}} objects = {{}} pastObjects = {{a = {{}}}} \
                 for i = 2, {MAX_DEPTH} do \
                 atTheBound = {{atTheBound}} pastIt = {{pastIt}} \
                 objects = {{a = objects}} pastObjects = {{a = pastObjects}} \
                 end \
                 ring = {{}} ring.self = ring"
            ),
        )
        .expect("a script nests what it likes");
}

fn depth_of(value: &ScriptValue) -> usize {
    match value {
        ScriptValue::Array(items) => 1 + items.iter().map(depth_of).max().unwrap_or(0),
        ScriptValue::Object(members) => 1 + members.values().map(depth_of).max().unwrap_or(0),
        ScriptValue::Null
        | ScriptValue::Undefined
        | ScriptValue::Bool(_)
        | ScriptValue::Int(_)
        | ScriptValue::Double(_)
        | ScriptValue::String(_)
        | ScriptValue::Dom(_) => 0,
        ScriptValue::Json(text) => {
            panic!("the engine answers its own values, not a text of JSON: {text}")
        }
    }
}

/// A function of a host that counts how often it is called.
fn counted(calls: &Arc<AtomicUsize>) -> NativeMethod {
    let calls = Arc::clone(calls);
    Box::new(move |_| {
        calls.fetch_add(1, Ordering::SeqCst);
        ScriptValue::Bool(true)
    })
}

#[test]
fn a_value_leaves_its_session_to_the_bound_and_not_past_it() {
    let engine = LuaEngine::new();
    nested_session(&engine, "s");
    for deepest in ["atTheBound", "objects"] {
        for read in [
            engine.evaluate_expression("s", deepest),
            engine.get_variable("s", deepest),
        ] {
            assert_eq!(
                depth_of(&read.expect("a value at the bound leaves")),
                MAX_DEPTH,
                "{deepest}"
            );
        }
    }
    for kept in ["pastIt", "pastObjects", "ring"] {
        for read in [
            engine.evaluate_expression("s", kept),
            engine.get_variable("s", kept),
        ] {
            let refused = read.expect_err("a value past the bound stays").to_string();
            assert!(
                refused.contains("nests deeper than the 64 levels"),
                "{kept}: {refused}"
            );
        }
    }
    assert_eq!(
        engine
            .evaluate_expression("s", "ring.self == ring")
            .expect("the session goes on"),
        ScriptValue::Bool(true),
        "the session keeps what stays in it"
    );
}

/// No attribute of a document reads what a script completes with, so a script
/// that ran is a success whether or not that can be copied out.
#[test]
fn a_script_that_ran_is_a_success_whatever_it_completes_with() {
    let engine = LuaEngine::new();
    nested_session(&engine, "s");
    assert_eq!(
        engine
            .execute_script("s", "ran = true return ring")
            .expect("the script ran"),
        ScriptValue::Undefined
    );
    assert_eq!(
        engine.get_variable("s", "ran").expect("get_variable"),
        ScriptValue::Bool(true)
    );
}

/// A function of the host is called with a copy of each argument. One that is
/// not copied is refused into the script that made the call, which may catch
/// it, and the host is not called: whichever way the function was registered.
#[test]
fn a_host_is_not_called_with_a_value_that_stays() {
    let engine = LuaEngine::new();
    let calls = Arc::new(AtomicUsize::new(0));
    // Before the session is created, and after it.
    assert!(engine.register_global_function("before", counted(&calls)));
    nested_session(&engine, "s");
    assert!(engine.register_global_function("after", counted(&calls)));
    assert!(engine.bind_native_object("s", "host", vec![("method".to_string(), counted(&calls))]));

    for call in ["before", "after", "host.method"] {
        engine
            .evaluate_expression("s", &format!("{call}(ring)"))
            .expect_err("the call fails");
        assert_eq!(
            engine
                .evaluate_expression("s", &format!("(pcall({call}, ring))"))
                .expect("the script catches it"),
            ScriptValue::Bool(false),
            "{call}"
        );
        assert_eq!(calls.load(Ordering::SeqCst), 0, "{call} reached the host");
        engine
            .evaluate_expression("s", &format!("{call}(objects)"))
            .expect("a value at the bound is an argument");
        assert_eq!(calls.swap(0, Ordering::SeqCst), 1, "{call}");
    }
}
