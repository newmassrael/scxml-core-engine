# A tree's actions run side by side and none reads what the tree writes (ADR 0097, amendment of 2026-12-26)

The actions of a declared tree (`tools/codegen/trees/<tree>.toml`) run on the slots of the jobserver a build names:
cargo's in a build script, GNU make's in a recipe marked as a make of its own. The files written are the same.

## Who it concerns

A repository that declares its own trees and writes them with `sce-codegen materialize` or
`sce_build::action::build_script::materialize_trees`, and a program that calls
`sce_build::action::materialize::materialize` itself.

## What to do

- **A generation that reads a file its own tree writes, or looks for one, is refused**, naming the generation, the
  file and the generation that writes it. It read what the checkout held of that file before, so the tree depended on
  whether it had been written there. Generate from what the file is made from, or declare the two in two trees, the one
  that is read first.
- **`sce-codegen materialize` outside a jobserver** runs one generation at a time as before; `--jobs <N>` runs N.
- **`materialize` and the type `Jobs`**: the function takes a `&Jobs` between the store and the tree.
  `Jobs::of_environment(count)` takes the slots of the environment's jobserver, and `count` at a time where there is
  none; `Jobs::count(NonZeroUsize::MIN)` is what it did before.
- **A store of your own** (`ContentStore`) is called from several threads at once, so it has to be `Sync`.
