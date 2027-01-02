# A view relates and sums decimals on Rust, ADR 0162

A view may compare, join, group, order and sum the fields of type `decimal(P, S)` of its tables, compute with them in its
expressions and hold them in its result, where the build refused it before. A decimal is compared by the number it
denotes: `2.5` of a `decimal(4, 1)` and `2.50` of a `decimal(9, 2)` are one value of a join, a group or a key
(docs/adr/0162, D2 and D11; `SCE_FORGE.md`, section 4.13).

## Who it concerns

- The author of a view, and a Rust host of one.
- A crate that calls `sce_forge_runtime::view_maintenance` by hand, or that builds a unit generated before this change:
  `Aggregate::Sum` names what it adds.

## What to do

- Hold a `<sce:sum>` of decimals in a decimal field of no fewer fraction digits, wide enough for the largest sum the
  bound of the table reaches: a `decimal(9, 2)` over 10000 rows needs `decimal(13, 2)`. A field that may not hold it is
  `view/aggregate-may-overflow`, as an integer's is.
- Round where the document says how: `quantize`, `roundingMul` and `roundingDiv` are written in a view as in any
  expression, and one the build cannot prove total is `view/expression-may-fail`. A divisor must be proved not to be 0.
- In the tables `sce-codegen view eval` reads, write a decimal as its text: `"price": "2.50"`. It prints one the same way.
- Generate every unit of a view again with the runtime of the same commit. In code that builds an `Aggregate::Sum`, write
  `of: Summed::Integer` for `floating: None` and `of: Summed::Floating(format)` for `floating: Some(format)`.
- The model of a document that computes with a decimal is refused by name, as before.
