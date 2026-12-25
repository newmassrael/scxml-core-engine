# A deployment may serve a document of the standard library (ADR 0238, step 8)

## Who it concerns

A deployment that runs a machine, or declares a stream, by a document the standard library holds, and so whoever keeps
a copy of such a document beside deploy.yaml. A deployment that names none generates as before.

## What to do

- **`source:` of a machine and `schemas:` of a stream take `sce:std/...`**, the name a document is imported from the
  standard library by. The document is the one the generator embeds, wherever deploy.yaml is, so a deployment copies
  none of them. A name the library does not hold is refused (`mesh/topology-receiver-source-read`), and is not passed
  over as a file a later run writes.
