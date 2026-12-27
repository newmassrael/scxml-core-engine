# The algorithm that holds a SCIM value once answers places (ADR 0238, step 8)

`sce:std/scim/scim_distinct.scxml` answered the values that stay, each a copy with its text. It answers where they
stand in the list it was lent and the number each one's element is given (`sce:std/scim/scim_kept.scxml`), 8 bytes a
value. The copies came to 2.1 MB on one stack at the bounds the document declares, so C++ refused the document.

## Who it concerns

A document of your own that imports `sce:std/scim/scim_distinct.scxml`. A deployment that serves
`sce:std/scim/provider.scxml` has nothing to do: what the endpoint answers and stores is what it was.

## What to do

Import `sce:std/scim/scim_kept.scxml`, declare the list the call answers as one of that record, and read a value that
stays as `values[kept.at]`, with `kept.element` in place of its element.
