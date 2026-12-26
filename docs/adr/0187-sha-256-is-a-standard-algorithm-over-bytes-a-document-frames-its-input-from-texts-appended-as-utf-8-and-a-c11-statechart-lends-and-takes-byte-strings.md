# ADR 0187 — SHA-256 is a standard algorithm over bytes; a document frames its input from texts appended as UTF-8; a C11 statechart lends and takes byte strings

- Status: Accepted (2026-12-03), under the owner's standing order to decide: the most long-term correct, textbook
  structure, decided rather than asked.
- Date: 2026-12-03
- Extends:
  - ADR 0184 (an algorithm writes the text or byte string it returns into storage its caller holds): D1 here is the
    mirror its D3 names, and D3 here is its step 6 for a byte string on C11;
  - ADR 0109 D6, which keeps an unkeyed, pure function of bytes in the standard library and not in a host feature.
- Amends:
  - SCE_FORGE.md §4.12, byte-buffer-build: a byte buffer takes a `string` beside `uint8` and `bytes`;
  - docs/SCE_ACCEPTED_SUBSET.md §2.15, "A text or a byte string an algorithm returns": C11 lowers a byte string's
    call on the plain path.
- Scope:
  - `sce-build/src/forge/generator.rs` and `static_js_algorithm.rs`, the per-lane append lowering, and the
    Interpreter's library (`static_js/sce_static.js`, `utf8Bytes`): D1;
  - `tests/forge/resources/algorithm_fingerprint_input.scxml` and `event_schema_device_facts.scxml` with their
    cases: D2;
  - `sce-build/src/forge/static_lowering.rs`, `expr.rs` and `codegen_matrix.rs`
    (`ALGORITHM_BYTES_CALL_BACKENDS`): D3;
  - `stdlib/hash/sha256.scxml` and its cases (`fixtures.json`, `gen_cases.py`, `numerical_reference.json`): D4;
  - `sce-build/src/forge/int_ranges.rs`: D5.
- Related: ADR 0082 (a list returned is written into storage its caller holds), ADR 0133 (a check the build proves
  is not generated), ADR 0186 (base64url and hex text of a byte string, the text a digest is printed as).

## Context

A server and a client both compute a device fingerprint (the SHA-256 of the facts a device reports) and an
artifact checksum (the SHA-256 of the bytes of a file), and must agree on every byte of both. The server is a
Rust machine; the client's core is C11. Read from the tree on 2026-12-03:

- **No digest of bytes in the standard library.** `sce:std/hash/murmur3_32` is the one hash, and it is no
  cryptographic hash. A host feature would put a fixed function of bytes outside the documents both sides
  generate from, which ADR 0109 D6 keeps inside.
- **An algorithm can write SHA-256.** `<sce:while>`, shifts, masks, an index into a `bytes` parameter, a list
  buffer and a build-time array (`<sce:const ... sce:compute-at="build">`, filled by `<sce:fold>`) are all
  there; murmur3_32 shows 32-bit arithmetic written in masked `uint64`, where the integer contract (SCE_FORGE.md
  §3.4.1) is met by proof.
- **A text could not be appended to a byte buffer.** A fingerprint's input holds texts (a host name, an OS
  name), and `<sce:append>` to a `bytes[N]` buffer took a byte or a byte string only.
- **The range analysis could not prove the schedule.** FIPS 180-4 section 6.2.2 reads the schedule back
  (`W[t-2]`, `W[t-7]`, `W[t-15]`, `W[t-16]`) while it appends `W[t]`; the analysis related an index to a
  list's length through a guard, `len(c)`, `0` and `y + 1`, and through no difference, and kept no relation
  across an append.
- **A C11 statechart refused a byte string call.** Since ADR 0184 step 4 only Rust lowers a call that returns a
  byte string or lends one; the C11 client could not call the digest.

## What the textbooks say

- FIPS 180-4 defines SHA-256: the padding of section 5.1.1 (a 1 bit, zeros, the length in bits as a 64-bit
  big-endian number, to a multiple of 512 bits), the parsing of 5.2.1, the initial value of 5.3.3, the constants of
  4.2.2 (the first 32 bits of the fractional parts of the cube roots of the first 64 primes; the initial value is the
  same of the square roots of the first 8), and the computation of 6.2.2 over 32-bit words, all additions modulo
  2^32.
- An encoding of several fields into one string that a hash is taken of is injective only when it is
  self-delimiting: each variable-length field carries its length (as TLV, ASN.1 DER, and the length-prefixed
  fields of TLS 1.3 section 3.4 do), so no two tuples meet in one string. Which fields, in which order, under which
  tag, is the protocol's choice; the hash takes bytes.
- The Unicode Standard, chapter 3, D92: a text's UTF-8 is its bytes; a byte count is its length.

## Decision

### D1. A text appended to a byte buffer appends its UTF-8 bytes

`<sce:append target="out" expr="label"/>` with `out` a `bytes[N]` buffer and `label` a `string` appends the
text's UTF-8 bytes, the bytes `len(label)` counts on every lane, so a body frames a text by its length and its
bytes as it frames a byte string. The append takes a value by its static type: `uint8` (or a narrower integer)
one byte, `bytes` and `string` their bytes; anything else is `algorithm/append-type-mismatch`, "expr must be
uint8 or bytes or string". Past `N` it is the buffer's capacity failure, as every append is. Each lane appends
from the encoding its text is held in or encodes it to: Rust and C++ the bytes of their UTF-8 strings, C11 the
bytes before the zero that ends its text, Go its string's bytes, Python, Kotlin and Swift their encoders, and the
Interpreter's library one encoder (`SceStatic.utf8Bytes`) beside the one that counts.

### D2. The framing is the consumer's; the fixture is its worked example

The digest takes bytes. Which facts, in which order, under which tag, is the protocol of the document that
builds the input, and changes with it; so SHA-256 states no framing. `algorithm_fingerprint_input` is the worked
example every lane replays: the tag `device/1`, then the machine id (at most 64 bytes, a `require`), the host
name (`string[255]`), the OS name and version (`string[64]` each), each as a 16-bit big-endian length and its
bytes, then the core count as a big-endian `uint16` and the memory as a big-endian `uint64`: 473 bytes at most.
Each variable-length field carries its length, so two different sets of facts never give one input.

### D3. A C11 statechart lends and takes a byte string on the plain call path

- **The call.** A call of an algorithm the statechart calls by its own name (no record, list or enum slot) that
  returns `bytes[M]` is handed the `<symbol>_bytes_t` its machine holds for the call, a member of the calls'
  union in its one scratch, as a list's `<symbol>_list_t` is (ADR 0082). The algorithm answers `bool`; the
  call's value is `((void)(call || (fail(capacity), false)), view)`, the view of the bytes and the length the
  algorithm wrote, read once the call has answered. An algorithm that declares `may-fail` is handed the
  statement's failure record after its destination, and records its own failure there first (the first failure
  is the one kept). The variable is copied from the view by the store every byte string takes, held to its bound,
  and only when nothing failed, so a failed call leaves it as it was (ADR 0184, D1).
- **The parameter.** A byte string the statechart holds is lent as the `sce_forge_bytes_view_t` of its buffer
  and its length, a constant as the view of its literal, the arms of a conditional one by one.
- **Where it lowers.** `ALGORITHM_BYTES_CALL_BACKENDS` names Rust and C11. C11 refuses by name a text returned
  and a byte string call made through an adapter ("... and takes a record, a list or a value of an enum has no
  c11 lowering of the call yet"), until a later change gives it those spellings; every other lane refuses all of
  them as before.

### D4. `sce:std/hash/sha256`: FIPS 180-4, written as a document

`sha256(data: bytes) -> bytes[32]`, declaring no `may-fail`: every operation is proved by the build.

- **The constants are derived, not copied.** `ROUND_CONSTANTS` (`array<u32, 64>`) and `INITIAL_HASH`
  (`array<u32, 8>`) are build-time folds that compute FIPS 180-4's definitions (section 4.2.2, section 5.3.3):
  the n-th prime by trial division, its integer root, and the first 32 fractional bits found bit by bit by the
  exact comparison `(root * 2^32 + y)^k <= p * 2^(32k)` in 32-bit limbs of `uint64`. The generated code holds
  the table as every lane holds a folded array; no table of 72 numbers is typed by hand, and a wrong number cannot
  stand: the build is the derivation.
- **32-bit words in masked `uint64`.** Every sum is of operands masked to 32 bits and masked back, every
  rotation `((x >> n) | (x << (32 - n))) & 0xFFFFFFFF`, so no operation overflows and the analysis proves it,
  as in murmur3_32.
- **The schedule is a `list<uint32>[64]`**, declared in the block loop and appended one word a round, read back
  at `t - 2`, `t - 7`, `t - 15` and `t - 16` (D5). The padding is read word by word as the block is parsed:
  byte `p < n` is the input's, `p == n` is `0x80`, the rest zero, and the last block's words 14 and 15 are
  the length in bits; the padded length is `((n + 72) / 64) * 64`.
- **Cases.** The cases are written by an independent model, Python's `hashlib`, in `gen_cases.py`: the FIPS
  180-2 example vectors and the NIST CAVP short-message vectors, the padding edges (55, 56, 63, 64, 119 and 120
  bytes, where the length moves to the next block), and a seeded spread. Every lane replays them through
  `fixtures.json`; a lane that cannot run the document refuses it by name, as it refuses any construct it lacks.

### D5. The range analysis relates a difference and an append

- `y - k`, with `k` an integer literal of at least 1 and `y` known not above a collection's length, is
  strictly below that length.
- An append of one element to a list or a byte buffer makes every name that was not above the collection's length
  strictly below the new one; a buffer declared again forgets what was related to it.

## Considered and rejected

- **A host feature `sce-host-sha256`.** Each host links its own library, the documents of the two sides state
  nothing about the bytes they hash, and a pure function of bytes leaves the library ADR 0109 D6 keeps it in.
- **The constants as a hand-written table.** A table is what FIPS prints, and what a reader compares; an array
  constant takes no literal list in this grammar (a fold fills it), and a fold that computes the definition
  checks itself where a typed table is checked by reading.
- **A framing inside the digest** (a length-prefixed list of fields as the parameter). It ties one protocol into
  the hash and changes the hash when the protocol changes.
- **`sce:std/text/utf8_bytes`, an algorithm that returns a text's bytes.** A call that returns a byte string
  cannot stand in an algorithm's body yet (ADR 0184, D1), and the append is the one place the conversion is needed.

## Consequences

- A byte buffer's refusal names three types where it named two; the diagnostic's code is unchanged.
- A C11 machine that calls a byte-string algorithm holds a `<symbol>_bytes_t` in its scratch, as large as the
  algorithm's bound.
- The generated trees that hold an algorithm whose append lowering or whose source moved are generated again.

## Order of work

Each a commit with its test.

1. This record.
2. D1 and D2: the append of a text on every lane and the Interpreter, the fingerprint example and its cases.
3. D5.
4. D3, with `sce-build/tests/a_statechart_takes_a_text_an_algorithm_returns.rs`.
5. D4: the document, its fixture and its cases.

## Amendment (2026-12-07): a guard on a length proves a literal index, and the relations are a zone

D5 extended an analysis that kept three relations beside the ranges: a name below or at most a length, a name
holding a length, and two lengths a guard showed equal. A guard added one only where a side named a value, so an
index with no name in it was never related to a length. In an algorithm of `frame: bytes` returning `uint8`,
`<sce:if cond="len(frame) > 0"><sce:return expr="frame[0]"/></sce:if>` was refused as an index that can read
outside its collection, and so were `0 < len(frame)` and `len(frame) >= 2` guarding `frame[0]` and `frame[1]`
(in a nested initialiser too) and the early return `<sce:if cond="len(frame) < 2"><sce:return expr="0"/></sce:if>`
before `frame[1]`; `i < len(frame)` guarding `frame[i]` was accepted.

- **The relations are a zone.** Beside the ranges the analysis keeps bounds `x - y <= c` for `x` and `y` each 0,
  a name or the length of a text, a byte string or a list (a difference-bound matrix), closed as each bound is added,
  so every bound a sum of two held ones implies is held, and a bound that contradicts the ones held leaves no
  execution at that point. The three relations are bounds of it: `i < len(a)` is `i - len(a) <= -1`, a name that
  holds a length is two bounds of 0, two equal lengths are two bounds of 0 between them, and `len(frame) > 1` is
  `0 - len(frame) <= -2`. Every length is at least 0 from the start, and a parameter that states its bound holds
  at most that bound.
- **A condition is read where it holds and where it fails.** A comparison whose sides are each a name, a length or
  a literal, plus a constant, is one bound on their difference whichever way it is written: `<`, `<=`, `>`, `>=`
  and `===`, and `!==` where one side is already known at least the other. `a && b` holds where both held, its
  right side judged where the left held, and fails where the left failed or the right did (the join of the two);
  `a || b` is its dual; `!` swaps the two. An `<sce:if>` gives each branch its side, an early return leaves the
  failing side past it, a loop's guard holds in its body and fails after it, and a precondition holds below it.
- **A store ends what it said.** A store of a name plus a constant (`i = i + 1`) moves every bound on the name by
  that constant; a store of another term plus a constant makes the name exactly that; any other value is related to
  nothing. A collection stored anew holds a length related to nothing but 0. An append of one element moves every
  bound on the buffer's length by one, which is D5's second item; any other append drops the bounds above the
  length; a buffer declared again holds exactly 0; a map put to, removed from, cleared, or handed to a call that can
  write it in place keeps nothing of its length, and no key a guard showed it held is known held (the signature a
  body calls through does not say which parameter is `inout`, so every map or set handed to a call is written).
- **An index is proven when the facts entail `0 <= e < len(xs)`.** For an index that is a term plus a constant
  (`i`, `1`, `t - 16`) the bound on that term against the length is the shortest path to it over the zone and each
  name's range taken as two bounds against 0; D5's first item, `y - k` below a length `y` is at most, is the case
  of the term `y` and the constant `-k`. Any other index is proven when the top of its range is below the least
  the length is known to hold. Past a guard, `len(xs)` itself is read at the bounds the zone gives it, so
  `len(frame) - 2` under `len(frame) >= 2` does not overflow.
- **Loops still end.** A loop's bounds join round by round as its ranges do; a bound still growing after the rounds
  before widening is dropped, so a bound only stays or goes, and narrowing recovers what a guard imposes.
- **Every lane agrees by construction.** The analysis is the one judge, run before any backend renders
  (`int_ranges::check`): an algorithm that does not declare `may-fail` is refused at the first read it does not
  prove, and every read of one that is not refused is proven, printed by Rust through the proved read and by every
  other lane as its plain read; a `may-fail` body checks every read on every lane. No emitter changes.
- **Refused still.** A guard on another collection, a guard in the other branch, a guard a store to the collection
  or to the index ended, a disjunction or a failed conjunction that does not keep the bound, and `len(xs) > k`
  guarding `xs[k + 1]`.
- **Rejected: a rule for the reported shapes.** A literal index under `len(xs) > k` read as one more relation beside
  the three would leave `0 < len(xs)`, the early return, `k + 1` forms and a length guard reached through a name
  each a rule of its own; the zone reads all of them as the one bound they are.
- **Scope.** `sce-build/src/forge/int_ranges.rs` and SCE_FORGE.md §3.4.1, the paragraph on the proof.

## Amendment (2026-12-07): a C++ statechart lends and takes a byte string on the plain call path

D3 left C++ refusing every call that returns or lends a byte string, so a C++ machine could not call an algorithm
that reads a frame (`bytes`) or builds one (`bytes[N]`), from a guard, an `<assign>` or a host action's
argument. C++ joins C11 on the plain path, by the rules D3 gives, in the spelling its algorithm unit already
declares.

- **The parameter.** A C++ algorithm unit takes a byte string as `SCE::Forge::Span<const std::uint8_t>`, the
  runtime's view, one type at every language standard (ADR 0059; the machine is built at C++17, where no
  `std::span` exists). The argument is lent as that view of the bytes where the machine holds them: a variable's
  `OwnedBytes<N>`, a payload's field, a constant's `std::vector`, each read by its `data()` and `size()`, with no
  copy; the arms of a conditional one by one, since both arms of a `?:` are one type; and a view the lowering made
  already (a text's bytes) as it is. The crossing is the one every lane takes (`SlotCrossing::Lent`,
  `lower_call_crossings`), so a call in a guard, in an `<assign>` and in an argument lends alike.
- **The return.** The unit answers the `std::vector<std::uint8_t>` it built, held to its return's bound inside the
  unit, or the runtime's `AlgorithmResult` of it where it declares `may-fail`, whose failure the statement's
  failure record takes (`Checked::take`). No destination is handed in: a C++ machine holds a byte string by value
  on the heap, as it holds every list, so the call is read as its value (`CallReading::Value`). The variable holds
  what was answered to its own bound, by the checked holding every byte string written to it takes
  (`Checked::held<OwnedBytes<N>>`), and a failure leaves it as it was (ADR 0184, D1). *Amended 2026-12-26 by ADR 0086
  section 16.12: the unit answers an `OwnedBytes` of its return's bound, held in the answer itself and not on the
  heap; the rest stands.*
- **Where it lowers.** `ALGORITHM_BYTES_CALL_BACKENDS` names Rust, C11 and C++. C++ refuses by name, as C11 does, a
  text returned and a byte string call made through an adapter ("... and takes a record, a list or a value of an
  enum has no cpp lowering of the call yet").
- **Scope.** `sce-build/src/forge/codegen_matrix.rs`, `expr.rs` (`cpp_lent_bytes`), `static_lowering.rs`
  (`CppTarget::hand_call_storage`), docs/SCE_ACCEPTED_SUBSET.md §2.15, and
  `sce-build/tests/a_statechart_takes_a_text_an_algorithm_returns.rs`.
