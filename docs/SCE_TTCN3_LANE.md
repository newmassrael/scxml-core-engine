# SCE TTCN-3 conformance lane — design

- Status: design of ADR 0091 order of work step 5, written 2026-11-10. Of what SCE gives the lane, the canonical log
  the lane compares is in place (order of work step 6, TP §12.5): all seven native runtimes write it, and each is held
  to one expected log. The trace surface and native trace replay (S1) are in place on all seven backends (§10.4,
  §10.5). Of the corpus (S2), every test case of `runtime_suite` has a trace and an expected log; `boundary_suite`
  has its traces and its expected logs and runs on the Rust runner; `job_suite`, `orders_suite` and `nested_suite`
  have their traces and run on the Rust runner, their expected logs still to be written and reviewed; every mapped
  record a codec format holds has its codec document; and a test holds the corpus to every row and refusal of ADR
  0091 (§12.1, §13.1). The lane is split between SCE and a separate downstream repository, `sce-ttcn3-titan`,
  which exists and is private for now. Its `SCE_PIN` is `0d48bef3bd`. This document is SCE's side of the design. The
  SCE-side slices S1 and S2 come first, then the downstream slices D1 to D5 (§13).
- Downstream design: `docs/DESIGN.md` of https://github.com/newmassrael/sce-ttcn3-titan, cited as **DD §x**. It
  holds §6 to §9, §11 and §13.2 of this design under the same numbers, and this document keeps only their headings,
  so that a section has one text.
- Decision: `docs/adr/0091-a-test-is-a-document-of-the-test-profile-and-its-ttcn-3-export-runs-and-agrees-with-it.md`,
  answers 1, 3, 8 and 12, §6 (C1 to C3) and §7. The ADR was amended on 2026-11-10 with the repository split and the
  licensing record of §3. ADR 0102 (2026-11-14) decides each message type's codec binding, the wire bytes of the trace
  and the recorder, which §1, §2.1, §3, §12.4 and §14 follow.
- Amended by: ADR 0247: a test case whose trace is missing or refused has no verdict and no log (§4, §10.5), on Rust and
  C++ so far.
- Semantics: `docs/SCE_TEST_PROFILE.md`, cited as **TP §x**: the scheduler (TP §3), the export (TP §9), what the
  lane requires of the tool (TP §10) and the native runtime (TP §12).
- Sources, pinned by ADR 0091 answer 2: ETSI ES 201 873-1 V4.17.1 (**-1 §x**) and -4 V4.6.1 (**-4 §x**); -5 V4.9.1,
  the TTCN-3 Runtime Interface (TRI), and -6 V4.14.1, the TTCN-3 Control Interface (TCI). The texts of -5 and -6 were
  not at hand when this design was written. Their operations are named in DD §7.2 as ADR 0091 and the native runtimes
  name them, which are the names TRI and TCI publish. Slice D1 reads each operation's name and parameters from the two
  texts before it writes a header, and corrects the downstream design where they differ.
- The split of §2, the licensing record of §3, the trace of §10 and the slices of §13, and the layout (DD §6), the
  Main Controller change (DD §9.2) and the lane (DD §11) of the downstream design, were decided by the main session on
  the owner's delegation of 2026-11-10. They are recorded with their reasons, and this document does not reopen them.
  Where they leave something open and this document chooses it, the choice is marked **design choice**, so that it can
  be told apart from what was decided.

## 1. What the lane is for

C1 asks for the export to run on a TTCN-3 tool that SCE did not write. C3 asks that two runs of one suite on one input
trace, the native run and the run of the export, agree per test case in the test verdict and in every decoded
message, and it makes a disagreement `error`. ADR 0091 §7 asks for a reference adapter set, so that both can be checked
without any consumer's test system. The lane is that check. It runs every test case of the profile's corpus natively and
through the export on Eclipse Titan, from the same recorded inputs, and compares the canonical logs of the two runs.

The comparison means something only under three conditions:

- **The two runs see the same inputs at the same instants**: the recorded input trace (§10) and the logical clock
  (DD §9.2).
- **The two runs take the same schedule**: the rounds of TP §3.2, carried in Titan by its Main Controller (DD §9.2).
- **The TTCN-3 side's codecs and logger are not SCE's**: the codec bindings (DD §8.4) and the logger plugin
  (DD §9.3.3) run on libraries that neither SCE nor Titan wrote, or on implementations written in the downstream from
  the specifications alone, without reading SCE's codec sources, in a repository that holds no SCE code (§2); and a
  message type a suite binds to a consumer's module is encoded by that module (ADR 0102 §1.2).

The third condition is met in three ways, and they are not equally independent of SCE:

- **A library written by others from the format's specification.** The CBOR binding runs on libcbor, written from RFC
  8949 by authors who share nothing with SCE. It reads the format apart from SCE's generator and apart from SCE's own
  statement of the format (`SCE_FORGE.md` §4.6), so it also checks that statement against a reading SCE did not make.
- **A binding written in the downstream from the specifications, clean-room.** The content-line binding is written
  from RFC 5545 §3.1 and `SCE_FORGE.md` §4.6.4, and the positional one will be written from `SCE_FORGE.md` §4.6 once
  ADR 0100 lands, each without reading SCE's codec sources. Such a binding reads the format apart from the generator,
  so a defect of SCE's generator is not on both sides of the wire: this is ADR 0091 C2's first kind of independence,
  an independent encoding engine. It is weaker than a library's: it shares `SCE_FORGE.md` with the generator, so an
  error of that page is made on both sides alike, where the comparison cannot see it. The content-line binding is
  written from the RFC first and from the page where the page narrows the RFC (its bounds, its refusals, its one
  folding), so a place where the page departs from the RFC is one its author meets and records; it is still not a
  second party's reading of the RFC.
- **A consumer's module.** A type bound to a consumer's TTCN-3 module (ADR 0102 §1.2), written from the protocol's
  own requirements by an author apart from both SCE and the implementations under test, is C2's second kind, an
  independent protocol reading, and the strongest of the three.

Agreement of the two runs is evidence that both codecs are right only to the extent that their failures are
independent (ADR 0091 C2), and the lane reports it as no more than that.

## 2. Repository boundary

### 2.1 The split

Everything that touches Titan lives in a separate downstream repository, `sce-ttcn3-titan`, published under EPL-2.0:

- the adapter interface shaped after TRI and TCI (C++17, DD §7);
- the reference adapters: the trace player and recorder, and the logical clock (DD §8);
- the reference codec bindings (DD §8.4): CBOR over libcbor (MIT); content-line, written in the downstream from RFC
  5545 §3.1 and `SCE_FORGE.md` §4.6.4; positional, written the same way from `SCE_FORGE.md` §4.6 once ADR 0100 lands
  (ADR 0102 §1.2). A consumer's binding of a message type is not the downstream's: it is the consumer's module, in the
  consumer's repository under the consumer's licence;
- the Titan binding: test ports, the `enc_`/`dec_` external functions and the logger plugin (DD §9.3);
- the pinned Titan build and the Main Controller patches, which go upstream under the ECA (DD §9.1, §9.2, §9.4);
- the lane runner, which applies C3 (DD §11).

SCE keeps what it owns as a tool and as a specification:

- the exporter (`sce-codegen export-ttcn3`) and the validator (`sce-ttcn3-validate`);
- the wire surfaces the downstream reads and writes, with their schemas and their rows of `SCE_WIRE_CONTRACTS.md`
  (§4);
- the native runtimes and their runners, with trace replay (§10.5);
- the corpus, with its recorded traces and its expected logs (§12).

SCE holds no directory of the downstream's code, and no copy of it.

### 2.2 Why

- **The tool and its adapters belong together.** A test port is written to Titan's C++ Test Port API and compiled and
  linked with Titan's runtime, and the Main Controller patches are changes to Titan. They are kept, built and
  released with the Titan they are written for.
- **SCE is used, not combined.** The downstream runs SCE as a program and reads its published files, as any user of
  the generator does. No SCE file is part of the downstream, and no downstream file is part of SCE. The licensing
  question of combining SCE's code with Titan's therefore does not arise (§3).
- **The interface between the two is SCE's published surfaces.** These are versioned and their stability is stated
  in one registry (§4), so the downstream depends on a contract and not on SCE's internals. A second TTCN-3 tool, or a
  consumer's own harness, can depend on the same contract.

### 2.3 What crosses the boundary

| Artefact | Written by | Read by |
|---|---|---|
| `S.ttcn`, `S_Types.ttcn` | `sce-codegen export-ttcn3` (TP §9.5) | Titan's compiler, in the downstream |
| `S_Types.manifest.json` | the export | the downstream's generator (DD §9.3), value model (DD §8.3) and logger plugin |
| `S.witness.json` | the export | `sce-ttcn3-validate`, which the downstream runs as a process |
| a trace, `sce-test-trace.v1` (§10) | the corpus (SCE); the recorder (downstream, DD §8.1) | the native runners (SCE); the trace player (downstream) |
| a canonical log, `sce-test-log.v1` (ADR 0091 answer 8, TP §12.5) | the native runtimes, through their runners (SCE); the logger plugin (downstream) | the lane's comparison (downstream); SCE's corpus check (§12) |
| a codec document (`sce:kind="codec"`, `SCE_FORGE.md` §4.6) | the corpus and consumers | the downstream's codec bindings, for the format's parameters only (DD §8.4) |
| `sce-codegen`, `sce-ttcn3-validate`, each backend's runner (§10.5) | SCE | the downstream's lane, run as processes |

The downstream pins the SCE revision it runs: a commit of SCE, from which it builds `sce-codegen`, the validator and
the native runners (design choice: in a file `SCE_PIN` at its root). When SCE's CI runs the lane (DD §11.5), it runs
the downstream at a pinned revision of the downstream against SCE's own checkout, which then stands in for `SCE_PIN`.

### 2.4 How the boundary is kept

- **In the downstream.** Its slice D1 (DD §13.2) adds a check, run in its own CI, that every file carries
  `SPDX-License-Identifier: EPL-2.0` (but `LICENSE`, the verbatim text), and that no file includes, imports, links or
  copies a path of SCE. SCE is reached only through the pinned revision's programs and published files.
- **In SCE.** No build file, gate or source of SCE names a file of the downstream. SCE's CI fetches the downstream at
  a pinned revision and runs it as an external tool (DD §11.5), in the same way it fetches and runs mnemosyne-cli.

## 3. Licensing

This is the record ADR 0091 answer 1 carries, amended 2026-11-10. Each statement gives its basis.

- **The split removes the combination question.** No SCE file is relicensed. The downstream holds no SCE code and is
  a separate work: it runs SCE as a program and reads and writes SCE's published files (§2.3). Before the split,
  EPL-2.0 code (Titan's and a binding linked with it) and SCE's AGPL-3.0 code would have been combined in one
  executable. EPL-2.0 allows that only where the EPL file's notice names a GPL-family licence as a Secondary License,
  and Titan's notices name none (answer 1). After the split no such executable exists.
- **The exported modules are generated output.** The `.ttcn` modules are text `sce-codegen` writes from the suite's
  documents, as it writes any target language. They are governed by `LICENSE-GENERATED.md`, as every output of the
  generator is, and the downstream compiles them as any user of the generator compiles its output.
- **CI-only use distributes nothing.** EPL-2.0's obligations arise when the program is distributed. AGPL-3.0's arise
  when it is conveyed, or when users interact with a modified version over a network. Running Titan and the
  downstream in CI, or on a developer's machine, is neither: they are run, not handed to anyone. No SCE product
  contains them (answer 1).
- **The upstream patch is contributed under the ECA.** A contribution to an Eclipse project, here `eclipse/titan.core`,
  is made under the project's licence, EPL-2.0, by a contributor who has signed the Eclipse Contributor Agreement. The
  patches are EPL-2.0 from their first line, in a repository under EPL-2.0, so they need no relicensing on the way
  upstream. The signer is the patches' author.
- **The codec library keeps its own licence.** libcbor is MIT, and is linked into the downstream's executable test
  suite with EPL-2.0 code; MIT is permissive. The downstream pins it by version and by the SHA-256 of its source
  archive, and carries its licence text with the pin. The content-line and positional bindings are the downstream's
  own EPL-2.0 code and link no codec library.
- **A consumer's binding is the consumer's.** A consumer module (ADR 0102 §1.2) is the consumer's code, in its own
  repository under its own licence. It is compiled with the downstream's Titan build into the consumer's executable
  test suite, and the consumer answers for that combination as for any code it links with EPL-2.0 code. Neither SCE
  nor the downstream holds a copy of it.
- **No legal review was made.** None is needed for the combination question, which no longer exists. The statements
  above are standard facts of the licences named, each with its basis. A consumer that distributes a binary built
  from the downstream takes on EPL-2.0's obligations for it, and those of MIT for libcbor, as for any EPL-2.0
  program.

`LICENSE-THIRD-PARTY.md` records, in its section "The TTCN-3 conformance lane", that the lane is a separate
repository, that nothing of it is vendored into SCE, and that SCE's CI runs it as a tool.

## 4. What SCE provides

The downstream depends on these SCE surfaces and on nothing else of SCE. Each has its row in `SCE_WIRE_CONTRACTS.md`,
which states its stability and how a change is announced.

| Surface | Schema | Status | Row today |
|---|---|---|---|
| the exported modules `S.ttcn` and `S_Types.ttcn`, under the name contract of TP §9.5 | the TTCN-3 the export writes (TP §9.5) | as the export's manifest and witness | the manifest's and the witness's rows describe them |
| the types manifest `S_Types.manifest.json` | `schemas/sce-ttcn3-types-manifest.v1.schema.json` | `pre-release` | yes |
| the correspondence witness `S.witness.json` | `schemas/sce-ttcn3-witness.v1.schema.json` | `pre-release` | yes |
| the recorded input trace `sce-test-trace.v1` | `schemas/sce-test-trace.v1.schema.json` | `pre-release` | yes (§10.4) |
| the canonical log `sce-test-log.v1`, under TP §12.5 | `schemas/sce-test-log.v1.schema.json` | `pre-release` | yes |
| the authoring grammar, of which the codec bindings read codec documents | `schemas/sce-forge.xsd`, `schemas/sce-forge-ext.xsd` | `pre-release` | yes |

Beside the files, the downstream runs SCE's programs. Their command lines are part of the contract, stated here and
in each program's usage. Design choice: a change to one is announced as a change to the surface it writes.

| Program | Contract |
|---|---|
| `sce-codegen export-ttcn3` | writes the two modules, the manifest and the witness of one suite, all or nothing (TP §9.5) |
| `sce-ttcn3-validate [-I <dir>]... <suite.scxml> <export directory>` (`-I` as the export was given it) | exit 0 with no violation, 1 with one or more, 2 when an input is not read (TP §9.4) |
| `sce-codegen check-trace <suite> <trace>` (S1, design choice) | refuses a trace that does not fit the suite (§10.2), every refusal a `test-profile/trace-*` record: exit 0 when the trace fits, writing nothing; 1 when it does not; any other status is the one `SCE_ERROR_CONTRACT.md` §6 gives the record that says an input was not read (the suite refused, a file not read, the command line) |
| each backend's runner of a generated suite (S1; in place on all seven backends) | runs every test case a world selects against its trace and writes each one's canonical log (TP §12.5, §10.5), on the command line below |

Every backend's runner takes one command line, so the downstream's lane calls the seven alike (design choice):

```text
<runner> --trace-dir <dir> --log-dir <dir> [--record-dir <dir>] [--world <feature>,...] [--module-parameter <id>=<value>]...
```

| Option | Meaning |
|---|---|
| `--trace-dir <dir>` | the directory of the traces, `<test case>.json` each (§10.2) |
| `--log-dir <dir>` | the directory the logs are written to, made where it is missing: `<test case>.log.json` each, the canonical log's text with nothing after it (TP §12.5) |
| `--record-dir <dir>` | the directory the records are written to, made where it is missing: `<test case>.json` each, the trace of what crossed the system adapter of the run, its `outputs` given, in its canonical text with nothing after it (§10.2; docs/adr/0102, section 3); none for a test case whose trace was not played. In place on Rust and C++; the other five runners refuse it as no option of theirs until step 6 of docs/adr/0102 lands on each |
| `--world <feature>,...` | the features the world enables, by name, separated by commas, each with every feature it requires; none where it is not given (ADR 0057 §2) |
| `--module-parameter <id>=<value>` | a module parameter's value, in place of its default where it has one, a literal of its type as the `value` of a `<sce:module-parameter>` writes one (TP §11.4, §11.8); repeated, one per parameter |

The runner runs the test cases the world selects, in the suite's order, and prints `<test case> <verdict>` on a line
for each, and nothing else on the standard output; every diagnostic of the run, the engine's log lines among them,
goes to the standard error. The exit status is 0 when every selected test case ran and its log was written, whatever
its verdict, since the verdict is the log's; it is 2 when the command line is not this one, a module parameter's value
is refused (a parameter the suite does not declare, or a literal that is no value of its type), or a log or a record
cannot be written.

A test case whose trace is missing or refused (§10.2) has no verdict and no log: the test system failed before it
started (TP §12.4). Its reason goes to the standard error, no line is printed for it, the runner goes on with the next,
and the exit status is 2 at the end. A log or a record of it that an earlier run left in the directories is removed; a
trace never is. C3 compares two logs, and there is one only where there was a run; a missing file is a difference no
one can overlook, where an `error` written on one side can meet an `error` of another cause on the other and agree
(docs/adr/0247). The Rust and the C++ runner do so. On each of the Kotlin, Go, Python, Swift and C11 runners such a test
case still ends with `error` (P13) and its log is written, the reason on the standard error, until its runtime follows
(docs/adr/0247, "Order"; the table of TP §12.4).

The Rust and the C++ runner refuse the same way everything else of the command line that does not fit the suite
(TP §12.4): a feature of the world the suite does not have or whose requirements the world does not have, and a module
parameter that a test case the world selects reads, with no value given and no default. They say all of it at once, a
line for each on the standard error, `module-parameter <id>: <reason>: <what the type takes>` or
`feature <name>: <reason>: <why>`, the reasons those of docs/adr/0247, D4, and run no test case. The other five judge no
world and end a test case that reads such a parameter with `error` (P13). The runner is generated per suite as the
`main` of the suite's unit, which a crate makes a program with a binary target of one line (Rust: `<suite>::main`,
over `sce_rust_runtime::test::runner`).
On Kotlin the program is the class of the suite's unit, `<package>.<Suite>Kt`, whose `main` calls
`com.sce.runtime.test.runnerMain` (the tests module runs `runtime_suite`'s as `:sce-kotlin-tests:runRuntimeSuite`).
On C++ it is `SCE::Generated::<Suite>::main(argc, argv)`, over `sce/include/test/Runner.h`, which a one-line `main`
calls (`tests/integration/runtime_suite_runner.cpp`).
On Go it is the `Main` of the suite's package, over `testprofile.RunnerMain`, which a one-line `package main` calls
(`backends/go/tests/cmd/runtime_suite_runner`, run as `go run ./cmd/runtime_suite_runner` in `backends/go/tests`).
On Swift it is `<Suite>.main()`, over `SceTestProfile.runnerMain`, which the `main.swift` of an executable target calls
(`runtime_suite`'s is the target `RuntimeSuiteRunner` of `backends/swift/tests`, run as `swift run RuntimeSuiteRunner`).
On Python it is the suite's unit run as a module of its package, `python -m <package>.<suite>`, whose `main` calls
`sce_runtime.testprofile.runner_main` (the unit imports its siblings relative to its package, so it is run by its
module's name, never by its file's path).
On C11 it is `<suite>_main(argc, argv)`, over `sce/test/runner.h`, which a one-line `main` calls
(`backends/c/tests/integration/runtime_suite_runner.c`) and which links the `sce_directory_make` of its platform tier.

The program has a second use, which is no part of this lane: started with `--managed` and nothing else, it is asked by a
test manager in another process, over its standard input and output, what the suite takes, whether values fit, or to run
one test case (docs/adr/0247). It is in place on Rust and C++, where a program linked with a system adapter runs the
test cases against it (Rust: `runner::main_with`, C++: `Runner::mainWith`), and its usage names both. On Windows it
refuses `--managed`, by `platform-unsupported` on its standard error and status 2 (docs/adr/0247, D11), as on C++ it does
on every system without POSIX descriptors. The other five runners refuse it as no option of theirs until each follows
(docs/adr/0247, "Order").

While every surface above is `pre-release`, SCE may change one in a way that is not additive, under the policy of
`SCE_WIRE_CONTRACTS.md`. The downstream's `SCE_PIN` is what keeps it working across such a change: it moves to a new
SCE revision only together with its own adaptation.

## 5. What the downstream provides to SCE

The downstream provides one program to SCE's CI: the lane runner. Given an SCE checkout, a list of suites and the
directories of their traces, it runs the steps of DD §11.1 and writes a report. A test case whose two logs disagree,
or whose run failed on either side, is `error`, and the runner exits non-zero. SCE does not read any other downstream
file.

## 6. Layout of `sce-ttcn3-titan`

The downstream repository's directories and what each holds: the adapter interface, the reference adapter set, the
Titan binding and the lane runner. This section lives in `docs/DESIGN.md` of
https://github.com/newmassrael/sce-ttcn3-titan, under the same number.

## 7. The adapter interface (`adapter/`)

The C++17 interface whose operations are TRI's and TCI's under their names, where it departs from the two standards,
and its sketches. This section lives in `docs/DESIGN.md` of https://github.com/newmassrael/sce-ttcn3-titan, under the
same number.

## 8. The reference adapter set (`reference/`)

The trace player and recorder, the logical clock, the canonical values in JCS, and the reference codec bindings: CBOR
over libcbor, and content-line and positional written in the downstream from the specifications (§1). This section
lives in `docs/DESIGN.md` of https://github.com/newmassrael/sce-ttcn3-titan, under the same number.

## 9. The Titan side (`titan/`)

The pinned Titan build, the Main Controller change that carries the rounds of TP §3.2 and the logical clock of TP §3.3,
the binding (test ports, external functions and the logger plugin), and the change's way upstream. This section lives
in `docs/DESIGN.md` of https://github.com/newmassrael/sce-ttcn3-titan, under the same number.

## 10. The recorded input trace

### 10.1 The record

A trace is the inputs of one run of one test case from the SUT, each at its logical instant. It is a new SCE wire
surface, `sce-test-trace.v1`, `pre-release`. Each record holds:

| Field | Holds |
|---|---|
| `at` | the instant, in microseconds since the test case started, as a decimal string: digits only, no leading zero |
| `port` | the system port it arrives on: the `id` of an `<sce:system-port>` of the test case's configuration |
| `type` | the message's type: the record's name, as the types module and the manifest name it (TP §9.5, the name contract), which is the `type` a message record of the log carries (TP §12.5) |
| `value` | the message, in the value form of TP §12.5 (§10.3) |

`at` is a string because the manifest writes every value that may pass 2^53 as the text of its digits, and an
instant is a 64-bit integer.

### 10.2 The file

A trace file holds one test case's inputs as one JCS text, so that a trace has exactly one spelling and two traces
are equal exactly when their bytes are; the file may end in one line feed after it, as a text file does. Design
choice: the envelope is `{"schema": "sce-test-trace.v1", "suite": <suite>, "test_case": <test case>, "inputs":
[<record>, …]}`, named as the test log names its shape. The inputs are in non-decreasing `at`, and the inputs of one
instant are in the order they are enqueued (TP §3.2 step 2). Design choice: a trace is named by its test case,
`<test case>.json`, in a directory of the traces of one suite, which is what a runner reads (§4); the runtime suite's
live beside its expected logs, `sce-build/tests/fixtures/test_profile/runtime/traces/`. A test case with several
traces has them in several such directories, each with the expected log of each trace (§12).

A trace is refused before the run, on both sides, when:

- a record's `port` is not a system port of the test case's configuration;
- a record's `type` is not in the `in` list of that port's type;
- a record's `value` does not belong to its type;
- the records are not in the order above.

The native runners and the Titan system adapter both read the same file. So the two runs see the same inputs at the
same instants by construction, which is what C3's comparison assumes.

### 10.3 The canonical value form

A trace's values are in the value form of the canonical log, TP §12.5 ("The value form" and "The text"), unchanged.
The form has one definition, there, with the log's schema, `schemas/sce-test-log.v1.schema.json`, and this design
states none of its own. So a value a trace hands the run and the same value in the `message-received` record the run
writes are the same bytes, and a backend's trace player reads the form its log writer writes (§10.5).

A value is read against its type, which the record's `type` names in the manifest, so a text, a byte string and a
variant's name are never mistaken for one another.

### 10.4 The surface

Slice S1 landed the surface as `SCE_WIRE_CONTRACTS.md` requires every surface to land:

- `schemas/sce-test-trace.v1.schema.json`, with `x-sce-schema-status: pre-release`;
- the consts `TEST_TRACE_SCHEMA` and `TEST_TRACE_SCHEMA_STATUS` in `backends/rust/runtime/src/test/trace.rs`, the
  module of the Rust runtime that reads a trace (`Trace::parse`) and plays it (§10.5); a trace's reader is a part of
  each runtime, as the log's writer is, and the Rust runtime's is the authoritative one;
- a row of `SCE_WIRE_CONTRACTS.md`:
  - Format owner: SCE;
  - Status source: `TEST_TRACE_SCHEMA_STATUS` (`backends/rust/runtime/src/test/trace.rs`) and
    `x-sce-schema-status`;
  - Status: `pre-release`;
  - Shape governance: this document §10, and `backends/rust/runtime/src/test/trace.rs`, held by
    `sce-repository-tests/tests/a_test_trace_is_held_to_its_wire_schema.rs`;
  - Producers: the corpus's traces, written by hand; the native runners' recorder, `--record-dir` (§4; Rust's
    `sce_rust_runtime::test::RecordingAdapter` and C++'s `SCE::Test::RecordingAdapter`); and the downstream's recorder
    (DD §8.1);
  - Readers: the native trace players (§10.5) and the downstream's trace player.

The reader refuses a text that is not JSON, not of the shape, out of the order of §10.2, or not the trace's one
canonical spelling; whether each input fits the test case, the other refusals of §10.2, is read by the test case's
configuration as the trace is played (§10.5). SCE's check of a trace against a suite without running it is in place
as a command of `sce-codegen` (design choice: `sce-codegen check-trace <suite> <trace>`, §4), in
`sce-build/crates/ttcn3/src/ttcn3_export/trace_check.rs`. It reads the suite as `export-ttcn3` reads it, and the trace with the Rust
reader, `Trace::parse`, so a text that is no trace is refused in that reader's words and nothing else of it is read
(`test-profile/trace-text`). It then reports every other refusal of §10.2: a trace of another suite, or of a test case
the suite does not run (`test-profile/trace-test-case`); an input on a port that is no system port of the test case's
configuration (`test-profile/trace-port`), or of a type the `in` list of that port's type does not name
(`test-profile/trace-type`), both read from the table every backend's unit of the configuration writes its `input`
from; and a value that does not belong to its type (`test-profile/trace-value`), read by the runtime's own reader of
each form (`sce_rust_runtime::test::from_canonical`) in the order the generated Rust reader of the record reads it, so
the first refusal of a value is the one the runner gives, in its words. Which types have a form is decided by the one
walk of the form (`canonical_form`). Each refusal is placed in the trace file and names the place it is about by its
JSON pointer (`/inputs/0/value/code`); `sce-build/tests/a_trace_is_checked_against_its_suite.rs` holds each refusal and
holds every committed trace of `runtime_suite`, one for each of its test cases, and a trace of every form of the
every-form fixtures, to fit.

A message of a codec type or of the octets message type may be given as its `octets` instead of its value, and a recorder's trace holds the
`outputs` the run sent (docs/adr/0102, section 2.1). The check reads both with the Rust reader, which refuses a message
that holds both or neither and octets that are not upper-case hex of two digits each, and refuses beside the above:
an input or an output that holds octets for a type of neither kind (`test-profile/trace-octets`, at
`/inputs/<n>/octets` or `/outputs/<n>/octets`); an output on a port that is no system port, or of a type the `out`
list of that port's type does not name (`trace-port`, `trace-type`, at `/outputs/<n>`). It decodes no octets: that no
codec reads them, or that they are past the bound of the octets message type, is what the run is to find, a message no
template matches that both sides queue alike (docs/adr/0102, amendment of 2026-12-26), and no malformed trace. An input
that gives the octets message type as its value gives the text of a byte string, which is held to the bound as every
value is.

### 10.5 Native trace replay

Every backend's test runtime already has a system adapter shaped after TRI (TP §12.2), and it is pulled by the run:
the instant of the next input, and the inputs due at an instant. Slice S1 adds to each of the seven runtimes a trace
player behind that interface, which reads a trace file, and generates for each record type of a suite the conversion
from the canonical value to the backend's record. The conversion in the other direction is in place: the unit of
every template over a record declares its record's type name and the writer of its value's form, over the walk of a
record's types that every backend's generator shares (`forge::generator::test_template_walk::canonical_value`, TP
§12.5). S1 generates each reader from the same walk, so that one walk decides a type's form in both directions on
every backend. Slice S1 also adds, per backend, a runner program that runs the test cases of a generated suite against
their traces and writes each one's canonical log, which every native runtime writes already (TP §12.5), on the
command line of §4. The downstream's lane calls the runners as processes.

What is in place, on Rust:

- The walk. `canonical_form` of `forge::generator::test_template_walk` is the one walk of the form, generic over a
  direction of it, `CanonicalForm`, which is told what a reader holds a value to and a writer does not read: an
  integer's width, a text's, a byte string's and a list's bounds, and the record a set of fields builds. A backend's
  writer, `CanonicalSpelling`, is one direction through the adapter `Writing`, and `canonical_value` is that walk, so
  the writers of the seven backends are unchanged. A backend's reader is the other direction: a sibling of its writer
  over the same walk (Rust: `RustReading`, beside `RustCanonical`).
- The readers. A record is an `event-schema` unit, which names no runtime (TP §12.2) and is compiled where the test
  profile's runtime is not, so the reader is not in it. A template over the record is no home either: a record may
  have several templates, or none, and the trace player needs one reader per record a system port takes. The unit of
  the test configuration is that home: it is on the SCE runtime, it declares the system ports, and the `in` list of
  each port's type names the records a trace may carry on it, which the configuration reads through its import of
  the port type (a port type writes no unit). So the configuration's unit declares, per record a system port takes,
  `read_<record>`, which reads the record from its canonical form or refuses it by name, and `canonical_<record>`,
  its writer, both over the walk, and `input(system_port, type_name, payload)`, which refuses a port that is no system
  port of the configuration, a type the port's `in` list does not name and octets of a type that is no codec type and not the octets message type,
  and otherwise reads the value into the message that crosses the system adapter (`Crossing`). Beside it the unit
  declares `CODECS`, the codec door of the configuration (`Codecs`): the decode and the encode of each codec type its
  system ports carry, and of the octets message type, whose octets are handed on as they are, through which the run decodes the octets of an input at its instant, encodes and decodes a value
  of a codec type, and encodes a send of one to a system port, a codec failure of a value ending the test case with
  `error` and octets the door does not read a message of the port (docs/adr/0102, sections 2.2 and 2.3, and its
  amendment of 2026-12-26). The test case's unit hands `input` and `CODECS` to the runner
  (`TestCase::inputs`, `TestCase::codecs`). The readers of each
  form are `sce_rust_runtime::test::from_canonical`, the inverse of `sce_rust_runtime::test::canonical`, each of
  which accepts the one spelling its writer gives.
- The player. `TraceAdapter` (`backends/rust/runtime/src/test/trace.rs`) is a system adapter: it reads every input of
  a trace through the configuration's `input` before the run, refusing the whole trace where one does not fit; at each
  instant it delivers the inputs due then, in the trace's order (TP §3.2 step 2); it announces the instant of its next
  input, which the runner's clock advances to when it is the earliest of that instant, the next timer expiry and the
  guard (TP §3.3, §12.4); and it records what the components send to the system ports.
- The runner. `run_suite_with_traces(suite, world, traces, given)` runs the test cases a world selects, with the values
  `given` holds for the suite's module parameters (TP §12.4), each against the trace `traces` gives for its name, and
  returns how the run of each one ended, with the canonical log of one that ended; a test case whose trace is not given,
  is of another test case, or does not fit has no verdict: the test system failed before it started (TP §12.4), naming
  why.
  The program of §4 is the suite unit's `main`, over `sce_rust_runtime::test::runner`. With `--managed` the same
  program runs one test case for a test manager against a trace the request holds, or against the system adapter it is
  linked with (docs/adr/0247).
- The recorder. `RecordingAdapter` (`backends/rust/runtime/src/test/recorder.rs`) wraps any system adapter, the
  player or a consumer's live one, and records what crosses it as a trace of the test case (docs/adr/0102, section 3):
  each input at the instant the run takes it, the octets of a codec type (a value handed for one as the octets the
  configuration's `CODECS` encodes it to) and the value of an event schema; each send to a system port at the instant
  it is sent, as it crossed, once the adapter it wraps has taken it; an input due after the test case ended is not
  recorded. `record_suite_with_traces` is `run_suite_with_traces` with each player wrapped, which the program's
  `--record-dir` writes (§4). A record replays to the run it records.
- The tests. The trace of `answers_the_job`, `sce-build/tests/fixtures/test_profile/runtime/traces/answers_the_job.json`,
  is the input the Rust suite runner's test adapter gives that test case, as a file; the generated `runtime_suite`
  replayed from it writes `expected_logs/answers_the_job.json` byte for byte, through `run_suite_with_traces` and
  through the program (`backends/rust/suite-runners/tests/a_test_suite_runs_through_its_runner.rs`). The configuration of
  `sce-build/tests/fixtures/test_profile/trace_forms/` takes on its system port a record of every form of the
  canonical value (`order_placed`, `job_status` and `form_extras`), so its unit's reader and writer of each form are
  compiled; a value of each reads back from the text its writer gives, a malformed spelling of each is refused by
  name, and a trace of the three replays to a log that holds each value as the trace does
  (`backends/rust/tests/tests/a_record_reads_back_the_form_it_writes.rs`). The generated readers are written in
  shapes clippy's `-D warnings` does not refuse, with no `allow`: a value that may be absent is an `Option` mapped to
  its read and transposed, a union a `match` whose last arm is its last case, a list a `for` loop.

On Kotlin the same is in place: `com.sce.runtime.test.FromCanonical`, `Trace`, `TraceAdapter`, `runSuiteWithTraces`
and `runRunner` (`runnerMain` on the JVM) in the runtime, `KotlinReading` beside `KotlinCanonical`, and the Kotlin
twins of the Rust tests (`ATestSuiteRunsThroughItsRunnerTest.kt`, `ARecordReadsBackTheFormItWritesTest.kt`,
`TraceTest.kt`), which replay the same trace to the same log byte for byte; a reader throws a `TraceRefusal` in the
words of the Rust one.

On C++ the same is in place: `sce/include/test/` (`Trace.h`, `FromCanonical.h`, `runSuiteWithTraces` and
`recordSuiteWithTraces` of `Suite.h`, `Recorder.h`, `Runner.h` and, for `--managed`, `Managed.h`) in the runtime,
`CppReading` beside `CppCanonical`, and the C++ twins of the Rust tests (`tests/test_runtime/TraceTest.cpp`,
`RecorderTest.cpp`, `RunnerTest.cpp`, `ManagedTest.cpp`, `ManagedRequestTest.cpp`, `ManagedOutletTest.cpp`,
`ModuleParametersTest.cpp`, and `ATestSuiteRunsEndToEndTest.cpp`, `ARecordReadsBackTheFormItWritesTest.cpp` and
`ARunnerProgramWritesTheLogOfEachTraceTest.cpp` under
`tests/integration/`), in the words of the Rust reader. Its configuration of every form is the one Rust and Kotlin
read, `trace_forms/forms_configuration.scxml`, whose `order_placed` holds a union, a value of each of its cases (one
with a record, one with nothing, one with a byte string) written, read back in its case and replayed, and each
malformed spelling of a union refused by name; beside it, `trace_forms/unionless_forms_configuration.scxml`, which
takes `order_taken` in `order_placed`'s place, reads and replays the forms a union does not hold. The corpus's
`orders_suite` replays `order_placed` through `orders_configuration` too (§12.1), and its readers of a union go
through `FromCanonical::unionCase` (`TraceTest.cpp`).

On Go the same is in place: the readers of each form beside the writers in the package `testprofile/canonical`
(`from_canonical.go`, each answering an error in the words of the Rust reader), `ParseTrace`, `TraceAdapter`,
`RunSuiteWithTraces`, `RunRunner` and `RunnerMain` in `testprofile`, `GoReading` beside `GoCanonical`, and the Go twins
of the Rust tests (`trace_test.go`, `runner_test.go` and `canonical/from_canonical_test.go` in the runtime;
`a_test_suite_runs_through_its_runner_test.go` and `a_record_reads_back_the_form_it_writes_test.go` under
`backends/go/tests/integration/static_datamodel/`), which replay the same trace to the same log byte for byte, in
place and through the program as a process. A Go function literal names the types it answers, so each generated read
is an expression of the value and an error, a record, a list and a value that may be absent a function literal called
where it stands. A union is a function literal too, which binds its case (`canonical.ReadUnionCase`) and holds a
`switch` on the case's variant whose `default` is its last case, so no end is left to reach; each case reads its record
in the union's own scope, or the empty object of a case that holds none (`canonical.ReadNoRecord`), and builds the
value by the constructor of its case. Its configuration of every form is the one Rust and Kotlin read,
`trace_forms/forms_configuration.scxml`.

On Swift the same is in place: `SceTestProfile` (`FromCanonical.swift`, `Trace.swift` with `TraceAdapter`,
`runSuiteWithTraces` of `Suite.swift`, `runRunner` of `Runner.swift` and `runnerMain` of `RunnerMain.swift`) in the
runtime, `SwiftReading` beside `SwiftCanonical`, and the Swift twins of the Rust tests
(`backends/swift/runtime/Tests/SceTestProfileTests/TraceTests.swift`, and `ATestSuiteRunsThroughItsRunnerTests.swift`
and `ARecordReadsBackTheFormItWritesTests.swift` of `backends/swift/tests`), which replay the same trace to the same log
byte for byte, through the function, the program run in place and the program run as a process; a reader throws a
`TraceRefusal` in the words of the Rust one, and a name is read by its bytes, never by Swift's comparison of texts. A
configuration whose system port takes a record Swift writes no unit of is refused by name. Its configuration of every
form, `trace_forms/closed_enum_forms_configuration.scxml`, takes `closed_enum_form_extras` in `form_extras`' place,
since a Swift record holds no value of an enum of an open set.

On Python the same is in place: `sce_runtime.testprofile` (`from_canonical`, `trace`, `run_suite_with_traces` of
`suite`, `runner`) in the runtime, `PythonReading` beside `PythonCanonical`, and the Python twins of the Rust tests
(`backends/python/tests/testprofile/test_a_recorded_trace_is_read_and_replayed.py` and
`test_a_value_is_read_back_from_its_canonical_form.py`, and
`test_a_test_suite_runs_through_its_runner.py` and `test_a_record_reads_back_the_form_it_writes.py` under
`backends/python/tests/integration/static_datamodel/`), in the words of the Rust reader; a reader raises a
`TraceRefusal`. A trace is read by the runtime's own JSON reader, which keeps a number's text and refuses `NaN`,
`Infinity` and a member named twice, where Python's `json` would read them, and a trace file is read as its bytes, so
a `\r\n` is not read as the line feed a file may end in. Its configurations of every form are C++'s,
`trace_forms/forms_configuration.scxml`, whose `order_placed` holds a value of each case of its union, each built by
the class of its case and read back in it, and `trace_forms/unionless_forms_configuration.scxml` beside it. The
program keeps `sys.stdout` for the contract's lines and hands
it to the standard error while the cases run, where a generated statechart's `<log>` prints.

On C11 the same is in place: `sce/test/input_trace.h` (the trace, its canonical text and its player),
`sce/test/from_canonical.h`, `sce_test_run_suite_with_traces` of `sce/test/suite.h` and `sce/test/runner.h` in the
runtime, `C11Reading` beside `C11Canonical`, and the C11 twins of the C++ tests
(`backends/c/tests/unit/input_trace_test.c`, `runner_test.c`, and `test_a_test_suite_runs_through_its_runner.c`,
`test_a_record_reads_back_the_form_it_writes.c` and `test_a_runner_program_writes_the_log_of_each_trace.c` under
`backends/c/tests/integration/`), in the words of the Rust reader. Its trace is the input trace,
`sce_test_input_trace_t`, since the test log already holds the name `sce_test_trace_t`; a value is read from the JSON
reader the saved state is read with (`sce/saved_json.h`), every refusal is a sentence in a `sce_saved_error_t`, and
every table is bounded, a trace past a bound refused by name. The runner makes its log directory through
`sce_directory_make` (`sce/directory.h`), whose POSIX implementation is in the runtime's platform tier. It reads the
same configurations of every form as C++, a value of each case of `order_placed`'s union built by the constructor of
its case (`order_payment_case_card`, `_cash`, `_voucher`) and read back in it, its readers of a union
`sce_test_from_canonical_union_case` and `sce_test_from_canonical_no_record`.

The trace replay and the runner program are in place on all seven backends, Rust, Kotlin, C++, Go, Swift, Python and
C11, each over the same design: the reader of each form in the runtime beside its writers, the reader of each record and `input` in the
unit of a configuration over the same walk, a player behind the system adapter, the runner function and the program
of §4.

## 11. The lane

The lane runner's steps, why a disagreement between the two runs is never resolved, the canonical order of a log's
records, which backends take part, and where the lane runs, SCE's CI job among them. This section lives in
`docs/DESIGN.md` of https://github.com/newmassrael/sce-ttcn3-titan, under the same number. On SCE's side every one of
the seven native runtimes writes the log the lane compares, held to one expected log (§13.3), so each can take part
once its runner replays a trace (S1).

## 12. The corpus

The corpus is SCE's: the suites, their recorded traces, their expected logs, and the codec documents of the message
types their mapped ports carry. ADR 0091 §7 asks it to cover every row of its §2 and every refusal of its §3. An
expected log is the canonical log a reviewed native run wrote for one trace. SCE's own tests hold every backend's run
to it, so a change of native behaviour shows in SCE before it reaches the lane. This is what the tree holds on
2026-11-13.

### 12.1 What runs today

- **`runtime_suite`** (`sce-build/tests/fixtures/test_profile/runtime/`) runs end to end on all seven backends: four
  test cases, an MTC alone and with PTCs, each verdict the profile has, and a guard that ends in `error`.
- **`job_suite`, `orders_suite` and `nested_suite`** (`sce-build/tests/fixtures/test_profile/` and
  `sce-build/tests/fixtures/ttcn3_export/`) are exported and validated, and run end to end on the Rust runner
  (all three on all seven backends),
  each from one trace under `sce-build/tests/fixtures/test_profile/runs/<suite>/traces/`:
  - `completes_in_time` (world `job-timeout,job-retry`): a `job_status` at 1 ms that every matcher of
    `every_matcher` accepts (a value list holding a range, `ifpresent` on an absent text, a list of three codes
    matched as `3`, `?` and a complement, `*`, `omit` and a template reference); the tester tells the helper over
    the connected port, the helper passes, and the tester settles for the 500 ms its start gives and passes at
    501 ms, leaving the state that invoked the helper, which kills the helper, done by then (`component-killed`).
  - `orders_case`: an `order_placed` at 1 ms of two lines, a VIP customer, a priority and a card, which
    `order_placed_match` accepts over its list of records, its template references, its record within the record
    and its union; the tester passes at 1 ms.
  - `nested_case`: an `order_placed` at 100 ms, which the atomic state's targetless branch takes before its
    ancestor's, and one at 500 ms, taken in `deep` by the ancestor `outer`'s internal branch, which exits `deep` and
    `second` and enters `first`, restarting the running timer `tick`; `tick` then runs out at 750 ms and at
    1250 ms, and the tester passes at 1250 ms.

  Their runners are `job_suite_runner`, `orders_suite_runner` and `nested_suite_runner`, held as `boundary_suite`'s
  is. The other backends replay them from the same traces to the same expected logs, by the tests that replay
  `boundary_suite` (below; Go has the programs `cmd/job_suite_runner`, `cmd/orders_suite_runner` and
  `cmd/nested_suite_runner`): `job_suite` on all six, since every backend makes the machine's value of the
  composed `job_status` its tester's receive branch reads (TP §12.6), and `orders_suite` and `nested_suite` on
  all six, since every backend's test profile matches a union (`codegen_matrix::TEST_PROFILE_UNION_BACKENDS`),
  which `order_placed` holds.
  `ping_suite` (`assembly/`) is exported and validated and runs nowhere; the corpus does not need it.
- **`cookie_suite`** (`sce-build/tests/fixtures/ttcn3_export/`, ADR 0091's amendment of 2026-12-22) is exported
  and validated and replayed on all seven backends, its runner `cookie_suite_runner` (Go:
  `cmd/cookie_suite_runner`), each test case from one trace under `runs/cookie_suite/traces/`:
  - `echoes_the_cookie`: a `chunk_batch` at 1 ms whose second chunk is an initiation; the tester stores its cookie by a
    value redirect, `cookie := messages[1].initiation.cookie`, and sends a `cookie_echo` with the octet at index 1
    replaced (`replace(cookie, 1, 1, 'FF'O)`), and passes at 2 ms.
  - `meets_a_short_cookie`: the same batch with a cookie of one octet, which holds no octet at index 1: the send is
    a dynamic error, and the test case ends with `error` at 1 ms with nothing sent.
- **`keepalive_suite`** (`sce-build/tests/fixtures/ttcn3_export/`, ADR 0091's amendment of 2026-12-22 on a timer's
  duration) is exported and validated and replayed on all seven backends, its runner `keepalive_suite_runner` (Go:
  `cmd/keepalive_suite_runner`), each test case from one trace of no inputs under `runs/keepalive_suite/traces/`, the
  suite's module parameters a lease of 10 s, a `per` of 3 and a `spare` of 0:
  - `keeps_alive`: a timer started for `lease / per`, 3333333 microseconds, the exact fraction truncated once, then
    for `lease * 3 / 2`, 15 s; the tester passes at 18333333 microseconds.
  - `divides_by_zero`: a timer started for `lease / spare`, a division by zero, which ends the test case with `error`
    at 0.
  - `meets_a_negative_duration`: a timer started for `per - lease`, seven seconds less than none, a negative timer
    value, which ends the test case with `error` at 0.
- **`instant_suite`** (`sce-build/tests/fixtures/test_profile/instant/`, ADR 0242, D10) is exported and validated
  and replayed on all seven backends, its three test cases from one trace each under `runs/instant_suite/traces/`,
  the same in all three: a `signed_reading` at 1 ms, the instant the tester's timer expires.
  - `takes_the_message_written_first` and `takes_the_expiry_written_first`: the two branches are written in the two
    orders, and P3 takes the first, so one passes and the other fails.
  - `guard_falls_at_that_instant`: its guard is 1 ms, so the test case ends with `error` before anything of the
    instant is delivered.
- **`unreadable_octets_suite`** (`sce-build/tests/fixtures/test_profile/unreadable_octets/`, ADR 0102's amendment of
  2026-12-26) is exported and validated, and replayed by the backends that read the messages of a codec for a test case
  (`codegen_matrix::CODEC_MESSAGE_BACKENDS`: Rust), its runner `unreadable_octets_suite_runner`, each test case from
  one trace of `octets` inputs under `runs/unreadable_octets_suite/traces/`. A backend that comes to read them is held
  to the same logs. The first three wait for a sign of life and step over whatever else comes by a receive any:
  - `steps_over_a_cut_greeting`: a greeting whose header announces an extension that is not there, which no codec reads;
    the tester takes it, hears nothing more, and ends `inconc` at 1 s.
  - `steps_over_a_carry_of_no_entry`: a carry of its head and its sequence number alone, which reads, a list of no
    entries; the same arm takes it, and the test case ends as the one before.
  - `hears_the_sign_behind_a_cut_carry`: a carry whose entry is cut short at 100 microseconds and a sign of life at 200,
    on which the tester passes.
  - `leaves_a_cut_carry_at_the_head`: the same two before a tester that takes any message that reads and no other: the
    first stays at the head of the port and the second behind it, and the timer ends the wait with `fail` at 1 s.
- **`link_suite`** (`sce-build/tests/fixtures/ttcn3_export/`) and **`bench_suite`**
  (`sce-build/tests/fixtures/test_profile/bench/`), whose maps hand the system adapter values (docs/adr/0247, D12), are
  exported and validated, and run by the backends that generate such a configuration
  (`codegen_matrix::MAP_PARAMETER_BACKENDS`: Rust and C++) against a system adapter that reads the values: both suites
  on Rust (`backends/rust/tests/tests/a_system_adapter_is_told_of_its_ports_and_their_values.rs`), `link_suite` on C++
  (`tests/integration/ASystemAdapterIsToldOfItsPortsAndTheirValuesTest.cpp`). A trace holds what crossed an
  adapter and nothing it was told, so neither suite has one here.
- **Every test case of `runtime_suite` has a trace and an expected log.** The
  traces are `sce-build/tests/fixtures/test_profile/runtime/traces/<test case>.json`, written by hand, each the
  inputs the tests' system adapter gives that test case (§10.2):
  - `answers_the_job`: the reply of code 0 to job 7 on `sut` at 500 (an instant in microseconds, as a trace's `at`
    is); the case passes at 500.
  - `serves_a_ptc`: no input, since its configuration has no system port; the MTC answers its PTC and passes at 0,
    its done branch leaving the state that invoked the PTC, which kills the PTC, done by then
    (`component-killed`, TP §12.5).
  - `keeps_a_ptc`: no input, since the idler's system port `quiet` is never sent to; the MTC's timeout at 10 ms
    leaves the invoking state, which kills the idler while it still runs (`component-killed`), and the removed
    PTC's `inconc` outweighs the MTC's `pass` at 15 ms.
  - `answers_before_the_guard`: the same reply as `answers_the_job`, at 500; the guard of 0.1 ms ends the case in
    `error` at 100, before the reply is due, so the reply is never delivered.

  Each trace's expected log is `expected_logs/<test case>.json` beside them (TP §12.5). On all seven backends the
  suite's runner program replays the whole directory of traces in the world of every feature
  (`ptcs,removal,guard`), and so does the runner run in the process on every backend but Rust; each backend's test
  holds every log written to its expected log byte for byte, and the set of logs written to the set of expected
  logs. `sce-codegen check-trace` holds each trace to fit the suite (§10.4). Each trace's expected record,
  `expected_records/<test case>.json`, is the trace the runner's recorder writes of its run (`--record-dir`, §4;
  docs/adr/0102, C-8), held byte for byte on Rust (`a_test_suite_runs_through_its_runner.rs`) and on C++
  (`ARunnerProgramWritesTheLogOfEachTraceTest.cpp`).
- **`boundary_suite`** (`sce-build/tests/fixtures/test_profile/boundary/`) runs what `runtime_suite` leaves out of
  every run (§12.2), each test case in a world with no feature, its traces and expected logs under
  `sce-build/tests/fixtures/test_profile/runs/boundary_suite/` (design choice: every suite but `runtime_suite`
  keeps its runs under `runs/<suite>/`, since two suites may share a directory of documents and a runner reads a
  directory of one suite's traces):
  - `exchanges_signed_numbers`: the tester sends a `signed_reading` of a negative value of each signed width, an
    int64 past 32 bits and a uint64 past what an int64 holds, and the trace answers at 250 with one the template's
    negative ranges accept; it passes at 250. The record's codec is content-line, since CBOR holds no signed
    integer.
  - `answers_another_job`: `answers_the_job`'s configuration, answered at 500 for job 8 where 7 was asked; the
    component sets `fail` at 500.
  - `sets_no_verdict`: the MTC sets `none` and ends at 0; the test case's verdict is `none`.
  - `never_ends`: the MTC waits for a reply on a mapped port and holds no timer, the suite gives no guard, and the
    trace holds no input, so no branch fires and no instant is pending: `error` at 0 (P13).
  - `sends_to_a_removed_ptc`: the MTC creates a PTC connected to it, leaves the invoking state at 1 ms, which
    kills the PTC (`component-killed`), and sends on the connected port: a dynamic error, `error` at 1000 (P6,
    P13). The end of the test case removes no other PTC and writes no other kill.
  - `takes_before_its_exits`: a reply at 500 takes the MTC's receive branch, whose `message-received` is
    written before the state it leaves logs its exit and before the branch's content logs; the timer the next
    state starts runs out at 1500 and its `timer-timed-out` is written before that state logs its exit, and the
    MTC passes at 1500 (TP §4.4, P4: the take is step 1, the exits step 2, as the TTCN-3 side's
    `p.receive(t) -> value v { ... }` and `t.timeout { ... }` log them).

  The suite's Rust runner, `boundary_suite_runner`, replays the directory and each log is held to its expected log
  and each record to its expected record, `expected_records/<test case>.json` (docs/adr/0102, C-8), and the records
  it writes replay to the same logs (`backends/rust/suite-runners/tests/the_corpus_replays_to_its_expected_logs.rs`, which
  holds `job_suite`, `orders_suite` and `nested_suite` the same way, as the C++ test below holds the suites C++
  generates); `sce-codegen check-trace` holds each
  trace to fit the suite, and the validator holds its export (`a_ttcn3_export_is_validated_apart_from_the_exporter`).
  The expected logs and records are written by the Rust runner, `scripts/regen_corpus_expected_logs.sh`, and
  reviewed before they are committed. The other six backends replay the same directory through their runners run in place, each
  log held to the same expected log: Kotlin `ACorpusSuiteReplaysToItsExpectedLogsTest.kt`, Go
  `a_corpus_suite_replays_to_its_expected_logs_test.go` (and the program `cmd/boundary_suite_runner`), Swift
  `ACorpusSuiteReplaysToItsExpectedLogsTests.swift`, Python `test_a_corpus_suite_replays_to_its_expected_logs.py`,
  C++ `tests/integration/ACorpusSuiteReplaysToItsExpectedLogsTest.cpp` (and the program `boundary_suite_runner`)
  and C11 `backends/c/tests/integration/test_a_corpus_suite_replays_to_its_expected_logs.c`.
- **Every message type a mapped port of the corpus carries has a codec document, but two that no format holds.**
  The documents are `sce-build/tests/fixtures/test_profile/codecs/<record>_codec.scxml` (design choice: one
  directory for the corpus, so a record that several suites carry has one codec, named by the record as the trace and
  the log name it, with `_codec` after it so that the codec's unit and the record's never share a name). Each is a
  CBOR map (`SCE_FORGE.md` §4.6.1) or one content-line component (§4.6.4) whose entries are the record's fields by
  their ids, each entry of its field's type, `optional<T>` where the field may be absent, and a text's or a byte
  string's bound its `sce:max-size`: the binding reads a field by the entry of its id (DD §8.4).
  `sce-build/tests/a_mapped_message_type_has_its_codec_document.rs` walks each suite of the corpus to the record
  types its system ports carry (`sce-repository-tests/src/lane_corpus.rs`), and holds each to its codec document
  through the parser's own model of the codec, and every codec document to a record a mapped port carries.
  Two records have none, since a field of each is of a type neither format holds: `job_status` (`codes`, a list of
  integers: CBOR holds only a list of records of scalars, and content-line no list of integers) and `order_placed`
  (`lines`, `customer` and `payment`: a list of records holding an enum, a record within the record and a union).
  The test names each with that field and holds the field to have no form. So `job_suite`, `orders_suite` and
  `nested_suite`, whose mapped ports carry them, run natively and cannot yet run in the lane: the lane needs a CBOR
  form of a list of integers, of a record within a record and of a union (the open question of §14), or suites
  whose mapped ports carry records the two formats hold.

### 12.2 The rows of ADR 0091 §2

| Row | Runs on all seven backends (`runtime_suite`, `boundary_suite`, `job_suite`, `orders_suite`, `nested_suite`) | Missing from every run |
|---|---|---|
| Type definitions | records of unsigned integers, and of signed and 64-bit integers; an optional field, a text and a list of integers; enums, a byte string, a list of records, a record within a record and a union (`orders_suite`, `nested_suite`) | |
| Template | specific values, `?`, record matching, value parameters, ranges of signed integers, every mechanism of TP §6.1 (`every_matcher`); union matching and template references (`orders_suite`) | |
| Port type | yes | |
| Component type | yes | |
| Test configuration | `connect` and `map` | |
| Test case | yes | |
| Module parameters | a feature (PICS), `<sce:module-parameter>` | |
| Control part | the order, selection by `all` and `any`, guards | |
| `setverdict` | `pass`, `inconclusive`, `fail`, and `none` written by a document | |
| `alt` with receive branches | yes | |
| `timer` | start, stop, timeout, a default duration, a duration given at the start (`job_suite`), a restart (`nested_suite`) | |
| `altstep` and `activate` (ancestor transitions) | `nested_suite` | |
| `send` | yes | |
| PTC `create`, `start`, `done`, `kill` | all four, the kill of a PTC that still runs and of one that is done each recorded as `component-killed` (TP §12.5) | |
| `log` | yes | |

The two ways a document leads a run to `error` besides the guard, a test case that can never end, which is `error`
with no instant pending (P13), and a dynamic error, such as a send to a removed PTC's port (P6, P13), run on all
seven backends too (`boundary_suite`'s `never_ends` and `sends_to_a_removed_ptc`). Every row runs on all seven
backends, since every backend's test profile matches a union (§12.1). Which run shows each aspect of each row is
held by `sce-repository-tests/tests/the_corpus_covers_every_row_and_refusal_of_adr_0091.rs` (§13.1).

### 12.3 The refusals of ADR 0091 §3

Every refusal has a refused fixture that `sce-build`'s tests hold to its diagnostic, with one exception, whose
reason is recorded below the table:

| Refusal | Fixture (`refused_*.scxml`) |
|---|---|
| a native expression | `component_native_condition` |
| a construct that raises a script-engine cause | **none**: no test component reaches `test-profile/script-engine`, since an earlier refusal or the data model stops every cause first (below) |
| a `datamodel` that is not `sce-static` | `component_datamodel`, `port_type_datamodel` |
| a `cond` that reads the received message | `component_cond_reads_message` |
| `<parallel>`, `<history>`, `<script>` | `component_parallel`, `component_history`, `component_script` |
| `<donedata>` as a verdict | `component_donedata` |
| a receive branch whose template is not an incoming type of its port | `component_receive_not_in` |
| a test case selected by an undeclared feature | `suite_feature_undeclared` |
| `<raise>`, and a `<send>` to `#_internal` | `component_raise`, `component_send_internal` |
| a `<send>` whose target is not a port of the component | `component_send_unknown_port` |
| a `<send>` with a delay, and `<cancel>` | `component_send_delay`, `component_cancel` |
| an `<invoke>` of anything but a test component | `component_invoke_not_component`, `component_invoke_type` |
| a transition that is not one branch kind | `component_branch_event`, `component_branch_two_kinds` |
| a done branch whose target keeps the invoking state active | `component_done_branch_stays` |

`test-profile/script-engine` is raised by `refuse_script_engine` (`sce-build/src/test_component/rules.rs`), which
the parser asks of a test component after the script-engine analysis (`sce-build/src/script_engine_analyzer.rs`).
It is a backstop: it holds a test component's manifest to `needs_script_engine = false` whatever cause the analysis
names later. Its unit test, `a_test_component_that_needs_a_script_engine_is_refused_by_its_cause` in the same file,
gives a test component's model a cause and holds the refusal's code and `actual`. No document reaches it, for this
reason, checked on 2026-11-13 against the parser:

- A test component's data model is `sce-static`; `crate::test_component::read` refuses any other as
  `test-profile/datamodel` (`component_datamodel`) before the rest of the document is read.
- Under `sce-static` the analysis drops every cause whose expression the data model types and lowers
  (`ScriptEngineCauseKind::is_typed_under_static`): `datamodel-variable-init`, `transition-guard`,
  `send-param-expr`, `if-condition`, `elseif-condition`, `assign-action`, `log-expr`, `host-invoke-expr`,
  `donedata-param`, `donedata-content`, `hybrid-invoke`, `foreach-action`, `static-invoke-namelist`,
  `send-namelist`, `cancel-expr`, `send-content-expr`, `mesh-rpc-request-expr` and `mesh-rpc-srcexpr`.
- Each of the five causes left is refused first by `check_document`, which the parser asks of a test component
  before its states are read, or is never raised:

| Cause (wire `kind`) | Where it is stopped first | Fixture |
|---|---|---|
| `global-script` | a `<script>`: `test-profile/component-construct` | `component_script` |
| `unresolved-external-script` | a `<script src>`: the same refusal | `component_script` |
| `inline-script-action` | a `<script>` in executable content: the same refusal | `component_script` |
| `send-dynamic-attr` | not raised under `sce-static`; on a component's `<send>`, `eventexpr`, `targetexpr`, `typeexpr`, `delayexpr` and `idlocation` are refused as `test-profile/send` | `component_send_delay` |
| `child-invoke-needs-script-engine` | raised only for an `<invoke>` of the SCXML processor, which a component may not write: `test-profile/invoke`, or `validation/missing-attribute` where it writes no `type` | `component_invoke_type` |

A PTC's own `<invoke type="http://sce.dev/ext/test-component">` is read as an invocation the runtime serves, whose
child the parser does not read, so it raises no cause either. A PTC document that is itself refused is refused where
a test configuration reads its components (`open_component` in `sce-build/src/forge/test_profile_assembly.rs`), not
in the component that invokes it, which is accepted on its own.

### 12.4 What the corpus must gain (slice S2)

- a trace for every test case of every runnable suite, and the expected log of each trace (`runtime_suite`'s are in
  place, §12.1);
- every message type a system port of a runnable suite carries is a codec message type (ADR 0102 §1.1), CBOR or
  content-line, and positional once ADR 0100 and ADR 0102's step 8 land, so that every message crossing the system
  interface passes through a codec on both sides. An event schema on a system port stays legal in the profile, its
  encoding left to the test system, but the reference set has no codec for it, so no runnable suite of the corpus
  carries one. The codec documents of every message type a format holds today are in place (§12.1); `job_status` and
  `order_placed` wait on the CBOR forms of ADR 0101;
- for each codec kind, traces whose inputs are given as `octets` (ADR 0102 §2.1), a frame the codec refuses among
  them, which both sides queue at the frame's instant as a message no template matches (ADR 0102, amendment of
  2026-12-26): done for a positional codec, by `unreadable_octets_suite` (§12.1); and a trace that gives a codec type's
  input as a `value`, which both sides encode and decode;
- the record each runner writes of each trace (ADR 0102 §3), held on every backend to one expected record, which
  holds the seven generated codecs of each kind to one encoding of every send;
- runnable suites that cover the "missing" column of §12.2, including the two `error` cases: done,
  `boundary_suite` (§12.1), replayed on all seven backends, its expected logs written by the Rust runner and
  reviewed;
- `job_suite`, `orders_suite` and `nested_suite` (or suites that replace them) made runnable end to end, so that
  their rows run as well as export: done, all three on all seven backends, their expected logs written by the
  Rust runner and reviewed (§12.1); they run in the lane only once their mapped records have a codec (above),
  which ADR 0101's steps 1 to 4 and 6 give;
- a fixture that raises `test-profile/script-engine`, or a recorded reason why no profile document can reach that
  refusal once `datamodel` is held to `sce-static`: done, the reason is recorded in §12.3.

## 13. The slices

SCE's slices come first, because the downstream depends on the surfaces they land. Each of SCE's slices lists what it
builds, the tests it brings and the files it changes, so that merges can be planned. The downstream's slices are
listed in DD §13.2.

### 13.1 In SCE

**S1: the trace surface and native trace replay.**

- The schema, the const and the row of §10.4, and `sce-codegen check-trace`. The trace's values take the form TP
  §12.5 defines (§10.3).
- The trace player and the generated value conversions of every backend, and each backend's runner (§10.5).
- Tests: per backend, a trace of `runtime_suite` replays to the verdicts its test cases expect, and `check-trace`
  refuses each case of §10.2.
- Files: `schemas/`, the command in `sce-build/crates/facade/cli/ttcn3.rs`, `SCE_WIRE_CONTRACTS.md`,
  `docs/SCE_TEST_PROFILE.md`, the seven test runtimes and their generators, and the generated test trees those
  generators write.
- In place, so S1 is complete: the surface (§10.4), the shared walk of both directions and all seven backends
  (§10.5): on each its readers, its player, its runner and its program, held by the trace of `answers_the_job` to the
  expected log; and `sce-codegen check-trace` (§4, §10.4), which refuses each case of §10.2.

**S2: a corpus with traces and expected logs.**

- The additions of §12.4.
- Tests:
  - per backend, every trace of the corpus replays to its expected log, byte for byte;
  - a test of SCE holds the corpus to ADR 0091 §2 and §3: each row and each refusal names the suite or the fixture
    that covers it.
- The expected logs are written in `sce-test-log.v1`, whose schema and native writers are in place (§13.3). The
  traces they are written for are replayed through S1. The codec documents depend on neither, and can land first.
- Files: the corpus fixtures, their traces, expected logs and codec documents, and the test that holds the coverage.
- In place: the traces and the expected logs of every test case of `runtime_suite`, and on each backend the first
  test above over them (§12.1); the traces and the expected logs of `boundary_suite`, replayed on all seven
  backends, and of `job_suite`, `orders_suite` and `nested_suite` (§12.1), each replayed on all seven backends, and
  each log held to its expected log;
  the codec documents (§12.1); and the second test,
  `sce-repository-tests/tests/the_corpus_covers_every_row_and_refusal_of_adr_0091.rs`. It reads the rows of ADR 0091 §2
  from the ADR's table and the refusals of §3 from its bullets, so a row or a refusal the ADR gains is uncovered until
  the test names its cover. Each row is held by its aspects (a union, `omit`, a restart, ...), each aspect by the
  runs that show it, a run being a test case of a suite of the corpus with its trace and its expected log, and the
  `error` of P13 by the guard, a test case that can never end and a dynamic error. Each refusal is held by its
  refused fixtures, each one the parser's tests hold to its diagnostic, or by the reason §12.3 records. Every aspect
  has a run.

### 13.2 In the downstream

Slices D1 to D5: the skeleton, its licence and the adapter interface; the pinned Titan build and the Main Controller
patch; the reference adapters and the codecs; the binding and the logger; the lane and C3. This section lives in
`docs/DESIGN.md` of https://github.com/newmassrael/sce-ttcn3-titan, under the same number.

### 13.3 Order of work step 6's log is in place

Step 6's canonical log is in place: its schema, `schemas/sce-test-log.v1.schema.json` (`pre-release`), its row of
`SCE_WIRE_CONTRACTS.md`, and its writers in all seven native runtimes (Rust, C++, Kotlin, Go, Python, C11 and Swift),
each held to one expected log, `sce-build/tests/fixtures/test_profile/runtime/expected_logs/answers_the_job.json`
(TP §12.5). What S2's expected logs, D4's logger and D5's comparison (DD §13.2) need from step 6 is therefore there,
and none of them waits on it. What remains of C3 is the TTCN-3 side, D4's logger plugin writing the same log from
Titan's events and D5's comparison of the two logs, and the corpus they run over, S2's traces and expected logs
replayed through S1. Step 6 stays the step that holds the law over the whole corpus, which D5 applies to S2's corpus.

The log gained the kind `component-killed` on 2026-11-16 (ADR 0091's amendment of that day, TP §12.5), with the
member `component`, written by all seven native runtimes where a component's exit kills the PTC it invoked (P9) and
held by the expected logs of `serves_a_ptc`, `keeps_a_ptc`, `sends_to_a_removed_ptc` and `completes_in_time`. D4's
logger writes it from the event of the export's `kill` statement (TP §9.2 E11), which TCI names `tliCKill`, and
from no kill Titan makes when a test case ends: the native run writes none for the removals of P10 and P11 or for
the end a dynamic error makes, so a kill the logger took from Titan's teardown would be a disagreement under C3.

## 14. What this design leaves open

- **The names of -5 and -6.** DD §7.2 is checked against the two texts in slice D1 (DD §13.2), and with it the name
  of the log record `message-detected`'s TCI event and the shape of TRI's message operations, on which ADR 0102 §2
  rests.
- **A second TTCN-3 tool.** Running the suite on a second tool, by a binding of the same interface, remains the
  stronger form of C1 (answer 1). It is not planned.

Closed since the design was written:

- **Where the canonical value form is owned.** TP §12.5 owns it, with the log's schema, and §10.3 refers to it for the
  trace's values. The form there writes a byte string in upper-case hex. This design's earlier statement of the form,
  which wrote it in lower-case, is withdrawn.
- **SCE's own codecs in the lane.** This design first let the native side hold values and use no codec (TP §12.2), so
  that only the TTCN-3 side encoded. ADR 0102 §2 closes it: a message of a codec type crosses the system adapter as
  octets on both sides, as TRI places it. A trace input gives the wire bytes (`octets`) or a value; the native run
  decodes with SCE's codec generated from the document and the TTCN-3 run with its binding, and both log the decoded
  value at the input's instant (`message-detected`), which C3 compares, or the octets it could not read. Both runs
  encode every send; where both encoders write one canonical encoding, the encode check compares their bytes, a check of
  the codecs the lane runs beside C3 and reports apart from it (ADR 0102 §2.5). A codec failure of a value on either
  side is `error` (P13).
- **Positional binary codecs.** A suite binds a positional message type to a consumer's TTCN-3 module, which encodes
  it with Titan's RAW engine and external functions of its own (ADR 0102 §1.2, §1.3); the reference positional
  binding is written in the downstream from `SCE_FORGE.md` §4.6 once ADR 0100 lands, and positional codecs become
  message types at ADR 0102's step 8.
- **The content-line binding's library.** ADR 0091 answer 1 pinned libical. libical 4.0.7 does not write SCE's
  content-line format: it strips trailing whitespace from a value, writes a backslash of an `X-` property's value
  twice, and writes RFC 6868's caret escapes in parameter values, which codec-format 2 does not read, and it refused
  39 of the 52 encode cases of SCE's oracle. The downstream replaced it with a binding written from RFC 5545 §3.1 and
  `SCE_FORGE.md` §4.6.4 alone, which passes the oracle whole at `SCE_PIN` `eaec7ae62e` (98 of 98 decode cases, 52 of
  52 encode cases, 77 of 77 rejects). §1, §2.1 and §3 were rewritten for it; §1 states what the change does to the
  binding's independence.
