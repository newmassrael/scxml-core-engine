# ADR 0242 — A host with no compiler reads a test suite through the generator linked as a library, and runs what it lowers on the one walk and the one evaluator the C++ print of the same suite runs

- Status: Proposed (2026-12-21), under the owner's standing rule for this line of records: the most long-term correct
  structure, textbook in its foundations, cost ignored; decided, not asked. The acceptance below is fixed before
  anything is built.
- Date: 2026-12-21
- Requested by: a downstream consumer, an installed desktop program that has no compiler. A person states a test's
  purpose in prose, the host drafts the documents of the test profile from it, checks, traces and draws them, and is to
  run the suite at once against the device under test. The same suite built ahead of time later must give the same
  verdicts. Its claim was read as data; its four completion conditions and its safety conditions are restated in
  "What is asked".
- Depends on: ADR 0064 decision 8 carried out for C++ (order step 1), which the tree has not done.
- Amends, as the steps below land (each amended document gains an "Amended by: ADR 0242" line):
  - `docs/SCE_TEST_PROFILE.md` §2.2 (a port's queue has a capacity, D8), §3.2 and §12.4 (the rounds of one instant,
    D7), §5.2 (three dynamic errors of P13, D6 to D8), §8.2 (an unbounded macrostep and a bare `<sce:action>` are
    refused in a `test-component`, D5, D6), §11.5 and §11.8 (the attributes of D7 and D8), and §12.2 and §12.3 for
    C++ (the C++ print of a profile document is the image of D3, run on the walk and the evaluator of D4);
  - ADR 0091 section 6: a second comparison beside C3 (D10).
- Related: ADR 0091 (the profile, C3), ADR 0064 (decisions 6 and 8), ADR 0097 (generation as a keyed action, section
  7), ADR 0125, ADR 0127, ADR 0129 (superseded by ADR 0135), ADR 0135 (the row walk), ADR 0170 (a statechart calls a
  host operation through a seam), ADR 0220 (an import named by its path and the digest of its content), ADR 0224 (the
  rows in C, bit for bit).

## Context

### What is asked

A C++ host with no compiler reads the six kinds of the profile (`test-port-type`, `test-template`,
`test-component`, `test-configuration`, `test-case`, `test-suite`) and the `event-schema` and `feature-model`
documents they import from files at run time, and runs them with the runtime library of §12 (the system adapter, the
test log, the logical clock). Completion is four conditions:

1. the host reads `job_suite` of `sce-build/tests/fixtures/test_profile` from disk and runs it;
2. for every fixture of the profile, its test log is the test log of the ahead-of-time run on the same trace, byte for
   byte, and a difference is a gate failure, as ADR 0091 C3 is;
3. a green result cannot be vacuous: a trace of the comparison has an input and a timer expiry at one `NOW`, where
   the order of P3 decides the verdict;
4. a construct the read cannot run is refused by name when it is read, and never run with another meaning.

And it asks four safety conditions, since the host runs a document nobody built: the read is the check (the static
checks of generation, by the same code, and no second checker); no arbitrary code runs (a host operation the host has
not registered is refused when the document is read); every run ends (a macrostep that does not end ends its test
case with `error`, and ahead-of-time runs give the same verdict); resources are bounded (values within the fixed
capacities of `sce-static`, and a port queue that overflows ends the test case with `error` rather than dropping
a message).

### What the tree holds

- **The profile runs only generated machines.** A component's machine, a template's matcher, and the tables of a
  configuration, a test case and a suite are generated (`docs/SCE_TEST_PROFILE.md:1930-1945`), and a component is the
  statechart machine its backend's generator writes, reached only through the doors of §12.3
  (`docs/SCE_TEST_PROFILE.md:1947-1971`). A `test-component` declares `datamodel="sce-static"`, and no other value is
  accepted in any of the six kinds (`docs/SCE_TEST_PROFILE.md:902-906`).
- **The C++ Interpreter does not run `sce-static`.** `SemanticUnsupportedDatamodel`
  (`sce/include/parsing/SemanticError.h:580`) refuses it, because the Interpreter hands every expression to its script
  engine, which wraps an overflowing `uint8` instead of raising `error.execution` (`SemanticError.h:560-572`).
- **One path runs `sce-static` on the Interpreter, and it is not the profile's.** `forge::static_js` rewrites a
  `sce-static` document into an ECMAScript one whose expressions call a small library for the checked operations
  (`sce-build/src/forge/static_js.rs:4-15`), refusing by name what it does not lower (`static_js.rs:33-45`); the
  browser reaches it through `lower_for_interpreter` (`sce-build-wasm/src/lib.rs:266`). No door of §12.3 exists on the
  Interpreter.
- **The C++ runtime of the profile knows neither the engine nor the values.** A component reaches the run through
  `ComponentMachine` (`start`, `deliverSnapshot`, `terminated`) and is made by a `MachineFactory`
  (`sce/include/test/TestCaseRun.h:140-159`); the SUT is a `SystemAdapter` (`TestCaseRun.h:116-129`); a message holds
  any value with its type's name and the writer of its canonical form (`MessageValue`, `sce/include/test/Port.h:59`).
  Two members are plain function pointers and so cannot carry a suite read at run time: a selection
  (`using Selection = bool (*)(const Features &world)`, `sce/include/test/Suite.h:67`) and the reader of a trace's
  inputs (`using InputReader = Message (*)(...)`, `sce/include/test/Trace.h:66`).
- **The rows have one producer, and the C++ backend prints none.** `DocumentTables::of`
  (`sce-build/src/document_tables.rs:673`) computes every row the walks read; the Rust table generator
  (`rust_tables`, `sce-build/src/generator.rs:3123`) and the C11 one (`c11_engine_tables`, `generator.rs:3632`) both
  read it, and the C11 rows are the Rust rows in the same bits (ADR 0224 section 1). `render_cpp`
  (`generator.rs:6509`) reads no row. The two C++ engines share `MicrostepAlgorithms`, whose every procedure is a
  template over a `Host` that answers from the policy's own code or from the parsed model
  (`sce/include/core/MicrostepAlgorithms.h:18-24`, `:72`). ADR 0064 decision 8 gives the C++ engines one
  `MicrostepAlgorithms` over the tables as a direction only (`docs/adr/0064-*.md:204-211`). **So the C++ shared table
  walk this decision runs on does not exist.** A walk over the rows does exist in C: the C11 engine `sce_c_engine`
  (`backends/c/runtime/engine/*.c`, `backends/c/runtime/include/sce/engine/tables.h`), compiled once per program,
  naming no machine's type, declared `extern "C"` under C++.
- **The shared interpreter's form prints its behaviour as code.** ADR 0129's printed step function is retired by ADR
  0135 (`docs/adr/0129-*.md:3-10`); what remains is ADR 0135's one walker over the candidate rows. In that form the
  structure is rows, but a guard and every block of content are the generated policy's hooks, `guard_holds` and the
  `execute_*` actions (ADR 0127, decisions on the open questions, 2; ADR 0129 section 2, "The same hooks"). No
  backend emits a document's behaviour as data. A host with no compiler can run rows and cannot run printed code.
- **The generator is already linked into the C++ engine, as a library with a C ABI.** `sce-build`'s `ffi` module
  exports nine `extern "C"` entry points over the ECMAScript frontend (`sce-build/src/ffi.rs:94-190`), declared for
  C++ by `sce/include/scripting/SceLowering.h` and held to it by `ffi_header_matches_surface` (`ffi.rs:28-33`). The
  C++ build makes it a staticlib, `--crate-type staticlib --no-default-features --features ffi`
  (`cmake/SCEBuildLowering.cmake:215`), and the image it adds was priced at 474.6 KB stripped
  (`docs/SCE_LUA_TRANSLATION_SEAM.md:2149`). That build drops the `xsd` feature (`cmake/SCEBuildLowering.cmake:146`),
  which is on by default because the parser validates the `sce:` namespace against the schemas at its entry
  (`sce-build/Cargo.toml:62-78`, `:202-203`); without it the parse reports `NotValidated(FeatureDisabled)`. The
  browser crate drops it too (`sce-build-wasm/Cargo.toml:34-38`). Every `pub` item of `sce-build` is unstable before
  1.0 (`ARCHITECTURE.md:462`).
- **A macrostep that does not end is cut by an engine ceiling the profile does not read.** Each engine stops a
  macrostep after `MAX_MACROSTEP_MICROSTEPS`, 1,000 (`sce/include/core/MacrostepCeilings.h:71`,
  `sce/include/static/StaticExecutionEngine.h:423`, `backends/rust/runtime/src/engine.rs:177`), and counts the cut. The
  generated C++ component delivers the snapshot by `processEvent` and reads no count
  (`tools/codegen/templates/state_machine.jinja2:2026`); no file of `sce/include/test/` or
  `backends/rust/runtime/src/test/` names a cut. §12.3 states that when the delivery returns the macrostep has
  completed (`docs/SCE_TEST_PROFILE.md:1969-1971`), which is false past the ceiling: the component is then taken as
  waiting with an eventless transition still enabled.
- **The generator proves a macrostep's length from the document's structure, and does not refuse where it proves
  none.** `MacrostepLength::of` gives `L = (1 + D) x (1 + E)`, `D` the longest chain of eventless transitions and
  `E` the most internal events one macrostep takes (`sce-build/src/internal_queue_bound.rs:595-659`), and names what
  it cannot bound, among them an eventless cycle and an eventless transition without a target
  (`internal_queue_bound.rs:345-352`). Generation refuses a document only for a loop of the internal queue
  (`sce-build/src/lib.rs:2623-2628`, `internal_queue_bound.rs:482-493`): an eventless cycle is not proven and not
  refused. The TTCN-3 export writes an eventless transition as a `goto` (`docs/SCE_TEST_PROFILE.md:453`, rule E6), so
  an eventless cycle is an endless loop of the exported suite as well.
- **The rounds of one instant are not bounded.** A round in which a component took a branch starts the next at the same
  `NOW` (`docs/SCE_TEST_PROFILE.md:1985`; `sce/include/test/TestCaseRun.h:258`, `:326`). Two components that answer
  each other's messages take rounds at one instant without end, and a guard, which is an instant of the logical clock,
  is never reached.
- **The lanes disagree on a full queue.** The C++ and Rust port queues are unbounded (`std::deque`,
  `sce/include/test/Port.h:155-156`, `:185`; `VecDeque`, `backends/rust/runtime/src/test/port.rs:167`). The C11 run
  holds every queue of a run in one pool of `SCE_TEST_MAX_QUEUED_MESSAGES`, 16 by default
  (`backends/c/runtime/include/sce/test/port.h:63-64`), and a run past it ends with `error`
  (`docs/SCE_TEST_PROFILE.md:2216-2224`). One input trace that fills a queue past 16 is `error` on C11 and runs on
  on C++ and Rust.
- **A component's host operations.** Six backends refuse by name a `test-component` that declares `<sce:action>`
  (`refuse_a_test_component_host`, `sce-build/src/generator.rs:5963-5980`, called at `:6020`, `:7442`, `:8028`,
  `:8831`, `:9248`, `:9378`); `render_cpp` does not call it. The C++ component holds its machine as a member it
  constructs with no argument (`state_machine.jinja2:2041`), while a machine that declares acts takes its host in its
  constructor (`state_machine.jinja2:1441`). A seam is the declared form of a host operation: a `sce-static`
  statechart that imports one calls every `<sce:action>` through it, with the seam's signature
  (`docs/SCE_ACCEPTED_SUBSET.md:3759-3775`).
- **No committed trace puts an input and a timer expiry at one instant.** Thirteen test cases carry a trace (the
  suites under `sce-build/tests/fixtures/test_profile/runs/` and `runtime/`). Reading each expected log's
  `timer-started` records (`at` plus `duration_us`) against its trace's inputs, no input falls at an expiry. §10
  already names the hazard: two sides that sum a start and a duration differently would order a timeout and an input
  differently (`docs/SCE_TEST_PROFILE.md:869-871`).
- **Five committed test cases run without a guard** (`SetsNoVerdict`, `NeverEnds` and `SendsToARemovedPtc`,
  `sce-build/tests/fixtures/test_profile/boundary/boundary_suite.scxml:19-21`; `ServesAPtc` and `KeepsAPtc`,
  `sce-build/tests/fixtures/test_profile/runtime/runtime_suite.scxml:17-18`). P11 makes
  the guard optional (`docs/SCE_TEST_PROFILE.md:287-295`).
- **Generation is an action keyed by its inputs, and a consumer with no toolchain takes a release.** ADR 0097
  makes a generated tree a deterministic output of a declared action (`docs/adr/0097-*.md:181-201`) and ships a
  consumer that cannot take a toolchain a released package with the provenance of its generated parts
  (`0097-*.md:311-325`).

## The textbook structure

A language with an ahead-of-time path and a load-time path keeps one front end: parsing and checking are one
function, and the load-time path does not trust what it was not given in checked form. WebAssembly requires a module to
validate before it is instantiated, by one specification every implementation applies, whether it then interprets
or compiles; the Linux kernel's eBPF verifier is the only checker an untrusted program meets, and it admits a loop
only where it can prove the loop bounded, so termination is decided from the structure of the program when it is
loaded and not by a counter while it runs.

Two executors of one artefact are equal only as far as a test shows them equal; differential testing is the name of
that practice (W. M. McKeeman, "Differential Testing for Software", Digital Technical Journal 10(1), 1998). Equality
**by construction** needs one executor: the two paths differ in where the artefact's bytes come from (a constant
compiled into the program, or a library's answer at run time), and in nothing that runs them.

A simulator of a discrete-event semantics with zero-time steps bounds the steps of one instant: the simulation cycle
of IEEE 1076 (VHDL) repeats delta cycles at one simulation time, and simulators bound them by an iteration limit whose
breach is reported as an error rather than a hang. A bounded queue whose writer finds it full either blocks or fails;
a test system that cannot block its sender fails, and says so.

## Decision

### D1. The reader is the generator, as a library with a C ABI

The host reads a suite by calling `sce-build` itself, linked into it.

- **A crate of its own wraps it**, as `sce-build-wasm` wraps it for the browser (`sce-build-wasm/Cargo.toml:4-13`): it
  builds `sce-build` with the `xsd` feature (D2), exports a C ABI, and is built as a staticlib or a cdylib by the build
  that asks, so `sce-build` itself stays an `rlib` (`sce-build/Cargo.toml:276-287`, `ARCHITECTURE.md:460`).
- **The C header is the contract**, beside `SceLowering.h`, held to the Rust surface by a test as
  `ffi_header_matches_surface` holds the lowering's. The Rust items stay unstable (`ARCHITECTURE.md:462`); the header
  and the image of D3 are the governed surfaces.
- **What it is given:** the path of a `test-suite` document; a reader function through which the library reads every
  file it needs, so the host decides where files come from and the library opens none itself; a root above which no
  import may resolve, refused by name past it; and the seams the host implements (D5).
- **What it answers:** either the refusals, as records of the diagnostic wire form
  (`schemas/sce-diagnostic.v1.schema.json`, SCE_ERROR_CONTRACT.md) with the codes generation gives, or the image of D3,
  one buffer the host owns and frees once.
- **It decides nothing the generator does not.** It calls the function `sce-codegen generate` calls, and where a
  printer would start it hands the lowered model to the emitter of D3.

### D2. Reading is the check

Before anything runs, the read applies to every document of the suite's import closure exactly what generation
applies: the parse with its schema validation, each kind's checks (`forge::test_profile`, `test_profile_assembly`,
`test_template_check`), the rules of a `test-component` (`sce-build/src/test_component/rules.rs`), the static lowering,
the test component's lowering through the doors of §12.3 (`test_component::snapshot::lower`, written once for every
backend), `DocumentTables::of`, and the rules D5 to D8 add. A refusal is the record generation writes, with its code
and its place. There is no second checker.

The library is built with `xsd`. A read without the schema validation would accept what generation refuses, so a
build of the library without the feature offers no read: it refuses every read by name, never a read with fewer
checks. libxml2 is then linked into the library on each platform (`sce-build/Cargo.toml:62-66` names where each
platform takes it).

A construct the image of D3 has no form for is refused by name where the document is read (completion condition 4).
Since the C++ print of D4 emits the same image, the C++ lane refuses it too, by the same code; no lane runs a
construct the read refuses, or the other way round.

### D3. What the read emits: the suite's image

The read emits one image, a versioned binary surface with its schema, registered `pre-release` in
`SCE_WIRE_CONTRACTS.md`. It holds:

- **for each component**, the rows of `DocumentTables::of` in the bits of ADR 0224 section 1, and its **behaviour
  program**: the guards of its branches (a `cond`, then the match of P2) and every block of its content (`<assign>`,
  `<if>`, `<foreach>`, `<log>`, a send with its specific template's value, the profile's statements, a PTC's
  invocation, a seam's call), each as instructions of one closed set over the typed values of `sce-static`, every
  operation with its checked meaning (an operation past a bound raises `error.execution` and leaves the value as it
  was, §scxml-5.9). The program is a new target of the static lowering's walk, the walk every backend's spelling of a
  `sce-static` document reads (`static_js.rs:27-31`), so what a document means is decided once, as for every target.
  The body of an imported algorithm the component calls is lowered to the same program;
- **for each template**, its matcher as a tree of the mechanisms of §6.1, and a specific template's value;
- **for each type** the suite reaches (a record, an enum, a union, a list, an optional value, a text and a byte string
  of their bounds), a descriptor: the value a run holds is made, compared, matched, written in its canonical form
  (§12.5) and read from a trace's input (§12.4) by these descriptors, so the canonical walk is one walk over them;
- **the tables** of the configurations, the test cases and the suite as data, a selection as its condition over the
  suite's features (ADR 0057's grammar, lowered to the features it names) rather than a function;
- **the bounds** of D6 to D8: each component's proven macrostep length, each port's capacity, each test case's guard
  and its bound on the rounds of an instant;
- **its provenance**: the identity of the generator that made it (the digest of its source closure, as ADR 0097 section
  7 records for a release) and the digest of the suite's document closure.

The emission is deterministic: the same closure and the same generator give the same bytes (ADR 0097 section 5).

### D4. One walk and one evaluator, and the C++ print of a profile document is the same image

- **The walk** is the C++ engines' one walk over the rows, ADR 0064 decision 8 carried out for C++ (order step 1). The
  read's components and the C++ print's run on it.
- **The evaluator** is one C++ interpreter of the program's closed instruction set, in the profile's runtime
  (`sce/include/test/`), which calls `ComponentContext` for every door of §12.3 and the registered seams for a host
  operation. It is not a second interpreter of SCXML or of `sce-static`: it reads no document and decides nothing a
  document means; every decision is in the program the generator emitted.
- **The C++ print of the six kinds is the image**, written as a constant, with the one call that hands it to that
  runtime. `sce-codegen generate` for C++ on a profile document emits the bytes the library would answer. The ahead-of-
  time run and the read run are then one program on one artefact, which differs only in whether its bytes were
  compiled in. Equality is by construction; a determinism check holds it further: the image the library answers for a
  document is, byte for byte, the constant the C++ print embeds for it.
- **The other six backends are unchanged.** They print code from the same lowering and are held, as now, to the same
  committed expected logs (`docs/SCE_TEST_PROFILE.md:2139-2142`).

This amends §12.2 and §12.3 for C++: a C++ component is no longer the machine the general C++ statechart generator
writes, but the image's rows and program run by the shared walk and the evaluator.

### D5. A component calls a host operation only through a seam the host registered

- A `test-component` calls a host operation only through a seam it imports (ADR 0170;
  `docs/SCE_ACCEPTED_SUBSET.md:3759-3775`): the operation's signature is the seam document's, not one inferred from
  the call sites. A bare `<sce:action>` in a component stays refused, and the refusal moves from the six renderers into
  `test_component::rules`, so every lane, C++ among them, and the read refuse it by one rule.
- **At read**, the host names each seam it implements by the digest of the seam's document (ADR 0220). The read
  refuses by name a component that imports a seam the host did not register, or registered with another digest. The
  host's own code is the only code a run calls besides SCE's; a document brings none: a component holds no script
  (`test-profile/script-engine`), no native code (`test-profile/native-code`), and its sends leave through its ports
  alone (§8.2).
- **Ahead of time**, the C++ image names the same seams, and the runner refuses, before any test case starts, a host
  that has not registered each, by the same refusal; where the host is compiled, the seam's C header checks its
  implementation as well.
- A call that breaches the seam's contract (`error.seam.contract`, `error.seam.timeout`) is a dynamic error of P13.

### D6. A macrostep ends, by the structure of its document

- The read and the print of a `test-component` refuse it unless `MacrostepLength::of` proves its length, by a new
  code naming the cause the analysis gives (an eventless cycle, an eventless transition without a target, a loop of
  the internal queue). Every lane refuses it, since the rule is in `test_component::rules`.
- The image carries the proven `L`, and the run gives it to the walk as the ceiling of that component's macrosteps.
  A cut is a dynamic error of P13, recorded as every dynamic error is (`verdict-set` with `error`, then
  `test-case-ended`); an accepted document never reaches it, and a cut that happens names a defect of SCE. Every
  lane's runtime maps a cut so, which removes the false statement of §12.3 (`docs/SCE_TEST_PROFILE.md:1969-1971`).
- **A declared limit is rejected.** The exported suite writes an eventless transition as a `goto` and Titan has no
  ceiling, so a limit the native lanes enforced would make C3 compare an `error` with a run that never returns; a
  number an author chooses would decide a verdict without being a fact of the test; and a component has the bounded
  forms of iteration already: a `<foreach>` over a bounded list within a macrostep, and a branch on the snapshot, which
  puts a round between two iterations.

### D7. An instant ends, by a bound the test case states

- A `<sce:execute>` may state the most rounds one instant of its test case takes, beside its guard. The round past it
  is a dynamic error of P13 at that `NOW`, on every lane; the Main Controller of §10 counts its grants at one instant
  the same way.
- A structural bound is not available: each round with a taken branch consumes a message, a timeout or a done, and
  messages are made by sends, which two components can feed to each other without end. The bound is the established
  remedy of a zero-time step semantics (the iteration limit of a VHDL simulator), stated by the test, not by a lane.
- A test case with a guard and a bound on its rounds ends after finitely many steps: every macrostep ends (D6), every
  instant has finitely many rounds, each round runs each of the finitely many components once, and the instants rise
  as integers to the guard. A test case without either may run without end in logical time, which TTCN-3 permits.
  The image says, for each test case, whether it is bounded so; a host may refuse, before it starts, a test case that
  is not. That refusal names the case and changes no verdict of any run.

### D8. A port queue has a capacity, and an append past it is a dynamic error

- A component's `<sce:test-port>` may state its queue's capacity; the profile's default is 16. A message appended to a
  full queue, a send to a connected port or an input the adapter delivers, ends the test case with `error` (P13) at
  that `NOW`: the test log holds the `message-sent` of a send, which precedes the append (§12.5), then `verdict-set`
  with `error` and `test-case-ended`. Nothing is dropped.
- 16 is the bound the C11 lane, the one lane that bounds queues, applies today to all the queues of a run together;
  order step 2 holds every committed expected log unchanged under it. The C11 print sizes its pool to the sum of the
  capacities of the ports one run holds at once, so its pool is never the first bound reached and its `error` is the
  profile's, not the lane's.
- The value a run holds is bounded by its type: every type of `sce-static` has a fixed capacity, and an operation past
  it raises `error.execution` and leaves the value unchanged (§scxml-5.9). The image's rows are bounded by
  `MAX_IDS` (`sce-build/src/document_tables.rs:57`).

### D9. The comparison's traces put an input and a timer expiry at one instant

- The corpus gains test cases whose trace delivers an input at the instant a timer of the same component expires,
  reached by step 4 of §12.4 as the least of the two equal instants, so step 1 delivers both:
  - one whose waiting state writes its receive branch before its timeout branch, and one that writes them in the other
    order, on the same trace; P3 takes the first, so the two verdicts differ, and a run that ordered branches by arrival
    or delivered the expiry first gives one of them wrongly;
  - one whose guard falls at that instant too, where the guard ends the test case with `error` before the round
    delivers anything (`sce/include/test/TestCaseRun.h:353-355`).
- Each is held to its committed expected log on every lane.
- A corpus test fails when no committed trace has an input at an instant a timer expires in its expected log, so the
  comparison cannot turn green on a corpus without one.

### D10. The read is compared with the print, and C3 stays a gate

For every test case of the profile's fixtures that carries a trace, the log of the read run, the log of the C++
ahead-of-time run and the committed expected log are equal byte for byte; a difference fails the lane. The image the
read answers and the image the print embeds are compared byte for byte first, so a difference is located at the
artefact before any run. ADR 0091 C3, the comparison with the TTCN-3 run, stays as it is stated.

A read and a build are compared only when the generator identity of D3 is the same: two generators may emit two
images, and the host's library and a later build are named by the identity each image carries.

### D11. What it costs

- **Library size.** Unmeasured. The one figure the tree holds is the lowering surface's staticlib, 474.6 KB stripped
  (`docs/SCE_LUA_TRANSLATION_SEAM.md:2149`); the read reaches far more of `sce-build` (the parser with libxml2, the
  forge checks, the static lowering, the tables, the profile's rules). The figure is measured on each platform below
  and recorded in this record's acceptance; no budget is set before it is known.
- **Platforms.** Linux (x86_64, aarch64), macOS (aarch64, x86_64) and Windows (x86_64, MSVC), the targets on which the
  host is to run; each takes libxml2 as `sce-build/Cargo.toml:62-66` says, linked into the library. The release
  pipeline of ADR 0097 section 7 builds the library per platform with its provenance.
- **A deployable that carries the generator.** The host ships the generator: it updates when SCE does, and a read is
  comparable with a build only under one generator identity (D10). The C header and the image are its surfaces,
  `pre-release` until they are declared stable as SCE_WIRE_CONTRACTS.md provides. The library carries the licence
  of `sce-build`, the SPDX expression every runtime library of SCE carries; the C++ engine already links `sce-build`
  into every image that takes the ECMAScript frontend (`cmake/SCEBuildLowering.cmake`), so a deployable that carries
  it is not new in kind.
- **Untrusted input.** The read runs no code of a document; the run executes only the program's instructions, calls
  only the seams the host registered, reads files only through the host's reader under its root, and is bounded by
  D6 to D8 and the guard.

## Why this is not the build mode ADR 0064 decision 6 refused

Decision 6 refused a feature or a `cfg` that replaces how Appendix D is dispatched, for three reasons; none applies.

- **Features only add (ADR 0053).** The read adds a crate and a component of the profile's runtime. No feature of a
  runtime chooses how a machine is dispatched: a C++ profile document is printed as its image for every such document,
  a fact of its kind, and no build chooses otherwise.
- **Two copies of Appendix D's parameterisation.** There is one walk, read by the read and the print over rows of one
  producer, and one evaluator of one program. ADR 0129 was retired because its printed form was a second copy of the
  selection and the microstep for each machine (`docs/adr/0129-*.md:3-10`); here no machine is printed as code at all.
  The six other backends print code from the same lowering, as every backend has its own runtime today, and are held
  to the same expected logs; that is the structure ADR 0064 decision 8 leaves each backend, not a mode.
- **Speed and size are measured.** The library's size is measured (D11). No verdict of the profile depends on the
  speed of a run, the evaluator serves profile documents alone, and no other document's machine changes.

Nor is it the Interpreter standing in for generated code, which this repository forbids: the Interpreter takes no part.
What runs is the generator's output, on the runtime the C++ print runs, and nothing the print refuses runs.

## Alternatives considered

- **A C++ interpreter of `sce-static`, reading and checking the documents itself.** Rejected. Every rule of the
  profile and of the data model would be written twice, in Rust for generation and in C++ for the host, and two
  implementations of one rule drift: the record that made `MicrostepAlgorithms` one is the C++ Interpreter's three
  hand-written microsteps disagreeing with the appendix and with one another (`MicrostepAlgorithms.h:12-16`). The claim
  itself forbids a second checker.
- **The generator compiled to WebAssembly and run in the host.** Rejected. The host would embed a WebAssembly runtime
  to run what a native library runs; the browser crate is built without `xsd` because libxml2 does not build for
  `wasm32` (`sce-build-wasm/Cargo.toml:34-38`), so the read would check less than generation, against D2; and its
  output would still need the C++ walk and evaluator. It stays the browser's form.
- **A second table emitter.** Rejected. The rows have one producer that the Rust and C11 backends both read (ADR 0224
  section 1); a second emitter is a second producer the corpus can only test, and the program, the matchers and the
  type descriptors would need a second one each.
- **Lowering to ECMAScript (`forge::static_js`) and running it on the C++ Interpreter.** Rejected. The Interpreter has
  no door of §12.3, needs a script engine linked into the host, and is a second engine beside the AOT one, so equality
  would be a test result; `static_js` refuses constructs the profile's components use (`static_js.rs:33-45`).
- **The C++ print keeps printing code, and only the read runs the program.** Rejected. Equality would be the corpus's
  result rather than a property, and every check of D6 to D8 would be written twice, once in the templates' C++ and
  once in the evaluator.
- **The read run on the C11 engine and the C11 test runtime from the C++ host.** Both exist and are callable from
  C++. Rejected for this record: the C++ ahead-of-time run the read is compared with does not run on the C engine, so
  the comparison would be between two engines; and the C11 test runtime bounds a run by a build's `-D` values
  (`docs/SCE_TEST_PROFILE.md:2216-2224`), not by the document. Should the C++ landing of ADR 0064 decision 8 choose
  the C engine as the C++ walk, this decision holds unchanged: what it requires is one walk for the read and the print.
- **A declared macrostep limit.** Rejected in D6.
- **A compiler shipped with the host, compiling the C++ print at run time.** Rejected. The host has none, a toolchain
  is far larger than the library and different on each platform, and ADR 0097 section 7 already answers a consumer
  that cannot take a toolchain with a released package.
- **A remote service that builds and runs the suite.** Rejected. The device under test is the host's; a run must be
  where the device is, and offline.

## Consequences

- A suite drafted in the host runs at once, under the meaning a later build gives it, and the build's run is the same
  program on the same bytes.
- The C++ lane of the profile stops printing a component as a statechart policy; its units become constants of the
  image, and its machine is the shared walk with the evaluator. The C++ W3C lane is untouched by this record (it
  changes only by order step 1, ADR 0064 decision 8).
- The profile gains three dynamic errors (an unbounded macrostep never accepted, a cut, D6; the rounds of an instant,
  D7; a full queue, D8), two attributes (D7, D8), and refusals with new diagnostic codes, each with its appendix row in
  `docs/SCE_ACCEPTED_SUBSET.md` (`acceptance_doc_covers_every_code`).
- The TTCN-3 side must count the rounds of an instant and the length of a port queue to agree under C3; both belong to
  the downstream lane repository (`docs/SCE_TEST_PROFILE.md:873-880`) and wait on ADR 0091 order step 5 as C3 does.
- Two wire surfaces are added: the C header and the image.

## Order of work

Each step lands with its own acceptance.

0. This record, Proposed.
1. **ADR 0064 decision 8 for C++.** `MicrostepAlgorithms` walks the rows of `DocumentTables::of` for the C++ engines,
   and `render_cpp` prints them. Acceptance: the C++ W3C lane and every C++ run of the profile give the outcomes they
   give before the step; the C++ rows of every generatable document equal the C11 rows byte for byte; the step's own
   size measurement is recorded, as decision 8 asks.
2. **The rules both paths need, on every lane.** In `test_component::rules`: the refusal of D6 and the refusal of a
   bare `<sce:action>` (D5); the cut of D6, the round bound of D7 and the capacity of D8 as dynamic errors in each of
   the seven runtimes; `docs/SCE_TEST_PROFILE.md` amended where this record says. Acceptance: a refused fixture for
   each new code, refused by every lane with that code; a fixture and expected log for a full queue and for the round
   bound, held on all seven lanes; every committed expected log unchanged.
3. **The traces of D9**, with their expected logs and the corpus test. Acceptance: all seven lanes pass them; the
   corpus test passes on the corpus and fails, in a unit test of its own, on one without such a trace.
4. **The program and the image in `sce-build`.** The program as a target of the static lowering's walk, the type
   descriptors, the matcher trees, the data tables, the provenance, the image's schema and its row in
   `SCE_WIRE_CONTRACTS.md`. Acceptance: every profile fixture the C++ lane generates today yields an image or a
   refusal by name; two emissions of one closure are the same bytes; an image's rows equal `DocumentTables::of`'s.
5. **The C++ evaluator and the image's component.** The value of the type descriptors, the canonical writer and reader
   over them, the matcher, the evaluator, a `ComponentMachine` over the image, and a selection and an input reader
   that carry data in place of the function pointers of `Suite.h:67` and `Trace.h:66`. These are public headers of
   `sce/include/test/`, so each change to them lands with `embed/MANIFEST.json` emitted again. Acceptance: a unit test
   of each instruction and each matcher against a hand-written image.
6. **The C++ print is the image.** `sce-codegen generate` for C++ on the six kinds writes the image as a constant and
   the binding to step 5's runtime. Acceptance: every committed expected log holds on the C++ lane byte for byte, and
   for each document the printed constant is the image step 4 emits.
7. **The library.** The crate of D1, its C header and the test that holds them together, the reader function and its
   root, the seams' registration, the diagnostics. Acceptance: a C++ program given only the library and the runtime
   reads `job_suite` from disk and runs it; for every fixture with a trace, the read run's log equals the C++ print's
   and the expected log byte for byte (D10), D9's traces among them; every refusal of D2, D5 and D6 is given by the
   read with the code generation gives.
8. **Costs.** The library is built on each platform of D11 by the release pipeline, and its stripped size on each is
   recorded in this record.

## Acceptance

Accepted when the four completion conditions hold as order step 7 states them, the safety conditions hold as D2 and
D5 to D8 state them on every lane, and the library's size on each platform is recorded.

## Questions

1. **An `error.execution` inside a component.** A checked operation past its bound, or a guard that cannot be
   evaluated, raises `error.execution` (§scxml-5.9). A component's transitions take no event a document names but
   its PTC's done (§8.2), so no branch takes it, and no file of `sce/include/test/` or
   `backends/rust/runtime/src/test/` maps the event to P13: the event is discarded and the block it ended is cut
   short, unrecorded. Whether it is a dynamic error of P13 is the profile's question. This record does not decide it;
   the read and the print run it alike, by construction.
2. **The spelling of the C++ walk.** Whether ADR 0064 decision 8 for C++ is a C++ walk over the rows or the C11
   engine's walk reached from C++ is that landing's decision, by its own measurement. D4 holds either way.
