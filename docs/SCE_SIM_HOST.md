# The simulation host: the schedule, the generator and the strategies

This document is the specification ADR 0178 (`docs/adr/0178-*.md`) points to for what every lane's
simulation host computes to the bit: the generator (SplitMix64), how a draw becomes a choice, the
strategies `uniform` and `pct`, the order a run takes its draws in, what one step of an actor is, when a
run ends, and the text of the schedule every run writes (`sce-sim-schedule.v1`,
`schemas/sce-sim-schedule.v1.schema.json`). A host that differs from it on any point writes another
schedule for the same seed, and the conformance kit (`tests/forge/conformance/sim_host/`) refuses it.

The C11 host (`backends/c/sim`, the library `sce_c_sim`) is its first implementation and the Rust host
(`sce_rust_world::sim`, in `backends/rust/world`) its second; the kit holds both to the same bytes.

## 1. The generator

The generator is SplitMix64 (Steele, Lea and Flood, *Fast Splittable Pseudorandom Number Generators*,
OOPSLA 2014), as Vigna's reference `splitmix64.c` computes it. Its state is one unsigned 64-bit
integer; every operation below is on unsigned 64-bit integers, modulo 2^64.

- **Seeding.** The state is the seed. A seed is any 64-bit value; a schedule writes it as sixteen
  lowercase hexadecimal digits.
- **A draw.** `state = state + 0x9E3779B97F4A7C15`; `z = state`;
  `z = (z XOR (z >> 30)) * 0xBF58476D1CE4E5B9`; `z = (z XOR (z >> 27)) * 0x94D049BB133111EB`;
  the draw is `z XOR (z >> 31)`.

### 1.1 A number below n

`below(n)` is a number in `0..n-1`, every one with the same probability:

- for `n` of 0 or 1 it is 0, and **no draw is taken**;
- otherwise let `t = (2^64 - n) mod n` (computed as `(0 - n) mod n` on unsigned 64-bit integers, which
  is `2^64 mod n`); take draws `x` until one has `x >= t`; the number is `x mod n`.

The draws refused (`x < t`) are the ones that would make the remainder biased: what is left,
`[t, 2^64)`, holds a whole multiple of `n` values. This is the threshold method of OpenBSD's
`arc4random_uniform`, which Lemire (*Fast Random Integer Generation in an Interval*, ACM TOMACS 29(1),
2019) sets beside the faster methods that need a 128-bit product; it is chosen because it needs only
the 64-bit unsigned division every lane has, so every lane computes the same refusals.

### 1.2 Test vectors

Every lane's host reproduces these; the kit holds them as data (the `generator` member of
`tests/forge/conformance/sim_host/kit.json`), which the C11 and the Rust tests read.

| Seed | First four draws |
|---|---|
| `0000000000000000` | `e220a8397b1dcdaf` `6e789e6aa1b965f4` `06c45d188009454f` `f88bb8a8724c81ec` |
| `0000000000000001` | `910a2dec89025cc1` `beeb8da1658eec67` `f893a2eefb32555e` `71c18690ee42c90b` |
| `000000000000002a` | `bdd732262feb6e95` `28efe333b266f103` `47526757130f9f52` `581ce1ff0e4ae394` |
| `ffffffffffffffff` | `e4d971771b652c20` `e99ff867dbf682c9` `382ff84cb27281e9` `6d1db36ccba982d2` |
| `0123456789abcdef` | `157a3807a48faa9d` `d573529b34a1d093` `2f90b72e996dccbe` `a2d419334c4667ec` |

| Seed | n | below(n), in order | Draws taken |
|---|---|---|---|
| `000000000000002a` | 2 | 1 1 0 0 0 0 | 6 |
| `000000000000002a` | 3 | 1 1 0 0 1 0 | 6 |
| `0000000000000007` | 10 | 7 4 6 3 4 5 | 6 |
| `000000000000002a` | `8000000000000001` | `3dd732262feb6e94` `5e4431fa3c80db05` `4cf635ee9e9e2fa3` `1e54d738297f77ad` | 10 (six refused) |
| `0000000000000001` | 1 | 0 0 0 | 0 |

The fourth row is the one that refuses: for `n = 2^63 + 1` the threshold is `2^63 - 1`, and about half
of all draws are below it.

## 2. Actors and their steps

A deployment orders its actors, and the host numbers them in that order from 0: the kit's deployments
list their machines first, their posters after them and their invocation actors last, so a machine's
actor number is also the number a poster's input and an invocation actor name it by (its *session*). An actor is **runnable** when it has a step to take at the
present instant.

### 2.1 A machine

A machine's step is **one drive of the engine at the external-event budget one**: `tick` for a machine
with a scheduler, `step` for one without (ARCHITECTURE.md, "External-Event Budget": each invocation of
the main event loop takes at most one external event, `tick` runs the loop once per scheduled entry due
at its reading and once more at the end). So a step is the engine's own macrostep granularity, as each
engine's contract states it, and the same on every lane.

A machine is runnable when its inbox holds an input the host posted and the machine has not entered, or
its external or internal queue holds an event, or a scheduled entry is due at the present instant; a
machine whose run has ended is never runnable, and nothing of it is due.

What the door tells the host during a machine's step (the machine's inbox port, ADR 0147 D3) is
written with the step, in the order it was told (section 5): `Enter` for an input the inbox held that
entered the external queue (the host knows which: the inputs enter in the order the inbox took them),
`Own` for an event of the machine's own that entered it, and `End` when the step ended the machine's run.

### 2.2 A poster

A poster holds a list of inputs, each naming the session it is posted to, and posts them in order, each
in two steps, the operations `InboxService.tla` names (ADR 0178 D5):

- `Begin`: the post of the next input is invoked and is under way;
- `Post`: it is decided, taken or refused.

A poster is runnable until its last input is decided. A refused input is not posted again.

The decision has one or two **alternatives**, in this order:

1. the door: the host calls the machine's real door (`_inbox_post`), and the outcome is what it answers;
2. a refusal as `full` that the door did not give: offered only when the inbox has room (the inputs it
   holds are fewer than its capacity) and `InboxService.tla` allows the refusal (those inputs and the
   other posts to the same session under way reach the capacity). The host counts the refusal on the
   machine, as the door counts its own, and the poster is answered `full`.

Where the inbox holds its capacity the door refuses, and the second alternative is not offered: the
first already is that outcome. So a test sees every refusal a concurrent schedule of the real door can
give, and only those (ADR 0178 D5).

### 2.3 Time

All machines read one clock, the host's, which only the host moves (each C11 machine is started on
`sce_clock_following` of it; the Rust host starts each machine on `SceClock::Manual` at its own instant and
moves every machine's clock with its own by `follow_clock`). When no actor is runnable and an entry is due later, the clock moves to the
earliest due instant (next-event time advance, Law and Kelton). That is no choice: it is a step with one
alternative, written as a `time` entry. A script may move the clock to any instant after the present one
and no later than the earliest due instant.

### 2.4 A world call

A machine may call a seam (`<invoke type="sce:seam">`, `<sce:action>`) whose body runs over the seam's
**simulated world** (ADR 0178 D6): the world the seam's contracts describe, generated from the seam's
document beside its unit (`sce_build::seam_sim_world_file` writes `<seam>_sim_world.rs`). Each call the
body makes of that world during the machine's step is a choice within the step, of one of the answers the
call's postcondition admits:

- **The answers.** The world tries the call's result, if it has one, and then each field of the world
  state its postcondition names outside `old(...)`, in the order the document declares them. Each takes
  the values of its type the contract module tries (ADR 0170 D4): `false` then `true`; the integers of
  `IntValues` (`-1`, `0`, `1` and those the seam's initial values write, ascending) that the type
  holds; the byte strings over the bytes `0` and `1` no longer than 2 and the type's bound, shortest
  first and each length in the order of its bytes; the texts whose UTF-8 bytes are such a byte string
  with no zero byte, in the same order, since the module explores a text as the byte string of its bytes
  and no text holds U+0000 (ADR 0087, section 2.3); for a fixed array, one such value in every element;
  every variant of an enumeration, in the order its document declares them. After those come the call's
  parameters of the same type and then the field's value before the call, each not among them yet. A
  result that is a handle is a new one, numbered from 0 by the calls that gave one before it; an optional
  handle is none, then a new one. The combinations are tried in that order, the result outermost, and the
  answers are those for which the postcondition holds, in the order tried.
- **The choice.** Under a seed, `below(number of answers)`, after the draws that chose the step (section
  3) and in the order the calls are made. Under a script, the answer the script names (section 6).
- **The entry.** Each call is written as a `world_call` entry after the machine's own entry, in the order
  the calls were made (section 7). Its `args` is the answer: `result` first when the call has one, then
  the fields in the order above, each with its value after the call; a boolean and an integer as JSON
  writes them, a byte string as its bytes in lowercase hexadecimal, two digits each, a text as a JSON
  string (section 7), a variant by the name
  its document gives it, a handle as its number and a none as `null`.

A call whose requirement does not hold, or whose postcondition no combination satisfies, stops the world:
it is a fault of the body or of the contract, not a choice. A machine's start is no step and no entry is
written of it, so a host refuses a machine whose start calls a simulated world.

How a seam's document and body are written and proved, and how a host gives a machine the checked caller of a
body over the simulated world, is in `docs/SCE_SEAMS.md` (sections 2, 5 and 8).

### 2.5 A host invocation

A machine's `<invoke>` of a type the host serves it runs until an **invocation actor** ends it. The
actor ends the invocations of one type of one machine (its session), each with one of the completions it
holds: `done` or `failed`, with the `_event.data` the ending carries. It is runnable while its machine's
run has not ended and the machine runs an invocation of its type: one the host's invoker was told the
start of and not the cancel.

Its step has an alternative for each invocation it may end with each of its completions: of `C`
completions, in the order the deployment lists them, alternative `a` ends the invocation `a / C`, in the
order they started, with the completion `a mod C`. The host ends it on the machine (`done.invoke.<id>` or
`error.invoke.<id>` on its external queue), and what the machine's door tells meanwhile is written with
the step, as section 2.1 says of a machine's: an input the inbox held that entered before the ending, as
`Enter`, and the ending, as `Own`. The machine takes the event in a step of its own; the invocation
actor's step is none of the machine's steps in a row (section 5).

## 3. A step: which actor, then which alternative

Each step is chosen in two parts, and the draws are taken in this order:

1. **Which actor.** The runnable actors, in actor order. Under `uniform`: the actor at
   `below(number of runnable actors)` (no draw when one is runnable). Under `pct`: the runnable actor
   with the highest priority (section 4), and no draw.
2. **Which alternative of that actor.** `below(number of its alternatives)` under either strategy (no
   draw when it has one).

The first part is the scheduling choice (ADR 0178 D2's first two rows); the second is the choice of what
the step does where its promise leaves one (D2's later rows; here the door's `full` and the ending of
an invocation). PCT is defined over the first (Burckhardt et al. 2010 prioritize threads); the second is
drawn uniformly under both. The answers of a machine step's world calls are drawn after both, within the
step (section 2.4).

A `time` step draws nothing.

## 4. The strategies

### 4.1 uniform

As section 3 says. It carries no guarantee of finding anything (ADR 0178 D9).

### 4.2 pct(d, k)

Probabilistic concurrency testing (Burckhardt, Kothari, Musuvathi and Nagarakatte, *A Randomized
Scheduler with Probabilistic Guarantees of Finding Bugs*, ASPLOS 2010, Algorithm 1), with `n` the number
of actors of the deployment, `d >= 1` the depth and `k >= 1` the bound on steps the change points are
drawn from:

1. **Priorities.** Start from `order[a] = a` for every actor `a` in `0..n-1`, and shuffle it with the
   Fisher-Yates shuffle (Knuth, *TAOCP* vol. 2, section 3.4.2, Algorithm P; Durstenfeld 1964): for `i`
   from `n-1` down to 1, `j = below(i + 1)`, swap `order[i]` and `order[j]`. Actor `a`'s priority is
   `d + order[a]`: the values `d` to `d + n - 1`, each once.
2. **Change points.** For `i` from 1 to `d - 1`: `k_i = 1 + below(k)`.
3. **The run.** Each step runs the runnable actor of highest priority (section 3). After the step that
   brings the count of actor steps (`time` steps are not counted) to `s`, for each `i` from 1 to `d - 1`
   in order with `k_i = s`, the priority of the actor that took the step becomes `d - i`.

Both draws of steps 1 and 2 are taken before the run's first step, in that order. The priorities never
tie: the initial ones are distinct, and each `d - i` is given once and is below every initial one.

**Not checked against the paper's text for this record** (ADR 0178, "Sources"): that Algorithm 1 is the
above to the letter, and the exact form of its bound. The kit fixes what every lane computes either way.

| Seed | n | d | k | Priorities by actor | Change points | Draws taken |
|---|---|---|---|---|---|---|
| `0000000000000007` | 4 | 3 | 16 | 4 5 3 6 | 12 11 | 5 |
| `000000000000002a` | 5 | 4 | 100 | 5 6 4 8 7 | 51 63 26 | 7 |
| `0000000000000000` | 2 | 1 | 10 | 1 2 | none | 1 |

## 5. A run, and how it ends

Before each step the host, in this order:

1. **A loop.** For each machine in actor order: if it is not runnable, the steps it has taken since it was
   last not runnable are set to none; if it is runnable and has taken `machine_steps` of them (default
   10000, the `PUMP_LIMIT` of the Rust world), the run ends as a `loop` of that machine (ADR 0178 D4).
2. **Quiescence.** No actor runnable, no entry due, and (for a script) no entry of the script left: the
   run ends `quiescent`.
3. **A named bound.** The count of actor steps has reached `steps`, or the count of entries `entries`:
   the run ends at that `bound`, which a verdict names and is neither a pass nor a failure. A machine
   step that made world calls writes an entry of each after its own (section 2.4), so a run may end with
   more entries than `entries`: the bound is read before a step.
4. **A script.** No entry of the script left: the run ends at `script_end`. Otherwise the entry is checked
   against what is offered (section 6) and taken, or the run ends `refused`; a `time` entry past
   `time_ms` ends the run at that bound.
5. **A seed.** No actor runnable: the clock moves to the earliest due instant, unless it is past
   `time_ms`, where the run ends at that bound. Otherwise section 3 chooses the step.

A bound of 0 is no bound. A machine step, or an invocation actor's, that tells the host more than the host has room to hold
(`SCE_SIM_MAX_TOLD` in the C11 host, `TOLD_ROOM` or the room `Host::with_told_room` names in the Rust host;
a lane names its own) ends the run at the bound `told`, with that limit; the step is counted and not written,
since its entry would be incomplete. A machine that reads the wall clock ends the run as `wall_clock`: the
host's link-time clock is a trap that writes the end of the schedule and stops the process (ADR 0178 D4). A
host whose machines cannot read it, as the Rust host's cannot, since the host sets each machine's clock
before the machine starts, never ends so.

## 6. A script

A script is a schedule (section 7) whose `entries` the host replays; its header and its `end` are not
read, and an entry's `offered` and `told` are written by the host and not read. Each entry must be
offered where it stands, or the run ends `refused`, naming the entry by its index and why:

| Why | The entry |
|---|---|
| `no_such_actor` | names an actor the deployment does not have, or one of another kind than its own (a machine step of a poster) |
| `actor_not_runnable` | names an actor that has no step to take |
| `action_not_offered` | names an action, a session, an input or a door the actor's next step is not, or a kind of choice the deployment offers none of (a link where it has no link); a world call where no machine step made one, or of another machine, module or call than the one the step made, or another entry where the step made a call; the ending of an invocation the machine does not run, or of another session or type than the actor's |
| `outcome_not_offered` | decides a post with an outcome no alternative gives there: `taken` where the inbox holds its capacity, `full` where the promise does not allow it, or a reason the door never gives; answers a world call with an answer its postcondition does not admit; ends an invocation with a completion the actor does not hold |
| `time_not_offered` | moves the clock while an actor is runnable, or to an instant not after the present one or past the earliest due one, or where nothing is due |

A replay draws nothing. The world calls a machine's step makes are answered by the `world_call` entries
that follow the machine's entry, one for each call in the order the calls are made, and the answer is the
one whose `args` is the entry's as a JSON value (the order of its members aside). A refusal there, or the
end of the script before a call is answered, ends the run `refused` naming the entry where the answer was
looked for, or at `script_end`: the step is taken and counted, and neither it nor its calls are written.

The schedule of a run under a seed, replayed under the run's bounds, is written again entry for entry,
and each machine takes the same steps. Only two things differ. The strategy is `script`. And the end is
written again where it is `quiescent`, a `loop`, or the bound `steps` or `entries`, each of which the
replay meets at the same entry and before it reads the script. Any other end is reached as `script_end`:

- a `time_ms` bound, since under a script the clock may move to any instant up to the earliest due one,
  which the bound does not exclude;
- the bound `told`, whose step was not written;
- `wall_clock`, whose step was not written either.

The conformance kit holds every host to this for each run it gives a seed.

## 7. The schedule: `sce-sim-schedule.v1`

Every run writes its schedule, from a seed or a script, through a writer the caller gives, as it goes:
the header before the first step, each entry once its step is over, the end last. Its shape is
`schemas/sce-sim-schedule.v1.schema.json`; its **text** is laid out as below on every lane, so two
lanes' schedules of one run are the same bytes (the conformance kit compares them so), and two runs of
one seed differ, line for line, only where they do.

```
{
  "format": "sce-sim-schedule",
  "version": 1,
  "deployment": "<deployment id>",
  "strategy": <strategy>,
  "entries": [
    <entry>,
    <entry>
  ],
  "end": <end>
}
```

Every line ends with a line feed, the last one too. A run with no entry writes `  "entries": [],` on one
line. Inside a strategy, an entry and an end, members are separated by `, `, a name from its value by
`: `, the elements of an array by `, `; an empty object is `{}` and an empty array `[]`; numbers are
written in decimal without sign, exponent or leading zero; strings are escaped as the saved state's JSON
writer escapes them (ARCHITECTURE.md, "JSON Text (Single Source of Truth)"). The members are in the
order written here.

**Strategy.**
`{"kind": "uniform", "seed": "<16 hex>"}`, `{"kind": "pct", "seed": "<16 hex>", "depth": d, "steps": k}`,
or `{"kind": "script"}`.

**Entries**, one per step and one per world call a machine's step made, each naming its kind, its actor,
the promise or contract module whose action it is, the action and its arguments (ADR 0178 D2), and how
many it was chosen among: `offered.actors`, the runnable actors (0 for time, 1 for a world call, which is
no choice of actor), and `offered.alternatives`, the chosen actor's alternatives (for a world call, its
answers).

| Kind | Members |
|---|---|
| `machine` | `{"kind": "machine", "actor": a, "module": "AppendixD", "action": "Macrostep", "args": {}, "offered": {...}, "told": [...]}`, each told `{"action": "Enter", "input": i}`, `{"action": "Own"}` or `{"action": "End"}` |
| `door` | `{"kind": "door", "actor": a, "module": "InboxService", "action": "Begin", "args": {"session": s, "input": i, "door": "handle"}, "offered": {...}}`; a `Post` adds `"outcome": "taken"`, or `"outcome": "refused", "reason": "full"` (`ended` and `unknown` are the promise's other reasons, which a post through a handle to a runtime that never closes does not give) |
| `time` | `{"kind": "time", "action": "Advance", "args": {"to_ms": t}, "offered": {"actors": 0, "alternatives": 1}}`: the clock is the host's own, no actor's and no module's |
| `world_call` | `{"kind": "world_call", "actor": a, "module": "<contract module>", "action": "<call>", "args": {<answer>}, "offered": {"actors": 1, "alternatives": n}}`, after the entry of the machine `a`'s step that made the call (section 2.4): the module is the seam's contract module (`Latch` of the seam `latch`), the action the call's name in its document |
| `host_invocation` | `{"kind": "host_invocation", "actor": a, "module": "HostInvocation", "action": "Complete", "args": {"session": s, "type": "<type>", "invoke": "<id>", "data": "<_event.data>"}, "offered": {...}, "told": [...]}`, or `"Fail"` for a failure (section 2.5); told as a machine step's |
| `link`, `mesh`, `upcall` | `{"kind": ..., "actor": a, "module": "<module>", "action": "<action>", "args": {...}, "offered": {...}}`: the rows of ADR 0178 D2 whose hosts come in its later order steps; their modules, actions and arguments are fixed when each lands, and no host writes them yet |

**End.** `{"reason": "quiescent"}`, `{"reason": "bound", "bound": "steps" | "entries" | "time_ms", "limit": n}`,
`{"reason": "loop", "actor": a, "steps": n}`, `{"reason": "refused", "entry": e, "why": "<why>"}`,
`{"reason": "script_end"}` or `{"reason": "wall_clock"}`.

## 8. The door read against its promise

A schedule's `door` entries and the `told` of its `machine` and `host_invocation` entries are, in order, a behaviour of
`docs/formal/InboxService.tla` (ADR 0178 D7): `docs/formal/sim_schedule_inbox_service.json` maps each to
the promise's action (`Begin`, `Post`, `Enter`, `Own`, `End`) and to the operation of an inbox history
(`tests/forge/conformance/inbox_history.schema.json`) that `sce-codegen check-inbox-history` judges. The
mapping is the data the judge reads a schedule through: `sce-codegen formal schedules --deployments <file>
<schedule>...` reads each schedule so, against the deployment it ran as a deployments file in the kit's form lists
it, and refuses one whose door is not a behaviour of the promise as `formal/schedule-not-a-behaviour` (ADR 0178,
amendments A12 and A22). A run that ends `quiescent` is read as a whole run, every input a post took entered; a
run that ends otherwise was cut short, and is read as the start of a run, which may end holding inputs it took.

A `world_call` entry is no action of the promise, and the mapping passes over it.

The told `Enter` of the promise may take several inputs at once, and a machine's step tells each input it took as
an `Enter` of its own, in the order they entered: a run of them is one `Enter` of the promise.
