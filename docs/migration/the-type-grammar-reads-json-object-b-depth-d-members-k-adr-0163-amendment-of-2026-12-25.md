# The type grammar reads `json_object[B, depth D, members K]` (ADR 0163, amendment of 2026-12-25)

## Who it concerns

An author whose document writes the type, or declares an import alias or an
`<sce:helper>` named `member`; a Rust host of a machine that holds such an object; a tool that reads the AST of a forge
document or a payload schema; and Rust code that matches over the types `sce_build` reads or over its errors. A document
that writes neither the type nor such a callable is read and generated as before.

## What to do

- A document may write the type, a JSON object of no schema bounded in bytes, levels and members, as a field of an event
  schema, a variable of a `sce-static` statechart or an `optional` of either (docs/SCE_ACCEPTED_SUBSET.md section 2.15).
  Every other place refuses it by name. The Rust backend serves one in a `sce-static` machine; `check -l <language>` and
  `generate` of every other refuse a document that holds one as `generate/unsupported-feature`, naming the place, the
  type and the lanes that serve it.
- `member` is a name of the expression vocabulary, its twenty-third (section 3.4.1), so an import alias or an
  `<sce:helper>` named `member` is refused where it is declared as `validation/duplicate-id`: rename it. A value named
  `member`, a variable, a field or a parameter, stays what it was.
- A member's text is compared with a string literal as the canonical text it is, a string with its quotes: write
  `member(v, 'state') === '"open"'`, and `=== '1'` for a number, however the source spells it. A literal that is the
  canonical text of no JSON value (`'open'`, `'1.0'`, `''`, the members of an object in another order) is refused as
  `expression/type-mismatch`, whose message names the one that was meant.
- A Rust host meets a value as `sce_forge_runtime::json_object::JsonObject<B, D, K, S>` in a payload it raises or is
  handed, in the snapshot of a published variable and in a `<donedata>`. `as_str()` is its canonical text and
  `member(name)` one member's; `sce_rust_runtime::json_object::read` makes one of any text, or answers why not. Two are
  equal when they say the same thing, whatever the bounds of each. A method of the host (`<sce:action>`) is given none,
  only the text of a member.
- A saved state holds a variable of the type as the JSON object it is, and its shape names the three bounds by their
  numbers, so a build that moves one has another shape, as for a text's bound. A `<sce:migration>` from the old shape to
  the new needs no element for a bound that was raised, and is refused for one that was lowered.
- A tool that reads the AST of a forge document meets an arm more of its two type definitions,
  `{"json_object": …, "depth": …, "members": …}` (`apis/forge-ast.v1.schema.json`), and one that reads a payload
  schema the keywords `x-sce-max-depth` and `x-sce-max-members` beside `{"type":"object"}`
  (`schemas/sce-payload-schema.v1.schema.json`).
- Give code that matches over `sce_build::forge::value_type::TypeOf`, or over the errors of a grammar or a JSON binding
  of a type, without a default arm a case for it.
- Code that takes `ExprError::OptionalReadUnproven` apart reads `elem`, what the optional value holds, where it read
  `record`: `true` was `OptionalElem::Record`.
