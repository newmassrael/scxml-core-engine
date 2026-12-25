# A script reads a JSON text to 64 levels, and a value leaves its script engine no deeper (ADR 0246)

## Who it concerns

One for each script engine.

## What to do

- **An author's `JSON.parse` throws a `RangeError` for a text that nests past 64**, on every engine that runs the
  author's own ECMAScript. Before, it read such a text to whatever the thread's stack held and then ended the process.
  A document that parses a text somebody sent catches it, or meets `error.execution`. A text that is no JSON is the
  `SyntaxError` it was.
- **A value that nests past 64, or holds itself, is not copied out of the engine**: the `<param>`, `<content expr>`,
  `namelist` name or `<data expr>` that would have carried it is an expression that failed, which is
  `error.execution`. Before, a value too deep for the stack, or one that holds itself, ended the process, and one
  between the two left. A variable, an `<assign>` or a `JSON.stringify` inside the engine keeps any depth.
- **C++, QuickJS**: `IScriptEngine::evaluateExpression` and `getVariable` answer such a value with an error whose
  message is `JsonText::valueNestsTooDeep()`. `executeScript` answers a script that ran with a success whose value is
  undefined where its completion value cannot be copied: `<script>a.self = a</script>` is a script and not the end of
  the program. A function given to `registerGlobalFunction` is not called with an argument that cannot be copied; the script
  that called it meets a `RangeError`.
- **C++, QuickJS, a thread with a small stack**: a recursion of a script is refused with the engine's `RangeError` where
  the thread ends, at most 1 MiB of it as before. On a platform that gives a thread less (macOS, musl, Emscripten) it
  ended the process, so a script that recursed further there than now stands was never safe.
