# A C11 parent writes the tag of the arm its body crossed (ADR 0072, amendment of 2026-12-15)

## Who it concerns

A C11 codec changes only where an `<sce:arm>` or the `<sce:default>` holds a body it hands bits of its header by
`<sce:variant-dispatch>`, and that body has an arm or a catch-all with `unbuilt="cross"`. No codec of the repository is
one, and no other language's code changes.

## What to do

- **In a build without the arm's feature, a crossed body decoded from a frame is written back with its own tag.**
  `{codec}_encode` wrote 0 into the flag, a frame of another arm, where the flag lies outside the variant's tag, and
  answered `SCE_FORGE_CODEC_INCONSISTENT_SOURCE` for the value the decode had just made where it lies inside. A body the
  parent embeds was written right before.
- **A parent of a body whose `<sce:default>` names a feature compiles in a build without it.** The header named the
  constant of the catch-all, which that build does not declare.
- Nothing is to be changed in a consumer's code.
