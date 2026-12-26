# A flag the encode writes from another declaration states no value (ADR 0100, amendment of 2026-12-26)

## Who it concerns

A codec with `value=` on a `<sce:flag>` of a carrier that no value presents:

- the tag of its `<sce:variant>` whole (`tag="head"`), as it was already where the tag leaves flags out (`tag-except`);
- a length (`sce:length-field="head"`), a count (`count="head"`) or an encoded length (`sce:length-from="head"`) whole.

No codec of the repository is one. `value=` on a flag that is itself the tag or a length (`tag="head.kind"`), and on
every flag of a header the value presents, is as before.

## What to do

`sce-codegen` refuses the document (`validation/attribute-rule-violated`, at the flag). Take `value=` off the flag. It
was in no frame: the encode wrote the bits from the arm, or from what the carrier measures. The value a codec starts
from has the arm marked `default="true"`, whose `value` states the bits of a tag. The constructor of Go and the
initializer of C11 named a member such a value does not have, and did not compile.
