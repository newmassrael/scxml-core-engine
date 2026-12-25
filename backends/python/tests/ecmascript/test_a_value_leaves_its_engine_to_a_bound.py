# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""How deep a value leaves the script engine that holds it (docs/adr/0246, D2).

A script nests a value with no text at all: ``a = {a}`` in a loop, or
``a.self = a``, which has no end. The engine copies it out by recursion, and
past the interpreter's limit that was a ``RecursionError``, which no
``except _ScriptError`` of a generated machine holds. The Rust, Go, C++ and
Kotlin engines are held to the same cases.
"""

from __future__ import annotations

from typing import Any, List

import pytest

from sce_runtime.saved_json import JSON_MAX_DEPTH
from sce_runtime.scripting.i_script_engine import (
    ScriptError,
    ScriptValue,
    ScriptValueKind,
)
from sce_runtime.scripting.lua_engine import LuaScriptEngine


def _nested_session(engine: LuaScriptEngine) -> None:
    """Values nested to the bound and one past it, by arrays and by objects,
    and one that holds itself."""
    engine.create_session("s")
    engine.execute_script(
        "s",
        f"""
        atTheBound = {{}} pastIt = {{{{}}}} objects = {{}} pastObjects = {{a = {{}}}}
        for i = 2, {JSON_MAX_DEPTH} do
            atTheBound = {{atTheBound}} pastIt = {{pastIt}}
            objects = {{a = objects}} pastObjects = {{a = pastObjects}}
        end
        ring = {{}} ring.self = ring
        """,
    )


def _depth_of(value: Any) -> int:
    if isinstance(value, dict):
        value = list(value.values())
    if not isinstance(value, list):
        return 0
    return 1 + max((_depth_of(held) for held in value), default=0)


def test_a_value_leaves_its_session_to_the_bound_and_not_past_it() -> None:
    engine = LuaScriptEngine()
    _nested_session(engine)
    for read in (engine.evaluate_expression, engine.get_variable):
        for deepest in ("atTheBound", "objects"):
            assert _depth_of(read("s", deepest).to_python()) == JSON_MAX_DEPTH, deepest
        for kept in ("pastIt", "pastObjects", "ring"):
            with pytest.raises(ScriptError, match="nests deeper than the 64 levels"):
                read("s", kept)
    # The session keeps what stays in it, and goes on.
    assert engine.evaluate_expression("s", "ring.self == ring").bool_val is True


def test_a_script_that_ran_is_a_success_whatever_it_completes_with() -> None:
    """No attribute of a document reads what a script completes with."""
    engine = LuaScriptEngine()
    _nested_session(engine)
    completed = engine.execute_script("s", "ran = true return ring")
    assert completed.kind is ScriptValueKind.UNDEFINED
    assert engine.get_variable("s", "ran").bool_val is True


def test_a_host_is_not_called_with_a_value_that_stays() -> None:
    """A function of the host is called with a copy of each argument. One that
    is not copied is refused into the script that made the call, which may
    catch it, and the host is not called."""
    engine = LuaScriptEngine()
    calls: List[List[ScriptValue]] = []

    def tell_the_host(args: List[ScriptValue]) -> ScriptValue:
        calls.append(args)
        return ScriptValue.of(True)

    _nested_session(engine)
    engine.register_global_function("tellTheHost", tell_the_host)
    with pytest.raises(ScriptError):
        engine.evaluate_expression("s", "tellTheHost(ring)")
    caught = engine.evaluate_expression("s", "(pcall(tellTheHost, ring))")
    assert caught.bool_val is False
    assert calls == [], "the host was handed a value its session kept"
    assert engine.evaluate_expression("s", "tellTheHost(objects)").bool_val is True
    assert len(calls) == 1
