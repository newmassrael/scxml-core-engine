# ADR 0170 — A seam is a document of its operations, its abstract state, its world and their contracts, and a generated harness proves each body by induction under a checked condition that makes the proof complete

- Status: Accepted (2026-11-29) by the main session under the owner's standing rule for this line of records (cost
  ignored, the most long-term correct structure, textbook in its academic foundations, ultimate: the reading of the
  sentence ADR 0156's acceptance quotes word for word), after an independent review whose fifteen amendments are all
  taken (section "Review", which names where). Proposed the same day as 0169, renumbered 0170 before landing
  because ADR 0169, "Every document carries the proof obligations its generator derives ...", took that number, and
  revised to depend on it (section "Review", "Reconciled with ADR 0169").
- Date: 2026-11-29
- Amended 2026-12-02: ten decisions order step 2 needed, D1's example among them (section "Amended in order step 2").
- Amended 2026-12-04: twelve decisions order step 6 needed, D8's third bullet replaced by the caller's `sce:operation`
  (section "Amended in order step 6").
- Amended 2026-12-04: six decisions order step 8 needed, a machine's model composed with the contracts of the seams it
  calls (section "Amended in order step 8").
- Amended 2026-12-05: a seam reads a text, and a call carries a byte string and a text both ways, for mass-licensing
  claim 22 (section "Amended for a call that carries a byte string and a text").
- Amended 2026-12-05: twelve decisions order step 7 needed, a pure seam's body verified by Verus against the
  specification its contracts give, beside its Kani harness (section "Amended in order step 7").
- Amended 2026-12-05: fourteen decisions order step 4 needed, a C11 body proved by CBMC and the clock seam, on the
  judge order step 7 left (section "Amended in order step 4").
- Amended 2026-12-06: eight decisions a C11 body of a seam that holds a text needed, the harness's refusal of a text
  retired (section "Amended for a C11 body that holds a text").
- Amended 2026-12-06: twelve decisions order step 5 needed, a record an operation answers and `sce:std/link/lend`
  with its bodies in both lanes, which replace the hand-written lending operations (section "Amended in order step
  5").
- Amended 2026-12-07: the frame is stated by `<sce:modifies>`, which settles the record's one open question (section
  "Amended 2026-12-07: the frame is stated").
- Amended 2026-12-07: the host features a statechart invokes are standard seams, for mass-licensing claim 26, item 7:
  a function of the world, a record of a byte string or a text, and a call that carries a record field by field
  (section "Amended 2026-12-07: the host features are standard seams").
- Amended 2026-12-08: eleven decisions a C11 machine that calls a seam needed: the checked caller in the seam's C11
  header, the start site, the delivery of its outcome and an action's call (section "Amended for a C11 machine that
  calls a seam").
- Amended 2026-12-08: the completion of a call of a seam keeps the marks (`sce:sensitivity`) of the record its
  operation answers (section "Amended 2026-12-08: the completion of a call keeps the marks of the record it
  carries").
- Amended 2026-12-08: ten decisions a C++ machine that calls a seam needed: the entry a seam's C11 header declares
  over each checked call, which the machine declares for itself and calls, its start site, the delivery of the
  outcome and an action's call (section "Amended for a C++ machine that calls a seam").
- Amended by: ADR 0050 (2026-12-08, "Amended: a build writes its limits once", item 6): an implementation of the
  seams manifest that names no `limits` is judged at the limits of the run that reads the manifest, the ones a build
  writes once in its limits file, where item 4 of "Amended for the first seam written above another" read the seam
  as written; an entry that names `limits` is judged at those, as before.
- Amended 2026-12-08: a seam takes a value that may be absent, `optional<T>`, and a list of a count, `list<T>[N]`, read
  by a contract as a statechart reads them, for mass-licensing claim 28 (section "Amended 2026-12-08: a seam takes a
  value that may be absent and a list of a count").
- Amended 2026-12-09: a seam's C11 header names the C forge runtime as `sce/c/forge/*.h` under the guard
  `SCE_C_GENERATED_<NAME>_H`, so a C++ unit includes it beside the C++ runtime's headers (ADR 0111, order step 4).
- Amended 2026-12-09: a statechart's host-run invocation of a feature a standard seam states is modelled as the call of
  the seam's operation, the seam `password` gains the operation `hash`, a payload a host verifies is read as its
  record by a function of its bytes, and an invocation of a child session or a peer stays refused, by name (section
  "Amended 2026-12-09: a host feature's invocation is the call of the standard seam that states it").
- Amended by: ADR 0197 (2026-12-07): D5 clause 5's shared seam is declared, placed by the deployment and judged by
  linearizability to its contract module, by a monitor the generator writes or a body proved as ADR 0147 proves the
  door.
- Amended by: ADR 0212 (2026-12-08): a sign-in through an identity provider is a standard seam,
  `sce:std/auth/identity.scxml`, the first standard seam that no host feature stood for and the first that states its
  promises over a world state.
- Amended by: ADR 0212 (2026-12-21, "Amended 2026-12-21: order step 6"): the model of a call holds a value that may
  be absent and a list of a count a call takes, and a call carries a byte string that may be absent both ways, which
  item 7 of "Amended 2026-12-08: a seam takes a value that may be absent and a list of a count" refused.
- Amended by: ADR 0241 (2026-12-21, accepted, not yet built), D3 and D4: a world-state field may be the environment's,
  under a rely condition with the guarantee derived from the operations, and an operation may be called by the world,
  its completion raising an event; each reaches the four readers this record names for the frame.
- Amended by: ADR 0243 (accepted 2026-12-21, steps 3 to 6 of its order of work), "Amended in order step 6", item 6: an
  operation declared `waits="true"` is a call that ends off the engine's thread. The saved state holds it while it
  runs, a restore starts it again under the identity it had, a cancel reaches it, and its `within` is the engine's
  deadline. Such an operation may pull another system's changes into an observed stream, and a call of one may be made
  for the entry of a journal. Every other operation keeps item 6.
- Amended by: ADR 0163 ("Amendment (2026-12-25)", A1): the record of a change of the page of an operation that pulls may
  hold a JSON object of no schema, or one that may be absent, on Rust alone, and the seam's Rust unit names such a
  record's payload in heap storage where it names every other in place. No other type of a seam holds one.
- Amended 2026-12-31: a judgement is split in parts by what each body weighs, `formal seams --shard k/N` (section
  "Amended 2026-12-31: a judgement of seams is split in parts").
- Guide: docs/SCE_SEAMS.md, how a repository writes a seam's document, calls the seam from a statechart, writes and
  proves its body, models a machine that calls it and tests it under the simulation host.
- The record ADR 0156 D7 calls for ("New record, which amends ADR 0115 D10 and D13"), in the division ADR 0169 and this
  record agreed on 2026-11-29: ADR 0169 decides what a seam means to a proof (D10, a seam's result is havoc within its
  contract; D11, a deployment is thin when every property it claims holds under havoc seams; D12, the contract is
  checked at the boundary; D13, no hidden channel; D14, the allowlist of declared seams), and this record decides the
  contract's concrete form and the proof of a seam's body against it. One contract text gives both: the havoc of
  ADR 0169 D10 and the harness of D4 here.
- Amends, each amended record gaining an "Amended by: ADR 0169" line in the landing that moves it:
  - ADR 0156 D7: its first two bullets are decided here as D1 to D4 and D6 to D8; its first bullet's place of
    declaration is changed by D1 (a seam is a document of its own, which every place that names it reads); its third
    bullet, "thin is a rule a program checks", is ADR 0169 D11's, which makes thinness a property of the deployment
    and keeps the rule as the condition under which a seam's bounded harness proof is complete: D5 here is that
    condition; its table in D13 marks Kani and CBMC as used, by D4.
  - ADR 0115 D10: `<sce:ensure>` is added, with `old(e)` and `result`, to the expression language of a contract; an
    algorithm's contract and a seam's are one form (D2).
  - ADR 0115 D13: a shell declared a seam is judged by its contract (D4 to D6), not only by D4's traces.
  - ADR 0146 D1: its code table gains `formal/seam-harness-incomplete` (D6).
  - ADR 0156 line 841 ("an `<sce:action>` answers nothing on every generated lane") stands: D8 keeps it.
- Depends on: ADR 0169 (D3's seam row, D10 to D14), ADR 0156 D2 (what a host call means), ADR 0115 D10 (the expression language), ADR 0146 (one judge, one
  command, every repository on its own manifest; its runners, D4; its registration, D5), ADR 0111 D3 and D4 and its
  order steps 3 and 3a (the lending transmit operation and the pool whose slots it moves).
- Related: ADR 0156 D8 (a machine is proved alone against the promises of its connectors: a seam's contract module is
  such a promise, D3), ADR 0156 D12 (the seam contract form and ABI as a registered surface), ADR 0147 D3 (a
  sequential specification and linearizability), ADR 0110 D2 (the C11 seams a deployment defines), ADR 0090 and ADR
  0107 (host invocations).
- Requested by: a downstream consumer, 2026-11-29, with ten seams of its own and their contracts in one line each
  (section "The consumer's cases").

## Context

ADR 0156 states the theorem a system is judged by. Its third premise is that each seam meets its contract and is thin
enough that a bounded proof of it is complete. Read from the tree on 2026-11-29:

- **A contract is half a contract.** `<sce:require>` is parsed only in an algorithm's body
  (`sce-build/src/forge/parser.rs`, `AlgorithmStmt::Require`) and is a run-time precondition of a `may-fail`
  algorithm. `<sce:ensure>`, `<sce:invariant>` and `<sce:decreases>` are no element; on a parameter they are refused
  (`sce-build/src/forge/type_param.rs`, `AlgorithmParamContract`). Nothing renders a contract for a checker.
- **No seam has a declaration a contract could sit on.** A host operation's signature is inferred from its call sites
  (`sce-build/src/forge/native_action.rs`); a host invocation's from its request and result schemas
  (`sce-build/src/forge/host_invoker_interface.rs`); a link driver is a kind name in a deployment
  (`sce-build/src/mesh/deploy.rs`, `KNOWN_DRIVERS`) and the hand-written `Link` trait of
  `backends/rust/link-runtime/src/lib.rs` (`rx`, `tx`, `poll`); a C11 seam is a function the runtime declares in a
  header and a deployment defines (`_sce_clock_now_ms`, `_sce_log_write`, ...).
- **Kani 0.68.0 and CBMC 6.11.0 are pinned** (`sce-build/src/formal/toolchain.json`) and installed by
  `sce-codegen formal install`; nothing runs them.
- **The first seam ADR 0156 D7 names does not exist yet.** ADR 0111 order step 3, the link's lending transmit
  operation, has not landed; the copying `Link::tx` has.

The consumer's ten cases show what a seam is in practice: a link driver's lending operations over a network stack's
buffers, a blocking send, the same operations shared with another context, a clock, a host's implementation of a
generated operations trait, two functions of a C ABI over Rust bodies, and a TLS adapter in C.

### Prior art

- **Data refinement.** An operation is specified over an abstract state by a precondition and a postcondition
  relating the state before and after. An implementation is correct when an abstraction function, under a
  representation invariant, maps its initial state to the abstract initial state and every operation commutes with it
  (Hoare, "Proof of correctness of data representations", Acta Informatica 1, 1972; VDM; Z). Both obligations are
  about one step, so their proof needs no bound on the length of a run: correctness of every run follows by induction.
- **Assumption and guarantee** (Jones, rely and guarantee, 1983; Abadi and Lamport, "Conjoining specifications",
  TOPLAS 1995): a component is proved under what it assumes of its environment, and must itself keep what its
  environment assumes of it. The world below a seam is such an environment.
- **Bounded model checking with unwinding assertions** proves a property of every execution whose loops run at most
  `k` times and proves that `k` suffices (CBMC, Clarke, Kroening and Lerda, TACAS 2004). Kani is its front end for
  Rust. Within one operation of a body that keeps D5's condition every loop has a constant bound, so the unwinding is complete.
- **Frame conditions** (Borgida, Mylopoulos and Reiter, "On the frame problem in procedure specifications", IEEE TSE
  1995): what an operation does not mention, it does not change.
- **Data independence** (Wolper, POPL 1986): a program that only copies and compares values of a type is checked over
  a small domain of that type.
- **A thin shell, trusted and traced** (IronFleet, SOSP 2015; ADR 0115 D13): the code that moves packets decides
  nothing, so what it does is a function of what the world answers.

### Sources

Read for this record: Hoare 1972; Clarke, Kroening and Lerda 2004; Abadi and Lamport 1995; Borgida, Mylopoulos and
Reiter 1995; the Kani documentation of its harnesses, `kani::any`, `kani::Arbitrary`, `kani::cover!` and unwinding;
the CBMC documentation of its checks and `goto-instrument`. Not read again here, and cited as ADR 0156 cites them:
Jones 1983, Wolper 1986, IronFleet. What Kani 0.68 and CBMC 6.11 do is confirmed by order step 2 before any step
relies on it (section "Order of work").

## Decision

### D1. A seam is a document: its operations, its abstract state, its world and their contracts

A seam is declared in a document of its own kind, `sce:kind="seam"`. Every place that names the seam reads it (D8):
one seam has many users (every deployment of a link kind, every statechart calling a host operation), and C11 seams
are named by no document at all, so a declaration at one of its users would be a declaration at none of the others.
This changes ADR 0156 D7's first bullet ("declared where the document or the deployment already names it") to: named
where a document or a deployment already names it, declared once.

```xml
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="seam" name="link_tx" version="1.0">
  <sce:world>
    <sce:handle name="frame_buffer"/>
    <sce:world-state>
      <sce:field name="sent" type="bytes[64]" initial=""/>
    </sce:world-state>
    <sce:call name="transmit" result="sce:std/link/tx_result">
      <sce:param name="bytes" type="bytes[64]"/>
      <sce:ensure cond="result == 'sent' ? sent == bytes : sent == old(sent)"/>
    </sce:call>
  </sce:world>
  <sce:state>
    <sce:field name="open" type="bool" initial="true"/>
  </sce:state>
  <sce:init result="sce:std/seam/init_outcome"/>
  <sce:operation name="tx" result="sce:std/link/tx_result">
    <sce:param name="frame" type="bytes[64]"/>
    <sce:require cond="open"/>
    <sce:ensure cond="result == 'sent' ? world.sent == frame : world.sent == old(world.sent)"/>
  </sce:operation>
</scxml>
```

- **The abstract state** (`<sce:state>`), when a seam has one, is the external resource ADR 0169 D13 says the model
  declares for it, and nothing else of the seam's state reaches the model. It is a record of fields of bounded types: ADR 0115 D10's booleans, bounded
  integers and enumerations, fixed arrays of them, and `bytes[N]`, a byte string of at most `N` bytes that a contract
  only copies, slices and compares. Each field has its initial value. A field of a type that is not bounded is refused
  when the document is read (`validation/*`, exit 3), so every contract module is finite.
- **The world** (`<sce:world>`) is what the body may use below the seam:
  - **opaque handle types** (`<sce:handle>`): a value the world gives and takes back, with no operation of its own;
  - **a world state** (`<sce:world-state>`), fields as above, which the world's contracts speak of;
  - **calls** (`<sce:call>`) with typed parameters and results (handles, the bounded types, `bytes[N]`), each with
    its own `<sce:require>` and `<sce:ensure>` over its parameters, its result and the world state. A world call's
    precondition is an obligation of the body; its postcondition is what the body may assume (Abadi and Lamport
    1995). So a body that frees a buffer twice, transmits after a free or leaks one breaks a world precondition or a
    seam postcondition that names the world state, and is refused.
- **Initialisation** (`<sce:init>`) is an operation with parameters, world calls and a result, whose postcondition on
  success is that the abstract state is the declared initial state.
- **An operation** (`<sce:operation>`) has typed parameters, a result (an enumeration of outcomes, a bounded value,
  or a record of both, its type and range the contract's), its declared failures (`<sce:fails outcome="...">`, each an
  outcome of the result's enumeration the caller must handle), its eventual return (`<sce:returns within="..."/>`, a
  duration the contract owns: a deployment may tighten it and never loosen it, ADR 0169), a precondition `<sce:require>` over the parameters and the state, and a postcondition
  `<sce:ensure>` over the parameters, the result, the state and the world state after, `old(e)` (the value of `e`
  when the operation was called) and `world.<field>`. What it may change, its frame, is the list of fields its
  `<sce:modifies>` states, and it changes nothing else (section "Amended 2026-12-07: the frame is stated").
- **A result that lends storage** (a slice of a buffer) is compared through a declared abstraction of it, its length
  and the range it covers, and its contents as `bytes[N]`; never as a pointer.
- **One expression language.** `cond` is ADR 0115 D10's language, the one an algorithm's `<sce:require>` is written
  in, extended by `old(e)`, `result`, `world.<field>`, and the byte operations above. An algorithm gains
  `<sce:ensure>` in the same form.

- **At the boundary** (ADR 0169 D12) a result outside the contract raises `error.seam.contract` and a call past its
  `within` raises `error.seam.timeout` (the namespace of the platform's errors, §scxml-5.10), each carrying the seam,
  the operation and what was violated; the generated interface (D2) is where the checks are written.

### D2. A seam document generates its interface, and the world's

For Rust, a trait of the operations with `fn init(world: &mut W, ..) -> Result<Self, Outcome>`, generic over
`W: <Seam>World`; the trait `<Seam>World` of the world's calls; one type per handle, a newtype that is neither `Copy`
nor arithmetic and has no operation; the abstract state's type; and the trait `<Seam>Abstraction` (D3). For C11, a
header of the operations' prototypes, `<seam>_init`, the world's prototypes, each handle as an incomplete `struct`
pointer, the state's `struct` and the abstraction's prototype.

- **A body's fields may only be handles**, `Option`s of handles, fixed arrays of them, and values of the abstract
  state's bounded types, so the type checker keeps a body from computing with a handle (a `u32` declared a handle
  cannot be a counter).
- **A deployment gives an adapter** from `<Seam>World` to its stack (lwIP's `pbuf`s, a socket). The adapter lies
  below the seam (D7), like the stack it calls.
- **Nothing else of the interface is written by hand.** `sce_link_runtime::Link` becomes the trait generated from the
  standard library's link seams (`sce:std/link/tx`, `rx`, `lend`) and is committed, held by a check that generates it
  again and compares. `Link::poll(deadline_us)`, which bounds its work by time, becomes a world call of the receive
  seam, not an operation of it.

### D3. An implementation gives an abstraction function and, where it needs one, a representation invariant

An implementation of a seam is correct when (Hoare 1972):

1. **initialisation**: `init`, from any world answers its contracts admit, returns either a refusal its contract
   admits or a state `c` with `inv(c)` and `abs(c)` the initial abstract state;
2. **each operation**: from any state `c` with `inv(c)` and `abs(c)` a reachable state of the contract module, and
   any arguments with the precondition true of `abs(c)`, the body returns, keeps every world call's precondition, and
   leaves `c'` with `inv(c')` and the result and `abs(c')` as the postcondition admits.

By induction on the length of a run, every reachable state of the implementation then satisfies `inv` and maps to a
reachable state of the contract, and every operation it performs is one the contract allows.

- **The person writes `abs`** (`<Seam>Abstraction::abstract_state`; C11 `<seam>_abstract`) and, when a reachable
  abstract state admits concrete states no run reaches, **`inv`** (`<Seam>Abstraction::invariant`; C11
  `<seam>_invariant`). They are the refinement mapping and the inductive invariant ADR 0156 lists among what a person
  writes. They read only fields of the production build; no item of the body but these two is under `cfg(kani)` or
  `__CPROVER`; and either is refused if it contains `kani::assume` or `__CPROVER_assume` (ADR 0115 D11's rule that a
  check may not weaken itself).
- **The person writes no harness, no stub, no world and no assumption.** Everything else of the proof is generated
  (D4).

### D4. The generator writes the harness: Hoare's two obligations, unbounded

From the seam document and the implementation the manifest names (D6), `sce-codegen` writes:

- **The contract module**, `<Seam>.tla`: the abstract state and the world state, one action per operation whose
  enabling condition is the precondition and whose effect is any state, world state and result the postcondition
  admits. `bytes[N]` is explored over a two-value domain of one byte and lengths up to `N` (Wolper 1986). It is the
  seam's promise in ADR 0156 D8's sense, the module a machine's model composes with in place of the body. TLC writes
  its reachable abstract states, which the harness reads as a table.
- **The Rust harness** (Kani), one per obligation of D3:
  - the world is generated: a `<Seam>World` whose every call asserts its precondition and returns `kani::any` within
    its postcondition, keeping the world state;
  - handles are `kani::any` (each handle type derives `kani::Arbitrary` under `cfg(kani)`), so the state `c` of
    obligation 2 is any value of the body's fields, assumed to satisfy `inv` and to map into the reachable table;
  - the arguments are `kani::any` under the precondition; the postcondition, `inv(c')` and every world precondition
    are asserted; a panic, an overflow, an out-of-bounds index or an unwinding assertion that fails is a refusal;
  - unwinding assertions are on, with the bound the largest constant loop bound of the body plus one (D5 makes every
    bound a constant);
  - `kani::cover!` for each operation with its precondition true and for each outcome: an operation or outcome never
    covered is a refusal, so no obligation holds because nothing reached it (ADR 0115 D5).
- **The C11 harness** (CBMC), of the same contract, by the same construction: `__CPROVER_assume` for preconditions and
  for `inv`, `__CPROVER_assert` for postconditions and world preconditions, `__CPROVER_cover`, a generated world of
  nondeterministic results within each call's postcondition, `--unwind` with `--unwinding-assertions`,
  `--bounds-check`, `--pointer-check`, `--pointer-overflow-check`, `--signed-overflow-check`,
  `--conversion-check`, `--undefined-shift-check` and `--memory-leak-check`.
- **A pure seam** (no abstract state, no world: a function of its arguments) also gets a Verus specification of the
  same contract, as ADR 0156 D7 states; its Kani harness is obligation 2 alone.

### D5. The condition under which a body's harness proof is complete, checked before any harness runs

Thinness is ADR 0169 D11's: a deployment is thin when every property it claims holds under havoc seams, and a seam
that decides nothing those properties depend on is thin by that definition, whatever its code looks like. What this
record adds is the condition on a body under which D4's harness, whose loops are unwound to constant bounds, is a
complete proof of the body against its contract. A body is refused, with the place and the clause named
(`formal/seam-harness-incomplete`, D6), when:

1. **it keeps state other than its fields**: it reads or writes a `static`, a `thread_local!`, a `static mut`, a
   global or a function-scope `static` (C11), or a cell, lock or atomic; its fields are restricted by D2's types;
2. **it holds a loop whose bound is not a constant**: a `for` over a range or an array whose length is a constant is
   allowed; `while`, `loop`, recursion and a `for` over an iterator of run-time length are refused; in C11, a loop
   of the goto program whose bound the loop analysis of the pinned CBMC does not find constant is refused;
3. **it branches other than to turn a world call's result into a value of an enumeration the contract declares**:
   the condition of every `if`, `match`, `?`, early `return` or C11 branch must depend only on the result of a
   world call of the same body, by data flow through local bindings. A branch on an argument, a field or a constant
   is a decision, which belongs in a document; ADR 0169 D11's diagnosis `formal/seam-decision` names such a branch
   where a property depends on it, and is never the verdict. A branch whose other arm is a panic or an assertion that the harness
   proves unreachable is no decision (a bounds check, an `unwrap` of a lent handle). A precondition is never checked
   again by a body whose callers are generated machines: they are held to it by the machine's model (ADR 0156 D8);
4. **it calls outside its world**: every call is to a world call, to the seam's own operations, or to a function of the
   language's core library that allocates nothing and decides nothing (copying, slicing, arithmetic that cannot
   overflow under the precondition);
5. **it is shared**: a seam whose type is `Sync` through interior mutability, or a C11 seam called from more than one
   context (an interrupt among them), is refused here. Its contract module is its sequential specification, and a
   shared seam is judged by linearizability against it (Herlihy and Wing, TOPLAS 1990), ADR 0147 D3's method
   generalised beyond the inbox, in a record of its own. Until that record, the judge lists a shared seam as an
   unjudged premise of the theorem. ADR 0197 is that record.

The rule reads the Rust body **after macro expansion** (the pinned Kani toolchain's `-Zunpretty=expanded`), so no
macro hides a loop, a `static` or a branch, and `?` is read as the `match` it is; and the C11 body as the goto program
of the pinned CBMC (`goto-cc`, then `goto-instrument`'s JSON output of the goto functions and its loop analysis), so
the program the rule reads is the program CBMC proves.

### D6. One judge: `sce-codegen formal seams`

`sce-codegen formal seams --manifest <seams manifest>`, one command of the formal judge (ADR 0146), on a repository's
own manifest at the revision it pins, through the runners `formal::kani` and `formal::cbmc` (ADR 0146 D4):

- **The manifest** (`schemas/sce-formal-seams.v1.schema.json`, `SEAMS_SCHEMA_STATUS = "pre-release"`, a row in
  `SCE_WIRE_CONTRACTS.md`, ADR 0146 D5) names each implementation: the seam document; the lane; for Rust, the crate,
  the implementing type and the file of its body; for C11, the source files and the prefix of its functions; and
  **mutants**, each a change of the body that must be refused (by the rule or by a harness), as the proofs manifest's
  are (ADR 0115 D13).
- **The verdicts**, per implementation: `complete` (D5), `init` and `step` (D4), `covered` (D4), and every mutant
  refused, each printed as it is reached. The judge leaves through the formal family's codes: a body D5 refuses is
  `formal/seam-harness-incomplete` (stage `formal`, spec `ADR 0170 D5`, exit 1, added to ADR 0146 D1's table and to
  `SCE_ERROR_CONTRACT.md` §6's exit-1 row); a harness that refuses is `formal/verdict` (exit 1); a manifest not as
  the tree is `formal/declaration`; a tool that cannot run is `formal/tool-unavailable` (exit 15) and one that ran
  out of memory `formal/tool-out-of-memory` (exit 16).
- **Recorded verdicts.** As `formal properties` does, the judge records with each verdict the digests of every input
  of the build: the seam document, the crate's or the C sources, `Cargo.lock`, the generated world and harness, and the
  pins. A later run reports the recorded verdict while none of them moved.
- **Unjudged premises.** The judge lists, for the repository, every host operation of a generated machine that no seam
  covers (D8) and every shared seam (D5 clause 5), so ADR 0156's third premise never fails in silence.
- **The declared seams.** `sce-codegen formal seams --list` writes every seam document of the repository and the
  implementations its manifest names, the list ADR 0169 D14's allowlist checker reads to know which seams are declared.
- **Isolation.** Seam documents join `formal isolation` (ADR 0115 D11), as ADR 0115 already says `<sce:ensure>` does
  when it is built.
- **Registration.** The seam kind joins the grammar's row, and the generated traits and headers are ADR 0156 D12's
  "seam contract form and ABI", `pre-release`.

### D7. What is outside

- **Below the seam**: the world's own correctness, and the deployment's adapter from `<Seam>World` to its stack. A world
  call is assumed to keep its contract; that the stack or the hardware does so is ADR 0156's "below the seam".
- **Shared seams**: D5 clause 5. The consumer's case 6 goes there, and so does a lending driver whose completion comes
  from an interrupt (ADR 0111 D4's `shared` book).
- **Liveness**: a contract states what an operation does when it returns; that it returns is the unwinding
  assertion's. That the world eventually answers is not stated.

### D8. Where a seam is named

- **A link driver**: the standard library's `sce:std/link/tx`, `sce:std/link/rx` and, after ADR 0111 order steps 3
  and 3a, `sce:std/link/lend`. A deployment's link driver kind names its implementation in the seams manifest.
- **A host operation** of a statechart (`<sce:action>`): a statechart may import seam documents
  (`<sce:import kind="seam">`); then every `<sce:action>` it calls is an operation of an imported seam, and its
  signature is the seam's, not one inferred from its call sites. An operation an `<sce:action>` calls has no result
  (ADR 0156 line 841); a host operation that answers is a host-run `<invoke>`. The generated `<Machine>Actions` trait
  becomes the supertrait of the imported seams' traits. A statechart that imports none keeps today's inference, and
  each of its host operations is an unjudged premise (D6).
- **A host invocation**: a seam document may name the invocation (`<sce:operation name="start_<id>" invoke="<id>">`)
  to give `start` and `cancel` a contract.
- **A C11 seam the runtime declares** (ADR 0110 D2): each gets a seam document in the C11 runtime, the clock first.
- **A library's own functions** (a C ABI over Rust bodies): a library may declare any function of its own a seam and
  judge it the same way. A library seam whose callers are not generated machines checks its precondition and returns a
  declared refusal outcome, since no model holds its callers to it.

## The first seams

- **`sce:std/link/tx`**, the copying transmit that exists (`Link::tx`; `StubLink`): `tx(frame)` with `open`
  required, and the world's `transmit` receiving exactly `frame` when the result is `sent` (D1's example). Its
  fixtures are `StubLink` and a loopback copying driver, and the consumer's case 5 (`send_blocking`).
- **`sce:std/link/lend`**, ADR 0111 D3's lending operation, once ADR 0111 order steps 3 and 3a have landed: its
  abstract state is the slot states of RFC §synth-5-E for the slots the driver holds; `take(range)` hands the prefix
  and the batch to the world's `transmit`, which receives exactly those bytes; `complete`, an operation the host calls
  when the world reports the send done, returns the slot (`tx_complete`, then `pool_return`). The generated pool lends
  the slot and keeps the book (ADR 0111 D4), so the driver holds no book. The consumer's cases 1 to 4
  (`acquire`, `storage`, `send`, `abort`, with the driver keeping its own book) are a different interface: they are
  judged against `sce:std/link/lend` once the consumer's driver takes ADR 0111 D3's form, and until then they are a
  library seam of the consumer's (D8) with the contract its one-line statements give.

## The consumer's cases

| # | Case | Where it goes |
|---|---|---|
| 1-4 | a network stack driver's `tx_slot_acquire`, `storage`, `send`, `abort` | `sce:std/link/lend` once the driver takes ADR 0111 D3's form; until then a library seam of the consumer's |
| 5 | `send_blocking`: no panic on any bytes, `dropped` with no peer | `sce:std/link/tx`, the first seam |
| 6 | the lending operations shared with another context | D5 clause 5: a later record's linearizability |
| 7 | a clock's `now_us`: no overflow while the tick rate is positive, monotone if the tick is | a seam of the consumer's runtime, as the C11 clock (D8) |
| 8 | a host's implementation of a generated operations trait: each operation sets one bit of an outbox | a statechart's host operations through an imported seam (D8) |
| 9-10 | two functions of a C ABI over Rust bodies | library seams (D8), judged by Kani |
| — | a TLS adapter in C | a library seam, judged by CBMC |

## Consequences

- A seam has one text, and every check of it is generated from that text: the interface, the world's interface, the
  contract module, the Kani and CBMC harnesses, a pure seam's Verus specification. A seam's body and its adapter are
  the only code of the system neither generated nor written in a document; this record proves the body.
- A body that decides is refused by D5, so the decisions a shell made move into documents, where the model sees them. The
  consumer's driver bodies that branch on their own bookkeeping are refused until the book is the generated pool's
  (ADR 0111 D4).
- A machine's model composes with a seam's contract module in place of its body (ADR 0156 D8), so a deployment's
  composition reads one module per seam, written by no one.
- `sce_link_runtime::Link` stops being hand-written.

## Alternatives rejected

- **A bounded sequence of operations from the constructor, to a depth computed from the contract** (this record's
  first draft). The depth TLC reports is the eccentricity of the initial state, not a bound on the implementation's
  runs: an implementation may take more steps than its contract to reach a state, and a check of pairs of runs within
  the depth does not close the induction (Biere, Cimatti, Clarke and Zhu, TACAS 1999; Kroening and Strichman, VMCAI
  2003). Hoare's two obligations prove every run with no depth.
- **Stubbing the world's functions with `#[kani::stub]`.** A stub needs the exact path and signature of the function it
  replaces, which a seam document does not state, and cannot build the foreign values (a network stack's buffer) such
  functions return. A generated world trait over generated handle types needs neither.
- **Kani's function contracts on the body (`#[kani::requires]`, `#[kani::ensures]`, `proof_for_contract`).** They
  are a rendering of obligation 2 for one function and remain available to the generator; the harness of D4 is
  written directly so that the same construction serves CBMC and the reachable-state table, and so that a world's
  contracts are asserted at each call.
- **A contract written beside the body, in the implementation's language.** Two lanes would carry two texts of one
  contract, and the machine's model could not compose with either.
- **The completeness condition as a review checklist.** It would be read once. A program that refuses a body keeps it.
- **Calling the condition "thin".** ADR 0169 D11 gives the word its meaning, a property of the deployment under havoc
  seams; one word keeps one meaning.

## Order of work

1. This record, after ADR 0169; ADR 0115 D10 and D13, ADR 0146 D1 and ADR 0156 D7 marked amended.
2. The seam kind: grammar, parser, model, `<sce:ensure>` with `old`, `result` and `world` (also on algorithms);
   `bytes[N]`; the generated Rust traits, handle types and C11 header; the contract module and its reachable table by
   TLC. Before step 3, a fixture confirms on the pinned Kani 0.68 and CBMC 6.11 each feature D4 and D5 use
   (`kani::Arbitrary` derivation under `cfg(kani)`, `kani::cover!`, unwinding, `-Zunpretty=expanded` on the pinned
   nightly; CBMC's checks and `goto-instrument`'s JSON and loop analysis), and the record is amended where one is not
   as described.
3. The Rust harnesses, the Rust completeness condition, `formal::kani`, `sce-codegen formal seams` and its manifest, on
   `sce:std/link/tx` with `StubLink`, a loopback copying driver and the consumer's case 5; `Link` generated from the
   link seams; mutants that the rule and each harness refuse.
4. The C11 harness, `formal::cbmc` and the C11 condition on the goto program; the C11 clock seam.
5. `sce:std/link/lend`, after ADR 0111 order steps 3 and 3a, with the loopback lending driver; the consumer's cases 1
   to 4. Written (section "Amended in order step 5").
6. A statechart's host operations through imported seams; host invocations; the unjudged-premise list. Written for
   Rust (section "Amended in order step 6"), for C11 (section "Amended for a C11 machine that calls a seam") and for
   C++ over a C11 body (section "Amended for a C++ machine that calls a seam").
7. A pure seam's Verus specification.
8. ADR 0156 D8: a machine's model composed with its seams' contract modules.
9. The frame stated by `<sce:modifies>`, its refusals and the migration of every seam document, with a mutant per
   reader (section "Amended 2026-12-07: the frame is stated", item 6).

## Open questions

None. The one this record held, whether a seam's frame stays implicit or is stated by `<sce:modifies>`, is settled:
it is stated (section "Amended 2026-12-07: the frame is stated").

## Review

An independent review on 2026-11-29 made fifteen amendments, all taken:

1. The completeness argument of the first draft did not hold (a run longer than the contract's depth; pairs of runs
   do not close the induction; a counter in a handle). Taken: D3 and D4 prove Hoare's two obligations unbounded, with
   a representation invariant; the first draft's harness is under "Alternatives rejected".
2. The world is a generated trait over generated handle types, not stubs. Taken: D1, D2, D4; stubs rejected.
3. The world needs contracts the body must keep. Taken: D1 (world state, world calls' contracts), D4 (asserted).
4. Byte contents were outside every contract. Taken: `bytes[N]` (D1), data independence (D4), the first seam's
   `transmit` receiving exactly the frame.
5. The first draft's first seam was the consumer's driver interface, not ADR 0111 D3's. Taken: section "The first
   seams"; `Link` generated (D2); `poll` a world call.
6. The order of work depended on ADR 0111 step 3. Taken: step 3 is `sce:std/link/tx`, step 5 is `lend`.
7. Initialisation was undeclared. Taken: `<sce:init>` (D1), obligation 1 (D3).
8. The rule could be evaded (macros; goto loops; `cfg(kani)` state; bounds checks). Taken: D5's reading after
   expansion and of the goto program's loop analysis, the unreachable-panic arm, D3's restriction on `abs` and `inv`.
9. ADR 0147 does not judge shared seams. Taken: D5 clause 5 (linearizability, a record of its own, an unjudged premise
   until then), D7.
10. The diagnostic code needed its registration. Taken: D6; an unbounded field is `validation/*` (D1); ADR 0146 D1
    amended.
11. Registration, isolation, runners and digests. Taken: D6.
12. Consistency with ADR 0156 (place of declaration, line 841, two imported seams, unjudged host operations, library
    seams' callers). Taken: D1's first paragraph, D8, D6's unjudged premises.
13. Vacuity. Taken: `kani::cover!` and `__CPROVER_cover` (D4).
14. Style: "frame condition", a Sources section, the title. Taken.
15. CBMC flags and `goto-instrument` on 6.11. Taken: D4's flags; order step 2 confirms the tools.

### Reconciled with ADR 0169

ADR 0169 (proof obligations, accepted the same day) amends ADR 0156 D7 as well. The two records were reconciled with
its author on 2026-11-29: ADR 0169 keeps the number and the semantics (D10 to D14), this record keeps the concrete form
and is renumbered 0170. Taken here: D5 is the completeness condition of the harness, not the definition of thinness,
and its code is `formal/seam-harness-incomplete`; ADR 0169's fixed points of the contract are in D1 (type and range,
declared failures, `<sce:returns within>` owned by the contract, `error.seam.contract` and `error.seam.timeout` at
the boundary, the abstract state as the model's external resource); D6 lists the declared seams for ADR 0169 D14.

## Amended in order step 2 (2026-12-02)

Order step 2 met questions this record leaves open, and one place where its text and the language it names disagree.
Each is decided here by the owner's standing rule for this line of records (the most long-term correct structure,
textbook in its foundations, general, never a workaround), with the source each rests on.

1. **D1's example is written in the language D1 names.** ADR 0115 D10's language has strict equality only (`==` is
   refused as `expression/strict-equality`), names an enumeration's value as `<alias>.<variant>`, and binds every name a
   document uses from another by `<sce:import>`. A result's type is therefore a type of the one type grammar
   (`enum:<alias>`) and the enumeration is imported. D1's example reads, as `sce:std/link/link_tx.scxml`:

   ```xml
   <scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
          sce:kind="seam" name="link_tx" version="1.0">
     <sce:import kind="enum" src="sce:std/link/tx_result.scxml" as="tx_result"/>
     <sce:import kind="enum" src="sce:std/seam/init_outcome.scxml" as="init_outcome"/>
     <sce:world>
       <sce:handle name="frame_buffer"/>
       <sce:world-state>
         <sce:field name="sent" type="bytes[64]" initial=""/>
       </sce:world-state>
       <sce:call name="transmit" result="enum:tx_result">
         <sce:param name="bytes" type="bytes[64]"/>
         <sce:ensure cond="result === tx_result.sent ? sent === bytes : sent === old(sent)"/>
       </sce:call>
     </sce:world>
     <sce:state>
       <sce:field name="open" type="bool" initial="true"/>
     </sce:state>
     <sce:init result="enum:init_outcome">
       <sce:fails outcome="refused"/>
     </sce:init>
     <sce:operation name="tx" result="enum:tx_result">
       <sce:param name="frame" type="bytes[64]"/>
       <sce:require cond="open"/>
       <sce:ensure cond="result === tx_result.sent ? world.sent === frame : world.sent === old(world.sent)"/>
     </sce:operation>
   </scxml>
   ```

   A document's name is the stem of its file (every forge kind's), so the library's first seam is
   `sce:std/link/link_tx.scxml`, named `link_tx` as D1's example names it, and its generated names are D2's
   (`LinkTx`, `LinkTxWorld`, `link_tx_init`): one name per seam across a consumer's units. "`sce:std/link/tx`"
   elsewhere in this record means this document, and the later link seams are `link_rx` and `link_lend`.
2. **The bounded types and how each is written.** A field of the abstract state or of the world state, a parameter
   and a result are of `bool`, a fixed-width integer, `enum:<alias>`, `bytes[N]`, or a fixed array of the first
   three, written in the type grammar's own form for a list of exactly `N` elements, `list<T>[N..N]` (ADR 0086,
   section 15). A handle is `handle:<name>` or `optional<handle:<name>>`, and stands only in a world call's
   parameters and result: the world gives it and takes it back, and no contract reads it (D1). Any other type is
   refused when the document is read, `validation/seam-type-unbounded` (exit 3), whose message lists the admitted
   types. "A record of both" as an operation's result is not admitted by this step: no seam of order steps 2 to 4
   returns one, and it is admitted, with the contract's access to its fields, by the step whose seam first does
   (`link_lend`'s `take`, order step 5); until then it is refused by the same code.
3. **An initial value is a literal of its field's type**, as D1's example writes them: `true` or `false`, a
   decimal integer in the type's range, a variant's name, a list of `N` such literals separated by commas, and for
   `bytes[N]` the empty byte string alone. A byte string is a value a contract only copies, slices and compares, so
   it names no constant, as data independence requires of every value it explores over a small domain (Wolper, POPL
   1986): a byte string literal and the reading of one byte (`b[i]`) are refused in a contract
   (`expression/unsupported-construct`).
4. **Names in a contract.** A world call's contract reads its parameters, `result` and the world state's fields by
   their names, as D1's example does; an operation's contract reads its parameters, `result`, the abstract state's
   fields by their names and the world state's as `world.<field>`; the init's reads its parameters, `result` and
   `world.<field>`. A parameter or a field named `result`, `world` or `old`, two names of one scope alike, and a
   handle and a field of one name are refused, `validation/seam-name-taken`. A copy is stated as an equality of
   the value after with the value copied; the slice `slice(b, from, to)` is the bytes of `b` from `from` up to
   `to`, counted from 0, and `len(b)` its length.
5. **`old(e)`** is the value of `e` when the operation was called (Meyer, "Object-Oriented Software Construction",
   2nd ed., 1997, the `old` of a postcondition; Leavens et al., JML's `\old`): admitted in a postcondition alone, of
   one argument, never nested and never of `result`; refused elsewhere by `expression/unsupported-construct`. A
   precondition is evaluated before the call, so `old` has nothing to name there.
6. **Declared failures and the init's success.** `<sce:fails outcome>` names a variant of the result's enumeration,
   and a result that is no enumeration declares none (`validation/seam-outcome-undeclared`). The init's result is an
   enumeration whose variants but one are declared failures: that one is the success `Ok(Self)` stands for in D2,
   and an init with none or more than one such variant is refused (`validation/seam-init-success`).
7. **`<sce:returns within>`** is a duration as a timer writes one (`us`, `ms`, `s`, `m`), held as microseconds.
8. **An algorithm's `<sce:ensure>`** is written inside `<sce:signature>`, after its parameters and its return, and
   reads the parameters, `result` (the return) and `old(e)`. It is a contract the generated code does not
   execute (ADR 0115 D10): it is typed when the document is read, carried by the model, and judged by the checks
   that read contracts.
9. **The lanes.** The interface of D2 is generated for Rust and C11, the languages of the checkers D4 names (Kani,
   CBMC); every other backend reads and checks a seam document and refuses to generate it by name
   (`generate/unsupported-feature`), as ADR 0164 D13 refuses an inductive document. The standard library holds
   documents of such kinds, so the library is a promise to each backend for the kinds it generates: a standard
   document is generated by the backends of its kind, and refused by name by every other.
10. **The contract module's bounds.** `bytes[N]` is explored over a byte domain of two values (D4) and lengths up to
    `min(N, MaxBytesLength)`, and a fixed-width integer over `IntValues` intersected with its type's range, both
    constants of the run's configuration: `2^(N+1)` strings for `N = 64` is no state space TLC enumerates. The run
    holds within those bounds, as ADR 0169 D10 says a havoc seam's verdict holds within what it explores, and the
    bounds are the run's to raise (Jackson, "Software Abstractions", MIT Press 2006, the small scope hypothesis;
    Andoni, Daniliuc, Khurshid and Marinov, "Evaluating the small scope hypothesis", 2003). The module is
    `<Seam>.tla` (`LinkTx.tla`): its variables are `state` and `world`, records of the fields; `Init` is the
    declared initial values with the init's postcondition on success; each operation is an action whose enabling
    condition is its precondition, which chooses its result and the fields its postcondition names (outside
    `old`) and leaves every other field `UNCHANGED` (the frame condition, Borgida, Mylopoulos and Reiter 1995). The
    run checks no property and no deadlock: it is the reachable table D4 reads, written by TLC's `-dump dot` and
    read by `formal::quantities::tlc_graph`.
11. **A handle is an associated type of the world's trait.** D2 writes a handle as "a newtype that is neither `Copy`
    nor arithmetic and has no operation". A newtype the generated interface defines has a constructor, and an
    adapter that must make one from its stack's value (a `pbuf` pointer) needs it public, so a body could make a
    handle too, and copy what it wraps. The Rust interface instead declares each handle `type <Handle>;` in
    `<Seam>World`, with no bound: a body generic over `W` holds a `W::<Handle>` and may only move it, since it
    knows no constructor, no `Copy`, no `Clone` and no operation of it (Reynolds, "Types, abstraction and
    parametric polymorphism", 1983; Mitchell and Plotkin, "Abstract types have existential type", 1988). This is
    D2's handle by parametricity rather than by privacy, and the C11 header's incomplete `struct` pointer is the
    same abstraction: only the world completes the `struct`, so a body neither reads through the pointer nor makes
    one, and `NULL` is an optional handle that is none. The adapter chooses its handle type, and the world D4
    generates chooses one that its checker can produce any value of.
12. **A name the interface spells is one its language takes.** A name of the document is written in the interface
    in snake case (an operation as a method or as `<seam>_<operation>`, a parameter, a field), and a name that
    meets a word the language reserves, or another name of the same scope of the interface (two operations whose
    snake case is one, an operation and the init, a C11 operation and `<seam>_invariant`), is refused for that
    language alone at the document's root (`generate/unsupported-feature`), naming what took it, as every other kind
    refuses such a name in the generated code. The abstract state's Rust type is compared exactly (`Debug`,
    `Clone`, `PartialEq`, `Eq`; `RustDeriveCategory::SeamAbstractState`) and is not `Copy`, since a
    `bytes[N]` field holds its buffer.
13. **The contract module is written by `sce-codegen contract-module`**, and the configuration of its run by
    `sce-codegen contract-module --config`, from the seam read and judged as `generate` judges it. Each construct
    of a contract has one translation: `===` and `!==` are `=` and `#`, `&&`, `||` and `!` are `/\`, `\/` and `~`,
    a conditional is `IF THEN ELSE`, `len` is `Len`, `slice(b, i, j)` is `SubSeq(b, i + 1, j)`, an element `x[i]`
    is `x[i + 1]`, a variant is its name as a string, and `/` and `%` are the operators `Quot` and `Rem` the module
    defines, truncated toward zero as the expression language's are and TLA+'s `\div` is not. A construct with no
    translation (a bitwise operator, `??`) refuses the module by name, and so does a name the module or TLA+ takes
    (an operation whose action would be `Next`, a parameter `vars`): never a module of part of the contract. A seam
    of no abstract state and no world state has no module, since its contract is of its arguments alone. The
    standard library's is committed as `docs/formal/LinkTx.tla` and `LinkTx.cfg`, written by the command, and
    declared in `docs/formal/models.json` as a run that states no property; the count of states it records is the
    one TLC must confirm.
14. **The fixture of the tools** is `tests/formal/seam_tools/`: a miniature of `link_tx` in Rust and C11 with the
    harnesses D4 writes, and a README of each command and what it must print on the pinned Kani 0.68 and CBMC 6.11.
    It is run by hand, once, before step 3; each of its rows that does not hold is an amendment here.

## Amended in order step 3 (2026-12-02)

Order step 3 writes the Rust harness, the Rust condition of D5, `formal::kani` and `sce-codegen formal seams`, and
meets questions this record leaves open. Each is decided here by the same standing rule as the amendments of order
step 2, with the source each rests on.

1. **The harness is a module of the body's own.** A harness that builds the state `c` of obligation 2 from any value
   of the body's fields has to name those fields, which Rust lets only the module that declares them and its
   descendants do. So the judge stages the crate in a directory of its own (the work tree's files linked, the body's
   file and the directories above it copied) and appends to the copy of the body's file the one line
   `#[cfg(kani)] #[path = "<harness>"] mod sce_seam_proof;`; the tree is never written. The harness names the body's
   fields as the rule reads them from the expanded program (item 8), and writes nothing a person would.
2. **The seams manifest** (`docs/formal/seams.json`, `schemas/sce-formal-seams.v1.schema.json`) is `{"v": 1,
   "implementations": [...]}`; an implementation is its `seam` (the document, from the work tree's root), its
   `lane`, its `crate` (the package's directory), its `type` (the implementing type as the body's module writes it,
   `W` naming the world where the type is generic over it), its `file` (the file of its body), its `interface` (the
   path of the module the seam's Rust unit is, whose siblings are the units of the seam's enumerations, as D2
   generates them), and its `mutants` (`breaks`, `from`, `to`, as the proofs manifest's are). A key it does not
   know is refused. The lane `c11` is order step 4's, and until then a declaration of it is refused by name.
3. **Obligation 2 starts from any state its invariant admits, not from the reachable table.** The table TLC writes
   (item 10 of order step 2) is cut by the run's bounds, so wherever a contract holds an integer or a byte string it
   holds fewer abstract states than a run reaches. Assumed by a harness, it would make the proof of a step hold of
   fewer states than the body reaches, which is unsound. The harness assumes `inv(c)` alone, any world state, and
   any arguments under the precondition. A fact of the reachable states a body needs is stated in `inv`, which
   obligation 1 establishes and obligation 2 keeps: Hoare's representation invariant is that fact (Hoare 1972). The
   contract module stays the seam's promise to a machine's model (ADR 0156 D8).
4. **The generated world.** Each call asserts its precondition, chooses its result and the world-state fields its
   postcondition names outside `old` as any values, assumes the postcondition, and leaves every other field as it
   was (the frame condition). A handle is a value of a type the harness defines and `kani::any` reaches whole (the
   fixture's row `a_handle_is_any_value`).
5. **A byte string is any byte string.** An argument, a field and a result of `bytes[N]` are every length up to `N`
   and every value of each byte: the harness is symbolic, so it needs no premise of data independence of the body,
   and a body that computes with a byte is proved as well. Data independence remains the premise of the contract
   module's domain of two byte values (item 10 of order step 2), which every contract keeps (item 3 of it).
6. **What is covered.** The init reached and its success; each operation reached with its precondition true, and
   each variant of an operation's result when the result is an enumeration. A declared failure of the init is not
   covered: a world that never refuses is a world the body may meet, and an init that never fails keeps its
   contract. Kani reports a cover no execution reaches as `UNSATISFIABLE` and still reports the harness successful
   (the fixture's row `a_cover_nothing_reaches`), so the judge reads the status of each cover.
7. **The unwinding bound** is one more than the largest of every constant bound of a loop of the body as the rule
   reads it (item 8) and every bound of a byte string and length of a fixed array the seam writes: copying, comparing
   and slicing a value of those types are loops of those lengths in the library that implements them, which the rule
   admits. Unwinding assertions are on, so a bound that does not suffice is a refusal (the fixture's row
   `an_unwinding_one_short_fails`).
8. **D5 in Rust, as the rule reads it.** The rule reads the module of the body's file in the crate as
   `-Zunpretty=expanded` of the pinned toolchain prints it; the operations are the methods of
   `impl <Seam><W> for <type>`. A text it cannot read (an expansion that fails, a module it cannot find, a text `syn`
   cannot parse) is a refusal.
   - Clause 1: each field is of D2's types as written (`bool`, a fixed-width integer, an enumeration of the seam, a
     `<Seam>Bytes<N>` or `<Seam>Bytes<Limit>`, a handle `W::<Handle>`, an `Option` of one, a fixed array of these);
     no body names a `static` of the crate or declares one, and none holds `unsafe`.
   - Clause 2: a `for` over a range whose ends are integer literals or constants of the crate written as integer
     literals is allowed, its bound their difference; any other loop is refused, and so is a cycle of calls among
     the operations.
   - Clause 3: the condition of an `if`, a `match`, an `if let`, a `?` and the left side of `&&` and `||` reads at
     least one result of a world call and nothing but such results, literals and constants, through `let`
     bindings and patterns; a local any definition of which is not so is not. A branch whose every other arm
     panics is no decision (`assert!`, `panic!` and `unreachable!` as they expand, a `match` arm that panics).
   - Clause 4: a call is a world call on the world parameter, an operation of the seam on `self` or `Self`, a
     constructor (`Ok`, `Err`, `Some`, `Self`), `new` or `from_slice` of the seam's byte strings,
     `core::mem::{replace, swap, take}`, a panic of the core library, or a method of a closed list (`clone`,
     `clone_from`, `as_slice`, `len`, `is_empty`, `copy_from_slice`, `unwrap`, `expect`, `is_some`, `is_none`,
     `is_ok`, `is_err`, `take`, `replace`, `eq`, `ne`): each copies, measures, compares or moves a value, allocates
     nothing, and fails only by a panic the harness proves unreachable. A closure, a macro left after expansion (but
     `format_args!` in a panic's message) and every other call are refused.
   - Clause 5: `unsafe impl Sync` or `Send` for the type is refused; clause 1's types leave no interior mutability
     to share through. A body refused by it is listed as an unjudged premise as well.
   - D3's restriction is read in the body's file as written, since the expansion drops what `cfg(kani)` keeps: no
     item but `impl <Seam>Abstraction` is under `cfg(kani)`, and `kani::assume` is nowhere in the file.
9. **`formal::kani` and the verdicts.** `cargo kani` runs every harness of the implementation in one build, with
   unwinding assertions on and the process's data bounded as tlapm's is. An implementation is `complete` when the
   rule admits it, `init` and `step` when each harness is reported `VERIFICATION:- SUCCESSFUL`, and `covered` when
   each harness reports every cover satisfied. A mutant is refused by the rule, by a harness that fails, or by a
   cover not satisfied; a mutant whose text is not in the file once, or that does not build, shows nothing and is
   refused as a declaration. Every output is kept whole under `formal/kani` of the build's target directory.
10. **The discharge cache** keeps an implementation that discharged every obligation, under `Discharger::Kani`
    (ADR 0169 D6), keyed by the seam document and every document it imports, the generated harness, every tracked
    file of the packages the crate is built from in the work tree, `Cargo.lock`, the Kani pin, and the version of
    the rule and the reader of Kani's output. A refused mutant is a refutation, which the store never keeps, so a
    mutant is judged on every run.
11. **`--list`** writes one line for each seam document the work tree tracks and each implementation the manifest
    names of it, `<document> <lane> <crate> <type>`, and a document no implementation names alone on its line: the
    list ADR 0169 D14's allowlist checker reads.
12. **`Link` in this step.** The transmit side of `sce_link_runtime::Link` is the generated `link_tx`, with its
    enumerations, committed in `backends/rust/link-runtime/src/generated` as the tree `link-runtime`
    (`tools/codegen/trees/link-runtime.toml`), which the regeneration step of its name writes and
    `regen-reproduces` holds. `Link` keeps `rx` and `poll`, the receive side of the world below a link, until the
    seam `link_rx` declares them, and `tx` leaves it. `Driver<T, W>` is the one place a body meets its world:
    `Driver::new(world)` is `T::init`, and `Driver::tx` hands a frame to `T::tx` as a `LinkTxBytesFrameMax`, a longer
    frame refused before the body (`LinkError::Oversize`) and `dropped` answered as `LinkError::Backpressure`. A
    generated link holds a `Driver<T, W>` for `T: LinkTx<W>` and `W: LinkTxWorld + Link`.
13. **The first bodies** are `sce_link_runtime::link_tx_bodies`: `PassThroughLinkTx` (`StubLink`'s transmit, which
    hands the stack the frame as given), `CopyingLinkTx` (the loopback copying driver's, which stages a copy and
    hands the copy), and `BlockingLinkTx` (the consumer's case 5, `send_blocking`: a constant number of tries,
    `sent` at the first the world sends and `dropped` when every try is dropped, so with no peer it answers
    `dropped`). `StubLink` and the loopback of `forge_link_events` become worlds.

## Amended in order step 6 (2026-12-04)

Order step 6 lets a statechart call a seam: its host operations and its host invocations through imported seams, the
checks at the call, and the list of what no seam covers. Its decisions are taken here by the standing rule of the
amendments of order steps 2 and 3, each with the source it rests on. Item 2 replaces the third bullet of D8; item 9
makes D8's second bullet concrete. The callers of the C11 and C++ lanes wait for order step 4 (item 11).

1. **The import.** A statechart imports a seam as it imports any document, `<sce:import kind="seam" src="..."
   as="<alias>"/>`, and only under `datamodel="sce-static"`: a call is judged against the operation's signature where
   it is written, which needs every argument typed, and only that data model types one at build time (SCE Accepted
   Subset §2.15). On Rust the seam's unit is the machine's sibling, `super::<snake>`, as every unit a statechart
   imports is; a statechart's `--extern` stays refused (ADR 0174), so a deployment whose seam unit lives in another
   crate brings it in beside the machine under that name (`use <crate>::<path>::<snake>;`).
2. **A host invocation through a seam** names the operation: `<invoke type="sce:seam" id="<id>"
   sce:operation="<alias>.<operation>">`, one `<param>` per parameter of the operation, by its name. This replaces
   D8's `<sce:operation name="start_<id>" invoke="<id>">`: an id is one statechart's, and a seam is declared once for
   every caller (D1), so the binding is written where the caller is. `sce:seam` is a type SCE serves; the reserved
   prefix keeps a host from declaring or registering it (SCE_MESH.md §mesh-9.5 reserves `sce:` for SCE).
3. **What a call may not be** is refused where it is written, as `validation/seam-call`: an invoke of `sce:seam`
   with no `sce:operation`, or `sce:operation` on an invoke of another type; no `id` (the completion and the
   generated record are named after it); a `src`, `srcexpr`, `typeexpr`, `idlocation`, `namelist`, `autoforward`,
   `<content>`, `<finalize>`, `sce:request`, `sce:result` or the deadline parameter (the operation's `within` is
   the deadline, item 6); an alias no seam import names; an operation the seam does not declare; an operation with no
   result (an effect is an `<sce:action>`, item 8); a `<param>` the operation does not declare, one given twice, or
   a parameter no `<param>` gives; and a parameter or a result of a type a statechart's call does not carry yet: a
   handle (the world's alone, D1), a byte string, a fixed array or an enumeration. A call carries `bool` and the
   fixed-width integers; the rest joins with the records and texts the first seam that needs them brings.
4. **The completion is the result.** The build derives the call's request record, a field per parameter of its
   type, and its completion record, the one field `result`, so the start site holds each argument to its parameter
   as it holds a typed request's (§2.12) and `done.invoke.<id>` carries `_event.data.result`, typed by the result. A
   declared failure is a value of the result, which the caller handles as D1 says, not an error event.
5. **The check at the call.** The caller of an operation checks each `<sce:require>` and `<sce:ensure>` clause that
   reads only the operation's parameters, `result` and the variants of the seam's enumerations: a broken
   precondition is never handed to the body, and a broken postcondition never reaches the machine. It measures the
   call by the deployment's clock against `<sce:returns within>`, and a result later than that is not delivered. A
   breach raises `error.seam.contract`, a late result `error.seam.timeout` (D1); `_event.data` names the seam, the
   operation and the clause (`{"seam", "operation", "clause"}`) or the time (`{"seam", "operation", "within_us",
   "took_us"}`). A clause that reads the abstract state or the world is not checked at run time: its truth is the
   premise the body's proof discharges (D4), and checking it would need the abstraction function in production code.
6. **The call is synchronous.** A body is a terminating function of its state, its world and its arguments, its loops
   bounded (D5), and its world is the deployment's adapter, so the call ends where it starts: the machine calls the
   operation as the invocation starts (§scxml-6.4, after the macrostep that entered its state), and its completion is
   that start's own, delivered as an immediate completion of a host-run invocation is: `done.invoke.<id>`, or the
   breach of item 5, on the external queue with `_event.invokeid` the invocation's id. So no cancel reaches a call
   that is running, a saved state never holds one, and `within` is the caller's clock and not the engine's
   deadline. A world that must wait longer than a machine may stand still keeps that wait out of the seam: it is a
   host-run invocation of a type of its own, which completes from any thread.
7. **The generated seam unit** (Rust) gains three items: `<Seam>Fault`, the breach of item 5 (`Contract {
   operation, clause }`, `Timeout { operation, within_us, took_us }`); `<Seam>Calls`, an object-safe trait with one
   method per operation, which answers `Result<_, <Seam>Fault>`; and
   `<Seam>Caller<T, W, C>`, the one implementation of `<Seam>Calls`, holding a body `T: <Seam><W>`, its world `W`
   and a clock `C: FnMut() -> u64` of microseconds, which checks item 5 around each call. `<Seam>Calls` is sealed, so
   every call a machine makes through it is checked. Every operation is in it: its parameters and its result are
   values, since a handle stands only in a world call's parameters and result (the amendment of order step 2, item
   2); a handle is the world's, and only a body's own code holds one.
8. **A host operation through a seam** is `<sce:action name="<alias>.<operation>">` of an operation with no result
   (D8; ADR 0156 line 841), one `<sce:arg name>` per parameter, by its name, each typed by its parameter. A breach of
   item 5 raises `error.seam.contract` or `error.seam.timeout` on the internal queue, as every error of executable
   content is raised, and ends the block (§scxml-4.9). A statechart that imports a seam calls every `<sce:action>`
   through one (D8): a name no seam's operation is, an operation with a result, an argument with no name or of no
   parameter, and an argument whose evaluation can fail (it is assigned to a variable first) are refused as
   `validation/seam-call`.
9. **The host the machine calls through.** D8's `<Machine>Actions` becomes a trait of the imported seams'
   interfaces as Rust bounds one: the generated `<Machine>Seams` has one accessor per imported seam,
   `fn <alias>(&mut self) -> &mut dyn <Seam>Calls`, and `<Machine>Actions: <Machine>Seams`. The accessor answers the
   caller, not the operations' trait, because `<Seam><W>` is generic over the world and implemented by bodies, while
   the machine needs one checked caller of each seam. The policy holds the host, so an invocation and an action of one
   seam reach one body, and the start site calls the seam directly: no invoker is registered for `sce:seam`, and the
   engine delivers the outcome (`complete_seam_call`, `fail_seam_call`). A machine that imports a seam has no
   recording host: a recorder holds no caller to answer with.
10. **Unjudged premises.** The seams manifest gains `statecharts`, the statecharts a repository runs, each a path
    from the work tree's root. `sce-codegen formal seams` reads each and lists, beside the bodies D5 refuses, every
    premise no seam covers: each `<sce:action>` not called through a seam, each host-run `<invoke>` of another type
    than `sce:seam`, and each imported seam the manifest declares no implementation of. A listed premise is reported,
    not refused: it is what ADR 0169 D14's allowlist reads. From 2026-12-08 each statechart is read by the parser a
    build reads its own with, a fragment it splices searched on the directories `formal seams --include-dir` names
    (ADR 0156, "Amended: a lift is a choice made as a turn opens", "A document is read as its build reads it"), so a
    premise a fragment holds is listed.
11. **Lanes.** A statechart that imports a seam is generated for Rust. Every other lane refuses it by name at the
    import (`generate/unsupported-feature`): C11, and C++ over a C11 body, after order step 4, whose checker proves the
    body; Kotlin, Swift, Go and Python as they refuse a seam document; the Interpreter, which has no compiled body to
    call.
12. **The model.** The document model refuses every `<invoke>` and the `sce-static` data model today
    (`formal::document_model`), so a call meets no exploration yet. The result as havoc within its contract, ADR 0169
    D10, is order step 8's (ADR 0156 D8).

## Amended for the first seam written above another (2026-12-04)

The first seam a consumer wrote above another (a transport's transmit, over `sce:std/link/link_tx`) met
four questions this record leaves open: a call that answers an enumeration, a seam whose world is another seam, two
seams that change one state, and a bound the deployment chooses. Each is decided here by the same standing rule as the
amendments of order steps 2, 3 and 6, with the source it rests on. Item 1 amends item 3 of the amendment of order step
6; items 2 and 3 amend D1 and D2; item 4 amends D1's bounded types and D6.

1. **A call carries an enumeration.** An enumeration joins `bool` and the fixed-width integers among the types a
   statechart's call carries, as a parameter and as the result. The statechart imports the enumeration as any
   document does (`<sce:import kind="enum" src="..." as="<alias>"/>`), from the document the seam imports it from,
   judged by the resolved source (another document of the same name is `validation/seam-call`), and reads
   `_event.data.result` against `<alias>.<variant>` as it reads a typed completion (SCE Accepted Subset §2.12). A
   declared failure arrives as its variant (item 4 of the amendment of order step 6), so the caller meets every
   outcome the contract declares and handles each where it is written. On Rust the completion record's field is the
   enumeration's generated type; C11 and C++ follow order step 4, as item 11 of that amendment says.
2. **A seam's world may hold the seams below it.** A seam document imports a seam as a statechart does
   (`<sce:import kind="seam" src="..." as="<alias>"/>`), and every seam it imports is below it. Each operation of a
   seam below is a world call of the seam above, named `<alias>.<operation>`, whose precondition is that operation's
   `<sce:require>` (an obligation of the body above) and whose postcondition is its `<sce:ensure>` (what the body
   above may assume). The abstract state of a seam below, and its world state, are world state of the seam above,
   which its contracts read as `world.<alias>.<field>` and `world.<alias>.world.<field>` and which only the
   operations below change (the frame condition of D1). So a contract is stated once, at the seam that keeps it, and the
   seam above names it rather than writing it again.
   - **The proof composes.** The body below is proved against its contract by D3 and D4. The body above is proved by D4
     against a generated world in which each operation below asserts its precondition and answers within its
     postcondition, which is what the contract module below admits. The guarantee of the seam below is then the
     assumption of the seam above, so the stack refines the contract at its top (Abadi and Lamport, "Conjoining
     specifications", TOPLAS 1995; the certified abstraction layers of Gu et al., POPL 2015). D5 reads the body above
     as it reads any body: a call of an operation below is a world call.
   - **The interface.** `<Seam>World` gains, for each seam below, an accessor `fn <alias>(&mut self) -> &mut dyn
     <Below>Calls`, the checked caller of the amendment of order step 6, item 7. A deployment gives the seam above a
     world that holds each caller below by value, so a deployment writes no adapter for a seam below, and a run checks
     at each boundary what item 5 of that amendment checks.
   - **What is refused.** An import that makes the seams a cycle (a seam below itself, through any chain) is refused
     at the import as `validation/seam-below-cycle`, since a layer is defined by what lies under it and a cycle has no
     bottom. The import is of a seam's document, so a seam outside SCE stacks on `sce:std` seams as on its own.
3. **One abstract state is one seam's.** Operations that read or change one abstract state are operations of one seam:
   the abstraction function is a module's (Hoare 1972), and D3's induction is over the runs of that one module, every
   change of the state an operation of it. Two seams that change one state would each have to prove its operations
   against the other's changes as interference (rely-guarantee, Jones 1983), which D3 does not do. So `open` and `tx`
   of one transport are two operations of one seam, and a statechart that calls only `tx` imports that seam and calls
   `tx`. A seam below is held by one seam above: the world of item 2 holds its caller by value, so the type checker
   refuses a seam below two seams in one deployment, and a deployment that needs one seam below several callers at
   once has a shared seam, judged by D5 clause 5's record.
4. **A deployment chooses a seam's bounds.** A seam writes a bound as every document writes one, a number or a named
   bound (`bytes[frame_max=64]`, ADR 0086), and the build resolves a named bound to the number the deployment gives
   its name (`sce-codegen --limit frame_max=2048`) or to the written number when it gives none (`crate::limits`). One
   name moves together every bound that has to move with it: the frame of the seam above, the frame of the seam below,
   and the variable of the machine that holds a frame, since a bound smaller than the value it receives is refused
   wherever the two meet. The seam's interface, contract module and harness are generated at the resolved numbers,
   and the generated unit's `source-hash` folds the limits, as every generated file's does.
   - **The judge.** An implementation in the seams manifest gains `limits`, the numbers its deployment builds it with.
     `sce-codegen formal seams` reads the seam under them, records them among the digests of the verdict (D6), so a
     verdict reached at 64 is never reported for 2048, and generates the interface again under them to compare with
     the one the body compiles against: a difference is `formal/declaration`, the manifest not as the tree.
   - **The name.** A type the build makes of a named bound is named by the name, not by its number:
     `bytes[frame_max=64]` is `<Seam>BytesFrameMax` in Rust and `<seam>_bytes_frame_max_t`, filled by
     `<seam>_bytes_frame_max_of`, in C11, over the buffer of the resolved number every C11 unit shares
     (`sce_static_bytes_<N>_t`). A body, a world or a driver that names the type then compiles unchanged at every
     number a deployment gives the name, which is what moving a bound by its name promises; a type named by its
     number (`LinkTxBytes64`) breaks every such use the day a deployment moves it. A bound written as a number keeps
     `<Seam>Bytes<N>` and the shared buffer, its number being its name. The name keeps the prefix of the family,
     `<Seam>Bytes`, rather than standing alone (`<Seam>FrameMax`), so that it never meets another name the unit
     derives from the seam's (`<Seam>World`, for a limit named `world`), and a named bound and a written one of the
     same number are two names of one type, which a value crosses between as it is. The contract module and the
     harness's unwinding keep the number: each is written again at every number, and nothing outside names them.
   - **The cost.** The contract module explores `bytes[N]` to `min(N, MaxBytesLength)` (the amendment of order step
     2, item 10, by data independence, Wolper 1986), so a larger `N` adds no state to TLC's run. The harness holds
     `N` bytes, a fixed array Kani and CBMC model as one.

These join order step 6, in the order a consumer needs them: item 1, which the first seam's caller needs to handle a
declared failure; item 4, which its frame needs; then item 2, whose ownership rule item 3 rests on. Item 3 is a rule of
how a seam is written and adds no code beyond item 2's.

## Amended in order step 8 (2026-12-04)

Order step 8 composes a machine's model with the seams it calls (ADR 0156 D8), which item 12 of the amendment of order
step 6 left to it. Its decisions are taken here by the standing rule of the amendments before it, each with the source
it rests on. Item 1 amends `docs/formal/AppendixD.tla`; items 2 to 5 are the generator's (`formal::document_model`,
`formal::document_flat`, `formal::seam_model`); item 6 is what stays refused.

1. **An invocation is a step of the semantics.** Appendix D gains the states to invoke (`statesToInvoke`, the variable
   `invoking`, the field `inv` of a machine): a state of `Invokers` joins it as it is entered and leaves it as it is
   exited, and once a macrostep is done (§scxml-D-mainEventLoop) the states in it invoke in entry order, in one step
   of their own, `Call`, before an external event is taken (`CanExternal` and `Settled` wait for it). The step takes
   one answer of `Invoke(state, datamodel, event, configuration, services)`, the operator a document gives beside
   `Guard` and `Execute`: the events the calls answer, onto the queues, the state the seams are left in
   (`services`, a variable no other step moves, which starts in `ServicesStart`), whether the chart kept each
   precondition (`kept`) and whether a computation of the call was Beyond (`cut`). The chart is composed with each
   seam's contract as its environment (Abadi and Lamport, "Conjoining specifications", TOPLAS 1995; Jones's
   rely/guarantee, 1983): the call is one step that takes any answer the contract allows from the state the seam is
   in, ADR 0169 D10's havoc within the contract, and `LiveSpec` adds, apart from the interpreter's, the fairness that
   a call returns (D10's separate assumption).
2. **The precondition is the chart's obligation.** `CallsKeepPreconditions` holds where every answer the calls may
   give kept every `<sce:require>` of its operation, read over the arguments and the state the seam is in: the
   assumption a seam makes of its caller is checked as an invariant at each call. A clause the caller checks at run
   time (one that reads only the parameters, item 5 of the amendment of order step 6) answers `error.seam.contract`
   on the external queue and leaves the seam as it was, as the checked caller does; a clause it does not check leaves
   the contract no guarantee to give.
3. **The answers of a call.** The arguments are computed as every `sce-static` expression is, each held to its
   parameter's type: one that fails raises `error.execution` and calls nothing (§scxml-6.4). Then every result of the
   operation's type and every state of the seam is an outcome, and the outcomes are those its checked postconditions
   admit and, under the part `SeamsKeepContracts` (the seam's guarantee) where the chart kept the preconditions, the
   frame of its postcondition (D1: a field no postcondition names outside `old` is unchanged) and its unchecked ones
   too: the frame is a postcondition the document leaves implicit, and a body that breaks its contract keeps none.
   Each is `done.invoke.<id>`
   with `[result |-> r]`. Beside them, ADR 0169 D12's events are outcomes of every call that can raise them:
   `error.seam.contract` where a postcondition is checked at the call, and `error.seam.timeout` where the operation
   declares `<sce:returns within>`, each with the seam in a state the body may leave it in. Every property of the
   chart is then judged under the guarantee, and a run that takes `SeamsKeepContracts` out shows what it rests on.
4. **The contract is the contract module's.** A clause is translated by the one translation of a contract into TLA+,
   the contract module's (`formal::seam_model`, D4), read over the arguments, the result and the seam's state before
   and after the call; an integer is explored over `IntValues` within its type's range, as the contract module
   explores one, and the run gives it.
5. **The document's model.** The flat module holds `invoking` and `services` for every document, the empty set and
   the function of no field where it calls no seam, so every model is one form; the document's module substitutes
   `Invokers`, `ServicesStart` and `Invoke` and checks that `CanInvoke`, the answers and
   `CallsKeepPreconditions` are the reference's (`Agrees`).
6. **What stays refused** by name, `formal/no-translation`: an `<invoke>` of another type than `sce:seam` ("an
   `<invoke>`: the model runs one session"); an `<sce:action>` of a statechart that imports a seam, whose breach ends
   its block (item 8 of the amendment of order step 6), so its effect is a choice of the environment's that a block's
   one `Effect` does not hold; a seam whose state, world state or contract reads a byte string, a fixed array or a seam
   below, which the calls of a statechart do not carry (item 3 of that amendment); and a statechart a properties
   document observes, whose scenarios replay inputs the seam does not answer.

**Progress (2026-12-05).** Items 1 to 6 are in the generator. `formal::document_model` writes `Invokers`,
`ServicesStart` and `Invoke` of a document that calls a seam, each call's operators over the contract the seam's
reader (`formal::seam_model::CallReader`) translates, and the empty forms of a document that calls none;
`formal::document_flat` holds `invoking`, `services`, `Call` and `CallsKeepPreconditions`, its type invariant holds
`invoking` and `services` to `Invokers` and `Services`, every state of the seams called, and its assumptions module
declares `SeamsKeepContracts` beside the other constants a run gives (docs/adr/0156, D4); the timed module makes the
calls as `docs/formal/AppendixDTimed.tla` does. Under the guarantee a breach of a checked postcondition is no
outcome, since the body keeps the contract; a timeout stays one, since no proof of a body bounds its time. The
fixture `sce-build/tests/fixtures/formal_seam_call` is a chart, `door.scxml`, that calls the seam `gate.scxml`
beside it twice, the second time with what the first answered, and a seam whose state holds a byte string
(`tape.scxml`), which item 6 refuses. The chart's model, `docs/formal/Door.tla`, `DoorFlat.tla` and
`DoorAssumptions.tla`, is written by the regeneration's step `formal-models` and judged as `docs/formal/models.json`
declares it: under `SeamsKeepContracts` the session passes, every call keeps the gate's preconditions and every
variable keeps its type, and Apalache agrees at the run's depth; without it TLC finds a session that ends in `fail`
(`NeverFails`) and a call made while the gate is shut (`CallsKeepPreconditions`).

## Amended for a call that carries a byte string and a text (2026-12-05)

mass-licensing claim 22 calls a seam with a byte string and a text and takes each back. Item 3 of the amendment of
order step 6 left both out of a call ("the rest joins with the records and texts the first seam that needs them
brings"), and D1 gave a seam no text. Each is decided here by the standing rule of the amendments before it. Item 1
amends D1's value types and D2; items 2 to 4 amend items 3, 4 and 8 of the amendment of order step 6; item 5 amends
item 6 of the amendment in order step 8.

1. **A seam reads a text of a written bound.** `string[N]` joins `bytes[N]` wherever a seam reads a value: a
   parameter, a result, a field of its state or of its world, a world call's, and not an element of a list, as
   `bytes[N]` is not. A field of it starts as the empty text (`initial=""`). A text is held in place, as a byte string
   is: Rust names it `<Seam>Text<N>`, the portable bounded text (`SceString<N, Inline>`), or `<Seam>Text<Limit>` for
   a named bound (the amendment for the first seam written above another, item 4); C11 holds it in the buffer of its
   bound a `sce-static` machine holds one in (`sce_static_string_<N>_t`, or `<seam>_string_<limit>_t`); both pass
   it by reference. `len` measures it by its UTF-8 bytes. The contract module explores a text as the byte string of
   its bytes, `BytesUpTo(N)` (the amendment of order step 2, item 10), and the harness makes one of any bytes that are
   UTF-8, so a proof covers every text of the bound and no value a text cannot hold. D5's clause 4 admits a text's
   `new` and `from_text` as it admits a byte string's constructors.
2. **A call carries a byte string and a text**, as a parameter and as the result, at the seam's bound. A call carries
   `bool`, the fixed-width integers, an enumeration, a byte string and a text; a handle stays the world's alone, and a
   fixed array joins with the records the first seam that needs one brings (`validation/seam-call`). The derived
   request and completion records hold each in the field of its type and bound (item 4 of the amendment of order
   step 6), so the start site holds an argument to its parameter's bound as it holds a typed request's.
3. **A call converts nothing between a text and a byte string.** Where a host's typed request lets a text stand for
   `bytes` as its UTF-8 bytes (SCE_FORGE.md section 3.4, "Typing convention"), a call of a seam does not: the seam
   reads the type it declares, and a conversion at the call would be a choice of encoding no contract states. A text
   the machine computes, given for a byte-string parameter, is refused where it is written (`validation/seam-call`
   for an `<sce:action>`, the request's rule for an `<invoke>`); a quoted literal stands for either, as the one
   constant both are written with. A byte string answered is no text, so a result of `bytes[N]` is refused for a
   text variable, as every byte string is.
4. **The Rust call lends each value in the seam's own type.** The start site reads a text and a byte string back
   from the request into `<Seam>Text<N>` and `<Seam>Bytes<N>` (`request_text_field`, `request_bytes_field`), which
   it lends to the operation, and copies the answer into the completion record's own field. An `<sce:action>` makes
   each argument in the seam's type under the bound the build proves of it, with no `Result` (`within`, docs/adr/0133):
   a call is made whole or not at all (item 8 of the amendment of order step 6), so an argument whose bound the build
   does not know, or whose bound is past the parameter's, is refused as `validation/seam-call`, and assigned to a
   variable of the parameter's type first, whose store is checked. The other lanes refuse a statechart that imports a
   seam as before (item 11 of that amendment).
5. **The model of a call holds no byte string and no text.** The document model refuses a call one of whose
   parameters or whose result is a byte string or a text, by its name (`formal/no-translation`, "a call of a seam
   whose contract the model cannot read"), as item 6 of the amendment in order step 8 refuses a seam whose state
   reads one; the reason that item gives is now the model's, not the call's. Lifted on 2026-12-08 ("Amended
   2026-12-08: the model of a call holds what a call carries", item 1).

**Progress (2026-12-05).** Items 1 to 5 are in the generator and the Rust runtime. The seam
`backends/rust/seam-conformance/documents/label.scxml` takes and answers a `string[8]`, a `string[16]` and a
`bytes[4]`; its body `PrintedLabel` is declared in `docs/formal/seams.json` with a mutant that answers an empty
title, and the statechart `desk.scxml` beside it passes each value to it and takes each back, run by
`backends/rust/tests/tests/a_statechart_carries_a_text_and_a_byte_string_to_a_proved_seam_body.rs` over that body,
over one that breaks the contract, and over a late call.

## Amended in order step 7 (2026-12-05)

Order step 7 gives a pure seam the Verus specification D4's last bullet calls for (ADR 0156 D7). Its decisions are
taken here by the standing rule of the amendments before it, each with the source it rests on. Items 1 to 5 are the
generator's (`forge::generator::seam_verus`, `forge::generator::seam_contract`); items 6 to 10 are the judge's
(`formal::seam_verus`, `formal::seams`); item 11 is the first pure seam; item 12 is what is not added.

1. **What is pure.** A seam is pure when it declares no abstract state, no `<sce:init>`, no handle, no world state, no
   world call and no seam below (`SeamModel::is_pure`): then each operation is a function of its arguments, and its
   contract a precondition over them and a postcondition over them and the result. Its Kani harness is obligation 2
   alone with no change: the harness writes an init's harness only of a seam that declares one, and a world of no call
   chooses nothing.
2. **The specification is a crate Verus reads alone.** The generator writes, from the seam's document and the
   implementation the manifest names, a crate root whose items are inside `verus!`: one function per operation, named
   as the seam's interface names it, of the operation's parameters and result, its `requires` the operation's
   `<sce:require>` clauses and its `ensures` its `<sce:ensure>` clauses, `result` the named return. Its body is
   the block of the implementation's method as the body's file writes it (read with `syn` from the file, not from the
   expansion: Verus expands what it reads itself), each parameter bound first to the pattern the method binds it by. So
   the code Verus verifies is the code the crate compiles, token for token, and the specification's glue is the
   bindings alone. The whole body file is not given to Verus: it implements a trait of the generated unit over a world
   type parameter, and the unit's checked caller and its other items are no code Verus can be asked to verify. The
   specification is written into the judge's working directory and kept with Verus's output beside the logs; it is
   never committed, and nothing of the tree holds `cfg_attr(verus_only` for it, so `formal proofs` does not take it
   for an undeclared contract.
3. **A block reads its arguments alone.** A block that names `self`, `Self` or the method's world parameter is
   refused by name before anything is written: a pure seam's body is a function of its arguments (D4), and a block
   that reads the body's fields or calls through the world is not that function. A block that names an item of its file
   (a constant, a helper, a path the file imports) does not resolve in the specification and Verus refuses it, so it
   fails closed; it is not admitted by copying the item, since the specification would then verify a copy.
4. **The values a specification holds.** The truth values and the fixed-width integers. A parameter or a result of
   another type is refused by name, `generate/unsupported-feature` at the seam: a byte string or a fixed array would
   need Verus specifications of the bytes library the interface writes them with, and a handle is the world's, which a
   pure seam has not; an enumeration would need its type written into the specification beside the generated one, and
   under D5 clause 3 a pure seam's body decides on nothing, so no pure seam needs one yet.
5. **The contract in Verus's dialect.** One translator writes a clause for the harness and for the specification
   (`seam_contract::Translator`, its dialect the only difference): an integer is read as Verus's `int`, where the
   harness widens it to `i128`, so no clause overflows in either; a numeral is an `int`; the expression language's
   quotient and remainder, truncated toward zero, are the specification's own `sce_quot` and `sce_rem`, since
   Verus's `/` and `%` of its integers are Euclidean; `len` and `slice`, which read byte strings, are refused. A
   name of the seam that a word of Verus's syntax takes (`requires`, `ensures`, `int`, `ghost` and the others
   Verus adds to Rust's) is refused by name, as a word Rust reserves is.
6. **The verdict `specified`.** The body as the tree holds it is specified when its specification takes nothing on
   trust (the patterns `formal proofs` refuses, read before Verus runs) and Verus, the pinned release on the release
   it was built with, ends with status 0, prints its results line with no error and at least one verified function per
   operation, and prints no warning. It is judged after the Kani verdicts, for each implementation of a pure seam.
7. **Mutants.** A mutant the condition refuses is refused, as before. A mutant the condition admits of a pure seam's
   body is judged by Kani and by Verus, and each must refuse it: a contract proved by one checker alone is not the
   contract D4 states, and a mutant one checker lets through shows what that checker does not read. A mutant whose
   block is refused by item 3 is refused by the specification; one whose specification cannot be written for the seam
   is a problem of the declaration.
8. **The discharge cache.** A specification that verified is kept under a third discharger, `verus`
   (`Discharger::Verus`; `schemas/sce-discharge-record.v1.schema.json`), keyed by the pin (its version, its release
   and its digest), the reader of this item, the implementation (its seam, type, file, interface and limits), the
   documents of the seam and the specification's text, which holds every block it reads: Verus reads nothing else
   but its own library, which the pin names. Its counts are the operations and the functions verified. As with Kani,
   only a discharge is kept and a mutant is judged on every run.
9. **`--list`.** Each implementation's line gains a fifth column, its checkers: `kani`, or `kani,verus` for an
   implementation of a pure seam.
10. **The tools.** The judge admits the pinned Verus only where the manifest declares an implementation of a pure
    seam, so a manifest of none needs no Verus. The gate `formal-seams` installs Kani and Verus, the lane installs
    the release each runs on, and bx.toml's `verus` and `rust-verus` tables name the gate beside `formal-proofs`;
    the registry reads the judge of seams as asking for both releases.
11. **The first pure seam** is `backends/rust/seam-conformance/documents/measure.scxml`: `span(low, high)`, which
    requires `low <= high` and ensures `result === high - low`, and `total(a, b)` of two bytes, which ensures
    `result === a + b` into a 16-bit result. Its body `Ruler` (`src/measure_bodies.rs`) is declared in
    `docs/formal/seams.json` with three mutants: a span subtracted the wrong way round, which underflows; two bytes
    added in a byte, which overflows; and a total one more than the sum, which breaks the postcondition. Its unit is
    generated into the tree `seam-conformance` beside `stock`'s.
12. **Not added.** No diagnostic code: a refusal is `formal/verdict`, a problem of the declaration
    `formal/declaration` and a missing tool `formal/tool-unavailable`, as for Kani. No C11 half: a C11 body of a
    pure seam waits for order step 4.

## Amended in order step 4 (2026-12-05)

Order step 4 writes the C11 harness, `formal::cbmc` and the C11 condition of D5 on the goto program, and the C11
clock seam. It lands after order step 7, on the judge that step left, and takes its decisions by the standing rule of
the amendments before it, each with the source it rests on. Item 4 amends D5's clause 2 in C11; item 9 amends item 2
of the amendment of order step 3; item 11 amends D8's third bullet; item 13 says what stays of item 11 of the
amendment of order step 6; item 14 amends item 12 of the amendment in order step 7. Where a decision meets one of
order step 7 (the translator of item 2 there and item 5 here, the verdicts and mutants of items 6 and 7 there and
item 7 here, the cache, `--list` and the tools of items 8 to 10 there and items 8, 9 and 14 here), the two are one
design and each item says so. No diagnostic code is added: a C11 body is refused by the codes D6 names for a Rust
one.

1. **The harness is one translation unit.** A C11 body is no member of a crate, so nothing is generic over its world
   and no module can name its fields. The judge copies the body's file into a directory of its own (`cbmc-seam` under
   the build's target directory) and writes beside it the harness, `sce_seam_proof.c`
   (`forge/c/seam_harness.c.jinja2`, `forge::generator::seam_harness_c11`), which includes the seam's header and then
   the copy, each by its absolute path, so it names the `struct` only that file completes; a path it cannot include
   so is refused. Its functions are `sce_seam_proof_init`, where the seam has an init, and
   `sce_seam_proof_operation_<op>` for each operation, the obligations 1 and 2 of D4 as the Kani harness states them.
   The body's `struct` is left as CBMC finds it, any value of each field, and `inv` is assumed of it, so obligation 2
   starts from any state its invariant admits (item 3 of the amendment of order step 3). The tree is never written.
2. **The world in C11.** The harness completes `struct <seam>_world` with the world state, and defines each world call
   under the signature the seam's header declares: it asserts the call's precondition, chooses its result and the
   fields its postcondition names outside `old` (a local CBMC is given no value of is any value of its type) and
   assumes its postcondition, leaving every other field as it was (item 4 of that amendment). A contract is read in
   C11 by the one translator that reads it for the Kani harness and for Verus's specification
   (`forge::generator::seam_contract`, item 5 of the amendment in order step 7), its third dialect `C11`: an integer
   as `__int128`, so no arithmetic of a contract overflows where its value does not; a byte string as a view of its
   bytes and its length; two byte strings, and two fixed arrays element by element, compared by a function of the
   harness, since C compares neither by `==`.
3. **Properties and covers are two runs.** CBMC reads `__CPROVER_cover` under `--cover cover` alone, which checks no
   property (the tools fixture, `tests/formal/seam_tools`). So each function of the harness is checked twice: once
   for its properties, with D4's flags, `--unwind` and `--unwinding-assertions`; once for its covers, of the program
   compiled with them (`-DSCE_SEAM_PROOF_COVERS`). The covers are item 6 of the amendment of order step 3's; CBMC
   numbers a function's cover goals in the order the function holds them, and the harness names them in the same
   order, so each verdict names what was not reached.
4. **The unwinding bound in C11, and D5's clause 2 read by it.** The pinned CBMC's loop analysis names each loop and
   its place but reports no bound (the tools fixture's row of `goto-instrument --help`), so the rule does not read a
   loop's bound. Every loop and every recursion is unwound to one more than the longest byte string or fixed array
   the seam holds, with unwinding assertions on, so a loop or a recursion that the bound does not cover fails its
   unwinding assertion and the body is refused by its harness. A C11 body is so held to loops no longer than the
   values of its seam, which is every loop a thin body needs (copying, comparing and clearing them), and the refusal
   of a loop of no constant bound is the assertion's, not the rule's.
5. **D5 in C11, as the rule reads it** (`formal::seam_rule_c11`). The rule reads the goto program `goto-cc` compiles
   the body and its harness into, as `goto-instrument --show-goto-functions --json-ui` prints it: the program CBMC
   checks, so it reads what is proved and keeps no second reading of C. The functions of the body are those whose
   instructions come from the body's files.
   - Clause 1: every name a function reads is a local it declares, a parameter of its own or a function it calls; a
     global and a static are refused.
   - Clause 2: item 4.
   - Clause 3: each branch reads only what world calls answered and constants, through the locals that hold them, a
     loop's counter of constant steps among them; a branch an assertion fails through is no decision.
   - Clause 4: each call is a world call, a function of the body's files, a function of the seam's header, or
     `memcpy`, `memmove` or `memset`; a call through a pointer, and a function taken as a value, are refused.
   - Clause 5: an instruction that starts or ends a thread or an atomic section is refused; item 6 says the rest.
   - D3: an assumption of the body's and a name of the checker's are refused, since each would make the harness's
     proof one of another program. The body defines each function the header asks of it and no world call.
   Each refusal is one line, the body's file, the function and the clause, under `formal/seam-harness-incomplete`.
6. **Clause 5 in C11 is a premise.** Nothing in C11 holds a body to one context: a function may be called from an
   interrupt as from a thread. So every C11 body the rule admits is listed as an unjudged premise, "admitted as called
   from one context at a time", beside the premises of item 10 of the amendment of order step 6, until the record of
   shared seams D5 names judges it.
7. **`formal::cbmc` and the verdicts.** One runner holds the pinned release's `goto-cc`, `goto-instrument` and `cbmc`
   (`~/.local/cbmc/<version>`, the release's programs first on the search path as its `bin/cbmc` runs them), each
   with its data, and that of every process it starts, bounded as Kani's is. What CBMC printed of a function's two runs
   is read into the reading of a harness the judge reads Kani's by. Each lane is one `Prover` of `formal::seams`,
   which holds the lane's checkers: Kani, with Verus beside it for the body of a pure seam (items 6 and 7 of the
   amendment in order step 7), for a Rust body; CBMC for a C11 one. The judge reads every lane through it, so the
   verdicts `complete`, `init`, `step <op>`, `covered` and `specified`, the reading of a mutant and the refusal of
   a mutant that shows nothing are one code, and a mutant the rule admits is refused by every checker of its lane.
   Every output is kept whole under `formal/cbmc` of the build's target directory, beside `formal/kani` and
   `formal/verus`.
8. **The discharge cache** keeps a C11 implementation that discharged every obligation under a fourth discharger,
   `cbmc` (`Discharger::Cbmc`, beside `tlaps`, `kani` and the `verus` of item 8 of the amendment in order step 7;
   ADR 0169 D6), keyed by the CBMC pin, the reader of its output, the rule's version, the lane, the prefix, the body's
   file, the other sources, the include directories, the limits, the generated harness, the seam document and every
   document it imports, and every file under the body's directory and the include directories. The key of a Rust
   implementation is the one order step 3 wrote, and of a specification the one order step 7 wrote, byte for byte, so
   no record of either is judged again.
9. **The manifest's C11 implementation** (`schemas/sce-formal-seams.v1.schema.json`) is its `seam`, its `lane`
   `c11`, its `prefix` (the prefix of every name of the seam's header, which the judge refuses when it is not the
   header's), its `file` (the body's `.c`), its `interface` (the seam's header, held to the source-hash `generate`
   heads it with at the implementation's `limits`, as a Rust unit is), its `sources` (the other C files compiled with
   it, whose functions the rule reads as the body's), its `include` (the directories its headers are searched in
   beside its own), its `limits` and its `mutants`. A key of the other lane is refused by name. The last sentence of
   item 2 of the amendment of order step 3 is void. `--list` writes a C11 implementation as
   `<document> c11 <file> <prefix> cbmc`, its fifth column the checkers as item 9 of the amendment in order step 7
   writes them of a Rust one (`kani` or `kani,verus`).
10. **The headers of the standard seams.** The C11 headers of `stdlib/clock`, `stdlib/link` and the enumerations they
    import are generated into `backends/c/runtime/seams/generated`, a second root of the tree `runtime-c`
    (`tools/codegen/trees/runtime-c.toml`), which its regeneration step writes and `regen-reproduces` holds. They are
    the runtime's own and no consumer's, so they sit outside its public include directory and apart from
    `include/sce/generated`, whose units the engine's documents under `stdlib/engine` generate.
11. **The clock seam** is `sce:std/clock/monotonic_clock` (`stdlib/clock/monotonic_clock.scxml`), in the standard
    library rather than in the C11 runtime, so a statechart imports it by the name every lane resolves. Its world is
    the platform's monotonic clock, of which the contract knows the last sample, its whole seconds and the nanoseconds
    past them, and how many samples were taken: `sample` takes one, below a second of nanoseconds and never earlier
    than the last; `read_seconds` and `read_nanoseconds` answer it and change nothing. Its one operation, `now_ms`,
    takes one sample and answers it in milliseconds. The body is `backends/c/runtime/seams/monotonic_clock.c`; the
    POSIX world is `backends/c/runtime/posix/clock.c`, whose `_sce_clock_now_ms`, the clock ADR 0110 D2 declares,
    now reads its milliseconds through the body. The consumer's case 7 names `now_us`; the runtime's clock counts
    milliseconds, so the seam does, and a 32-bit count of seconds times a thousand cannot overflow the 64 bits of the
    result. Its mutants are a reading that takes no sample and milliseconds counted from microseconds.
12. **`link_tx` in C11.** `backends/c/runtime/seams/link_tx_copying.c` is the C11 counterpart of `CopyingLinkTx`: it
    stages a copy of the frame and hands the world the copy. It is proved and not linked into a runtime, since no C11
    runtime holds a link yet; its mutant hands the world the frame staged before.
13. **What stays of the C11 refusal of a statechart that imports a seam** (item 11 of the amendment of order step 6).
    CBMC now proves a C11 body, so what keeps the refusal is the caller's side, which no C11 machine has yet: the
    checked caller that holds each call to its operation's checked clauses (item 5 of that amendment), the site in the
    generated machine that starts a call, and the delivery of its completion as `done.invoke.<id>`. The refusal
    names these three (`forge::seam_call`); C++ over a C11 body waits for them as well.
14. **A pure seam in C11, and the tools.** Item 12 of the amendment in order step 7 left the C11 body of a pure seam to
    this step. CBMC proves it alone: its harness is obligation 2 alone, as that amendment's item 1 says of the Kani
    harness, and Verus specifies a Rust body only, since its specification is written from the body's Rust block; so
    its `--list` checkers are `cbmc`. The gate `formal-seams` installs Kani, Verus and CBMC, its workflow caches the
    three with the releases they run on under one key of the pins, and the judge admits each only where the manifest
    declares a body that needs it (item 10 of that amendment): CBMC where it declares a C11 body.

## Amended for a C11 body that holds a text (2026-12-06)

The C11 harness of order step 4 refused, as `generate/unsupported-feature`, a seam whose operations, world or
abstract state hold a text, though the amendment for a call that carries a byte string and a text gave a seam a text
in both lanes' interfaces: a C11 body of such a seam had a header and no proof. This amendment gives it
one, by the standing rule of the amendments before it. Items 1 to 3 amend item 2 of the amendment of order step 4;
item 4 amends D3's harness in C11; item 5 amends item 4 of that amendment; item 6 says what is retired; item 7 is the
fixture; item 8 is what stays outside.

1. **A text in the harness is CBMC's bounded string.** C11 holds a `string[N]` in the buffer of its bound and the byte
   of its terminator (`char data[N + 1]`, the `sce-static` buffer the interface names). A text the harness chooses
   (an argument, a field of the world state, what a world call answers, a field a world call chooses) is a local of
   that type CBMC is given no value of, assumed to hold a text: a NUL ends it within the buffer
   (`sce_seam_proof_text_holds`). Its length is then any length up to `N` and its bytes before the terminator any
   bytes but the NUL, the model of a bounded string a CBMC harness writes: an array of nondeterministic bytes and a
   nondeterministic length within its bound (Clarke, Kroening and Lerda 2004). A text the body gives (what it answers,
   what it hands a world call, a field of the abstract state its state stands for) is asserted to hold one.
2. **A text is read by the bytes before its terminator, and no further.** A contract reads a text as the view of
   those bytes (`sce_seam_proof_text`, which scans no byte past the bound), the byte string the Rust harness reads
   through `as_bytes` and the contract module explores as `BytesUpTo(N)`. `len` measures the view, `slice` cuts it
   as it cuts a byte string's, and two texts are equal when their views are (`sce_seam_proof_same_bytes`: the
   lengths, then each byte within them), so no byte past a text's length is read and two buffers that differ only
   past their terminators hold one text. The order of two texts is refused by name, as that of two byte strings is.
   The bound is read from the buffer's type (`sizeof` of it, less the terminator's byte), so the harness writes no
   second spelling of it. A text is passed by a pointer to the caller's buffer, as the header passes it.
3. **The bytes of a text are any bytes, not UTF-8 alone.** The Rust harness makes a text of UTF-8 bytes, since its
   type holds no other. The C11 type holds any bytes, and a contract reads a text only by copying, measuring,
   slicing and comparing its bytes (the amendment of order step 2, item 3), each of which treats every byte alike
   (data independence, Wolper 1986): so a proof over every byte string of the bound that holds no NUL is a proof over
   every text of it, and the harness assumes nothing more. A text that holds U+0000 is no value of the C11 type,
   whose terminator it would be.
4. **Each value is held to its type where C11 does not hold it.** A C11 byte string's length, a text's terminator
   and an enumeration are bytes and integers a body can write any value into. So, beside what order step 4 held
   (an argument, the world state and a world call's result assumed of their types, a result asserted), the harness
   asserts at each world call that what the body hands it is a value of each parameter's type (a precondition every
   call has, D1), and the abstract state is held to its type: assumed of `abs(c)` where `inv(c)` is assumed, and
   asserted of the state an init or an operation leaves. The induction of D3 is then over `inv` and the abstract
   state's being of its type together: a fact of every reachable abstract state (D3's "a reachable state of the
   contract module" asks more), and a fact of a type, which no bound of a run cuts, unlike the reachable table item 3
   of the amendment of order step 3 set aside. A body whose state stands for a text in the abstract state then needs
   no invariant of its own to say the text is terminated; a field the abstraction does not read still needs one, as
   `link_tx`'s copying body states the length of the frame it stages.
5. **The unwinding bound counts a text's whole buffer.** A body may copy or clear a text only whole or by a loop of a
   constant bound: a loop that stops at the terminator branches on a byte no world call answered, which D5 clause 3
   refuses. Such a loop over a text's buffer runs `N + 1` times, so the bound every loop is unwound to is one more
   than the longest buffer the seam holds, a text's counted as `N + 1`; a loop longer than every buffer still fails
   its unwinding assertion, so item 4 of the amendment of order step 4 stays sound for loops over a text. The loops
   of the harness's own reading of a text run at most `N` times.
6. **What is retired.** The refusal of a text by the C11 harness, and the walk that found one, are removed. They
   were refused as `generate/unsupported-feature`, which every other refusal of the harness (a seam above another, a
   file the harness cannot include) and of the generator still emits, so no diagnostic code is added or retired.
7. **The fixture** is `backends/rust/seam-conformance/documents/badge.scxml`: its abstract state is the name a
   badge holds and its world state the text a display shows, both `string[8]`; `issue(name)` holds a name that is
   not empty and has the display show it, and `read` answers the name held and changes nothing. Two bodies are
   declared in `docs/formal/seams.json`: `IssuedBadge` (`src/badge_bodies.rs`), proved by Kani, and
   `c11/badge.c`, proved by CBMC against the C11 header the tree `seam-conformance` generates into a second root,
   `backends/rust/seam-conformance/c11/generated`, beside the body and apart from the crate's sources, since the
   document is the crate's. Each lane's body has the mutant that hands the display the name held before the one
   given, which the postcondition of `issue` refuses; the C11 body has one more, a name of eight bytes answered with
   its terminator overwritten, whose view equals the name held, so that only the assertion of item 1 refuses it.
8. **What stays outside.** That a C11 body which writes a byte into a text at a constant place, under D5 clause 4,
   keeps the bytes before the terminator UTF-8 is not proved: the harness's texts hold any bytes (item 3), so it does
   not see a character cut in two. Rust's type refuses that cut, and a contract cannot state it, since it names no
   byte of a text. It joins what D7 leaves outside, below the type of a C11 text, until a record gives the C11 text
   a type that holds UTF-8.

## Amended in order step 5 (2026-12-06)

Order step 5 writes `sce:std/link/lend` after ADR 0111 order steps 3 and 3a, with the loopback lending driver, and
the consumer's cases 1 to 4. Its decisions are taken here by the standing rule of the amendments before it, each with
the source it rests on. Item 1 amends D1's result types; items 2 to 6 amend the bullet of `sce:std/link/lend` under
"The first seams"; items 7 and 8 are the bindings that replace the hand-written lending operations, as D2's last
bullet asks; item 9 is the bodies and their mutants; item 10 is the consumer's cases 1 to 4; item 11 amends item 7
of the amendment of order step 3; item 12 is what stays outside. No decision of ADR 0111 changes: the driver still hands prefix and batch as one range and returns the slot
when the send is reported done (its D3), and the slot is named by its `SlotIndex` (its D4, as ADR 0154 amended it).
No diagnostic code is added: each refusal below is one D6 or the amendment of order step 2 already names.

1. **An operation may answer a record.** D1's "a record of both" is given its form: `result="record:<alias>"`, the
   alias of an event-schema document the seam imports, each field of which is a `bool`, a fixed-width integer or an
   enumeration the seam imports by the alias the record's own import gives it. A postcondition reads it field by
   field (`result.<field>`), the interfaces name the schema's payload type in both lanes, the contract module
   explores it as the record domain of its fields, and the harness covers each variant of each enumerated field as
   it covers an enumerated result (item 6 of the amendment of order step 3). A record is an answer only: as a
   parameter it is refused as an unbounded type, an alias no event-schema import names as an invalid attribute, a
   field of another type or an enumeration imported by another alias as a rule violated, and a field the schema
   does not declare as an unknown member. A pure seam's Verus specification and the stub of a seam below refuse a
   record by name (`generate/unsupported-feature`), since neither chooses one yet. An operation an
   `<sce:action>` calls answers nothing (D8), so no statechart's call carries a record.
2. **The record belongs to `complete`, not to `take`.** `take(slot, generation, length)` is handed the range by
   its caller, so what it answers is the world's outcome alone, `sce:std/link/lend_outcome` (`held`, `done`,
   `refused`). `complete` is handed nothing, and its caller must learn which range it asked about to return that
   slot to the pool, so it answers `sce:std/link/lend_completion`: the outcome, the slot and the generation.
3. **A lent range is its index and its length.** D1's bullet on a result that lends storage compares the storage
   through its abstraction: the range it covers and, of its contents, `bytes[N]`. A lending driver never holds the
   bytes (the pool lends them to the world in place), so its abstraction is the range alone, and the world receives
   exactly that range, not "exactly those bytes": the bytes are the slot's, which no body of the seam writes.
4. **`tx_complete` is one world call.** The pool's edge from a busy transmit slot back to free (ADR 0111 D4,
   "`tx_complete`, then `pool_return`") is one step of the world, which requires that the world said it is done
   with that range (`finished`, or `transmit` answering other than `held`). A body that returns a slot the world
   still reads breaks that precondition, which the harness asserts at the call.
5. **A stack may defer.** The world call `accepts` and the operation `ready` let a stack that cannot take a range
   now leave it armed, so the driver drops nothing for want of room; `holds` says whether `complete` may be
   called. Both answer what the world and the ring say, and the pump calls `take` and `complete` only when they
   answer `true`, which is how a caller that is no generated machine keeps the preconditions (D5 clause 3).
6. **Ranges complete oldest first.** The abstract state is a ring of at most four ranges the world still reads,
   `busy` of them from `first`; `complete` asks the world about the oldest only. A stack reads ranges in the
   order it is handed them (ADR 0111 D3's take order), and a ring of a constant bound keeps D5 clause 2's loops
   constant.
7. **The Rust binding.** The generated `LinkLend<W>` and `LinkLendWorld` replace the hand-written `LinkLend<T>`
   and `Lending` of `sce_link_runtime::batch`, which are removed, so the operation has one definition. A stack
   implements `LendStack` (`accepts`, `send`, `finished`); `LendWorld` is the seam's world over it, which
   hands the stack only the range it staged and returns a slot to the pool only after the stack said it is done
   with it, and the pump runs a body of the seam over it. `TxLend` loses its associated `Index`: a slot is named
   by `SlotIndex` everywhere, the generated link template among them.
8. **The C11 binding.** `link_batch.h` includes the generated `link_lend.h` and removes its lending operations
   table and its copying lender. `struct link_lend_world` is completed there over a stack's operations
   (`sce_link_stack_ops_t`), and the macro `SCE_LINK_LEND_WORLD_CALLS` defines the four world functions the
   header declares, once per program, so a body compiles against the generated header alone. The C11 pool's handle
   counts no generation, so its ticket is the slot's index and generation 0, and the world refuses any other.
9. **The bodies.** `LoopbackLinkLend` (`backends/rust/link-runtime/src/link_lend_bodies.rs`) and
   `link_lend_loopback.c` (`backends/c/runtime/seams`) are the loopback lending driver, which completes later,
   declared in `docs/formal/seams.json` with their abstraction (the fields, copied) and invariant (`first` within
   the ring, `busy` at most its size). Each lane has four mutants: a slot returned while the world still reads it
   (the precondition of `tx_complete`), the newest range asked about instead of the oldest, and a range the world is
   done with at once never returned (postconditions), each the harness's to refuse; and a take that also tests the
   ring's room, a decision on the body's own state, which D5 clause 3 refuses before any harness runs.
10. **The consumer's cases 1 to 4.** The consumer's driver keeps its own book of the slots it acquired and refuses by
    it, which D5 clause 3 refuses (Consequences). D8's last bullet asks a library seam to check its precondition and
    answer a declared refusal; the two meet only where the precondition is a fact a world call answers. So the
    fixture `backends/rust/seam-conformance/documents/tx_slot.scxml` writes the four functions' contracts with the
    book in the world, the pool's (ADR 0111 D4): `acquire` is lent the slot or refused when it is lent already,
    `storage` answers its room, `send` sends its first bytes and the slot returns, `abort` returns it unsent, each
    answering `refused` (of `slot_outcome.scxml` beside it) exactly where the pool says the slot is not the
    driver's. Its body, `LentTxSlot`, holds the slot it was lent and nothing else, and is declared in
    `docs/formal/seams.json` with four mutants: a handle not taken from the pool, a send of another slot and an
    abort answered `done` for a slot the pool kept, each the harness's; and an abort refused by a book of the body's
    own, which the rule refuses. The decision: a library seam checks a precondition over a book by asking the world
    that keeps the book, never by a book of its own; the consumer's driver is judged against `sce:std/link/lend` once
    it takes ADR 0111 D3's form, and against a seam of this shape until then.
11. **The unwinding bound counts a fixed array of integers by its bytes.** Item 7 of the amendment of order step 3
    counts a fixed array by its length, the loop that copies or compares it element by element. Core compares a fixed
    array whose elements compare as bytes (the fixed-width integers, `bool` and fixed arrays of them, `BytewiseEq`)
    whole, by the intrinsic `raw_eq`, which Kani unrolls as a loop over its bytes: the four `uint64` generations of
    `link_lend`'s state are a loop of 32, and a bound of 5 left every harness that compares the array whole (the
    init's `abs(c) = initial`, and the frame of each operation that does not name it) short of its unwinding, and
    each cover after the comparison unreached. So such an array counts its bytes, its length times its elements'
    width, and an array of other elements (an enumeration's, a byte string's) its length as before. The C11 harness
    compares a fixed array element by element, `.items[i]` of each index written out, so its bound is unchanged.
12. **What stays outside.** The contract module of `link_lend` is not committed beside `LinkTx.tla`: a committed
    module records the count of states TLC must confirm (item 13 of the amendment of order step 2), and that count is
    measured by a run of the command and of TLC, which this step did not make. The lending operations shared with
    another context (the consumer's case 6) remain D5 clause 5's, a later record's.

## Amended 2026-12-07: the frame is stated

The record's one open question asked whether a seam's frame condition stays implicit, a field no postcondition names
being unchanged, or is stated by `<sce:modifies>`. It is decided here under the owner's standing rule for what no
record has decided, given on 2026-12-07 (the most long-term correct structure, ultimate, textbook in its academic
foundations, cost ignored): the frame is stated. Item 1 replaces D1's sentence on the frame; item 2 gives the reasons;
item 3 replaces the reading of the frame wherever the amendments before this one read it (item 10 of the amendment of
order step 2, item 4 of the amendment of order step 3, item 2 of the amendment for the first seam written above
another, item 3 of the amendment in order step 8, item 2 of the amendment of order step 4); item 4 adds the refusals;
item 5 is the migration; item 6 is order step 9.

1. **A frame is a list of fields, and an absent list is empty.** An operation, the init and a world call may each
   carry `<sce:modifies field="..."/>`, one element per field it may change, named as its contracts name it (item 4 of
   the amendment of order step 2; item 2 of the amendment for the first seam written above another):
   - an operation names a field of the abstract state by its name, a field of the world state as `world.<field>`,
     and a field of a seam below as `world.<alias>.<field>` (its abstract state) or `world.<alias>.world.<field>`
     (its world state);
   - the init names fields of the world state alone, as `world.<field>` and the forms of a seam below: on success
     its abstract state is the declared initial state (D1), set whole, so a frame has nothing to say of it, and its
     contract reads no field of the abstract state by name;
   - a world call names fields of the world state by their names, as its contract reads them.

   An operation, an init or a call with no `<sce:modifies>` changes nothing. The granularity is the field: a
   `bytes[N]`, a `string[N]` and a fixed array are listed whole and change whole. A field listed that no
   postcondition constrains may change to any value of its type; a field not listed keeps its value, and a
   postcondition that reads it after the call (`result === count`) reads the value it had before. The frame of a call
   of an operation below is that operation's own frame, under the names the seam above gives its fields (item 3).
2. **Why the frame is stated.**
   - **The implicit rule makes the frame a matter of phrasing.** Under it a field is free where a postcondition names
     it outside `old`. A postcondition that only reads a field after the call, `result === count`, therefore frees
     `count`: the contract module's action chooses any `count` equal to the result, the generated world chooses it
     anew, and a caller loses the guarantee that `count` did not move, which `result === old(count)`, meaning the same
     to a reader, keeps. Two postcondition texts of one meaning give two frames, and nothing tells the author which
     one was taken. A stated frame is read the same way by the person and by every check.
   - **The source D1 cites says so.** Borgida, Mylopoulos and Reiter ("On the frame problem in procedure
     specifications", IEEE TSE 21(10), 1995) show that a frame inferred from what a specification mentions is
     ambiguous in exactly this way, and ask that a procedure's specification state what it may change, with a closure
     saying nothing else does. The specification languages of the line D3 stands in state it: Larch's `modifies`
     (Guttag and Horning, "Larch: Languages and Tools for Formal Specification", 1993), JML's `assignable` (Leavens,
     Baker and Ruby), ACSL's `assigns`, and Dafny's `modifies` (Leino, LPAR-16, 2010). JML and ACSL read an absent
     clause as everything, the default of a language that annotates code first written without a frame; Dafny reads it
     as nothing, the default of a language whose every method is specified from the start, which every seam is. This
     record takes Dafny's.
   - **ADR 0169 already asks for it.** Its D13 declares a seam's state as an external resource "with the frame of each
     operation (what it may read and write, McCarthy and Hayes 1969; Reynolds 2002)": a declaration, not an inference.
   - **The objection the open question gave does not apply.** It held that a stated frame meant a postcondition
     repeating every unchanged field. `<sce:modifies>` lists what changes, and its closure keeps the rest, so nothing
     is repeated; this is why the frame is a list of the changing fields and not a list of equalities (Borgida,
     Mylopoulos and Reiter's change axioms and their closure).
3. **One definition, read by every check.** The seam model holds each operation's, the init's and each world call's
   frame as the list it declares (`forge::parser::seam`), and every check reads that list. Today two readers infer it,
   each from the postconditions: `forge::generator::seam_contract::Translator::named`, which the generated worlds and
   the Kani and CBMC harnesses read, and `formal::seam_model`'s own `named`, which the contract module and the
   document model read. Both give way to the declared list, and the frame then has one definition:
   - **the contract module** (item 10 of the amendment of order step 2): an operation's action chooses its result and
     the fields it lists, and leaves the complement `UNCHANGED`;
   - **the generated world of each harness** (item 4 of the amendment of order step 3; item 2 of the amendment of
     order step 4): a world call chooses only the fields it lists and keeps every other;
   - **the frame obligation of each harness**: after the init and after each operation, every field the frame does not
     list, of the abstract state, of the world state and of each seam below, equals its value before. It is a proof
     obligation of ADR 0169's kind, its own entry in the manifest ADR 0169 D5 generates beside the postcondition's, so
     a refusal names the frame and the field rather than a postcondition; Kani and CBMC discharge it in the harness
     that discharges the step;
   - **Verus**: a specification that holds state carries the frame in its `ensures`, an equality of each unlisted
     field with its value before; a pure seam's has no state (item 1 of the amendment in order step 7) and is
     unchanged;
   - **the simulated world** of ADR 0178 D6 (`forge::generator::seam_sim_world`): a call answers by changing only the
     fields it lists;
   - **a seam above** (item 2 of the amendment for the first seam written above another): a call of an operation below
     changes only what that operation lists, so the generated world of the seam above reads the frame of the seam
     below from the operations below, and an operation above lists every field below that the calls it makes may
     change, its frame obligation holding it to that list as to any other;
   - **ADR 0156 D8's composition** (item 3 of the amendment in order step 8): under `SeamsKeepContracts`, the outcomes
     of a call keep every field its operation does not list. That item's words "the frame is a postcondition the
     document leaves implicit" now read: the frame is the one the operation declares.

   The checked caller (item 5 of the amendment of order step 6) checks no frame: a frame reads the abstract state or
   the world, which the caller does not hold, so it is the body's proof's, as every such clause is.
4. **Refusals.** Each is a `validation` code (exit 3, spec `ADR 0170 D1`), refused when the document is read, and
   enters `DiagnosticCode`, the catalog of `SCE_ERROR_CONTRACT.md` section 5.1 and the appendix of
   `docs/SCE_ACCEPTED_SUBSET.md` (`acceptance_doc_covers_every_code`) in the step that first emits it:
   - `validation/seam-modifies-undeclared`: a name that is no field in the scope of the element: a field neither the
     abstract state nor, as `world.<field>`, the world state declares; a `world.` field of a seam that declares no
     world state, the message saying the seam has none; `world.<alias>.` of an alias no seam import names, or of a
     field that seam does not declare; a field of the abstract state in an init's or a world call's frame;
   - `validation/seam-modifies-not-a-field`: a value that is no field's name: `old(...)`, `result`, a parameter, a
     part of a field (`frame[0]`, `slice(frame, 0, 4)`), or any other expression; the message says a frame lists
     whole fields;
   - `validation/seam-modifies-repeated`: a field listed twice in one frame.

   A postcondition that constrains an unlisted field to differ from its value before cannot hold under the frame: no
   body meets it, and the harness refuses every body. The fault is then the contract's, and its repair is the frame
   or the postcondition, not the body.
5. **The migration keeps every verdict.** Order step 9 gives every seam document of the tree, on each operation, the
   init and each world call, exactly the fields the implicit rule freed, those a postcondition names outside `old`:
   `stdlib/link/link_tx.scxml`, `stdlib/clock/monotonic_clock.scxml`, the seams of
   `backends/rust/seam-conformance/documents` (`badge`, `label`, `measure`, `sender`, `stock`), of
   `sce-build/tests/fixtures/formal_seam_call` (`gate`, `stamp`, `tape`) and of `sce-build/tests/fixtures/seam`
   (`every_form`, `transport`), `sce-build/kind-examples/seam.scxml`, `tests/forge/conformance/sim_host/latch.scxml`
   and `tests/forge/resources/seam_ast_export_min.scxml`. So every contract module, world, harness and recorded
   verdict is what it was, and the step shows it: the committed contract modules under `docs/formal` and the
   generated units are written again and differ only in the source hash a changed document moves (the trees
   `link-runtime`, `runtime-c` and `seam-conformance`, and the expected outputs under
   `sce-build/tests/fixtures/seam/expected`). A field the implicit rule freed only because a postcondition reads it
   after the call stays listed by the migration; narrowing such a frame is a change of its document's contract,
   judged as any such change is.
6. **Order step 9** (section "Order of work"): the grammar (`<sce:modifies>` in `schemas/sce-forge-ext.xsd`'s
   `operation`, `init` and `call`, the forge XSDs being `pre-release` in `SCE_WIRE_CONTRACTS.md`), the parser and
   the model; the forge AST export of a seam gains the frame (`apis/forge-ast.v1.schema.json`, `pre-release`); the
   readers of item 3 moved onto the declared list, and the two inferences removed; the refusals of item 4, each with a
   fixture and a golden record that fail without it; the migration of item 5; and a mutant per reader: a body that
   changes an unlisted field of its abstract state, and one that changes an unlisted field of its world, each refused
   by Kani and by CBMC (a body of each lane in `docs/formal/seams.json`), and by Verus once a Verus specification
   holds state (ADR 0197's order step 6); a generated world that changes a field its call does not list, refused by the
   harness of a body that relies on the frame; and the contract module `LinkTx.tla` with an unlisted field's
   `UNCHANGED` removed, refused by TLC, which reports a successor state its action does not completely specify.

## Amended 2026-12-07: the host features are standard seams

mass-licensing claim 26, item 7, asks that every invoke of a host feature be a contracted call of a seam the formal
judge reads (ADR 0169 D10), for the five features it calls: `sce-host-mac`, `sce-host-random-bytes`, the credentials
(`sce-host-credential-issue`, `sce-host-credential-revoke`), `sce-host-cose-verify1` and
`sce-host-password-verify`. Each is written here as a seam document in `sce:std`. Three things no amendment before
this one decided are decided by the owner's standing rule for what no record has decided (the most long-term correct
structure, ultimate, textbook in its academic foundations, cost ignored), in the form the standard environment of a
model checker gives a component it does not compute: a free input where the component is nondeterministic, an
uninterpreted function where it is functional. Item 1 lists the documents; items 2 and 3 add the function of the
world and give its meaning; item 4 gives each feature's semantics; item 5 amends the record an operation answers
(item 1 of the amendment in order step 5); item 6 amends what a call carries (item 2 of the amendment for a call that
carries a byte string and a text); item 7 is the refusals; item 8 is what the formal judge still owes.

1. **The documents.** Each operation takes the host feature's request as its parameters, at the same types and bounds
   (named bounds kept: `mac_message`, `random_bytes`, `cose_signed`, `cose_payload`), and answers a record of
   the feature's result in which the text `error` gives way to an enumeration `outcome` of the feature's failure
   and refusal codes, with one variant for success:

   | Host feature | Seam and operation | Record answered | Outcome |
   |---|---|---|---|
   | `sce-host-random-bytes` | `sce:std/crypto/random_source.scxml`, `draw` | `random_drawn` | `random_outcome` |
   | `sce-host-mac` | `sce:std/crypto/mac.scxml`, `tag` | `mac_tagged` | `mac_outcome` |
   | `sce-host-cose-verify1` | `sce:std/crypto/cose_verify.scxml`, `verify1` | `cose_verified` | `cose_outcome` |
   | `sce-host-password-verify` | `sce:std/auth/password.scxml`, `verify` | `password_checked` | `password_outcome` |
   | `sce-host-credential-issue` | `sce:std/auth/credential.scxml`, `issue` | `credential_issued` | `credential_outcome` |
   | `sce-host-credential-revoke` | `sce:std/auth/credential.scxml`, `revoke` | `credential_revoked` | `credential_outcome` |

   Every record and enumeration is a standard document beside its seam (`stdlib/crypto`, `stdlib/auth`). No seam
   holds an abstract state: what each feature keeps (the key store, the trust sets, the issuer's records) is the
   world's, which a contract reads only through the world's calls and functions. The host features themselves stay
   (docs/SCE_HOST_FEATURES.md); a statechart moves from one to the other by the migration
   docs/SCE_CODEC_CONSUMER_MIGRATION.md gives.
2. **A function of the world.** `<sce:world>` may hold `<sce:function name="..." result="...">`, its parameters
   `<sce:param>` as a call's are. It is a world call of no contract and no frame: it carries no `<sce:require>`,
   `<sce:ensure>` or `<sce:modifies>`, changes nothing, and answers the same value for the same arguments. Its
   parameters and its result are `bool`, a fixed-width integer, `bytes[N]` or `string[N]` of a written bound: a
   handle is the world's alone, and an enumeration answers what the world did, which is a call's. It shares one scope
   of names with the world's calls, and a name the contract language applies (`len`, `slice`, `old`) is refused.
   The contracts of the init and of the operations apply it by its bare name, `hmac(key_id, message)`, at the types
   of its parameters; a world call's contract does not, so the world's contracts stay first-order over their own
   call. The interface declares it as a method of the world in Rust and a call of the world in C11, documented as a
   function, and a body calls it as it calls any world call.
3. **What a function means.** It is an uninterpreted function symbol of the theory of equality (Ackermann's
   reduction; Burch and Dill, CAV 1994): a contract knows of it only that equal arguments give equal answers. Every
   check reads it the one way a model checker gives such a symbol a value, a random oracle sampled lazily (Bellare and
   Rogaway, CCS 1993): the first application to given arguments chooses any value of the result's type, and every
   later application to the same arguments answers that value.
   - **The Kani harness** keeps a memo per function (`HarnessFunctions`, keyed by the arguments' bytes and integers)
     and answers each application from it, choosing with `kani::any` on a miss; the world's method and every
     postcondition apply the function through the same memo, so a body that answers `tag` with any other value than
     the world's `hmac` of the same key and message breaks the postcondition, and one that answers the world's value
     keeps it whatever that value is. The unwinding bound counts the fields of the records the operations answer.
   - **The simulated world** (ADR 0178 D6) keeps a memo of its own, keyed by the text of the arguments, and chooses a
     first answer as it chooses a call's.
   - **The checked caller** (item 5 of the amendment of order step 6) checks no clause that applies a function: the
     answer is the world's, which the caller does not hold, so such a clause is the body's proof's, as a clause over
     the world is.
   - **The C11 harness and Verus** apply no function yet, and a contract that applies one is refused by name ("the
     function `hmac` of the world, which the Rust harness alone applies"); a seam that declares a function and does
     not apply it is proved as before, the function a call of no contract, which over-approximates it.
4. **The semantics of each feature.**
   - **Random bytes are a free input.** The world call `fill` answers any byte string of the length asked for, or
     none, and no two draws are related: a nondeterministic choice, not a function, since two draws of one length
     differ. The bound of a draw is the named bound `random_bytes` (256), and the bytes are marked secret.
   - **A MAC and a COSE_Sign1 verification are functional.** `hmac` of `mac`, and `verifies`, `signer` and
     `payload` of `cose_verify`, are functions of the world, so two tags of one message under one key are equal
     and a statechart may compare a tag it computed with one it was given; what makes a key tag or a trust set verify
     is a world call (`key`, `trust`), since a key is retired and a trust set replaced while the system runs.
   - **A password check answers a truth value.** `matches(password, hash)` is a function of the world; whether a hash
     is due for rehashing is the world call `rehash`, since it changes when the checker's parameters do. The
     operation `verify` answers `valid` as `matches` does when its outcome is `checked`, and rehashes only a
     matching password.
   - **A credential is an opaque handle.** The world call `mint` answers a token that is not empty and of which a
     contract knows nothing more, and `revoke_all` the count revoked. A statechart only holds a token, compares it
     and hands it on, so its behaviour is the same whatever token it is given (data independence, Wolper, POPL 1986),
     and a model needs no token value beyond equality. It is a text and not a `handle:`, since a handle never
     crosses to a statechart (item 2 of the amendment for a call that carries a byte string and a text) and a bearer
     credential is handed to a client.
5. **A record an operation answers holds a byte string and a text.** Item 1 of the amendment in order step 5 gave a
   record `bool`, fixed-width integer and enumeration fields; it holds as well `bytes[N]` and `string[N]` of a
   written bound. The Rust payload of such a record is generic over the storage of what it holds (docs/adr/0086,
   section 16.3), and a seam holds it inline, as its own byte strings are: the interface names it
   `<record>::<Record>Payload<::sce_forge_runtime::portable::Inline>`. The harness reads a field of a byte string as a
   slice and one of a text as its bytes, as it reads a parameter of either.
6. **A call carries a record an operation answers, field by field.** The completion of a call of an operation that
   answers a record holds the record's fields, `_event.data.<field>`, each of the field's type (an enumeration's in
   the statechart's own type, item 1 of the amendment for the first seam written above another), in place of
   `_event.data.result`; a field of a type a call does not carry is refused on the call, naming the record. The Rust
   start site builds the completion from the record the seam answers, crossing each enumeration back into the
   machine's type and copying each byte string and text into the completion's own. A call carries `bool`, the
   fixed-width integers, an enumeration, a byte string and a text, and a record of them an operation answers.
7. **Refusals.** No code is added: a function named as a contract operation is `validation/seam-name-taken`; a
   parameter or a result of a type a function does not take is `validation/seam-type-unbounded`, which lists the
   types it does; a function with no result is `validation/missing-attribute`; a function applied where it is not in
   scope, in a world call's contract, is `expression/unsupported-builtin`; a record field of a type a record does not
   take is `validation/attribute-rule-violated`, as before. The grammar gains `<sce:function>` in
   `schemas/sce-forge-ext.xsd` and the forge AST export a seam call's `function` flag
   (`apis/forge-ast.v1.schema.json`), both `pre-release` in SCE_WIRE_CONTRACTS.md and both additive.
8. **What the formal judge still owes.** The document model (`formal::document_model`, item 6 of the amendment in
   order step 8) still refuses, by name, a call whose result is a record or a byte string or a text
   (`formal/no-translation`), so a statechart that calls one of these seams is modelled once it reads the record's
   fields as one completion of several fields, holds a byte string and a text as the contract module does
   (`BytesUpTo(N)`), and reads each function of the world as a variable of the model holding the function's answers
   so far, a partial function that grows at each first application (the random oracle of item 3, sampled lazily, as
   TLA+ writes it: a variable `f \in [D -> R \cup {None}]` that an action sets at an argument still `None`). The
   contract module of a seam with no abstract state writes no module today, and a seam that applies a function gains
   one only with that change. The document model's part is built ("Amended 2026-12-08: the model of a call holds what
   a call carries"); the contract module's is not.

## Amended 2026-12-08: the model of a call holds what a call carries

Item 8 of the amendment above left the document model owing three things, and item 5 of the amendment for a call that
carries a byte string and a text left it a fourth: a call whose parameter or result is a byte string or a text was
refused by name. All four are built in `formal::document_model` and `formal::seam_model`, in the forms that item 8
names, so a statechart that calls a standard seam of a host feature has a model.

1. **A call carries a byte string and a text.** The model holds each as the statechart's model holds it
   (docs/adr/0156, D17): a byte string as the sequence of its bytes, a text as the sequence of its code points, of at
   most its bound's UTF-8 bytes (`Values.tla`'s `IsText`). A call explores one over two constants of the document's
   assumptions module, `ByteValues`, the values of a byte, and `MaxBytesLength`, the longest explored, which a run's
   configuration gives as it gives `IntValues`: `<Seam>BytesUpTo(n)` is every sequence of at most `n` and at most
   `MaxBytesLength` values of `ByteValues`. Both are bounds of the exploration, and a verdict holds within them.
2. **The reader of a contract for a call holds them wherever it held a scalar.** `CallReader` read a seam whose
   state, world state, parameters and results were truth values, integers and enumerations; it reads as well a byte
   string and a text of a written bound in each of those places and in a field of a record an operation answers. The
   contract's `len` of a text is its UTF-8 bytes (`Utf8Length`), as every lane measures it, and a `slice` of a text is
   refused, since the model of a call holds its code points.
3. **A function of the world is the graph of its answers so far.** The seam's record in `services` holds, for each
   `<sce:function>`, a set of pairs of a tuple of arguments and an answer, empty as the seam starts. A postcondition
   that applies the function is answered by a value the outcome of the call chooses, which agrees with every answer
   the graph holds for the same arguments and with every other application of the function in the same call, and the
   graph then holds it: the function is fixed at its first application to each argument and never changes (item 3 of
   the amendment above; the variable `f \in [D -> R \cup {None}]` of its item 8, written as the set of the pairs that
   are not `None`, so no value stands for an argument not yet applied). It holds whether or not the seam keeps its
   contracts: it is the world's, not the body's. A precondition and the init's contract are read where no outcome is
   chosen, so one that applies a function is refused by the function's name.
4. **A record an operation answers is a completion of several fields.** The completion of such a call carries each
   field of the record, `_event.data.<field>`, each a value the outcome chooses in its field's kind, in place of
   `result` (item 6 of the amendment above); the document's schema of the completion names the same fields, or the
   call is refused.
5. **What stays refused** by name (`formal/no-translation`): a seam whose state or world state holds a fixed array or
   a seam below; a parameter, a result or a record field that is a list, a map or a set, of which no call explores a
   value; a byte string or a text whose bound is no written number; a function of the world with no
   parameter; an `<sce:action>` of a statechart that imports a seam; and a statechart a properties document observes.

**Progress (2026-12-08).** Items 1 to 5 are in the generator, with no committed model of a chart that calls such a
seam yet. The fixtures are in `sce-build/tests/fixtures/formal_seam_call`: `stamp.scxml`, whose operation takes a
byte string and answers a text, `notary.scxml`, whose state holds a text and whose operations apply a function of
its world, in a postcondition and in a precondition, and `tape.scxml`, whose state holds a fixed array. The tests are
`a_call_that_carries_a_byte_string_and_a_text_is_modelled`,
`a_function_of_the_world_is_held_as_the_graph_of_its_answers`,
`a_precondition_that_applies_a_function_of_the_world_is_refused_by_its_name` and
`a_call_that_answers_a_record_and_applies_a_function_is_modelled` (the standard seam `sce:std/crypto/mac.scxml`), in
`sce-build/src/formal/document_model.rs`.

## Amended for a C11 machine that calls a seam (2026-12-08)

Item 13 of the amendment of order step 4 named what kept the C11 lane's refusal of a statechart that imports a seam:
the checked caller, the site in the generated machine that starts a call, and the delivery of its completion. This
amendment writes the three, for a downstream consumer whose statecharts of device drivers are C11 daemons. Its
decisions are taken by the standing rule of the amendments before it, each with what it rests on. Item 10 amends item
11 of the amendment of order step 6 and ends item 13 of the amendment of order step 4 for C11; item 11 says what
stays. No diagnostic code is added: what a C11 machine cannot call is refused by the codes a Rust one is.

1. **The clauses a call checks are chosen once, and each lane lowers them.** Item 5 of the amendment of order step 6
   says which clauses a call checks. That choice, the order of the checks, the time an operation returns within and
   the words a breach names its clause by are made for no language (`forge::generator::seam_interface::checked_calls`,
   `breach_clause`), and each lane lowers what they answer: the Rust caller (`caller_items`) and the C11 caller
   (`c_caller_items`). A clause is translated by the one translator of a contract, in a dialect of its own
   (`seam_contract::Dialect::C11Call`) beside the dialect CBMC reads, so the proof and the call read one clause.
2. **A clause is read totally.** A contract's integers are read in 128 bits, wide enough for every bounded integer a
   seam declares; the Rust caller reads them in `i128`. C defines no result for an overflow, a division by zero or a
   reading outside an array, so the C11 caller writes each such operation through a function of `sce/seam_call.h`
   that clears a flag where the operation has no value: a clause holds when its condition is true and every operation
   it evaluated had a value, and a clause that does not hold is a breach. The Rust caller panics where the C11 caller
   answers a breach; a C11 daemon has nothing to unwind into, and a breach is an outcome its statechart already takes.
   The reading needs a 128-bit integer, which a compiler says it has by `__SIZEOF_INT128__`: the header defines
   `SCE_SEAM_CHECKED_CALLS` there. Where it is not defined, the header of a seam declares its world, its operations
   and its abstraction and no checked caller, and a machine that calls a seam stops its compilation by `#error`. No
   clause is read in a narrower integer, where it would hold or break differently from the contract module.
3. **The checked caller is in the seam's C11 header.** `<seam>_caller_t` holds a body, its world, the deployment's
   clock in microseconds (`sce_seam_clock_fn`) and what the clock is handed; it borrows the body and the world, which
   outlive it. `<seam>_call_<operation>` takes the caller, the operation's parameters as the operation's own function
   takes them, the place of the result where the operation answers one, and the place of the fault
   (`sce_seam_fault_t`: its kind, the seam, the operation, and the clause or the time allowed and the time taken),
   and answers whether the call kept its contract. The timeout is judged before the postconditions, as the Rust caller
   judges it; the clock is read only by a call of an operation that returns within a time, and a clock that went back
   measures no time. The functions are `static inline` over the three headers a freestanding implementation has: no
   heap, no global and no library call. A body and its world need none of it.
4. **The host's table answers the caller of each seam.** Item 9 of the amendment of order step 6 gives a Rust machine
   `<Machine>Seams`, an accessor per imported seam. The host of a C11 machine is its table of function pointers,
   `<machine>_actions_t`, so the table has a member per imported seam, named by the import's alias:
   `<seam>_caller_t *(*<alias>)(void *user_data)`, asked with the table's `user_data` at each call. A machine that
   imports a seam has the table whether or not it writes an `<sce:action>`, and a start with a table whose member is
   NULL is refused as one with a NULL action is. The caller a member answers is not NULL and is the host's to keep
   while the machine runs.
5. **The start site hands each argument typed, and no request is written.** The Rust start site reads its arguments
   back from the request record item 4 of the amendment of order step 6 derives. A C11 request carries each
   `<param>` as a text, and a C text ends at its first zero byte, which a byte string may hold. So the C11 start site
   lowers each `<param>` by the rule an `<sce:arg>` of an action is lowered by
   (`static_lowering::lower_static_argument_as`), into the parameter's type, and holds it in the type the seam's
   header takes it in (`seam_call::C11Held`): a truth value or an integer in its C type; an enumeration in the type
   its document declares, of which the machine's own type of it is an alias, so the value crosses as it is; a text
   and a byte string in the buffer of the parameter's bound, filled by the function the seam's header gives and lent
   by its address for the length of the call. The static lowering writes no request for the invocation
   (`StaticTarget::hands_a_seam_call_its_arguments`), and no request record, no check of a request and no completion
   function of a host is declared for it. The arguments and the answer stand on the stack of the start site for the
   length of the call, at the bounds the seam declares.
6. **The call is made as the invocation starts, and the machine queues its outcome.** The start of the invocation
   calls `<machine>_start_seam_call_<id>` where it would hand a host-run invocation to its invoker (item 9 of the
   amendment of order step 6: no invoker serves `sce:seam`). The function makes the call outside every activity of
   the machine's scratch, and the call returns before the start does (item 6 there). It then writes the outcome into
   the scratch, under the activity a host's answer is written under, and queues it on the external queue with
   `_event.invokeid`: `done.invoke.<id>` with the JSON of the completion record, or `error.seam.contract` or
   `error.seam.timeout` with the JSON of item 5 there, which both lanes write alike. The event carries a token of its
   own, drawn from the count the starts of host-run invocations draw theirs from, as the Rust engine stamps the
   outcome it delivers: a completion of a host-run type with no token is refused where it is dequeued. The exit of
   the state cancels nothing, since no call is running. Nothing the body was lent is held past the call.
7. **What a C body answers is read within its bounds.** A Rust body answers in types that hold their bounds, and a C
   body in structs it can fill past them. The start site ends an answered text at its bound before the completion
   borrows it, and copies an answered byte string at most to the record's bound under the length the body gave, so a
   length past the bound is refused whole where the record is written, as data the slot cannot hold is (ADR 0086,
   section 8.5 (b)). A record an operation answers is carried field by field (item 6 of the amendment of 2026-12-07),
   each field read so.
8. **An action is a statement that leaves its block at a breach.** `<sce:action name="<alias>.<operation>">` is
   lowered to a block that holds each argument as item 5 holds it, makes the call through the caller the table
   answers, and at a breach raises it on the internal queue, as `error.seam.contract` or `error.seam.timeout` with
   the breach's JSON, and returns from the function its block is (item 8 of the amendment of order step 6). Where the
   C11 lowering of an argument can fail, the failure is read once the arguments are held and before the call: the
   call is not made, `error.execution` is raised where the document takes it, and the block ends (ADR 0167, D4). On
   every lane, an action of a statechart that imports a seam is outside the class of content a printed body runs
   (ADR 0168), since it can end its block.
9. **The breach is an input of the slot.** A C11 machine sizes the slot of `_event.data` from its document (ADR 0086,
   section 8.6). The longest breach of the seams a machine imports is measured where the machine is generated
   (`seam_call::c11_breach_max_len`): the JSON of each clause a call checks, and of the two times of each operation
   that returns within one, at their longest. The slot holds it, and the place an action writes its breach into is
   reserved at the same length.
10. **Lanes.** A statechart that imports a seam is generated for Rust and for C11 (`seam_call::SEAM_CALL_LANES`).
    Every other lane refuses it by name at the import, as item 11 of the amendment of order step 6 says, and the
    refusal names the two lanes and why its own calls none.
11. **What stays.** The C11 header of a seam above another is refused by name: such a seam's world answers the
    checked caller of each seam below (item 2 of the amendment for the first seam written above another), which the
    world of a C11 seam does not declare and the CBMC harness of its body does not describe, so a seam above another
    is generated for Rust. A C++ machine calls no seam yet: it would call the seam's C11 header and its C11 body, and
    no site that starts a call or delivery of its completion is generated for it. The model of a machine refuses an
    `<sce:action>` of a statechart that imports a seam on every lane (item 5 of the amendment of 2026-12-08).

**Progress (2026-12-08).** Items 1 to 10 are in the generator and the C11 runtime. The checked caller's reading is
held by `c11_unit_seam_call` (`backends/c/tests/unit/seam_call_test.c`) and the header by
`a_seam_generates_its_interface_in_rust_and_c11`; the machine by `a_statechart_calls_a_seam` and
`a_c11_machine_sizes_its_event_data_slot` (sce-build) and, run over bodies that keep and break the contract and a
late clock, by `c11_integration_a_statechart_calls_a_seam`
(`backends/c/tests/integration/test_a_statechart_calls_a_seam.c`), on the statecharts `shop` and `desk` the Rust lane
runs.

## Amended 2026-12-08: the completion of a call keeps the marks of the record it carries

Item 6 of the amendment of 2026-12-07 carries a record an operation answers field by field: the build derives the
completion's record from the fields of the record the seam's document names. It derived each field from its type
alone, so a field its schema marks (`sce:sensitivity`, ADR 0109 D14) reached `_event.data` with no mark, and a
`<log>` of the bytes `sce:std/crypto/random_source.scxml` draws, which `random_drawn` marks secret, wrote them in the
clear. Decided by the standing rule, with what each rests on:

1. **A field of the completion is the declared field, carried on.** The completion's record takes each field's type
   and its mark from the declaration of the record the operation answers, read in one place
   (`forge::seam::ResultRecord::of`, through `sensitivity::field_marks`, the reading `Marks::note` makes of an imported
   schema). ADR 0109 D14 puts a mark on the schema so that it is declared once and followed by type; a second
   declaration of the same field that dropped it is what the rule is there to prevent.
2. **The marks are held under the derived record's identity.** A mark is found by the identity of the record a place
   holds (`sensitivity::Marks`). The completion is a record of its own (`sce:seam-result#<id>`), so
   `seam_call::resolve` holds its marks under that identity beside the marks the imports were read with
   (`SCXMLModel::imported_marks`), and every judgement of a mark reads it as it reads an imported schema's: the
   marker a `<log>` writes (ADR 0109, Open question 9), the read a secret request field is given from (ADR 0193, D6),
   and the TTCN-3 export's log.
3. **One lowering, every lane.** The marker is written where the expression is lowered, before any lane, so Rust,
   C11 and C++ write the same text, and so does each lane that comes to call a seam.
4. **What has no mark.** A value an operation answers that is no record is the completion's one field `result`, and
   a parameter is a field of the request: a seam's document declares a type for each and no mark, so neither has
   one. A value that is a secret is answered in a record that marks it.

**Progress (2026-12-08).** Held by `forge::seam_call::tests::a_derived_record_keeps_the_marks_of_the_fields_it_takes`
and, in `sce-build/tests/a_statechart_calls_a_seam.rs`, by
`a_log_of_a_marked_field_of_a_completion_writes_its_marker` (Rust, C11 and C++),
`a_completion_of_an_unmarked_record_logs_every_field_as_it_is` and
`the_bytes_the_standard_random_source_draws_are_secret_in_a_log` (Rust, C11 and C++); each step of the carrying is a
mutant of `sce-build/tests/mutations/a_completion_keeps_the_marks_of_its_record.cases`. A `<send>` that carries a
marked value to a place of no mark is judged by no rule of this tree: the judgements of a mark are the marker a
`<log>` writes and the read a secret request field takes (ADR 0193, D6), and this amendment adds none.

## Amended for a C++ machine that calls a seam (2026-12-08)

Item 11 of the amendment of order step 6 named two callers that waited for a C11 body: the C11 machine's, which the
amendment for a C11 machine that calls a seam wrote, and the C++ machine's over a C11 body, which its item 11 left.
This amendment writes the second. Its decisions are taken by the standing rule of the amendments before it, each with
what it rests on. Item 9 amends item 10 of that amendment and ends its item 11 for C++; item 10 says what stays. No
diagnostic code is added: what a C++ machine cannot call is refused by the codes a Rust one is.

1. **A C++ machine reads no header of the C11 lane.** The words "it would call the seam's C11 header" are not kept as
   written. A seam's C11 header names the C forge runtime (`sce/forge/bytes.h`, the types a text and a byte string are
   held in), whose headers have the names of the C++ forge runtime's under one include root, so no translation unit
   reads both and a target that links both is refused when its build is generated (ADR 0111, the amendment of
   2026-12-07 on a deployment's limits). A C++ machine reads the C++ forge runtime, so it cannot include the header,
   though the header opens `extern "C"` for a C++ reader. So the boundary between the two languages is a function of C
   linkage and not a header: the C11 header declares one over each checked call, and the C++ machine declares the same
   function for itself and calls it. The body, the world, the contract's reading and the checked caller stay the C11
   lane's, written and proved once.
2. **The entry.** For each operation a statechart may call, the header declares
   `int <seam>_enter_<operation>(struct <seam>_caller *, ...)` beside the checked caller, wherever
   `SCE_SEAM_CHECKED_CALLS` is defined (`forge::generator::seam_interface::c_entry_item`). Every parameter is a type
   C and C++ spell alike (`EntryCrossing`): a truth value or an integer as it is; a value of an enumeration as the
   number its document declares for it, widened to `uint64_t`; a text as its characters ended by a NUL; a byte string
   as its bytes and their count. An answer is handed back through places the caller gives: a value through a pointer,
   a text into a buffer and its capacity, a byte string into a buffer, its capacity and the place of its length, and
   a record field by field (item 6 of the amendment of 2026-12-07). The entry holds a text and a byte string in the
   seam's own types, makes the checked call, and answers the kind of the breach as an `int`
   (`sce_seam_fault_kind_t`), with the clause or the two times through three places it is given last, and every
   place of the answer as it was at a breach. An operation over a fixed array, which no statechart holds a value of,
   has no entry. The entries are defined by the one C source of a program that defines `<SEAM>_SEAM_ENTRIES` before
   it includes the header, so two sources that include it define nothing twice; a source that defines the macro where
   no checked call is compiled stops its compilation by `#error`. An entry's name and the names of its places are
   names the header takes, so a document whose operation or parameter meets one is refused by name on C11 (item 12
   of the amendment of order step 2).
3. **One text, declared twice.** C linkage carries no types, so a C++ declaration that differed from the header's
   would link and misread its arguments. The machine's declarations and the header's are therefore one text of one
   function (`seam_interface::seam_c_entry`, `EntryShape::prototype`), written before the machine's namespace in an
   `extern "C"` block that also declares `struct <seam>_caller` and never completes it
   (`seam_call::cpp_entry_decls`); `a_cpp_machine_declares_each_entry_as_the_seams_c11_header_does` holds the two to
   each other. The numbers of `sce_seam_fault_kind_t` a C++ machine reads (0, a call that kept its contract; 2, a
   late return; any other, a broken clause) are written in `SCE::SeamBreach::answered`, and the C runtime's unit test
   asserts them of the enumeration.
4. **The host answers the caller as a pointer it never reads through.** Item 4 of the amendment for a C11 machine
   gives the host's table a member per imported seam. A C++ host is `<Machine>Actions`, so it has a pure virtual
   method per import, named by the alias as a method is spelled: `virtual ::<seam>_caller *<alias>() = 0;`
   (`seam_call::cpp_host_members`), asked at each call. The caller is a struct only C completes: the C source that
   holds the body, its world and its clock fills it and hands the C++ host its address. A machine that imports a seam
   has the interface whether or not it writes an `<sce:action>`, and the host a traced machine calls in place of its
   own hands the question on untold, since a call of a seam is no act of the host (ADR 0156, D17).
5. **The start site hands each argument typed, and no request is written.** As a C11 machine does (item 5 there),
   and for its reason: a request carries a `<param>` as a text, which ends a byte string at its first zero byte. The
   site lowers each `<param>` into its parameter's type (`static_lowering::lower_static_argument_as`), holds it in a
   local (`seam_call::CppHeld`) and hands it over in the entry's form: an enumeration, which the machine holds in a
   type of its own, as its number (`<Type>ToUnderlying`); a text held as `std::string` by `c_str()`; a byte string
   held as `std::vector<uint8_t>` by `data()` and `size()`. Of the invocation only the completion record is declared
   (`<Id>Result`): no request record, no check of a request, no `<Type>Invoker` for `sce:seam` and no completion a
   host calls. A machine that names no unit of an enumeration's document for the call declares none
   (`StaticTarget::seam_call_crosses_enum_units`).
6. **The engine queues the outcome.** The call is made as the invocation starts and returns before the start does
   (item 6 of the amendment of order step 6). `StaticExecutionEngine::completeSeamCall` queues `done.invoke.<id>` with
   the JSON of the completion record, and `failSeamCall` queues `error.seam.contract` or `error.seam.timeout` with the
   breach's JSON, both on the external queue with `_event.invokeid`, under a token of its own drawn from the count the
   starts of host-run invocations draw theirs from (`HostInvokeLedger::issueToken`): a completion of a host-run
   invocation with no token is refused where it is dequeued. `SCE::SeamBreach` (`core/HostProcessor.h`) is the C++
   port of `sce_rust_runtime::SeamBreach` and writes the JSON of item 5 of that amendment member for member. The exit
   of the state cancels nothing, since no call is running.
7. **What a C body answers is held to the machine's types, and refused whole.** Item 7 of the amendment for a C11
   machine reads an answer within its bounds. The entry ends an answered text within the buffer it is given, which
   holds the bound and a terminator, so the machine reads no byte past it. It answers a byte string with the length
   the body gave and copies no more than the buffer holds, so the start site knows a length past the bound and refuses
   the completion; and a number no variant of the enumeration declares, or one its carrier does not hold, is refused
   likewise. A refused completion is delivered in no part: `error.execution` names the invocation and what was
   answered where the document takes that event (`static_lowering::answer_refusal`, the reason an event whose data is
   no value of its payload is refused with), and nothing is raised where it does not. The checks are made before the
   record is built, so no field of a refused answer is cut to fit.
8. **An action is a statement that leaves its block at a breach.** `<sce:action name="<alias>.<operation>">` is
   lowered to an expression that is true when the call was not made or broke its contract (`seam_call::CppSeamAct`):
   it holds each argument as item 5 holds it, calls the entry, and at a breach raises it on the internal queue
   (`StaticExecutionEngine::raiseSeamBreach`), and the dispatcher ends the block as it does at an error (item 8 of
   the amendment of order step 6). Where computing an argument can fail, the failure is read once the arguments are
   held and before the call: the call is not made, `error.execution` is raised where the document takes it, and the
   block ends (ADR 0167, D4). The call adds no method to `<Machine>Actions` beyond the accessor of item 4.
9. **Lanes, and where the program builds.** A statechart that imports a seam is generated for Rust, C11 and C++
   (`seam_call::SEAM_CALL_LANES`); every other lane refuses it by name at the import, and the refusal names the
   three. A seam's document is still generated for Rust and C11 alone (D2): its interface is theirs, and
   `sce_add_forge(... LANGUAGE cpp)` of a seam stays refused. A program whose C++ machine calls a seam therefore has
   a C part, a library of its own: the seams' C11 headers (`sce_add_forge(... LANGUAGE c11)`), their bodies, and the
   source that defines the entries, compiled against the C forge runtime and the C seam runtime, which the library
   links privately so the C++ target reads the C++ runtime alone. An entry stands over a checked call, which is
   compiled where the C compiler has a 128-bit integer (item 2 of the amendment for a C11 machine): where it has
   none, the source that defines the entries is refused by item 2's `#error`, as a C11 machine that calls a seam
   is.
10. **What stays.** A seam above another is generated for Rust alone, as item 11 of the amendment for a C11 machine
    says, so no C++ machine calls one. A text a statechart hands over that holds a zero byte ends there, as every
    text a C function takes does; a seam's contract that must read past one takes a byte string. A text a C body
    answers is read as the bytes it wrote and is not judged as UTF-8. The model of a machine refuses an
    `<sce:action>` of a statechart that imports a seam on every lane (item 5 of the amendment of 2026-12-08).

**Progress (2026-12-08).** Items 1 to 9 are in the generator, the C11 header's template and the C++ engine. The
entry is held by `a_c11_header_declares_an_entry_over_each_checked_call`,
`an_entry_carries_each_value_in_a_type_c_and_cpp_spell_alike` and
`a_name_an_entry_takes_is_refused_where_the_document_s_meets_it`
(`sce-build/tests/a_seam_generates_its_interface_in_rust_and_c11.rs`); what the machine writes by the unit tests of
`forge::seam_call` whose names begin `a_cpp_` and, in `sce-build/tests/a_statechart_calls_a_seam.rs`, by
`the_cpp_machine_calls_the_operation_through_the_entry_of_the_seams_header`,
`a_cpp_action_calls_an_operation_of_no_result_through_its_entry`,
`a_cpp_machine_declares_each_entry_as_the_seams_c11_header_does`,
`the_cpp_machine_crosses_an_enumeration_as_its_number_and_checks_the_answer`,
`the_cpp_machine_hands_a_byte_string_and_a_text_over_and_takes_each_back` and
`the_cpp_machine_builds_a_records_completion_field_by_field`. The machines `shop` and `desk` the Rust and C11 lanes
run are generated as C++ and run over the C11 lane's bodies, one that keeps the contract, ones that break it, a late
clock and a body that answers a byte string past its bound, by `AStatechartCallsASeamTest`
(`tests/integration/AStatechartCallsASeamTest.cpp`, with `tests/integration/seam_call/seam_bodies.c`), in
`static_datamodel_generated_cpp_test`.

## Amended 2026-12-08: a seam takes a value that may be absent and a list of a count

mass-licensing claim 28 (ADR 0212) asks an operation for two things no seam could write: a parameter the caller may
leave out (the greatest age of an authentication it accepts) and one that is any number of texts up to a bound (the
classes of authentication it asks for). A signature is frozen where it lands, so neither is written by hand (a truth
value beside a value, a text cut at its spaces): the types of a seam gain the two types the statechart's own type
grammar already has for them, `optional<T>` (ADR 0055) and `list<T>[N]` (ADR 0086), and a contract reads them by the
words and the meanings those records give them. Nothing here is the identity seam's: every seam writes them. Item 1 is
the types and where they stand; items 2 and 3 are how a contract reads them; item 4 is what each generated unit holds
them in; item 5 is what each check does with them; item 6 is D5 as its rule reads a body that holds one; item 7 is
what a call from a statechart carries of them; item 8 is the refusals. Code cites this section as "the amendment for a
value that may be absent".

1. **The types.** Beside the types of item 2 of the amendment in order step 2:

   | Type | Its element |
   |---|---|
   | `optional<T>` | `bool`, a fixed-width integer, `enum:<alias>`, `bytes[M]` and `string[M]` |
   | `list<T>[N]` | the same |

   Each stands where a value of a seam stands: a field of the abstract state and of the world state, a parameter of
   the init, and a parameter and a result of a world call and of an operation. An optional value is a field of a
   record an operation answers too.

   `list<T>[N]` is zero to `N` values of `T`, as ADR 0086 writes it (`list<T>[0..N]` is the same type), and
   `list<T>[N..N]`, whose count is fixed, stays the fixed array it was, of a scalar element. `N` is at least 1, and it
   and the bound `M` of an element are written as numbers: a named bound moves a text or a byte string that stands
   alone (item 4 of the amendment for the first seam written above another), and a list's unit names its count. A
   least count between the two (`list<T>[2..8]`) is refused: a seam's units hold a list no tighter than its bound, and
   a contract states a least count as a clause, `len(xs) >= 2`. Nothing nests further: no optional list, and no list
   of lists or of optional values. A function of the world takes and answers neither, since its
   arguments are the key its answers are remembered by (the amendment that makes the host features standard seams,
   item 3), and the init's result stays an enumeration. A list is no field of a record an operation answers: a record
   is an event schema, and what a statechart holds of a list in one is ADR 0086's to say when a seam needs it.
2. **A contract reads a value that may be absent as a statechart does** (ADR 0055, sections 2 and 3), with no word of
   its own:
   - `null` is the absent value, and `x === null` and `x !== null` ask whether `x` is absent;
   - `x === y` is total: two optional values are equal where both are absent or both are present and equal, and `x ===
     5`, an optional value against a present one, holds where `x` is present and holds it;
   - `x ?? d` is the value of a present `x` and `d` of an absent one;
   - `x.value` is the value of a present `x`, read only where the clause proves it present by the narrowing of ADR
     0055: on the right of `x !== null && ..`, on the right of `x === null || ..`, and in the branch of `c ? .. : ..`
     its condition proves it in. Anywhere else it is `expression/optional-read-unproven`;
   - an optional byte string or text is read by those words and no other: `x === y` compares the bytes two present
     ones hold, and `x.value` and `x ?? d` are a byte string or a text, measured, sliced and compared as one that
     stands alone (`len(x.value) > 0`, `x.value === xs[0]`);
   - an order, an arithmetic operation, `len` and a truth test of an optional value are type errors, as there.

   A clause is one expression, so what one clause proves the next does not hold: a postcondition that reads `x.value`
   proves `x` present itself, whatever the precondition said. The initial value of an optional field is `null` or a
   literal of its element.
3. **A contract reads a list as a statechart does** (ADR 0086): `len(xs)` is its count and `xs[i]` its element at `i`,
   counted from 0. An element that is a byte string or a text is read as one that stands alone: measured, sliced and
   compared, never one byte of it (item 3 of the amendment in order step 2). An index is read within the count, which
   the clause that reads it keeps (`len(xs) > 2 && xs[2] === t`): one past the count is no value, and each check that
   reads it fails there, as `slice` past its byte string does. The contract language has no quantifier, so a clause
   over every element is written out to the bound.

   `xs === ys` compares two lists whole: they are equal where their counts are and each element within them is, as two
   byte strings are. A statechart's expression takes no whole list as an operand (ADR 0086, section 6.1), since no
   machine's backend compares two in one expression; a contract is no machine's code, and each of its readers compares
   two lists (item 5), so the comparison a frame's postcondition needs, `world.asked === wanted`, is written as it is
   for a byte string. A fixed array and a list of a count are two types, and comparing one with the other is refused
   by name.

   The initial value of a list field is the empty `initial`, the empty list, or the literals of its first elements,
   separated by commas, no more than its bound; an element that is a byte string or a text has the empty literal alone
   (item 3 of the amendment in order step 2), so a list of them starts empty.
4. **What holds them.**

   | | Rust | C11 |
   |---|---|---|
   | `optional<T>` | `Option<T>` | `sce_optional_<elem>_t` |
   | `list<T>[N]` | `::sce_forge_runtime::portable::BoundedList<T, N, Inline>` | `<seam>_<elem>_list_<N>_t` |

   The Rust list is the bounded list held in place, which a byte string is one of, and it starts from its literals by
   `proven`, which no run can fail. The C11 optional value is the struct of `present` and `value` that
   `sce/forge/optional.h` declares, the one a statechart's variable of the type is held in; one of an enumeration is
   declared in the seam's header by that header's `SCE_OPTIONAL_DECLARE`, under a guard of its name, and one of a text
   or a byte string by `SCE_OPTIONAL_DECLARE_STRING(M)` or `SCE_OPTIONAL_DECLARE_BYTES(M)` over the buffer of its
   bound (`sce_optional_string_8_t`), under the guard every unit that holds one shares (`SCE_OPTIONAL_STRING_8`), so
   a program whose machine holds one too declares it once. The C11 list is a
   struct of `items[N]` and the count `len`, declared once in the seam's header and named by its element and its bound
   (`inquiry_string_8_list_2_t`).

   An optional truth value, integer or value of an enumeration is passed and returned as a value. A list, and an
   optional byte string or text, are passed by reference in Rust (`&Option<T>`) and by a pointer to the caller's in
   C11, as a byte string is, and returned as a value; a contract's translation reads a lent one borrowed. An element
   that is a text or a byte string, of a list or of an optional value, is the alias or the buffer of its bound that
   the seam declares for one that stands alone.
5. **What each check does with them.**
   - **The contract's own typing** (`forge::seam`) is the expression language's, which held both types already; it
     gains their admission and the element of a list a path names (`world.classes[0]`).
   - **The Kani harness** chooses an optional value as absent or any value of its element, and a list as any count up
     to its bound and any value of each element, through an `Any` written for each element type a list holds (one for
     the lists of every element would overlap the byte strings', the lists of `u8`). An integer is read in `i128`
     wherever it stands: two optional integers are compared by the values they hold so read, and `x.value` is a
     `match` whose absent arm is `unreachable!`, which the narrowing proved and the harness proves again. An
     optional byte string or text is read borrowed (`as_ref`) and as the bytes it holds. A list is read as the slice
     of the values it holds. The unwinding bound counts a list's elements as it counts a fixed array's.
   - **The CBMC harness** holds each to its type where C11 does not: a list it chooses is of a count within its bound,
     each element within the count is a value of its type, and so is the value a present optional value holds (a
     variant of its enumeration, a text that ends within its buffer, a byte string no longer than its bound); what a
     body answers or hands the world is asserted so. Two optional values are equal where both are absent or
     both are present and hold one value, written out over `present` and `value` (the place of an absent one's value
     holds anything), and two lists where their counts are and each element within them is. `x.value` and `xs[i]` are
     read under an assertion that `x` is present and `i` within the count.
   - **The contract module** (D4) explores an optional value as the sequence of nothing or of its one value, `<<>>`
     and `<<v>>`: `null` is `<<>>`, `x.value` is `x[1]`, `x ?? d` is `IF x = <<>> THEN d ELSE x[1]`, and a present
     value compared with an optional one is written as the sequence of it; an optional byte string or text is that
     sequence over the byte strings the module explores (`Bytes8Optional`). A list is explored as the sequences over
     its element's domain of each length up to its bound and to `MaxListLength`, a bound of the run beside
     `MaxBytesLength` which the configuration binds to the module's `ExploredMaxListLength`, 2. A module of no list
     declares neither, so each module written before is written as it was.
   - **The simulated world** (ADR 0178 D6) tries an optional value at `null` and at each value of its element's
     domain, and a list at the lists the contract module explores, of each length up to its bound and to
     `SIM_MAX_LIST_LENGTH`, the module's `MaxListLength`; each beside the parameters and the fields before the call of
     its type, and an optional integer at the value a postcondition equates it to. A value a call chooses is tried too
     at each value a list among the call's parameters and the fields before the call holds, held where the value may
     be absent: a text's domain is the few byte strings the module explores, and a postcondition that holds an
     answer to one of the texts its caller listed would otherwise admit no answer but none.
   - **The checked caller** checks a clause over them as it checks any clause that reads the parameters and the result
     alone. What the translation writes for them carries no parenthesis a compiler warns of, since the caller's unit
     is compiled under the consumer's lints. The C11 caller (the amendment for a C11 machine that calls a seam)
     reads them as it runs, where no proof holds either to its type: `x.value` of an absent `x` and `xs[i]` past
     the count leave the clause no value, which is a breach, as an operation C leaves undefined is; a count is read
     no further than the places its list has; and two lists of integers, truth values or values of an enumeration
     are compared by their counts and the bytes of the values they hold. Two lists of byte strings or of texts
     compared whole are refused by name in a clause a C11 call checks, since the header is standard C11, which has no
     loop inside an expression, and the buffer of a text holds bytes that are no part of it; such a contract compares
     them element by element, to the bound.
   - **Verus** holds the truth values and the fixed-width integers alone (the amendment in order step 7), and a pure
     seam of an optional value or a list is refused by name, as one of a byte string is.

   Two forms the typing admits have no translation, and each reader refuses the clause by name: `null` standing where
   it is not compared (a default of `??`, an argument), which has no type of its own to be written in, and a
   conditional one of whose branches alone may be absent (`c ? x : 3`), whose two branches are two types in every
   reader. A contract writes the second as two comparisons, `c ? y === x : y === 3`.
6. **D5 as the rule reads a body that holds one.** Clause 1 in Rust (item 8 of the amendment in order step 3) admits,
   beside what it admitted, a field that is an `Option` of a scalar, of an enumeration of the seam or of a byte string
   or a text of the seam, and a `BoundedList` held in place (`Inline`) of any of those but an `Option`; a list held
   on the heap is refused, as every allocation is. The rule's version is 4, so each body is judged again. Clause 4 is as it was: a
   body reads a list by `as_slice`, `len` and `clone`, and passes one on by reference. No body of the tree builds a
   list, so no constructor of one and no `push` is among the calls clause 4 admits, and a body that needs one is
   refused by clause 4 until it is. The C11 rule reads the goto program and is unchanged.
7. **What a call from a statechart carries of them, and what it still owes.** A call carries `bool`, the fixed-width
   integers, an enumeration, a byte string, a text and a record of them (the amendment that makes the host features
   standard seams, item 6). Of the values that may be absent it carries a `bool` and an integer as a parameter, and a
   `bool`, an integer and a text as the result or as a field of the record an operation answers, on each lane a call
   is generated for. Of the lists of a count it carries one of fixed-width integers and one of texts, as a parameter.

   - **A parameter.** The `<param>` or the `<sce:arg>` is an expression of the optional type: a variable of it, `null`,
     or a present value, which is lifted as an assignment to an optional variable lifts one (ADR 0055, section 2). It
     is held to the parameter where it is written, and one whose evaluation can fail is `validation/seam-call`, as an
     action's argument is: a call is made whole or not at all, so the document assigns the value to a variable first.
     The parameter is no field of the request the build derives for the call, since the text a request crosses as has
     no spelling for an absent value: the start site hands the operation the typed value the machine computes. The
     Rust site binds it beside the request, which holds the parameters that are always given and is not built where
     every parameter is handed over; a C11 and a C++ site hand every argument typed already.
   - **An answer.** The field of the completion is of the optional type, and `_event.data.<field>` is read by the
     words of ADR 0055.

   | | A parameter | An answer |
   |---|---|---|
   | Rust | `Option<T>` | `Option<T>`, a text copied into the machine's own where it is present |
   | C11 | `sce_optional_<elem>_t`, as a value | the same struct, taken whole by the completion's field, a text's buffer ended at its bound first |
   | C++, through the entry | `bool sce_seam_has_<p>, T <p>` | `bool *sce_seam_outhas_<f>, T *sce_seam_out_<f>`; of a text `bool *sce_seam_outhas_<f>, char *sce_seam_out_<f>, size_t sce_seam_outcap_<f>` |

   An entry names no struct of the C11 runtime (the amendment for a C++ machine that calls a seam, item 2), so a value
   that may be absent crosses it as whether it is present and its value. The entry fills the struct the checked call
   takes member by member, absent unless the caller said present, and the value handed beside an absent flag is read
   by nothing. The C++ machine holds the argument as a `std::optional<T>` for the call, and fills a field of the
   completion only where the entry answered a value that is present.

   - **A list of a count.** A list is no value an expression reads (ADR 0055), so the `<param>` or the `<sce:arg>`
     names the list variable that holds it, whole (`<param name="acr" expr="wanted"/>`), and anything else, an
     expression or a name of no list variable, is `validation/seam-call`. The variable's type fits the parameter's by
     the relation every copy of a composed value is held to (ADR 0086, section 5.1): the same element, a text's
     bound and the count each at most the parameter's. A variable that may hold more is refused where the call is
     written, so the copy a start site makes cuts nothing and checks nothing at run time. As a value that may be
     absent, the list is no field of the request: the start site copies the variable into the form the seam takes a
     list in and lends the copy.

   | | A list of integers | A list of texts |
   |---|---|---|
   | Rust | `&BoundedList<T, N, Inline>`, made by `BoundedList::widened` | the same of the seam's text type, each text made by `SceString::widened` |
   | C11 | the header's `<seam>_<elem>_list_<N>_t` by its address, filled element by element | the same, each text through the function that fills its buffer |
   | C++, through the entry | `const T *<p>, size_t sce_seam_len_<p>` | the entry takes `const char *const *<p>, size_t sce_seam_len_<p>`; no C++ machine holds such a list |

   The entry fills the struct the checked call takes element by element, no further than the count given or the
   struct's bound. The C++ machine copies the integers into a `std::vector<T>` for the call. It holds no list of
   texts (ADR 0086, section 7.3: the C++ lowering refuses such a variable by name), so a C++ statechart that would
   hand one over is refused on its variable before any call is read, and the entry's form of a list of texts serves
   a caller written in another language.

   What a call still owes is refused on the call. Three values that may be absent are refused in words of their own
   ("of the values that may be absent a call carries a bool and an integer, and a text where an operation answers
   one"): a text given as a parameter, since C11 lifts a text into the struct that holds one in no expression and an
   argument is one; a byte string either way, whose count no writer of a C11 completion holds to its bound; and an
   enumeration either way, which a machine holds in a type of its own and no lane crosses where it may be absent. Two
   lists of a count are refused in words of their own too ("of the lists of a count a call carries one of fixed-width
   integers and one of texts, where an operation takes one"): a list an operation answers, since a completion holds
   a list on no lane yet, and a list of any other element (`bool`, a byte string, an enumeration), which joins with
   the first seam that takes one. A fixed array is refused by the refusal that names what a call carries. An
   operation that takes or answers a value no entry carries has a checked call and no entry.
   The document model of a call that takes or answers a value that may be absent refuses it by name, as it refuses
   every value it holds no domain of.
8. **Refusals.** No code is added. A type a seam does not take is `validation/seam-type-unbounded`, which lists the
   types it does, these two among them; an initial value that is no literal of its field's type is
   `validation/attribute-rule-violated`, and a variant no enumeration declares `validation/invalid-attribute`;
   `x.value` where the clause does not prove `x` present is `expression/optional-read-unproven`, and every other
   misuse of an optional value the type error ADR 0055 gives it; a record field of a type a record does not take is
   `validation/attribute-rule-violated`, as before. The forge AST export gains the literal `null` among a seam field's
   initial values (`apis/forge-ast.v1.schema.json`, `pre-release` in SCE_WIRE_CONTRACTS.md, additive).

**Progress (2026-12-08).** Items 1 to 8 are in the generator. The calls of item 7 are held by
`sce-build/tests/a_statechart_calls_a_seam.rs` (the seam `meter` there for a value that may be absent, `roster`
for a list) and the entries by `a_seam_generates_its_interface_in_rust_and_c11.rs`. The fixture of items 1 to 6
is `sce-build/tests/fixtures/seam/inquiry.scxml`, which writes each
type at every place a seam takes it and a contract of every word that reads them. Each reader's test file under
`sce-build/tests` holds what it makes of the fixture: `a_seam_is_read_as_its_operations_world_and_contracts.rs`,
`a_seam_generates_its_interface_in_rust_and_c11.rs`, `a_seam_harness_is_written_from_the_seam_s_contracts.rs`,
`a_c11_seam_harness_is_written_from_the_seam_s_contracts.rs`,
`a_seam_s_simulated_world_answers_what_its_contract_admits.rs`, `a_seam_has_the_contract_module_tlc_explores.rs` and
`a_pure_seam_s_specification_is_written_from_its_contracts.rs`. No body of a seam that holds either type is proved
yet: the first is the identity seam's (ADR 0212).

## Amended 2026-12-09: a host feature's invocation is the call of the standard seam that states it

The amendment of 2026-12-07 wrote six host features as operations of standard seams, and the amendment of 2026-12-08
gave the document model the calls of those seams. A statechart that invokes the feature itself
(`<invoke type="sce-host-mac">`, docs/SCE_HOST_FEATURES.md) was still refused as an `<invoke>` of another session
("the model runs one session"): the model read an invocation as the call of a seam only where `type="sce:seam"`
named one, and a host-run invocation names none. Item 7 of the amendment of 2026-12-07 already decided what such an
invocation is, a contracted call of the seam; items 1 to 6 decide how the model reads it, by the owner's standing rule
for what no record has decided (the most long-term correct structure, textbook in its academic foundations, cost
ignored); item 7 is what stays refused; item 8 gives the seam `password` the operation the host feature
`sce-host-password-hash` is the call of, which no standard seam stated; and item 9 reads the record a verification's
host reads its payload as (`sce:payload`), which no seam answers. Code cites this section as "the amendment of
2026-12-09".

1. **The reading.** A host-run invocation of a feature the table of item 1 of the amendment of 2026-12-07 lists, or of
   the hash of item 8, is the call of the operation that row names, its contract the host's promise. The invocation's
   `<param>`s are the operation's parameters, by name, as the request's fields are; the model chooses the outcome among
   every record the contract allows, as it chooses a seam call's (the Call step of AppendixD.tla, the amendment in order
   step 8, items 2 and 3). The table is `SEAMS` in `sce-build/src/forge/standard_host.rs`, and a test there holds each
   row to the library's request, result, seam and record.
2. **The answer is the host's result.** The host answers the record the seam answers with `error` in place of
   `outcome` (docs/SCE_HOST_FEATURES.md, section 1), so the model writes the outcome back into it. The variant of the
   feature's success is the completion whose `error` is the empty text; `invalid_argument` is the refusal, which
   raises `error.execution` on the internal queue and completes nothing; every other variant is the failure whose
   `error` is the variant's name. The other fields are the record's. The completion `done.invoke.<id>` carries the
   fields of the invocation's `sce:result`, which are the host result's, or the call is refused.
3. **No clause is checked at the call.** A host has no checked caller (item 5 of the amendment in order step 6 is a
   generated unit's): every precondition is the chart's obligation and every postcondition the guarantee under
   `SeamsKeepContracts`, so no breach (`error.seam.contract`) is an outcome. No `<sce:returns within>` is read
   either: the time a host takes is the engine's deadline's (item 7).
4. **One seam, one state.** The model reads each standard seam a document's invocations call once, under the name
   `host_<seam>` (`host_mac`, `host_credential`), and every invocation of a feature the seam states shares its
   record in `services`: the graph of `hmac` answers two tags of one key and one message alike, whichever invocation
   asked. A document that imports a seam under that name is refused at the invocation.
5. **The premise: a host answers in the start.** The model puts the completion on the external queue at the Call step,
   as it puts a seam call's, and the reference hosts answer these seven features in the start
   (`start_host_invoke`). A host that answers later lets external events come first, which no run of the model has,
   so a verdict holds of a document under a host that answers in the start. The model reads the document as one a host
   serves the feature for: where no host is declared for it, the engine refuses the invocation with
   `error.execution`, which the model does not hold.
6. **An error code is a literal of the document.** The text of each failure is a text the model writes, among the
   literals no id the machine generates begins as (docs/adr/0156, D17).
7. **What stays refused,** by name (`formal/no-translation`):
   - a host-run invocation of a feature no standard seam states (the COSE signing, sealing and opening, a tag's
     verification, the key operations, the clock, the store, the notifications, the fetch and the audit log): "a
     host-run `<invoke>` of `T`, which the model reads as the call of no standard seam: no standard seam states the
     feature";
   - one that names `sce:payload` on a feature whose host is handed the record's bytes in its request (a signing or a
     seal), since the seam is given bytes; no standard seam states such a feature;
   - one that gives `_sce_deadline_ms`, the engine's deadline, which ends a start with `error.invoke.<id>`, an end
     no call of a seam has;
   - one that writes `src`, `srcexpr`, `namelist`, `<content>` or `idlocation`, none a parameter of the operation;
   - an `<invoke>` of a child session or of a peer (a `scxml` or hybrid child, a Mesh request): another session,
     which only a model of a family of sessions holds ("an `<invoke>` of a child session or of a peer: the model runs
     one session", the text that replaces "an `<invoke>`: the model runs one session" of the amendment in order step
     8, item 6);
   - an observer's `<invoke>`, since an observer is read by the properties alone and invokes nothing.
8. **The hash of a password is an operation of the seam `password`.** `sce-host-password-hash` answers a hash the
   operation `verify` of the same seam reads, so the two are one seam's, and the law that joins them is stated over
   the function of the world both apply: `hash` answers the record `sce:std/auth/password_hashed.scxml`, whose
   outcome (`sce:std/auth/password_hash_outcome.scxml`: `hashed`, `invalid_argument`, `busy`, `unavailable`) is
   `hashed` only with a hash that is not empty and of which `matches(password, result.hash)` holds, and with the
   empty text otherwise; it never refuses, since a call carries no password past its bound. With `verify`'s
   postcondition, `result.valid === matches(password, hash)` where it checked, `verify(p, hash(p))` is valid
   wherever both are answered, which is the property of a password hash a statechart rests on (RFC 9106 leaves the
   salt and the cost to the hasher, so no other relation between two hashes of one password holds). The world gives
   a body what it proves the postcondition by: the call `admit`, whether the checker hashes now, and the call
   `make`, a hash under a salt the world draws, a free input as random bytes are (item 4 of the amendment of
   2026-12-07), since two hashes of one password differ; a body asks `matches` of what `make` answered before it
   answers `hashed`. The table `SEAMS` gains the row `sce-host-password-hash`, `sce:std/auth/password.scxml`,
   `hash`, `hashed`. No lane holds a body of the seam (the bodies are the host's, docs/SCE_SEAMS.md section 9), so
   no host changes; the Rust reference host serves the feature as before.
9. **A payload the host verifies is read as the record `sce:payload` names, by a function of its bytes.** `<invoke
   type="sce-host-cose-verify1" sce:payload="R">` completes with the record its host reads the verified bytes as
   (docs/SCE_HOST_FEATURES.md, section 10, "A record signed and sealed by name"), while the seam `cose_verify` answers
   the bytes. The reading is the deterministic CBOR decoding of the record's schema (docs/adr/0101, section 2), a
   function of the bytes alone, and the model holds it as it holds a function of a seam's world: uninterpreted and
   functional (the uninterpreted functions of Burch and Dill, CAV 1994, under Ackermann's functional consistency), the
   graph of its readings so far under `services.host_payload_R`, empty as the session starts, each reading fixed at the
   first reading of its bytes and shared by every invocation that reads that record. A reading is no record or one of
   the records the exploration names for the schema, in a new element `<sce:decoded schema="R">` of one `<sce:value>`
   per record, as every value the environment gives is named (docs/adr/0115, D15). An outcome that verified (`verified`
   with `valid`) reads its bytes: read as a record, the completion carries it present; read as no record, the completion
   is the failure `not_a_record`, its `error` the code, `valid` false, every other field at its zero and the record
   absent. An outcome that did not verify reads nothing, the record absent. Two other readings are rejected. Computing
   the decoding in the model: no model of the codec exists to share (its plan and its readers are the build's and the
   runtimes'), and the bytes the seam's `payload` answers are explored over `ByteValues` up to `MaxBytesLength`, so a
   decoding computed on them would read no record in any run, a model with no verified record in it. A seam operation
   that answers the record: a seam's operation answers one record its document fixes, so each schema would need a seam
   of its own, a second statement of what the host feature states once. A schema the exploration names no record of is
   refused by name ("a host-run `<invoke>` that reads a payload as the record `R`, of which the exploration names no
   record"), as a lift whose values are not named is (docs/adr/0163, D15), and records named for a schema no invocation
   reads a payload as are a problem of the exploration. A statechart that verifies a record keeps its invocation and
   names the records in its exploration. The other COSE operations that carry a record (the signing, the seal and the
   opening) have no standard seam and stay refused by item 7.

**Progress (2026-12-09).** Items 1 to 9 are in the generator and the library: `Writer::whole_document` and
`sce-build/src/formal/document_model/seam_calls.rs` (`host_seam`, `host_seams`, `host_completion`, `payload_reading`),
the seam read as an import of it is (`read_standard` in `sce-build/src/forge/seam_call.rs`), the type of an operation's
result in the seam's own scope and the domain of a field of it (`CallReader::result_type`, `CallReader::result_field`),
and `<sce:decoded>` in the parser of an exploration (`ExplorationModel::decoded`, `Given::decoded`). The tests are
`a_host_feature_a_standard_seam_states_is_the_call_of_the_seam` (a draw of 16 bytes and a tag),
`two_host_features_of_one_standard_seam_call_it_alike` (a credential issued and revoked),
`a_password_hashed_and_checked_reads_one_graph_of_matches` and
`a_host_feature_no_standard_seam_reads_is_refused_by_name`,
`a_payload_a_host_verifies_is_read_as_a_record_by_a_function_of_its_bytes` and
`records_named_for_a_schema_no_payload_reads_as_are_a_problem`, in `sce-build/src/formal/document_model.rs`,
`an_exploration_names_the_values_the_environment_gives` in `sce-build/src/formal/properties.rs`, and
`the_password_seam_hashes_a_password_and_checks_it` in `sce-build/tests/a_host_feature_is_a_standard_seam.rs`.

## Amended 2026-12-31: a judgement of seams is split in parts

**Context.** The judge proves the bodies of a manifest one after another. This repository's fourteen took 9942 s
and 12741 s in two runs of their lane (hosted, 2026-12-28), and with the builds and the two parts of the gate after them
the job took 179 and 236 minutes of the 240 it is given. A longer limit
is no answer: a red is read hours late, and the next body meets the limit again. ADR 0120, D3 has the structure, a gate
split in parts that are disjoint and together the whole, and the judges of models and of traces have it already
(`super::shards`).

1. **`formal seams --shard k/N` judges the k-th of N parts of the implementations.** The parts are planned by the rule
   the other judges use, Graham's: the units largest first, each to the part of the least load. The declaration of the
   whole manifest and its premises are judged in every part, since they take seconds and a part that skipped them could
   pass over a manifest that does not hold; a tool is asked for only where a body of the part needs it. A run of a part
   ends by naming the part, so no line of it reads as a verdict of the whole.
2. **The unit is one implementation, its proof and its mutants together.** A mutant shows that the proof beside it can
   fail, and its harness is built over the same copy of the tree. Splitting the two would shorten the longest part of
   this repository's lane by the mutants of one body, 574 s of 3273, and leave its proof, 2697 s, as the floor.
3. **What a unit weighs is written in the manifest, `weight` of its entry.** No count of the manifest foretells a
   proof's time: one mutant accompanies a proof of 4 s and another of 2495. So the weight is a figure measured, as a run
   of a model weighs the states its configuration records. Absent, a unit weighs one and one for each mutant, as its
   line of `--list-units` said before. The list says the weight the plan reads.
4. **A weight is no input of a verdict.** The key of a body's unit and the manifest `--alone` writes leave it out, and
   the key of a kept proof never held an entry. So a figure measured anew proves nothing again; it moves the key of the
   declaration's unit, whose judgement reads the whole manifest and takes seconds. A manifest that weighs some bodies
   and not others is judged, since a plan that is not even is slow and never wrong.

**Rejected.** A limit raised, as the context says. A part for each body: fourteen jobs, eight of which build the
generator to prove for a minute or less. Times read from a run's report: a plan must be the same on every machine of one
run, so it is of the commit. A second job for the two parts of the gate that judge no body of the manifest: they fit
beside the lighter bodies, under the longest part.
