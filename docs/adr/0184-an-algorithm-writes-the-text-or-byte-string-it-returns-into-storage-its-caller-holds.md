# ADR 0184 — An algorithm writes the text or byte string it returns into storage its caller holds

- Status: Accepted (2026-12-03), under the owner's standing order to decide: the most long-term correct, textbook
  structure, cost ignored, decided rather than asked. The first step, the refusal by name on every lane, is built
  (`a9b19d1b7eb`). Amended 2026-12-26 (after D3: the bound of a returned text is held at the return on every lane).
- Date: 2026-12-03
- Extends:
  - ADR 0082 (an algorithm writes its list into storage its caller holds), whose destination this carries from a list
    and a byte string built in a buffer to every text and byte string an algorithm returns;
  - ADR 0086, sections 7.4, 8.6 (c) and 16.3 (the bounded text and byte string types, the bound a call's text
    answers, and the storage a type names).
- Amends:
  - SCE_FORGE.md §4.12: the byte-buffer-build table, whose Rust row covers a byte string alone, and the rule that a
    text local takes an `init` (D3 adds text-buffer-build beside byte-buffer-build).
  - docs/SCE_ACCEPTED_SUBSET.md §2.15, "State an algorithm takes and gives back", which refuses "a byte string
    parameter, ... or a text or a byte string the algorithm returns", and "A list an algorithm returns", which a text
    and a byte string returned now stand beside.
- Scope:
  - `sce-build/src/forge/generator.rs`: `render_algorithm` (the destination of a text return on Rust),
    `ReturnChannel::value`, the import signatures an algorithm body calls through;
  - `sce-build/src/forge/type_ctx.rs`, `static_imports.rs`, `static_datamodel.rs`: the statechart's signature of
    such a call, its lending of a byte string, and the judge of where a returned text stands;
  - `sce-build/src/forge/static_lowering.rs` and `expr.rs`: each lane's lowering of the call and its adapter;
  - `sce-build/src/forge/parser.rs`, `int_ranges.rs` and the per-lane append lowering: text-buffer-build (D3);
  - `backends/rust/portable-bytes`: what a text destination is written through;
  - `sce-build/src/forge/codegen_matrix.rs`: `ALGORITHM_TEXT_CALL_BACKENDS`, the lanes that lower the call.
- Related:
  - ADR 0053 (a bare-metal Rust crate asks for no feature);
  - ADR 0078 (a consumer follows SCE one landing at a time, and each API change says how);
  - ADR 0108, D5 (a map an algorithm returns is built in a destination its caller holds, the same shape);
  - ADR 0133 (a check the build proves is not generated);
  - the claim of a standard SHA-256 (`sce:std/hash/sha256`), whose byte parameter is D2 and whose "a text appended to
    a byte buffer is its UTF-8" is the mirror of D3.

## Context

A license key is random bytes written as base32 in groups with separators. The rule of that text is a decision, so it
belongs in a document: an algorithm a statechart calls with the bytes a host drew, taking back a `string[N]`. A
survey of the tree on 2026-12-03 found the following.

- **Two call paths.** A statechart calls an imported algorithm whose slots are all scalars by the plain path: its
  signature is typed as a function's, and the call is written as one. An algorithm with a record, a list, a map, a
  union or an enum slot is called through an adapter each lane writes for the call. A text and a byte string are
  scalars to both (`AlgorithmValueType::scalar`).
- **The adapter path refused both.** Every lane's adapter answered nothing for a byte string parameter and for a text
  or a byte string returned, and the call was refused naming the slot ("the text it returns crosses no Rust adapter
  yet").
- **The plain path was typed, and no test ran it.** The checker accepted `<assign location="key"
  expr="KeyOf(raw)"/>` with the return's bound. What each lane made of it had never been built:
  - a Rust machine handed a `bytes[N]` return no destination, where the algorithm writes into one
    (`&mut SceBytes<N, SceStorage>`, docs/adr/0082), and handed its `SceBytes` to a `&[u8]` parameter: it did not
    compile, although `check` passed it;
  - a Rust algorithm returns a text as a `String`, a heap value, built by `format!` or a literal's `to_string`.
    SCE_FORGE.md §4.12 says an algorithm allocates nothing on the no-alloc profile; a text return could not be
    built there at all, and a machine that holds every text as `SceString<N, S>` copied it into one;
  - the heap lanes returned a value, and nothing held it to the bound the return declares.
- **An algorithm cannot build a text.** A text local takes an `init` and is assigned whole; `+` concatenates on six
  lanes and C11 refuses it. The standard library's one text-building algorithm returns its ASCII text as `bytes[46]`
  (`stdlib/merge/hlc_text.scxml`) for that reason.

Since `a9b19d1b7eb` every lane and the Interpreter refuse such a call by name
(`static_lowering::text_call_unlowered`), where the lane's lowering of the document begins:
"`F(…)`: an imported algorithm that returns a text has no rust lowering of the call yet".

## What the textbooks say

A function that returns a value of a size its type bounds, on a machine with no allocator, writes it into storage its
caller provides: the out-parameter of C, the return slot of the C++ and Rust ABIs for an aggregate, and the
caller-provided buffer of the POSIX text routines, which answer whether the text fit rather than cut it (`strftime`
answers 0, `inet_ntop` fails with `ENOSPC`). ADR 0082 chose this for lists and byte strings; a text is a byte string
whose bytes are UTF-8, and nothing about its storage differs. A text built forward in a bounded buffer is the same
routine seen from inside. Well-formed UTF-8 is a property of each append (The Unicode Standard, chapter 3, D76 and
D92: only a scalar value is encoded, never U+D800..U+DFFF and never past U+10FFFF), so a buffer that only ever takes
whole texts and encoded scalar values holds UTF-8 with no check of the whole.

## Decision

### D1. A text or a byte string an algorithm returns is written into the variable it is assigned to

- **Where it stands.** `<assign location="key" expr="KeyOf(raw)"/>`, with `key` a `string[N]` and the algorithm
  returning `string[M]` (or `bytes[N]` and `bytes[M]`), takes the call whole. The call is the whole of the
  expression and stands nowhere else: not as an operand, an argument, a condition or a `<send>`'s value, the rule a
  returned list keeps (docs/SCE_ACCEPTED_SUBSET.md §2.15). Each other place is `expression/unsupported-construct`.
- **Its bound is the type's.** `M > N` is refused where the document is built (`expression/unsupported-construct`,
  naming both), because a machine holds the same text wherever it runs. The type of the return is the variable's
  kind: a text into a text variable, a byte string into a byte string variable.
- **Its failure.** A call that fails is a failed statement like any other: the variable is left as it was, the rest
  of the block does not run, and `error.execution` says so. The algorithm need not declare `may-fail` for a statechart
  to take what it returns, unlike a list: the bound `M` is the return's type, and every lane holds it where the
  value is written (Rust's destination refuses past `M` and its signature answers that failure whether or not the
  algorithm declares `may-fail`, as a byte string's always has), so the failure is declared by the type. An
  algorithm that declares `may-fail` is taken too, its other failures received the same way.
- **Rust.** An algorithm that returns a text writes it into the caller's `&mut SceString<M, SceStorage>`, the last
  parameter, its storage a type parameter the call infers from the destination, and answers `Result<(),
  CapacityExceeded>`, or `Result<(), AlgorithmError>` when it declares `may-fail`: the shape a byte string return has
  had since ADR 0082. A `<sce:return expr="..."/>` of a text writes the text into the destination, refused past `M`,
  and returns. A statechart's call hands a destination of the return's bound in the machine's storage, and the
  variable takes it whole once the call has written it: a text by the store a text the build proves fits takes
  (`SceString::within::<M>`, ADR 0133, `M <= N` judged again when the machine compiles), a byte string by the
  checked copy every byte string store takes (`SceBytes::from_slice`). A byte string parameter is lent by `&`. The variable is not lent as the destination: a call that fails part way would leave it half written,
  which ADR 0082's lists do not either.
- **An algorithm's body** that calls an algorithm returning a text or a byte string hands no destination yet on Rust
  (a byte string's call did not compile before, for the same reason), and is refused by name there until a later step
  gives a body the destination a statechart has. ADR 0210 is that step: a body hands the callee the room a buffer
  it declares has left, where the call is appended whole, and the refusal is withdrawn for an algorithm's body. A
  document that is no algorithm declares no buffer and is still refused.
- **The other lanes.** C11 writes a text into a destination its caller holds, of the shape its byte string's has
  (a buffer of `M` bytes and its length, behind a pointer), answering `bool`. The heap lanes return the value and the
  machine holds it to `M` where it takes it, with the capacity failure every lane raises for a list past its bound.
  The Interpreter writes the call into the document's `<assign>` and holds it to the bound through its library. Each
  lane joins `ALGORITHM_TEXT_CALL_BACKENDS` in the change that gives it those spellings; until then it refuses the
  call by the refusal of `a9b19d1b7eb`. (Amended 2026-12-26, below D3: the algorithm holds the text to `M` where it
  returns it, on these lanes as on Rust.)

### D2. A byte string parameter is lent as a view

A statechart hands an algorithm's `bytes` parameter the byte string a variable holds as the view the parameter takes
(`&[u8]` in Rust), on both call paths, as it has lent a text (`&str`) since 2026-11-23. The algorithm reads it by
`len`, an index and `<sce:foreach>` and does not write it; a parameter states no bound, so any variable's byte
string is lent. The lanes that lend a text by value or by reference lend a byte string the same way.

### D3. An algorithm builds a text forward in a bounded buffer: text-buffer-build

- **The buffer.** `<sce:var name="out" type="string[39]"/>` with no `init` is a text buffer, empty, filled only by
  `<sce:append>`, as a `bytes[N]` local with no `init` is a byte buffer. It is the algorithm's output: the return is
  a `string[M]` of the same bound and every `<sce:return>` names it, the rules of byte-buffer-build (one output, no
  second buffer of its kind, no `init`, no index write).
- **The append.** `<sce:append target="out" expr="..."/>` takes a value by its static type: a text appends its bytes
  whole; an unsigned integer of at most 32 bits, or an integer literal, appends the code point it names, encoded as
  UTF-8 (one to four bytes). Any other type is `algorithm/append-type-mismatch`, whose expected list names the four
  it takes. The buffer holds UTF-8 because each append is a whole text or an encoded scalar value, and an
  `<sce:assign>` to it, or to an element of it, is refused (`validation/incompatible-attributes`).
- **The scalar value.** A code point that is no Unicode scalar value, a surrogate or past U+10FFFF, fails the
  statement with `out-of-range` in a `may-fail` body, which checks every code point it appends. A body that does
  not declare `may-fail` appends only what the build proves a scalar value (a literal, `65 + d` with `d` proved in
  `0..25`, ADR 0133); one it cannot prove is refused as an undeclared failure
  (`algorithm/undeclared-integer-failure`, "append a code point that is no Unicode scalar value"), as an
  unproved index or shift is. On Rust the proved append is `char::from_u32(..).unwrap_or(char::REPLACEMENT_CHARACTER)`,
  whose fallback the proof leaves unreached, and the checked one is `.ok_or(AlgorithmError::OutOfRange)?`.
- **Its bound.** An append past `M` bytes is the buffer's capacity failure (`CapacityExceeded` on Rust, `false` on
  C11, a growth the take holds to `M` on the heap lanes), as a byte buffer's is; a character is appended whole or not
  at all (`SceString::try_push_char`). On Rust the buffer is D1's destination itself, `clear()` when the body
  begins, so the text is built where the caller holds it, and the return writes nothing more.
- **Where it lowers.** On every lane and in the Interpreter: `ALGORITHM_TEXT_BUFFER_BACKENDS` lists all seven lanes,
  and none refuses a text buffer.
  - Rust and C11 build the text in the caller's destination and hold each append to `M`, a character whole or not
    at all. Rust's is D1's `SceString`; C11's is the `<symbol>_text_t` (`{ char text[M + 1]; size_t len; }`) it takes
    behind a pointer of the buffer's name, terminated after every append, the function answering `bool` as a byte
    string's destination does and a `may-fail` body recording its failure in the caller's.
  - C++ (`std::string`), Go (`[]byte`), Kotlin (`SceByteBuf`), Python (`bytearray`) and Swift (`[UInt8]`) build it
    in a buffer of the body's own, the one each builds a byte string in, which grows past `M` as that one does. The
    bound is held where the returned text is taken, so on these lanes a text past it is the capacity failure of the
    return's type, not of the append. *Amended 2026-12-26 by ADR 0086 section 16.12: C++ builds a byte string and a
    text in a buffer that holds the bound's room in itself and whose append past it fails, whole or not at all, and an
    algorithm that returns a text answers it in a result whether or not it declares `may-fail`, as D1's does.*
  - The Interpreter holds the buffer as the string it builds and holds each append to `M` UTF-8 bytes, whole or not
    at all (`SceStatic.appendText`).
  - Each lane's runtime encodes a code point in one helper and checks it in another. A `may-fail` body's append fails
    `out-of-range` for a code point that is no Unicode scalar value, with nothing appended. Any other body appends
    U+FFFD for one, which the proof of its range says it never meets, as Rust's `REPLACEMENT_CHARACTER` does.
  - Every lane replays the conformance cases of `algorithm_text_buffer` (`tests/forge/resources`) and of the two
    standard documents of ADR 0186. A capacity failure of the append is held by the compiled Rust and C11 probes
    alone, as the other lanes grow past the bound.
  - (Amended 2026-12-26, below: no lane grows a buffer past `M`, and the runtimes whose buffer could encode and check
    a code point in one helper.)
- **Reading it back.** `len(out)` reads the bytes appended so far; the buffer is no text value and is compared,
  passed and indexed nowhere, as a byte buffer is not.
- **The mirror.** A text appended to a byte buffer appends its UTF-8 bytes: the rule of the standard SHA-256's record,
  which builds a digest's input from a text, and the same encoding this decision appends.

### Amendment of 2026-12-26: the bound of a returned text is held at the return, on every lane

D1 has an algorithm answer the capacity failure of its return's type whether or not it declares `may-fail`, and held it
so on Rust. C++ came to it with ADR 0086, section 16.12. C11 held a text built in a text buffer and handed any other
back as the pointer it had. Go, Kotlin, Python, Swift and the Interpreter handed back a text of any length: "the
machine holds it to `M` where it takes it" named a reader none of them has, since each refuses a statechart's call, so
what a host took nobody held. A bound a caller trusts and a lane does not hold is a defect. So:

- **Where.** At the return, in the algorithm, on every lane and in the Interpreter. What a caller is handed lies within
  `M`, and no caller, a host or a document, checks it again.
- **What a longer text answers.** `capacity-exceeded`, through the channel a `may-fail` algorithm has on the lane,
  whether or not the algorithm declares it: `Result<(), CapacityExceeded>` on Rust, `bool` on C11, an `AlgorithmResult`
  on C++ and Kotlin, `(string, error)` on Go, the raised `AlgorithmFailure` on Python, `throws(AlgorithmError)` on
  Swift. The declaration is the return's type, so its signature says so even where the body's text is a literal that
  fits. An algorithm that returns a byte string or a list is not changed: where it declares no `may-fail` every append
  is proven within the bound (SCE_FORGE.md §4.12), so nothing is left to answer.
- **A text built in a buffer** is held by each append, whole or not at all, on every lane, and its return checks nothing
  more. The runtimes of Go, Kotlin, Python and Swift, whose buffers could grow, are handed `M` with the append. A
  `may-fail` algorithm's appends to a byte string are held there the same way, where they grew it before: a full
  buffer has one name and one place on every lane.
- **One helper for a code point.** Each of these four runtimes encodes and checks a code point in one function, in any
  body. One that declares no `may-fail` proved its code point a scalar value, so there the check costs a comparison
  and never fails, and the U+FFFD a second helper appended is gone. Rust keeps its fallback, having no conversion that
  takes the proof.
- **Who cannot call one.** A transform, a condition or a validator has no failure to hand on, so its call of an
  algorithm that returns a text is refused by that return, naming the lane, on every lane, as on Rust and C++
  (`expression/unsupported-construct`).
- **How it is held to.** `algorithm_text_whole` and `algorithm_text_joined` (`tests/forge/resources`), each at the
  longest text, at one byte more and with a character that lies across the bound, neither of them `may-fail`: every
  lane's conformance harness and the Interpreter answer the same text or the same failure.
- **What stays open.** A host that hands an algorithm more than a parameter's bound (ADR 0192, D3) is reported by no
  lane. docs/SCE_ACCEPTED_SUBSET.md says so where it defines the bound, and holding it is a step of its own.
- **What it moves.** Read on 2026-12-26: four of the 258 algorithm documents the tree tracks return a text (the three
  encodings of `sce:std/text` and the fixture of D3), and no tracked document that is no algorithm calls one.

### D4. Every bound is the type's

The return's `M` is its `string[M]` or `bytes[M]`, the variable's `N` its own, a buffer's its `<sce:var>`'s, and a
bound a deployment chooses is read by name (ADR 0050). No attribute beside the type states one.

## Considered and rejected

- **A text returned by value and held to the variable's bound.** It is what the heap lanes do, and it is what Rust
  did: a `String` the algorithm allocates and the machine copies. On the no-alloc profile there is no `String`, so it
  makes a text return a heap-only feature of the one lane whose point is the bare-metal tier, for the reason ADR 0082
  rejected a list returned by value.
- **The variable lent as the destination.** One copy less, and a call that fails part way leaves the variable half
  written; a statechart's failed statement leaves its data as it was.
- **A host feature that formats a key.** It puts a decision in host code, which ADR 0156 keeps in documents.
- **The `hlc_text` form**, a text returned as `bytes[N]`: the statechart holds no text, and reading it as one is a
  fallible conversion at a boundary that has no failure channel.
- **`may-fail` required to take a text**, as a list's is. The list rule asks for it because a list's capacity
  failure on Rust and C11 is not in the signature of an algorithm that declares none; a text's and a byte string's
  are, by the return's type (D1).

## Consequences

- A Rust algorithm that returns a text changes its signature: it takes `&mut SceString<M, SceStorage>` last and
  answers `Result<(), _>`. A host that called one writes `let mut out = SceString::<M, Inline>::new(); f(args, &mut
  out)?;` where it wrote `let out = f(args);`. docs/SCE_CODEC_CONSUMER_MIGRATION.md says so in the commit that
  makes the change.
- A Rust algorithm that returns a text compiles on the no-alloc profile when its body builds the text in a buffer or
  returns a literal; one whose body concatenates with `+` still uses `format!`, which needs `alloc`, until the
  concatenation into a text place is lowered as appends (D3, a later step).
- `unhanded_slot` loses its text and byte string arms: what a lane does not lower is refused before an adapter is
  asked.

## Order of work

Each a commit with its test.

1. The refusal by name on every lane and the Interpreter, and the probe of each lane
   (`sce-build/tests/a_statechart_takes_a_text_an_algorithm_returns.rs`). Built: `a9b19d1b7eb`.
2. This record.
3. D1 on Rust, the algorithm's side: a text return written into the caller's destination, `SceString`'s `clear`
   and `assign_str`, an algorithm body's call of such an algorithm refused by name on Rust.
4. D1 and D2 on Rust, the statechart's side, both paths: the destination of the call, the byte string lent, the
   judge of where a returned text stands and of its bound; Rust joins `ALGORITHM_TEXT_CALL_BACKENDS`.
5. D3 on Rust: the text buffer in the parser and the judge, the append of a text and of a scalar value, the scalar
   value check and its proof; every other lane refuses a text buffer by name. The mirror (a text appended to a
   byte buffer) is a step of its own, taken with the record that needs it.
6. D1 to D3 on C11, then C++, Kotlin, Go, Python, Swift and the Interpreter, one lane a commit, each joining the
   matrix, with a scenario every lane that joins replays. D3 is built on every lane and in the Interpreter, one
   commit each, with the conformance fixture `algorithm_text_buffer` every lane replays.
7. Documents: SCE_FORGE.md §4.12 and docs/SCE_ACCEPTED_SUBSET.md §2.15, in the commit of each step they describe.
