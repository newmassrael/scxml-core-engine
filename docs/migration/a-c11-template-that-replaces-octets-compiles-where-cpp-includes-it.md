# A C11 template that replaces octets compiles where C++ includes it

A test template with `<sce:replace>` compares a value with its parameter's octets, some of them replaced. The
generated `<name>_matches` is an inline function of the header and wrote those octets as an array compound literal, of
which C++ takes no address: g++ refused the header with "taking address of temporary array". The comparison now calls
`SCE_FORGE_BYTES_WRITTEN`, which `sce/c/forge/bytes.h` of the C runtime spells for C and for C++.

## Who it concerns

A C++ unit that includes the generated C11 header of such a template, which did not compile. In C the values that match
are the same.

## What to do

Update the C runtime's headers together with the generated code: a header generated from now on names
`SCE_FORGE_BYTES_WRITTEN`, and a `bytes.h` from before does not have it.
