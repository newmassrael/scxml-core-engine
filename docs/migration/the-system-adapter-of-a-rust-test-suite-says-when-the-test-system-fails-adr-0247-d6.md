# The system adapter of a Rust test suite says when the test system fails (ADR 0247, D6)

A system adapter answers each of its calls with what was asked or with a failure of the test system: the address in use,
the upper tester gone, a recording lost. It had no way to say so before, and an `error` could mean the test case or the
test bed. A run now has one of three ends: a verdict, a stop, or a failure of the test system, which says nothing of the
test case and has no verdict and no test log.

## Who it concerns

It concerns who runs a generated Rust suite: a script that starts its runner program, a program that calls
`sce_rust_runtime::test::run_suite`, `run_suite_with_traces` or `record_suite_with_traces`, and one that writes a
`SystemAdapter` or a `TestCase` by hand. The units of the other six backends and their runners are as before, and so is
every test log of a test case that ran.

## What to do

What compiles or starts as before and now answers differently:

- **A trace that is missing or refused.** The test case ended with the verdict `error`, its line `<test case> error` was
  printed, its log was written and the program ended 0. Now it has no verdict: the runner prints no line for it, says
  `<test case>: trace-unfit: …` on its standard error, writes no log, removes the log and the record of it that an
  earlier run left in its directories, runs the test cases after it, and ends 2. A script that read such an `error` asks
  for the exit status, or for the log of each test case it expects.

What stops compiling:

- **The suite's unit** of an earlier generator. Regenerate it with the runtime.
- **A `SystemAdapter`** has five calls, and each answers a `Result` whose error is a `TestSystemFailure`: a class of
  `AdapterFailure`, the system port it is of and words for a person. `start` starts the clock and says what moves it.
  `next_input` takes `&mut self` and is told `until`, the instant of the next timer or of the guard. `close` ends the
  adapter, once and last, however the run ended.

  ```rust
  // Before
  impl SystemAdapter for Link {
      fn send(&mut self, system_port: &str, crossing: &Crossing, now: Instant) { … }
      fn next_input(&self) -> Option<Instant> { … }
      fn take_inputs_due(&mut self, now: Instant) -> Vec<(String, Crossing)> { … }
  }

  // After
  impl SystemAdapter for Link {
      fn start(&mut self) -> Result<Clock, TestSystemFailure> {
          self.clock = RealClock::start();        // or Ok(Clock::Virtual), of an adapter that waits for nothing
          Ok(self.clock.clock())
      }
      fn send(&mut self, system_port: &str, crossing: &Crossing, now: Instant) -> Result<(), TestSystemFailure> {
          self.writer.hand(system_port, crossing).map_err(|error| {
              TestSystemFailure::new(AdapterFailure::AdapterFailed, error.to_string()).on(system_port)
          })
      }
      fn next_input(&mut self, until: Option<Instant>) -> Result<Option<Instant>, TestSystemFailure> { … }
      fn take_inputs_due(&mut self, now: Instant) -> Result<Vec<(String, Crossing)>, TestSystemFailure> { … }
      fn close(self: Box<Self>) -> Result<(), TestSystemFailure> { … }
  }
  ```

  What only wrapping the answers in `Ok` does not settle:
  - An adapter of a real link waits in `next_input`, until an input arrives, `until` has come or the stop is raised, and
    nowhere else. One that waited in `take_inputs_due` until `now` had come moves the wait: `now` has come there. An
    input that arrives while a timer runs is then taken at its instant and not at the timer's.
  - What the system under test does to a link, a close, a reset, a refusal in the middle of a run or silence, is no
    failure. It is the input the suite declares for it, or none, and a message sent to a link it has closed was taken.
    What the test bed cannot do is a failure. An adapter that panicked there, or dropped a message unseen, answers one.
  - What `Drop` did for the links and the child processes, `close` does, where a failure of it can be said.
- **What makes the adapters** is given a `&TestBed` in place of the name of the test case, and answers a `Result` in
  place of an `Option`: `|bed| Ok(Box::new(Link::to(&bed.test_case, bed.stop.clone())?))`. The stop is the one of this
  run. A `None`, which ended the test case with `error`, is an `Err`, which ends its run with no verdict.
- **A `TestCase` written by hand** has `system_ports`, each a `SystemPort` with the message types of its two lists and
  what its map gives. One whose adapters are told nothing of their ports writes `system_ports: Vec::new()`.
- **`CaseResult::result`** is `CaseResult::end`, a `TestCaseEnd`: `Ended` with the `TestCaseResult`, `Stopped`, or
  `Failed` with a `FailedRun`, whose `failure` has a class and words. `case.verdict()` is the verdict of one that ended,
  `case.end.result()` its result, and `case.canonical_log(suite)` its log, each an `Option`. A report counts a run that
  failed apart from the verdicts: it says that the test bed is to be looked at, and not the test case.
- **`TestCaseRun::run`** answers `Result<TestCaseResult, Box<FailedRun>>`, and a `match` on what
  `TestCaseRun::run_unless_stopped` answers has a third arm.

What is new and asks for nothing:

- A configuration whose `<sce:map>`s hand the system adapter values (`<sce:map-param>`) is generated in Rust, where it
  was refused by name; the other six backends refuse it as before. `TestBed::ports` says of each system port the test
  case maps the component port behind it, the names of the message types that may cross it each way, and its `values`,
  by the names the type of the port declares. An address, a key or an interface of the test bed that
  reached the adapter by another way, a variable of the environment or a file of its own, can be a module parameter of
  the suite and a map parameter of the port type (docs/SCE_TEST_PROFILE.md §11.3, §11.6), which the run judges with every
  other value:

  ```rust
  let values = &bed.ports[0].values;
  let address = String::from_saved(values.of("link_address")?, "link_address")?;
  let key = latin1_bytes(values.of("link_key")?, "link_key")?;    // the octets of a `bytes[N]`
  ```

  `SavedValue::from_saved` and `latin1_bytes` are those of `sce_rust_runtime::saved_state`. A `ModuleParameters` prints
  the names of its values and no value, since one may be a secret.
- `RealClock` is the clock of an adapter of a real link: `now()` stamps an arrival, `left_until(until)` is what a wait of
  the standard library takes, and a copy of it is the same clock, for the thread that receives. It is
  absent from a build for `wasm32-unknown-unknown`, which has no clock to read.
- A `RecordingAdapter` keeps an output once the adapter it wraps has taken it, so a message whose send failed is not in
  the record.
