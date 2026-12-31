# The model of a document names each operator it gives another (ADR 0115 D15)

Apalache 0.63.0 reads a `LAMBDA` inside another as recursive and refuses the module that holds it (`RECURSIVE LAMBDA`,
then `Apalache does not support recursive operators`). `sce-codegen model` wrote one where a statement that can fail
stands after another in a block, among other places. It now defines each such operator by a `LET`, with a name and a
type.

## Who it concerns

Who keeps the modules `sce-codegen model` writes of a `sce-static` document (`--flat` and the module itself), and who
checks them with Apalache. What the modules say is the same, and a verdict of TLC is what it was.

## What to do

- Write the modules you keep again. A module that Apalache refused by those words is read.
- A tool that finds a statement's step by its `LAMBDA` finds it as `DocThen<n>Step` or `DocGot<n>Step`, and the
  predicate of what a list, a map or a set holds as `DocHeld<n>`.
