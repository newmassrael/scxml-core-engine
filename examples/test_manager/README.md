# An example of a test manager

A test suite that SCE generates is a program. This example is the other side: it starts that program, runs its test
cases, and shows how each ended. It is a whole test manager in a few files, for whoever writes one of their own.

It takes no crate of SCE. It speaks the protocol `sce-test-run.v1` over the program's standard input and output, and it
holds every line to the wire schemas of [`schemas/`](../../schemas), so it runs the program of a suite in any language SCE
generates one in, once that language has the protocol. The decisions behind it are in
[ADR 0247](../../docs/adr/0247-a-test-manager-runs-a-suites-program-by-one-request-and-frames-on-its-standard-streams-and-a-run-that-does-not-say-how-it-ended-is-a-failure-of-the-test-system.md).

## Run a suite

```bash
cargo build -p sce-rust-suite-runners --bins
cargo run -p sce-example-test-manager -- --out /tmp/run \
    --traces sce-build/tests/fixtures/test_profile/runtime/traces \
    target/debug/runtime_suite_runner
```

With `--traces` each test case is run against its recorded trace, `<test case>.json`. Without it, the test cases are run
against the system under test, by the system adapter the program is linked with. A program that is linked with none
says so, and that is a failure of the test system for each of them.

| Option | What it says |
|---|---|
| `--world <feature>,...` | The features that hold of the system under test. They select the test cases |
| `--test-case <name>` | Runs this test case; may be written again for another. Without it, all the world selects are run |
| `--values <file>` | A JSON object of the values of module parameters. A value that is needed and is not there is asked for |
| `--traces <dir>` | The recorded traces to run against |
| `--out <dir>` | Where everything is written; `test-run` without it |
| `--time-limit <seconds>` | Asks a test case to stop after so long |
| `--grace <seconds>` | How long a program has to stop, and to leave once it is done, before it is killed; 10 without it |

A value is never given on the command line, which every process of the machine can read. One the suite calls secret is
not shown as it is typed.

It ends with status 0 where test cases ran and every one passed, with 1 where one did not, and with 2 where none could
be run.

## What it writes

```text
<out>/describe.stderr.txt, check.stderr.txt
<out>/test_cases/<test case>/log.json      the test log, of a run that ended with a verdict
<out>/test_cases/<test case>/trace.json    what crossed, of every run that started; --traces reads it again
<out>/test_cases/<test case>/stderr.txt    what the program wrote for a person
```

## What a manager has to do

Each of these is a decision of ADR 0247, held by a test here or by the one of
[the suites SCE generates in Rust](../../backends/rust/suite-runners/tests/the_example_of_a_manager_runs_a_suites_program.rs).

- **One process for each test case.** A test case that crashes takes no other with it.
- **Three ends, counted apart.** A test case has a verdict; or it was stopped; or the test system failed, and nothing is
  known of the test case. `error` is a verdict: the test case ran, and could not be judged.
- **A verdict is believed only where the stream is whole and the process then ended by itself with status 0.**
  `src/reader.rs` is that rule. A line it does not know is a failure it names, and never one it steps over.
- **The input stays open until the `end` frame.** Its end is a stop.
- **Everything the program started ends with it.** Each program leads a process group, which is killed once the program
  has ended, so what a crashed test case leaves behind holds no link the next one needs. Windows has job objects for
  this; this example has only the process group, and starts nothing where there is none.
- **Everything is judged before the first test case runs.** `check` answers with all that does not fit, at once.

A manager that is itself killed leaves nothing running: the input of each program ends with it, and that is a stop.
