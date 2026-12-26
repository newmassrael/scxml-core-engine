# An element declarations of two kinds derive is refused (ADR 0058, amendment of 2026-12-26)

## Who it concerns

It concerns a codec in which two of a length, a count, the variant's tag, a gate and a dispatch derive one field or one
flag. No codec of the repository is one, and no generated code changes.

## What to do

- **`sce-codegen` refuses, for every language, a codec in which declarations of two kinds name one field or one flag**
  (`codec/constraint-on-derived-element`, at the row of the field or the flag, naming both). The encode computes such an
  element from what the declaration names, and has one place for the two. Among them:
  - a `<sce:variant-dispatch>` on the flag that is the codec's own variant tag (`tag="head.kind"`), or at a
    `<sce:embed>` on a flag that a tag with `tag-except` covers;
  - a `<sce:variant-dispatch>` on a flag that a `sce:present-if="head.K"` reads by itself;
  - a `sce:present-if` that reads the flag that is the codec's own variant tag by itself;
  - a number that two of `sce:length-field`, `count=` and `sce:length-from` name, or that one of them names and that is
    also the variant's tag or a dispatched flag.
- **Give one of the two declarations a field or a flag of its own**, or remove it. A flag the tag covers leaves the tag
  where `tag-except` names it too, and the `value` of each arm then has none of its bits.
- Several fields of one length, several lists of one count and several bodies of one encoded length are declarations of
  one kind, and are held to agree as before.
