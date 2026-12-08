# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""A datamodel variable is a Lua global of the session under its id, and
``JSON``, ``tostring`` and ``rawset`` are ids. The shared runtime holds Lua's
library and ``JSON`` in ``_sce_engine`` when the session is made, and no
variable's id begins with ``_`` (docs/adr/0213, step 5c); the engine and the
runtime's reads go through it. The Rust and Go engines are held to the same
cases.
"""

from __future__ import annotations

from sce_runtime.datamodel_read import read_json
from sce_runtime.scripting.i_script_engine import ScriptValue, language_object
from sce_runtime.scripting.lua_engine import LuaScriptEngine


def _shadowed_session(engine: LuaScriptEngine, session: str) -> None:
    engine.create_session(session)
    engine.execute_script(session, "xs = {1, 2}")
    # ``rawset`` last: the write of a new global went through it.
    for name in ("JSON", "tostring", "rawset"):
        engine.set_variable(session, name, ScriptValue.of(f"#{name}"))


def test_the_engine_says_where_it_holds_the_library() -> None:
    assert language_object(LuaScriptEngine(), "JSON") == "_sce_engine.JSON"


def test_a_structured_read_does_not_read_a_variable_named_json() -> None:
    engine = LuaScriptEngine()
    _shadowed_session(engine, "s")
    assert read_json(engine, "s", "xs") == "[1,2]"
    # The control: the bare name is the variable, so the read above does not
    # reach the table by it.
    try:
        engine.evaluate_expression("s", "JSON.stringify(xs)")
        refused = False
    except Exception:
        refused = True
    assert refused, "the variable named JSON does not stand where the table's name is"


def test_a_new_global_is_written_with_rawset_taken() -> None:
    engine = LuaScriptEngine()
    _shadowed_session(engine, "s")
    engine.execute_script("s", "later = 4")
    value = engine.evaluate_expression("s", "_sce_engine.tostring(later)")
    assert value.string_val == "4"
