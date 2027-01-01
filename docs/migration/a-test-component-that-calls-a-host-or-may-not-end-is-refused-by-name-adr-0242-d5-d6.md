# A test component that calls a host or may not end is refused by name (ADR 0242, D5, D6)

## Who it concerns

It concerns who writes a `test-component`, and a program that takes the codes of SCE's diagnostics as a closed list.

## What to do

- A component holding `<sce:action>` is refused where it is read, on every backend, as `test-profile/host-operation`.
  Six backends refused it before as `generate/unsupported-feature`, and C++ generated a header that did not compile.
- A component whose macrostep the structure of the document does not prove to end (an eventless cycle, an eventless
  transition with no target, a loop of the internal queue) is refused as `test-profile/unbounded-macrostep`. Write
  the iteration with a `<foreach>` over a bounded list, or with a branch on the snapshot, which puts a round
  between two iterations.
- Both are new codes, so a reader of the diagnostics with a closed list of codes gains two.
