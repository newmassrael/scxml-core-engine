# A C or C++ parameter named under the generator's prefix ends in two underscores (SCE_ACCEPTED_SUBSET.md)

A parameter, a variable or a datum of a forge kind whose name begins `sce_` was spelled with one more trailing `_` in
C and C++. The locals the generator writes itself end in one too, so an algorithm that may fail and has a parameter
`sce_failure` declared `sce_failure_` twice, and its C and its C++ did not compile. Such a name now gets two.

## Who it concerns

An author of a forge document with a parameter, a variable or a datum whose name begins `sce_` (on C, one written
`sceName` too, which C spells `sce_name`), generated for C or C++. No other name and no other language changes.

## What to do

Regenerate. Code that names such a variable of the generated file itself reads `sce_name__` for `sce_name_`; a call
passes its arguments by position and stays as it is.
