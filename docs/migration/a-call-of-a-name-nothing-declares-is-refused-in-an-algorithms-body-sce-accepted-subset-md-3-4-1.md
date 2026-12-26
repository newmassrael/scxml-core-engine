# A call of a name nothing declares is refused in an algorithm's body (SCE_ACCEPTED_SUBSET.md 3.4.1)

An expression of an algorithm calls the names of the forge expression layer and the algorithms and codecs the document
imports. Every other forge kind refused a call of any other name; an algorithm printed it as it was written, a call of
a function nothing in the generated unit defines.

## Who it concerns

An author of an algorithm that calls a misspelled name, or the alias of an import that is no algorithm and no codec,
such as a transform or a lookup. The document was generated, and the code did not compile or, in Python, raised
`NameError` the first time the line ran. A host that wrote the function beside the generated code by hand is concerned
too.

## What to do

- The document is refused as `expression/unsupported-builtin` at the name, with the names that may be called there.
  Write the one that was meant, or import the algorithm that defines it.
- What a transform, a condition, a lookup or an interpolation answers is handed to the algorithm as a parameter, or the
  calculation is written as an algorithm.
- A function a host wrote by hand is written as an algorithm the document imports.
- A tool that reads the codes of a refusal finds the name first where a document has a second fault, or holds a
  construct its backend does not lower: `expression/unsupported-builtin`, `expression/unknown-identifier` or
  `algorithm/call-target-unknown` in place of, for one, `algorithm/append-type-mismatch`. On the Interpreter these
  three stand in place of the `generate/unsupported-feature` that carried the same sentence.

No generated code changes for a document that is still accepted.
