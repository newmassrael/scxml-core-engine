# A Rust `ScriptValue` holds a JSON value by its text (ADR 0163, amendment of 2026-12-25)

## Who it concerns

Rust alone: a host whose code matches over `sce_rust_runtime::ScriptValue`,
and one whose Event I/O Processor or invoker reads the value of a `<param>`.

## What to do

- `sce_rust_runtime::ScriptValue` has a variant more, `Json(String)`: one JSON value by its own text, written where it
  stands as it is. Give a `match` over the enum without a default arm a case for it. `script_value_to_json` and
  `script_value_to_wire_string` write the text, and the Lua engine parses it as it parses event data.
- A host's Event I/O Processor or invoker that reads the value of a `<param>` takes the variant for what it is, the JSON
  of an object, an array or a number whose digits no other variant holds. A `<send>` or a `<donedata>` that carries a
  JSON object of no schema makes one, and no document written before that type existed does.
