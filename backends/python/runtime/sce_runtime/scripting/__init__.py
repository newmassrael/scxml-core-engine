# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
"""sce_runtime.scripting — script engine layer (W3C SCXML 5.3 / 5.5 / 5.10).

1:1 family port of the C++ / Rust / Go / Kotlin / C11 ScriptEngine
pattern. Generated `*_sm.py` modules route every author expression
through this layer instead of Python `eval()`. The default backend is
`LuaScriptEngine` (lupa); consumers construct an instance and pass it
to `Engine(policy, script_engine=...)` (Engine DI Parity RFC)."""

from .i_script_engine import (
    IScriptEngine,
    NativeMethod,
    ReadOnlySystemVariableError,
    ScriptError,
    ScriptLibraryNotLoaded,
    ScriptRuntimeError,
    ScriptSyntaxError,
    ScriptValue,
    ScriptValueKind,
    SessionNotFoundError,
    SetCurrentEventArgs,
    StateQueryCallback,
    VariableNotDeclaredError,
    language_object,
)
from .lua_engine import LuaScriptEngine

__all__ = [
    "IScriptEngine",
    "LuaScriptEngine",
    "NativeMethod",
    "ReadOnlySystemVariableError",
    "ScriptError",
    "ScriptLibraryNotLoaded",
    "ScriptRuntimeError",
    "ScriptSyntaxError",
    "ScriptValue",
    "ScriptValueKind",
    "SessionNotFoundError",
    "SetCurrentEventArgs",
    "StateQueryCallback",
    "VariableNotDeclaredError",
    "language_object",
]
