# ADR 0217 — A formal judge decides by a count of work and by the codes a tool gives, never by a clock or by its prose

- Status: Accepted (2026-12-10, on the owner's instruction: "flaky outcomes must be structurally impossible").
- Date: 2026-12-10
- Scope: `sce-build/src/formal/tlaps.rs` (the judge of theorems), `sce-build/src/formal/ending.rs` and
  `sce-build/src/formal/mod.rs` (the guard on a run's wall clock), `sce-build/src/formal/tlc.rs` and the readers of
  what TLC printed (`behaviour.rs`, `models.rs`, `verdicts.rs`, `traces.rs`), the code `formal/tool-undecided`, and
  the TLAPS result of `schemas/sce-discharge-record.v1.schema.json`.
- Related: docs/adr/0146 (the formal judges and their codes), docs/adr/0179 (the judge of theorems, D4 and D5).
- Amended by: ADR 0221 (2026-12-10): a theorem may declare its bound of z3's work in its manifest entry, which the
  skeleton prints as `USE SMTT("rN"), Zenon` in every module it writes; the bound is still declared in the proof, in
  tlapm's syntax, and reaches z3 by D2's one path.
- Amended by: ADR 0179 (2026-12-11, "Amended 2026-12-11: step 5 on the judges of ADRs 0217, 0220 and 0221"): a
  line of an obligation not proved, failed or undecided, names every back end tlapm tried, why each gave up and the time
  each was given and used, which no discharge record keeps; a run of tlapm a signal ended is told by `signals::named`,
  whether it printed that it ran out of memory, and the last lines it printed outside the toolbox's messages.
- Amended by: ADR 0146 (2026-12-18): undecided leaves through exit 17, where it shared 15 with a tool that is missing.

## Context

A consumer's obligation (G5' of a step of its transport's proof) failed at `--stretch 5`. Seven runs of it each
spent exactly 27,816,998 units of z3's resource count, and took from 44 to 143 seconds. The proof was the same on
every run, and so was the work z3 did; only the machine's load moved, and the verdict moved with it. A verdict read
off a clock is a verdict about the machine.

TLC's verdicts had the same weakness in another place. The judge read them out of TLC's prose with patterns: "Invariant
X is violated", "Temporal properties were violated", "Successor state is not completely specified by the next-state
action". TLC 1.8 reworded some of them ("Action property X is violated.", and the next-state message names the
action), and a rewording is enough to change what the judge answers about an unchanged model.

## Decision

### D1. What decides a verdict is a count or a code

A verdict depends only on the inputs and the pinned tools: the work a solver did against a bound declared in advance,
and the exit status and message codes a tool gives. The wall clock and the wording of a message never decide one.
Where a tool gives a fact only as prose (D6), the judge reads that prose against the pinned tool's own template and
says in the code that it does.

### D2. z3 is bounded by its rlimit, declared in tlapm's own syntax

The pinned tlapm (8759f9cb, its issue 281) already has the deterministic budget: `SMTT("rN")` (also `Z3T("rN")`)
gives z3 `N` times 3,000,000 resource units. tlapm's `Prep.compute_meth` reads the string `"rN"` as such a budget
(`parse_rlimit`, `Method.rlimit_base` = 3,000,000, capped at `Method.max_rlimit` = 0xFFFFFFFF), sets the method's
wall-clock timeout to infinity, and turns off its own watchdog of the obligation's processing (`Util.run_with_timeout`
is skipped when `Method.smt_rlimit` is set). `gen_smt_solve` writes `(set-option :rlimit N)` into the obligation's
SMT file, under the header `;; Proof obligation #<id>` that `Smtlib.pp_print_obligation` writes with the same number
the toolbox messages give. `USE SMTT("r10")` gives the budget to every obligation of the module it is written in (an
`EXTENDS` does not carry it), `BY SMTT("r2")` to one step. That syntax is the declaration: the manifest declares no
bound of its own.

An obligation whose proof declares none is given the judge's `DEFAULT_RLIMIT`, 10 units, through tlapm's own path
for an SMT solver: `--solver` names the judge's command, which runs the z3 tlapm's build carries
(`lib/tlapm/backends/bin/z3`; tlapm runs a command given by `--solver` with no search path of its own) with tlapm's
options for z3 (`Params.z3`: `-smt2 -v:0 AUTO_CONFIG=false smt.MBQI=true`), with `rlimit=` set to the obligation's
declared budget where the file carries one and to the default otherwise, and with `-st`. So every obligation sent to
the default SMT solver is bounded by a count, declared or not. The default was preferred to refusing an obligation
that declares none: a refusal would make every proof restate the default, and the default is as deterministic as a
declared bound. The bound is part of every discharge key.

tlapm reads no statistic of z3, so the judge's command writes the bound and z3's statistics into a file named by the
obligation's number, in the run's own directory, and gives z3's answer and status to tlapm unchanged. The judge reads
each obligation's `:rlimit-count` back from there, reports the proved obligation z3 came nearest its bound on as the
module's margin (`z3's most work 27816998 of 30000000 (92%, line 115)`), names the count beside a failure, and keeps
`rlimit` and `rlimit_count` of each obligation in its discharge record.

### D3. The wall clock is a guard, and what it ends is undecided

Each tlapm process runs under a wall-clock guard (`--guard`, 4 hours by default, at most a week), far past what a
module's proof takes: it ends a run that would never end, and no other. A run the guard ends, with every process it
started, is undecided as a whole. tlapm's own timeouts are stretched (`--stretch`) so far that even a timeout of a
hundredth of a second a proof might name outlasts the guard. An obligation tlapm still reports failed for a clock
(reason `timeout` or `internal timeout`) is undecided too. Undecided is the code `formal/tool-undecided`, exit 17:
the judge could not decide, which is no verdict about the manifest. A failure no clock decided is still
`formal/proof-incomplete`, and it is reported first: an undecided module never hides a refuted one. The run without a
part passes on a failure no clock decided, and is undecided where a clock ended its only failures.

### D4. Every back end, and how it is bounded

| Back end | Bound | Treatment |
|---|---|---|
| z3 as tlapm's SMT solver (`smt`, the default, `SMTT`) | `rlimit`, declared (`SMTT("rN")`) or the judge's default | decided by its count |
| z3 named by a proof (`Z3`, `Z3T`) | `rlimit` where the proof gives `Z3T("rN")`; tlapm's own z3 command otherwise, which `--solver` does not replace | with `rN`, decided by its count; without, only the guard bounds it, and what a clock ends is undecided; its work is not measured |
| Zenon | its count of proof steps (`-max-step`, 10,000 by default) and the size of its heap (`-max-size`); tlapm passes `-max-time 1d` of CPU time | decided by its counts; a CPU day is past the guard |
| LS4 (`PTL`) | a decision procedure for propositional temporal logic, which ends on every input | decided |
| Isabelle (`auto`, `blast`, `force`) | no count bounds a tactic | out of the default methods, which are `smt,zenon`; tried only where a proof names it, and only the guard bounds it; what a clock ends is undecided |

### D5. TLC is read by its exit status and its message codes

TLC runs with `-tool`, in which every message it prints is framed as `@!@!@STARTMSG <code>:<class> @!@!@`, its text,
and `@!@!@ENDMSG <code> @!@!@`. The judge reads the frames into messages and decides by the code, with the codes of the
pinned TLC (932d35ec2b9f, `tlc2.output.EC`): 2110 an invariant violated, 2107 one violated by an initial state, 2112
an action property violated, 2116 a temporal property violated, 2108 a property violated by an initial state, 2109 a
successor state not completely specified, 2114 a deadlock, 2193 no error found, 2199 the counts of states, 2194 the
depth of the search, 2216 to 2218 and 2122 the states of a behaviour, 1001 to 1003 TLC out of memory. The exit status
says which class of answer TLC gave (0, 10 to 14, 75 to 77, 150 to 153, 255). The names a message carries (the
invariant, the action, the variables) are read as parameters of the pinned TLC's template of that message
(`tlc2.output.MP`); a message whose text does not fit its template gives no reading, which the judge reports as no
verdict, and never as another verdict. A rewording between releases changes no code, so it changes no verdict; a
release that moves a code is a new pin and a new reading.

### D6. Where no code exists, the prose is read and the code says so

SANY, run alone to parse a model, prints no message codes; its report is read as prose, against the pinned SANY's
words. The Java virtual machine's own `OutOfMemoryError`, thrown past TLC's handler, has no code either, and is read
by that name beside codes 1001 to 1003. Each place says in the code that it reads prose because the tool gives no
code.

## Consequences

- A verdict of the judge of theorems is reproduced by any machine with the pinned tools: the counts are the same, so
  the outcome is. A slow machine answers later, or, past the guard, answers undecided (exit 17); it never answers no.
- The report of each module carries its margin, so a proof that comes near its bound is seen before it fails.
- A discharge record keeps each obligation's bound and count; `READER` moved to 2, so the records of the reader before
  are read as none and the modules proved again.
- A proof that needs Isabelle, or names z3 without `rN`, is bounded only by the guard: it can be undecided, never
  flaky. Writing `rN`, or a step z3 or Zenon can close, makes it decided.
- TLC's prose can change between pins without moving a verdict; a change of a message's code or of its template's
  parameters is found by the tests of the reader at the new pin.

## Alternatives rejected

- A longer timeout, or `--stretch` raised until the consumer's runs passed: the verdict still depends on the machine,
  only less often.
- A bound declared in the models manifest beside the theorem: tlapm already has the declaration, in the proof where
  the obligation is, and a second spelling of the same bound could disagree with it. (ADR 0221 D3: a theorem's
  budget in the manifest is no such bound, for the judge never reads it beside the proof; the skeleton prints it into
  the proof, in this spelling, since the generated modules are written from the manifest and never edited.)
- Refusing an obligation that declares no bound: every proof would repeat the default, which bounds it as well.
- Matching TLC's prose with looser patterns: a looser pattern still breaks on the next rewording, and can match a
  message it was not written for.
