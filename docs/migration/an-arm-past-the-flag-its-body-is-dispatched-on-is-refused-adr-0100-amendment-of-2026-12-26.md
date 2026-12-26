# An arm past the flag its body is dispatched on is refused (ADR 0100, amendment of 2026-12-26)

## Who it concerns

It concerns a codec that dispatches a body on a flag with fewer bits than the `value` of an `<sce:arm>` of that body,
where the body takes its tag from its caller. No codec of the repository is one.

## What to do

- **`sce-codegen` refuses, for every language, a `<sce:variant-dispatch>` whose flag has fewer bits than the `value` of
  an `<sce:arm>` of the body it dispatches**, where that body has no `tag=` on its `<sce:variant>`: at an embed, an arm
  and the `<sce:default>` (`validation/attribute-rule-violated`, at the dispatch). A `<sce:refuse>` of such a body was
  refused so before.
- The codec was generated, and no frame it read held the arm. At an embed and beside a flag outside the tag it wrote a
  value of the arm with the low bits of the arm's number, a frame of another arm or of the default.
- **Widen the flag to the arm's bits**, or give the arm a `value` the flag has. A body with `tag=` keeps its arms.
