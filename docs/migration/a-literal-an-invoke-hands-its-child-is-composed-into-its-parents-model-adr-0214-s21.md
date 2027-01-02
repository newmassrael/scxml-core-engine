# A literal an invoke hands its child is composed into its parent's model (ADR 0214, S21)

A machine whose `<invoke>` hands its child a literal (`<param name="announce" expr="true"/>`) has its properties judged
with the child in its model, which starts at the value handed in place of the one its own `<data>` writes. It was
refused before, as every `<param>` of such an `<invoke>` was.

## Who it concerns

An author of the properties of a `sce-static` machine that starts a child session. No generated machine changes.

## What to do

- `sce-codegen formal properties` takes such a machine, where it refused it as `formal/no-translation`.
- A value the parent computes (an `expr` that is no literal, a `location`, a `namelist`) is refused by name, as it
  was. Where the parent may hand one of a few values, write an `<invoke>` for each, in a state of its own.
