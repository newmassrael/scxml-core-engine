# ADR 0247 — A test manager runs a suite's program by one request and frames on its standard streams, and a run that does not say how it ended is a failure of the test system

- Status: Accepted (2026-12-26); the answers of the consumers and of the first adapter's author, of 2026-12-25, are
  worked in and listed at the end.
  Amended 2026-12-26 by ADR 0102's amendment of that day, before any program writes a frame: octets no codec reads are
  a message of the test case, so D6 has another example and P13 another word of a codec failure, and a `record` frame
  says why they could not be read (D8).
  Amended 2026-12-27: a program that can move neither stream refuses `--managed`, which on Rust is one on Windows (D7,
  D11).
  Amended 2026-12-27: the adapter's calls of each further runtime carry a message as its value or as its octets from
  their first version, and the codec messages of that backend follow directly ("Order", steps 5 and 6).
- Date: 2026-12-25
- Scope: the wire schemas `schemas/sce-test-run-request.v1.schema.json` and
  `schemas/sce-test-run-frame.v1.schema.json` (new) and their rows of `SCE_WIRE_CONTRACTS.md`; the exchanges
  `sce-build/tests/fixtures/test_run_exchanges/` and the test that holds them,
  `sce-repository-tests/tests/a_test_run_exchange_is_held_to_its_wire_schemas.rs`; and, as the steps of "Order" land,
  the `main` of a generated suite, the system adapter of each runtime, the documents of a suite and one example of a
  manager.
- Amends, as the steps below land (each amended document gains an "Amended by: ADR 0247" line):
  `docs/SCE_TEST_PROFILE.md` §5.2 (P13), §11.6, §11.7, §11.8, §12.4 and §12.5; `docs/SCE_TTCN3_LANE.md` §4; ADR 0091
  section 4 (what the verdict `error` records) and its amendment of 2026-12-25 (the stop and the sink); ADR 0102
  section 3 (when the recorder keeps an output).
- Related: ADR 0057 (features and worlds), ADR 0094 (the source-hash of a document's input closure), ADR 0211 D8 (a
  surface of JSON Lines), ADR 0242 (a host that runs a suite in its own process).
- Requested by: downstream consumers whose test managers run suites that were generated and built ahead of time.

## Context

### What is asked

A test manager shows a person the test cases of a suite, takes the values they need, runs one, and reads what came of
it. The suite runs in a program of its own, one process for each run. Between the two processes there is no protocol.
The consumers ask for one in which:

1. the program says the version of the protocol, the suite's name and version, and SCE's;
2. it lists its test cases as a world selects them, and for each the module parameters and the values of the test bed
   it reads: name, type, default, and a description a person reads, since a screen makes its input fields of them;
3. the values are judged before anything starts, and every one that does not fit is said at once;
4. one test case is run, and its records of the test log are given one at a time as they are written;
5. the manager can stop it;
6. the end is one of three: a verdict, a failure of the test system with where it arose, or stopped;
7. at the end the trace is given;
8. no word of a protocol under test stands in it: an address is a value the suite declares by name and type.

And they say what surrounds it. A failure of the test system is, in the lower testers they have: no connection to the
upper tester; that connection lost before the case ended; a link to the system under test that cannot be opened (the
address in use, the connection refused); a recorder that failed; messages the test bed was to observe and lost; a
trace that is not of the case. The system under test closing the link is none of them: the case judges that. Neither a
failure nor an error may ever count as a pass. The adapter is linked into the program by whoever builds it, and the
manager knows nothing of adapters. A case that observes a live link sees some 300 messages a second, or ten to fifteen
of 330 KB to 1.6 MB; nothing may be dropped in silence, and a run on a real clock may not be delayed by a manager that
reads slowly.

### What the tree holds

- The library functions run a suite in the caller's process: `run_suite` and `run_suite_with_traces`
  (`backends/rust/runtime/src/test/suite.rs:176`, `:202`). A caller in another process has only the generated `main`
  of the suite (`docs/SCE_TTCN3_LANE.md` §4), which replays recorded traces, all the selected cases in one process,
  and writes files. It takes no system adapter, says nothing while it runs and cannot be stopped.
- The pieces of a run that can be followed and stopped exist on the Rust runtime alone, since 2026-12-25: a sink of
  the test log (`RecordSink`, `run.rs:215`), a stop (`Stop`, `stop.rs:24`) and a run that ends without a verdict
  (`TestCaseEnd::Stopped`, `run.rs:178`).
- The system adapter cannot fail. `SystemAdapter` (`run.rs:230`) returns nothing from a send and an instant or inputs
  from its other two calls, so an adapter that lost its link can only fall silent, which the test case judges as
  silence of the system under test, or stop the program. And it is not told how long it may wait: `next_input` is
  asked for the next input and not given the next timer, so an adapter of a real link that waits there for an input
  lets the timers of the test case go by, and one that does not wait has its input seen only when the next timer
  expires.
- What is known to have failed is given the verdict `error`. P13 names "a codec or adapter failure"; a run with no
  adapter and a trace that does not fit are `error` too (`suite.rs:141`, `docs/SCE_TEST_PROFILE.md` §12.4). The same
  verdict says that a document divided by zero. A reader cannot tell the two apart, and the reason is prose on the
  standard error.
- A value is not judged whole before the run. The generated reader of a module parameter refuses text that is no
  number, but a text past its bound and a name that is no variant are left to the component that reads them
  (`text_parameter`, `enum_parameter`, `runner.rs:249`, `:256`), so they end a test case that has started; and the
  command line stops at the first value it refuses.
- Two wire surfaces stand on either side of this one: the test log (`sce-test-log.v1`), the place of TCI's logging
  interface, and the recorded trace (`sce-test-trace.v1`), what crossed at the place of TRI.

### What the standards give

ETSI ES 201 873-6 (V4.14.1), the TTCN-3 Control Interface, separates the test management (TM) from the executable (TE)
by an interface of operations, TCI-TM, and assumes neither one process nor several (its 6.2). ES 201 873-5 (V4.9.1),
the TTCN-3 Runtime Interface, does the same for the system adapter. This record takes their division of work and gives
it a form between two processes. The operations each part stands in the place of:

| Here | There | What differs |
|---|---|---|
| `hello`.`suite` | `tciRootModule` (-6, 7.3.1.1.1) | the manager names a program and the program names its suite |
| `suite`.`test_cases` | `tciGetTestCases` (-6, 7.3.1.1.4) | each says whether the world selects it and which values it reads |
| `suite`.`module_parameters` | `tciGetModuleParameters` (-6, 7.3.1.1.3), a name and a default (-6, 7.2.1.1) | a type, a description and whether it is a secret, since a person fills it in |
| the values of a `run` | `tciGetModulePar` (-6, 7.3.1.2.4), which the executable calls for each | all of them in the request, so all are judged before anything starts |
| `run`, `stop` | `tciStartTestCase`, `tciStopTestCase` (-6, 7.3.1.1.7, 7.3.1.1.8) | |
| `started`, `end` with a verdict | `tciTestCaseStarted`, `tciTestCaseTerminated` (-6, 7.3.1.2.1, 7.3.1.2.2) | |
| `record` | the events of TCI-TL (-6, 7.3.4.1), as the test log takes them (`docs/SCE_TEST_PROFILE.md` §12.5) | |
| `end` that `failed` | `tciError` (-6, 7.3.1.2.6), an unrecoverable error, with a message | a class a program reads, beside the words |
| what an adapter's call returns | `TRI_OK` or `TRI_Error` (-5, 5.2.0), and `triSAErrorReq` (-5, 5.2.1) between calls | the classes of the failure; -5 leaves them open |
| a value handed to the adapter with a port | the configuration parameters of `triMapParam` (-5, 5.5.2.3) | by the parameters' names |

Two things of the standard are not taken. A stop there makes the case return `ERROR` (7.3.1.1.8), and an error of the
test system does too (the scenario of C.4.4). The profile has already parted from the first (§12.4: a stopped run has
no verdict); this record parts from the second, for the reason the standard itself gives when it draws the scenario:
error situations are "exceptional cases in a test system and not a TTCN-3 concept as such" (C.4.3.2).

The other foundation is older than testing. Whether a transfer was completed can only be said by the end that knows
it, and in the transfer itself; that the channel closed says nothing (Saltzer, Reed and Clark, "End-to-End Arguments
in System Design", 1984). A process that is killed and one that finished close their output alike. It is why TLS ends
a connection with an alert of its own, so that a cut is not read as an end, and why a record of a write-ahead log
counts only with its commit.

## Decision

### D1. A generated suite has one program with two uses, and a process serves one exchange

The generated `main` of a suite is the only main. Its first argument says which use is made of it:

- `--managed`, alone on the command line: the protocol `sce-test-run.v1` of this record;
- any other command line: the one of `docs/SCE_TTCN3_LANE.md` §4, as it stands.

The two share everything but their ends: one judgement of worlds, test cases and values (D4), one run of a test case
against an adapter or a trace, one recorder, one writer of canonical text. Neither has a rule of its own.

The `main` takes a factory of system adapters. A suite's unit gives a program with none, which replays traces; whoever
builds a program against a real system writes the one line that passes a factory, and the manager sees no difference
but in what the program can run. A program built with no adapter and asked for a run without a trace says so
(`adapter-missing`, D6).

A process serves one exchange: one `describe`, one `check` or one `run`. The manager starts a process for each test
case, so nothing of one run reaches the next, not a leaked socket, a static variable nor a corrupted heap, and what a
crash takes with it is one run.

*Not chosen.* **Commands on the command line** (`describe`, `check`, `run --test-case …`): the values and the stop
need the standard input anyway (D4, D5), so there would be two grammars, one of them public to every process of the
machine, quoted differently by every shell and bounded in length by every system. **A conversation of many requests**,
as language servers and debug adapters hold: it needs identifiers for requests, a state machine for what may follow
what, and a rule for a request that arrives during another, and it gives up the isolation of a process for each case,
which the consumers already have. **A socket**: a port to choose, to announce, to guard and to find taken, where every
process is born with three streams. **The protocol in place of the lane's command line**: the lane compares the text
the runtime wrote, byte for byte; a manager between them would write the log itself, and the comparison would then
judge the manager's writer.

### D2. The program speaks first, the manager asks once, and the version is agreed before anything is asked

1. The program writes `hello` before it reads anything. It names every protocol it speaks, the suite and the SCE
   runtime (D3).
2. The manager writes one request, which names the protocol it is of. A manager that already knows the program need
   not wait for `hello`.
3. The program writes the frames of the answer, the last of them `end`. During a `run` the manager may write a `stop`
   (D5) and nothing else.
4. The program ends with status 0.

A protocol is named `sce-test-run.v1`. The number stands for the pair of schemas and for the form of the record and of
the message that a frame carries from the test log and from the trace.

| | reads an older program | reads a newer program |
|---|---|---|
| a manager | picks, of the protocols `hello` names, the newest it knows, and writes a request of that one; where it knows none it writes no request and shows both lists | the same: a newer program goes on naming the older protocols it still speaks |

What no version may change is what a reader needs before it knows the version: one JSON object to a line, and the
members `hello` has, their names and what they mean. Within a version:

- a member may be added to a frame, and a reader ignores one it does not know. The published schema of a frame is
  therefore its reader's and leaves every object of a frame open: a manager that validates by it reads what a later
  program of the same version says (the exchange `says_more_than_this_version_knows`). What a program may write is the
  same file with every object closed, which the test derives from it, so there is one source and no runtime adds a
  member unseen. What an added member may not do is contradict, and the open form refuses that as well: an `error`
  beside another verdict, a `verdict` beside `failed` or `stopped`, a default beside a secret, a wall time beside a
  virtual clock;
- the record of a `record` and the message of a `crossing` or an `unsent` are not a frame's own. They are pieces of
  two other surfaces, whose schemas are closed, and a member added to one of them is a new version of the protocol.
  The manager puts the pieces together into a log that is compared byte for byte and a trace that goes back into a
  request (D8), and each of those is read by a reader that refuses what it does not know; a member passed over on the
  way would be lost from the one and refused in the other;
- the kinds of a frame, the outcomes of an `end`, the classes of a failure and the reasons of a refusal are closed. A
  reader decides by them, and one it does not know leaves it with nothing to decide by, so each addition is a new
  version. A line of an unknown kind is therefore no frame of the agreed version, and the stream is broken (D7), not a
  line to skip;
- a request is an instruction, and an instruction that is ignored is worse than one that is refused: a program refuses
  a request with a member it does not know, naming it. So a member added to a request is a new version too.

A request that names a protocol `hello` did not offer, a line that names none and an input that ends before a request
leave no version to answer in. The program writes no frame, says why on the standard error and ends with status 2.
While the surfaces are `pre-release`, `v1` may still change without a new number (`SCE_WIRE_CONTRACTS.md`, policy 1),
and a manager pins an SCE revision and compares `generator` with it.

*Not chosen.* **The manager speaks first**: it would have to guess a version, and a program that cannot read the guess
has no way to say what it speaks. **A flag for the version on the command line**: a program too old to know the flag
answers with a usage text. **Skipping an unknown kind**: the reader then concludes `pass` from a run that said
something it did not understand. **A closed schema beside a rule to ignore**: the rule would hold only for a manager
that does not validate. **A schema for each side of a frame**: two sources that somebody has to keep alike.

### D3. Seven kinds of frame, each one JSON object on a line, with one spelling

A line is one JSON object in UTF-8 with no byte order mark, ended by one line feed on every platform. A frame is
written in the JSON Canonicalization Scheme (RFC 8785) and holds no number, an integer being the text of its digits,
as the test log and the trace are written, by the writer every runtime already has. Two backends therefore write the
same exchange in the same bytes, but for what is theirs to say (`hello`.`backend`, `hello`.`generator` and
`hello`.`suite`.`source_hash`), for the `utc_us` of `started`, which is the day's, and for each `detail`, which is
prose. A request may be spelled in any way JSON allows, since a manager in any language writes it.

| Kind | Stands | One example |
|---|---|---|
| `hello` | first, always | `{"backend":"rust","generator":"5ce0…","kind":"hello","protocols":["sce-test-run.v1"],"suite":{"name":"bench_suite","source_hash":"5e5e…","version":"1.2.0"}}` |
| `suite` | the answer of a `describe` | `{"features":[…],"kind":"suite","module_parameters":[…],"test_cases":[…]}`, below |
| `started` | once, before the first record of a `run` | `{"clock":"real","kind":"started","test_case":"answers_the_job","utc_us":"1798156800000000"}` |
| `record` | a record of the test log as the run writes it | `{"kind":"record","record":{"at":"500","component":"mtc","kind":"verdict-set","verdict":"pass"}}` |
| `crossing` | a message that crossed the system adapter | `{"crossing":{"at":"0","port":"sut","type":"job_request","value":{"job":"7"}},"direction":"output","kind":"crossing"}` |
| `unsent` | where the `crossing` of a message would, which the adapter did not take (D8) | `{"kind":"unsent","unsent":{"at":"0","port":"sut","type":"job_request","value":{"job":"7"}}}` |
| `end` | last, always | `{"crossings":"2","kind":"end","outcome":"verdict","records":"10","verdict":"pass"}` |

and in the other direction the request, of which `stop` is the one that may follow another:

```json
{"protocol":"sce-test-run.v1","request":"describe","world":["job-retry","job-timeout"]}
{"parameters":{"access_key":"000102030405060708090A0B0C0D0E0F","device_address":"bench-3"},"protocol":"sce-test-run.v1","request":"check","test_cases":["answers_in_time","retries_once"],"world":["retry"]}
{"parameters":{"elapsed_limit":"500"},"protocol":"sce-test-run.v1","request":"run","test_case":"completes_in_time","world":["job-retry","job-timeout"]}
{"request":"stop"}
```

One module parameter and one test case of a `suite` frame:

```json
{"description":"Where the device under test is reached, as the adapter reads an address.","name":"device_address","secret":false,"type":{"base":"string","bound":"64"}}
{"default":"500","description":"The longest an answer may take, in milliseconds.","name":"answer_limit_ms","secret":false,"type":{"base":"uint32"}}
{"description":"The device answers a request within the limit while it stays in the mode it is expected in.","guard_us":"10000000","module_parameters":["answer_limit_ms","expected_mode"],"name":"answers_in_time","selected":true,"test_bed_values":["access_key","device_address"]}
```

A parameter is described once and a test case names those it reads, in two lists: `module_parameters`, what its
components read, and `test_bed_values`, what its configuration hands the adapter (D12). A screen can so keep an
address from one run to the next and ask for a limit each time. The `description` of a test case is what ISO/IEC 9646
calls its test purpose, one sentence on what it is to show. `guard_us` tells the manager how long a case may last by
its own clock.

`hello` carries three names for three questions. `suite`.`version` is what the author wrote, for a person. A suite
whose document gives none has no such member: it is absent and never an empty text (the exchange
`describes_the_suite`), and a manager says that there is none. `suite`.`source_hash` is the digest of the documents
the unit was generated from, the one its files' headers state (ADR 0094): two suites of one version and two contents
are told apart by it. `generator` is SCE's version as every surface states it, the digest of the producer's sources,
here of the runtime that writes the frames, with `backend` to say which runtime that is; a release number is not
given, since it identifies nothing before 1.0 (`SCE_WIRE_CONTRACTS.md`, policy 2). What a document leaves out of a
description is absent in the same way.

*Not chosen.* **A sequence number on each frame**: a pipe keeps the order and loses nothing, so a number would detect
what cannot happen. What can happen is a cut, a foreign line and a frame that found no room, and the counts of `end`
and `lost` (D9) say each. **JSON-RPC**: identifiers and replies for a conversation this is not. **The Test Anything
Protocol, or an XML report**: verdicts of two or three values, no place for the profile's five, for records or for a
failure of the test system, and the second is a file written after the fact.

### D4. The values are JSON on the standard input, and every one that does not fit is refused at once

A value has the canonical form the test log and the trace give its type (`docs/SCE_TEST_PROFILE.md` §12.5): the third
use of one form, not a second form. An integer is the text of its digits, a truth value `true` or `false`, a value of
an enum the name of its variant, a text a text, a byte string its octets in upper-case hex. The command line of §4
keeps its literals, since a command line has only text; a literal is read to the same value and judged by the same
function.

The generated reader judges the whole value: its form, its range, its bound, its variant. Nothing is left to the
component that reads it. A `check` is this judgement and nothing else, over as many test cases as the manager is about
to run, so a campaign is judged before its first case; a `run` makes the same judgement before it starts anything, by
the same function, so what a `check` accepts no `run` of it refuses.

Every refusal stands in one `end`:

```json
{"kind":"end","outcome":"refused","refusals":[{"detail":"a uint32 is at most 4294967295","name":"elapsed_limit","reason":"out-of-range","subject":"module-parameter"},{"detail":"a string[8] holds at most 8 bytes of UTF-8","name":"run_label","reason":"too-long","subject":"module-parameter"}]}
```

| `subject` | `reason` |
|---|---|
| `request` | `unknown` (a member the kind of request does not have), `missing`, `wrong-form` |
| `feature` | `unknown`, `requirement-missing` (the world is not closed under what the feature requires, ADR 0057) |
| `test-case` | `unknown`, `not-selected` |
| `module-parameter` | `unknown`, `missing` (a named test case reads it and it has no default), `wrong-form`, `out-of-range`, `too-long`, `no-such-variant` |

A request whose own form is wrong is refused with everything that is wrong with its form, and its content is not
judged. Otherwise the refusals stand in one order: features, test cases, module parameters, each in the suite's order,
and after them what the suite does not declare, by name. `reason` is what a program reads; `detail` is for a person,
says what the type takes, and never repeats the value it refuses. A value given for a declared parameter that the test
case does not read is judged and is no mistake, so a manager can send one set of values to every case.

**No value travels on a command line or in the environment.** On Linux a process's arguments are readable by every
user of the machine unless it is configured otherwise, on every system they are what process listings, shell histories
and audit logs keep, and the environment is inherited by every process the adapter starts. The standard input is a
pipe between two processes. The rule holds for every value and not for secrets alone, since the one who forgets to
mark a value as a secret is not the one who is harmed. A parameter marked `secret` (D12) is one the manager neither
shows nor keeps in the clear; it has no default, since a default stands in the documents. The mark is a promise about
the value on its way in. What a test case sends is in its log and its trace, whether or not it was computed from a
secret, and a log that left it out would not be the log.

*Not chosen.* **Literals as on the command line**: a second form to quote and to parse, where the reader of the first
exists. **A file of values the manager names**: a secret left on a disk by whichever process dies first. **Stopping at
the first refusal**: the person fills in a form as often as it has mistakes.

### D5. A stop is a line, and the end of the input is one too

During a `run` the program reads its standard input beside the run. Either of these raises the run's stop
(`docs/SCE_TEST_PROFILE.md` §12.4):

- the line `{"request":"stop"}`: the manager asks for it;
- the end of the input: the manager closed its end, or is gone. When a process dies, however it dies, the system
  closes its pipes, on every platform, so a run never outlives its manager by more than it takes to look for the stop.

The `end` frame says which (`by`: `request` or `end-of-input`). Both exist because they say two things: one is an
order, the other the loss of the one who gives them; and some transports carry the bytes of a stream but not the
closing of one direction of it. Two consequences for a manager: it keeps its end open until it has read `end`, since
writing the request and closing at once, as a shell's `echo … |` does, stops the run; and it lets no other process it
starts inherit that end, or its death goes unseen. A `describe` and a `check` run nothing, so nothing of them is
stopped, and they may be asked from a shell so.

A line that is no `stop` cannot be obeyed and is not passed over: it ends the run as a failure (`request-broken`, D6).

The program wakes its adapter. `Stop` wakes no one today and leaves that to the caller, which here is a main that
knows nothing of the adapter. So `Stop` gains `on_stop`, and an adapter that waits on something of its own says there
how it is woken (D6).

**The grace and the kill are the manager's.** The run looks for a stop where §12.4 says, so an adapter that does not
come back holds the run. The program sets no limit on itself, because it does not know what the wait is worth. The
manager waits as long as it chooses after a `stop`, and as long as it chooses for the process to go after an `end`,
and then kills the process with everything it started (D13); what it concludes is in D7. It is the same for a case
with no guard on a real clock against a system that never answers: it runs until someone stops it.

*Not chosen.* **A signal**: Windows has none, and its console events reach only what shares the sender's console; the
first process of a container gets no default action for one it does not handle; the client that stands between a
manager and a container may keep it for itself; and a program that dies of one has said nothing, which is a failure
and not a stop. A manager may still send one: it is then a kill. **The end of the input alone**: a stop could then not
be told from a manager that died, and a transport that cannot close half a stream could not ask for one. **The line
alone**: a manager that dies leaves its runs going for good. **A heartbeat**: the pipe already says it, with no period
to choose.

### D6. A run ends in one of three ways, and a failure of the test system is a class a program reads

| `outcome` | Says | Its members |
|---|---|---|
| `verdict` | the test case ended (P14) | `verdict`; for `error` its `error`, a `cause` (`dynamic-error`, `guard`, `never-ends`) and a `detail` |
| `failed` | the test system failed, and the test case has no verdict | `failure`: its `class`, the `system_port` where it is of one, and a `detail` in the words of whoever states it; `at`; `unsent`; `lost` |
| `stopped` | the run was ended from outside, and the test case has no verdict | `by`; `at`; `lost` |

```json
{"crossings":"2","kind":"end","outcome":"verdict","records":"10","verdict":"fail"}
{"crossings":"1","error":{"cause":"guard","detail":"the test case did not end within 100 microseconds"},"kind":"end","outcome":"verdict","records":"6","verdict":"error"}
{"crossings":"0","failure":{"class":"test-link-unavailable","detail":"the local address is in use","system_port":"sut"},"kind":"end","lost":"0","outcome":"failed","records":"0","unsent":"0"}
{"at":"500000","crossings":"1","failure":{"class":"adapter-failed","detail":"the network interface of the link went down","system_port":"sut"},"kind":"end","lost":"0","outcome":"failed","records":"8","unsent":"2"}
```

Each has `records` and `crossings`, the counts of the frames above it, and `failed` counts its `unsent` frames as well
(D8). `at` is `NOW` where the run stood and is absent where the test case never started. A `describe` ends
`described`, a `check` `accepted`, and any request `refused` (D4).

**The line between the verdict `error` and a failure** is where the cause lies. `error` says that the test case cannot
be carried out as its documents say: a division by zero, a message to a component that is gone, a value its codec does
not write, a guard that ran out, a case that waits for nothing. On any sound test bed the same inputs end the same way,
so it is a statement about the test case, and a verdict. A failure of the test system says that this test bed could
not carry it out now. It says nothing of the test case nor of the system under test, so it is no verdict, and the way
to answer it is to mend the bed and run again. Both are kept from ever being a pass by being neither of them `pass`,
and they are told apart by the `outcome`, with no list of causes to consult.

The classes are closed. What a class cannot say, its `detail` does, in the words of the one who states it.

| `class` | Stated by | It says |
|---|---|---|
| `upper-tester-unreachable` | the adapter | the upper tester did not answer, so the case cannot start |
| `upper-tester-lost` | the adapter | the connection to the upper tester broke before the test case ended |
| `test-link-unavailable` | the adapter | a link to the system under test cannot be opened, and the test bed is why: the address is in use, there is no such interface, no route or no permission; or, before the test case has started, the connection is refused |
| `recorder-failed` | the adapter | the part of the test bed that records the octets failed, while it recorded or as it closed |
| `observation-incomplete` | the adapter | some of what it was to observe is lost: a buffer of the system or its own was full. What the run did not see may have happened, so the absence of a message can no longer be judged |
| `adapter-failed` | the adapter | any other failure of the adapter, among them a message that asks it for something it does not know |
| `adapter-missing` | the runtime | the program has no adapter for the test case |
| `trace-unfit` | the runtime | the trace to replay is not one of the test case: another suite's, another case's, or with an input that does not fit it (`docs/SCE_TTCN3_LANE.md` §10.2) |
| `frames-not-taken` | the runtime | the manager did not read, and the bound was reached (D9) |
| `request-broken` | the runtime | a line that is no `stop` arrived during the run |
| `program-fault` | the runtime | a fault of the program itself that its main caught: a panic, an exception nothing took |

"Upper tester" and "lower tester" are the words of ISO/IEC 9646 for the two sides of any protocol's test bed. No class
names what the link carries.

**What the system under test does to a link is its behaviour; what the test bed cannot do is a failure.** While the
test case runs, whatever the peer or its host answers on a link is behaviour of the system under test: a close, a
reset, a refusal, or nothing at all. It reaches the test case as the message the suite declares for it on the port;
where the suite declares none, as silence, which the timers of the test case judge. What the test bed itself cannot do
is a failure of the test system: its address is taken, it has no route or no permission, its interface is gone. An
adapter asks who said no, its own side or the other. So:

- **A send to a link the system under test has closed is no failure.** The adapter has taken the message, so `send`
  answers without a failure and the `crossing` stands, which says no more than that (D8). That it did not go out, the
  recording knows. The run goes on to the verdict the system under test has earned; a failure here would put down to
  the test bed what the system under test did.
- **A peer that does not read is no failure.** The adapter keeps what it was handed until the link takes it or the run
  is over.
- **A link that is opened in the middle of a run and refused by the peer is no failure.** The test case has had the
  system under test listen, and it does not. An address of the test bed's own that is taken at that moment is one.
- **A link that is refused before the test case has started is one**, `test-link-unavailable`: there is no test case
  yet that could judge it, and nothing to be tested.
- **What the connection to the upper tester does is one**, whoever ends it. The upper tester is a part of the test
  system, also where it runs beside the system under test.

**The system adapter, whole.** This is what the author of an adapter writes in Rust; each other runtime has the same
calls in the way of its language.

```rust
/// Makes the adapter of one test case. The `main` of a suite is given one.
pub type AdapterFactory =
    dyn Fn(&TestBed) -> Result<Box<dyn SystemAdapter>, TestSystemFailure>;

/// What an adapter is made for.
pub struct TestBed {
    pub test_case: String,
    /// The system ports the test case maps, in the order of its configuration.
    pub ports: Vec<TestBedPort>,
    /// The stop of the run. An adapter that waits keeps a clone.
    pub stop: Stop,
}

pub struct TestBedPort {
    pub system_port: String,
    /// The port of the component that is mapped to it.
    pub component_port: Endpoint,
    /// The message types an input on it may have: the `in` list of its type.
    pub inputs: Vec<PortMessage>,
    /// The message types the test case may send on it: the `out` list.
    pub outputs: Vec<PortMessage>,
    /// What its `<sce:map>` hands over with it, by the names the type of the
    /// system port declares (D12): values of module parameters, and values the
    /// document fixes.
    pub values: ModuleParameters,
}

pub struct PortMessage {
    /// The name of the type, as a `Crossing`, the test log and a trace give it.
    pub type_name: String,
    /// Whether it crosses as octets, as a message of a codec type does, or as
    /// a value.
    pub as_octets: bool,
}

pub trait SystemAdapter: Send {
    fn start(&mut self) -> Result<Clock, TestSystemFailure>;

    fn send(
        &mut self,
        system_port: &str,
        crossing: &Crossing,
        now: Instant,
    ) -> Result<(), TestSystemFailure>;

    fn next_input(
        &mut self,
        until: Option<Instant>,
    ) -> Result<Option<Instant>, TestSystemFailure>;

    fn take_inputs_due(
        &mut self,
        now: Instant,
    ) -> Result<Vec<(String, Crossing)>, TestSystemFailure>;

    fn close(self: Box<Self>) -> Result<(), TestSystemFailure>;
}

/// What moves NOW (D10).
pub enum Clock {
    /// The run itself, which goes to the next instant at which something can
    /// happen.
    Virtual,
    /// The monotonic clock of the machine, at its own pace. `utc_us` is the UTC
    /// at which NOW was 0, in microseconds since 1970-01-01T00:00:00Z.
    Real { utc_us: u64 },
}

/// The clock an adapter of a real link keeps, so that none writes it again.
pub struct RealClock { /* the reading that is NOW = 0, and utc_us */ }

impl RealClock {
    /// Reads the monotonic clock, whose reading is NOW = 0, and directly after
    /// it the wall clock.
    pub fn start() -> RealClock;
    /// The same clock from two readings its owner has already taken: of the
    /// monotonic clock, which is NOW = 0, and the UTC of that moment.
    pub fn from_readings(zero: std::time::Instant, utc_us: u64) -> RealClock;
    /// What the adapter's `start` answers.
    pub fn clock(&self) -> Clock;
    /// NOW: the instant of an input that has just arrived.
    pub fn now(&self) -> Instant;
    /// How long a wait for `at` still is; nothing where it has come.
    pub fn left_until(&self, at: Instant) -> std::time::Duration;
}

pub struct TestSystemFailure {
    pub class: AdapterFailure,
    pub system_port: Option<String>,
    /// Words for a person, never empty.
    pub detail: String,
}

/// The classes an adapter states. The other five are the runtime's own.
pub enum AdapterFailure {
    UpperTesterUnreachable,
    UpperTesterLost,
    TestLinkUnavailable,
    RecorderFailed,
    ObservationIncomplete,
    AdapterFailed,
}

impl Stop {
    /// Calls `wake` once: on the thread that raises the stop, after it is
    /// raised, or here where it is raised already. Dropped, the handle takes
    /// the call back, and what `wake` holds is dropped with it; a call that is
    /// being made on another thread is waited for. So a handle dropped under a
    /// lock that `wake` takes hangs: drop it with the lock free. Dropped
    /// within the call itself, it waits for nothing.
    pub fn on_stop(&self, wake: impl FnOnce() + Send + 'static) -> StopCallback;
}

#[must_use = "the call is taken back when the handle is dropped"]
pub struct StopCallback { /* the stop, and the place of the call in it */ }
```

| Call | When | What it does and answers | What a failure of it does |
|---|---|---|---|
| the factory | once for a `run` that replays no trace, when every value is judged and before the test case starts | opens the links that can be open by then, reaches the upper tester, starts what it needs, and answers the adapter. It may wait | the test case never started: the `end` has no `started` before it and no `at`. There is no adapter to close, so the factory itself ends what it had opened and started |
| `start` | once, directly before the first round | starts the clock: `NOW` is 0 there. Only then does it let what arrives be read, since each arrival is stamped by the clock. It answers what moves the clock. It may wait before it starts the clock, and not after | the same; the adapter is closed |
| `send` | in a macrostep, for each message sent on a mapped port, directly after its `message-sent` | takes the message, which is then the adapter's to deliver, and answers without waiting for the peer | the message is `unsent` (D8), and so is each one sent after it, which the adapter is not handed; the run ends at the next boundary of a round |
| `next_input` | when no branch can fire at `NOW` | says when the next input is. `until` is the instant of the next timer or of the guard, none where neither runs. **On a real clock it waits** until an input arrives, `until` has come or the stop is raised, and answers the instant the input arrived at, or none. That instant may be before `NOW`. On a virtual clock it waits for nothing and answers the instant of its next input whatever `until` is, or none where no more will come | the run ends there |
| `take_inputs_due` | at the start of each round | answers every input that arrived at or before `now`, in the order of arrival, each with its system port. It does not wait: on a real clock `now` has come | the run ends there |
| `close` | once for every adapter that was made, however its run ended, before `end` is written | closes the links, ends the processes it started (D13), completes its recording. It may wait | it outranks a verdict and a stop. Where the run had failed already, the first failure stands and this one goes to the standard error |

What holds for all of them:

- The run makes its calls on one thread, one after another. An adapter that receives on a thread of its own keeps what
  arrives in a queue, each with the instant its clock gave at the arrival; a `RealClock` can be copied, so that thread
  holds one.
- `Crossing`, `Instant` and `ModuleParameters` are the runtime's as they are today: a message of an event schema
  crosses as its value and one of a codec type as its octets, an `Instant` is microseconds of `NOW`, and a value is
  read by the parameter's name.
- A link may be opened in the middle of a run. A tester that connects can do so only once the test case has had the
  system under test listen. `send` does not wait for it: an adapter that would have to wait, for a link to open or for
  a peer to read, has a thread that writes. Where the test bed is why the link cannot be opened,
  `test-link-unavailable` is the answer to the next call, and a `crossing` may already stand for a message that never
  left (D8).
- What had arrived before the clock started has no instant. On a stream it is handed over as an input at 0, since a
  stream that loses its beginning can no longer be divided into messages. A datagram is not of this test case and is
  dropped. A recorder keeps it, where there is one, and nothing the adapter was to observe is lost by it.
- An input is taken at the instant it arrived at, or at `NOW` where that is later. An adapter that has answered none,
  since `until` had come, may read directly after it an input that arrived just before; its next answer is then an
  instant that has passed, and `NOW` does not go back. Its `message-detected` and its `crossing` have the `at` of the
  round that takes it.
- What the adapter sent itself is no input. A multicast group is heard on the machine that sends to it too, and an
  adapter leaves out what comes from its own sockets.
- The address of a peer has no place of its own, where TRI has a `SUTaddress` beside each message (-5, 5.5.3.1,
  5.5.3.4). Where one port has several peers, the address is a part of the message's type, which a template can then
  match, or each peer has a port.
- A failure that arises between two calls is the answer to the next one. The run asks at every round and waits in one
  place alone, so TRI's `triSAErrorReq` needs no second way in; a wait is ended by a failure as it is by an input. An
  adapter that holds inputs and a failure hands over the inputs first.
- Whenever the adapter has answered, but for a `send` and for `close`, the run looks for the stop before it looks at
  the answer. An adapter that is woken by a stop may answer anything, at once.
- An adapter may register a call with the stop for each wait it goes into, however short, and drops the handle when
  the wait is over. The handle is what `std::stop_callback` is in C++, and as there two things follow from a drop that
  waits for a call another thread is making: one under a lock the call takes hangs, and one within the call itself
  does not wait. A call that could not be taken back would keep the socket it holds, and the port with it, for as long
  as anyone holds the stop.
- After a failure the only call left is `close`.
- A panic is no answer. It ends the run as `program-fault`, and the adapter is dropped and not closed.

They stand where TRI has `triExecuteTestCase` and `triMapParam` (the factory and `start`), `triSend`, `triEnqueueMsg`
(the two calls for inputs, which the run asks for and is not sent) and `triEndTestCase` (`close`) (-5, 5.5.2.1,
5.5.2.3, 5.5.3.1, 5.5.3.4, 5.5.2.6).

**Which end a run has when it could have two.** The first cause stands, and the run looks in one order. A failure of a
send, or a frame that found no room, is kept until the next boundary of a round. There the run asks first for such a
failure, then whether the test case ended, then for a stop: a test case that ended with a message its adapter could
not send did not have the exchange its verdict is about, so the failure outranks the verdict. When the adapter has
answered, the run asks for the stop before it looks at the answer, a failure included. Last, once the run is over, the
adapter is closed, and a failure of its close outranks a verdict as well: a recorder that lost the capture as it
closed has failed. It outranks a stop too, since the manager knows that it asked for the stop and does not know that
the bed is broken.

**What the log holds.** A failed run is what a stopped run is (§12.4): the records written so far and the `NOW` it
stands at. It is no test log, which states a verdict. Its last record is `test-case-ended` only where the failure came
as the adapter closed, and that record says the verdict the test case had reached.

**What is left of a verdict that a failure outranks** is that record, and nothing else: `end` does not repeat it (the
exchange `loses_its_recorder`). A manager may show it, as what the test case had come to before the test system
failed. It does not count it, puts no test log together from the stream (D8) and does not take the run for done: what
the verdict was drawn from may be the very thing the close lost.

*Not chosen.* **The verdict `error` with a classified cause**, which the consumers would accept and TCI does: a
verdict is a statement about the test case, and every reader that counts verdicts would go on counting the bed's
failures among them; the class would have to be read to undo what the verdict said. The machine-readable cause it asks
for is kept on `error` itself, for what is the case's own. **A sixth verdict** (`user-error`, as -6 has): the
arithmetic of P14 would have to rank it, and a failure is not greater or less than `fail`. **A free text alone**, as
`tciError` and `triSAErrorReq` carry: no program can tell a taken address from a lost upper tester. **A class the
adapter invents**: a manager would meet strings it has no answer for; `adapter-failed` with its words is the honest
form of that, and a class met often enough is added with the next version. **A failure that lets the run go on**: the
consumers have no case worth finishing without its recording, and a run whose observation has a hole can only end in a
verdict nobody may believe. **An adapter that is asked again and again in short steps** instead of being told `until`:
each step is a round in which nothing happens, and the length of a step is a guess between load and lateness. **A
`send` that fails wherever its message did not go out**: simpler for an adapter to say, and a system under test that
closes its link in the wrong place would never be judged for it. **A call of the stop that stays registered**, with
the advice to hold only weak handles in it: whoever forgets it finds the port taken in the next test case.

### D7. The rule of the reader

**A manager concludes what the `end` frame says when, and only when, the stream is whole and the process then ended by
itself with status 0. Everything else is a failure of the test system.** A process that could not be started is
`not-started`. For any other the manager asks in this order and takes the first row that holds:

| The stream | The process ended by itself with 0 | with another status, or by a signal | the manager killed it |
|---|---|---|---|
| the first line is not a `hello`, or there is no line | `no-hello` | `no-hello` | `no-hello` |
| `hello` names no protocol the manager speaks | `other-protocol` | `other-protocol` | `other-protocol` |
| a line is no frame of the agreed version; a frame stands where none of its kind may; a line follows `end`; the counts of `end` are not those of the stream | `stream-broken` | `stream-broken` | `stream-broken` |
| no `end` frame. A last line with no line feed is no frame | `no-end-frame` | `no-end-frame` | `no-end-frame` |
| a whole stream | **what `end` says** | `exit-disagrees` | `exit-disagrees` |

Each name in the table, and `not-started`, is a failure of the test system that only a reader can state; none of them
is in the frame schema, because no program can say of itself that it was cut off. Of the 15 places one can hold a
verdict, and that verdict is a `pass` only where `end` says `verdict` and `pass`. A case that asked for a stop and was
killed after the grace is `no-end-frame` too: no one said where it stood, so it is not `stopped`. A count `end` does
not state is of a kind its stream has none of, so an `unsent` under a verdict breaks the stream. What the manager ends
of the program's group once the program has gone (D13) is no kill of this table.

A frame stands where its kind may:

- a `describe`: `hello`, `suite`, `end` (`described`);
- a `check`: `hello`, `end` (`accepted`);
- a `run`: `hello`, `started`, any number of `record`, `crossing` and `unsent`, `end` (`verdict`, `failed`,
  `stopped`), an `unsent` only before `failed`;
- a `run` that never started: `hello`, `end` (`failed` or `stopped`, with no `at`);
- any request: `hello`, `end` (`refused`); and `failed` for a `describe` or a `check` whose program met a fault.

**Why the exit status alone is no verdict.** It is one small number shared by everyone who can end a process: the
shell that did not find it, the runtime that aborted it, the system that killed it, a sanitizer that found a leak at
its end. A program that is no suite ends with 0 as well. **Why the end of the stream alone is none**: the system
closes the output of a process that was killed as it closes that of one that finished. A `record` that says
`test-case-ended` with `pass` is not one either: the adapter was not closed yet, and D6 lets its close fail.

**Why both, where `end` has said it.** After `end` the program has one thing left to do, which is to end with status
0. A program that cannot do that met something no frame could tell, a heap found corrupt as it was torn down perhaps,
and the run before it is no longer above doubt. Two witnesses that disagree are not evidence. The manager shows the
person what `end` said beside what it concluded.

The statuses: 0, an `end` frame was written whole, whatever it says; 2, there was no exchange, because the command
line or the first line of the input was not one of this protocol, or the program serves no manager on this system
(D11). Any other status says nothing. **Status 0 is
therefore not a pass**, and a script that runs a suite reads the `end` frame.

*Not chosen.* **A status for each verdict**, as test harnesses for shells have: it is the misreading above made into
an interface, and the numbers it would take are ones that shells, runtimes and the system already use for their own
ends. **Letting `end` stand alone**, so that a failing exit after it does not matter: simpler by a column, and it
would call a run whose memory was corrupt a pass. **A checksum of the stream in `end`**: it guards against a pipe that
alters bytes, which pipes do not do.

### D8. The records and the crossings are given one at a time, and the log and the trace are put together from them

A `record` holds one record of `sce-test-log.v1`, unchanged. Where that is the `message-detected` of octets no codec
reads (ADR 0102, amendment of 2026-12-26), which holds the `octets` whole, the frame says beside it why, in `detail`,
and no other frame of a `record` has one. It is no member of the record: the log is compared byte for byte with that of
a run whose codec words its refusals in another way. A `crossing` holds one message of `sce-test-trace.v1`, unchanged,
with its `direction`: an input as the run takes it, an output once the adapter has taken it. The frames stand in the
order the run made them. The crossing of a sent message stands directly after its `message-sent`, and the crossings of
the inputs one call returned stand before the `message-detected` of the first of them. The manager puts the two
documents together:

- **the trace**: `schema` `sce-test-trace.v1`, the `suite`.`name` of `hello`, the `test_case` of `started`, `inputs`
  the crossings whose direction is `input` and `outputs` those whose direction is `output`, each in their order;
- **the test log**, only where the end is a verdict: `schema` `sce-test-log.v1`, the same two names, the `verdict` of
  `end` and `records` the records in their order.

**A message the adapter did not take has not crossed.** An output crosses when the adapter's `send` has answered
without a failure, and its `crossing` is written then. Where the answer is a failure an `unsent` stands in its place,
with the message as it would have crossed. The messages the test case sends after it, until the run ends at the next
boundary of a round, are `unsent` as well, and no adapter is handed them: a system under test that got the second and
not the first would have seen an exchange no test case describes. The records are as they were, since a `message-sent`
says what the test case did (P6), and it did send. So a reader tells the cases apart by the frame directly after a
`message-sent`:

- a `crossing`: the adapter took the message;
- an `unsent`: it did not (the exchange `cannot_send_in_the_middle_of_a_run`);
- neither: the message went to another component; or its codec or its port refused it, and the run ends with the
  verdict `error`; or it is the last line of a stream that was cut, and nothing is known of it.

The trace holds the crossings alone, so nothing the adapter did not take, and it still replays to the same point. A
replay is driven by the inputs of a trace; its outputs are not delivered (§12.4), and the test case makes its messages
again from its documents. The player takes every message, so the replay writes the records of the failed run up to its
end and goes on from there. Nothing compares the outputs of such a trace with another's: the check of ADR 0102 section
2.5 is of two runs whose logs agree, and a failed run has none.

A crossing says that the adapter took a message and not that the system under test got it. A message may never leave
after its `crossing` was written: the system under test had closed the link, or refused the one that was to be opened
for it, and the run goes on (D6); or the test bed itself could not send it, which is then the answer to the adapter's
next call. And an `unsent` does not say that no octet left, since a send may fail half way. What was on the wire, the
recording of the wire says.

**The frames and such a recording are paired by their order.** On each system port the crossings and the unsent
messages stand in the order of the sends the adapter was handed and of the inputs it handed over, so a recorder that
counts both on each port names the frame each belongs to. Of the unsent messages of a stream the adapter was handed
the first alone, and a reader who pairs the two passes over the rest. No frame holds what a link adds to a message or
how it divides one: an octet of the wire that is no part of the message is the recording's.

A run that was stopped or failed has a trace too, of what crossed until then, and so has a run whose process died, up
to the last whole line. Replayed, each is the same run as far as that one went; what follows is the replay's own.

Neither side holds the whole of a run in memory, and no line is longer than one message. A message the test case sends
stands in two frames, its record and its crossing, and one it receives in three, its crossing and the records of its
detection and of its receipt. That is the price of being able to replay any run, and it is paid always, since the run
whose trace is wanted is the one nobody expected to go wrong.

A `run` may be given a trace to `replay` in place of an adapter. It stands in the request, whole, for the same
reasons.

*Not chosen.* **A file the manager names**: the two processes may not see the same files, in a container or on another
machine; a path is spelled in two ways on two systems; the file is a second channel that can fail when the first did
not, with its own rule for half of it; and written at the end it is missing exactly when the process died, which is
the run one most wants to replay. **One `trace` frame before `end`**: a line as long as the run, held whole in the
program until then, and lost with it. **A switch to leave the crossings out**: a second shape of every run, for a
saving a suite makes better by the types of its ports (D9). **A crossing written before the adapter has the message**,
as the recorder does today: the trace of a send that failed would say it crossed. **A crossing with a mark that it
failed**: every reader that forgets the mark puts it into the trace. **No word of a message that was not taken**: a
reader would need the suite's configuration to see that a crossing is missing.

### D9. A run on a real clock never waits for the reader; past a bound it ends and says what it lost

The run hands each record, each crossing and each unsent message to a buffer, and a thread of its own writes the
buffer to the output. The most the buffer holds is `buffer_bytes` of the request, 16 MiB where it is not given. How
long that lasts is a matter of the size of a message. One that is received makes three frames (D8), and octets are
written in hex, two characters to an octet:

| Messages received | In the stream, for each second | 16 MiB last, with nothing read |
|---|---|---|
| 300 a second, their frames some 300 bytes each | 0.27 MB | 62 seconds |
| 10 a second of 330 KB | 20 MB | 0.8 seconds |
| 15 a second of 1.6 MB, 9.6 MB of stream each | 144 MB | 0.1 seconds |

The rates and the sizes are of live links as the consumers measured them; the rest is arithmetic. A manager whose own
thread reads pauses for less than a second, as they estimate it. So the default is ample for small messages, and for
large ones no bound is ample for long.

**A port that only watches large messages is given a type that carries what the verdict reads**: a key, a length, an
instant, a digest, and not the body. The adapter takes these from the message, the run decides by them, and the octets
are where the test bed records the link. The log and the trace are then as large as the question the test case asks.
That is a decision of the suite, which its documents show, and not one of the protocol: a frame that left out a part
of a message by its size would hold another message.

What happens at the bound depends on what a delay does to the run (D10):

- **On a real clock the run does not wait.** Waiting would move the instants at which it looks at its timers and
  inputs, and so the verdict, by how fast a screen draws. The frame that finds no room is not written, nor is any
  after it, so that what was given is the beginning of the run with no gap in it. The run ends at the next boundary of
  a round as a failure, `frames-not-taken`, and `lost` says how many frames it had made that were not written.
- **On a virtual clock the run waits for room.** `NOW` stands still while it does, so nothing of the run is changed by
  it, and a replay on a fast machine does not fail because the reader is a person's terminal. A stop, or the loss of
  the reader, ends the wait.

A frame longer than the whole bound never finds room, on either clock, and ends the run so.

`started` is the first frame that thread is handed, once the clock has started, since it says the instant that is
`NOW` = 0 (D10). The run does not wait until it is written, and it is not counted in the bound: there is one of it,
and nothing stands before it. `hello` was written before the adapter was made. `end` is written when the run is over:
the adapter is closed, the buffer is written out, and then `end` is written, each step waited for. **A manager that
does not read thus delays the end of the process and not the test bed**, which is free by then, and gets everything
the buffer holds once it reads again. If it never reads, nothing can bring the frame to it. The process waits until
the manager reads, kills it, or dies, when the write fails and the process ends with no `end` and a status that is not
0.

*Not chosen.* **Dropping the oldest, or some, and counting them**: a log with a hole is no log, and the hole is found
by whoever reads the line after it. **Making the run wait on a real clock**: the manager would be part of what is
measured. **No bound**: the failure is then the machine's memory, at a moment of its choosing and with no frame. **A
limit on how long the process waits at its end**: a guess about a manager, and one that would turn a run that is known
into one that is not.

### D10. The clock is stated once, and an arrival says nothing of an instant

`started` says `clock`: `real` where `NOW` follows the machine's clock, `virtual` where the run moves it itself
(`docs/SCE_TEST_PROFILE.md` §3.3). The adapter says which as it starts the clock, in its `start` (D6), since only it
knows whether it waits: a trace player is `virtual`, and an adapter of a real link `real`. It has no default, because
an adapter that forgot to say would be given the wrong rule of D9. There is no third: a clock of a host's own that
goes at another pace than the machine's is not offered, since an adapter waits by the machine's clock, and its wait
for `until` would not end at `until`.

Every instant in a frame is `NOW` of the run, in microseconds since the test case started, as in the log. From it a
manager may conclude how far apart two events of one run were, as the run saw them. It may conclude nothing from when
a frame arrived: a frame says what the run did, and the pipe, the buffer and the manager's own work stand between. On
a virtual clock not even that a long run took long.

**On a real clock `started` holds one anchor**, `utc_us`: the UTC at which `NOW` was 0, in microseconds since
1970-01-01T00:00:00Z as POSIX time counts them. That is the unit of `at`, so a manager lays an event of the run beside
a packet capture taken at the same time by adding two numbers. Whoever owns the run's clock reads it, and that is the
adapter: it reads the monotonic clock that `NOW` counts from and directly after it the wall clock, which `RealClock`
does for every adapter that keeps one. A host that runs several test cases in its own process by one clock (ADR 0242)
gives `RealClock` its reading of the moment that is 0 and the UTC of the same moment. The anchor does not promise:

- that the sum stays the UTC. `NOW` follows the monotonic clock, so a wall clock that is set or corrected during the
  run parts from it, and nothing in the stream says so;
- that it agrees with a capture taken on another machine, whose wall clock is that machine's;
- more than two readings one after the other can: what passes between them is its error;
- when the octets were on the wire. An `at` is when the run took a message or handed it over, after the link did the
  one and before it did the other. What had arrived on a stream before the clock started has the `at` 0, and the
  capture shows it earlier.

On a virtual clock there is no such instant, and the member is absent, which the schema holds. A manager that wants a
date for such a run takes its own.

*Not chosen.* **A wall-clock time in each frame**: a second time beside `at`, which steps when the machine's clock is
set, invites the comparison that is wrong, and makes two runs of one trace differ in every line. **The arrival of
`started` as the anchor**: the pipe and the buffer stand before it. **The anchor as a date and a time of day**: a text
to be taken apart before anything can be added to it.

### D11. The standard output is the protocol's alone, and the standard error is for people

Anything may print: an adapter's library, a line of the engine's log, a test case's author looking for a fault. The
rule is not that nobody prints. **Before any code of the suite or of the adapter runs, the main takes the standard
output and the standard input for itself, on handles no process it starts inherits. It points the standard output of
the process at its standard error and gives it a standard input that is empty.** What is printed from then on reaches
a person and not the stream, and whatever reads the standard input finds its end and does not take a `stop` away from
the run. The Python runner of the lane does this today for its verdict lines, with its language's own stream. Where a
runtime can only move its language's own stream and not the descriptor beneath it, and for what a library prints
before a main begins, the reader's rule stands behind it: a stray line is no frame, and the run is a failure, not a
verdict (D7).

**A program that can move neither the descriptors nor its language's own streams serves no manager** (amendment of
2026-12-27). It refuses `--managed` before it reads or writes anything: no frame, `platform-unsupported` and why on the
standard error, for the person who set the manager up, and status 2. A manager reads an output with no `hello`, which
is `no-hello` (D7), a failure of the test system as every other is. No class of a failure and no reason of a refusal
says it, since each stands in a frame, and this program writes none.

On Rust that is a program on Windows, until its standard handles are moved there and a lane shows it. Pointing the
process's standard output elsewhere is not enough there: a C runtime keeps the handle it found as it was loaded, one
that was linked statically keeps its own, and a library prints through it into the stream. The handle itself has to be
closed once the protocol holds a duplicate of it. What shows that is step 3's test, run on Windows with an adapter whose
library has a C runtime of its own, and no lane runs a program of a Rust suite there.

A panic and the engine's log lines go to the standard error, as today. Its text is for people. No program reads it,
and nothing in it is needed to conclude anything: every reason that decides something is in a frame. A manager reads
the standard error or gives the program one that cannot fill, since a program that waits to write a diagnostic is a
run that waits.

*Not chosen.* **Asking everyone not to print**: held by nobody. **Leaving the streams where they are and the rest to
the reader's rule**: no verdict would be wrong, but a test bed whose library prints a line would fail every run, and a
child that reads the standard input would take the `stop`. **A third descriptor for the frames**: passed on
differently by every system, every language's way to start a process and every container.

### D12. What the documents of a suite say for it

A manager can only show what a document states, so the documents gain:

| Where | Form | Meaning |
|---|---|---|
| `test-suite`, the root | `sce:suite-version="1.4.0"`, optional | the author's version of the suite, a text; `hello` gives it |
| `test-case`, the root | `sce:description="…"`, optional | the test purpose, one sentence on what the test case is to show, for the person who picks it |
| `<sce:module-parameter>` | `description="…"`, optional | what the value is, for the person who gives it |
| | `value` becomes optional | a parameter with none has to be given one by whoever runs a test case that reads it |
| | `secret="true"`, optional | D4; refused beside a `value` |
| `test-port-type` | `<sce:map-parameter id="opens_the_link" type="bool"/>`, any number | a value the system adapter is handed with a system port of this type: a formal parameter of the `map param` of a TTCN-3 port type |
| `<sce:map-param>`, a child of `<sce:map>` | `name="link_address" module-parameter="device_address"` | the value of a module parameter of the suite, handed over with this port: an actual parameter of the `param` of a TTCN-3 `map` |
| | `name="opens_the_link" value="true"` | the same, a value the document fixes |

A document that has nothing to say in one of the texts leaves the attribute out: an empty `sce:suite-version` or
`description` is refused, so no reader is shown a blank for a word.

An address, a credential or an interface of the test bed is a module parameter like any other, with the name, the type
and the words the suite gives it, and SCE has no word for any of them. That is TTCN-3's own arrangement, where such
values are module parameters the test management supplies (-6, 6.1.1.1). The two lists of a test case in a `suite`
frame are read off the documents: what its components declare, and what its configuration's maps name. An adapter's
factory is given the values of the second list for the test case it is made for, each with its port, and no other.

**What a port is mapped with, its type declares.** An adapter is written for a system port of a type, so the type says
what the adapter is handed with it, each value with its name and its type, as it says which messages cross. An
`<sce:map>` then gives each of them, once, from one of two places:

```xml
<!-- the test-port-type of the system port -->
<sce:map-parameter id="link_address" type="string[64]"/>
<sce:map-parameter id="opens_the_link" type="bool"/>

<!-- the test-configuration -->
<sce:map component="peer" port="link" system-port="link">
  <sce:map-param name="link_address" module-parameter="device_address"/>
  <sce:map-param name="opens_the_link" value="true"/>
</sce:map>
```

This is where TTCN-3 has the two. A port type has at most one `map param` list of formal parameters (-1, 6.2.9), and
what a `map` gives conforms to the list of the type of its system port (-1, 21.1.1). A list that stood on the maps
alone could not be exported: two maps onto ports of one type may give different names, or one name two types, and the
type has one list. The export writes the declarations as that list and each `<sce:map>` with a `param` in the
assignment notation (-1, 5.4.2). Where the map is of a PTC the function that makes it is given the `system` clause the
operation then needs (-1, 21.1.1 g).

A map parameter and the module parameter it is given have two names in a suite that is exported. A port type is a scope
below the definitions of its module (-1, 5.2.0), the module parameters are among those, and an identifier stands once in
a branch of the scopes (-1, 5.2.2). The export refuses one name for both (`test-profile/export-name`), as it does for a
formal parameter of a template, and makes up no second one.

**What a document fixes is no module parameter.** Which side opens a link, or how long a message of it may be, belongs
to the test case: with another value it is another test. Written as a module parameter it would be a field somebody
could fill in wrong. Two test cases that differ in such a value have two configurations, as they would if they mapped
other ports.

The type of an `<sce:map-parameter>` is one a module parameter may have, and a `value` is a literal of it as the
default of a module parameter is (`docs/SCE_TEST_PROFILE.md` §11.8). The build refuses an `<sce:map>` that does not
give each parameter of its system port's type exactly once, one that gives a name the type does not declare, an
`<sce:map-param>` with both a `value` and a `module-parameter` or with neither, a literal that is none of its type,
and, in the suite, a module parameter it does not declare or declares of another type. No parameter has a default: a
map that leaves one out is a map that forgot it. The adapter reads both kinds from the one `values` of its port, since
what a TTCN-3 `map` hands over is one list too (`paramList` of `triMapParam`, -5, 5.5.2.3).

A `describe` does not list the fixed values. No manager can give one, so a request that names one is refused as it is
for any name the suite does not declare (`module-parameter`, `unknown`), and none decides anything by it. What it says
to a person, the `description` of the test case can say. A frame can still gain them within the version (D2), where a
name it once had could not be taken away.

*Not chosen.* **A kind of parameter apart for the test bed**, which a manager would have to tell from a module
parameter: two ways to give one thing, and a value that a component and the adapter both need would have to be given
twice. **A list of module parameters on the `<sce:map>`, and a child with a type for each fixed value**: what the
first form of this record had. It says nowhere what an adapter of a port may count on, it ties the adapter to the
names one suite gave its module parameters, and it has no `map param` a port type could be exported with. **Adapter
options in the request**, which the program would pass on unread: nobody could describe them, judge them or ask for
them. **A fixed value as an attribute of text**, one string for all of them: the adapter would find the mistake of a
document in the middle of a run, and each would have a grammar of its own. **Attributes SCE knows**, for the side that
opens a link among them: words of one kind of link, in a language that has none.

### D13. What an adapter starts ends with its run

An adapter may start processes of its own: a capture, a peer, an upper tester. One that outlives its run holds its
port, and the next test case fails with `test-link-unavailable` though nothing is wrong with it. Three rules, one for
each who can act:

- **The adapter's `close` ends what the adapter started** and waits until it is gone. What it cannot end is a failure
  of the close.
- **The manager starts the program as a group of its own and ends the whole group after every end**, not after a kill
  alone: a program that crashed has closed nothing. The group is a process group on a POSIX system and a job object on
  Windows. On a POSIX system the manager ends it when the program has ended and before it takes the program's status,
  since the number of a group is free for another once its last process is gone and its status taken. What it finds
  there changes nothing of what it concludes; it may tell the person, since a `close` has not done its work.
- **An adapter moves no process out of the group**: it starts none in a session, a group or a job of its own.

**A child inherits neither the protocol's output nor the standard input** (D11). With the first the stream would not
end when the program does, and the manager would wait for an end that nobody writes; with the second a child could
take the `stop`. The standard error it may keep, so a manager does not wait for the end of the standard error beyond
the end of the process.

When the program has ended the manager ends the group first and then reads the output to its end, so a child that
holds the output after all keeps nobody waiting: it learns of the end of the program from the system, and not from the
end of the output.

In a container the container is the group: the manager ends it after every run, and all that ran in it goes with it.

*Not chosen.* **The adapter's close alone**: none runs in a program that crashed or was killed. **The manager's group
alone**: a host that runs a suite in its own process (ADR 0242) has no group to end, and a child that is ended from
outside had no chance to finish what it was writing. **Ending the group after a kill only**: the crash is the case
that leaves a child behind. **The numbers of the processes in a frame**: a number may be another process's by the time
it is read, and a program that dies has not written the last one.

## What the profile says after this

**P13** (`docs/SCE_TEST_PROFILE.md` §5.2) says:

> `error` is greater than every other verdict, and only the runtime sets it (-1 §24.1). It says that the test case could
> not be carried out as its documents say, and it is a verdict on the test case. The runtime sets it for:
>
> - a dynamic error (-4 §8.6.2 d, §9.17.3), among them the send of a template whose `<sce:replace>` replaces octets past
>   the end of its parameter's value (-1 Annex C, `replace`; §11.4), and the codec failure of a value, one the test
>   case sends or one an input hands (docs/adr/0102, section 2.3; octets no codec reads are a message, §2.2);
> - the guard of §4.11;
> - a test case that can never end (as today);
> - a disagreement under ADR 0091 C3, which the lane records after the run.
>
> A failure of the test system is no reason for `error`. It ends the run without a verdict (§12.4).

"A codec or adapter failure" is gone from the list: the codec's is named where it belongs, and the adapter's is not a
verdict.

**§11.3** and **§11.6** say of the `<sce:map-parameter>` of a port type and of the `<sce:map-param>` of an `<sce:map>`
what D12 says. They change with step 2, which brings the forms.

**§12.4** says, in place of the sentence that ends a test case with `error` where a value is missing or no adapter is
given:

> A test case whose components or whose adapter read a module parameter the run has no value for is refused before any
> test case runs, with every other value that does not fit. A test case for which no adapter is given, or whose trace
> does not fit it, has no verdict: the test system failed before it started. The adapter starts the clock of the run
> as the test case starts, and says what moves it. In step 4 the run tells it the instant of the next timer expiry or
> of the guard, and an adapter on a real clock waits there, and nowhere else, until an input arrives or that instant
> has come. It may answer an instant before `NOW`, of an input read late; `NOW` stays where it is, and the input is
> taken, and recorded, at it.

and, after "A stop from outside":

> **A failure of the test system.** The system adapter answers each of its calls with what was asked or with a failure
> of the test system: a class of a closed list, the system port it is of where it is of one, and its own words
> (docs/adr/0247, D6). Its factory and its close may answer so too. A failure is outside the semantics of §2 to §5, as
> a stop is: it is no step of the test case and no dynamic error. The run ends at once where the adapter answered in
> steps 1 and 4, the stop being looked for first; and at the next boundary of a round, before the run asks whether the
> test case ended, where the adapter was handed a message. A message whose send failed has its `message-sent` and did
> not cross, and no message is handed to the adapter after it. A failed run is the lines and the records written so
> far, the `NOW` it stands at and the failure. It has no verdict and its records are no test log, where the failure
> came as the adapter closed as well, after the `test-case-ended`. What the system under test or its host does to a
> link, a close, a reset, a refusal or silence, is no failure: it reaches the test case as the input the suite
> declares for it, or as none, and a message sent to a link it has closed has crossed.

**§12.5** says of a runtime whose storage of records is bounded (C11) that a record past the bound ends the run as a
failure of the test system, where it ends it with `error` today. **ADR 0091 section 4** no longer says that `error`
"records a test-system fault". **ADR 0102 section 3** says that the recorder keeps an output once the adapter it wraps
has taken it, where it keeps it before today.

**`docs/SCE_TTCN3_LANE.md` §4** says that a test case whose trace is missing or refused has no verdict and no log: its
reason goes to the standard error, no line is printed for it, the runner goes on with the next, and the exit status is
2 at the end. C3 compares two logs, and there is one only where there was a run; a missing file is a difference no one
can overlook, where today an `error` written on one side can meet an `error` of another cause on the other and agree.

## Consequences

- An `error` in a report means one thing: look at the test case. A failure means one thing: look at the bed. A count
  of verdicts counts neither the second nor a stop.
- Every backend's system adapter changes its calls. An adapter of a consumer does not compile until it returns its
  failures, starts its clock and takes the instant it may wait for; that is wanted, since one that silently answers as
  before would go on hiding them. An entry of `docs/migration/` says it in the commit of each runtime.
- The runner's tests of a missing trace, on every backend, expect an `error` today and change with their runtime.
  Until the last runtime has landed, the seven differ there, and §4 names those that have.
- A manager needs no SCE library, no generated code and no file the program shares with it: two schemas, a table of 15
  places and a way to start a process.
- A host that runs a suite in its own process (ADR 0242) has the same three ends from the library, and no use for the
  protocol.
- The protocol is one more thing seven runtimes hold to the byte. The exchanges are what holds them, before the first
  of them exists.

## Order

Each step is one landing or a few, and is done when its test is green.

1. **The contract**, which lands with this record: the two schemas, their rows and the exchanges under
   `sce-build/tests/fixtures/test_run_exchanges/`, one directory each: what the manager writes, what the program
   writes, how its process ends and what the manager concludes. They cover every kind, outcome, class, cause and
   reason of the schemas, read from the schemas, and each name of D7 that an exchange can have. *Test:*
   `a_test_run_exchange_is_held_to_its_wire_schemas`, which holds every line to its schema, the frames a suite's
   program writes to that schema with every object closed (D2), each conclusion to the rule of D7, each output that
   crossed and each message that was not taken to the record directly before it (D8), and the records and crossings of
   each verdict to the log and the record the corpus holds of the same case.
2. **The documents** (D12): the forms in `schemas/sce-forge-ext.xsd`, the parser and the TTCN-3 export, with the
   refusals (a `secret` beside a `value`, a map that does not give what the type of its system port declares, a value
   a map fixes that is none of its type, a module parameter a map names and the suite does not declare or declares of
   another type, an empty version, an empty description of a parameter and of a test case). What the backends print
   for a suite does not change here, but for a module parameter without a default, which a suite's unit then declares
   and gives no value: a table nothing reads yet would be printed in seven languages and held by no test. Until the
   runtime of a backend hands an adapter the values of its ports, that backend refuses, by name, a configuration whose
   maps give any, and generates no program that drops them. *Test:* a refused fixture for each refusal; and
   `a_test_run_exchange_says_what_its_suites_documents_say`, which works the `suite` frame out from the documents of
   each suite the exchanges describe, those of `bench_suite` in `sce-build/tests/fixtures/test_profile/bench/` among
   them, and holds to the same documents the version `hello` gives, the names and the order of the refusals, and the
   messages a run says crossed.
3. **The Rust runtime**: the adapter of D6, whole, and `TestCaseEnd`'s third end, with the texts of "What the profile
   says after this" in the same commit; the tables a suite's unit prints for it, which are the version, descriptions,
   types, the two lists, the source-hash, and for each port a test case maps the port of its component, the message
   types of its two lists and the values its map gives; the judgement of whole values, all at once; the recorder's
   sink; `RealClock` and `Stop::on_stop`; `--managed` beside the runner's command line. The digest of the runtime's
   sources that `generator` states, which a package beside the runtime takes, so that a build which writes no frame
   does not. *Test:* a program linked with the scripted
   adapters the exchanges name is started for each exchange a suite writes, fed its `stdin.jsonl` and compared with
   its `stdout.jsonl`, all but the members of D3 that are a backend's or a day's own; an adapter that prints on the
   standard output, or starts a child that does and that reads its standard input, leaves the stream whole; an input
   that arrives while a timer runs is taken at its instant and not at the timer's, and one that is read after `until`
   was answered, at `NOW`; a message sent to a link the peer has closed, and one to a link the peer refuses in the
   middle of a run, leave the test case to its verdict; a call of the stop that was taken back is not made, and what
   it held is gone; a run whose manager is killed ends.
   *In three landings, not with every text in one commit (2026-12-27).* First the values: the types and the defaults of
   the module parameters and the features in the tables of the unit, and the judgement of D4 before every run of the
   library and of the command line of §4, with the one sentence of §12.4 it makes true, the one on a value that is
   missing or does not fit. Then the adapter of D6 with every other text of "What the profile says after this". Then
   `--managed`. A value nobody gave is thus refused before any test case runs from the first landing on, while a missing
   adapter ends with `error` until the second.
4. **The example of a manager**, a program under `examples/` that uses no SCE library: it describes, asks for the
   values, checks, runs the selected cases one process each, stops them, ends the group of each (D13), writes a log
   and a trace for each, and prints a table of the three ends. *Test:* its reader is given every exchange, those of a
   stand-in included, and concludes what each says; it runs the program of step 3 and kills one in the middle of a
   run, which it reports as a failure and not as a pass; and a program that crashes and leaves a child behind on the
   port of the test link is followed by a test case that opens it.
5. **The C++ runtime**: the stop, the sink and everything of step 3. *Test:* the same exchanges, and the example of
   step 4, unchanged, against the C++ program. This is the evidence that the protocol is bound to no language.
   *In five landings, and codec messages after them (2026-12-27).* First the values, as on Rust: the types, the defaults
   and the features in the tables of the unit and the judgement of D4 before every run. Then the adapter of D6 whole,
   whose calls carry the octets of a codec type from their first form, so that the author of an adapter writes it once.
   A record's unit is a template there, over the storage its lists and texts stand in, so an adapter that spells the
   type of a value by itself can hand over one of a C++ type no template of the suite matches. The unit of the
   configuration names the type of each message type's values and makes the message, and the run refuses a value of
   another C++ type under a type's name, by the name.
   Then the recorder and `--record-dir`, then `--managed`, then the scripted adapters and the example. Of the exchanges
   the one over octets no codec reads needs the codec door of step 6 of docs/adr/0102, which C++ does not have. It is
   named by the test that runs the others and is played once that door is in place, and is all that this step owes.
   One driver holds the programs of every backend, Rust's among them (2026-12-28):
   `tools/test-run/hold_exchanges.py`, which starts each program, feeds it, and asks of it what step 3 names. The test
   of a backend says which programs it built and what it does not hold yet, by name. What the example of step 4 does
   with the programs of a backend is written once too, in `tests/test_manager`, a package of its own beside the example,
   which stays the one a reader is to read and takes no test of a backend.
6. **Kotlin, Go, Python, Swift and C11**, one at a time, each with the exchanges. C11 is last: its runtime has no
   thread, and the writer of D9 and the reader of D5 need one from its platform's tier.

*The adapter's calls carry octets from their first version (2026-12-27).* In steps 5 and 6 what crosses the adapter of
D6 is a `Crossing` as on Rust, the value of an event schema or the octets of a codec type, in `send` and in what
`take_inputs_due` answers alike, and `TestPort` says which of the two each type is. It is so from the landing that
gives a runtime these calls, though the backend generates no codec message yet: until it does, each type of its ports
crosses as its value, and octets handed for one are refused as those of a type that is no codec type. The codec messages
of that backend (docs/adr/0102, step 6) are its next landings, before another backend begins. The author of an adapter
changes their code for D6 as it is; calls that carried values alone would change it a second time, and the second change
would be of every `send`.

A consumer that writes its own manager can start at step 1: the exchanges with a `stand-in` need no suite.

## What the consumers answered

The draft of this record put four questions, and the consumers that asked for the protocol answered them on
2026-12-25. They can build a manager from this record and the two schemas.

1. *Is there a failure of a test bed that `adapter-failed` would have to stand for more than now and then?* One: an
   observation that is not whole. It has the class `observation-incomplete` (D6).
2. *Is a test case ever worth finishing after its recorder failed?* No. The run ends (D6).
3. *How many messages a second does the busiest passive case see, and for how long does a manager stop reading?* About
   300 a second, as measured on a live capture; and, on another kind of link, ten to fifteen a second of 330 KB to 1.6
   MB. A manager's pause is estimated at less than a second. The protocol stays as it is; D9 says what the numbers
   mean for a suite.
4. *Should a test case have a description for a person?* Yes, one sentence (D3, D12).

They brought three things more. A run on a real clock has to be laid beside a packet capture: `started` has the anchor
of D10. A program that is killed leaves the processes its adapter started: D13. And the draft let a reader ignore a
member that was added while the schema of a frame refused one: the schema is open now, and D2 says why there is still
one source.

The author of the first adapter then held the trait of D6 against it, on 2026-12-25: an adapter with several links,
threads that receive and a port that steers them. It was read against the trait and not yet built on it. The answers
to what was asked:

- The wait until `until` ends its polling, which goes in steps of 5 ms today since it is told no instant.
- One adapter with several links fits every call. What it was made for did not: a `TestBedPort` said neither the types
  of its messages nor the port of its component, and a document could not fix a value (D6, D12).
- One monotonic clock is enough for all the links of one machine.

It asked for three changes of the trait, which are made: the port as above, a `RealClock` from readings already taken,
and a call of the stop that can be taken back. The rest are rules the text left open or had wrong, a send to a link
the system under test has closed first among them, which would have ended as a failure of the test system. One wish is
not taken. A test case that asks the adapter for something it does not know ends as `adapter-failed` and not with the
verdict `error`: the adapter cannot tell a suite that is wrong from an adapter that is older than it.
