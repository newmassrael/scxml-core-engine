# ADR 0238 — A deployment is a target assembled from its declaration, a seam reaches a machine only through its generated interface, and the build holds a verdict of every body and premise

- Status: Accepted (2026-12-17), under the owner's standing instruction to decide by the textbook without asking
  (2026-12-11). Written for request E19 of a downstream consumer (2026-12-17), and with ADR 0237 as one decision: the
  rules a consumer builds with are the rules this repository builds with.
- Builds on: ADR 0107, 0109, 0112, 0113, 0114 and 0182 (the parts of a server); ADR 0169 D4, D6, D8, D10, D11 and D14
  (exemptions, the discharge cache, the trusted base, havoc seams, thinness, the downstream checker); ADR 0170 D2, D5
  and D6 (a seam's interface, the completeness condition, the one judge); ADR 0212 (a standard seam of the host); ADR
  0214 (a property of a deployment); ADR 0226 (a judgement addressed by unit); ADR 0237 (the build graph is Bazel's).
- Amends, as the steps below land: `docs/SCE_SERVER_DEPLOY.md` ("SCE builds no server program", step 7), with ADR 0107
  D10's suite and `docs/SCE_HOST_FEATURES.md` section 9, where they said the same; ADR 0237 Q3's last bullet, for a
  consumer that builds Rust (D5); `docs/SCE_SEAMS.md` section 6.4 (step 1, with this record) and sections 6.1 and 6.3
  (step 2); ADR 0114 D1 and D6, an entry a machine says of another system's thing (step 8).
- Amended by: ADR 0249 (step 8, item 15): the deployment says that the tables of a machine are kept by their rows, and
  names none.
- Built: step 1 with this record (2026-12-17); step 2 on 2026-12-24 ("Decided while building step 2"); step 3 on
  2026-12-24 ("Decided while building step 3"), its repository rules held without Bazel and run by none yet; step 7 on
  2026-12-25 ("Decided while building step 7"), before steps 4 to 6, which waited for ADR 0237 step (b); step 4 on
  2026-12-28 ("Decided while building step 4"); the first landing of step 5 on 2026-12-28 ("Decided while building step
  5"). Step 8 is decided ("Decided while building step 8", 2026-12-26), which amends D4, and not built.

## Context

### What was asked

Every seam is to be judged by SCE as holding no logic, as a property of the structure and not as a rule people keep,
in three layers: (1) no server program written by hand: the whole server (the pools over one store with their
`Queues`, `Pool::read_queues`, the `https` binding, the clock and follow loops, the writer of a stream) generated from
`deploy.yaml`, the application supplying seam bodies and configuration alone; (2) a seam reaches a machine only
through the interface its seam document generates (ADR 0170 D2), so an undeclared seam does not compile; (3) the build
refuses a deployment while any seam implementation lacks a verdict of `formal seams` for its current digests, or any
host operation is a premise no one judged. Beside them: a stream's writer that is no hand code (an inbound endpoint,
SCIM 2.0 of RFC 7643 and RFC 7644, into an observed stream), and question 4: whether ADR 0169 D11 runs on a deployment
today, and how a consumer runs it. A hand-written host held by a lint or a hook is explicitly not wanted. The consumer
builds with Bazel, so its three layers are edges of its build graph.

### What the tree holds, read at `5b806e6bb01`

- **The judge of seams** (`sce-codegen formal seams`, `sce-build/src/formal/seams.rs`) proves each body a seams
  manifest declares with Kani, Verus or CBMC, and keeps a body whose every verdict held in the discharge cache under the
  digests of what it read (ADR 0169 D6). Beside the bodies it lists the premises no seam covers in the statecharts the
  manifest names: an `<sce:action>` of a statechart that imports no seam, a host-run `<invoke>` of another type than
  `sce:seam`, a seam imported with no implementation declared, and every C11 body as called from one context at a time.
  A premise is listed and never refused. The judge reads a Git work tree (`git ls-files` for the files a body is built
  from and for the seam documents), and the tools it runs are installed beside it by `formal install`, outside any
  declaration of its inputs.
- **The server program is the deployment's.** `docs/SCE_SERVER_DEPLOY.md` section 1 lists seventeen things "the program
  supplies" (the machine and its peer table to `Pool::new`, the store opened and sealed, `Pool::over_store` with one
  `Queues` per store, `Pool::follow_from`, the key-encryption key, the authenticator, the signing key, the
  certificates, the clock loop, the checkpoint each exchange waits for, the reference host with its stores and
  transport, the audit passes, the named bounds, the metrics adapter), and section 0 says "SCE builds the parts of a
  server ... it builds no server program". No part of SCE calls `JournalStore::observe`: an observed stream's adapter
  is the application's.
- **A seam's interface** (ADR 0170 D2): a statechart that imports a seam calls it through a `<Seam>Caller` its host
  answers in `<Machine>Seams`, so a machine names no seam it did not import. What stands around the machine (the
  program) is hand code, and can call anything a crate it depends on exports.
- **The consumer's Bazel channel** (`scripts/sce_repo.bzl`, `scripts/sce_codegen.bzl`; ADR 0111, the amendment of
  2026-12-08): `sce_local_repository` gives the C and C++ tiers, `sce_codegen_plan` asks the generator at fetch what
  a generation writes, and `sce_generated_library` compiles `c11` or `cpp` and refuses every other language. There is
  no Rust lane, and the consumer's server must be Rust (`_x.principal`, subscriptions and views are served by the Rust
  host core alone).
- **This repository's own Bazel module** is ADR 0237 step (b), in the landing queue and not on `main` when this is
  written: `MODULE.bazel`, one crate_universe hub read from `Cargo.lock`, the generator as a target, and
  `rust_library` targets of the twelve local crates it links, the Rust runtime and the forge runtime among them.

### Question 4: does ADR 0169 D11 run on a deployment today

No. What is built, and what is not:

- **The havoc is built for one machine.** The model `sce-codegen model` writes of a statechart that calls a seam takes,
  at each call, any outcome the operation's contract allows (`sce-build/src/formal/document_model/seam_calls.rs`), under
  the part `SeamsKeepContracts`, and a host feature's invocation is the call of the standard seam that states it
  (`docs/SCE_SEAMS.md` section 7). A run of TLC over that module, declared in a models manifest with a configuration
  written by hand, judges the machine's invariants under every seam that keeps its contract, and a run without the part
  shows what they rest on: `docs/formal/Door.cfg` and `Door_without_contracts.cfg`, judged by
  `sce-codegen formal models --manifest docs/formal/models.json --only Door`. That is D11's definition decided for one
  machine.
- **A properties document cannot judge such a machine, alone or in a deployment.** `sce-codegen formal properties`,
  the judge of a properties document and of a deployment's product (ADR 0214 D6 to D8), refuses a machine with a state
  that calls a seam (`sce-build/src/formal/properties.rs`, `formal/no-translation`: the scenarios of a properties
  document replay the inputs they give, and no seam answers them; ADR 0170, the amendment in order step 8, item 6). No
  fixture of `sce-build/tests/fixtures/formal_properties` has a member that calls a seam. A deployment whose machines
  call seams therefore has no properties judgement at all.
- **The diagnosis `formal/seam-decision` is not built** (ADR 0169 order step 11): no code and no diagnostic code; a
  violation that needs a seam to choose a value would be reported as a violation of the document.
- **What the model refuses by name** stands (`docs/SCE_SEAMS.md` section 7): an `<sce:action>` of a statechart that
  imports a seam, a host-run `<invoke>` of a feature no standard seam states or that writes `src`, `namelist`,
  `<content>` or `idlocation`, a parameter, result or field that is a list, a map or a set, among others.
- **How a consumer runs what is built:** for each machine that calls seams, `sce-codegen model <chart> --module <M>
  --flat --assumptions`, a configuration that gives `SeamsKeepContracts = TRUE` and checks the invariants it claims,
  one without it, both declared in its models manifest, and `sce-codegen formal models --manifest <file> --only <M>`;
  for a deployment whose machines call no seam, a properties document and an exploration with
  `<sce:deployment src="deploy.yaml">`, and `sce-codegen formal properties --properties <P> --exploration <E>`. No gate
  runs either for a consumer; its own landing gate is the place (ADR 0169 D14). D6 below makes it a test of the
  deployment's target once the properties judge takes a seam's answers.

## The textbook structure

- **A composition root, generated.** An application's object graph is assembled in one place, the composition root,
  and nowhere else (Seemann, "Dependency Injection in .NET", 2011; Seemann and van Deursen, "Dependency Injection
  Principles, Practices, and Patterns", 2019). Where every edge of that graph is a function of a declaration, the root
  is generated from the declaration, as a build system generates an action graph from BUILD files: the program is then
  configuration, and the only code an application writes is what the declaration cannot say.
- **Mechanism and policy apart** (Levin, Cohen, Corwin, Pollack and Wulf, "Policy/mechanism separation in Hydra", SOSP
  1975). The host core (pools, store, queues, binding, loops) is mechanism and SCE's; `deploy.yaml` and the values the
  program is started with are policy; a decision the policy cannot state is a document (proved) or a seam body (judged),
  never a hook of hand code in the mechanism.
- **Capabilities.** A component acts only on the references it is given (Dennis and Van Horn, "Programming semantics
  for multiprogrammed computations", CACM 1966; Miller, "Robust Composition", 2006). The interface a seam document
  generates is the one reference a machine holds to a body; a module system that hides everything else enforces it
  (Parnas, "On the criteria to be used in decomposing systems into modules", CACM 1972). In a build graph, a target's
  visibility is that module system across packages.
- **A verification result is a build artefact keyed by its inputs.** A build that keys an action by the digests of its
  declared inputs keeps its result as a constructive trace and answers it again without running it while no input
  moved (Mokhov, Mitchell and Peyton Jones, "Build Systems a la Carte", ICFP 2018). Who may write the cache is who
  attests the result: in-toto records a step's materials and products by digest and the functionary that signed them
  (Torres-Arias et al., USENIX Security 2019), SLSA's provenance is the same statement for a build, and reproducible
  builds let anyone recompute it. Proof-carrying code (Necula, POPL 1997) is the ancestor: the consumer checks a
  certificate rather than trusting the producer. A sandbox that shows an action only its declared inputs makes the key
  complete by construction.
- **Assumptions explicit and counted.** What a verdict rests on and did not prove is named, local, reasoned and counted
  (ADR 0169 D4 and D8), so the trusted base is a list a reviewer reads, not a silence.
- **A reader generated from a description of the data** (Fisher and Gruber, "PADS", PLDI 2005): no hand code branches
  on the input's bytes, and a protocol's behaviour is a machine, proved like any other.

## Decision

### D1. A deployment is a target, and its server program is generated from its declaration

- A deployment is one target of the build graph, declared by a rule (`sce_deployment`, the name fixed with step 7) over
  its `deploy.yaml`, its documents and the body targets of its seams. The generator writes the composition root of
  the server from the declaration (`sce-codegen generate --deploy deploy.yaml -l rust` with the option step 7 names),
  and the target compiles it as a `rust_binary` with the generated machines, the Rust host core and the bodies.
- The composition root holds every row of `docs/SCE_SERVER_DEPLOY.md` section 1, each a function of the declaration:
  the store opened and sealed under its key ring, one handle per machine; each pool by `Pool::new`, given every part its
  store keeps (ADR 0107, D3), the one `Queues` of that store and its journal among them; the
  `https` server with its authenticator, signing key and TLS; the clock loop (`due`, `renew_leases`, `evict_idle`,
  `tick`, `expire`, `end_members`, `follow`, `read_queues`, sleeping until `next_wake_ms`, and the watcher of
  `Queues::watch`); the reference host with its stores, transport, destination policy and named bounds; the metrics
  adapter and health; the orderly stop.
- A row that needs a value no key of `deploy.yaml` holds (the lease owner and its timings, the files of the
  certificates and of the key-encryption key, the hosts a destination policy allows) gets a key, or is a value of the
  configuration file the generated program reads once at start, typed by a schema the generator writes: values, never
  code. A row that needs a decision (an authenticator check no built-in kind makes, a destination policy beyond a list)
  is a standard seam with a body, judged as every body is (D3), never a hook.
- The application supplies the bodies of its seams, each a library target, and configuration. The server target's
  sources are generated, and its dependencies are what the rule derives: the machines, the host core and the bodies the
  deployment names by seam. The host core's crates stay public libraries, so a program written by hand can still be
  built outside the rule; it is then no deployment of this rule, and a consumer whose structure is the rule has none.

### D2. A seam reaches a machine only through the interface its document generates

- The Rust lane of `sce_generated_library` (D5) makes a seam document's generation a library of its interface (the
  operations' trait, the checked caller, the world's trait) and a statechart's generation a library of its machine,
  whose dependencies are the runtime and the interfaces of the seams it imports, as the generator's plan names them.
  No dependency of a generated target is written by hand.
- A body is a library whose visibility is the deployment that names it and the verdict of D3, and a machine's library
  is visible to its deployment alone. Hand code then has no edge to a machine but through the generated server, and a
  machine has no edge to a body but through the caller of a seam it imports: an undeclared seam has no interface
  target, so a call of it has nothing to compile against.
- What a body's code calls inside the dependencies it may have is not a build edge. It is the judge's: the rule of ADR
  0170 D5 refuses a body that calls outside its world, and the downstream checker of ADR 0169 D14 (`formal allowlist`)
  refuses a body that names what the generator did not write. Both run inside the verdict of D3, so the structure holds
  them too.

### D3. The build holds a verdict of every body and every premise

- **The verdict is an action of the graph.** A rule (`sce_seam_verdict`) runs `sce-codegen formal seams` over exactly
  the inputs the judge reads: the seams manifest, each seam document and what it imports, each body's sources and lock,
  the statecharts and their fragments, the toolchain pins and the tools by their digests, and the generator. Its output
  is the judgement's record. The action's key is the digest of those inputs, so an unchanged set is answered from the
  cache and a moved digest is a judgement made again; the cache is written only by the site's executors (ADR 0237 D5),
  which is the attestation ADR 0169 D6 asks of a record. No second record is kept beside the graph: a file the build
  reads by a key of its own would be a second key of the same fact.
  *Amended 2026-12-28 ("Decided while building step 4", item 1)*: the verdict is one action for each body and one for
  the declaration, and not one for the manifest.
- **The deployment carries it as a validation.** The deployment's target holds the verdict in its validation output
  group (Bazel's `_validation`), so a build of the server runs it and fails with it, and a verdict that moves recompiles
  nothing.
- **A premise is refused unless it is named.** The rule runs the judge with `--refuse-premises`: each premise no seam
  covers refuses the judgement (`formal/premise-unjudged`, exit 1), every one named, before any tool is admitted,
  unless the manifest's `assumed` names it with its reason. An assumption names its premise by what it is (the act,
  the invocation's type or the seam a statechart imports, or the C11 body), is listed beside every verdict, and is
  refused as `formal/declaration` when it names no premise the judge finds. Without the option, as this repository's
  gate runs it, the judge lists premises as before: refusal is the deployment's policy, listing the judge's mechanism.
- **The judge names its own inputs.** `formal seams` lists each implementation as a unit with every file it reads and
  the key of that, in the shape of ADR 0226's unit list, and the rule declares the action's inputs from that list when
  the repository is fetched, as `sce_codegen_plan` declares a generation's from the generator's answer. A file the
  judge reads that the declaration lacks is refused there.
- **The judge reads no Git.** In a sandbox the declared inputs are the tree: the files a body is built from and the seam
  documents are read from the root it is given, not from `git ls-files`.
- **The host's features.** Their bodies are the reference host's and are judged nowhere yet (`docs/SCE_SEAMS.md` section
  9). Until SCE proves them in its own seams manifest, and a deployment's verdict takes that verdict by its digest as a
  models manifest takes an import (ADR 0220), a deployment that calls one names it in `assumed`, with its reason.
- **Who holds the list to shrink.** The landing judge of the repository that holds the manifest refuses an assumption
  its base did not have, as it refuses a grandfather entry (ADR 0169 D9); the build has no base to compare with.

### D4. A stream's writer is generated: an inbound binding

- `deploy.yaml` declares an inbound endpoint of an observed stream, its protocol and its path, served by the host
  core's `https` binding (mechanism).
- The protocol is a document of the standard library: SCIM 2.0's resources (RFC 7643: the core schema, `User` and
  `Group`, an enterprise extension) are records of a schema document, read from a request by the reader the generator
  writes of it, and its operations (RFC 7644: create, replace, patch, delete, `ETag` and `If-Match`, its error
  responses) are a statechart whose transitions append the observed facts through the journal's observe operation. No
  body branches on the input; a protocol SCE does not ship is a document the deployment writes in the same form.
- The id an observation is appended under is the resource's id and version, so a request the client repeats appends
  once (ADR 0114, D6).
- *Amended 2026-12-26 ("Decided while building step 8")*: an observation is identified by the thing it is about and the
  version of the resource whose change said it, since one version says several facts (item 5); a request's body is read as
  its nodes and not as a record of a schema (item 3); and what the endpoint is bound over is a transport of its own beside
  `https` (item 2).

### D5. One set of rules for this repository and its consumers

- The rules (`sce_generated_library` with a Rust lane, `sce_seam_verdict`, `sce_deployment`) are written once, in
  this repository's Bazel module, and its own targets use them (ADR 0237 D1).
- A consumer that builds Rust takes SCE as a Bazel module (`bazel_dep` with `local_path_override` or
  `archive_override`): the runtime and host-core crates are then the module's own `rust_library` targets, their
  external crates resolved by the module's own crate_universe hub, which takes a name of the module's own so no
  consumer's hub can shadow it. The generator is a target of the same build (ADR 0237 D2), so a consumer's
  generations run the generator its build builds, and their outputs are named from the document list (ADR 0237 Q3).
- The repository-rule channel (`sce_local_repository`, `sce_codegen_plan`) stays as it is for a C and C++ consumer,
  and gains no Rust lane: a repository rule cannot give the crates a module's resolution, and the other way, a second
  copy of every `BUILD` file written by `sce_repo.bzl`, is the duplication ADR 0237 D6 exists to hold apart.

### D6. A deployment's properties under havoc seams are a test of its target

- ADR 0169 D11 is decided per deployment by `formal properties` over the deployment's properties and exploration
  documents, run as a test of its target and cached as one. It waits for two things: the properties judge taking a
  machine that calls a seam (a scenario carries each seam's answers, which a lane replays through the seam's simulated
  world, `docs/SCE_SEAMS.md` section 8), and the diagnosis `formal/seam-decision` (ADR 0169 order step 11).

## Order of work

Each step lands with the test that is red without it.

1. **Premises refused at a deployment's request, and assumptions named** (D3, third bullet). `formal seams
   --refuse-premises`, the manifest's `assumed`, `formal/premise-unjudged`. *Accepted when*: with the option, a
   manifest whose statecharts hold a premise no assumption names exits 1 with `formal/premise-unjudged` naming each,
   before any tool is admitted; an assumption with its reason admits its premise and is listed with it; an assumption
   that names no premise is `formal/declaration`; without the option every premise is listed and none refused, as
   before. Tests: the unit tests of `sce-build/src/formal/seams/premises.rs` and three cases of
   `sce-build/tests/formal_judge.rs`.
2. **The judge over declared inputs** (D3, fourth and fifth bullets). The unit list of `formal seams`, and a judgement
   of a root that is no Git work tree. *Accepted when*: the unit list of `docs/formal/seams.json` names every file a
   judgement reads (held by a run that traces what the judge reads, as a plan's `--reads` is held), each unit's key
   moves when one of its files moves and only then, and the judge reaches the same verdicts in a copy of the declared
   files with no `.git`.
   Tests: the unit tests of `sce-build/src/formal/seams.rs` and `sce-build/src/formal/seams/inputs.rs`,
   `a_copy_of_the_files_the_units_of_the_seams_name_is_judged_as_this_tree_is` of `sce-build/tests/formal_judge.rs`, and
   `the_seams_lane_is_started_by_every_file_a_judgement_reads` of `sce-build/tests/workflow_trigger_coverage.rs`.
3. **The tools as inputs, and the list that only shrinks** (D3, sixth and seventh bullets). A repository rule installs
   Kani, CBMC and Verus by the digests `toolchain.json` pins, through `formal install`'s one implementation; the landing
   judge refuses an assumption its base did not have. *Accepted when*: a verdict action runs with no tool outside its
   declared inputs, and a candidate that adds an assumption is refused naming it.
   Tests: `a_verdict_is_reached_with_nothing_the_run_does_not_declare`,
   `an_input_a_run_does_not_declare_is_named_and_nothing_is_judged` and, by the pinned tools in the gate
   `formal-seams`, `the_pinned_tools_reach_a_verdict_with_nothing_the_run_does_not_declare` of
   `sce-build/tests/formal_judge.rs`; the unit tests of `sce-build/src/formal/tools.rs`,
   `sce-build/src/formal/seams/packages.rs` and `sce-build/src/formal/isolation.rs`; and
   `sce-build/tests/the_seam_tools_repository_is_made_by_the_one_installer.rs`.
4. **The verdict as an action** (D3, first and second bullets), once ADR 0237 step (b) is on `main`. *Accepted when*: in
   a Bazel fixture deployment, a body edited so that a harness fails fails `bazel build` of the server; the same tree
   built again runs no verdict action (the execution log); a premise no assumption names fails the build naming it.
   Tests: the part `deployment` of the gate `formal-seams`, which builds and edits `tests/seam_deployment`;
   `sce-build/tests/a_deployments_verdict_is_given_what_its_units_name.rs`; and
   `a_body_is_judged_alone_and_the_declaration_apart_from_it` of `sce-build/tests/formal_judge.rs` with the unit tests
   of `--alone` and `--apart`.
5. **The Rust lane and SCE as a module** (D2 first bullet, D5). *Accepted when*: `tests/bazel_consumer` holds a Rust
   consumer that builds, through `bazel_dep` and `local_path_override`, a generated machine calling a seam over a
   body, and `scripts/smoke_bazel_consumer.sh` builds and runs it; the C and C++ consumers build unchanged.
   Tests: the part `rust` of that smoke, which the gate `bazel-trees` runs;
   `sce-build/tests/a_rust_library_of_a_document_is_what_the_generator_writes.rs`.
6. **Visibility** (D2, second bullet). *Accepted when*: a fixture target written by hand that depends on a machine's or
   on a body's target fails analysis on its visibility, and a statechart that calls an undeclared seam fails to build.
   Tests: the part `rust` of `scripts/smoke_bazel_consumer.sh`, which adds the targets of
   `tests/bazel_consumer/rust/refused.BUILD` to the consumer's package and has Bazel refuse each for its reason;
   `the_smoke_has_refused_what_no_target_may_name` and `a_statechart_whose_seam_is_not_declared_is_refused` of
   `sce-build/tests/a_rust_library_of_a_document_is_what_the_generator_writes.rs`.
7. **The composition root** (D1). *Accepted when*: the suite of `tests/server` runs against the server program generated
   from its `deploy.yaml` with the same tests and counts as against the program written there by hand, which is then
   removed; every row of `docs/SCE_SERVER_DEPLOY.md` section 1 says which key or value of the declaration gives it; and
   that document's "builds no server program" is amended.
   Tests: the suite of `tests/server`, whose every server process is a program generated from
   `tests/server/deployments`, with `a_server_of_every_part_opens_again_on_what_it_sealed` and
   `the_configuration_schema_and_its_reader_agree` beside what it held before and the kit of ADR 0112 D4 grown by
   `a_delayed_send_is_made_at_its_due_and_never_before`;
   `sce-build/tests/a_server_program_is_generated_for_its_deployment.rs`; and the unit tests of
   `sce-build/src/mesh/server_program.rs` and of `backends/rust/server`.
8. **The inbound binding** (D4). *Accepted when*: create, replace, patch, delete and the `ETag` precondition of RFC
   7644 pass against a generated server, each a scenario; a repeated request appends one observation; the fixture
   deployment holds no code but configuration. In four landings, each with what it is accepted by ("Decided while building
   step 8", item 16).
9. **A deployment's properties under havoc seams** (D6), after ADR 0169 order step 11. *Accepted when*: a fixture
   deployment whose property holds only when a seam answers one value is reported `formal/seam-decision` naming the
   seam, the call and the value; with the decision moved into a document it holds; and it runs as a test of the
   deployment's target.

## Decided while building step 2 (2026-12-24)

1. **One account of what a judgement reads.** `sce-build/src/formal/seams/inputs.rs` computes the files of an
   implementation once, and that account is the unit's inputs in the list, the directory the unit is judged in, and the
   sources of the key its discharge is kept under. The three cannot disagree, as ADR 0226 D3 has it for a models
   manifest. The line and its key are written by the one writer of ADR 0226 (`formal/units.rs`); the scheme word stays,
   since its definition gained a kind and no field changed what it means.
2. **`--list-units`, beside `--list`.** `--list` already answers another question, which seam documents the tree holds
   and which have no implementation, in a text ADR 0169 D14's checker reads. The unit list has its own option, and
   prints ADR 0226's line: the declaration first, then each implementation, of kind `implementation` and weight one for
   the body and one for each mutant. Limits a run gives an implementation that names none are what it is judged at, so
   they are part of its entry.
3. **The root is given and never found.** `--root` is the directory every path of the manifest is from, the current
   directory when absent. Git is asked nothing, neither for the root nor for a list of files. A path that leads out of
   the root (a dependency's, a `#[path]`, an `include_str!`) is a problem of the declaration, because no list from the
   root can name it.
4. **A judgement runs over a directory that holds the unit's files and no other.** What the generator reads of a
   document is traced as it reads (`query::reads_of`, the trace a plan's `--reads` is written from), and a read the unit
   lacks refuses the judgement. What Kani, Verus and CBMC read cannot be traced from the generator, so it is confined:
   the directory holds copies of the declared files, and a file the declaration lacks is not there, so the body does not
   build. Links to the tree would have let such a read through.
5. **What a Rust body is built from is read from the manifests, not asked of cargo.** The list is wanted where no tool
   is installed (when a repository is fetched), and `cargo metadata` needs one and a resolved registry. The account follows
   every dependency by a path, of every kind, target and feature, what a workspace, a patch or cargo's configuration
   puts in its place, and what a source names outside its package. It takes the package whole and every optional
   dependency, so it may name a file a build does not read and never lacks one; the test holds that against rustc's
   own record of what it read. A package of a registry is held by its checksum in `Cargo.lock`; its sources become
   declared inputs with the tools, in step 3.
6. **The copy's workspace lists the packages the body is built from.** Cargo reads the manifest of every member, so the
   workspace's own list would have made each member's manifest an input of every body. The copy of the root manifest
   names the members that are in the account and leaves the rest of the file as it is; the key holds the file as the
   tree has it.
7. **A C11 body reads whole directories.** Its unit holds every file of the body's own directory and of each `include`
   directory, since which header a name reaches is the preprocessor's answer and a header added earlier in the search
   order changes it. An `include` directory that holds no file is refused.
8. **A discharge key names no place.** The key of a C11 body held the path of the directory it was judged in, which is
   another on each run, so its discharge was never found again; and a seam's documents were named by where the checkout
   stands. Both are named from the root now. Every discharge kept before is judged once more.
9. **What is left of the acceptance to the gate.** The named tests hold the reads, the keys and the judgement up to the
   first tool. That Kani, Verus and CBMC say of the copy what they say of the tree is shown by running the judge in
   both, with the tools installed.

## Decided while building step 3 (2026-12-24)

1. **A run says where its tools are, and is then given nothing else.** `formal seams --tools <DIR>` is the judge an
   action runs. It looks for a tool in that directory alone, and each run of one is given closed surroundings: none of
   the caller's variables, a fixed search path, and a home, a cargo home and a directory for what is written aside that
   are the judgement's own (`sce-build/src/formal/tools.rs`). A sandbox is not enough by itself: Bazel's shows an action
   the machine's file system beside its inputs, so a judge that looked in `~/.local` would find a tool there and key
   nothing by it. Without the option the judge is a person's, and its tools are the account's, as before.
2. **What stays the machine's is named: the platform of the action.** The kernel, the C library, the shell that bounds a
   run, and the C compiler CBMC preprocesses with and rustc links with, found where a platform keeps its programs
   (`/usr/local/bin`, `/usr/bin`, `/bin`) and never on the caller's path. No pin holds them today, for the gate or for
   an action. They are the image an action runs in, whose digest is a part of the action's key under remote execution
   (ADR 0237, D3 and step (h)); on a local executor they are the machine's, as they are for every C++ action.
3. **One layout, so one installer, and nothing of it changed.** The directory is laid out as `~/.local` is. The
   repository rule (`sce_seam_tools`, `tools/bazel/seam_tools.bzl`) gives `install_tool.sh`, the script `formal install`
   carries, the repository as its home, so the link by which Kani finds its Rust leads into the repository; the Rust
   releases are `scripts/install_rust.sh`'s, as a build machine's are. The rule runs the scripts from the tree and not
   `formal install`, since a repository rule cannot ask for a target of its own build. The judge refuses a Kani whose
   link leads to a release the directory does not hold.
4. **A package of a registry is one input, its archive.** `--crates <DIR>` names the directory of the archives,
   `<name>-<version>.crate` as the registry serves each and cargo keeps it, and the checksum the workspace's lock holds
   admits it, as a pin's digest admits a tool. The crate hub, which this record named, is not what a judgement reads:
   cargo resolves a body for every platform and reads the manifest of each package it resolves, `windows-sys` among
   them, and the hub holds the packages of the platforms the module builds for. Nor are unpacked packages: a package may
   hold a build file, which hides its directory from a glob, or a file whose name no label spells (`libxml`, in this
   workspace's lock, holds one). The judge unpacks what the unit names, with the two crates cargo itself packs and
   unpacks by, in the `cli` feature alone, so no build script that links `sce-build` builds them.
5. **The list names each package of a unit.** A line of `--list-units` has `packages`: every one the lock resolves for
   the body, of every kind and platform, with its source and checksum. The key is unmoved, since the lock is an input. A
   body that takes a package of a registry in a tree with no lock had a key of nothing it was built from, and is refused
   as `formal/declaration`. Only the packages a unit names are laid out for its body, so one the account lacks is not
   there for cargo to find, as item 4 of step 2 has it for a file.
6. **A declared run reads no discharge kept on the machine and keeps none.** The cache of ADR 0169 D6 is no input the
   action declares; the graph's own cache answers an unchanged judgement (D3, first bullet).
7. **A configuration of cargo's above the judgement's directory is refused.** Cargo reads one in every directory above
   the one it runs in, and no option stops it at the tree's root.
8. **The landing judge of the list is `formal isolation`.** It is handed the candidate's commits at every landing that
   touches `docs/formal`, by the gate a push cannot skip, where the judge of seams, which needs the tools, runs after a
   landing. It compares the manifest at the head of the range with the one where the range's commits leave the base,
   reads both from Git and never from the tree, prints both counts, and refuses each new assumption by name
   (`formal/assumption-grew`). A consumer's landing gate runs the same command.
9. **No reason lets an assumption in.** ADR 0169 D9 lets the commit that introduces a kind of obligation add entries of
   that kind. The kinds of premise are fixed in the judge, so there is no such commit yet; the change that teaches the
   judge a new kind decides what a repository that then finds premises of it may add. A manifest a range introduces is
   its first list. An assumption is its premise, so a reworded reason is no new one, and the same premise of a renamed
   statechart is, as an entry of the grandfather list is.
10. **What is left of the acceptance to the gate.** The named tests run the whole judge over stand-ins for the tools,
    the cargo among them real, with every tool of the caller a decoy. That Kani, Verus and CBMC need nothing more is the
    gate `formal-seams`'s to show, which has the pinned Bazel make `sce_seam_tools` and judges two bodies by it.
11. **What step 4 meets.** The packages repository holds every archive of the lock, since a rule that asks for a unit's
    own needs the generator while it fetches, and in this module the generator is a target. A consumer that has a built
    one can ask it, as `sce_codegen_plan` does; step 4 decides which of the two an action of this module declares.

## Decided while building step 4 (2026-12-28)

1. **One action for each body, and one for the declaration.** D3 had one action over the whole manifest, so an edit of
   one body, or of a word of another body's entry, would have proved every body again, and a proof is minutes. The units
   `--list-units` prints are already what a judgement divides into (ADR 0226), so each is an action of its own.
   `formal seams --alone <unit>` writes the manifest of one implementation: the version and its entry, and nothing of
   how the whole is spelled. A cheap action makes it, and the one that proves the body reads that text and not the
   manifest, so an edit of another entry ends at a text that did not change (early cutoff, as ADR 0237 D2 has it for a
   generation). `formal seams --apart <unit>...` judges what is left: the declaration, and the premises with
   `--refuse-premises`. It admits no tool and reads the files the declaration's unit names. So a directory a C11 body
   searches for its headers is no longer judged with the declaration, whose unit names no file of it: that it is there
   and holds a file is judged with the body, whose unit names each.
2. **No body is left with no action.** A build that names its bodies by hand can leave one out. The run of the
   declaration is therefore told every body judged apart, and refuses the manifest (`formal/declaration`) where one of
   its implementations is not among them, or a name is no implementation's.
3. **What an action declares is written in the build, and the judge holds it** (item 11 of step 3). Of the two ways that
   item left, neither is taken. Asking the generator while a repository is fetched needs a built one, and in this
   module, as in a consumer's by D5, the generator is a target of the same build. Declaring every archive of the lock
   would give each proof hundreds of files it does not read. A body's target names its files and its packages, and what
   it leaves out is not there: the judge names it and reaches no verdict. What it names and the judge does not read
   costs a proof that was not needed, and is held to the judge's own list by a test.
4. **An action makes the root of its judgement.** A manifest names files that are written, files the build generates
   and headers of SCE's own module, which a build keeps in three places. The action lays each at its path in the
   repository that holds it, in a directory of its own, and that is the root. So one manifest is read alike in a
   checkout, in a consumer's build and in a copy, and names SCE's headers by their path in SCE. Two files that would
   stand at one place are refused when the build is analysed.
5. **A proof asks the machine for the memory it may use.** `--memory auto` is all of the machine, which is right for one
   judge and wrong for an action that runs beside others. The bound is one number of the rules, 8 GiB, over the 7.5 GB
   the judge of this repository's bodies was measured at, given to the checker and reserved by the action alike.
6. **The fixture is a module, and the edit is an edit.** `tests/seam_deployment` is a module that takes `sce` as a
   consumer's does (D5), and SCE's module takes it as a development dependency, which no module that takes SCE sees. The
   gate builds a copy of it by `--override_module`, changes the copy's files as an author would and builds again, so
   what is judged is a build after an edit and no variant written for the test. Its program is written by hand until
   step 5 gives the Rust lane, and its bodies take no package: an attribute that gives a proof its archives comes with
   the first body that needs one.

## Decided while building step 5 (2026-12-28)

In two landings. The first is the Rust lane, SCE as a module and the consumer the step is accepted by. The second is
`sce_deployment` over `orchestrate --server` (item 1 of step 7), with the host core's crates as targets.

1. **One crate for each document, and a unit is compiled once.** A generated unit names one it imports as its sibling
   (`super::dispenser`), which is one crate for a whole set of documents, and D2 asks for a library of each. So a crate
   gives its unit as a module of its root and re-exports there the modules of every crate it imports: `super` finds the
   sibling, and the seam's trait is one type in the machine, in the body and in the program. A machine that is edited
   compiles alone.
2. **A body names its interface as the judge reads it.** The judge is given the body's sources and the generated unit in
   one crate, `crate::generated::<seam>`. The build writes that module as a re-export of the interface's crate, so one
   source is what is proved and what runs, and no `cfg` tells the two apart.
3. **A library has no visibility to give.** The rules are symbolic macros of the module, whose targets are visible to
   the macros of the package that defines them and to no BUILD file, the one that calls them included. So the edge D2
   refuses cannot be written, and no attribute opens it: a program names its machines and bodies to `sce_program`, the
   one rule that puts them together.
4. **A generation is given the documents of the libraries it imports.** The list of what a document imports is not
   written beside it a second time: it is the `imports` its crate needs anyway, and a seam left out of it is a document
   the generator cannot read. The number of a named bound goes the same way, from the library that states it to those
   that import it, and two numbers for one bound are refused when the build is analysed.
5. **What a unit may name is given, not asked.** The runtimes of the lane are two crates, the engine's and the forge
   runtime, through which a unit names the bounded types. They are given to every library, where D2 has the plan name
   them: a plan is asked of a built generator, which this build builds (item 3 of step 4). A unit of a kind that names
   another crate (a link's, the mesh's) does not compile here, until those are targets.
6. **The consumer is judged with the generator.** Its build makes the generator first, so `bazel-trees`, which every
   source of it starts, runs that part of the smoke, and `embed-vendor` the C and C++ ones, given a generator as before.
7. **The module commits what its crates resolve to.** crate_universe resolves in the root module alone, so the build of
   a module that takes this one reads a file: `cargo-bazel-lock.json`, which one action derives from
   `Cargo.lock` (ADR 0237, the amendment of 2026-12-28). The hub is `sce_crates`, the name of the module's own that D5
   asks for.
8. **A consumer's build has its own Rust.** The rules read a toolchain's settings in the root module alone, so SCE's pin
   does not reach a consumer, which declares the release it wants or gets the default of rules_rust.

## Decided while building step 6 (2026-12-28)

1. **What is refused is refused beside what is built.** The targets written by hand stand in the package of the
   libraries they name, where Bazel would let any target name a library a rule made there. That the machine, the unit it
   is compiled from and the body are refused to them is what item 3 of step 5 rests on, so each is asked for, and Bazel
   has to say that the library is not visible to it. They are added after the program has run, so the package they are
   added to is one that builds.
2. **An undeclared seam fails where the machine is generated.** The action is given the documents of the libraries the
   statechart declares, and the generator reads an import from the directory of the path it is given, not from that of
   the file a link names, so the seam's document standing beside the statechart changes nothing. It fails before there
   is a unit to compile, and says which import has no file.
3. **A deployment's own server is the edge step 5 still owes.** `sce_program` is the rule a program names its machines
   and bodies to until `sce_deployment` makes that program (the second landing of step 5), and the narrower edge of D2,
   a body to the verdict and the deployment that names it, comes with it.

## Decided while building step 7 (2026-12-25)

1. **The command is `orchestrate --server`, where D1 wrote `generate`.** A server serves several machines, and
   `orchestrate --deploy` is the one producer of a deployed set: it hands out what names two documents must not share,
   and a root names every module of the set. So the root is the set's last output, and `--server <name>` takes the
   documents from the deployment and none from the command line. The rule over it is `sce_deployment`, the name D1 left
   open; step 5 writes it with the Rust lane.
2. **The server is declared on its device, under `servers:`.** A device may run several programs over its machines, and
   a machine is served by one, since its sessions are taken by the processes of one server.
3. **Which values are keys and which are configuration.** A value is a key of `deploy.yaml` when every run of the
   deployment has it alike, when the processes of one store must agree on it (the lease, whether the store is sealed),
   or when the build reads it. It is a value of the configuration file when it belongs to the one place a process runs
   in: its name among the holders of leases, its files, its secrets, its addresses and what each address may cost it. An
   address stays a key of the binding as well (`listen:`), where the client's build reads its other end; the
   configuration may replace what the process takes.
4. **No key has a default, and a key nothing reads is refused.** What a server is bounded by is said by its author, as
   ADR 0152 D8 has it for a subscription. A key only some servers need is written exactly by those: left out, the refusal
   names what asks for it, and written where nothing reads it, it is refused too, so that a declaration says what its
   server does.
5. **The configuration is closed, and a test holds its schema to its reader.** The schema asks for what the
   server's declaration asks for and no more, and the program refuses a member nobody read, by its JSON pointer. No
   secret is a value of it: a secret is `{"file"}`, readable by its owner alone, or `{"variable"}`. The generator writes
   the schema and a crate of the runtime reads the file, two texts of one form, so a test holds the two to one answer
   over configurations with a member left out, added or of a wrong type.
6. **The generated root states the declaration and names the parts; `sce-rust-server` is the server.** The root is one
   constant of the declaration, one factory per machine, and a `main` that hands both to the crate. Everything a
   server does (open the store, make the pools, take the addresses, keep the clock, stop) is that crate's, compiled and
   tested once, so no part of a runtime is in a template and no server is a copy of another.
7. **What the crate decides once.** A pool's clock passes when it has work, at least 5 ms apart, and lets time pass for
   the endpoints of its sessions every 100 ms; eight threads run what the clock hands out. The leases are renewed on a
   thread that does nothing else, and the sessions with nothing to do are saved and let go on another: each writes to
   the store for session after session, and a lease runs out by the wall clock whatever the store takes. While one
   thread did all three, the suite on a loaded machine showed healthy servers whose leases ran out between two passes;
   the heartbeat of a lease is kept apart from the work done under it. A stop gives half of
   `stop_within_ms` to the addresses and what is left to the sessions, since a session not saved restores as after a
   crash where an exchange cut short is made again. A server told to stop exits 0, though it says how many sessions it
   could not save and why. A server one part of which ended by itself exits by why, in the numbers of `sysexits.h`, so a
   service manager tells a server to start again from one an operator must see to. An address without a certificate is
   taken only on loopback. No line it writes names a session by its key, which is a client's name.
8. **A seam is given by two types.** Its body starts at its `Default`: a body holds no value of the deployment, which
   its world is opened from (`SeamWorld::open`, the seam's member of the configuration). A machine that calls a seam is
   served by a host the generator writes of the seam's interface, and a call that waits runs on a pool of `seam_threads`.
9. **What no key gives is refused, and is a machine no generated server serves** (`mesh/codegen-server-unsupported`):
   a script engine, whose state no checkpoint holds; a value sampled at each turn or handed in by an opener; the person
   an instance acts for, whose proof needs an issuer no key names; a duty; an `<sce:action>` outside a seam, which is
   the hook of hand code D1 refuses; a child machine the document does not carry; an operation the reference host has
   no adapter for; and any language but Rust. A credential for the servers an exchange reaches (ADR 0150, D5) has no
   member of the configuration yet, so an exchange that names one is answered `credential_refused`. Each is an addition
   to the declaration when a deployment needs it, and none is a place to write code.
10. **The suite's faults are the server's own, compiled in for it alone.** The program written by hand halted itself at
    the points the suite names, and answered what its scenarios ask. `sce-rust-server` holds both behind the feature
    `failpoints` (`src/failpoints.rs`), which a deployment's build does not have, and the generated root is the same
    text with it and without. A stalled server says each write that waits for the stall to end, and goes on at the
    test's word: the write a fence is to refuse is then the first the server makes, by no clock and on any machine.
11. **What the suite judges by the client's side.** A document cannot say when a send left, so the scenario of delayed
    sends holds the moment the client read each, by the client's own clock, and no longer the moment the program sent
    it. A send made early that arrives late would pass there, so the moment it is made is held where it can be read.
    The kit every session machine is held to (ADR 0112, D4) runs a machine a millisecond before a due and at it, on a
    clock the kit moves: `a_delayed_send_is_made_at_its_due_and_never_before`, for the generated machines of the suite
    and its hand-written one, in memory and restored. The unit tests of `backends/rust/server` hold the clock and the
    threads a server drives them by: `the_wall_clock_is_never_ahead_of_the_systems` and
    `a_delayed_send_never_leaves_before_it_is_due`, which reads the operating system's clock as each send is made.
    The program written by hand read which row of SCE_MESH.md section 16.7 an `error.communication` was of; a document
    in `sce-static` form cannot. Killed servers showed what that costs: an order restored while it waited for its stock
    was told that something its client sent may be lost (row 17), and read it as its own send to the stock refused. The
    row was wrong there: a client over `https` whose exchange was not answered knows it and sends again, so a restore
    no longer tells a session of a loss from such a client (ADR 0107, D5, amended 2026-12-25).
12. **What stays with step 5.** The program is generated and compiled by cargo, in this repository by the suite's build
    script. The target of the build graph, its dependencies derived and its verdicts carried, is the Rust lane's.
13. **A pool reached by the sends of its store alone is generated.** The stock of `tests/server/deployments/saga` takes
    in commands and no request, and the build refused it: a pool's key was judged against its requests and the entries
    it follows, while ADR 0182 D2 keys what a peer sends over the store by it too. The build reads those sends now (ADR
    0182, D2, amended 2026-12-25).
14. **A peer proves its name to one server by one kind of pin.** A server has one credential store, which keeps one pin
    of a name: the digest of an installation's secret (`install`) or a key (`key`). A peer bound by both to machines of
    one server is therefore refused by one of the two at every run, whichever was pinned first. The build refuses the
    declaration (`mesh/deploy-invalid-server`). `bearer` and `mtls` keep no pin, and stand beside either.
15. **The suite keeps its stores in memory.** Its fault is a process that ends, and what a process wrote stays with the
    kernel when it does, synced to a disk or not; a loss of power, which alone asks what a sync reached, no scenario
    makes. On one machine scenarios that keep a store took up to four hundred times as long as on another, those that
    keep none at most two seconds longer, and nine of twenty-three targets failed: leases ran out under servers that
    were well, and waits passed their bound. One helper of the suite puts every store on the file system in memory where
    a machine has one with room, and on the disk otherwise (`tests/server/src/scratch.rs`). The store is opened as a
    deployment opens it, WAL mode and `synchronous=FULL` read back, and the measurement of what a commit costs stays on
    the disk. No bound was raised.

## Decided while building step 8 (2026-12-26)

Written before the code. What a later step finds otherwise is amended here with its reason. The rules of the protocol
are RFC 7643's and RFC 7644's; the forms item 9 must read are those the provisioning service of Microsoft Entra ID
documents that it sends.

1. **The endpoint is a machine of the deployment, and its protocol is that machine's document.** An inbound endpoint is
   a keyed pool like any other: its document is the protocol, its state is what the endpoint has taken in, and its
   binding is where the requests come from. So nothing of a server is a second time beside the pools: the checkpoint,
   the fence, the lease, the stop and the kill points are the ones the suite holds already. A protocol of the library is
   named as a document is imported, `source: sce:std/...`, which `source:` did not take before; one SCE does not ship is
   a document of the deployment under the same key.

   ```yaml
   topology:
     cloud:
       machines:
         provisioning:
           source: sce:std/scim/provider.scxml
           sessions: { key_from: none, idle_ms: 600000 }
           config:
             address: "https://identity.example/scim/v2"
             issuer: "https://login.example/tenant"
             subject: external_id
             group_key: external_id
           bindings:
             "#requester":
               { transport: http_api, listen: "0.0.0.0:8443", path: /scim/v2, authenticator: bearer }
   streams:
     directory:
       schemas: [sce:std/directory/person_changed.scxml, ...]
       inbound: provisioning
   ```

   `streams.<name>.inbound` stands where `pull` does (ADR 0243, D2) and says the same thing of the other direction: the
   one machine whose sessions write the stream. A stream has one of the two or neither. The bounds of item 12 are the
   build's: they stand in its limits file and not in `deploy.yaml`.
2. **The door is a transport of its own, `http_api`: HTTP as another system's client speaks it.** The `https` binding
   carries envelopes between two ends that are both SCE's, named by the path, numbered and kept in mailboxes. A client
   that is not SCE's has none of these, so the two share the listener, the TLS, the connection's bounds, the rates of
   the address and the metrics, and not the exchange. The peer, `#requester`, is no machine of the deployment, and a
   binding of this transport that names one is refused. What the door does is syntax and nothing else:
   - It refuses by itself what no document can judge, with an empty body: a target outside the path (`404`), a request
     without a valid token (`401` with `WWW-Authenticate`), a body past `max_body_bytes` (`413`) or too slow (`408`), a
     rate passed (`429`), and a server that is stopping or whose store does not answer (`503`), the last two with
     `Retry-After`. A request line or a header past the bound its field has in the record below is refused so too
     (`414`, `431`, `501` for a method), and one that is no text or no value of its header (`400`): a precondition
     nobody can read is not left out, since a request without it is another request. A body past its own bound is told
     to the machine (item 3).
   - Every other request is one request of the machine, `service.request.http`, whose record is
     `sce:std/http/http_request.scxml`: the method as sent, the segments of the path below `path` and the parameters of
     the query, both percent-decoded, the entity tags of `If-Match` and `If-None-Match`, the media type, the moment the
     server took it, and the body (item 3). The machine answers `service.response.http` with
     `sce:std/http/http_answer.scxml`: the status, the entity tag, the location, the media type and the body. An answer
     no HTTP message can say is not sent: the client gets `500` and the host is told.
   - The door writes no address. It knows only what a client or a proxy says the server is called, so the address a
     client reaches the endpoint by, which `Location` and `meta.location` begin with, is a configuration value of the
     protocol's document.
   - The client is answered once the write that holds the run is durable, never before (SCE_MESH.md section 10.11), so a
     client that has an answer has what it says. A write the store refused, a session past its inbox and a machine that
     answered nothing within `answer_ms` are `503`. After such a `503` the client does not know whether its request was
     carried out: a run may still be written after the door gave up waiting. It does not have to know, since a request
     that comes again meets item 8. A run that changed nothing is answered without a write (item 18).
   - It draws the request's id, which correlates the answer as any request's does (`_event.invokeid`): a UUID of
     version 4, 122 bits of the operating system's random source. The id of the envelope that carries the request is one
     of version 7, since what orders the requests a session holds open is that id.
3. **A JSON body crosses the door as the list of its nodes, and not as a record of a schema.** D4 said the resources are
   records of a schema document read by the generated reader. Reading RFC 7643 and RFC 7644 against what a schema can
   say shows three things it cannot: a member's name may be no identifier (`$ref`, an extension's URN, `name.givenName`
   as one name), the value of a `PATCH` operation is any JSON value, and an attribute is named at run time, by a path in
   a `PATCH` and in a filter. RFC 7643 itself describes a resource as attributes named by paths under a schema that is
   data. So a body is `list<record:JsonNode>`, `sce:std/json/json_node.scxml`: each value of the text, an object or a
   list before what it holds, with its path from the root (member names as they stand, places of a list as decimal
   digits), its kind and, for a scalar, its text. The two directions are one bijection with the text up to white space,
   escapes and the spelling of a number, which is held as written; a name given twice in one object is refused. The door
   reads and writes it with the runtime's JSON reader and writer, so no document holds a scanner of JSON. A body that is
   no JSON, is deeper than 16 or has more nodes than `http_body_nodes` is told to the machine as such, in the request's
   `body_read`, and the protocol says how it refuses it.

   This is not a tree handed to logic, which ADR 0163 D11 rules out: it is a bounded list of typed rows, walked by
   `<foreach>`. **Step 8 needs no part of `json_object`** (ADR 0163, the amendment of 2026-12-25, not on `main`): that
   type holds an object and reads a member whose name the document writes, and here the value may be of any kind and the
   name is the client's. Nothing of this step waits for it.
4. **One table of attributes, and a resource is its rows.** `sce:std/scim` states the attributes of RFC 7643 section 4.1
   (`User`), 4.2 (`Group`) and 4.3 (the enterprise extension) once, as an algorithm that answers an attribute by its
   path: its name as spelled, its type, whether it holds several values, whether its text is compared with regard to
   case, and whether a client may write it. An account is held as the rows (path, element, kind, text) the client gave,
   beside its `active`. Create, replace, both forms of a patch, a filter, the attributes asked for and the discovery
   endpoint `/Schemas` are then each one walk over that table, and an attribute is a row of it and never a branch. The
   path of an attribute is read by a grammar codec, without regard to case (RFC 7643 section 2.1). Case is that of the
   26 letters of ASCII, here and wherever a text is compared without regard to it: a name of an attribute has no other
   letter, and folding every script of Unicode would make the uniqueness of a `userName` depend on the version of a
   table.
   - A member of a group is no row of the group but an entry of a table of its own under it, since a group may hold
     thousands and a request usually names one.
   - An attribute no schema of the table has is left out of a create or a replace, and the answer, which is the whole
     resource, shows it (RFC 7644 sections 3.3 and 3.5.1). A patch that names one is refused `invalidPath`, in either
     form. `password` is never kept and never answered; `groups` of an account is not served, and `/Schemas` says
     neither. A `readOnly` attribute in a create or a replace is ignored, and in a patch refused `mutability`.
5. **What a request's identity, a resource's id and its version are.**
   - A resource's id is the id of the request that created it: opaque, never given twice, and drawn before the machine
     runs, so no run waits for a host to draw one.
   - A resource's version counts its changes from 1. A request that changes nothing makes no version: the difference is
     computed between the resource before the request and after it, not told by the operations it went through. An
     entity tag is `W/"<version>"`, weak since an answer without some attributes carries the same one, and
     `meta.version` is its text. `If-Match` is compared by the opaque part, as every example of RFC 7644 section 3.14
     has it; RFC 9110's strong comparison would match no weak tag at all.
   - **An observation is identified by what it is about and by the version that said it, which amends D4.** One version
     of a resource says several facts: a patch that adds three members says three. D4's "the resource's id and version"
     would keep the first and drop the others as repeats. The origin is the thing whose state the fact tells: the
     account's id, the group's id, or `<group>/<account>` for a membership. The version is that of the resource whose
     change said it. One version changes a thing at most once, since the facts are the difference of two states, so the
     pair names one fact; and the last entry of an origin is that thing's state.
6. **State and facts are one write, and the facts are the difference.** The machine says a fact with `<send
   type="sce:journal" event="..." sce:origin="..." sce:version="...">`: with an origin it is an observation of the
   stream the machine is the `inbound` of, without one a fact of its own journal, as before. It goes the way a pulled
   page goes, through `Write::observed` in the write of the checkpoint. It raises nothing in the machine that says it: a
   fact of a machine's own journal comes back to the machine, which folds it, and an observation is of another system's
   change, which this machine's state holds already when it says it. A request that is refused half way leaves the state
   it found and says nothing (RFC 7644 section 3.5.2, a patch is atomic).
   - `sce:std/directory/` holds the facts, named for a directory and not for SCIM, so that another protocol says the
     same: `person_changed` (account, issuer, subject, active), `person_removed`, `group_changed` (group, key, name),
     `group_removed`, `member_added` and `member_removed` (group, account), each with the moment `at` its valid time,
     which is the server's, since no request of SCIM states one.
   - `issuer` is a constant of the deployment. `subject` and `group_key` name the attribute each is read from, of an
     enumeration of the attributes that hold one text, so a name that is none is refused when the machine is generated.
     **Where the attribute is absent the field is absent**: `subject` and `key` are optional in the schemas, and no fact
     holds an empty text for one. An attribute chosen so is unique in the deployment, as `userName` is, since two
     accounts of one subject would be one person. A group's `displayName` is unique where it is the `group_key` and
     nowhere else: RFC 7643 section 4.2 asks no more of it. The choice is made once: a stream does not say again what it
     said under another, so a deployment that chooses anew starts an endpoint and a stream anew.
   - A department or a manager is a field added at a schema's later revision (ADR 0044); nothing else moves.
   - A change of an attribute no fact holds is a new version and no fact. The removal of an account is said with the end
     of each of its memberships, each at the new version of its group, and that of a group with the end of each of its
     members, so a follower that keeps memberships alone is right with no rule of its own.
   - **The facts of one write have an order.** Of what ends, the memberships are said first: `member_removed` before
     `person_removed` and before `group_removed`. Of what begins they are said last: `person_changed` and
     `group_changed` before `member_added`. A request that does both, as a replace of a group whose members are partly
     others, says the group, then the ends, then the beginnings. Within one kind the order is that of the ids, so two
     runs of one request say one text. So the state a follower holds after any prefix of the entries names no membership
     of an account or a group it does not know. A scenario checks it at every prefix, not at the last entry alone.
7. **What the server reads its state from, and what a restart does.** The one session of the pool holds every account
   and group, so a query, an `If-Match` and the uniqueness of a name are read from the state the previous request left,
   in one run. A restart restores the last durable checkpoint, which is also where the stream ends: a request that was
   answered is in both, and one that was not is in both or in neither. A session for each resource was considered and
   rejected: a unique `userName`, a total bound and the memberships of a removed account would each be an agreement
   between sessions, which is what one write avoids.
8. **Two requests at once, and one that comes again.**
   - The session takes one request at a time. Of two with the same `If-Match`, the second is `412`. Of two that create
     one `userName`, the second is `409` `uniqueness`. Two patches without a precondition both apply, the second on what
     the first left.
   - A replace, a patch or a removal of members that comes again changes nothing the second time, so it says nothing,
     makes no version and is answered as the first was. If it carried `If-Match`, its tag names the version before its
     own change: **a request whose precondition fails and which would change nothing is answered as applied**, which RFC
     9110 section 13.1.1 permits for exactly this case; every other failed precondition is `412`, for `PUT`, `PATCH` and
     `DELETE` alike. `409` is a duplicate and nothing else.
   - A second `DELETE` is `404` (RFC 7644 section 3.6).
   - A create that comes again is `409` `uniqueness`: section 3.3 has it that a duplicate `userName` MUST be. The stream
     holds one observation, and the client finds the resource by the query it makes before each create. The answer is
     another one than the lost one, and cannot be the same: to give `201` again the server would have to tell a repeat
     from a second create of an equal resource, and nothing in the request says which it is.
9. **A patch is read in both forms its clients send.** An operation names its attribute by `path`, or has none and gives
   an object whose names are paths, dotted or prefixed by a schema's URN. Operations, attribute names and `op` are read
   without regard to case.
   - A boolean attribute takes `true` and `false`, and the texts `"True"` and `"False"` in any case, since a client that
     disables an account sends a text. Any other value of the wrong kind is `invalidValue`. An account whose `active` is
     not given is as it was, and one that is new is active: a replace that leaves it out disables nobody.
   - **A `remove` on `members` with a value removes the members it names, and no other.** RFC 7644 section 3.5.2.2 gives
     `remove` no value, and by its letter `{"op": "Remove", "path": "members", "value": [{"value": "x"}]}` empties the
     group. That is how the client removes one member, so the letter would end every membership of a group for one that
     left. A value given to a `remove` of any attribute that holds several names the elements that go, each by its
     `value`; without one, all of them go. A scenario holds both.
   - `add` of what is there already, and `remove` of what is not, succeed and change nothing. A `replace` whose path
     names an attribute the resource has not is an `add` of it (RFC 7644 section 3.5.2.3); a `replace` whose path has a
     filter that matches no element is `noTarget`, by the same section. An `add` whose filter matches none makes the
     element the filter describes, which is how a first address of a type is given.
   - A member is an account of this server: a value that names none is `invalidValue`. A group in a group is refused so
     too.
10. **What is not served is said.** `ServiceProviderConfig` says `supported: true` of `patch`, `filter` and `etag`, and
    `false` of `bulk`, `sort` and `changePassword`; `/Bulk`, `/Me` and `/.search` are `501`, and so is a method that a
    resource does not take. A filter is one or more comparisons `<attribute> eq <value>` joined by `and`, a complex
    attribute compared by its `value`, a text written as JSON writes one, its escapes among it; any other is `400`
    `invalidFilter`. `attributes` and `excludedAttributes` are served, not both at once. A list is paged by
    `startIndex` and `count`, and one that finds nothing is `200` with `totalResults` 0. A parameter the protocol does
    not have is ignored.
11. **Every refusal of the protocol is its own answer**, an `Error` of RFC 7644 section 3.12 with the `scimType` of its
    table: `400` (`invalidSyntax`, `invalidFilter`, `invalidPath`, `invalidValue`, `noTarget`, `mutability`), `404`,
    `409`, `412`, `413` for a body past `http_body_nodes`, `415`, `501` and `507`.
12. **The bounds are the deployment's, and one that is passed is told.** `scim_accounts`, `scim_groups`,
    `scim_group_members`, `scim_memberships` and `scim_values`, the values one resource has, are named bounds, and so
    are the page of a list and the nodes of an answer. A variable has the size its machine was generated with, so the
    build moves them, in its limits file (`sce-codegen --limits`, ADR 0050): the `limits:` of a machine's entry gives a
    size to a collection that asks the deployment for one (`source="deploy"`) and to no named bound, so a machine of
    a server that writes one, which nothing would read, is refused by the name it wrote (2026-12-27). A request that
    would pass one changes nothing and is answered `507` (RFC 4918 section 11.5), its detail naming the bound; the
    server writes a line saying so to its standard error, without the request's content, and counts the answer by its
    status. Nothing is dropped.
13. **The token is a secret of the configuration, and there may be two.** `listeners.<listen>.tokens` is a list of
    `{"file"}` or `{"variable"}`, at least one; a request is taken with any of them, compared by digest in constant
    time, so an old and a new one stand together while the client is changed over. `deploy.yaml` holds none. The bearer
    tokens of the credential store are not used: they prove the name in a mailbox's path, and this path has none.
14. **An account that is disabled or removed ends its person's delegations in the same write** (ADR 0116, D6). The
    machine says so with `<send type="sce:revocation" event="person.revoked">`, of the library's
    `sce:std/auth/person_revoked.scxml` (issuer, subject), and the write that keeps the run ends every incarnation that
    person stands behind. It is a statement and not a reading of the facts, so which fact ends a delegation is in the
    document.
    - **Whom the library's endpoint names**: the subject an account had when the account is removed or the subject is
      replaced, and the subject it has when `active` becomes false or an inactive account is given one. An account
      without a subject has none to end. An account made active again gives none back: whoever is behind it joins anew.
    - **The type is a processor of SCE's own**, served by the keyed pool as a dial is served by a link (ADR 0111, D1): a
      document declares nothing, a host can declare none of that name, and where no pool runs the machine the send is
      `error.execution`, as one to any processor nobody registered. A deployment that makes the machine no pool is
      refused, and so is a parent whose child says one, a child being no session. So nothing is taken that no write will
      carry out. The pool keeps the person as it keeps a fact: a write that failed leaves them to the next, a session
      that ends takes them into its removal, and a run that only says so has something to keep (item 18).
    - **An incarnation ended so is not deleted by that write: its delegation's `until` becomes the first moment there
      is.** It stands at no moment from then on: an exchange under it is fenced, a run made under it keeps nothing, and no
      renewal revives it. The sweep of members that ran out (`Pool::end_members`) then removes the row and tells the
      sessions that bind the instance, of whichever pool and process, and ends its outbox, as it does of every member. A
      row deleted by the write of another machine's session would be an end that nobody who binds the instance hears of.
15. **What a request costs, and what must change for a large directory.** Today a write holds a session's whole state.
    By arithmetic, not measured: 16384 accounts of some 1.5 KB and 262144 memberships of some 70 bytes are about 40 MB,
    written for each request that changes something. That is right for a few hundred accounts and wrong for the sizes
    above. The remedy is general and not SCIM's: **a table of a session is kept by its rows**. The checkpoint holds the
    state without the tables the deployment names, and the write carries the entries put and removed since the last one
    the store is known to have kept (ADR 0248, D2: a save that failed may have been made), in the same transaction,
    under the same fence and version; a restore reads the rows back in their order. Then a patch of one member writes
    the group's row, the membership's, one fact and a checkpoint of a few kilobytes, whatever the directory's size; a
    `GET` of a group without its members reads the group's row in memory, touches no membership and writes nothing (item
    18). A query for a `userName` is a lookup; one for another attribute reads every account in memory. The rows are a
    facet of the store, with its layout, its sealed form, its kit and its model, so they have a record of their own (ADR
    0249). That record has a second use beside this one: a session that follows a journal and holds what it
    folds of it in tables, the accounts and the memberships of this stream among them, writes its whole state for each
    entry it takes in, by reading and not measured.
16. **Four landings, each whole by itself.**
    - **8a, the door.** `http_api`, the request, the answer and the nodes, `inbound:`, an observation said by a
      document, and `source: sce:std/...`. *Accepted when*: a protocol written by the fixture deployment as a document
      is served by its generated server; an observation and the state that says it are kept by one write, under the
      suite's kill points; a client is answered only after it; a request that changed nothing is answered with the count
      of the store's writes unmoved (item 18); and each refusal below has its case.
    - **8b, SCIM.** The documents of `sce:std/scim` and `sce:std/directory`, and a deployment that is `deploy.yaml` and
      a configuration alone. *Accepted when*: the scenarios of step 8 pass, with both forms of a patch, the `remove`
      with a value, the repeats and races of item 8, the order of item 6 at every prefix, the bounds of item 12 and a
      restart. It serves small directories.
    - **8c, the revocation** of item 14.
    - **8d, tables by their rows**, which is what serves the sizes of item 15, with the writes of one patch, and those
      of one entry a following session takes in, each counted at two sizes of the tables and equal.
17. **What the build refuses**, by name:
    - with a stream (`mesh/deploy-invalid-journal`): `inbound:` beside `pull:`, naming no machine, a machine that is no
      keyed pool or has no `http_api` binding, or one machine for two streams;
    - with a document (`mesh/codegen-journal-mismatch`): an observation said by a machine no stream names, or a stream
      whose machine says none; a schema the stream does not list; `sce:origin` without `sce:version` or the reverse, or
      either of a type or a bound the store refuses; a person said to stand no more by a machine that is no keyed pool;
    - with a document alone (`scxml/static-datamodel-rule`): a `<send type="sce:revocation">` whose event is of a record
      that is not an issuer and a subject, that leaves one of the two out, or that has a target, a delay or an id;
    - with a binding: a peer that is a machine of the deployment, a `path` that is no plain absolute path, an
      `authenticator` other than `bearer`, a key of the `https` binding that has no meaning here, one address for two
      machines or for both transports, a machine that is no keyed pool, one whose document takes no
      `service.request.http` of the library's record, and any language but Rust.
18. **A request that changed nothing is answered without a write.** A client of this kind looks an account up before
    each create, so about half of its requests change nothing, and a write for each would make nothing durable that was
    not.
    - **What decides is the checkpoint itself, not the method.** After the run the pool takes the checkpoint as it does
      for a write and compares the digest of its text, without its number, with that of the last one the store kept.
      Equal, with no fact, no observation, no revocation, no change of a published value and no envelope for any other
      peer since that write, nothing is owed to the store, and the answer is released. What is counted is all since the
      last write the store kept and not what the last run said, since a run may end with some of it unsaved (ADR 0248,
      D2). A `GET` that changed the state is written, and a `PATCH` that did not is not. An answer to the door is in no
      checkpoint: the endpoint holds it until the write answered, and the exchange that waits for it ends with the
      process, so a restore has nobody to give it to.
    - **What moves in a run and is not state.** The moment of the last event, by which an idle session is let go, the
      metrics and the engine's clock are the process's own and are in no checkpoint. The machine's variables, its
      configuration, its waiting sends by the moment each is due, and its counters (of starts, of tokens and of the ids
      it drew) are state and are compared. So a document that keeps something of a request in a variable changed its
      state; the documents of the library empty what they work in before they answer.
    - **What of the engine stood in the way.** An endpoint keeps, for each link, a window of the ids it took in and the
      answers it gave, so that a peer that sends an envelope again is given its answer again; both are in the checkpoint
      and move with every request. The door draws a new id for each request and sends none again, so its link keeps
      neither, and what makes a request that comes again harmless is item 8. A send that waits is written as a moment of
      the wall clock in whole milliseconds, which two readings of the clocks may round to two numbers: a machine with
      one waiting may be written once more than it had to be, and is never written once too few.
    - **Why a crash after such an answer loses nothing.** The answer says what the last kept checkpoint holds, and that
      is what a restart restores. So the pool has to know which checkpoint that is, and after a save that failed it does
      not: with A kept, a save of B whose outcome is unknown, and a request that brings the state back to A, the digest
      is that of the last one known to be kept, and a restart may restore B. **While the last save failed, the next run
      is written whatever the digest says**; the session is unsaved until a save is answered (ADR 0248, D2). The first
      run of a session after a restore is written too.
    - **Why no other process's write is missed.** A write is refused to a process whose lease was taken over, and an
      answer without one asks nobody. It is a read under a lease (Gray and Cheriton 1989), right at the moment the lease
      was seen to hold, which is read after the run and before the answer. Which clock, and from when, decides it:
      - *Today* the pool reads the wall clock once before it asks the store for a lease or a renewal, and the store
        keeps that moment and `lease_ttl_ms` as the lease's end. So the term is counted from before the renewal was
        sent, as it must be. But it is counted by a clock that can be set, and the process that takes over does not wait
        a term: it takes a key once its own wall clock reads past the end kept (docs/SCE_SERVER_DEPLOY.md section 6).
        That is enough for writes, which the fence decides, and it is not enough for an answer without one.
      - *So 8a* counts the term by the monotonic clock as well, read where the wall clock is read for the lease: once
        for each transaction, before it waits for its turn (ADR 0248, D2 and D3). An answer about another fence than the
        one held moves neither. The lease is held only while both clocks say so: the monotonic one that less than nine
        tenths of `lease_ttl_ms` passed, the wall clock that it is more than a tenth before the end kept. A tenth of
        the term is the stated bound on how far apart two processes of one store read the time (section 6), and a store
        lets another process take the key at the moment that process's clock reads the end, not after it: so more than
        a tenth, and not a tenth. Past it the run is written and the fence decides. A clock set forward, and a machine
        that slept, are seen by the wall clock's part, a clock set back by the monotonic part.
      - *What it does not hold.* A wall clock set forward past the end of a lease and back again, between two of the
        holder's looks, lets a standby take the key early, and the holder answers from its state until it next writes or
        a renewal is answered: `renew_every_ms` and one wait at the store, which ADR 0248 D2 bounds (5 s by default),
        and never past the nine tenths of the monotonic part, which a store that does not answer runs out. Nothing it
        writes lands. The remedy would be a taker that waits the whole term by its own monotonic clock from when it
        first saw that lease, at the price of a term of silence for the first request of each key after a failure; it is
        not built.
      - A case holds it: the lease lapses between the last renewal and the answer, and the run is written and fenced.
      - A proof holds the numbers (`pool/slot.rs`, docs/formal/proofs.json): what a process answers from its memory is
        of a lease no other process can have taken whose clock reads no more than a tenth of the term ahead; and by the
        monotonic clock the term has not run since the store was asked. A comparison that lets the tenth itself through
        breaks it, and so does a term counted from an answer about a lease given up before.
    - What it saves is the write. Until the tables are kept by their rows the checkpoint compared is still the whole
      state, made and digested in memory.
19. **What the work of a request is bounded by, and what to cut next** (2026-12-31, ADR 0169, D2 item 5). A macrostep
    of `sce:std/scim/provider.scxml` costs at most 4.4e11 ticks at the limits it is written with, by the generator's
    count, and the document declares a budget as a term of its limits, 5.4e11 there. The bound is sound and not small:
    - **A patch is 68 percent of it**: `70 x http_body_nodes x json_text x scim_values`, 3.0e11. Each value of the body
      is compared with each value the resource has, a byte at a time. **This is the next thing to cut.** The count is
      above what a request can ask for by a factor of 16: it takes each of 4096 nodes at 4096 bytes, and the whole body
      is at most `max_body_bytes`, 1 MiB where a deployment does not say. That number is a key of the binding and no
      limit a document names, so no bound of the document can read it.
    - Folding each stored value of a search once is 8.3e10, and comparing it with the comparisons 1.1e10. Before each
      value was folded once, and a patch compared without writing a folded text, the whole was 2.6e12.

Three answers no document of the client settles. They stand as written, and whoever runs it against the client looks at
them first:

- The answer to a repeated create (item 8). The other reading, `201` with the resource where the body equals what an
  account still at version 1 was made from, contradicts a MUST and is not built.
- `507` (item 12): RFC 7644 names no status for it, and how the client treats this one, against `500`, is not
  documented.
- The door's own refusals carry no `Error` body (item 2); no rule found asks for one of a `401`.

## Open questions

1. **Whether a machine of a server program is of the class `ap` where its deployment names no platform.** It is
   generated today for no class, as every machine whose deployment names none, so it keeps its collections in itself
   (ADR 0086, section 16.3, item 2); one that is told a request past a stack is refused, and the refusal names the line
   to write. The case for it: a server program runs on a hosted system and nowhere else, which the build knows as it
   knows the target of a build script, and section 16.11 of ADR 0086 (item 1) derives the class there already, as a
   fact of the target and not a number chosen for it. It would save each deployment a line, and a `platform:` of
   `class: mcu` on a machine of a server, which nothing refuses today, would have an answer. The case against taking it
   up with an endpoint: it moves how every server that exists holds its data, from `Inline` to `Heap`, so a host that
   names the storage stops compiling, which is a decision of its own with its own entry in
   docs/SCE_CODEC_CONSUMER_MIGRATION.md; and item 4 of step 7 gives no key of a server a default. Until it is decided
   the deployment says it (docs/SCE_SERVER_DEPLOY.md, section 2.8).

## Consequences

Better:

- The three layers are edges and actions of the build graph: a deployment with a body that does not hold, a premise
  nobody named, a dependency on a machine around its interface, or a server written by hand is no deployment that
  builds.
- A verdict costs a cache lookup while nothing it read moved, on every machine that shares the cache.
- The consumer and this repository build with one set of rules, so the consumer's lane is exercised by this
  repository's own build and not by a smoke test alone.

Worse, and what pays for each:

- **The judge must run in a sandbox** (step 2 and 3): Kani builds a crate with cargo, which reads its dependencies'
  sources. Paid by declaring them (the archive of each, "Decided while building step 3", item 4) rather than letting the
  action reach a registry.
- **A deployment that calls a host feature names an assumption** until SCE proves the reference host's bodies. Paid by
  the list being read, counted and only shrinking.
- **The composition root is a second generator surface** with its own tests. Paid by `tests/server` moving onto it
  (step 7), so the suite that holds the parts holds the assembly.

## Alternatives rejected

1. **A server program written by hand and checked by a lint or a hook.** A rule people keep; the request names it as not
   wanted.
2. **A record of verdicts the build reads by keys of its own.** The first reading of this request. Beside Bazel's own
   action key it is a second key of one fact, and the two can disagree; the verdict as an action has one. A build with
   no graph (Cargo, CMake) keeps the discharge cache of ADR 0169 D6 as it is.
3. **A Rust lane in the repository-rule channel** (`rust_library` templates written by `sce_repo.bzl`): a second copy of
   every runtime crate's `BUILD` file and of their crates' resolution.
4. **Every premise refused, with no assumption.** Every deployment that calls a host feature would be refused until SCE
   proves the reference host, so the policy would be switched off where it matters most; a named assumption with its
   reason is the trusted base written down (ADR 0169 D8).
5. **The proof run in every build.** The action is run only where its key moved, on the site's executors, and answered
   from the cache everywhere else, which is the same verdict at the cost of a lookup.

## References

- Mark Seemann, "Dependency Injection in .NET" (2011); Steven van Deursen and Mark Seemann, "Dependency Injection
  Principles, Practices, and Patterns" (2019).
- R. Levin, E. Cohen, W. Corwin, F. Pollack, W. Wulf, "Policy/mechanism separation in Hydra", SOSP 1975.
- Jack B. Dennis and Earl C. Van Horn, "Programming semantics for multiprogrammed computations", CACM 9(3), 1966; Mark
  S. Miller, "Robust Composition: Towards a Unified Approach to Access Control and Concurrency Control", 2006; David L.
  Parnas, "On the criteria to be used in decomposing systems into modules", CACM 15(12), 1972.
- Andrey Mokhov, Neil Mitchell, Simon Peyton Jones, "Build Systems a la Carte", ICFP 2018.
- Santiago Torres-Arias et al., "in-toto: Providing farm-to-table guarantees for bits and bytes", USENIX Security 2019;
  SLSA v1.0, Build track; George C. Necula, "Proof-Carrying Code", POPL 1997.
- Cary G. Gray and David R. Cheriton, "Leases: an efficient fault-tolerant mechanism for distributed file cache
  consistency", SOSP 1989.
- Kathleen Fisher and Robert Gruber, "PADS: a domain-specific language for processing ad hoc data", PLDI 2005.
- RFC 7643 and RFC 7644 (SCIM 2.0).
- ADR 0107, 0109, 0111, 0112, 0113, 0114, 0169, 0170, 0182, 0212, 0214, 0220, 0226, 0237.
