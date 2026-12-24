# ADR 0196 — A landing judges the checks that finish in two minutes, and hosted CI audits every gate that builds

- Status: Accepted (2026-12-07), on the owner's instruction "pre-push 가 너무 무거운거 아니야? 무거운건 전부 ci로
  옮겨" (isn't pre-push too heavy? move every heavy one to CI), under the standing rule: the most long-term correct,
  textbook structure, recommended and decided.
- Amends: ADR 0160 D1 and D2 (which gates a landing judges, and the ceiling that says so). D3 to D7 stand.
- Related: ADR 0120 (a landing is judged by every gate its change reaches), bx RFC 0024 (the landing queue),
  bx RFC 0084 (a verdict reused by what it read).

## Context

ADR 0160 priced a landing's judgment as a makespan, `judgment_seconds`, held it to `PUSH_BUDGET_S` = 300, and on
that model brought `clippy`, `ecma262-lowered-kotlin` and `w3c-go` back into the landing beside
`nl-ir-closure`: 815s of gates, 295s judged.

The queue's own record (`bx --land-queue --stats`, 2026-12-07, 143 landings) reads otherwise: a round takes a
median 987s, an item waits a median 2,094s to land and 15,776s at the 90th percentile. Four units carry the
judgment, and each is a build the landing seat pays and a developer's tree does not:

| gate | where the queue judges it | warm |
|---|---|---|
| `clippy` | 260s (1,621s once) | 82s |
| `ecma262-lowered-kotlin` | 187s | 11s |
| `w3c-go` | 143s | 10s |
| `nl-ir-closure` | 117s | 1.3s |

Every other gate a landing judged costs 32s or less there. D4 and D5 of ADR 0160, the warm seat and the reuse of
a verdict by what it read, are what would bring the four down, and both are bx's work still open (bx-94).
Meanwhile every item pays for them, and a round of sessions waits on each.

## Decision

**D1. A landing judges the checks that finish in two minutes.** `PUSH_BUDGET_S` is 120. The rule that derives
the set is unchanged: take the most expensive gate still judged until the judgment fits. Against 120 that moves
exactly the four gates above to `ci_only` and leaves a judgment of 67s (104s of gates; `nostd-mcu` 32s the
longest unit).

**D2. A gate that builds is audited after landing.** Each of the four runs on hosted CI's run of every push of
main its workflow selects (`clippy-check.yml`, `ecma262-lowered-kotlin.yml`, `w3c-tests.yml`,
`nl-ir-closure.yml`), and `--ci-owed` names it for the change at hand. A red there is repaid by a follow-up
commit, the trade of 2026-11-25 ("before landing, only fast, deterministic tests that finish in a few minutes; no
automatic revert"). A session that wants a verdict before landing runs `scripts/gate <slug>` through bx.

**D3. What stays is what a follow-up cannot repay.** `formal-isolation` stays, and with it the generator build
it runs: it judges how the commits of a change are cut (ADR 0115, D11), and a landed history is not edited by a
later commit. The rest are checks of the tree that build nothing.

**D4. The way back is ADR 0160's.** A gate returns to the landing when its cost where the queue judges it fits
the ceiling: when bx's warm seat and verdict reuse (ADR 0160 D4, D5) bring it down, re-read `timings.tsv`
(ADR 0160 D3) and the greedy rule decides. The ceiling is the owner's number and is not raised to let one in.

## Consequences

- A lint error or a Go, Kotlin or closure-ledger failure can reach main and stay red until the follow-up lands,
  as on 2026-11-20 (item 290, red until 298). The next round's first act is to read hosted CI's run of main.
- The self-test's budget cases follow the ceiling: `budget_is_not_exceeded` holds 67s to 120s, and the recorded
  fast run that guards the pace clamp is judged against the table it was refused under (`55620099a7`), since
  today's table no longer holds enough of its gates to estimate a pace.

## Alternatives considered

- **Keep the four and wait for bx's warm seat.** Correct once it lands; until then every item pays 987s a round
  for checks whose red a follow-up repays.
- **Judge nothing before landing.** ADR 0160 refused it for the reason that still holds: a broken tree, an
  unregenerated file or a mis-cut commit lands and every session builds on it. The checks that stay are those.

## Amendment, 2026-12-08: the landing push reads the judgment it follows

The integrator judges a candidate by running the pre-push hook for the landing push's own line, and then pushes,
which runs the hook again. Measured over the items landed on 2026-12-08, the second run was the larger part of a
landing: item 820 was judged in 303s and pushed in 1064s, item 816 in 311s and 532s, item 813 in 1012s and 3315s.
No unit of the judgment was kept for the push to read (four are keyed by the whole tree and one reads the
network), so each was measured a second time while the connection to the remote stayed open.

bx has named the lines its judgment passed since 2026-11-14 (`BX_LAND_PRE_PUSH_VERDICT`, bx RFC 0024, 3.6 and
4.6a); this repository's hook did not read them. It does now (`prepush_drop_judged_refs` in
`tools/git-hooks/prepush-gates.sh`): a pushed line whose commit, remote ref and remote value are a line of that
file runs no gate again. The checks of what a push publishes (terms, identities, the consumer guide) still walk
every line, a target that moved matches no line and is judged as any push, and `PREPUSH_FULL=1` runs every gate
whatever the file names. `tools/git-hooks/test-prepush-gates.sh` holds the ten cases.

This is not a kept verdict (bx RFC 0020) and does not replace declaring a gate's inputs: a kept pass spares the
judgment of an unchanged tree, and this spares only the second run of a judgment just made.

## Amendment, 2026-12-23: the set a session runs before it lands, and the goldens the queue judges

**The pre-land set.** A session that submits a change ran four or five bx jobs of its own first: a cargo check,
a workspace clippy, a named test or two, a regeneration. Each was a command bx keys on nothing the queue reads, so
the queue judged the change again from the start and none of them spared it a unit. The session now runs one check
set, `bx --checks prepush -- bash scripts/gate --plan --pre-land origin/main..HEAD`: every gate the change
reaches (from the merge base of the two ends to the tip), the `ci_only` ones among them, `clippy` above all,
less what the fleet cannot run, which the plan names. Every unit is planned as a landing's (`--landing`, the argv
a landing's judgment gives it), so a unit both run has one key and the queue keeps the pass the session's run made
(bx RFC 0083). Hosted CI audits after landing as D2 says. The registry's
`a-pre-land-plan-is-the-landing's-and-what-it-owes` holds it.

**The goldens are judged by the queue.** The goldens of tests/forge/expected are the oracles `forge_conformance`
judges the generator by. ADR 0097 (the amendment of 2026-12-17) took `regen-forge-goldens` out of the derive,
rightly: a golden the queue wrote would be one no review read. But the test that reads them runs only inside
`workspace-tests`, which is `ci_only`, so the queue neither wrote the goldens nor read them: a golden the
generator no longer writes could land, and only hosted CI's audit after landing would find it. The gate
`forge-goldens` runs that test without `UPDATE_GOLDEN`. Its trigger, and its key, is what bx.toml declares the action reads and writes
(`oracles_written_by`, read from bx.toml on every call, so the action's list is the one list), the test file,
the Gradle build of the Kotlin jar the test compiles against, and the trees `regen-trees` writes that it
compiles. So it costs a landing only when the change reaches the generator or the goldens. Its key holds beside
them, and its trigger does not, what cargo looks for and lists in every member to load the workspace, derived from
the gate's script (`cargo_run_by`): an edit of it moves no golden, and without it the unit is no verdict in the
copy bx runs it in.

It does not fit D1's ceiling: the action took 374 s of every landing that reached the generator, and the gate
runs the same test. It is the one gate judged over the ceiling (`judged_over_ceiling`), by this decision: a
golden the generator no longer writes is a red on main that every landing after it is judged on, and a
follow-up commit repays it only after a round of landings has met it. The budget holds every other gate a push
can select, and the self-test holds a gate judged over the ceiling to be judged by a landing, to keep its pass
and to be keyed on what it reads. D4 stands for every other gate. Its `cost_s` is the action's figure until
its first run reads its own.

**A document is inert by rule.** `docs/**/*.md` is inert unless a trigger names it, in place of a list of
documents named one by one. Two documents added since the list was written were unclassified, and an edit of
either bought rule 1's answer, every gate a landing can run. A document a judged gate reads selects that gate
through its trigger, and the registry's `a-document-a-judged-gate-reads-selects-it` derives what each judged
gate reads (its script's values, its cargo commands' compiled and opened files) and refuses a document its
trigger does not select. A file of another kind under `docs/` stays unknown and still buys rule 1.

## Amendment, 2026-12-24: two gates over the ceiling leave the landing

D1's rule was run again on what the queue's judgments took, as D4 asks, read from bx's `timings.tsv` for the units of
the set `prepush` (the last ten runs of each; seconds):

| gate | declared | median | the ten runs |
|---|---|---|---|
| `formal-parse` | 60, a guess of 2026-12-09 | 620 | 527 2226 2058 1903 231 179 308 647 592 1951 |
| `nostd-mcu` | 32, read 2026-11-28 | 221 | 20 192 214 227 188 212 420 349 457 608 |

Either alone exceeds what a unit may take under a ceiling of 120s, so the rule moves both to `ci_only`:
`formal-models.yml` and `sce-rust-runtime-no-std.yml` audit them on the pushes of main their filters select. What a
landing judges under the ceiling is then 72s of gates, a judgment of 60s as the model prices it, and `forge-goldens`
beside it, judged over the ceiling where the change reaches it. D3 stands: `formal-isolation` stays.

The guess stood for fifteen days because the self-test holds the declared costs to the ceiling and nothing holds a
declared cost to the queue's record. A guess is counted (`UNMEASURED_COST_CEILING`), and nothing asks for its
measurement once the unit has run.

What is given up is what D2 gives up for every gate that builds: a module SANY or Apalache's type checker refuses, or a
machine that outgrows its footprint, can reach main and is red there until a follow-up lands.
