# ADR 0205 — An algorithm or a statechart calls the decode and the encode of a codec it imports, and a failure of either is its caller's

- Status: Accepted (2026-12-08), under the owner's standing rule: the most long-term correct, textbook structure,
  cost ignored, decided and not asked. "Landing order" (D7) lists the steps; step 1 lands with this record.
- Requested by: a downstream consumer's census of what its protocol cannot state, gap U4: eleven rows wait on it,
  among them a handshake action whose body encodes a frame, the encode of an extension chain, and the envelopes of
  authentication and of a session over several links.
- Amends: SCE_FORGE.md section 4.12 ("A call of a codec"); docs/SCE_ACCEPTED_SUBSET.md section 2.15 ("A call of a
  codec"); SCE_ERROR_CONTRACT.md section 5 (one code, `algorithm/codec-call-without-may-fail`).
- Related: ADR 0048 (a statechart calls the kinds that are functions as it calls an algorithm), ADR 0065 (a codec
  says whether its encode can refuse), ADR 0099 (a failure is not a value; the two failure families), ADR 0102
  section 1.1 (a codec's value read as a record) and section 2.3 (octets a decode leaves unread are a codec failure),
  ADR 0108 D6 (a failure ends a statement with its state as it was), ADR 0184 (a byte string written into storage
  its caller holds).

## Context

A codec is called today from three places, none of them a body: the host calls its generated unit, a link row reads
and writes the wire by it (ADR 0102), and a procedure holds it as an instance and calls the methods of that instance.
An algorithm imports algorithms, records, unions and enums, and a `sce-static` statechart calls the kinds that are
functions of their inputs (ADR 0048); a codec is neither. A body that has to build a frame restates the codec in
`<sce:append>` statements, field by field: a second encoder of the same wire, which drifts from the first the day
the codec changes, and which no totality analysis (ADR 0065) reads.

What a call of a codec has to keep is already decided elsewhere:

- a failure is not a value (ADR 0099): an algorithm that can fail declares `<sce:return may-fail="true">`, and its
  failure reaches its caller as the algorithm's own, through the one channel each backend has (a `Result` and `?`
  on Rust, a typed throw on Swift, a checked status on C11, C++ and Go, an exception on Kotlin and Python and on the
  Interpreter);
- in a statechart a failed call raises `error.execution` and ends the block of executable content it stands in, and
  a condition whose call fails is false: what a failed call of an algorithm does today;
- a codec's encode states whether it can refuse (`sce:encode-may-fail`, ADR 0065), and its decode can always fail,
  since the bytes are its caller's;
- the generator prints one value type for each codec on each backend, the type its decode answers and its encode
  takes; a link row holds a value in it, and a positional codec's fields read as a record (ADR 0102, section 1.1).

## Decision

**D1. Import and value.** An algorithm, or a statechart under `datamodel="sce-static"`, imports a codec as it imports
any document: `<sce:import kind="codec" src="frame.scxml" as="Frame"/>`. The value of the codec is `record:Frame`,
the codec's fields read as a record (ADR 0102, section 1.1), held on every backend in the type the codec's own unit
declares. No second type of it is printed. The type is read in the algorithm's scope wherever a type is written, a
parameter's and a local's alike, whether or not the body calls the codec; a backend that does not hold the value in
an algorithm yet refuses the algorithm by name where it renders the record (`generate/unsupported-feature`).

**D2. Two calls.** `Frame.decode(b)` takes a byte string the caller holds and answers a `record:Frame`; it reads
the whole of `b`, and octets it leaves unread are a failure of the codec (ADR 0102, section 2.3).
`Frame.encode(v)` takes a `record:Frame` and answers its bytes, at most the codec's most encoded bytes. Each takes
one argument (`algorithm/call-arg-count-mismatch`). A codec answers no third call: `Frame.size(b)` is refused as
`expression/unsupported-construct`, naming the two it answers.

**D3. Failures.** A decode can always fail. An encode can fail exactly where its codec declares
`sce:encode-may-fail`. A call that can fail stands only in an algorithm that declares
`<sce:return may-fail="true">`; in one that does not, it is refused at the call as
`algorithm/codec-call-without-may-fail` (`validation`, no `fix`: declaring `may-fail` and taking the call out
are both right). The failure is the algorithm's failure `codec`, beside `overflow`, `capacity-exceeded` and the
other names of the contract (SCE_FORGE.md section 3.4.1); it carries the codec's own failure (`need-more-bytes`,
`invalid-utf8` and the rest of ADR 0099's vocabulary), and the call that raised it is named by its path,
`<alias>.decode` or `<alias>.encode`, as a link row's refusal is named. A statechart declares no `may-fail`: a call
that fails raises `error.execution` and ends the block of executable content it stands in, as a failed call of an
algorithm does.

**D4. Where a call stands.** A decode's value and an encode's bytes are received whole, where a record or a byte
string is received whole today:

- in an algorithm, a decode is the whole `init` of a record local of its own codec's record,
  `<sce:var name="f" type="record:Frame" init="Frame.decode(b)"/>`, and an encode the whole value appended to a byte
  buffer, `<sce:append target="out" expr="Frame.encode(f)"/>`, which may be the buffer the algorithm returns (its
  byte-string return, ADR 0184). The append is judged as every append of a byte string is: a bound the buffer is
  proved to hold, or a failure `capacity-exceeded` the algorithm declares;
- in a statechart, a decode is the whole `expr` of an `<assign>` to a variable of `record:Frame`, and an encode the
  whole `expr` of an `<assign>` to a `bytes[N]` variable whose `N` is at least the codec's most encoded bytes.

A call anywhere else (a condition that reads a field of a decode, a `len` of an encode, a statement `<sce:call>`
whose answer is dropped, a decode into a record of another codec, an encode appended to a list) is refused as
`expression/unsupported-construct`, naming the place it may stand.

**D5. No second result type.** There is no `ok(…)`, no optional answer and no status value: a call that fails
fails the body it stands in (D3), and a caller that branches on the failure is the statechart that called the
algorithm, by its `error.execution` transition. An algorithm has no `try`.

**D6. One judgment.** `sce-build/src/forge/codec_call.rs` judges a call (D2 to D4) where the document is read, once,
before any backend renders the body, on every route: each lane's (`compile_forge_from_parsed`, then
`judge_algorithm_body`) and the Interpreter's (`static_js_algorithm::judge`). A lane lowers the call only when
`codegen_matrix::CODEC_CALL_BACKENDS` lists it; every other lane, and the Interpreter, refuses an algorithm that
makes one by name (`generate/unsupported-feature`), at the first call, after the judgment and before the judges
that type the body. A statechart's call is refused by name where its expression is judged
(`static_datamodel::Judge`) until its lowering lands (D7, step 4). No route skips a call silently.

**D7. Landing order.**

1. The type `record:<alias>` of a codec an algorithm imports, read in the algorithm's scope (D1), which the judgment
   presupposes: a call stands as the `init` of a local of that type, and an encode takes a parameter or a local of
   it. The judgment of D2 to D4, the code of D3, and the refusal by name on every route (this record): of a call at
   the first call, and of the record where a backend renders it. `CODEC_CALL_BACKENDS` is empty, and no backend
   holds the record.
2. Rust algorithms: the runtime's `AlgorithmError::Codec`, carrying the `CodecError` (both are `Copy`, so the
   algorithm's failure stays one); a sink that writes into the algorithm's byte buffer, its bound the buffer's; a
   decode of the whole byte string, octets left unread a failure of the codec; the record held in the codec's own
   type and lent by reference, since it is not `Copy`; the body's judges (the record's fields typed from the
   codec's) taught the call. Rust joins `CODEC_CALL_BACKENDS` in that change and in no other.
3. C11, then C++, Go, Kotlin, Python and Swift, each in the change that gives it the lowering of step 2 in its
   failure family (ADR 0099), and the Interpreter.
4. Statecharts: the typing of D4's two places in the statechart's scope, `error.execution` on a failure, and a
   list of the lanes that lower it, beside `reject_static_datamodel_in_unsupported_lang`; the refusal of step 1
   moves from the judge to that list.

## Consequences

- A body that builds a frame names the codec that writes it, and the frame cannot drift from the codec: the
  encoder is the codec's.
- The census rows of gap U4 are writable as documents and judged today, and generate once step 2 lands; until
  then each route says by name that it does not lower the call, at the call.
- One code is added, `algorithm/codec-call-without-may-fail`; a `match` over `DiagnosticCode` names
  `AlgorithmCodecCallWithoutMayFail`.
- A procedure's codec, held as an instance and called by the methods of the instance, is unchanged: it holds state,
  and this record is about the value a body holds.

## Alternatives considered

- **A call anywhere an expression stands.** A decode read in a condition, or an encode measured by `len`, would
  hold a record or a byte string where no place receives it whole: a temporary of a type no backend's expression
  lowering holds, of a size no bound names. Rejected for D4's two places, which are where a body receives a record
  and a byte string whole today.
- **A result value (`Frame.tryDecode(b)` answering an optional record).** A second result type, beside the failure
  channel every backend already has, and a way to read a failure as a value that ADR 0099 refused. Rejected.
- **An encode that answers a fresh byte string of its own.** It would allocate on the backends that grow their byte
  strings and need a bound nobody states on the others. The byte buffer the body declares already has a bound and a
  failure for an append past it; the encode writes there.
- **Every encode may fail.** It would make a total codec's encode (ADR 0065) demand `may-fail` of every caller, and
  hide a codec's statement of its totality from the one place that reads it.
