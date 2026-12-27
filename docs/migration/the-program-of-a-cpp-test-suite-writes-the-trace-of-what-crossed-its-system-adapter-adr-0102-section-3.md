# The program of a C++ test suite writes the trace of what crossed its system adapter (ADR 0102, section 3)

The runner program of a generated C++ suite takes `--record-dir <dir>`, as the Rust one does, and writes there the
trace of what crossed the system adapter of each test case, its inputs and its outputs. The runtime has the recorder it
writes them with, and a caller of a run may follow the test log while the run writes it.

## Who it concerns

It concerns who calls `SCE::Test::Runner::report` by hand. A program that calls `Runner::main` or the `main` of its
suite, `runSuite`, `runSuiteWithTraces` or `TestCaseRun` does what it did, and every log is as before.

## What to do

- **`Runner::report`** takes the `RunnerOptions` in place of the directory of the logs, and a `RecordedCase` in place of
  the `CaseResult`, which is its `ran`:

  ```cpp
  // Before
  Runner::report(suite.name, logDir, result, out, err);

  // After
  Runner::RunnerOptions options;
  options.logDir = logDir;
  Runner::report(suite.name, options, RecordedCase{result, std::nullopt}, out, err);
  ```

What is new and asks for nothing:

- `--record-dir <dir>` writes `<test case>.json` for each test case whose trace was played (docs/SCE_TTCN3_LANE.md §4).
  Replayed, such a record is the run it records. For a test case whose trace was not played the record of an earlier run
  is removed; a trace is not, where the records go to the directory of the traces.
- `RecordingAdapter` (`test/Recorder.h`) wraps any system adapter, one of a real link among them, and its `record()` is
  what crossed it, read once the run is over. `recordSuiteWithTraces` is `runSuiteWithTraces` with each player wrapped.

  ```cpp
  auto recorder = std::make_unique<SCE::Test::RecordingAdapter>(std::make_unique<Link>(bed));
  const SCE::Test::Record record = recorder->record();
  // ... the run, which takes the recorder as its adapter ...
  const std::string trace = record->trace("the_suite", bed.testCase).canonicalText();
  ```
- `TestCaseRun::withRecordSink` has a function handed each record of the test log as the run writes it, on the thread of
  the run (docs/SCE_TEST_PROFILE.md §12.5). What it throws leaves the run by its caller.
