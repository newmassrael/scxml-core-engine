# A child that computes the target of its answer is composed into its parent's model (ADR 0214 S21)

`sce-codegen formal properties` refused a machine whose child answers it by `targetexpr="'#_parent'"
sce:targets="#_parent"`, and judged the same child where it wrote `target="#_parent"`. It now judges both, and reads
the two alike. A set that declares `#_parent` beside a target out of the family is refused for the other target.

## Who it concerns

- A consumer that judges a machine with children, or a deployment of one, whose child declares `#_parent` among the
  `sce:targets` of a `targetexpr`. No generated code changes.

## What to do

Nothing. A copy of the child kept only to write `target="#_parent"` for the judge can go. An event the child sends
`#_parent` by a name `eventexpr` computes is refused still, as "by a name it computes": write the
name as `event`, one `<send>` for each.
