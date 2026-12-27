# The program of a C++ test suite answers a test manager (ADR 0247, D1)

The program of a generated C++ suite, which replays recorded traces for a script, now also runs one test case for a
test manager, as the Rust one does: a program of yours in another process that starts it with `--managed`, writes one
request on its standard input and reads frames on its standard output, a line each. The protocol is `sce-test-run.v1`:
`schemas/sce-test-run-request.v1.schema.json`, `schemas/sce-test-run-frame.v1.schema.json` and docs/adr/0247. A manager
written for a Rust suite runs a C++ one with no change.

## Who it concerns

It concerns who writes a test manager, or runs generated C++ suites against a real system; and, for the names below, who
lists the refusals or the failures of a run one by one, or builds the C++ runtime from a list of its files. The runner's
own command line does what it did: what a script passes it, and what it prints, writes and ends with.

## What to do

To have a test manager run a suite against your system adapter, write the program that hands the runner the adapter:

```cpp
// Before: the program replays traces.
int main(int argc, char **argv) {
    return SCE::Generated::MySuite::main(argc, argv);
}

// After: it does so still, and with --managed it runs a test case against the adapter.
int main(int argc, char **argv) {
    return SCE::Test::Runner::mainWith(SCE::Generated::MySuite::suite(), argc, argv,
                                       [](const SCE::Test::TestBed &bed) { return connect(bed); });
}
```

`connect` answers a `std::unique_ptr<SCE::Test::SystemAdapter>`, as what makes the adapters of `runSuite` does. A
program that calls the suite's `main` answers a `describe`, a `check` and a `run` that holds a trace, and says
`adapter-missing` to another `run`.

- **On a POSIX system the program takes its standard streams for the protocol.** What your adapter, a library or a
  process it starts prints on the standard output reaches the standard error, and whoever reads the standard input finds
  its end. Elsewhere, on Windows among them, the program refuses `--managed`: it writes no frame, says
  `--managed: platform-unsupported: …` on its standard error and ends with status 2.
- **The program says which build it is.** The first frame names the suite's version, the digest of its documents and,
  as `generator`, the digest of the runtime's sources (`SCE::sourceDigest()`, `common/SourceDigest.h`). It is
  `unavailable` where the runtime was built by other means than its own build files, which take the digest.
- **A program whose suite has no `sourceHash`** cannot be run by a manager: it says so on its standard error and ends
  with status 1. A generated suite has one.

What may ask for a change:

- **A list of the runtime's sources** of your own needs `sce/src/common/SourceDigest.cpp`, which `test/Runner.h`
  calls. The list `sce/sce_base_sources.cmake` names it.
- **The program of a suite starts threads** with `--managed`, so it is linked with the thread library of its system
  where the system has a separate one.
- **`Misfit`** (`test/Refusal.h`) holds two types more, `RequestMisfit` and `TestCaseMisfit`, which a `std::visit` of
  yours answers too. No run you start yourself is refused by either.
- **`RuntimeFailure`** (`test/Failure.h`) has `FramesNotTaken`, `RequestBroken` and `ProgramFault` more, for a
  `switch` that lists its members. They are of a run a manager asked for.
