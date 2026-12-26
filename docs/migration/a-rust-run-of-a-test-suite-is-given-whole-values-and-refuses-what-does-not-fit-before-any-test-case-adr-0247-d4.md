# A Rust run of a test suite is given whole values and refuses what does not fit before any test case (ADR 0247, D4)

A suite's table in Rust now says the type of each module parameter and what each feature requires, so the runtime judges
the world and every value whole, by one function, before the first test case, and refuses everything that does not fit
at once.

## Who it concerns

It concerns who runs a generated Rust suite: a script that starts its runner program, a program that calls
`sce_rust_runtime::test::run_suite`, `run_suite_with_traces` or `record_suite_with_traces`, and one that writes a
`Suite` by hand. The units of the other six backends and their runners are as before, and so is every test log.

## What to do

What compiles or starts as before and now answers differently:

- **A value nobody gives.** A test case the world selects reads a module parameter that has no default and that the run
  gives no value. It ended with the verdict `error`, its log was written and the program ended 0. Now nothing runs:
  the program writes no log, says `module-parameter <id>: missing: …` on its standard error and ends 2, and the
  functions return `Err` in place of a list with that `error` in it. Give the value, or select a world whose test
  cases do not read it.
- **A value that is none of its type.** A text past the bound of its `string[N]`, a byte string past the bound of its
  `bytes[N]` and a name that is no variant of its enum were taken by the command line and ended with `error` each
  test case that read them, or passed unseen where none did. Each is refused as above, whether a test case reads the
  parameter or not.
- **A world that is none of the suite's.** A feature the suite's feature model does not have was ignored, and one given
  without a feature it requires selected test cases as it stood. Both are refused as above: `feature <name>: unknown: …`
  and `feature <name>: requirement-missing: …`. A script that passes one `--world` to several suites gives each its
  own; one that left out a requirement adds it (`--world removal` becomes `--world ptcs,removal`).
- **The words of a refusal.** The standard error of the runner has one line for each thing that does not fit,
  `<subject> <name>: <reason>: <detail>`, all of them at once. It had one text for the first, with the value in it and
  the usage under it. A value is no longer repeated. A script reads `<reason>`, one of the words of docs/adr/0247, D4.

What stops compiling:

- **The suite's unit** of an earlier generator. Regenerate it with the runtime.
- **The last argument** of the three functions is `&GivenValues`, the values the caller gives, in place of
  `&ModuleParameters`. A value is given in the canonical form of its type (docs/SCE_TEST_PROFILE.md §12.5), by the
  writers of `sce_rust_runtime::test::canonical`, or as the literal a command line holds:

  ```rust
  // Before
  let mut overrides = ModuleParameters::default();
  overrides.set("job", 9_u32.to_saved());
  overrides.set("key", bytes_to_saved(&[0x0a, 0xff]));
  let results = run_suite(&suite, &world, adapters, &overrides)?;

  // After
  let mut given = GivenValues::default();
  given.give("job", canonical::integer(9_u32));       // boolean, enumerated and text beside it
  given.give("key", canonical::bytes(&[0x0a, 0xff]));
  given.give_literal("limit", "500");                 // or any value as a literal of §11.4
  let results = run_suite(&suite, &world, adapters, &given)?;
  ```

- **The error** they return is `Refusals`, in place of `OverrideRefusal`. `refusals.all()` is each of them, a
  `Refusal` with its `name`, its `misfit`, which a program matches on, and its `detail`; its text is a line for each,
  where `reason()` was the text before.
- **`<suite>::module_parameter`** is not generated, and `runner::main` takes the suite and the command line alone:
  `runner::main(&suite(), args)`. `runner::ParameterReader`, `runner::undeclared_parameter` and the readers
  `runner::{integer,bool,text,enum,bytes}_parameter` are gone. A program that read a literal by them gives it with
  `give_literal`. `RunnerOptions::module_parameters` is a `GivenValues`.
- **A `Suite` written by hand** has `features`, each a `Feature` with the names it `requires`, and
  `module_parameters`, each a `ModuleParameter { id, parameter_type, default }` with its default in the canonical form.
  A suite with neither writes `features: Vec::new(), module_parameters: Vec::new()`.
- `TestCaseRun::new` takes `ModuleParameters` as before. A program that runs a test case of a suite by it, without
  `run_suite`, has them from `suite.judged(&world, &given)?`, the judgement `run_suite` makes, where it cloned
  `suite.module_parameters` before.
