# ADR 0242 — A host with no compiler reads a test suite through the generator linked as a library, and runs what it lowers on the one walk and the one evaluator the C++ print of the same suite runs

- Status: Accepted (2026-12-21) by the main session under the owner's standing rule for this line of records: the
  most long-term correct structure, textbook in its foundations, cost ignored; decided, not asked. Accepted after the
  requesting consumer's review, every change of which is taken (the revision below). Question 2, whether an image the
  library makes is Generated Output under the linking exception, is the licensor's and stays open; it changes no
  decision here. The acceptance below is fixed before anything is built.
- Date: 2026-12-21
- Revised: 2026-12-21, after its first reading. A codec message type is in the image, its reader and writer data run
  by one walker (D3, D4, order step 6); an `error.execution` in a component is a dynamic error (D9), which closes the
  first question of the first text; the read has a check-only entry (D1); and the library builds hermetically, under
  a licence stated exactly (D12).
- Amended: 2026-12-21, by the landing of order step 1. The C++ walk is the C11 engine's one body of procedures, which
  C and C++ both compile; this closes Question 1 (the amendment below).
- Requested by: a downstream consumer, an installed desktop program that has no compiler. A person states a test's
  purpose in prose, the host drafts the documents of the test profile from it, checks, traces and draws them, and is to
  run the suite at once against the device under test. The same suite built ahead of time later must give the same
  verdicts. Its claim was read as data; its four completion conditions and its safety conditions are restated in
  "What is asked". A second claim of the same consumer, read as data too, asks that a codec document, binary codecs
  among them, be the message type of a port (ADR 0102 section 1.1); D3, D4 and order step 6 answer it.
- Depends on: ADR 0064 decision 8 carried out for C++ (order step 1), which the tree has not done.
- Amends, as the steps below land (each amended document gains an "Amended by: ADR 0242" line):
  - `docs/SCE_TEST_PROFILE.md` §2.2 (a port's queue has a capacity, D8), §3.2 and §12.4 (the rounds of one instant,
    D7), §5.2 (four dynamic errors of P13, D6 to D9), §8.2 (an unbounded macrostep and a bare `<sce:action>` are
    refused in a `test-component`, D5, D6, and an `error.execution` is not delivered to a component, D9), §11.5
    and §11.8 (the attributes of D7 and D8), and §12.2 and §12.3 for
    C++ (the C++ print of a profile document is the image of D3, run on the walk and the evaluator of D4);
  - ADR 0091 section 6: a second comparison beside C3 (D11);
  - ADR 0102 section 2.2 for C++: the codec door of the C++ print is the codec program of D3 run by the walker of D4,
    not a printed codec.
- Related: ADR 0091 (the profile, C3), ADR 0064 (decisions 6 and 8), ADR 0097 (generation as a keyed action, section
  7), ADR 0125, ADR 0127, ADR 0129 (superseded by ADR 0135), ADR 0135 (the row walk), ADR 0170 (a statechart calls a
  host operation through a seam), ADR 0220 (an import named by its path and the digest of its content), ADR 0224 (the
  rows in C, bit for bit); ADR 0072 (a crossing read as a program of words, one interpreter in each runtime); ADR 0081
  and ADR 0103 (a codec's plan and its read program); ADR 0100 and ADR 0102 (a codec document is a message type);
  ADR 0111 (the record a link hands a machine); ADR 0180 (a codec as a table read and written by one interpreter);
  ADR 0233 (three C++ toolchains); ADR 0237 (the build graph is Bazel's).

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

The second claim asks that a port's message type may be a codec document, as ADR 0102 section 1.1 decides, binary
codecs among them (a number of variable length, a chain, a variant arm): a template matches the value the codec reads
from the received octets, a send is written by the same codec, and a codec whose value cannot be read from octets alone
is refused by name.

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
- **An `error.execution` raised in a component is discarded.** A checked operation past its bound, or a guard that
  cannot be evaluated, raises `error.execution` (§scxml-5.9). A component's transitions take no event a document
  names but its PTC's done (§8.2), so no branch takes it, and no file of `sce/include/test/` or
  `backends/rust/runtime/src/test/` maps the event to P13: the event is discarded and the block it ended is cut short,
  unrecorded. P13 lists a dynamic error among the causes of `error` (`docs/SCE_TEST_PROFILE.md:306-316`), and the
  runtimes do not count this one.
- **A codec document is not yet a message type.** ADR 0102 is Accepted, and of its order only the first step, the
  record, has landed: no profile document imports a codec (`sce-build/src/forge/test_profile.rs` names none), the
  record view is not derived, and a positional codec waits for step 8 of that order, after ADR 0100
  (`docs/adr/0102-*.md:458-469`, `:584-609`). Section 1.1 refuses as a message type a codec that takes a flag input
  or a caller's tag, and one with an entry of no type of the profile (`0102-*.md:137-139`).
- **A codec read as data has one interpreter in Rust and none in C++.** Rust reads and writes a positional codec's
  value by one walker over the rows of its layout (`backends/rust/forge-runtime/src/table.rs:4-24`; `decode` and
  `encode` at `table/walker.rs:457`, `:1554`; ADR 0180 D3). The rows are lowered from the codec's plan, the plan its
  printed form is printed from (`sce-build/src/forge/generator/rust_table.rs:4-9`, `lower_with` at `:272`), and
  printed as Rust expressions that place each field at its Rust offset (`Place` and `Layout`, `rust_table.rs:48`,
  `:59`). The lowering refuses a codec of another encoding, so CBOR and content-line (`:281`), one whose caller hands
  it flag inputs (`:294`), one with a gate group (`:298`), and further forms after them. The C++ forge runtime holds
  the support of printed codecs and no walker (`backends/cpp/forge-runtime/include/sce/forge/`). A codec program run
  as data exists for one purpose: the crossing read of an arm a build leaves out (ADR 0072), printed as 64-bit words
  by `forge::cross_plan` from the codec model the full read is printed from (`sce-build/src/forge/cross_plan.rs:4-15`)
  and run by one interpreter in Rust and one in C (`backends/rust/forge-runtime/src/cross.rs:14-19`,
  `backends/c/forge-runtime/include/sce/c/forge/cross.h`). ADR 0103's read program of every codec
  (`decode_plan.rs`) is not in the tree.
- **The Bazel build of the generator is not hermetic, and declares Linux only.** It takes the external crates from
  the registry through crate_universe (`MODULE.bazel:69-126`); it declares the Rust release's archives and the
  crates' platforms for the two Linux triples only (`MODULE.bazel:28-42`, `:121-123`); it takes libxml2 from the
  machine, since the `libxml` crate's build script finds it through pkg-config or vcpkg (`sce-build/Cargo.toml:62-66`;
  the Windows lane installs it from vcpkg, `.github/workflows/windows-msvc.yml:151-152`, `:183-187`); and it builds
  `sce-codegen` and the Rust library it is made from, no library with a C ABI (`sce-build/BUILD.bazel:4-8`). No
  pipeline ships a binary of `sce-build` on any platform: the release workflow is one Linux job
  (`.github/workflows/release.yml:33-34`) that publishes source packages with their generated trees (`:98`), and macOS
  and Windows are built only as CI lanes (`.github/workflows/tls-targets.yml:142-148`, `windows-msvc.yml:139`).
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
- **A second entry point checks one document and emits nothing.** Given the path of one document of any kind the read
  takes (a profile document, an `event-schema`, a `feature-model`, a codec, a seam), with the same reader and root, it
  resolves that document's import closure and answers the records of D2's checks over it, each with its `fix` where
  its code proposes one (`schemas/sce-diagnostic.v1.schema.json:874`), and no image. It is the read stopped before the
  emission of D3, not a second function: one checker, two entry points, so what the host shows while a document is
  drafted and what the run refuses are one judgement. A document the check passes may still be refused by a suite
  that imports it, for what only a suite states: its selections, and the seams the host registered (D5).
- **It decides nothing the generator does not.** It calls the function `sce-codegen generate` calls, and where a
  printer would start it hands the lowered model to the emitter of D3.

### D2. Reading is the check

Before anything runs, the read applies to every document of the suite's import closure exactly what generation
applies: the parse with its schema validation, each kind's checks (`forge::test_profile`, `test_profile_assembly`,
`test_template_check`, and a codec document's own checks in `sce-build/src/forge/`), the rules of a `test-component`
(`sce-build/src/test_component/rules.rs`), the static lowering,
the test component's lowering through the doors of §12.3 (`test_component::snapshot::lower`, written once for every
backend), `DocumentTables::of`, and the rules D5 to D9 add. A refusal is the record generation writes, with its code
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
- **for each codec message type** a port of the suite carries (ADR 0102 section 1.1), two things. Its **record view's
  descriptor**, a record descriptor as above, made by ADR 0102's one derivation and by nothing of the image's own.
  And its **codec program**: the codec's read and write as data, lowered from the codec's plan (ADR 0081 section 1,
  with the read program ADR 0103 section 2 adds), the plan its printed forms are printed from, in the three
  encodings: positional, with every form a binary frame holds (a number of variable length, a masked tag, a fixed
  value, a length, a count, a gate, a list, a chain and where it ends, a variant and its arms), CBOR and content-line.
  Each row names the field of the record view it reads into and writes from, by its index in the descriptor; a
  derived element (a length, a count, a flag, a tag) is the encoding's and is kept by number for the rows after it,
  as ADR 0102 section 4.4 and ADR 0180 D2 have it. The rows are the ones `rust_table` lowers today, made neutral of
  the language: each place is named by its field (`Place`, `rust_table.rs:48`), which the Rust printer writes as an
  offset and the image as an index, so one lowering has two outputs and there is no second producer. A codec ADR 0102
  section 1.1 refuses as a message type is refused by the read with the same code. What the rows lack today (two
  encodings, CBOR and content-line, `rust_table.rs:281`; a gate group, `:298`; and the forms refused after it), other
  than the flag inputs section 1.1 refuses anyway, gains its rows in order step 6, so no codec ADR 0102 admits is
  refused by the read for want of a form;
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
- **The codec walker** is one C++ interpreter of the codec programs of D3, generic over nothing, as `table::walker` is
  in Rust (ADR 0180 D3) and the crossing interpreter is in Rust and in C (ADR 0072): the decode of a codec message's
  octets into its record view and the encode of a record view into octets, for an `octets` input, a `value` input of
  a codec type and a send to a system port (ADR 0102 section 2.2). A refusal is the codec failure of ADR 0102 section
  2.3, `error`. The C++ print runs the same walker on the same program, so the read decodes as the print does. No C++
  codec walker exists (Context); order step 6 writes it.
- **A codec is not a seam the host registers.** A host codec would read octets with code SCE never saw, so the read
  and the ahead-of-time run could decode one frame as two values, and D11's equality would hold only as far as the
  host's code happened to agree with the document. ADR 0102 section 1.2 has the native run use SCE's codec, made from
  the codec document; C3 compares that codec with the TTCN-3 binding, two readers of one wire, and with a host codec on
  the native side it would compare the binding with code neither the document nor SCE states, which is comparing
  nothing the suite defines. The host registers a seam for an operation on the world of the device (D5), never for the
  reading of a message.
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
  is not. That refusal names the case and changes no verdict of any run. The requesting consumer will refuse such a
  test case in every run against a real device, where a run without end would hold the device; the refusal is the
  host's, and the image is what lets it refuse before the first round.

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

### D9. An `error.execution` raised in a component ends its test case with `error`

- A component raises `error.execution` where an operation of `sce-static` passes its bound, a value is not of its
  type, or a guard cannot be evaluated (§scxml-5.9). In a `test-component` it is a dynamic error of P13: the test case
  ends with `error` at the point the event is raised, at that `NOW`, recorded as every dynamic error is (a
  `verdict-set` of the raising component with `error` and no reason, then `test-case-ended`). Nothing the component's
  macrostep would do after the raise runs or is logged: not the rest of the block, not a transition after it, and not
  the event on the internal queue. The event is never dropped, and a block is never cut short without a record.
- A guard is no exception: a `cond` that raises ends the test case, rather than counting as false and letting the
  next branch in the order of P3 be taken.
- Why: TTCN-3 ends a test case with `error` at a dynamic error where it occurs, the clause §5.2 cites
  (`docs/SCE_TEST_PROFILE.md:310`), so C3 compares the native log with a log that stops there; a component's
  transitions take no event a document names but its PTC's done (§8.2), so delivering the event to the component, as
  SCXML does, would discard it; and a run that went on with the value as it was would give a verdict the test did
  not decide.
- It holds on both paths alike. The evaluator of D4 ends the run at the instruction that raises, and the C++ print is
  the same image; each of the other six runtimes ends it where its test component's context raises the event. The
  verdict and the log are the same on the read and on every ahead-of-time lane, which order steps 2 and 8 test.
- This amends §5.2 (the dynamic error of a component, named) and §8.2 (the event is not delivered to a component).

### D10. The comparison's traces put an input and a timer expiry at one instant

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

### D11. The read is compared with the print, and C3 stays a gate

For every test case of the profile's fixtures that carries a trace, the log of the read run, the log of the C++
ahead-of-time run and the committed expected log are equal byte for byte; a difference fails the lane. The image the
read answers and the image the print embeds are compared byte for byte first, so a difference is located at the
artefact before any run. ADR 0091 C3, the comparison with the TTCN-3 run, stays as it is stated.

A read and a build are compared only when the generator identity of D3 is the same: two generators may emit two
images, and the host's library and a later build are named by the identity each image carries.

### D12. What it costs

- **Library size.** Unmeasured. The one figure the tree holds is the lowering surface's staticlib, 474.6 KB stripped
  (`docs/SCE_LUA_TRANSLATION_SEAM.md:2149`); the read reaches far more of `sce-build` (the parser with libxml2, the
  forge checks, the static lowering, the tables, the profile's rules). The figure is measured on each platform below
  and recorded in this record's acceptance; no budget is set before it is known.
- **Platforms.** Two are required, the ones the requesting consumer runs on: Linux x86_64 and Windows x86_64 with
  MSVC, each a library with libxml2 linked in. macOS is not required by this consumer, and this record releases no
  library for it. The release pipeline does not cover macOS for the library, as it covers no platform for it yet: it
  ships no binary of `sce-build` anywhere (Context). Order step 9 adds the two required platforms to it; a consumer
  that needs macOS adds it later as one more target of the same Bazel build, and `sce-build` keeps building on macOS
  through Cargo with the machine's libxml2, as `sce-build/Cargo.toml:62-66` says.
- **A hermetic build.** The library crate and libxml2 build from the source tree with no network, under Bazel (ADR
  0237), on both platforms. Order step 9 closes the four gaps the Context names. A vendor directory, which Bazel's
  vendor mode writes from the pinned digests, holds the external modules, the Rust release's archives, the crates of
  the library's closure and libxml2's source at a pinned release, and ships in the library's source archive. libxml2
  is a `rules_cc` target built with what a parse from memory needs and nothing that reaches a network or opens a file
  of its own (the library reads only through the host's reader, D1), and is handed to the `libxml` crate through the
  variable its build script reads for a built library (`LIBXML2`), so the crate never searches the machine. The
  Windows MSVC triple and its Rust archives join the declared ones, and the library is a target beside
  `sce-codegen`. The C and C++ compilers are the toolchains each build machine declares (ADR 0233), inputs of the
  build that are not fetched.
- **A deployable that carries the generator.** The host ships the generator: it updates when SCE does, and a read is
  comparable with a build only under one generator identity (D11). The C header and the image are its surfaces,
  `pre-release` until they are declared stable as SCE_WIRE_CONTRACTS.md provides. The C++ engine already links
  `sce-build` into every image that takes the ECMAScript frontend (`cmake/SCEBuildLowering.cmake`), so a deployable
  that carries it is not new in kind.
- **Licence.** The library is SCE's and carries SCE's expression, exactly:
  `AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial`. It is the workspace's
  `license` (`Cargo.toml:91`), which `sce-build` takes (`license.workspace = true`, `sce-build/Cargo.toml:18`) and
  which its files' headers state (`sce-build/Cargo.toml:1`, and the Exception's own statement of it,
  `LICENSE-EXCEPTION.md:157`); the wrapper crate takes the same. A host that links the library unmodified and is not
  a Competing Product as section 1 of the Exception defines it is an Application under section 2
  (`LICENSE-EXCEPTION.md:54-79`). It must then carry SCE's copyright notices, the Exception and a reference to
  AGPL-3.0 in its documentation or its About screen, and keep the notices in any SCE source file it redistributes; it
  owes no Corresponding Source of itself or of the library, and its users' interaction over a network gives them no
  right under AGPL-3.0 section 13. A modified library, or a host that is a Competing Product, is under AGPL-3.0 in
  full unless it holds the SCE Commercial License (section 5, `LICENSE-EXCEPTION.md:116-132`). Beside SCE's, the
  binary carries the licences of what the library links: libxml2's MIT licence, whose copyright and permission notice
  go with every copy, and the licence of each Rust crate of the library's closure. `LICENSE-THIRD-PARTY.md` lists the
  C++ engine's dependencies and the visualizer's (`LICENSE-THIRD-PARTY.md:22-23`) and neither libxml2 nor the
  generator's crates; order step 9 adds them, and the library's package carries each text. The constant the C++ print
  embeds is Generated Output of `sce-codegen` under section 3, as every generated file is.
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
- **Speed and size are measured.** The library's size is measured (D12). No verdict of the profile depends on the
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
- **A codec the host implements, registered as a seam.** Rejected in D4: the read would decode with code the
  ahead-of-time run does not run, and C3 would compare the TTCN-3 binding with neither the document nor SCE's codec.
- **Codecs printed as code for the C++ print, and run as programs by the read alone.** Rejected for the reason the
  behaviour program is one (D4): equality would be the corpus's result rather than a property.
- **A compiler shipped with the host, compiling the C++ print at run time.** Rejected. The host has none, a toolchain
  is far larger than the library and different on each platform, and ADR 0097 section 7 already answers a consumer
  that cannot take a toolchain with a released package.
- **A remote service that builds and runs the suite.** Rejected. The device under test is the host's; a run must be
  where the device is, and offline.

## Consequences

- A suite drafted in the host runs at once, under the meaning a later build gives it, and the build's run is the same
  program on the same bytes, its codecs' reads and writes among them.
- The C++ lane of the profile stops printing a component as a statechart policy and a codec message type as a printed
  codec; its units become constants of the image, its machine is the shared walk with the evaluator, and its codecs
  are the codec walker over their programs. The C++ W3C lane is untouched by this record (it changes only by order
  step 1, ADR 0064 decision 8), and so is every printed codec outside the profile.
- The profile gains four dynamic errors (an unbounded macrostep never accepted, a cut, D6; the rounds of an instant,
  D7; a full queue, D8; an `error.execution` in a component, D9), two attributes (D7, D8), and refusals with new
  diagnostic codes, each with its appendix row in `docs/SCE_ACCEPTED_SUBSET.md` (`acceptance_doc_covers_every_code`).
- The TTCN-3 side must count the rounds of an instant and the length of a port queue, and stop at a dynamic error
  where it occurs, to agree under C3; this belongs to the downstream lane repository
  (`docs/SCE_TEST_PROFILE.md:873-880`) and waits on ADR 0091 order step 5 as C3 does.
- The C++ forge runtime gains a codec walker, and the Rust table lowering becomes a model neutral of the language with
  a Rust printer and an image emitter; what the Rust printer writes does not change.
- Two wire surfaces are added: the C header and the image.

## Amendment (2026-12-21): the C++ walk is the C11 engine's one body

Decided by the main session under the owner's standing rule for this line of records, at the landing of order step
1, before its measurement: what decides is the structure, and the measurement records what the structure costs.

**The decision.** ADR 0064 decision 8 for C++ is neither a second walk written in C++ nor the C11 engine's library
reached from C++. The procedures of the C11 engine (ADR 0224: the microstep, the general walk, the row walk, the
`<history>` and `<parallel>` procedures and isInFinalState) become one body, written once in headers under
`sce/engine/`, in a dialect both languages compile:

- The C11 engine's library `sce_c_engine` compiles each body once, as C, in the unit it was in, so a C11 image still
  links only the units its tables name (ADR 0224, the amendment of 2026-12-14).
- C++ reads the same bodies as `inline` procedures in the namespace `SCE::Engine`, so a C++ machine stays a header
  and its program links no C library, and the C++ reading's names never meet the C library's `extern "C"` names in
  a program that holds a machine of each language.
- Where the two languages spell a construct apart (a cast, a null pointer, a procedure's linkage, a procedure that
  does not return), the body names one macro that spells it for the language compiling it, as `sce/portability.h`
  spells an assertion. The C++ reading holds the rule set of ADR 0236 (D1): no C-style cast, a fixed-width integer,
  the result of a call used or cast to `void`.

The reasons, each of which the two other spellings fail:

1. **Zero Duplication.** One walk: Appendix D over the rows is written once for every engine that reads the rows. A
   C++ walk of its own would be a second text of the same procedures, which the C11 engine, the Rust runtime and it
   would then have to be held to by tests, where one text cannot disagree with itself.
2. **No C in a C++ consumer's build.** Reaching the C11 library from C++ would make every C++ consumer compile and link
   a C library: `enable_language(C)` in a CMake consumer, a C toolchain in every Bazel and embed consumer, and a
   generated C++ machine that is no longer a header. The one body keeps all three as they are.
3. **The rule set in the C++ reading.** The C++ reading is compiled in every unit that includes a machine, so it is a
   header of ADR 0236's closure and is held to its rules; a C library behind `extern "C"` would be held to none of
   them, and a second C++ walk would be held to them apart from the walk it duplicates.

**The measurement, taken on landing.** ADR 0064 decision 8 asks each backend's move for its own measurement, and
decision 7 says what it measures. For C++ the three figures are recorded in this record when the step lands, from
one probe program built at `-Os` on the build machines, before and after the step:

1. **What one more C++ machine costs:** the image with two generated C++ machines minus the image with one, in
   `.text` plus `.rodata`. Before the step a machine brings its own instance of `MicrostepAlgorithms`; after it,
   its rows and its behaviour.
2. **What the program pays once:** the `.text` of the symbols under `SCE::Engine`.
3. **The walk is not instantiated per machine:** no symbol under `SCE::Engine` carries a template argument. The
   procedures have no template parameter, so the check fails only if one is added.

**What closes.** Question 1. D4 holds as it stood: the read's components and the C++ print run on this walk.

## Order of work

Each step lands with its own acceptance.

0. This record, Proposed.
1. **ADR 0064 decision 8 for C++.** `MicrostepAlgorithms` walks the rows of `DocumentTables::of` for the C++ engines,
   and `render_cpp` prints them. Acceptance: the C++ W3C lane and every C++ run of the profile give the outcomes they
   give before the step; the C++ rows of every generatable document equal the C11 rows byte for byte; the step's own
   size measurement is recorded, as decision 8 asks.
2. **The rules both paths need, on every lane.** In `test_component::rules`: the refusal of D6 and the refusal of a
   bare `<sce:action>` (D5); the cut of D6, the round bound of D7, the capacity of D8 and the `error.execution` of D9
   as dynamic errors in each of the seven runtimes; `docs/SCE_TEST_PROFILE.md` amended where this record says.
   Acceptance: a refused fixture for each new code, refused by every lane with that code; a fixture and expected log
   for a full queue and for the round bound, held on all seven lanes; a fixture whose component raises
   `error.execution`, once by an operation on a received value past its type's bound in an `<assign>` and once in a
   `cond`, with a trace that delivers that value, whose expected log ends with the raising component's `verdict-set`
   with `error` and `test-case-ended` and holds no record of what the block would have done after the raise, held on
   all seven lanes; every other committed expected log unchanged.
3. **The traces of D10**, with their expected logs and the corpus test. Acceptance: all seven lanes pass them; the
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
6. **Codec programs in the image, and the C++ codec walker.** After ADR 0102 steps 2 and 5 (the codec message type,
   its record view, the trace's octets), and, for positional codecs, its step 8 with ADR 0100. The table lowering of
   `rust_table` as a model neutral of the language, with its Rust printer and the image's emitter of D3; the rows it
   lacks for CBOR, content-line and the positional forms it refuses today; the codec walker of D4 in the profile's C++
   runtime. Acceptance: every Rust tree is regenerated unchanged; for each codec of the forge conformance catalog that
   ADR 0102 admits as a message type, in all three encodings, the C++ walker's decode of every frame of the catalog's
   corpus gives the record view the Rust printed decode gives after its conversion (ADR 0102 section 2.2), its encode
   of that value gives the bytes the Rust printed encode gives, and each refused frame is refused with the same code;
   the corpus holds a positional codec with a number of variable length, a chain and a variant arm; two emissions of
   one codec's program are the same bytes; a codec ADR 0102 section 1.1 refuses is refused at the read with the same
   code.
7. **The C++ print is the image.** `sce-codegen generate` for C++ on the six kinds writes the image as a constant and
   the binding to the runtime of steps 5 and 6. Acceptance: every committed expected log holds on the C++ lane byte for
   byte, those of suites whose system ports carry a codec message type among them, with an `octets` trace holding a
   frame its codec refuses (`message-detected` with the frame's `octets`, which a receive any takes: ADR 0102, amendment
   of 2026-12-26); for each document the printed constant is the image step 4 emits.
8. **The library.** The crate of D1 with both entry points, its C header and the test that holds them together, the
   reader function and its root, the seams' registration, the diagnostics. Acceptance: a C++ program given only the
   library and the runtime reads `job_suite` from disk and runs it; for every fixture with a trace, the read run's log
   equals the C++ print's and the expected log byte for byte (D11), D10's traces, the `error.execution` fixture of
   step 2 (`error` on both paths, with one log) and the codec suites of step 7 among them; every refusal of D2, D5
   and D6 is given by the read with the code generation gives; the check-only entry, given each refused fixture alone,
   answers the same records with their `fix` and no image.
9. **The hermetic build, the release and the costs.** The vendor directory, the `rules_cc` target of libxml2, the
   Windows MSVC triple and the library target of D12; the library's package with SCE's notices, the Exception and
   the licence texts of libxml2 and of each crate it links, and their rows in `LICENSE-THIRD-PARTY.md`; the release
   pipeline building the library for both platforms with its provenance. Acceptance: on Linux x86_64 and on Windows
   x86_64 MSVC, the library target builds from a clean checkout of the source tree and its vendor directory, under
   Bazel, on a machine with no network and no libxml2 of its own (no pkg-config entry, no vcpkg port); the package
   holds each notice D12 names; the library's stripped size on each platform is recorded in this record.

## Acceptance

Accepted when the four completion conditions hold as order step 8 states them, the safety conditions hold as D2 and
D5 to D9 state them on every lane, the codec message types of the consumer's second claim run as order steps 6 to 8
state, and the library builds as order step 9 states, with its size on each platform recorded.

## Questions

1. **The spelling of the C++ walk.** Closed by the amendment of 2026-12-21: the C11 engine's one body of procedures,
   which C and C++ both compile, with the measurement that amendment names taken on landing.
2. **Whether an image is Generated Output.** Section 3 of the Exception covers what a Tool produces, and section 1
   names as Tools `sce-codegen` and the authoring tools (`LICENSE-EXCEPTION.md:17-52`). The library is the generator
   but is named by neither. A host that makes images and runs them conveys none and needs section 2 alone; a host that
   conveyed an image it made would need section 3. Whether the library is a Tool is the copyright holder's to state,
   in the Exception's text; this record does not amend it.
3. **One derivation of a positional record.** The consumer's second claim asks that the positional record view (ADR
   0102 section 4.4) and the record a link hands a machine (ADR 0111, `sce-build/src/forge/link_coupling.rs`) be
   one derivation. That is ADR 0102 step 8's to decide; this record requires only that the image derive nothing of its
   own (D3).
