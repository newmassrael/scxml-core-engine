# A C++ run of a test suite is given whole values and refuses what does not fit before any test case (ADR 0247, D4)

A suite's table in C++ now says the type of each module parameter and what each feature requires, so the runtime judges
the world and every value whole, by one function, before the first test case, and refuses everything that does not fit
at once. It is what a Rust run does, in the same words.

## Who it concerns

It concerns who runs a generated C++ suite: a script that starts its runner program, a program that calls
`SCE::Test::runSuite` or `SCE::Test::runSuiteWithTraces`, and one that writes a `Suite` by hand. The units of the
other five backends that generate suites and their runners are as before, and so is every test log.

## What to do

What compiles or starts as before and now answers differently:

- **A value nobody gives.** A test case the world selects reads a module parameter that has no default and that the run
  gives no value. It ended with the verdict `error`, its log was written and the program ended 0. Now nothing runs:
  the program writes no log, says `module-parameter <id>: missing: …` on its standard error and ends 2, and the
  functions throw in place of a list with that `error` in it. Give the value, or select a world whose test cases do
  not read it.
- **A value that is none of its type.** A text past the bound of its `string[N]`, a byte string past the bound of its
  `bytes[N]` and a name that is no variant of its enum were taken by the command line and ended with `error` each
  test case that read them, or passed unseen where none did. Each is refused as above, whether a test case reads the
  parameter or not. So is a text that is not well-formed UTF-8, which a command line can hold and a test log cannot.
- **A world that is none of the suite's.** A feature the suite's feature model does not have was ignored, and one given
  without a feature it requires selected test cases as it stood. Both are refused as above: `feature <name>: unknown: …`
  and `feature <name>: requirement-missing: …`. A script that passes one `--world` to several suites gives each its
  own; one that left out a requirement adds it (`--world removal` becomes `--world ptcs,removal`).
- **The words of a refusal.** The standard error of the runner has one line for each thing that does not fit,
  `<subject> <name>: <reason>: <detail>`, all of them at once. It had one text for the first, with the value in it and
  the usage under it. A value is no longer repeated. A script reads `<reason>`, one of the words of docs/adr/0247, D4.
- **The exception** the two functions throw is `SCE::Test::Refusals`. It is a `std::invalid_argument` as before, so a
  `catch` of that type still takes it. Its `all()` is each refusal, a `Refusal` with its `name`, its `misfit`, which
  a program tells apart, and its `detail`; its `what()` is a line for each.

What stops compiling:

- **The suite's unit** of an earlier generator. Regenerate it with the runtime.
- **The last argument** of the two functions is a `GivenValues`, the values the caller gives, in place of
  `ModuleParameters`. A value is given in the canonical form of its type (docs/SCE_TEST_PROFILE.md §12.5), by the
  writers of `SCE::Test::Canonical` (`test/Canonical.h`), or as the literal a command line holds:

  ```cpp
  // Before
  SCE::Test::ModuleParameters overrides;
  overrides.set("job", SCE::Saved::savedWriteUint32(9));
  overrides.set("key", SCE::Saved::savedWriteBytes(std::vector<std::uint8_t>{0x0a, 0xff}));
  const auto results = SCE::Test::runSuite(suite, world, adapters, overrides);

  // After
  SCE::Test::GivenValues given;
  given.give("job", SCE::Test::Canonical::integer(std::uint32_t{9}));  // boolean, enumerated and text beside it
  given.give("key", SCE::Test::Canonical::bytes(std::vector<std::uint8_t>{0x0a, 0xff}));
  given.giveLiteral("limit", "500");  // or any value as a literal of §11.4
  const auto results = SCE::Test::runSuite(suite, world, adapters, given);
  ```

- **`<Suite>::moduleParameter`** is not generated, and `Runner::main` takes the suite and the command line alone:
  `Runner::main(suite(), argc, argv)`. `Runner::ParameterReader`, `Runner::undeclaredParameter` and the readers
  `Runner::{integer,bool,text,enum,bytes}Parameter` are gone. A program that read a literal by them gives it with
  `giveLiteral`. `RunnerOptions::moduleParameters` is a `GivenValues`.
- **A `Suite` written by hand** has `features`, each a `Feature` with the names it requires, and `moduleParameters`,
  a list of `ModuleParameter{id, parameterType, defaultValue}` with the default in the canonical form, where it had the
  saved values themselves. A suite with neither leaves both empty.
- `TestCaseRun` takes `ModuleParameters` as before. A program that runs a test case of a suite by it, without
  `runSuite`, has them from `suite.judged(world, given)`, the judgement `runSuite` makes, where it copied
  `suite.moduleParameters` before.
