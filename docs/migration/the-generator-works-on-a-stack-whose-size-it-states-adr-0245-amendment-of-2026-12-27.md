# The generator works on a stack whose size it states (ADR 0245, amendment of 2026-12-27)

`sce-codegen` and the library do their work on threads of 256 MiB of address space, whatever stack the thread they are
called on has. On Windows, whose first thread has 1 MiB, a generator built without optimisation overflowed it.

## Who it concerns

- A consumer whose build script calls `sce_build` in its own process, on Windows above all.
- A consumer that builds on a system which counts promised memory in full (Linux with `vm.overcommit_memory=2`), where
  each thread of the generator counts 256 MiB.

A consumer that runs `sce-codegen`, itself or through `sce-codegen-build`, has nothing to do.

## What to do

- **`compile_scxml` and its kind, and `action::build_script::materialize_trees`, need nothing**: they go to such a
  thread by themselves.
- **A build script that calls any other function of the library hands its work to `sce_build::stack::run`**, all of it
  at once:

  ```rust
  fn main() {
      sce_build::stack::run(script);
  }
  ```

  What the closure captures has to be `Send`. The limits set by `sce_build::limits::scope` before the call hold within
  it.
