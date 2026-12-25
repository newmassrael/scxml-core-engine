# The type grammar reads `json_object[B, depth D, members K]` (ADR 0163, amendment of 2026-12-25)

## Who it concerns

An author whose document writes the type; a tool that reads the AST of a
forge document or a payload schema; and Rust code that matches over the types `sce_build` reads or over its errors. A
document that writes no such type is read and generated as before.

## What to do

- A document may write the type, a JSON object of no schema bounded in bytes, levels and members, as a field of an event
  schema, a variable of a `sce-static` statechart or an `optional` of either (docs/SCE_ACCEPTED_SUBSET.md section 2.15).
  Every other place refuses it by name. No lane serves one yet, so `check -l <language>` and `generate` refuse a
  document that holds one as `generate/unsupported-feature`, naming the place and the type.
- A tool that reads the AST of a forge document meets an arm more of its two type definitions,
  `{"json_object": …, "depth": …, "members": …}` (`apis/forge-ast.v1.schema.json`), and one that reads a payload
  schema the keywords `x-sce-max-depth` and `x-sce-max-members` beside `{"type":"object"}`
  (`schemas/sce-payload-schema.v1.schema.json`).
- Give code that matches over `sce_build::forge::value_type::TypeOf`, or over the errors of a grammar or a JSON binding
  of a type, without a default arm a case for it.
- Code that takes `ExprError::OptionalReadUnproven` apart reads `elem`, what the optional value holds, where it read
  `record`: `true` was `OptionalElem::Record`.
