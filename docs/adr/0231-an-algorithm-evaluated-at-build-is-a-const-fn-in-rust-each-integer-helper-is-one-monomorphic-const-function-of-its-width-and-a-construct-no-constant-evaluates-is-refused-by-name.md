# ADR 0231 — An algorithm evaluated at build is a const fn in Rust, each integer helper is one monomorphic const function of its width, and a construct no constant evaluates is refused by name

- Status: Accepted (2026-12-15), under the owner's standing rule: the most long-term correct, textbook structure, cost
  ignored; decided, not asked.
- Amends: ADR 0219 decision 2 (the stop): `stop::broken` is a `const fn`; a release build that links the standard
  library panics where it aborted, since no abort is a `const fn` on stable Rust; a build with neither debug
  assertions nor the standard library halts in place, as it did (D3). SCE_FORGE.md §3.4.1, "A proven operation in
  Rust": each helper is spelled by the module of its width, and an index is read as an `i128` (D2).
- Related: ADR 0092 (a test of an enum's value narrows it), ADR 0210 D8 (an algorithm that returns a byte string or a
  text is two functions), ADR 0219 D4 and D7 (a helper is copied only where its copy is no larger than its call; an
  index is compared with a length in `usize`).
- Requested by: a downstream consumer, 2026-12-15 (its key matcher builds static tables at compile time by evaluating,
  in a constant, the function that builds its plan at run time).

## Context

A consumer builds the tables it matches keys with in constants, by calling the same function its program calls at run
time, so the table and the program cannot disagree. Its key matcher is a generated Rust algorithm. Today that is a
`pub fn`, and its integer operations call `sce_forge_runtime::algorithm::proven::add::<T>` and its kin, generic over a
trait of the runtime (`CheckedInt`, `ShiftInt`). A constant calls only `const fn`s, and a `const fn` of stable Rust
calls no method of a trait (`const_trait_impl` is unstable). So two things are missing: the generated function is no
`const fn`, and the functions it calls could not be one.

The obligation SCE_FORGE.md §3.4.1 states must hold where the constant is evaluated as it holds where the program
runs: an operation the analysis proves stays the operator and is reached only where the proof is wrong, an operation it
cannot prove is checked and its overflow is the algorithm's failure, and a proof found broken stops. Evaluated in a
constant, the same judgement has to give the same answer, and a stop has to be a compile error.

## Decision

### D1. A document states that its algorithm is evaluated at build

`<sce:signature evaluated-at-build="true">` (the parser reads `true`, `1`, `false` and `0`, and refuses any other
value as `validation/invalid-attribute`; `schemas/sce-forge-ext.xsd` declares it; the forge AST carries it as
`evaluated_at_build`, and the review page as the closing clause `evaluated-at-build` of the algorithm's head). The
Rust backend prints such an algorithm `pub const fn` and holds its body to what a constant evaluates (D4, D5). An
algorithm that states nothing is printed as it was. An import of an algorithm carries whether its callee is evaluated
at build (`ImportContext::evaluated_at_build`), which a caller evaluated at build reads.

The choice is the document's and not the kind's. A kind-wide `const fn` would hold only if every construct an
algorithm can hold had a form a constant evaluates on the MSRV, and many have none:

- a buffer, a list or a text it builds, and every `<sce:append>`: the destination is a `BoundedList` written through
  its storage's trait;
- a text joined or tested, and an equality or an order of texts, byte strings or records: `format!`, `PartialEq` and
  `PartialOrd` are traits;
- a value that may be absent and `??`: `Option`'s combinators are no `const fn`, and a `match` over a generic
  `Option<T>` by value needs the unstable `const_precise_live_drops`;
- a real rounded to an integer, `max` and `min` (`Ord`), and a shift by a count not proven below the width, which
  reads `Option::unwrap_or`;
- a union, whose case is read through methods of its unit; a map or a set; a codec; a bounded collection;
- a `for` loop, which calls `Iterator::next`, and `?`, which calls `Try`.

A kind-wide rule would refuse every algorithm that holds one of them, or silently leave such an algorithm a `fn`. A
`const fn` is also a promise to every caller: a caller's constant that calls it stops compiling the day it is
`fn` again. So the document says it, a refusal names the construct that keeps it from being one (D5), and an
algorithm that says nothing promises nothing.

### D2. Each integer helper is one monomorphic `const fn` of its width, and the generator calls it by its width

`sce_forge_runtime::algorithm::checked` holds a module for each width, `checked::{u8, u16, u32, u64, i8, i16, i32,
i64}`, each with `add`, `sub`, `mul`, `div`, `rem`, `neg`, `narrow`, `shl`, `shr` and `ushr`, each a `const fn`
answering `Result<_, AlgorithmError>`; `algorithm::proven` holds the same modules with `add`, `sub`, `mul`, `div`,
`rem`, `shl`, `shr` and, for a signed width, `neg`, each a `const fn` answering the value. One macro writes each
module's functions from one body, so each operation at each width has one definition, which a call at run time and a
constant at build both call. The trait-generic helpers and their traits are gone.

- A proven `+`, `-`, `*` and `<<`/`>>` stay the operator itself, as SCE_FORGE.md §3.4.1 has them. A constant
  evaluates the body of a `const fn` with the overflow checks of the crate that defines it, so the operator wraps or
  panics at build exactly where it does at run time.
- A proven `/` and `%` compute the checked quotient and stop on none (ADR 0219, D2).
- A narrowing, an index and a checked shift's count are read as an `i128`, the integer every SCE integer and every
  index fits: `checked::u8::narrow(n as i128)?`, `checked::at(&data, i as i128)?`, `proven::at(&xs, i as i128)`,
  `checked::i32::shl(s, k as i128)?`. A literal stays bare and takes the type. A proven shift takes the `u32` number
  of places, `proven::i32::shl(s, n as u32)`, exact for every count below a width.
- `algorithm::at` and `at_ref`, generic over the index, stay for the statechart's text lowerings, which do not know
  the index's type; each is `checked::at` or `checked::at_ref` of the index as an `i128`, so the read has one
  definition still.

The spelling of every generated Rust algorithm and machine moves (`proven::add::<u32>(q, 1)` is
`proven::u32::add(q, 1)`), whether or not it is evaluated at build. One helper serves both, so there is no second
copy to keep equal to the first.

### D3. The stop is a `const fn`

`stop::broken` is a `const fn`, so every function that tests a fact with it is one too. Where debug assertions are
on, or the standard library is linked, it panics with its message, `panic!("{}", why)`, the form of a panic a constant
evaluates. Where neither is, it halts in place, `loop {}`, from one cold function: the spin hint ADR 0219 D2 put in
the loop is no `const fn`. A constant that meets either is refused where its crate is built: the panic is an error of
the evaluation (E0080), and the halt is an evaluation that does not end, refused by the `long_running_const_eval`
lint, denied unless the crate allows it.

This amends ADR 0219 D2 in one place. A release build with the standard library aborted the process; no abort is a
`const fn` on stable Rust (`std::process::abort` is not, `core::intrinsics::abort` and `const_eval_select` are
unstable), so such a build now panics, which a `panic = "abort"` profile ends as an abort. A build with the standard
library links the panic machinery already. A build without it, the bare-metal image ADR 0219 is written for, still
reaches no panic from the runtime, and `scripts/codec_frame_probe.sh` still holds that.

### D4. A body evaluated at build is written as a constant evaluates it

- A failure a `may-fail` body hands on is written as the `match` `?` stands for,
  `match e { Ok(sce_value) => sce_value, Err(sce_failure) => return Err(sce_failure) }`
  (`RustExpr::failures_handed_on_by_match`), and a `<sce:call>` of a `may-fail` callee made for its failure alone as
  `if let Err(sce_failure) = call { return Err(sce_failure); }`.
- A `<sce:foreach>` over the slice a parameter lends takes the first element by the slice's own pattern and keeps the
  rest, `while let [sce_first_b, sce_rest_b @ ..] = sce_walk_b { .. }`, with no index and no arithmetic of its own.
- An equality of two values of an enum compares the numbers they carry, `a.to_underlying() == b.to_underlying()`.
  `to_underlying` is a `const fn` of every generated enum, and the number names the value: a closed enum's variants
  carry distinct numbers, and an open enum is the number (ADR 0092).
- Every other expression is written as it is for any Rust algorithm.

### D5. A construct no constant evaluates is refused by name

The generator refuses, before it writes the body, a parameter, a local or a return of a type a constant does not hold
(a buffer, an optional value, a union, a map or a set, a record that holds a text or a list, a value of a codec), an
`<sce:append>`, a write of a map, a walk of anything but a byte string or a list a parameter lends, a record decoded
by a codec or copied whole from an element, an import of anything but an enum, an event schema and an algorithm
evaluated at build, and a build that counts ticks (`generate/unsupported-feature`). The expression lowering refuses
`null` and an optional form, a text joined by `+`, a comparison that is not of two numbers, two `bool`s or two
values of an enum, a real rounded to an integer, a test or a normal form of a text, a call that writes into a
destination, a call of the runtime's own readers, `max` and `min`, and a total shift
(`expression/unsupported-construct`). Each refusal names the construct and this decision, so a document is changed
where it says.

### D6. The other lanes

C11, C++, Go, Kotlin, Python, Swift and the Interpreter read the attribute and print the algorithm as any algorithm.
Their spellings do not move: the per-width helpers are the Rust runtime's. A `constexpr` C++ algorithm or a C one
evaluated where it is compiled answers no consumer's request, and C11 has no function a constant expression calls; a
later decision may add either under the same attribute.

### MSRV

The runtime's MSRV, 1.85, is the floor of a crate that calls an algorithm evaluated at build. What a constant
evaluates there: a `const fn` generic over `T: Copy` (1.61), `panic!("{}", s)` (1.57), a reference to a static and
a table read through it (1.83), arithmetic on floats (1.82), `<[T]>::split_at_checked` (1.80), slice patterns, and
each integer type's inherent `checked_*`, `wrapping_*` and `saturating_*` methods.

## Consequences

- A consumer marks the document of each algorithm its constants call `evaluated-at-build="true"` and regenerates. A
  refusal names what of its body no constant evaluates; the algorithms it calls are marked too.
- Every generated Rust algorithm and machine changes its spelling of the runtime's helpers (D2), so every committed
  generated Rust tree and every Rust algorithm golden is generated again. A hand-written call of the runtime's
  helpers moves the same way: `proven::add::<u32>(a, b)` is `proven::u32::add(a, b)`, `algorithm::add::<u32>(a,
  b)?` is `checked::u32::add(a, b)?`, `narrow::<u8, u32>(n)?` is `checked::u8::narrow(n as i128)?`, and an index of
  `proven::at` and `checked::at` is an `i128`. `CheckedInt` and `ShiftInt` are gone.
- A release build of the runtime with `std` panics at a broken proof where it aborted (D3).

## What holds the decision

- `sce-build/tests/an_algorithm_evaluated_at_build_is_a_const_fn.rs` generates the documents under
  `sce-build/tests/fixtures/build_time/`, holds each to `pub const fn` and the spellings of D4, builds a program
  whose constants call them and whose `main` calls them again with its arguments hidden from the compiler, and holds
  each constant to the value at run time, the overflow among them. A constant of a call that overflows is a compile
  error, and a construct no constant evaluates and a call of an algorithm not evaluated at build are refused by name.
- The runtime's unit test `a_constant_reads_what_the_call_at_run_time_reads` holds each width's checked and proven
  functions in constants equal to the same calls at run time, and its doctests hold that a proven division by zero
  and a proven read past the end in a constant are compile errors.

## Rejected

- **Every algorithm a `const fn`.** D1: most constructs have no form a constant evaluates, and a `const fn` is a
  promise a document should make.
- **Const traits.** `const_trait_impl` is unstable, and a generated crate builds on stable Rust.
- **Keep the generic helpers and add `const` copies beside them.** Two definitions of each operation, which a change
  to one leaves the other behind; one monomorphic set serves both (D2).
- **Print the operator in the body of an algorithm evaluated at build.** Its crate would hold the operators and
  indexes SCE_FORGE.md §3.4.1 keeps in the runtime, under the lints a consumer denies.
- **A build option that makes every algorithm of a build `const`.** The function's API would move with the build and
  not with the document.
