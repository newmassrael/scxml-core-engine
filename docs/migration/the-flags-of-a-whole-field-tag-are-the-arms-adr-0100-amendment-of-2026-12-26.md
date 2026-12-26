# The flags of a whole-field tag are the arm's (ADR 0100, amendment of 2026-12-26)

## Who it concerns

It concerns a codec whose `<sce:variant tag="head">` names a `<sce:flags>` carrier, with no `tag-except`, and that
declares something else of a flag of `head`. The encode wrote `head` from the arm before as well. No codec of the
repository is one, and no generated code of the others changes.

## What to do

- **A field gated on such a flag (`sce:present-if="head.M"`) is held to the arm's tag**, and so is an input that a held
  codec says and is handed from one (`<sce:flag-bind source="head.M"/>`). The encode refuses a value that says otherwise
  with `PresentIfMismatch` before its first byte, so the document declares `sce:encode-may-fail="true"` and its callers
  read the refusal. No such codec was written before: C11 and Go refused it by name, and the code of the other languages
  read a member its value does not have.
- **`sce-codegen` refuses the declarations that would write such a flag a second time**
  (`codec/constraint-on-derived-element`): a `<sce:variant-dispatch>` on it at a `<sce:embed>`, a `sce:length-field`, a
  `count=` or a `sce:length-from` that names it, and a chain of the codec that ends on it. Leave the flag out of the tag
  with `tag-except`, or give the declaration a field of its own.
- A `<sce:variant-dispatch>` on it at the `<sce:default>` or at an `<sce:arm>` is read off the tag as before.
