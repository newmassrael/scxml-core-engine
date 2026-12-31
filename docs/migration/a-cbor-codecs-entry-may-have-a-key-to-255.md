# A CBOR codec's entry may have a key to 255

`sce:key` takes an integer from 0 to 255. It took one from 0 to 23, the keys whose CBOR head is one byte; a key past 23
is written in two bytes, and `<NAME>_MAX_BYTES` counts them.

## Who it concerns

Nobody has to do anything: every document read before is read as it was and writes the bytes it wrote.

## What to do

- A tool that validates documents against its own copy of `schemas/sce-forge-ext.xsd` takes the schema of this release,
  or it refuses a key past 23.
