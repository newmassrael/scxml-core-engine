# ADR 0257 — A run that writes to a test link is held to the limits its request carries by a gate the runtime owns, and a write the gate withholds ends the run with no verdict

- Status: Proposed
- Date: 2027-01-01
- Revised: 2027-01-02, after the requesting consumer's review. It accepts S1 to S4, S6 and the changed S5. Two changes
  are taken: the rate limit is a sliding window (D1), and a run whose stream does not end whole counts its whole
  reservation as used (D5).
- Revised: 2027-01-02, on facts from the author of the adapters: the octets of a write are known when it is made, but a
  `send` is not one write. The gate is asked once for each write, and of a connection before it is settled (D1).
- Scope (when landed): `schemas/sce-test-run-request.v1.schema.json`, `schemas/sce-test-run-frame.v1.schema.json` and
  their rows of `SCE_WIRE_CONTRACTS.md`; the exchanges `sce-build/tests/fixtures/test_run_exchanges/`; the adapter
  surface of each runtime of the test profile; `docs/SCE_TEST_PROFILE.md` sections 11.3 and 12.4; for S6 the image
  runner of ADR 0242. `schemas/sce-test-log.v1.schema.json` and `sce-test-trace.v1.schema.json` do not change.
- Amends, as the steps below land: ADR 0247 (D2, D3, D4, D6, D7, D8), ADR 0242 (D7, D12).
- Related: ADR 0091 (C3), ADR 0102, ADR 0247, ADR 0242.
- Requested by: a downstream consumer whose test manager runs suites against a live device and must bound what a run
  writes to it. The claim has no word of a protocol under test, and neither does this record.

## Context

### What is claimed

- **S1** The execution input carries send constraints: the allowed destinations (in the strings the suite declares), the
  byte limit of one write, the limit of the remaining planned bytes, a bytes per second limit, an arming value.
- **S2** A refusal is given as a kind and values: destination outside the list, not armed, write limit, plan limit,
  rate limit, no termination guarantee.
- **S3** A request checks a case without running it: the values, the send constraints and the termination guarantee.
- **S4** The runner announces the byte count before it writes to the test link.
- **S5** The execution input carries the place of a byte capture file, and the message records of the test log may carry
  the packet number in that file.
- **S6** The execution input may carry the run image an application built from a document (ADR 0242), and that run
  follows the same contract.

### What the tree holds

- The execution input is the request of the protocol `sce-test-run.v1` (ADR 0247). It has `describe`, `check`,
  `run` and `stop`. `check` judges the world, the test cases and the values and starts nothing; `run` judges the
  same before it starts anything (`schemas/sce-test-run-request.v1.schema.json`). A member the program does not know
  is refused and named.
- The end of an exchange says `described`, `accepted`, `refused`, `verdict`, `failed` or `stopped`
  (`schemas/sce-test-run-frame.v1.schema.json`). A refusal is `subject`, `name`, `reason` and prose. There is no
  value beside the reason and no refusal during a run.
- The adapter takes a message from `send` and answers without waiting for the peer (ADR 0247 D6;
  `backends/rust/runtime/src/test/system_adapter.rs`, `sce/include/test/SystemAdapter.h`). The runtime never sees the
  octets of a message that crosses as a value, and of one that crosses as octets it does not see what the link adds.
- A system port's map hands its adapter values the suite declares (`<sce:map-parameter>`, ADR 0247 D12). Nothing says
  which of them is a destination.
- The test log has no packet number, `message-sent` and `message-detected` included
  (`schemas/sce-test-log.v1.schema.json`), and it is compared byte for byte between the lanes and with the TTCN-3
  run (ADR 0091 C3).
- A test case may have no guard (`<sce:execute guard>` is optional). ADR 0247 D5 lets such a case on a real clock run
  until someone stops it. ADR 0242 D6 and D7 decide a bound on the length of a macrostep and on the rounds of an
  instant; neither is built, so today a run that loops at one instant never reaches its guard.
- The generator as a library and its run image are decided by ADR 0242; no image is built yet. The protocol is written
  for a compiled suite's program: `hello` names the suite before the request is read.

### The textbook structure

- **An execution monitor that truncates.** The policies a monitor can enforce by watching a run and ending it are the
  safety properties (Schneider, "Enforceable Security Policies", 2000). Every limit claimed here is one. A monitor
  that only ends a run, and never alters an action it lets through, is transparent to the runs that satisfy the
  policy, which is what keeps the logs the same bytes.
- **Complete mediation and fail-safe defaults** (Saltzer and Schroeder, 1975). Every write passes the monitor; a limit
  that was not stated permits nothing.
- **Escrow** (O'Neil, "The Escrow Transactional Method", 1986). A budget that outlives the process that spends it is
  reserved before the spending and settled after; what cannot be settled is taken as spent.
- **A sliding window counted in slots** for a rate: the exact sliding log needs memory that grows with the number of
  writes, and counting by fixed slots, rounded against the writer, keeps the bound in fixed memory.
- **Arm, then operate** (the select-before-operate control model of IEC 61850): what is armed is the thing that was
  checked, and any change disarms it.

## Decision

### D1. The gate: one object of the runtime that every write to a test link passes (S1, enforcement)

**Which side of the wire enforces: the suite's program, and within it the runtime.** The manager states limits and
cannot hold them, since it is not on the path of a write. The adapter alone knows the octets and the peer. The runtime
owns the rule, so that there is one arithmetic and one set of refusals for every adapter.

The runtime makes a `SendGate` for each run whose request has a `send` member, and hands it to the adapter in the
`TestBed`. An adapter that writes to a test link calls it before the write:

```text
dial(system_port, destination)                        -> admitted | withheld
admit(system_port, destination, bytes, at, completes) -> admitted | withheld
dropped(system_port, messages)
captured(system_port, direction, nth, packets)                                   (D6)
```

- `admit` is asked **once for each write**, immediately before it, with the size of that write. `bytes` is the number of
  octets, at least 1, the adapter hands the transport of the link, framing of its own included, headers of the layers
  below excluded. `destination` is the peer in the notation of the suite's values.
- **Every** write to a test link is admitted, whether or not it stands for a message: a handshake, a keepalive, an
  acknowledgement of the adapter's own. A write to the upper tester or the recorder is none.
- **A write is not a message.** One `send` may make two writes, the second after a gap; several `send` calls may make
  none until the last of them writes what all hold. An admission may therefore come within a `send`, after it, on a
  thread of the adapter's or in `close`. The gate is safe to call from any thread.
- `completes` is how many of the messages the adapter took on the port have their last octet in this write: 0 for the
  first part of a split message and for a write of the adapter's own, 3 for a write that joins three.
- `dropped` says that so many taken messages will never be written, as to a link the system under test has closed,
  which is no failure (ADR 0247 D6).
- `dial` judges a destination alone. The adapter asks it **before the connection is settled**, before it opens one or
  takes one up, so that a destination that is not allowed is never connected to. `admit` judges the destination
  again, and where there is no connection to settle it is the only judgement.
- **No upper bound is admitted and settled later.** Where a write fails or goes out in part, the length admitted stays
  counted as used, so no count is ever taken back.
- **The gate latches.** The first `dial` or write it withholds is the last it judges; every later call is withheld.
  The runtime reads the latch itself after each call of the adapter, its making among them, and at each boundary of a
  round, so an adapter that swallows the answer cannot make the run go on. An adapter withheld on a thread of its own
  ends the run's wait, as it does for a failure (ADR 0247 D6).
- The order of judgement is fixed: destination, then write limit, plan limit, rate. The first that fails is the
  refusal.
- An adapter declares, statically on its factory, that it passes its writes through a gate (and, for D6, that it
  captures). A request with `send` for a program whose adapter does not declare it is refused, `send-unenforceable`.

**What SCE judges of the adapter, and what it cannot.** A `send` that returns with no admission is right: its message
may be held to be joined. What is checked is the account of the whole run. Where a run under a gate would end with a
verdict, after `close`, each system port must have as many messages completed and dropped as the adapter took there.
Where it has not, the run ends `failed` as `adapter-failed`: a message was neither written through the gate nor
declared unwritten. An admission of no octet ends it the same way. A run that is withheld, stopped or failed is not
held to the account, and neither is a replay, whose messages the runtime's own player takes and writes nowhere. The
check finds a path of an adapter that forgot the gate. It cannot find one that writes without asking and reports the
message completed or dropped: the adapter is part of the trusted base, and the record says so rather than claim a
sandbox it does not have.

The request member, every field required where the member stands, no default and no "unlimited":

```json
"send": {"destinations": ["bench-3"], "write_bytes": "1500", "plan_bytes": "1048576",
         "bytes_per_second": "65536", "arming": "<64 hex digits>"}
```

- `destinations`: strings compared octet for octet with the destination. No address is parsed and no range or
  pattern is written, since SCE has no word of the protocol. An empty list permits no destination.
- `write_bytes`: the most one admission may hold.
- `plan_bytes`: the most this run may admit in all. It is what remains of the manager's plan, reserved to this run.
- `bytes_per_second` R: a sliding window. **No window of 1000 ms admits more than R octets.** A single write of more
  than R is never admitted. The limit **withholds and does not delay**: delaying would move the instants of the run and
  so the verdict (ADR 0247 D9). The window is stated below.
- `arming`: D2.

**The rate window, the same on every backend.** The refusal of a write is a function of the request and of the
sequence of admissions, each a destination, a count and an instant, and of nothing else.

- **Clock.** `at` is an unsigned count of microseconds on the monotonic clock `NOW` counts from (ADR 0247 D10), read at
  the admission: on a real link the adapter's `RealClock`, and not the `NOW` that `send` was handed, which does not
  move within a round; on a virtual clock `NOW`. A write before the clock has started is at 0. The gate reads no clock
  and no wall time. It serializes the admissions, and takes `at` as the later of `at` and the last one it was given.
- **Slots.** The slot of an instant is `s = at / 1000` in integer division: slots of 1 ms. A write of w octets is
  within the rate exactly where `w <= R - S`, where S is the sum of the octets admitted in slots `s - 1000` to `s`,
  both included. A withheld write adds nothing.
- **Memory.** 1001 counters of 64 bits, the running sum and the last slot, about 8 KiB, fixed whatever R and the
  number of writes, with no allocation. On a new slot s after `last`: where `s - last >= 1001` every counter and the
  sum are cleared; else, for each k from `last + 1` to s, the counter `k mod 1001` is subtracted from the sum and
  cleared. An admitted write adds w to the counter `s mod 1001` and to the sum. The sum never passes R, so nothing
  overflows; a limit that is no unsigned 64-bit integer is `wrong-form`.
- **The boundary.** Slots `s - 1000` to `s` hold every admission less than 1000 ms old, so the bound holds of every
  window of 1000 ms. They also hold one up to 1001 ms old, which is counted against the new write: an octet admitted
  at `at = t` stops counting at the first instant of the slot `t / 1000 + 1001`. The error is against the writer, is
  under 1 ms past the window, and is part of the rule, not a latitude of an implementation.

**What the window bounds.** It bounds the instants at which writes are admitted, each immediately before its write.
What the transport and the layers below do with the octets after that is not SCE's to hold.

*Not chosen.* **A token bucket of capacity R**: full at the start, it passes up to 2R within the first 1000 ms. **The
exact log of admissions**: its memory grows with the writes of a second, which no limit of the request bounds.
**Slots that round for the writer**, 1000 of them: a window of 1000 ms could then admit more than R.

A suite says which map parameter is its destination: `<sce:map-parameter id type destination="true">`, of a
`string[N]` type, at most one to a port type. The profile refuses a second, and a destination of another type. The
attribute changes nothing of a run without a gate.

**A request without `send` runs as it does today**, unless the program's factory declares that it writes only under
a gate, which is then refused `not-armed`. A deployment that must never write unbounded says so where it builds its
program, and a manager cannot forget for it. A program that does not implement this record refuses `send` as an
unknown member, so no older program runs unbounded what a newer manager meant to bound.

### D2. Arming is the digest of what was checked (S1, changed from the claim)

An arming value that the manager writes by itself is a switch that is always on. Here `check` computes it and `run`
must carry it: SHA-256 over the canonical JSON (RFC 8785) of the suite's `source_hash` (with an image, its SHA-256
too), the test case, the world sorted, the parameters that are not secret, and `send` without `arming` with its
destinations sorted. A `run` recomputes it; a missing or different value is refused `not-armed`. So a run writes
only what a check was asked about: a changed limit, destination, value or suite disarms it. It is an interlock
against error and not authentication; whoever may write the request may compute it. A secret value is left out, since
a digest of a short secret gives it away; a change of one does not disarm.

*Not chosen.* **A boolean**, or a value the suite declares: both are written once and forgotten. **A token held by the
program**: a process serves one exchange (ADR 0247 D1), so nothing could hold it.

### D3. A refusal is a kind and its values (S2)

The refusals of ADR 0247 gain the subject `send`, whose `reason` is the kind and which holds a `values` object.
Integers are the text of their digits. `detail` stays prose for a person.

| `reason` | `name` | `values` | When |
|---|---|---|---|
| `destination-not-allowed` | the system port | `destination` | check, dial, write |
| `not-armed` | `arming` | none | run |
| `write-limit` | the system port | `limit_bytes`, `write_bytes` | write |
| `plan-limit` | the system port | `limit_bytes`, `written_bytes`, `write_bytes` | write |
| `rate-limit` | the system port | `bytes_per_second`, `available_bytes`, `write_bytes` | write |
| `no-termination-guarantee` | the test case | `missing`: `guard`, `rounds-bound`, `macrostep-bound` | check, run |
| `send-unenforceable` | `send` | none | check, run (added by this record) |

`destination` is left out where it came from a parameter marked `secret`, since a refusal never repeats a secret.

**Before a run** these stand in the `end` of `refused`, all at once, after the refusals of ADR 0247 D4 and in the
order of the table and then of the suite. **During a run** a withheld write is a fourth end:

```json
{"kind":"end","outcome":"withheld","refusal":{"subject":"send","name":"sut","reason":"plan-limit",
 "values":{"limit_bytes":"4096","written_bytes":"4000","write_bytes":"128"},"detail":"..."},
 "at":"500","records":"8","crossings":"2","unsent":"1","lost":"0","writes":"3","written_bytes":"4000"}
```

Where a write or a `dial` is withheld within a `send`, that message, and each sent after it before the boundary, is
`unsent` (ADR 0247 D8). A message whose `send` had already returned stays a `crossing`, though it may be on the wire
in part or not at all: a crossing says that the adapter took a message and no more. The gate judges writes and not
messages, so a limit may cut a split message between its two. The run ends at the next boundary of a round and
`close` is called. A gate that latched while the adapter was made ends the run before the test case starts, with no
`at`. Which end stands where two could: the first cause, as in ADR 0247 D6; a latched gate is a cause from the call
that latched it.

*Not chosen.* **The verdict `error`**: the test case did nothing wrong, and on a bed with other limits it passes.
**A class of `failed`**: the answer to a failure is to mend the bed, and this bed did as it was told.
**`stopped`**: it says someone ended the run and nothing of why. **An `error.execution` or an input into the
component**: the verdict would then depend on the operator's limits.

### D4. `check` judges what can be judged without a run (S3)

`check` takes the same `send` member, without `arming`, and judges by the function `run` uses:

- the form of each field;
- that the adapter declares a gate (`send-unenforceable`), and capture where asked (D6);
- for each test case, each mapped system port whose `out` list is not empty and whose type has a destination
  parameter: its value is among `destinations`;
- the **termination guarantee** of each test case: it has a guard, every component's macrostep is proven bounded
  (ADR 0242 D6) and it states a bound on the rounds of an instant (ADR 0242 D7). With the guard these three make the
  run end after finitely many steps. It bounds the run and not an adapter call that never returns, which stays the
  manager's grace and kill (ADR 0247 D5).

`accepted` then holds `arming`: one entry `{test_case, arming}` for each case. A `check` starts nothing and makes no
adapter. It does not promise that no write will be withheld: the octets of a write, and a peer the adapter learns
only at run time, are judged at the write. A port with no destination parameter is judged at the write alone.

The guarantee is required only where `send` stands: it is the price of a live link under limits, and a replay or a
run without `send` is as today. **A backend refuses `send` until its runtime holds D6 and D7 of ADR 0242**, so no
guarantee is claimed that no lane enforces.

*Not chosen.* **A static estimate of the octets a case would write**: the encoding is the adapter's, and the number of
sends depends on what the system under test answers.

### D5. The runtime announces each write, and the manager settles its reservation (S4)

The gate writes a frame before it answers `admitted`:

```json
{"kind":"write","system_port":"sut","destination":"bench-3","bytes":"128","written_bytes":"4000",
 "completes":"1","at":"500"}
```

`written_bytes` counts this write. The frame is handed to the buffer of ADR 0247 D9 in stream order, before the
adapter can write; `end` holds `writes` and `written_bytes`, and a stream whose counts differ is broken (D7). Where
the buffer has no room for the announcement the write is withheld, and the run ends `frames-not-taken`, so that no
write goes unannounced in a whole stream.

**Changed from the claim.** The announcement precedes the write in the stream and is not a permission the manager
gives: the runtime does not wait for the manager to have read it, which would make the manager part of the measured
run.

**A run whose stream does not end whole counts the whole reservation as used.** A manager reserves `plan_bytes` when
it writes the request of a `run`. Where it concludes what the `end` frame says, by the rule of ADR 0247 D7, it counts
`written_bytes` as used (none for `refused`, which started nothing) and releases the rest. Under every other
conclusion of D7, among them a cut stream, a killed process and an exit status that disagrees with a whole stream, it
counts all of `plan_bytes` as used, whatever `write` frames it read. That bound holds with no synchronous handshake.

Frames of this kind, and the two members of `end`, appear only in an exchange whose request has `send`, so a manager
that does not ask for a gate reads what it reads today.

### D6. A capture is the adapter's file, and packet numbers stand beside the log and not in it (S5)

The request of a `run` may hold `"capture":{"path":"..."}`, and a `check` may too, to be told whether it is held.
The adapter is handed the path in the `TestBed`, creates the file and refuses to overwrite one (`recorder-failed`).
A program whose adapter does not declare capture refuses it (`capture-unsupported`, subject `request`); a `run`
with `replay` refuses it, since nothing crosses a link. The path is read in the program's file system, which a manager
that names it must share. ADR 0247 D8 refused a file for the trace because the file would be a second channel beside
the stream; a capture is the adapter's own recording, which exists whether or not the manager names its place, and
nothing of the run is read back from it.

For a message it can place in the file the adapter reports the numbers to the gate, and the runtime writes:

```json
{"kind":"captured","system_port":"sut","direction":"output","nth":"1","packets":["12","13"]}
```

`nth` is the place of the message among the crossings of that port and direction, the pairing ADR 0247 D8 and
`docs/SCE_TEST_PROFILE.md` section 12.5 already give for `message-sent` and `message-detected`. A packet number is
the 1-based place of a packet record in the file. It is a **list**: a message of a stream may span packets and a
packet may hold messages. Where the adapter does not know, there is no frame. The frames of messages joined in one write
can only follow the last of their `send` calls, and name the same packets, so a manager does not expect a `captured`
frame beside its crossing.

**Refused from the claim: a packet number in the records of the test log.** The log is the same bytes on every
backend, on a replay and on the TTCN-3 side (C3); a number of the capture is none of the three, and for a sent message
it is not known when the record is written, before the adapter has the message. It is the reason the `detail` of
unread octets stands beside a record and not in it (ADR 0247 D8). A manager that wants one file joins the frames to
the records by `nth`.

### D7. A run image travels in the request, to a program that has no compiled suite (S6)

- A host that runs the image in its own process (ADR 0242) has the same gate, refusals, arming, check and capture
  from the library, and the frames as values of its sink. That is the first form and needs no protocol.
- A **runner program** built for images (C++, the one evaluator of ADR 0242 D4, with the host's adapters and seams
  linked in) takes `image` in `describe`, `check` and `run`: its octets in upper-case hex, as a byte string
  is written. Its `hello` has no `suite` and names the image versions it evaluates; `started` and `suite` name the
  suite, its `source_hash`, the SHA-256 of the image and the generator that made it. A program with a compiled suite
  refuses `image` as an unknown member, and the six other runtimes need nothing.
- The image is untrusted input: validated whole before anything runs, refused as subject `image` (`wrong-form`,
  `unknown-version`, `seam-unregistered`), bounded as ADR 0242 D12 says. **An image carries no limit of this
  record**: the limits come from the request alone, so an image cannot widen them. Its bounds of ADR 0242 D6 to D8
  are what D4 reads for the guarantee.

*Not chosen.* **An image file named on the command line**: the request is where what differs between runs stands
(ADR 0247 D4). **An interpreter of the documents in the runner**: ADR 0242 refuses it.

## Effect on logs and on C3

- The test log and the trace keep their shapes. A run under a gate that reaches a verdict has byte for byte the log of
  the same run without one: the gate alters no action it admits.
- A `withheld` run has no test log, as a stopped or failed one has none, so C3 never compares it. The TTCN-3 side
  needs nothing.
- The frames of `write` and `captured` depend on the adapter, not on the backend; the exchanges hold them with
  scripted adapters that state fixed counts, so every runtime writes the same bytes, but for the `arming` of a
  backend's `source_hash`, which the exchanges treat as they treat the `source_hash`.

## What every backend does

Each runtime of the profile that has the protocol: reads `send` and `capture`; holds the `SendGate` (the order of
judgement, the latch and the rate window of D1, with no clock of its own); computes `arming`; adds the declaration on
its factory and the gate to its `TestBed`; holds the account of D1 at the end of a run; writes the frames and the fourth
end; refuses by name what it does not hold. The image runner of D7 is C++ alone.

## Wire status

Both schemas are `pre-release`, so `sce-test-run.v1` gains the members and the outcome in place
(`SCE_WIRE_CONTRACTS.md`, policy 1), and a manager pins an SCE revision as ADR 0247 D2 says. Nothing reaches a
manager that does not send the new members. Each landing adds its entry of `docs/migration/`: an adapter gains a
`TestBed` member and a declaration on its factory.

## Order of landing

1. ADR 0242 order step 2, its D6 and D7: macrostep and round bounds in every lane. It is the precondition of the
   guarantee.
2. The contract: both schemas, the rows of `SCE_WIRE_CONTRACTS.md`, exchanges for every reason, the `withheld` end,
   `write` and `captured`.
3. The documents: `destination` on `<sce:map-parameter>` and its refusals.
4. The Rust runtime: gate, `check`, `arming`, frames; the example manager of ADR 0247 settles a reservation.
5. The C++ runtime, held by the same exchanges.
6. Kotlin, Go, Python, Swift and C11 as ADR 0247 gives each its protocol.
7. The image runner, after ADR 0242 order steps 4 and 5.

## Acceptance

- Each reason of D3 has an exchange, before a run and, where it applies, during one, identical on every backend that
  holds D1.
- For each fixture run with a gate wide enough, the test log equals the committed expected log byte for byte.
- A scripted adapter that ignores a withheld answer still ends `withheld`; one that splits a message over two writes
  and one that joins three into one end with their verdicts; one that takes a message and neither completes nor drops
  it ends `adapter-failed`; one withheld at `dial` while it is made ends `withheld` with no `at`; a run whose stream
  does not end whole is charged its whole reservation by the example manager.
- The boundary of the rate window has exchanges every backend gives alike. With R = 100 and 100 octets admitted at
  `at` 0, one octet at 1000999 ends `withheld` with `rate-limit` and one octet at 1001000 is admitted; a write of 101
  is `rate-limit` on an empty window.
- A case without a guard, one with an unbounded macrostep and one with no round bound are each refused with
  `missing` naming it.

## Open questions

None. Whether an adapter knows the octets of a write was asked of the author of the adapters: it does, write by write,
and D1 is written to that.
