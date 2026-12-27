# The error of a deployment is asked of a forge error by its type (ADR 0245)

`ForgeError::Mesh` held a `Box<MeshError>`, so the errors of the documents named every type of the deployment above
them. It holds a `CarriedError` now: the same error, whole, with its sentence, its records and its exit code. No record
and no exit code moves.

## Who it concerns

Rust that calls `sce_build` and matches on what is inside `ForgeError::Mesh`. Who reads the records of
`--error-format=json`, prints the error or asks it for its exit code meets nothing.

## What to do

- Ask for the error by its type: `ForgeError::Mesh(carried)` and then `carried.downcast_ref::<MeshError>()`, which is
  `Some` for every error the library puts there. `carried.downcast::<MeshError>()` takes it out.
- Where you built the variant, write `ForgeError::from(error)` of a `MeshError` or of a boxed one.
