# ADR 0246 — An author's `JSON.parse` reads to the depth every runtime reads, and a value leaves its script engine no deeper

- Status: Accepted (2026-12-25), under the owner's standing rule for design: the most long-term correct, textbook
  structure, cost ignored; decided, not asked. Of the change, the Rust Lua engine alone has been compiled and its tests
  run; nothing of the other lanes (C++, C11, Go, Python, Swift, Kotlin) has been compiled yet
- Date: 2026-12-25
- Scope: the script engines this repository links or ships a library for: QuickJS (`sce/src/scripting/JSEngine.cpp`,
  `JSEngineImpl.cpp`, `PlatformExecutionHelper.cpp`; `backends/kotlin/quickjs`), Rhino (`backends/kotlin/rhino`) and the
  Lua engines (`sce/src/scripting/LuaEngine.cpp`, `backends/{kotlin,rust,go,python}`), the Kotlin runtime and
  templates where a value leaves an engine, and the C11 and Swift templates, whose values leave as text
  `sce/include/scripting/json_builtins.lua` wrote inside the engine
- Amends: ADR 0087, "Amendment (2026-12-25)", "What is not bounded here"
- Related: ADR 0096 (a session's library loads whole or the session is not created), ADR 0098 (a value handed to a child
  is copied out of its parent's session), ADR 0176 (third-party sources are pinned releases, not patched trees), ADR
  0213 (a document's variable may take any name of the language)

## Context

ADR 0087's amendment gave every reader of JSON in every runtime one bound, 64 containers one inside another
(`sce_rust_runtime::json::MAX_DEPTH`), and closed the delivery: event data past it is no JSON to any runtime. It left
three ways the same recursion can still be entered from a document, and each can end the process.

**1. An author's own `JSON.parse`.** `<script>x = JSON.parse(_event.data.text)</script>` hands a text somebody else
wrote to the reader of the script library.

| Engine | Where it runs | What a text of nothing but `[` did |
|--------|---------------|-----------------------------------|
| QuickJS-ng 0.13.0 | C++ (the Interpreter and the generated machines that take it), Kotlin through JNI (JVM and Android) | `json_parse_value` calls itself once per container and asks nothing of the stack (`quickjs.c`, 48708; its calls at 48743 and 48781): the process ends. 80 bytes a level in a release build, so at 104857 levels of an 8 MiB stack and 13107 of a 1 MiB one |
| Rhino 1.7.15 | Kotlin on the JVM | `JsonParser` calls itself once per container: `StackOverflowError`, which is an `Error` and no `Exception`, leaves the engine, the generated code and the machine in the middle of its macrostep |
| Lua (all engines) | C++, C11, Rust, Go, Python, Swift, Kotlin | nothing: `JSON.parse` is `json_builtins.lua`'s, stops at 64 since ADR 0087's amendment and answers `nil`, as for every text it cannot read |
| the `sce-static` lowering | every backend | not reached: it has no `JSON` namespace. A text is read there by `<sce:lift>`, whose reader holds the bound |

**2. A value a script builds, copied out of its engine.** No text is needed: a loop of `a = [a]` nests as deep as it
runs, and `a.self = a` nests without end. The host copies a value out by recursion wherever one leaves the data model (a
`<param>`, a `<content expr>`, a `namelist`, the arguments of a function a host registered), and on C++ with QuickJS
after every `<script>`, whose completion value it converted though no document reads it: **`<script>a.self = a</script>`
alone ended such a process** (a Lua engine's `<script>` is lowered to statements, which complete with no value).

| Lane | Conversion | Past its stack |
|------|-----------|----------------|
| C++ on QuickJS | `JSEngine::quickJSToJSValue` | ends the process (320 bytes a level in a release build) |
| C++ on Lua | `LuaEngine::luaToScriptValue` | ends the process |
| Kotlin on QuickJS | `JSON.stringify` in the engine, then `StateMachineEngine`'s copy | ends the process (below), or the value silently became `null` |
| Kotlin on Rhino | `StateMachineEngine.valueToJson` / `handedAcrossSessions` | `StackOverflowError` out of the machine |
| Kotlin on Lua | `LuaScriptEngine.luaToKotlin` | writes past the Lua stack, which its JNI bridge never grows |
| Rust, Go, Python | `lua_value_to_script`, `luaToGo`, `_lua_to_script_value` | ends the process; a Lua error; `RecursionError` |
| C11, Swift | `JSON.stringify` of the shared library, inside Lua | a Lua error, which is a failed evaluation; no number |

**3. The engine's own check of its stack.** QuickJS refuses a call, a comparison or a `JSON.stringify` that has used its
allowance with a `RangeError`. The allowance is a number of bytes from an address it was given (1 MiB by default, and 1
MiB set by the JNI bridge), and nothing compared it with the stack the thread has. A thread of the JVM has 1 MiB in all,
part of it in use and part of it guard pages, so the check could not fire before the stack ended: on Kotlin an author's
unbounded recursion, or `JSON.stringify` of a value 5000 deep, ended the JVM rather than raising. The C++ engine runs on
a `std::thread` of the platform's default size: 8 MiB on glibc, where the check is honest, 512 KiB on macOS, 128 KiB on
musl and 1 MiB on Windows, where it is not. The wasm build of the C++ engine has no check at all: it compiles QuickJS as
for `__wasi__` (`sce/CMakeLists.txt`), which leaves the comparison out.

**How this was established.** By reading, at main 4b7c974c0b: the runtimes of this repository, the source of QuickJS-ng
0.13.0 and the classes of the Rhino 1.7.15 jar. No engine was run into any of the failures above, and no log of one
exists. For `<script>a.self = a</script>` on C++ what was read is this: the completion value of the script is the object
`a`; `JSEngine::executeScriptInternal` hands it to `quickJSToJSValue` (`JSEngineImpl.cpp`, 52); that calls itself for
each member of an object and each element of an array (863, 847) with no count and no memory of the objects it stands
in, and asks the engine's own stack check nowhere, so it returns only when the thread's stack has ended. The bytes a
level were read from the disassembly of release builds for x86-64 that were at hand, and the depths are computed from
them. One such failure was run and not read, and it is ADR 0087's: the Rust runtime's own reader of JSON, which ended
with `SIGABRT` at 200000 brackets. The tests of this change hold what each engine answers now, and that each is red
without its change is a reading too.

## Decision

### D1. `JSON.parse` reads to 64 containers, and answers a `RangeError` past it

Every ECMAScript engine's `JSON.parse` refuses a text that opens a container inside 64 others, before its parser is
called. The bound is ADR 0087's, one number, for the reason given there: a value a document parsed is a value it may
save, send or hand on, and nothing past 64 can be read again by anybody.

**How.** When a session is created, before any text of its document runs, the property `parse` of its `JSON` is replaced
by a function of the runtime. It takes `ToString` of its first argument once, scans that text's brackets (the scan of
every other reader: `SCE::JsonText::nestsTooDeep`, Kotlin `Json.nestsTooDeep`), throws, or calls the function that stood
there with the text and the reviver. The property keeps its attributes and the function its `name` (`parse`) and
`length` (2), so nothing but the refusal tells it from the one it replaced.

- **An author who captures `JSON.parse`** (`var p = JSON.parse`) captures the bounded one: it is the only one the
  session's scripts ever see.
- **An author who replaces it** runs his own function, in the engine's interpreter, whose calls the engine counts (D3,
  D4). The runtime's own readings do not go through the document's `JSON` (ADR 0213), except in the two Kotlin engines
  that name it, and those scan first.
- **A reviver** is applied by the engine's own `JSON.parse` to a value of at most 64 containers, as before.
- **On an ordinary text** the cost is one more pass over it, and on QuickJS one more conversion of the string to UTF-8;
  both are linear and neither allocates per value. It has not been measured.

**The error is a `RangeError`.** ECMA-262 has `JSON.parse` throw a `SyntaxError` for a text that is not JSON (25.5.1),
and says of the two errors that a `SyntaxError` "indicates that a parsing error has occurred" and a `RangeError`
"indicates a value that is not in the set or range of allowable values" (20.5.5). A text of 65 arrays is JSON: a
`SyntaxError` would tell the author his sender writes no JSON, which is false, and a document that catches one to try
another reading would take it. What is refused is how much of it there is, and that is what engines say of a text or a
call past their resources: QuickJS-ng reads the same text with a `RangeError` from release 0.14.0 on (`json_parse_value`
asks `js_check_stack_overflow` first). The message names the bound. Uncaught, it is a failed evaluation like any other:
`error.execution`.

The text is judged by its brackets alone, so a text that opens 65 containers and is not JSON either is a `RangeError`
too, the order a delivery is judged in (`tooDeep` before `notJson`).

**Lua's own `JSON.parse` keeps answering `nil`.** The library answers `nil` for a text that is not JSON, where
ECMAScript throws; that divergence is older than this record and has its own register
(`tests/ecmascript/lua_engine_divergences.json`). A text past the bound is answered as every other text the library does
not read; a third behaviour for one cause would be one more thing for a document to tell apart.

### D2. A value leaves its engine no deeper than 64, and one that does not leave is not judged

A conversion that copies a value out of a script engine counts the containers it stands in, and one more than 64 fails
the whole conversion at once: the evaluation it was made for has failed, and the document meets `error.execution` where
it would for an expression that throws. A value that holds itself fails the same way, by the same count, with no search
for the cycle. The number is ADR 0087's again: a value leaves to become JSON text or a child's data, and past the bound
nobody reads it.

What stays in the engine keeps any depth: a variable, an `<assign>` (which the engine runs itself on every lane), what
one script leaves for the next. The bound is on a crossing and not on what a script may hold. Whether the value of a
`<data expr>` or the collection of a `<foreach>` crosses is each lane's own ("Consequences").

- **The completion value of a `<script>`** is nobody's: no attribute reads it. The C++ engine converts it for a host
  that asks through `IScriptEngine::executeScript`, and one that cannot be copied is now answered as `undefined`, with
  the script a success, because it ran.
- **Kotlin** copies a value where it leaves the expression that gave it, inside that expression's own `try`
  (`StateMachineEngine.carriedOut`, which the templates call at a `<param>`, a `namelist` and an argument of an
  `<invoke>`). It kept the engine's handle and wrote the JSON later, outside every `try`, so a refusal there would have
  left the macrostep half done. A value whose engine will not write it as JSON, one that holds itself, is refused too:
  it was the text `null`, sent as if the author had written it.
- **C11 and Swift** copy no value: the `JSON.stringify` of the shared library writes it inside Lua and the text leaves.
  A generated chunk asks the library's `JSON._carried_out` around each expression whose value it writes, in the
  evaluation that gives the value and before it is put beside others, so a refusal is that one expression's. The walk
  stops at the bound, and a value within it is walked twice.
- **The arguments of a function a host registered** are copied under the same bound, and a refusal is thrown into the
  script that made the call: as a `RangeError` on QuickJS, as an error of the call on Lua.

The bound is on depth and not on size: a value of 40 levels that holds each level twice is 2^40 values to a copy that
writes a tree, as it is to `JSON.stringify`.

### D3. QuickJS's allowance is the stack its thread has

The allowance is the least of 1 MiB and what is left of the calling thread's stack, kept from its end by a reserve (128
KiB, or a quarter of what is left on a smaller stack) for the guard pages and for the native functions that run between
two of the engine's checks. The bounds of the stack are asked of the platform (`pthread_getattr_np`,
`pthread_get_stackaddr_np`, `GetCurrentThreadStackLimits`, `emscripten_stack_get_end`); on a platform that is not asked
the allowance is 256 KiB. The JNI bridge judges it at every entry, since a session is entered from whichever thread its
machine runs on; the C++ engine on its worker thread, and at each operation where the build has no threads.

**The wasm build stands outside this decision.** An allowance is nothing to a QuickJS compiled without the comparison,
so a recursion with no end, or a `JSON.stringify` of a value deeper than the stack, ends the module there as it did
("What is left"). D1 and D2 count containers and ask no stack, so they hold there as on every lane.

So `JSON.stringify` needs no bound of its own. The value it writes stands in the session already, the text it answers is
a string (whoever reads it holds the bound of a reader), and where the value is deeper than the stack it is a
`RangeError`, wherever the engine asks its stack. Refusing it at 64 would take from a document what works.

### D4. Rhino's `StackOverflowError` is a failed evaluation; no other `Error` is

Every place `RhinoScriptEngine` evaluates or converts turns a `StackOverflowError` into a `ScriptEngineException`, which
is what generated code answers with `error.execution`. It is the one `Error` that says something about the script: the
JVM throws it at the call that found no room, unwinds the frames up to the handler, and the thread and the heap stand as
they were. The session's scope holds what the script had written by then, as after any script that throws half way.

- **`OutOfMemoryError` is let through.** The heap is the process's and not the evaluation's: whoever allocates next
  fails, the handler included, and the allocation that failed may have been another thread's. A machine that raised
  `error.execution` and ran on would run on a heap that has nothing left.
- **Every other `Error` is let through** (`LinkageError`, `InternalError`, `AssertionError`): each is a defect of the
  program or of the JVM, and an `error.execution` would hide it in a document that has a transition for it.
- **The body of a `<foreach>`** runs inside the engine's method, and is the machine's code, not the script's: a
  `StackOverflowError` it lets out is not caught there. The engine catches around the array's evaluation and the writes
  of the item and the index.

A `catch` of the script's own does not see it: Rhino's interpreter hands an `Error` of the JVM to no script, so the
whole evaluation fails, where on QuickJS the script may catch the `RangeError`.

An author's unbounded recursion in *interpreted* Rhino is not this case: the interpreter's frames are objects of the
heap and its depth has no limit by default (`maximumInterpreterStackDepth`, 2^31 - 1), so it ends in `OutOfMemoryError`.
That is left as it is and listed below.

## Alternatives

**A wrapper written in ECMAScript.** The same place and the same semantics, with the scan in the engine's interpreter:
some tens of bytecodes for each character of every text a document ever parses. The native function costs a pass of a
`switch` over bytes, and the scan is the one already written and tested for each lane.

**A bounded scan before the parser, without a wrapper.** There is no such place for an author's call: his script calls
the function the engine installed, so what is called has to be replaced. The scan and the wrapper are one answer, and
the readings the runtime itself makes (`_event.data`, `<data>` content) already scan before they call.

**A fix in the engine's source.** It is upstream's to make and upstream has made it: QuickJS-ng checks its stack in
`json_parse_value` from 0.14.0 on. Taking that release is right, and is not this decision:

- its refusal is at the end of the stack, so the depth differs by build, by thread and by how deep the caller stands,
  and one document answers differently on two runtimes;
- it is only as good as the allowance it compares with, which D3 is about;
- the sources of QuickJS are a pinned release this repository fetches and does not patch (ADR 0176), and Rhino is a jar.

So moving the pin to 0.14.0 or later is recommended, under D1 and D3 and not in place of them, and stands first in "What
is left".

**A `SyntaxError`, or `undefined`.** The first is weighed in D1. The second is no answer of the function: a document
would read a member of it and raise `TypeError` somewhere else.

**Bounding what a script may hold.** An engine has no place to judge it (`a = [a]` is an assignment), and SCXML lays no
limit on a value of the data model.

**Counting in `JSON.stringify` with a replacer.** A replacer is called for every member of every value, to refuse what
the engine's own check refuses once it is honest.

## Consequences

- A document that parsed a text nested deeper than 64 now meets a `RangeError`, and one that sent such a value, or
  handed it to a child or a host's function, meets `error.execution`. The migration guide says so.
- On the C++ lanes, Rust, Go, Python and Kotlin on Lua, a `<data expr>` is evaluated and then set, so its value crosses
  out and back: one deeper than 64 is a `<data>` that could not be initialised. Kotlin on QuickJS and on Rhino, C11 and
  Swift keep it in the engine. The difference is not new (a function or an object's identity is lost on the same lanes);
  it is closed by initialising `<data>` as `<assign>` writes, which is its own change.
- On the C++ lanes, Rust, Go and Python the collection of a `<foreach>` is copied out whole, so one that nests past 64
  is an array that could not be read, and the `<foreach>` is `error.execution`. Kotlin on its three engines, C11 and
  Swift walk it in the engine. Kotlin on Lua copied each item out and back; its item is now the array's own element, as
  on QuickJS and Rhino, so an `<assign>` to a member of it writes the object the array holds.

## What is left

- **The pin of QuickJS-ng moves to 0.14.0 or later: recommended work.** From that release on `json_parse_value` asks the
  engine's stack check before it descends ("Alternatives"), which stands under D1's bound for any text that reaches the
  parser by a way this record did not close, and is honest since D3. It is a change of its own: one entry of
  `third_party/dependencies.json`, and every lane that links QuickJS (C++, Kotlin on the JVM and on Android) judged
  again on the new release.
- **The wasm build compiles QuickJS's check of its stack out** (D3). `sce/CMakeLists.txt` defines `__wasi__` for it and
  says that the address the check compares does not work there, which this record did not examine. The end of a module's
  stack is asked already (`emscripten_stack_get_end`), but a module spends the stack of its host too, which nothing
  names, so taking the define out needs a run that shows which of the two ends first.
- **A condition that is an object** is converted on C++ (`GuardHelper.h`, `StateMachine.cpp`) before its truth is taken,
  so `cond="cyclic"` is a failed evaluation there and true elsewhere. It ended the process before.
- **Interpreted Rhino has no limit on an author's recursion** (D4). A limit is one call,
  `Context.setMaximumInterpreterStackDepth`; its number is a decision about what a document may ask, and needs a
  measurement of what one frame takes.
- **C11 hands a child's values to a depth of 16** (`SCE_MAX_HANDED_VALUE_DEPTH`), a number of its arena, where every
  other lane now hands 64.
- **A value of 64 levels under the name of a `<param>`** leaves, and the object that names it makes the event's data
  65: its receiver refuses it (`tooDeep`) or reads it as a text. The sender is told nothing. A crossing that knew what
  its value is for would count the object around it; `evaluateExpression` does not know, on any lane.
- **What a host puts into a session** (`setVariable` with a value of its own) is pushed by recursion and not counted. A
  value read from a text is within the bound; one a host builds in its own language is as deep as it was built.
- **On C++ with Lua, a function a host registered is called with `undefined` for a table**, where QuickJS hands it the
  object. The bound is not the cause and does not change it.
