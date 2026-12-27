# The program of a Rust test suite answers a test manager, and its tables say what a person is told (ADR 0247, D1 and D12)

The program of a generated Rust suite, which replays recorded traces for a script, now also runs one test case for a
test manager: a program of yours in another process, a user interface or a build server's job, that starts it with
`--managed`, writes one request on its standard input and reads frames on its standard output, a line each. The frames
say what the suite takes, whether the values fit, each record and each message as the run makes them, and how the run
ended. The protocol is `sce-test-run.v1`: `schemas/sce-test-run-request.v1.schema.json`,
`schemas/sce-test-run-frame.v1.schema.json` and docs/adr/0247.

## Who it concerns

It concerns who writes a test manager, or runs generated Rust suites against a real system; and, for the names below
that no longer compile, who writes a `Suite`, a `TestCase` or a `TestCaseResult` by hand or keeps a copy of the
runtime's crates. The units of the other six backends and their runners are as before, and so is the runner's own
command line: what a script passes it, and what it prints, writes and ends with.

## What to do

To have a test manager run a suite against your system adapter, write the binary target that calls the suite's `main`
with the adapter in its place:

```rust
// Before: the program replays traces.
fn main() -> std::process::ExitCode {
    my_suite::main()
}

// After: it does so still, and with --managed it runs a test case against the adapter.
fn main() -> std::process::ExitCode {
    let args = std::env::args().skip(1);
    runner::main_with(&my_suite::suite(), args, &|bed: &TestBed| connect(bed))
}
```

`connect` answers `Result<Box<dyn SystemAdapter>, TestSystemFailure>`, as what makes the adapters of `run_suite` does. A
program that calls the suite's `main` answers a `describe`, a `check` and a `run` that holds a trace, and says
`adapter-missing` to another `run`.

- **On Unix the program takes its standard streams for the protocol.** What your adapter, a library or a process it
  starts prints on the standard output reaches the standard error, and whoever reads the standard input finds its end.
  Elsewhere the program refuses `--managed`
  (`the-program-of-a-rust-test-suite-refuses-a-test-manager-where-it-cannot-move-its-standard-streams-adr-0247-d11.md`).
- **The program says which build it is.** The first frame names the suite's version, the digest of its documents and,
  as `generator`, the digest of the runtime's sources, so a manager that keeps a run keeps what it was a run of.

What stops compiling:

- **The suite's unit and each test case's unit** of an earlier generator. Regenerate them with the runtime.
- **Tables written by hand** have what a manager shows a person. Where there is nothing to say:

  ```rust
  Suite { version: None, source_hash: None, .. }
  TestCase { description: None, .. }
  ModuleParameter { description: None, secret: false, .. }
  ```

  A program whose suite has no `source_hash` cannot be run by a manager: it says so on its standard error and ends 1.
- **`TestCaseResult`** has `error`, the cause of an `error` verdict in a form a program reads (`TestCaseError` with its
  `ErrorCause`: a dynamic error, the guard or a test case that can never end), and none where the verdict is another. A
  value of it that you write by hand writes `error: None`. The lines and the records are as before.
- **A copy of the runtime's crates** needs one more beside them, `backends/rust/runtime-digest`, which the runtime's
  manifest names. Its build script takes the digest, and it is compiled with the feature `test-component` alone. The
  runtime asks for `libc` too, on Unix with the feature `std`.

`FailureClass` has four names more, `AdapterMissing`, `FramesNotTaken`, `RequestBroken` and `ProgramFault`. A `match` on
it had a catch-all already, since it is `#[non_exhaustive]`.
