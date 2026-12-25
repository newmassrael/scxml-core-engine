# A script reads a JSON text to 64 levels, and a value leaves its script engine no deeper (ADR 0246)

## Who it concerns

One for each script engine. What an engine did before was read
from its code and its library's, and not run (ADR 0246, "How this was established").

## What to do

- **An author's `JSON.parse` throws a `RangeError` for a text that nests past 64**, on every engine that runs the
  author's own ECMAScript. Before, it read such a text to whatever the thread's stack held and then ended the process.
  A document that parses a text somebody sent catches it, or meets `error.execution`. A text that is no JSON is the
  `SyntaxError` it was.
- **A value that nests past 64, or holds itself, is not copied out of the engine**: the `<param>`, `<content expr>` or
  `namelist` name that would have carried it is an expression that failed, which is `error.execution`. Before, a value
  too deep for the stack, or one that holds itself, ended the process on the engines the rows below name, and one
  between the two left. A variable, an `<assign>` or a `JSON.stringify` inside the engine keeps any depth.
- **A `<data expr>` and the collection of a `<foreach>`** are copied out on C++, Rust, Go and Python, so they are held
  to it there too; on Kotlin with Lua the `<data expr>` is. The other lanes keep both in the engine.
- **C++, QuickJS**: `IScriptEngine::evaluateExpression` and `getVariable` answer such a value with an error whose
  message is `JsonText::valueNestsTooDeep()`. `executeScript` answers a script that ran with a success whose value is
  undefined where its completion value cannot be copied: `<script>a.self = a</script>` is a script and not the end of
  the program. A function given to `registerGlobalFunction` is not called with an argument that cannot be copied; the
  script that called it meets a `RangeError`.
- **C++, QuickJS, a thread with a small stack**: a recursion of a script is refused with the engine's `RangeError` where
  the thread ends, at most 1 MiB of it as before. On a platform that gives a thread less (macOS, musl) it ended the
  process, so a script that recursed further there than now stands was never safe. The wasm build compiles this check
  of QuickJS out, as it did, so a recursion with no end still ends the module there.
- **C++, Lua**: `evaluateExpression`, `getVariable` and `executeScript` answer as on QuickJS. A table that nests past the
  bound, or holds itself, ended the process.
- **Rust**: `evaluate_expression` and `get_variable` of the Lua engine answer `ScriptError::RuntimeError` for such a value,
  and `execute_script` answers `ScriptValue::Undefined` for a script that ran and completed with one. A function given to
  `register_global_function` or `bind_native_object` is not called with one; the script that called it meets an error.
- **Go**: `EvaluateExpression` and `GetVariable` of the Lua engine answer an error for such a value. Before, one the Lua
  stack held came back at any depth.
- **Python**: `evaluate_expression` and `get_variable` of the Lua engine raise `ScriptError` for such a value, where it was
  a `RecursionError` out of the machine, and `execute_script` answers `undefined` for a script that ran and completed with
  one. A function given to `register_global_function` is not called with one; the script that called it meets an error.
- **C11, Swift**: these machines write a value as text inside their engine, so nothing ended the process, and a value of
  65 levels or more was sent as a text its receiver does not read as a value. The `<param>`, `namelist` name or
  `<content>` that reads one is an expression that failed, as on every other engine. Generated machines ask
  `JSON._carried_out` of the shared library: a C11 machine carries the library it was generated with, and a Swift
  machine has to be compiled with the `SceLua` of the same release.
- **Kotlin**: a value a `<param>`, a `namelist` name or a `<donedata>` carries is copied out of the engine where it is
  evaluated, by `StateMachineEngine.carriedOut`, which generated machines now call: compile a regenerated machine with
  the runtime of the same release. An `<invoke namelist>` name whose value does not leave starts no child, as one that
  names no location starts none.
- **Kotlin, an engine of your own**: `EngineHeldValue.toJson` throws `ScriptEngineException` for a value the engine will
  not write, and no longer answers the text `null` for it. `null` stays the answer for a value JSON cannot express.
- **Kotlin, QuickJS**: a value the engine would not write as JSON (one that holds itself, a `toJSON` that throws) went
  out as `null`; its expression now fails. A recursion of a script, and a `JSON.stringify` of a value nested past the
  stack, ended the JVM; each is a `RangeError` the script may catch, else a failed evaluation.
- **Kotlin, Lua**: `evaluateExpr` and `getVariable` throw `ScriptEngineException` for a value past the bound, or one that
  holds itself. A value nested past some twenty containers was written past the end of the Lua stack, in either
  direction. The item of a `<foreach>` is the array's own element and no copy of it, as on QuickJS and Rhino: an
  `<assign>` to a member of an item now writes the object the array holds.
- **Kotlin, Rhino**: a script that spends its thread's stack is a `ScriptEngineException` of the engine call that ran it,
  which a machine answers with `error.execution`. The `StackOverflowError` went through the machine and left it in the
  middle of a macrostep. An `OutOfMemoryError`, and a stack overflow of the body of a `<foreach>`, still go through.
