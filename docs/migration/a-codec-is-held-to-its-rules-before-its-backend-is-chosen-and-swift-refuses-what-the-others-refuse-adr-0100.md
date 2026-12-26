# A codec is held to its rules before its backend is chosen, and Swift refuses what the others refuse (ADR 0100)

What a codec document is held to beside the codecs it imports is asked once, before the backend is chosen. Four of the
rules were asked by the renderer Swift does not enter, so `sce-codegen` wrote a Swift codec from a document it refused
for the other six backends:

- the flags a `<sce:peek-byte>` names lie where the first byte of each arm's body has them
  (`codec/peek-byte-flag-layout-mismatch`);
- the body of each arm of such a variant says the arm's tag on that flag, with `value` or `fixed`
  (`codec/variant-arm-inner-mid-undeclared`, `codec/variant-arm-mid-mismatch`);
- a variant marks one arm `default="true"` (`codec/variant-no-default-arm`);
- every `<sce:flag-input>` of a codec the document holds is bound once, to a flag of its width read before it
  (`codec/flag-input-unbound` and the `codec/flag-bind-*` codes).

## Who it concerns

- A consumer that generates Swift codecs from documents it generates for no other backend.
- A consumer that generates for Rust alone and writes a `<sce:flag-bind>` on an import that only a `<sce:known body>`
  or a `<sce:body>` names. Such a codec takes no input, and the bind is `codec/flag-bind-input-not-declared`, as it
  was on the other backends.

## What to do

- Correct the document as the refusal says. A Swift value of a variant with no marked arm started with the first arm
  every build holds: mark that arm to keep it.
- Take the bind off the import of a known body.
