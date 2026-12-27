# A manifest names the generic of an instance by the path it was read by, ADR 0166 D6

`instances[].generic` of a run's manifest, and `instance.generic` of a `sce_sourcemap.json`, held the canonical
absolute path of the generic document. They hold the path the run read the document by: the one the command line gave,
or the one an import's `src` makes beside the document that writes it. It is the spelling `scxml_file` of the same
sourcemap already had. A document of the standard library is named `sce:std/...`, as before.

## Who it concerns

A tool that opens the generic from a manifest or a sourcemap, or that compares the field with a path of its own. A tree
of generated files that commits its sourcemaps regenerates them once, and they no longer differ from one checkout to
the next.

## What to do

Resolve a relative `generic` against the working directory of the run that generated, as `scxml_file` is resolved.
