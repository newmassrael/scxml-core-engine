# ADR 0053 — The Rust runtime's features only add, and a bare-metal crate asks for none

- Status: Accepted (2026-10-21) and implemented; amended 2026-10-21, when the owner answered the
  three questions it left open, 2026-11-25, when the `log` facade became a feature, and
  2026-12-07, when the crates stopped denying warnings and a lane began building the newest
  compatible releases, and when generated Rust stopped naming a feature of the crate that includes
  it, and 2026-12-23, when the runtime's own records became numbers a sink is handed and `log` their
  adapter (ADR 0244; see the amendments at the end)
- Date: 2026-10-21
- Scope: the `[features]` of `sce-rust-runtime` (`backends/rust/runtime/Cargo.toml`), the `cfg`
  that selects its two profiles in every file of `backends/rust/runtime/src`, the manifests of the
  crates in this repository that depend on it, the MCU probes under `backends/rust/probes` and the
  gates that build them (`scripts/gates/nostd-mcu.sh`, `scripts/gates/rustdoc-links.sh`), and the
  text of the two `sce-codegen generate --no-std` refusals that named the removed feature
- Related: SCE Protocol-Synthesis RFC §5.J.2 (the bare-metal variant of the Rust statechart
  runtime, whose "`no_std` feature gate" this ADR respells), ADR 0045 (the session id a bare-metal
  host gives), `backends/rust/probes/portable-emit` (one `--no-std` emission compiles against both
  profiles), `backends/rust/probes/nostd-footprint/footprint.budget`

## Context

A downstream workspace holds a crate for a microcontroller and a crate for an application
processor, both on `sce-rust-runtime`. The MCU crate wrote `default-features = false, features =
["no_std"]`, the application crate took the defaults, and each built alone. `cargo check
--workspace`, or one `cargo test -p A -p B`, stopped in the runtime:

```text
error: `no_std` and `http-send` are mutually exclusive: tokio/reqwest are std-coupled. ...
```

Cargo builds one copy of a crate for every package of one build that depends on it, with the union
of the features they ask for, so that union held `no_std` from one crate and the default
`http-send` from the other. Cargo's rule is that features add; this crate's did not.

What the two modes changed, read in the code on 2026-10-21:

- **The crate root.** `no_std` made the crate `#![no_std]`, with no allocator.
- **Public types, by alias.** `SceString` was `String` or `heapless::String<256>`;
  `SceTransitionBuf<T>` and `helpers::hierarchy::StateChain<S>` were `Vec` or a fixed
  `heapless::Vec`; `SceBytes<N>` was `Vec<u8>` or `heapless::Vec<u8, N>` through
  `sce-portable-bytes/alloc`, which the default features turned on; `EventQueueManager` and
  `PullScheduler` held a `VecDeque`/`Vec` or a fixed `heapless` ring; `EventMetadata` carried the
  `_event` strings or elided them.
- **Whole modules and methods, present with `std` only.** `event_payload`, `host_processor`,
  `http`, `invoke`, `json`, `saved_state`, `scripting` and their re-exports; the `Engine` methods
  that serve invoke, host processors, HTTP and saved state; a session id `given` or `drawn`.
- **Names present without `std` only.** `PullScheduler::pop_ready_event_at` (public), and the
  `BoundedPush` implementation for `heapless::Vec`.
- **Dependencies.** `heapless` was optional and turned on by `no_std`; `sce-portable-bytes/alloc`
  was in `default`; `getrandom` is selected by target, not by feature.
- **`http-send` gated nothing.** No `cfg` read it except the `compile_error!`; the HTTP module
  and the engine's HTTP callback were compiled whenever `no_std` was off.

So removing the `compile_error!` alone would not have repaired the workspace. `no_std` took away:
in a build that unified it with an application crate, the application crate would have lost the
script engine seam, invoke, the HTTP processor and saved state, and failed to compile, or, if it
used only the aliases, had its strings silently become 256-byte bounded ones.

What is to be decided: a shape of the features under which every combination compiles and each
crate of a unified build still gets what it asked for; the bare-metal build unchanged in behaviour
and footprint; the application default build unchanged.

## Decision

**`std` is a feature, on by default, and the bare-metal profile is its absence.**

```toml
default = ["std", "http-send"]
std = ["sce-portable-bytes/alloc"]
http-send = ["std"]
```

Every `cfg(feature = "no_std")` is `cfg(not(feature = "std"))` and every
`cfg(not(feature = "no_std"))` is `cfg(feature = "std")`; the crate root is
`#![cfg_attr(not(feature = "std"), no_std)]`. `heapless` is an unconditional dependency: Cargo can
turn a dependency on with a feature but not with the absence of one, and `sce-portable-bytes`
already depends on it unconditionally, so every build compiled it before. The `compile_error!` is
gone, and nothing in the crate refuses a combination of features.

**The `no_std` feature is removed, not kept as an alias.** An empty `no_std = []` would be additive,
and would say the opposite of what it does: a manifest that names it and keeps the default features
would get `std`, where it used to get a loud refusal. Without it Cargo refuses the old manifest at
resolution and names the feature it does not have, and the repair is to delete
`features = ["no_std"]`.

**`http-send` asks for `std`.** It is never inert: a crate that sends over HTTP and names the
feature turns `std` on for the whole build, so it cannot lose the processor beside a bare-metal
crate. It adds nothing beyond `std` today, as it added nothing before; the processor lives in the
`std` profile. Whether it should take the processor out of a `std` build that does not ask for it
is left open below.

**The `std` profile declares every public name the bare-metal profile declares.** That is what
lets a crate written against the bare-metal profile compile in a build where another crate turned
`std` on. Two names broke it and are repaired: `BoundedPush` is implemented for `heapless::Vec` in
both profiles (it is `core`-only code, and a bare-metal crate's own bounded list pushes through it),
and `PullScheduler::pop_ready_event_at`, whose only caller is the engine's bare-metal drain and
which has no `std` counterpart of the same shape, is private to the crate.

**What each crate of a unified build gets.** The union is the `std` profile, and the bare-metal
crate is compiled against it on the host; that is what a host `cargo check --workspace` or a host
test run of that crate means. Its firmware is built by a command that selects it alone for its
target (`cargo build -p <mcu crate> --target thumbv7em-none-eabihf`), and Cargo unifies features
only across the packages one command builds, so that build gets the bare-metal profile: the image,
the only place its bounded storage and its allocator-freedom matter, is what it asked for. A build
that selected the application crate for a bare-metal target would fail with or without this ADR.

**The profile aliases change storage, not names.** Generated code names the aliases and the
runtime's constructors and never a storage type (`portable-emit` holds that), so one `--no-std`
emission compiles in both profiles. Hand-written bare-metal code that is to live beside an
application crate does the same: it uses what both storages offer (`sce_string_from_str`,
`push_bounded`, `SceBytes::from_slice`, the `EventMetadata` constructors rather than a struct
literal, whose fields differ by profile). Code that calls a method only `heapless` has on an alias
(`heapless::String::push_str` answers a `Result`, `String::push_str` does not) compiles in the
bare-metal profile alone, and a workspace that holds it beside an application crate fails to
compile, loudly, in that crate.

**A probe holds the decision.** `backends/rust/probes/feature-unification` is a workspace of a
bare-metal crate (no features, the `portable-emit` machine, its own `heapless::Vec` pushed through
`BoundedPush`) and an application crate (the defaults, with code that compiles only where
`SceString` is `String` and the HTTP processor exists). The `nostd-mcu` gate checks the workspace
on the host and builds the bare-metal crate alone for `thumbv7em-none-eabihf`; the second build
fails if a feature of the application crate reaches it, since that target has no `std`. The two
steps replace the two builds `portable-emit` made of itself, which they contain.

**The refusals name what is true now.** `codegen/no-std-script-not-supported` and
`codegen/no-std-http-not-supported` said the runtime's "no_std feature is incompatible with" the
script engine and `http-send` features. They now say that a script engine needs an allocator the
runtime without `std` has not, and that the BasicHTTP processor is part of the `std` feature
`http-send` asks for. A diagnostic's id excludes its message, so no id moved.

## Consequences

- A downstream bare-metal crate writes
  `sce-rust-runtime = { ..., default-features = false }` and nothing else. An application crate
  that takes the defaults writes nothing new; one that wrote `default-features = false` to leave
  out `http-send` writes `default-features = false, features = ["std"]`, as `sce-rust-lua`,
  `sce-rust-mesh`, `sce-rust-world`, `sce-rust-scenarios`, `sce-rust-host-features` and
  `sce-specs` now do. Before, `default-features = false` alone meant the `std` profile; it now
  means the bare-metal one, which those crates would have met as missing names.
- The bare-metal build compiles the same code. Its features were `no_std` (which turned on
  `heapless`) with `http-send` and `sce-portable-bytes/alloc` off; they are now none, with
  `heapless` a plain dependency and the same two off, so every `cfg` in the crate evaluates as it
  did. The footprint budget is expected to hold unchanged and is re-measured on the first gate run.
- Those crates now get `sce-portable-bytes/alloc` with `std`. In this workspace they always did,
  through `sce-build`'s default dependency; a lone build of one of them used to hold `SceBytes` in
  a fixed `heapless::Vec` inside the `std` profile, a combination nothing chose.
- A host test run of a workspace runs a bare-metal crate's tests against the `std` profile, where a
  bounded store cannot overflow. Bounded behaviour is tested by a build of that crate alone, as the
  queue-size probe does on the MCU target.
- The RFC's §5.J.2 text still spells the old feature; the RFC is the ledger's mirror and is not
  edited here, and this ADR is where the spelling changed.

## Alternatives considered

- **Delete the `compile_error!` and keep `no_std`.** The workspace would have compiled the
  runtime and then failed in the application crate, which lost every `std` module, or kept
  compiling with its strings bounded at 256 bytes without a sign.
- **Make `http-send` inert under `no_std`.** It would have added a silent loss to the same
  subtraction: an application crate beside a bare-metal one would send no HTTP request and be told
  nothing.
- **Both profiles in one build, the profile chosen by type.** The engine, its events and every
  generated machine would take the profile as a type parameter (as `StatePolicy::EventQueue` and
  `ScheduledSendId` already choose storage per machine), and `std` would only add the allocating
  profile. A bare-metal crate would keep its bounded types even inside a unified host build. It
  changes the public types of the default application build and every generated machine, against
  the requirement that build stay as it is, and the image it would protect is already built alone.
  It is the direction to take if a unified host test run must exercise bounded behaviour.
- **Name the feature `alloc`.** The profile needs more than an allocator: `HashMap`,
  `std::error::Error`, the system's randomness and clock. A no-`std` profile with an allocator would
  be a third, additive feature between the two; nothing asks for it.

## Questions left open

Answered by the owner on 2026-10-21; the answers are the amendment below, and the questions stand
here as they were asked.

1. **`no_macrostep_diagnostics` still takes away.** It removes `truncated_macrosteps` and its
   siblings, so a build that unifies a crate naming it with one that reads them fails to compile in
   the reader. The failure is loud, never a silent loss of the report, which is the property the
   opt-out was chosen for on 2026-08-21 ("a consumer who does nothing must keep the report"). An
   additive `macrostep-diagnostics` in `default` would drop the report from every bare-metal crate
   that writes `default-features = false`, the opposite of that decision; accessors that answer "not
   recorded" would change the type every reader reads. The choice is the owner's.
2. **Whether `http-send` should take the HTTP processor out of a `std` build that does not name
   it.** Six crates here ask for `std` without it and still compile the processor. Gating it would
   make the feature mean what it says, and would need the engine's BasicHTTP route and the
   generator to agree on what a `std` build without it does with an HTTP send.
3. **The forge `bounded_collection` template emits `cfg(feature = "no_std")` into a generated forge
   crate**, naming that crate's own feature, the same subtracting shape. It is the consumer's
   feature, not this crate's, and is not changed here.

## Amendment, 2026-10-21: the three questions, answered toward features that only add

The owner's rule, which decided all three: a feature only adds, so that one Cargo build can unify
a crate for a microcontroller with a crate for an application processor.

### 1. The macrostep report is the feature `macrostep-diagnostics`, in `default`

```toml
default = ["std", "http-send", "macrostep-diagnostics"]
macrostep-diagnostics = []
```

Every `cfg(not(feature = "no_macrostep_diagnostics"))` is `cfg(feature = "macrostep-diagnostics")`.
The report is `truncated_macrosteps`, `last_truncated_macrostep_state`, `truncated_event_chains`,
`last_truncated_event`, the counters behind them and the log line of a refused macrostep; the bound
(`MAX_MACROSTEP_MICROSTEPS`, the external-event budget, `last_macrostep_truncated`) is in every
build, as before.

- **A consumer who writes nothing keeps the report**, which is the 2026-08-21 decision: it is in
  `default`.
- **A bare-metal crate that writes `default-features = false` does not carry it**, the same
  pattern as `std`: the counters are per engine, which is the RAM the opt-out was offered to
  save. The question above called this "the opposite of that decision"; the owner weighed it and
  chose it, because the crate that writes `default-features = false` has stated what it asks for,
  and a feature that removes cannot be unified. A bare-metal crate that reads the report asks for
  `macrostep-diagnostics`.
- **A unified host build gets it** whenever any crate of the build takes the defaults or names
  it, so an application crate that reads the accessors compiles beside a bare-metal crate that
  does not. The bare-metal crate's firmware, built alone for its target, gets what it asked for.
- **`no_macrostep_diagnostics` is removed with no alias**, for the reason `no_std` was: an empty
  feature of that name would say the opposite of what it does. Cargo refuses a manifest that still
  names it, with the feature named, and the repair is to delete it; a bare-metal crate that named
  it already has, with `default-features = false`, the build it asked for.
- **An application crate that writes `default-features = false`** to leave out `http-send` names
  `macrostep-diagnostics` beside `std` when it reads the report or wants the refusal logged. In
  this repository `sce-rust-tests` reads it and names it; the library crates that ask for `std`
  alone (`sce-rust-lua`, `sce-rust-mesh`, `sce-rust-world`, `sce-rust-scenarios`,
  `sce-rust-host-features`, `sce-specs`) read nothing of it and do not ask, so their lone builds
  carry no report and the application that links them decides.

What holds it: the application crate of `backends/rust/probes/feature-unification` reads
`truncated_macrosteps` and `truncated_event_chains`, and the bare-metal crate beside it asks for
nothing, so the gate's host `cargo check --workspace` fails if the union loses the report and its
thumb build of the bare-metal crate alone builds the runtime without it. The footprint probe weighs
the same two builds it weighed before: `TOTAL_BYTES` with its `macrostep-diagnostics` feature
(formerly no feature), `TOTAL_BYTES_NO_DIAGNOSTICS` with no feature (formerly
`no_macrostep_diagnostics`). The code each build compiles did not change, so both figures are
expected to hold; they are re-measured on the first run of the `nostd-mcu` gate.

### 2. `http-send` is the HTTP processor, and a `std` build without it refuses the send

`http-send` gates what it names: the `http` module (`HttpSendRequest`, `HttpSendResponse`),
`Engine::set_http_send_callback` and the callback behind it. `default` keeps it, and it still asks
for `std`.

A `std` build without it has no BasicHTTP processor, and a BasicHTTP send there names a type the
platform does not support. W3C SCXML 6.2 answers that case already ("If the SCXML Processor does
not support the type that is specified, it MUST place the event error.execution on the internal
event queue"), and the runtime already has the place it decides it,
`helpers::send::is_supported_send_type`, which the generated `typeexpr` check calls. That function
now counts the BasicHTTP type only with `http-send`, and every BasicHTTP route asks it:

- **The generated send site.** The generator cannot see the runtime's features, so the Rust
  template wraps the BasicHTTP arm in a run-time question to that function, asked before the
  payload is read, as the build-time refusals are: in a build without the processor the send
  raises one `error.execution` carrying its send id, with the words the unsupported-type arm uses,
  posts nothing and ends its block (W3C SCXML 4.9). With the processor the arm is the one it was.
- **`Engine::perform_http_send` and `Engine::schedule_http_send`** stay in every `std` build,
  because a generated machine names them whatever its build's features are, so one generation
  compiles in both builds. Without the processor they refuse the same way, and a delayed send is
  refused when it runs rather than armed for a deadline nothing could perform. What reaches the
  engine's refusal is a host's own call, or a delayed send a saved state carried from a build that
  had the processor; its deadline refuses it as an unregistered host processor's is.

The six library crates that ask for `std` without `http-send` no longer compile the processor;
none of them registers a transport for it, and `sce-rust-scenarios`, which compiles the
`static_send_http` machine, replays no scenario of it. `sce-rust-tests` names `http-send`, and
the W3C suite manifest
`sce-codegen generate-w3c` writes names it, so the W3C C.2 tests run as before. The text of
`codegen/no-std-http-not-supported` now says the processor is the `http-send` feature, which asks
for `std`; its id did not move.

What holds it: `a_basic_http_send_needs_the_http_send_feature` in the runtime's tests and
`helpers::send`'s `supported_send_types`, each with one half for each build. The default build runs
the half with the processor; the `nostd-mcu` gate now lints and tests the runtime with
`--no-default-features --features std`, the one build in this repository with neither
`http-send` nor `macrostep-diagnostics`, and that run is the other half.

### 3. A generated bounded collection reads its crate's `std`, which adds

The forge `bounded_collection` template keys its slot storage on the consuming crate's own `std`
feature: `cfg(feature = "std")` is the heap `Vec<Option<T>>`, and `cfg(not(feature = "std"))` is
the `heapless::Vec<Option<T>, CAPACITY>` reached through `sce_forge_runtime::heapless`. A
consuming crate declares

```toml
[features]
default = ["std"]
std = []
```

and a bare-metal crate depends on it with `default-features = false`, the shape of the runtime's
own features. The feature is the consumer's, so the generator cannot rename it in the consumer's
manifest. What a crate that declared `no_std = []` meets:

- its microcontroller build, which set `no_std`, gets the bounded storage as before, since it has
  no `std` feature to turn on;
- its application build, which left `no_std` off, gets the bounded storage too where it had the
  heap one, and the compiler warns that `feature = "std"` is not a feature of the crate
  (`unexpected_cfgs`), which a crate that denies warnings sees as an error;
- the repair is the manifest above, and `no_std` can be deleted, since the generated code no
  longer reads it.

A crate that declared neither feature compiled the heap storage before and compiles the bounded
one now; both compile against `sce-forge-runtime`, which re-exports `heapless` in every build, and
the slot count is `CAPACITY` either way.

The template's tests read the new spelling, and the compile probe of a composite element declares
`std = []` and leaves it off, the build a bare-metal crate gets. No committed generated tree holds
a bounded collection, so nothing is regenerated for this.

## Amendment, 2026-11-25: the `log` facade is the feature `log`, in `default`

A downstream bare-metal consumer, whose release library is to carry no diagnostic output, found the
globals of the `log` crate in it (the logger, its state, the level filter and the logger that does
nothing; nine symbols), linked from this runtime, though it installs no logger. The runtime depended
on `log` in every build: `pub use log` stood at the crate root without a `cfg`, and each
`sce_log_*!` macro expanded to `$crate::log::<level>!(target: "sce", ..)` in every profile. A
crate cannot take a dependency of a crate it depends on away, so only a feature here could.

```toml
default = ["std", "http-send", "macrostep-diagnostics", "log"]
log = ["dep:log"]
```

- **With `log`** nothing changed: the crate depends on `log`, re-exports it as
  `sce_rust_runtime::log`, and each `sce_log_*!` call is one record at its level under the target
  `sce`. The five calls of the `invoke` module that named `log::debug!` directly now go through
  `sce_log_debug!` like every other call of the crate, so their target is `sce` too, where it was
  the module's path.
- **Without it** the crate does not depend on `log` and has no re-export, and each `sce_log_*!`
  expands to a branch never taken that holds `format_args!` of the call's arguments: the call is
  type-checked as before, so a call site that compiles in one build compiles in the other, and its
  arguments are not evaluated. The choice is made by a `cfg` on the definition of the macros' one
  expansion (`__sce_log!`, `helpers::logger`), which is read in the runtime's build; a `cfg!` in
  the body of an exported macro would read the features of the crate that calls it.
- **A consumer who writes nothing keeps every record**: the feature is in `default`. A crate that
  writes `default-features = false` has stated what it asks for, as with `macrostep-diagnostics`,
  and names `log` when it installs a logger and wants the engine's records. In this repository the
  crates that install one name it: `sce-rust-tests` (its tests' `env_logger`),
  `sce-rust-peer-capi` and `sce-rust-relay-server` (the sinks they install, which reach the
  runtime only through crates that ask for `std` alone). The library crates that ask for `std`
  alone do not ask for it, and the application that links them decides.
- **It only adds.** A crate that names `sce_rust_runtime::log` asks for the feature and still
  compiles in a build where another crate asked for nothing; a crate that calls `sce_log_*!`
  compiles in both.

What holds it: `backends/rust/runtime/tests/the_runtime_logs_only_with_the_log_feature.rs`, with
one half for each build (the default build runs the half that reads the records a capturing logger
was handed; the `nostd-mcu` gate's `--no-default-features --features std` run is the other half,
which holds that a call evaluates none of its arguments), and the feature-unification probe, whose
application crate reads `sce_rust_runtime::log` in the host build of the union and whose
bare-metal crate calls `sce_log_debug!` in both its builds, the thumb one without the facade. The
footprint probe's bare-metal images no longer link the facade, so their figures may move; the
`nostd-mcu` gate weighs them on its next run.

## Amendment, 2026-12-07: no crate denies warnings, and a lane builds the newest releases

A crate in another workspace took `backends/rust/scenarios` by path, whose build script links
`sce-build`. Its own lockfile resolved libxml 0.3.28, where this tree's held 0.3.8, and 0.3.26 had
deprecated `SchemaParserContext::from_file`, which `sce-build`'s XSD validator called. Every member
of this workspace inherited `[workspace.lints.rust] warnings = "deny"`, and cargo caps the lints of
a registry or git dependency but not of a path one, so the deprecation was a hard error in that
crate's build, on a line it could not change. Two defects met there: a lint level that reached a
dependent's build, and a requirement (`libxml = "0.3"`) that admitted releases no check had built.
The validator now makes its parser context with `try_from_file` and refuses with the errors it
returns; `sce-build` requires libxml 0.3.26, the first release that has it. libxml has declared
Rust 1.88 since 0.3.21, so `sce-build` and the eight packages that build with it declare 1.88; the
runtimes, which depend on none of them, keep the floor above.

### 1. A crate a dependent compiles denies no warnings; the checks do

No package a dependent can compile denies the `warnings` group, in its source
(`#![deny(warnings)]`, `#![forbid(warnings)]`) or in its manifest (a `[workspace.lints]` level
its members inherit). A warning is a fact about the compiler and the dependency releases a build
meets, and a dependent picks both: a new release of either turns a crate that denies warnings into
a build failure nobody downstream can repair. The workspace table keeps its other settings (the
cfgs a build may set) and no level for `warnings`.

Warnings stay errors in this repository's own builds, where the release (rust-toolchain.toml) and
the dependencies (Cargo.lock) are pinned, so a warning there is one a commit made.
`scripts/lib/rust_warnings.sh` adds `-D warnings` to `CARGO_BUILD_RUSTFLAGS`, which cargo joins
with the other rustflags a build is given, and is sourced by:

- the gate library, so every gate: every hosted lane runs its Rust through `scripts/gate`, and so
  does every bx unit of a push or a landing;
- the mutation harness, so a mutant is judged alike run by hand and by `mutation-rounds`;
- the two hosted steps that build the generator before their gate does (`nl-ir-closure.yml`,
  `ecma262-lowered-kotlin.yml`), so the gate finds that build fresh.

Where the flag does not reach, and why that is right or covered:

- the `rust-version` gate sets `RUSTFLAGS="--cap-lints warn"` on purpose: it holds that each
  package compiles with the oldest release it declares, whose warnings differ from the pinned one's;
- a `thumbv7em-none-eabihf` build takes that target's rustflags from `.cargo/config.toml`, which
  replace `build.rustflags`: `nostd-mcu` runs clippy with `-D warnings` for the runtime and the
  JSON text writer there, and the probes under `backends/rust/probes`, which no dependent compiles,
  keep their own `#![deny(warnings)]`;
- a registry or git dependency is compiled with its lints capped, as before.

Lint attributes that name a property of a crate's own code stay: `forbid(unsafe_code)`,
`deny(unsafe_op_in_unsafe_fn)`, `deny(clippy::...)`. A dependency or compiler release does not
create a violation of one.

What changes besides: a crate outside the workspace that a gate builds (the consumer crates under
`tests/`, a crate a test generates and builds, the crates the CMake tree lowers to) builds with
`-D warnings` too, where it built on rustc's defaults. What holds it: the registry self-test's case
`no-crate-a-dependent-compiles-denies-warnings` refuses a `warnings` level in the workspace table
and the attribute in a member's crate root, the probes excepted.

### 2. A lane builds the workspace against the newest compatible releases

`latest-dependencies.yml` runs the gate `latest-dependencies` once a week and on every change to a
`Cargo.toml`. It moves the lock to the newest semver-compatible release of every dependency
(`cargo update`), checks every target of the workspace with `-D warnings` in a target directory of
its own, runs the library and binary unit tests, and puts the checkout's lock back. Not the
integration suites: they hold the tree to what it commits, and outputs keyed by the committed lock
(docs/adr/0097) move with any other. Its verdict reads the registry as it stands the day it runs,
so it is `ci_only`, no cache keeps it, and it gates no merge. A red names a release a requirement
admits that the tree does not build or pass with: the requirement is raised past it and the code
fixed for it, or bounded below it with the reason beside it.

Until 2026-12-25 the targets were built and not checked, which linked a program for each integration
suite the lane does not run. The hosted runner did not hold that. None of the thirteen runs from
2026-12-17 to 2026-12-25 passed, and of the seven whose logs were read two named a release: rustls,
whose `ring` provider had been deprecated, and minijinja 2.24, which prints a boolean as `True`
(both repaired since). In four the runner was shut down in the middle of the build, and in the last
the disk was full before the first unit test, so those five judged no dependency. `cargo check` says
every warning and error of the compiler; what it leaves to the unit tests and to the lanes of the
pinned lock is a link that fails.

### 3. The lowest releases a requirement admits are not built, and a requirement moves with its use

Building against the declared minimums needs a nightly cargo (`-Z minimal-versions`, or
`-Z direct-minimal-versions`, the one that lowers only this workspace's own requirements, since
many published crates' transitive minimums do not build at all; `cargo-minimal-versions` drives
the same flags). The tree pins a nightly for what only a nightly does (`SCE_RUST_NIGHTLY` in
`scripts/lib/rust_toolchains.sh`: Miri, ThreadSanitizer, the threaded emscripten tree), and no lane
builds the workspace with it; a lane for minimal versions would be the first, and this ADR does not
add one. Instead a requirement names the lowest release the code is known to need, and a commit that
starts using an item added in a later release raises the requirement to it in the same commit, as
`sce-build`'s libxml requirement moved to 0.3.26 with `try_from_file`. The residue: a requirement
left below a release the code needs is found by a dependent whose lock holds an older release, not
by a check. When a nightly lane that builds the workspace exists for another reason,
`-Z direct-minimal-versions` goes into it.

## Amendment, 2026-12-07: generated Rust names no feature of the crate that includes it

A consumer that includes a generated codec and declares no `alloc` feature of its own builds with
warnings, and with `-D warnings` does not build: the unit wrote `#[cfg(feature = "alloc")]` on its
`extern crate alloc`, its `VecSink` import and its `encode_to_vec`, and a `cfg` in an included
unit is read against the features of the crate it is compiled in (`unexpected_cfgs`). Section 3
of the 2026-10-21 amendment took the same shape for a bounded collection, keyed on the consumer's
`std`. Each asked the consumer to declare a feature for code it never wrote, and the answer it gave
was its own, not the runtime's, which is the one that has the heap or not.

The rule, over every Rust unit the generator prints: **a generated unit names no feature of the
crate that includes it.** What exists only with a runtime's feature is declared through the
runtime, which reads its own feature where it is built. Cargo turns a feature on for the runtime
once any crate of a build asks for it, so a build holds one answer, and the unit exists exactly
where the runtime that provides its items does.

- **`sce_forge_runtime::with_alloc!`** takes items, or the items of an `impl` block, and gives them
  back where `sce-forge-runtime` is built with `alloc` and nothing where it is not. It is defined
  twice, once under each answer of the runtime's own `cfg`, which is the shape the 2026-11-25
  amendment gave `__sce_log!`. A codec declares its `Vec` and `VecSink` imports and each
  `encode_to_vec` (of the value, its owned form and its view) inside it.
- **`sce_forge_runtime::__private::Vec`** is the vector such a unit names, re-exported with
  `alloc`, so the unit writes no `extern crate alloc`.
- **`sce_forge_runtime::slots::Slots<T, N>`** holds a bounded collection's `N` slots, on the heap
  with the runtime's `alloc` and in the value without it. It replaces section 3 of the 2026-10-21
  amendment: the collection reads no `std` of its consumer, and a consumer that declared
  `std = []` for it may delete it. A collection reads and writes its slots by their index through
  the slice they deref to, as it did through either vector.
- **The features that existed only for generated code are gone.** `sce-rust-mesh` had `alloc`,
  on by default and refused off, because its generated envelope codec read it; it now asks for
  `alloc` of the runtime crates it depends on, and `sce-rust-browser-node` no longer names it.
  The probe `nostd-codec-frame`, the scratch crates of `check_noalloc_codec.sh` and
  `check_clippy_codec.sh` and the conformance harness of `forge_conformance` declared `alloc` or
  `std` only so the goldens' `cfg` was a known one; they declare nothing, and the clippy crate
  asks for the runtime's `alloc` on its dependency instead.

Two things a unit prints keep a feature, and neither is the runtime's to answer. A feature a
document declares for a variant arm (docs/adr/0072) or a feature model (docs/adr/0057) is the
author's, spelled for the crate they build; the generator prints it because the document names it.
The predicate a deployment's `--gate <codec>=<cfg>` gives a codec is written by its author too.

What holds it: `sce-build/tests/a_generated_rust_unit_names_no_feature_of_its_crate.rs` prints
every document of `tests/forge/resources` (a codec's view besides), a bounded collection with its
element and a statechart, and finds no `cfg` predicate of any printed file that names a feature;
`backends/rust/forge-runtime`'s own tests hold `with_alloc!` to the runtime's `alloc` and `Slots` to
`N` slots, each empty when made. Every committed Rust tree that holds a codec or a bounded
collection is regenerated.

### A generated unit names no crate but its runtime

The same consumer, depending on `sce-forge-runtime` alone, met `E0432` in an algorithm that returns
a byte string (`use sce_portable_bytes::SceBytes`) and in an enum unit
(`impl ::sce_portable_bytes::MapKey`): a unit named the crates behind the runtime by their own
names, so each was a line the consumer's manifest had to carry, and the manifest of every crate in
this repository that includes generated code carried it. The rule, beside the one above: **a
generated unit names the runtime crates of its contract and no crate behind them.** A forge unit
names `sce-forge-runtime`; a machine names `sce-rust-runtime`; a unit of the test profile runs on
the machine's runtime and names it too; a link's unit names `sce-link-runtime` and the host's
`tokio`, which its public signatures carry, so the consumer names them already.

- **`sce_forge_runtime::portable`** (the re-export of `sce-portable-bytes` the runtime already had)
  is the path every forge unit names a bounded text, byte string, list, map, slot index or decimal
  by, in its types, its `MapKey` impls and its imports.
- **`sce_forge_runtime::regexp`** re-exports `sce-rust-regexp` under the runtime's new feature
  `regexp`, which `grammar-text` turns on: the walk of a regular language and the normal forms of a
  text a unit or a machine calls. The crate needs Rust 1.87, so only a build that calls it asks.
- **`sce_forge_runtime::critical_section`** re-exports the `critical-section` crate under the
  runtime's feature of that name, which a `shared` buffer pool on a target without 64-bit atomics
  takes its generation word under.
- **The dependencies that existed only for generated code are gone**: `sce-portable-bytes` from
  `sce-seam-conformance` (now on `sce-forge-runtime`), `sce-rust-scenarios`, `sce-rust-world` and
  the server's test crate, and `sce-rust-regexp` from `sce-rust-scenarios` and `sce-rust-tests`,
  which ask for the runtime's `regexp` instead. A crate whose own code names `sce-portable-bytes`
  keeps the dependency for that code.
- **The runtimes' floor is Rust 1.85**, the forge runtime's number, because a generated unit names
  only its runtime. `sce-rust-runtime` holds a generated enumeration (`generated/error_reason.rs`,
  the reasons an engine raises an error for), `sce-link-runtime` the seams of the link and
  `sce-seam-conformance` the seams it proves, and each of those units names
  `sce_forge_runtime::portable`. So each depends on `sce-forge-runtime`, `sce-rust-runtime`
  unconditionally with no feature (`record-cbor` adds its `alloc`), since the bare-metal profile
  holds the enumeration too; and each declares 1.85, past the workspace's 1.75, as does
  `sce-rust-lua`, which depends on `sce-rust-runtime`: a package builds with no Rust older than a
  dependency asks. The leaf crates the runtimes are built from (`sce-portable-bytes`,
  `sce-json-text`, `sce-decimal`, `sce-contract-observer` and the others that name no generated
  unit) keep 1.75. The alternative, a generator argument only a runtime's own tree passes naming
  the path its units reach the portable types by, was declined: it would thread a knob through
  every printer for one crate, and a unit would no longer be the same text in every crate that
  holds it.
- **A unit of the tier `none` (an enum, a union, a seam) names the runtime too**, for its
  portable types alone. Its `Runtime:` header line keeps stating the tier, the runtime calls the
  unit makes, and not the crates it names: those are the contract's.

What holds it: `a_printed_forge_unit_names_no_crate_but_its_runtime` in
`sce-build/tests/generated_rust_names_only_declared_crates.rs` prints every document of
`tests/forge/resources` and finds no root of a printed file that names a crate of the workspace's
lock file past the runtimes its kind's contract allows, and every suite that compiles generated
Rust with `rustc` (`sce-build/tests/common/rust_runtime.rs`, the conformance harness of
`forge_conformance`) links `sce-forge-runtime` alone, so a unit that named another crate does not
compile there.

## Amendment, 2026-12-23: the runtime's records are numbers a sink is handed, and `log` is their adapter

ADR 0244 makes each place the runtime reports on itself an event of a fixed number with typed values, handed to a
sink a program installs, with the text in a catalog outside the image. The features become:

```toml
default = ["std", "http-send", "macrostep-diagnostics", "log"]
log = ["dep:log", "log-sink"]
log-sink = []
```

- **`log-sink`** adds the sink (`log_seam::LogSink`, `log_seam::set_sink`): each place hands its record to the
  installed sink, or to nothing. It needs no `std` and no allocator, so a bare-metal crate may ask for it and keep
  or send its records as numbers; its image holds no template and no formatting.
- **`log`** asks for `log-sink` and adds the adapter that writes a record to the facade, with no sink installed,
  in the text it always had. What the 2026-11-25 amendment says of it holds otherwise: the dependency, the
  re-export and the exported `sce_log_*!` macros, which crates and generated code outside the runtime still call.
- **A crate that asks for no feature** gets what it got: no record, no facade.

It only adds, as before: a crate that installs a sink compiles in a build where another crate also asked for
`log`, and its sink then takes every record of the runtime's places. The `nostd-mcu` gate weighs the bare-metal
image with neither, with a sink and with `log` (ADR 0244, D7).

## Amendment, 2026-12-27: cargo refuses a build that warned, and no flag of the compiler says so

The amendment of 2026-12-07 put `-D warnings` into `CARGO_BUILD_RUSTFLAGS` for every build of the
checks. Its policy stands: a crate denies no warnings, the checks do. How it is said moves to cargo,
which has read `build.warnings` since 1.97: `scripts/lib/rust_warnings.sh` exports
`CARGO_BUILD_WARNINGS=deny` and touches no rustflag. Cargo calls the compiler as it would without it,
prints every warning, and ends in failure before it runs a test.

What the flag cost:

- **A build with it and one without it shared nothing.** Cargo's fingerprint holds the rustflags, of
  the dependencies too, and so does the key of every compile cache. A mutation round, which has to
  build a mutant whose warnings refuse nothing, would have compiled every crate a second time.
- **It did not reach every build of a check.** A caller's `RUSTFLAGS` and a target's own rustflags
  replace `build.rustflags`: a build for `thumbv7em-none-eabihf`, and any that names flags of its own.
  Each of them is now held like the others.
- **It named one crate at a time.** An error ends a crate's compile and everything that depends on it.
  A refusal after the build names every crate that warned.

What is decided with it:

- **A kept build is refused like the one that made it.** Under the flag a warning was an error, and
  nothing was kept of the compile. Now the compile is kept with its warning, and cargo counts the one
  it replays, from its own target directory or from a compile cache. If it did not, a check would pass
  on the second run what it refused on the first.
- **A dependency of a registry refuses nothing**, as before: its lints are capped. **One taken by path
  does**, wherever its workspace is, as before: the consumer crates under `tests/` take this
  checkout's crates so.
- **The setting is an environment variable, and no line of `.cargo/config.toml`.** That file is read by
  whoever runs cargo in the checkout, and a project that builds SCE with CMake does, with a compiler of
  its own choosing.
- **`rust-version` says `warn` itself**, beside its `--cap-lints warn`, for the reason it always had.
- **`cargo clippy … -- -D warnings` stays.** It is an argument to clippy and not to the compiler: cargo
  hands it to the workspace's own crates alone, so it is in no dependency's build, and the command a
  person runs by hand carries it too.
- **`RUSTDOCFLAGS="-D warnings"` stays.** It reaches rustdoc, whose output no compile reads.
- **Bazel's builds are untouched.** No rule of `tools/bazel` denies a Rust warning.

One limit. sccache hashes every variable named `CARGO_*` but four, so a build given another value by
environment is another entry of the hosted lanes' compile cache. A caller that wants the warnings shown
and the entries shared says so on cargo's command line, `--config 'build.warnings="warn"'`, which wins
over the environment and which no key holds.

What holds it: `sce-repository-tests/tests/a_build_that_warned_is_refused_by_cargo.rs` builds probe crates as a
check does. A warning of a member and one of a test target are refused, the second before the test
runs; one of a registry's crate is not; and a build answered from cargo's target directory, or from a
compile cache, is refused like the one that compiled.

## Amendment, 2026-12-27: a mutation round refuses no warning

A mutant was built as the gates build the tree, with every warning refused, and the harness gave the
reason: a mutant is then judged alike run by hand and by the lane. That sentence is given up. Judging
alike never needed the refusal, only that both runs do the same, and what the refusal did was to answer
another question. A round asks whether a test notices the mutation. A mutant that leaves a parameter
unread is refused by a lint before any test ran, so the verdict was "does not compile", which says
nothing of the tests: about 25 casefiles stood so on 2026-12-27. Where an author saw it in time, the
edit was bent until no lint spoke, and the mutant judged was not the one meant.

- **The baseline and every mutant are built with their warnings shown and none refused**, in Rust by
  `scripts/mutate`. The true code is held as before: every gate that compiles it refuses its warnings,
  and none of them compiles a mutant.
- **The refusal is taken out of the environment of everything a round starts**, and not of its own
  builds alone. A regeneration builds the generator, a CMake tree runs cargo, and many tests do. In a
  test, a refused warning would read as a test that noticed the mutation, which is worse than a round
  that judged nothing.
- **The round's own builds keep the variable and overrule it on cargo's command line**, the case the
  limit above provides for: they share the compiled dependencies of the gates.
- **The same for C and C++, by the launcher of the round's tree.** There the refusal is an argument of
  the compiler, `-Werror`, and a compile cache answers for the arguments. A tree configured without it
  would share no compile with the C++ suite, whose entries hold nearly all that a round builds. So
  `scripts/prepare_ctest_tree.sh` puts `scripts/lib/compile_showing_warnings.sh` in front of the
  compilers. It compiles as the gates do, and where a warning alone refused that, compiles once more
  without `-Werror`. It does so only for what a round starts (`SCE_COMPILER_WARNINGS`), so a gate that
  builds in the same tree refuses what it always did.
- **A mutant no compiler takes stays INCONCLUSIVE**, with the compiler's first error in the verdict.

What holds it: `sce-repository-tests/tests/mutation_a_mutant_that_warns_is_judged.rs` starts a round as the gate
does, over a crate that warns, with a mutant that leaves its parameter unread, and holds the launcher to
what it compiles. `a_mutation_round_rebuilds_only_what_its_tests_run` runs a round over a C project that
refuses warnings, and `mutation_rounds_selection` holds the preparation to the launcher.

## Amendment, 2026-12-28: one run of a check names every lint

The amendment of the day before on cargo's own setting left clippy its `-- -D warnings` and rustdoc its `RUSTDOCFLAGS`. Both go.
`-D warnings` makes a lint an error, an error ends the compile of its crate, and cargo then compiles nothing that
depends on the crate, with `--keep-going` or without. So one run named the lints of the lowest crates that had one.
That night a lint of `sce-rust-session-store` hid one of `sce-rust-mesh`, and two lints took three runs of the
workspace to find.

- **`build.warnings` refuses the lints of clippy and rustdoc too.** Cargo counts what each prints as it counts the
  compiler's, for a crate it compiled and for one whose output it kept. So a check says `-D warnings` nowhere, and
  `scripts/lib/rust_warnings.sh` is the one place that says a warning is refused.
- **Every `cargo clippy` and `cargo doc` of a check says `--keep-going`.** Cargo stops at the first crate whose
  warnings it refuses; told to go on, it compiles what depends on that crate too, since the crate itself compiled.
  The setting alone hides as much as `-D warnings` did: a run of the test below without the word named the lower of
  two crates and not the one above it.
- **Every `cargo clippy` of a check ends in `-- --cap-lints warn`.** A lint can be an error without the command:
  clippy's correctness group is by default, and the crate roots here that say `#![forbid(unsafe_code)]` or
  `#![deny(clippy::undocumented_unsafe_blocks)]` are the lowest ones, beneath most of the workspace. Capped, such a
  lint is a warning, and refused at the end with the others. Nothing it refused before is allowed by it.
- **Every command of `workspace-compiles` refuses.** While it ran three, the last alone did. It compiles in one since,
  and asks a second for the dependencies that one cannot judge (docs/adr/0196, the amendment of 2026-12-28 on it).
- **The unit tests of the libraries and those of the programs are a command each.** Cargo judges a package's
  `[dependencies]` where a command names its library and every program, and `cargo test --lib --bins` has of a
  program its unit tests alone. Those stand on the `[dev-dependencies]` too, so `latest-dependencies` was told on
  2026-12-28 that `sce-rust-suite-runners`, which has programs and no library, does not use a crate that its test
  targets do. For either word alone cargo judges none, and `workspace-compiles` asks the question.
- **A compile error still hides what stands on its crate.** No setting changes that, and `--keep-going` has the
  lint and the last command of the compile go on to what does not stand on it.

What stays: `rust-version` refuses no warning, for the reason above, and its older cargos do not know the setting;
the probes under `backends/rust/probes` deny warnings in their own source, each a leaf; and a test that compiles
generated code with `rustc -D warnings` compiles one crate, which hides nothing.

What holds it: the registry's self-test refuses a script or a workflow that makes a warning an error, lints without the
cap, without the setting or without `--keep-going` (`lint_setting_refusals` in `tools/git-hooks/gate_registry.py`),
and a `cargo test` that names the libraries and the programs together (`tests_judging_dependencies`). The test that
amendment names lints and documents a crate and one that depends on it, and finds both in one refusal, of a new build
and of a kept one, and it has cargo judge a package of one program by each of these commands.
