# A Rust program over generated machines and seams builds with Bazel (ADR 0238)

A consumer takes this repository as a Bazel module and declares each document, each seam's body and each program as a
target. The build makes the generator from the module's own sources, generates each document's Rust, and compiles each
as a crate of its own:

```python
# MODULE.bazel
bazel_dep(name = "sce")

local_path_override(
    module_name = "sce",
    path = "third_party/sce",
)
```

```python
# BUILD.bazel
load("@sce//tools/bazel:generated_library.bzl", "sce_body_library", "sce_generated_library", "sce_program")
```

[SCE_SEAMS.md](../SCE_SEAMS.md) section 4.3 has a whole package, which `tests/bazel_consumer/rust` is.

## Who it concerns

A consumer whose machines and bodies are Rust and whose build is Bazel's, on Linux. The other routes are as they were:
cargo with `sce-codegen-build`, CMake, and the C and C++ rules of `scripts/sce_repo.bzl`, which take a checkout and
a built generator and not the module.

## What to do

Nothing, for a consumer of the other routes. To take this one:

- Declare one `sce_generated_library` for each document, a seam's too, and name in `imports` the libraries of the
  documents it imports. A named bound gets its number in `limits` of the library whose document states it.
- Name a machine and a body to `sce_program`. No other target can depend on them, a test of the same package included: a
  body is tested by its judge and by the crate it is written in.
- Declare the Rust release the build is to use with `rules_rust`; without one it is that rule set's default.
- A unit that names more than the runtimes, as a link's or a mesh's does, and a standard seam (`sce:std/...`) have no
  library yet.
