# ADR 0134 — A delay is computed where its send runs with no heap: a count joined to its unit as the count, and any other delay's text in a buffer its bounds size

- Status: Accepted (2026-11-25), under the owner's rule for this work: the most long-term correct, textbook
  structure, cost ignored, no workaround. A downstream bare-metal consumer generates a `no_std`, no-heap Rust
  machine whose states keep deadlines, and its first delay did not compile.
- Date: 2026-11-25
- Amended: 2026-12-02 (C11 computes the count too), 2026-12-08 (a delay is its microseconds from its text to its
  deadline, on every engine; the section of that date below).
- Scope: `backends/rust/runtime/src/helpers/send.rs`, `tools/codegen/templates/rust/actions/send.rs.jinja2`,
  `sce-build/src/forge/{delay_count,expr,static_lowering,static_datamodel}.rs`, `sce-build/src/{model,parser,
  internal_queue_bound}.rs`, `tests/durations/count_unit.json`, `backends/rust/probes/nostd-delay`, the
  `nostd-mcu` gate.
- Related: ARCHITECTURE.md "Durations (Single Source of Truth)" (the one reader), ADR 0053 (a bare-metal crate asks
  for no feature), ADR 0076 (the proven internal queue bound counts a computed delay), ADR 0077 (a declared bound is
  part of a field's type), ADR 0086 section 8.6 (c) (the bound of an expression's text), docs/SCE_ACCEPTED_SUBSET.md
  (`delayexpr` under `sce-static`).

## Context

Under `datamodel="sce-static"` a `<send>`'s `delayexpr` is a string, the CSS2 time the delay is written in,
computed from the machine's fields when the send runs and read by the one duration reader every engine shares. The
consumer's machine is a session lifecycle: each atomic state arms its deadline with a delayed `<send>` in its
`onentry` and cancels it by the same id in its `onexit`, and a compound state keeps an overall limit. Its delays are
`closing_ms + 'ms'` over integer variables, and the Rust lowering wrote

```rust
let s: String = format!("{}{}", self.closing_ms, "ms").to_string();
sce_rust_runtime::helpers::send::parse_delay_to_ms(&s)
```

which allocates twice, and under `#![no_std]` with no allocator does not compile: neither `format!` nor `String` is
in scope. The lowering wrote every join of texts this way, because a Rust expression's string is owned. C11, whose
string is a bounded buffer, already writes a join into a buffer the generator sizes from what the data model declares
(`SCE_FORGE_CONCAT`), so the subset has the bound; only the Rust lowering did not use it.

## Decision

### D1. An integer joined to the unit it counts is the count

A `delayexpr` of the form `<integer-typed expression> + '<literal>'`, where the literal is a unit the reader takes
(`ms` or `s`, either case) with nothing before it and only ASCII whitespace after it, is computed as the integer
times the unit's milliseconds with checked arithmetic, and no text at all:

```rust
pub fn delay_of_count<T: TryInto<u64>>(count: T, unit: DelayUnit) -> Option<u64>
```

The answer is the reader's answer for the text the join spells, for every value of every integer type. The text is
the integer's decimal digits followed by the unit. A negative value spells a sign, which is no time; it is no `u64`,
so the count is `None`. The reader accumulates the digits in a checked `u64` and multiplies by the unit, and refuses
past `MAX_DELAY_MS`; the count does the same product and the same cap. `None` is the argument error of
§scxml-6.2.4 that the text's `None` is (`SendDelayInvalid`, "`<send>` delayexpr is not a CSS2 time"), and an
operation of the integer expression that fails is the same `ExpressionFailed` the text path raises; in each case
`error.execution` is raised and the message is not sent.

The unit table is the reader's own: `helpers::send::DelayUnit` is what `parse_delay_to_ms` scales a suffix by and
what `delay_of_count` scales a count by. The build reads a literal as a unit by
`forge::delay_count::DelayUnit::after_count`, which also scales the build's reader of a written `delay`.
`tests/durations/count_unit.json` names the literals and the unit each is read as, or none (`' ms'`, `'0ms'`,
`'.5s'`, `'min'`, ...); the build's reading is held to it, and the runtime holds the count's answer equal to the
text's over every literal with a unit, for every value of the 8- and 16-bit types and every edge of the 32- and
64-bit ones (the type's ends, a sign, zero, the count of seconds and of milliseconds that pass the largest delay).

A literal the build reads as no unit is not wrong to read: its join is read as the text it is, by D2, and so answers
as the reader does by construction.

### D2. Any other delay's text is written into a buffer its bounds size

Every other `delayexpr` is lowered as a text lent to the reader, which keeps none of it and reads it in the statement
that computes it (`Position::Lent`, `transpile_into_lent`). On Rust:

- A join is written into `helpers::send::DelayText<N>`, `N` bytes held in the value, on the stack of the send:
  `::sce_rust_runtime::sce_delay_text!(N, part, ...)` writes each part, borrowed, as `core::fmt::Display` writes it
  (a string as itself, an integer as its decimal digits, the text ECMAScript gives each). `N` is the bound of the
  whole text by the one analysis of text bounds (`forge::text_bound`): a string variable by its `sce:capacity`, a
  literal by its bytes, an integer by the digits of its type, a chain `a + b + c` one buffer of the sum. It is
  C11's sizing without the terminator.
- A conditional one of whose branches joins is one buffer: each branch is a `DelayText` of the conditional's bound,
  a branch that joins nothing the one part of its own, so the two are one type and no branch lends a temporary it
  made. That holds under both rules Rust has had for the temporaries of a block's tail. A join or a conditional of
  texts that is a part of a join is a `DelayText` of its own bound.
- A text that joins nothing is borrowed whole, as a copied text is: a literal, `&self.grace[..]`, a conditional of
  them. No buffer.

The reader is handed a `&str`: `parse_delay_to_ms(&sce_delay_text!(12, self.wait, "ms")[..])`. A part that would
not fit, which the sizing rules out, leaves the buffer reading as no text, never as a cut one: the empty text is no
time, the argument error, where a cut text could read as a shorter delay. The emission is the same on the `std`
profile and the bare-metal one, so the one emission compiles on both (ADR 0053), and the `std` machine stops
allocating for a delay too.

### D3. A delay whose text has no bound is refused, on every backend

The judge of the data model refuses a `delayexpr` whose text has no bound the data model declares, at the attribute,
as `scxml/static-datamodel-rule`, naming the subexpression that has none. Every place a `sce-static` document
reads text from is bounded already (a string variable's `sce:capacity` and a record's or a payload's `sce:max-size`
are required), so the text with no bound is a call whose callee declares none on what it returns. The rule is the
data model's, not a backend's, for the reason the subset gives for a string's capacity: a machine holds the same value
wherever it runs, and an engine with no heap holds it at all. C11 refused such a join already, by name, at emission;
it is now refused once, before any backend lowers the document. No new `DiagnosticCode`: the rule is one of the data
model's, which `ScxmlStaticDatamodelRule` carries with the construct, the rule and the value.

### D4. The seam

`StaticTarget::computes_delay_ms` says whether a target's machine computes the milliseconds where the send runs, and
`StaticTarget::delay_ms(DelayMs)` spells them, as the target's optional count of milliseconds, from the lowered count
and unit (D1) or the lent text (D2). A target that computes them is refused by name if it spells none. The lowering
writes `Action::native_delay_ms` (and `native_delay_ms_fails`) in place of `Action::native_delay`; the other
targets keep the text. `Action::delay_is_native` is the one question ADR 0076's queue bound asks of a computed delay,
which counts as it did.

## Which backends allocate a delay's text

| Backend | The text of a `delayexpr` | Heap |
|---------|-----------------------------|------|
| C11 | D1 for a count (amended 2026-12-02, below), any other text `SCE_FORGE_CONCAT` into a buffer of the summed bound | none |
| Rust | D1 for a count, D2 for any other text | none, on both profiles |
| C++ | `std::string` joins | yes; the C++ machine holds its lists in the standard containers and has no no-heap profile |
| Go, Kotlin, Python, Swift | the language's string | yes; each runtime has a collector and no no-heap profile |
| Interpreter | the document's own expression, evaluated | n/a |

Only C11 and the Rust bare-metal profile promise no heap, and both now keep the promise for a delay.

**Amended 2026-12-02: C11 computes the milliseconds too.** The C11 lowering kept every delay as its text, so a
count joined to its unit was never a count to the build, and the build could not prove it a time
(`Action::native_delay_ms_total`): a lease whose delay the interval analysis proves always a time was of the compiled
class on Rust and printed over its tables alone on C11 (docs/adr/0168, stage 2). C11 now takes the seam of D4
(`computes_delay_ms`): a count is computed by `sce_delay_of_signed_count` or `sce_delay_of_unsigned_count`
(`backends/c/runtime/include/sce/types.h`), chosen by the sign of the count's type, since C has no one reading of
every integer type, and any other delay is its text, written as before, read by `sce_delay_of_text`, the one
reader. `backends/c/tests/unit/delay_count_test.c` holds the count's answer equal to the text's over the table's
literals as the Rust runtime's test does.

## Amended 2026-12-08: a delay is its microseconds from its text to its deadline

A downstream consumer's protocol timers are parts of a millisecond. The reader held such a delay exactly, and every
scheduler then counted milliseconds, so each waited to the next whole tick: `300us` was due a millisecond after its
send. That is no earlier than the delay, which is all §scxml-6.2 asks, and it is three times the wait the document
wrote. The amendment removes the coarser unit instead of rounding better into it: there is one unit, the microsecond,
from the text of a delay to the deadline it becomes, as an integer, with no floating point and no count of
milliseconds anywhere a delay passes.

### A1. The reading, and the names this record uses

The reader answers microseconds (ARCHITECTURE.md "Durations"): `0.3ms` is 300 and a digit past the microsecond that
is not zero rounds up. The names above are the ones of 2026-11-25; they are now `parse_delay_to_us`,
`MAX_DELAY_US` (2^63-1 microseconds), `StaticTarget::computes_delay_us` and `delay_us(DelayUs)`,
`Action::native_delay_us` (`native_delay_us_fails`, `native_delay_us_total`), and C11's `sce_delay_of_text`,
`sce_delay_of_signed_count` and `sce_delay_of_unsigned_count` answer microseconds. D1 to D4 stand as decided with
that unit: a count joined to its unit is the count times the unit's microseconds, checked, and refused past the
reader's cap.

### A2. Every engine's clock counts microseconds

A deadline is the reading of the turn that armed the send plus the delay's own microseconds, held at the latest
instant the clock carries where the sum would pass it. Each engine makes that sum at one place, which
ARCHITECTURE.md "Durations" lists, and its queue, its saved wait and the deadline of a host-run invocation are read
against the same count. A signed 64-bit count of microseconds passes 292,000 years, so the width decides nothing.

Rejected:

- **Nanoseconds.** The grammar is a CSS2 time in `ms` or `s`; the reader's cap and every engine's count would
  change again for digits no deadline source of any lane provides, and Kotlin's, Go's and Swift's signed count would
  pass in 292 years in place of 292,000.
- **A floating count of milliseconds** (`0.3`). Two engines that add the same two readings must reach the same
  deadline, on every target, and a no-heap C11 or Rust target may have no floating point at all.
- **Milliseconds with a remainder beside them.** Two units in one queue is the rounding this amendment removes, kept
  as a field.

### A3. A host moves and reads the clock in microseconds, and in milliseconds derived from them

| Engine | Move | Read | Until the next deadline |
|--------|------|------|-------------------------|
| Rust | `advance_time_us`, `advance_time_ms` | `now_us`, `now_ms` | `time_until_next_scheduled_us`, `_ms` |
| Go | `AdvanceTimeUs`, `AdvanceTimeMs` | `NowUs`, `NowMs` | `TimeUntilNextScheduled`, a `time.Duration` |
| Kotlin | `advanceTimeUs`, `advanceTimeMs` | `nowUs`, `nowMs` | `timeUntilNextScheduledUs`, `Ms` |
| Python | `advance_time_us`, `advance_time` (milliseconds) | `now_us`, `now_ms` | `time_until_next_scheduled_us`, `_ms` |
| Swift | `advanceTimeUs`, `advanceTimeMs` | `nowUs`, `nowMs` | `timeUntilNextScheduled`, a `Duration` |
| C11 | `<m>_advance_time_us`, `_ms` | `<m>_now_us`, `_ms` | `<m>_time_until_next_scheduled_us`, `_ms` |
| C++ | `advanceTimeUs`, `advanceTimeMs` | `nowUs`, `nowMs` | `timeUntilNextScheduledUs`, `timeUntilNextScheduled` (milliseconds) |
| Interpreter | `EventSchedulerImpl::advanceTime(std::chrono::microseconds)` | `now()`, microseconds | the scheduler's own timer |

The millisecond forms are derived and are never a second clock: a move of a millisecond is a thousand microseconds,
held at the largest count; a reading is rounded down; the wait until the next deadline is rounded UP, so a host that
sleeps whole milliseconds never wakes before a deadline. A host that drove an engine in milliseconds is driven as it
was.

**A name that takes or answers a count of the clock says its unit.** The type of a count does not, so a name that
kept its spelling while its unit changed would turn a host's milliseconds into microseconds with nothing said. What a
host implements or calls to give an engine its time was therefore renamed where its unit changed: the reading of a
host's clock (`ElapsedUs`, `elapsedUs`, C11's `sce_clock_source_us`, Rust's `SceClock::SourceUs`) and the move
of a manual one (`AdvanceUs`, `advanceUs`). The origin a manual clock starts at (`SceClock::Manual(us)`,
`NewManualClock(startUs)`, `ManualClock(startUs)`, `sce_clock_manual(start_us)`) keeps its spelling: it moves
where zero is and no deadline, since every deadline is a sum from a reading.

### A4. What still counts milliseconds, and how it meets the clock

- **A clock source coarser than a microsecond.** C11's link-time `_sce_clock_now_ms` stays the seam an image
  links, and a Rust `Hal` still answers `now_ticks_ms`; each reading is taken as a thousand microseconds a
  millisecond (`Hal::now_ticks_us` is provided so, and a HAL with a finer source overrides it; a C11 instance takes
  one with `sce_clock_source_us`). A deadline between two steps of such a source is reached at the later one,
  never before.
- **A saved state.** `due` is a wall-clock millisecond, as the format has it. The wait a send still has is rounded
  UP to the next whole millisecond where it is saved and is a thousand microseconds each where it is restored, so a
  restored send is never due before its delay, and a file one backend saved is restored by another as before.
- **The deadline of a host-run invocation.** `_sce_deadline_ms` is a count of milliseconds by its name and is a
  thousand microseconds each where it is armed.
- **The instant a document reads**, `_x.now_ms` (docs/adr/0172), is the turn's reading in whole milliseconds,
  rounded down.
- **A served session** (docs/adr/0112) starts its engine at the pool's wall-clock millisecond, a thousand
  microseconds each.
- **Timers that are not an engine's scheduler** (the host-side logical-time and game-loop timers) are not delays of
  a `<send>` and are unchanged.

### A5. A replay scenario states a wait in either unit, once

A step of a replay scenario moves its machine's clock with `advance_ms` or with `advance_us`, in both dialects
(`sce-build/src/scenario_replay.rs`), and states its wait once: both members on one step are refused
(`time-in-two-units`), because two members that must agree are two places to be wrong. Every driver hands its
engine microseconds, `advance_ms` a thousand to one, so the two spellings of one wait are one step.
`static_send_delay.json` holds a 200 ms delay to `199999` and then `1`, and `static_host_http.json` the
five-second deadline of an invocation to `4999999` and then `1`, on every lane that replays them. The C11 table of
the `c11-mcu` gate tables an `advance_us` that is a whole number of milliseconds and refuses one that is not: its
image's clock is the millisecond counter behind `_sce_clock_now_ms`, and a wait it cannot make is said where the
table is made, not rounded.

A scenario set (`sce-codegen scenarios` over a record) and the world simulation's recorded waits keep
`advance_ms`: those are another surface, written in the whole milliseconds an author or the world moved time by,
and nothing in them is a part of one.

### Verification of the amendment

- The reading below a millisecond: `tests/durations/css2_time.json`, read by every engine's reader.
- A delay below a millisecond is due at its microsecond, on a manual clock: Rust `hal_clock_routing.rs`
  (`a_delay_below_a_millisecond_is_due_at_its_microsecond`), Go `a_delay_is_due_at_its_microsecond_test.go`,
  Python `test_a_new_run_takes_nothing_an_ended_run_left.py`, Kotlin `ANewRunTakesNothingAnEndedRunLeftTest`,
  Swift `EngineTests`, C11 `duration_test.c`, C++ `LateTickHonoursCancelAotTest`
  (`ADeadlineIsHeldToItsMicrosecond`), the Interpreter `SchedulerManualModeTest`.
- A wait that is not a whole millisecond is saved as the next whole one: Rust `saved_state.rs`, Go
  `a_delay_is_due_at_its_microsecond_test.go`, Python `test_a_saved_wait_is_a_whole_millisecond.py`, Kotlin
  `ASavedDelayedSendIsDeliveredAfterARestoreTest`, Swift `SavedStateTests`, C11 `saved_state_test.c`
  (`sce_saved_due_on`), C++ `ASavedWaitingSendSurvivesARestoreTest`.
- The scenario's two units: `scenario_replay.rs` (`a_step_states_its_wait_once_in_either_unit`), each driver's
  test of its reading of a step's wait, and the two scenarios of A5.

## Not decided here

A delay's text is what D2 forms. A join a delay reads only as the operand of another operation (an argument of a
call, the operand of `len`) is that operation's operand and is lowered as every Rust operand is. Outside a delay, a
Rust expression's join of texts and a computed event name are still owned strings, which a no-heap machine does not
have: an `<assign>` of a join, a guard that compares one, an `eventexpr`. Each is its own decision, over the place
the text lands in, and none is taken here.

## Consequences

- Every generated Rust machine with a `delayexpr` under `sce-static` changes, and the Rust template's hash with it,
  so the committed Rust trees are regenerated.
- A `sce-static` document whose delay's text has no bound is refused on every backend where C11 alone refused it.
- `ARCHITECTURE.md` names `delay_of_count` and the build's unit reading beside the reader, as the reading of a count
  that is held equal to the reader, not a second parser.

## Verification

- `backends/rust/runtime/src/helpers/send.rs`, `a_count_and_its_text`: the two readings over every literal with a
  unit and every value or edge of every integer type; a count's two outcomes; the buffer's parts in order and a part
  that does not fit.
- `sce-build/src/forge/delay_count.rs`: the build's reading of the shared table, and which expressions are a count.
- `sce-build/src/forge/expr.rs`: the Rust lent text, a join, a chain, a conditional, a part, a text that joins
  nothing, and the other targets unchanged.
- `sce-build/src/forge/static_datamodel.rs`: a delay's text with no bound is refused, naming the call.
- `sce-build/tests/a_static_datamodel_holds_every_variable_to_a_type.rs`,
  `a_rust_delay_is_computed_with_no_heap_on_either_profile`: the generated machine, `std` and `--no-std`.
- The `nostd-mcu` gate builds `backends/rust/probes/nostd-delay`, the machine of
  `sce-build/tests/fixtures/no_std/session_deadline_probe.scxml` (the consumer's shape, every form of D1 and D2),
  for `thumbv7em-none-eabihf` with no allocator.
