# The system adapter of a C++ test suite says when the test system fails (ADR 0247, D6)

A system adapter of the C++ runtime carries out each call or throws a failure of the test system: the address in use,
the upper tester gone, a recording lost. It had no way to say so before, and an `error` could mean the test case or the
test bed. A run now has one of three ends, as on Rust: a verdict, a stop, or a failure of the test system, which says
nothing of the test case and has no verdict and no test log.

## Who it concerns

It concerns who runs a generated C++ suite: a script that starts its runner program, a program that calls
`SCE::Test::runSuite`, `runSuiteWithTraces` or `TestCaseRun`, and one that writes a `SystemAdapter` by hand. Every test
log of a test case that ran is as before.

## What to do

What compiles or starts as before and now answers differently:

- **A trace that is missing or refused.** The test case ended with the verdict `error`, its line `<test case> error` was
  printed, its log was written and the program ended 0. Now it has no verdict: the runner prints no line for it, says
  `<test case>: trace-unfit: …` on its standard error, writes no log, removes the log of it that an earlier run left in
  its directory, runs the test cases after it, and ends 2. A script that read such an `error` asks for the exit status,
  or for the log of each test case it expects.
- **A factory that answers no adapter** (`nullptr`) ended its test case with `error`. Its run now fails with
  `adapter-missing` and has no verdict. One that knows why it has none throws a `TestSystemFailure`.
- **An input whose value is of another C++ type** than the suite's components read its message type as was taken and
  matched by no template. It ends the test case with `error` now, the line of its log naming the type. A value of a
  record an adapter spells by itself may be such a one, since the unit of a record is a template over the storage its
  lists and texts stand in: spell the value as the configuration's unit does, below.

What stops compiling:

- **The units of a suite** of an earlier generator. Regenerate them with the runtime. The `input` of a configuration's
  unit takes a `TracePayload` and answers a `Crossing`.
- **A `SystemAdapter`** has five calls, each of which throws a `TestSystemFailure` where it could not be carried out: a
  class of `AdapterFailure`, words for a person, and with `on(port)` the system port it is of. `start` starts the clock
  and says what moves it. `nextInput` is not `const` and is told `until`, the instant of the next timer or of the guard.
  `close` ends the adapter, once and last, however the run ended.

  ```cpp
  // Before
  class Link : public SCE::Test::SystemAdapter {
      void send(const std::string &systemPort, const Message &message, Instant now) override;
      std::optional<Instant> nextInput() const override;
      std::vector<std::pair<std::string, Message>> takeInputsDue(Instant now) override;
  };

  // After
  class Link : public SCE::Test::SystemAdapter {
      Clock start() override {
          clock_ = RealClock::start();          // or return Clock::virtualTime(), of an adapter that waits for nothing
          return clock_->clock();
      }
      void send(const std::string &systemPort, const Crossing &crossing, Instant now) override;
      std::optional<Instant> nextInput(std::optional<Instant> until) override;
      std::vector<std::pair<std::string, Crossing>> takeInputsDue(Instant now) override;
      void close() override;
  };
  ```

  What only the new signatures do not settle:
  - A `Crossing` is a `std::variant`: the `Message` of an event schema, or the octets of a codec type. No configuration
    generated for C++ carries a codec type yet, so `std::get<Message>(crossing)` is what was the message.
  - The unit of the test case's configuration names the C++ type of the values of each message type, `<Type>Value`, and
    makes a message of one, `message<Type>(value)`. An adapter that called `messageValue` with a type name and a writer
    of a template's unit calls it instead:

    ```cpp
    namespace Asking = SCE::Generated::AskingConfiguration;
    const auto *request = std::get<Message>(crossing).value.as<Asking::JobRequestValue>();
    Asking::JobReplyValue reply{};
    due.emplace_back("sut", Asking::messageJobReply(reply));
    ```
  - An adapter of a real link waits in `nextInput`, until an input arrives, `until` has come or the stop is raised, and
    nowhere else. One that waited in `takeInputsDue` until `now` had come moves the wait: `now` has come there. An input
    that arrives while a timer runs is then taken at its instant and not at the timer's.
  - What the system under test does to a link, a close, a reset, a refusal in the middle of a run or silence, is no
    failure. It is the input the suite declares for it, or none, and a message sent to a link it has closed was taken.
    What the test bed cannot do is a failure. Any other exception is no answer: it leaves the run by its caller, and the
    adapter is not closed.
  - What the destructor did for the links and the child processes, `close` does, where a failure of it can be said.
- **What makes the adapters** is given a `const TestBed &` in place of the name of the test case, which is its
  `testCase`. Its `stop` is the one of this run.
- **`CaseResult::result`** is `CaseResult::end`, a `TestCaseEnd`: its `result()` is the `TestCaseResult` of a test case
  that ended, its `stopped()` and `failed()` say of a run that did not, each a pointer, null where the run ended otherwise.
  `verdict()` and `canonicalLog(suite)` of a `CaseResult` are each a `std::optional`. A report counts a run that failed
  apart from the verdicts: it says that the test bed is to be looked at, and not the test case.
- **`Trace`**: an input is a `TraceMessage`, whose `payload` is its value or its octets, where it was a `TraceInput`
  with a `value`.

What is new and asks for nothing:

- **`TestCaseRun::run`** still answers a `TestCaseResult`, and throws `RunFailed` where the test system failed.
  `TestCaseRun::runUnlessStopped` takes a `Stop`, which its caller raises from any thread, and answers the
  `TestCaseEnd`.
- A configuration whose `<sce:map>`s hand the system adapter values (`<sce:map-param>`) is generated in C++, where it
  was refused by name; Kotlin, Go, Python, C11 and Swift refuse it as before. `TestBed::ports` says of each system port the
  test case maps the component port behind it, the message types that may cross it each way, and its `values`, by the
  names the type of the port declares. An address, a key or an interface of the test bed that reached the adapter by
  another way, a variable of the environment or a file of its own, can be a module parameter of the suite and a map
  parameter of the port type (docs/SCE_TEST_PROFILE.md §11.3, §11.6), which the run judges with every other value:

  ```cpp
  const SCE::Test::ModuleParameters &values = bed.ports[0].values;
  const std::string address = SCE::Saved::savedReadString(values.of("link_address"), "link_address");
  const auto key = SCE::Saved::savedReadBytes(values.of("link_key"), "link_key", 32);    // of a `bytes[32]`
  ```
- `RealClock` (`test/RealClock.h`) is the clock of an adapter of a real link: `now()` stamps an arrival, `timeOf(until)`
  is what `wait_until` of a condition variable takes, and a copy of it is the same clock, for the thread that receives.
- `Stop::onStop` (`test/Stop.h`) registers the call that wakes an adapter from a wait for something else, a socket among
  them, and takes it back as its handle is destroyed.
