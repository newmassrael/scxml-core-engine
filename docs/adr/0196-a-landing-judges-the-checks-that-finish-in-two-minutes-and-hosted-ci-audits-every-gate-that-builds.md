# ADR 0196 — A landing judges the checks that finish in two minutes, and hosted CI audits every gate that builds

- Status: Accepted (2026-12-07), on the owner's instruction "pre-push 가 너무 무거운거 아니야? 무거운건 전부 ci로
  옮겨" (isn't pre-push too heavy? move every heavy one to CI), under the standing rule: the most long-term correct,
  textbook structure, recommended and decided.
- Amends: ADR 0160 D1 and D2 (which gates a landing judges, and the ceiling that says so). D3 to D7 stand.
- Related: ADR 0120 (a landing is judged by every gate its change reaches), ADR 0097 (the trees the landing queue
  derives), bx RFC 0024 (the landing queue), bx RFC 0084 (a verdict reused by what it read).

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

## Amendment, 2026-12-25: the landing judges that the workspace compiles, and no session does before it

Commits that apply to one another cleanly need not compile together. On 2026-12-10 a stack of commits git merged
without a conflict held 15 compile errors, one side calling what the other had renamed. Since then a session has
compiled the whole Rust workspace on its stack before it submitted it. Measured 2026-12-25 from bx's job records of
the workstation the stacks are submitted from, over the thirteen such compiles that ran to an end since 2026-12-24:

| | median | longest |
|---|---|---|
| the queue wait and the run | 22 min | 65 min |
| the run alone | 15 min | 38 min |

All thirteen ended 0. A landing takes about 53 minutes, and the step ran before it and not beside it, so at its median
it put two fifths again on each (22 of 53). And it judged a tree nobody lands: the submitted branch without the trees
the queue derives (ADR 0097), on a main that can have moved by the time the queue takes the item. A crate that
compiles against a committed tree the change moves, as `sce-rust-mesh` does against the Rust runtime's error
reasons, does not compile there until the tree is regenerated by hand: a red no commit made.

**The queue asks it, once, of the candidate it lands.** The gate `workspace-compiles` runs `cargo check --workspace
--all-targets` after the derive, with the features the gate `clippy` lints with: the list is written once, in
`scripts/lib/workspace_features.sh`, and both scripts source it. A rustc warning fails it, as it fails every build of
a gate (ADR 0053). It does not fit D1's ceiling and is judged over it (`judged_over_ceiling`), the second gate that
is, beside `forge-goldens`: a main that does not compile stops every branch and every lane built on it, and no
follow-up commit repays that cheaply.

Its `cost_s` is 641, the seconds one run of the gate's unit took on 2026-12-25. It held eight cores and used 4.7 of
them on average, in a target directory of its own and with every file it opened followed, which costs something; the
1,064 s it had waited for a place are not in the figure. At its peak it needed 14.3 GiB, and its `peak_gb` is 18, that
with the quarter bx asks above it. What it adds to a landing is what it takes beyond the longest unit beside it. On the
landing of item 1027, the same day, `forge-goldens` took 413 s, so this unit, started with that one, would have ended
228 s after it, and later by as long as it waited for a place.

**Lint stays with hosted CI.** D2 stands for `clippy`: what it finds beyond the compile stops nobody, and a
follow-up commit repays it.

**Its trigger and its key are derived, and name no crate.** A command with `--workspace` is a command on every member
the root manifest lists, so what the gate reads is read off the manifests, the sources and the build scripts on every
call: of each member its targets, tests, examples and benches among them; each file one compiles in by path; its path
dependencies; and its build script with what that reads, the tree manifests it has written, the documents their
generations are given, the documents those name, and the files the libraries it links join by name to a path among
these. A document therefore selects the gate only where a crate compiles it in or a build script reads it. A build
script the derivation cannot read makes the key the whole tree, and the registry's self-test names the crate. The
derivation was held to the action cache's record of 1,538 runs of the generator for Rust (the W3C, integration and
static-datamodel trees), and gives each of the 1,288 tracked files they read. The run of the gate above looked at 8,204
files and directories of the tree, and one was not given: an oracle of the conformance harness, which `sce-build` names
and the build script that calls it does not. The rule on the libraries a build script links is from that read. A read
the derivation misses is no pass: bx runs the unit in a copy of its inputs and calls the run not measured.

What is given up: an error is found after the derive, which on item 1027 ended about 22 minutes into the landing, and
by the end of this unit, 11 minutes later if it waits for no place. That is up to about 33 minutes into the landing,
where a session's own compile would have said it in about 22, before the landing began. None of the thirteen found one.
A session that expects one compiles the crates it changed, or runs the pre-land set of the amendment of 2026-12-23,
whose units the queue keeps; it owes no compile of the workspace.

## Amendment, 2026-12-25: a landing runs the generator's build for a gate that uses the program, and for nothing else

On the landing of item 1028 three units compiled the generator or checked it:

| unit | seconds, timed | what of it is the generator |
|---|---|---|
| `workspace-compiles` | 688.2 | `cargo check --workspace --all-targets` checks its crate |
| `forge-goldens` | 490.4 | `cargo test -p sce-build --features cli --test forge_conformance` compiles it, then runs the test |
| `codegen-build` | 228.7 | `cargo build --bin sce-codegen --features cli -p sce-build`, all of it |

**One unit would not make one compile.** `codegen-build` is what a gate that runs the program names in `deps`, and a
gate and what it depends on are one unit, with one target directory. If `forge-goldens` named it too, cargo could take
from the first command what the second needs, and it would take almost nothing. This is computed, from `cargo tree` with
the test's dev-dependencies and without them and from the profiles of the root manifest; no run has timed it:

- the build compiles 140 crates for the target, the generator among them, and 58 for the host (procedural macros,
  build scripts and what they link);
- none of the 140 serves both. `cargo test` compiles in the profile `test`, which the root manifest sets to
  `opt-level = 1`, and `cargo build` in `dev`, which is 0 for all of them but the generator's own crate, and that one
  links the others;
- 53 of the 58 do. The other five (`bitflags`, `either`, `bindgen`, `itertools`, `prost-derive`) are compiled again,
  because the dev-dependencies ask more features of the first two.

So the dependency would add the whole build to the longest unit but one, and take 53 host crates off it. With equal
optimisation, 17 of the 140 and the five would still be compiled twice, for the features the dev-dependencies turn on in
`object`, `memchr`, `regex-automata`, `smallvec`, `crc32fast` and `sce-rust-runtime`, and for what links those.

**The rule for the compile.** A gate a landing judges whose script compiles the generator into code, with the features
its program requires, names `codegen-build` in `deps`, or its entry says why it compiles its own
(`compiles_generator_apart`). The self-test's `a-gate-that-compiles-the-generator-says-why` reads which gates those are
off their scripts' cargo commands: a `cargo build`, `run` or `test` of the generator's crate, or of a package that links
it. `cargo check`, `clippy` and `doc` leave no code of the crate, and a build script that links the generator links one
built for the host; neither is asked. Of the gates a landing judges it finds `codegen-build` itself,
`generated-deterministic`, which names it, and `forge-goldens`, whose entry gives the reason above.

A gate hosted CI alone runs is not asked: each is a job of its own, with nothing beside it to take a build from. Read on
this date, those that compile the generator and name no dependency are `cpp-link-toolchains`, `doc-content`,
`drift-suites`, `latest-dependencies`, `mutation-cases`, `tree-hygiene`, `windows-msvc` and `workspace-tests`. One a
landing comes to judge is asked on the commit that says so.

**A prerequisite is run for the gates that need it.** `codegen-build` was a unit of its own in 11 of the 20 landings
up to item 1028: 970 to 973, 982, 983, 993, 1009, 1016, 1022 and 1028. Computed, by the registry's `--plan --landing`
over the paths each one changed, and in agreement with the seven units the queue ran for 1028; no unit's time but the
three above was read. Nothing in those landings ran the program it built. Two things put it there:

- **The closure over `deps` was taken before the removals.** A change to the generator reaches many `ci_only` gates
  that run the program, and `generated-deterministic`, which has nothing to judge where no `SCE_FLEET_CACHE` is given,
  as the queue gives none. Each was left out, and what it depends on stayed. In the landing of 1016, two files of the
  registry, that alone was the cause.
- **The gate's own triggers.** In the other ten the change was in the generator's sources, which select
  `codegen-build` as they would select a check.

So the closure is taken last: a gate is run if it is judged itself, or if a gate that is run depends on it, after what
is `ci_only`, what the fleet cannot run and what has nothing to judge are out, one rule for the hook, the runner and
the plan (`settle` in `tools/git-hooks/gate_registry.py`). And a gate that is a step of others says so in its entry
(`judged_by`): its triggers do not run it in a landing, only a gate that needs it or its own name does. Over the same
20 landings the plan loses `codegen-build` in the 11 and no other unit in any. In the other nine `formal-isolation`
runs the program, and it is built in that unit as before. A landing given a cache judges `generated-deterministic`
again, and builds the program with it.

**What it judged is judged elsewhere, or it could not stand aside.** Its entry names by what:

| what `codegen-build` judges | in a landing that does not run it |
|---|---|
| the generator compiles and links with its command line | `forge-goldens`, whose `cargo test` builds the program beside the test |
| the program names no path of the machine that built it | `forge-goldens`, which asks it of that program with the same function of the gate library |
| it compiles with the features its own manifest asks for, and not the dev-dependencies' | `regen-trees` of the queue's derive, before the judge starts, whose script builds it with the same command; and `nl-ir-closure` in hosted CI, after the landing |

The third is why a test is not enough. `cargo test` and `cargo check --all-targets` both turn on what the
dev-dependencies ask for, so code that needs one of those features passes both and fails in every lane that builds the
program. The derive's build is the same one, and a candidate it fails for does not land. It compiles only where it
finds no generator built from these sources, though, and what tells one reads the sources, `Cargo.lock` and the
manifests of the crates it links: not the root manifest, the toolchain, cargo's configuration, or the templates and
the schemas, which are compiled in as well. If a slot of the queue holds a current generator, a landing that changes
only those compiles none, and hosted CI's run after it is the first with those features. Whether the queue's slots
keep one was not looked at.

The self-test holds the entry to its words (`a-prerequisite-says-what-judges-it`): the gate a landing judges by is
neither `ci_only` nor one that may have nothing to judge, and its triggers cover every path the prerequisite's do; the
action is in the derive and holds everything the generator compiles in; a workflow that runs the hosted gate starts on
main for every one of those paths; and between them they run its cargo command and call its check. That the action's
script reaches the command is read off its text, not run.

What is given up: the program `cargo build` makes is no longer read for paths before it lands. The one `cargo test`
makes is of the same sources, with other features and more optimisation, so a path that only the first carries is
found by hosted CI. A plan names each prerequisite it does not run and why.

## Amendment, 2026-12-26: the third is judged by the action that makes the generator

Since ADR 0097's amendment "the generator is built once for a landing", `regen-trees` is given the generator and
compiles none, so it judges nothing of `codegen-build` any more. The action that makes what it is given does:
`[actions.sce-codegen]` of `bx.toml` builds the program with the features its own manifest asks for, and the derive
makes it before the judge starts, since `regen-trees` reads it. `judged_by` in the entry names that action.

- **What the derive left is closed.** The product is kept by the digest of all it is made from: the root manifest, the
  toolchain, cargo's configuration, the templates and the schemas are among its inputs. A change of one of them alone
  calls the derive (bx RFC 0024, 4.5d reads the inputs of a product as those of the action that reads it) and builds
  it again.
- **What was given up is had again.** The action's script reads the program it built for the paths of the machine, so
  one that only `cargo build`'s program carries is found before the landing.
- **What stays with hosted CI.** The action builds with `--locked` and leaves the debug info out, and a unit that is
  given the program runs no build. So the command of `codegen-build`'s own script is run by no unit of a landing, and
  `nl-ir-closure` runs it after one.
- **What holds it.** The same case of the self-test: a judge that is an action makes a product that an action of the
  derive reads, its inputs and its bootstrap hold everything the generator compiles in, and its own script runs the
  prerequisite's cargo command. What it sources is not counted: every script that locates the generator sources a
  file that holds the command, for a run that is given none.

## Amendment, 2026-12-26: the push that submits an item asks the cheap text gates of its change

Item 1032 was submitted at 01:03 and came back red at 02:19. The gate was `http-endpoint-ssot`, a search of the tree
that takes a fifth of a second in a checkout, and one file spelled the port. For those 76 minutes the queue judged a
candidate that could not land. Nothing before the queue asks a gate of the registry: `pre-commit` has checks of its
own, an item's push ran what is asked of anything a push publishes and no gate, and the pre-land set of 2026-12-23
costs what a landing does.

**The push that submits an item asks them.** After the checks of what it publishes, `pre-push` runs, in the checkout
the push is made from, the gates of the item's change that are cheap and read text alone, and refuses the push with the
gate's own words where one is red (`tools/git-hooks/submission_gates.py`). The queue judges the same gates on the
candidate as before. This stage decides nothing about main; it spares the round.

**Membership is the gate's to say.** Its entry carries `at_submission`: the seconds it takes in a warm checkout, and
why it is worth asking there. The self-test (`a-gate-asked-at-submission-is-cheap-and-reads-text`) holds a member to
five things:

- it is one process that stands alone, with no dependency, product, image, package or commit in its entry, and every
  landing its change reaches judges it;
- its script, and what that sources and runs, starts bash, git, awk, sed, grep, python3 and the utilities POSIX puts
  beside a shell, asks git for the tree and neither for history nor for a remote, and imports nothing in Python that
  opens a connection. This is read off the text, and a shape the reader cannot follow is refused;
- it takes at most 5 s, and all of them together 20 s, which is also what the stage may take of a push;
- where it reads a tree the queue's derive writes (ADR 0097), it says why a branch that leaves that tree to the queue
  is judged as the candidate will be;
- a gate that could be a member and is not says why (`not_at_submission`). Silence is refused, so a new gate is asked
  the question when it is written.

Six gates are asked it:

| gate | warm | at submission |
|---|---|---|
| `http-endpoint-ssot` | 0.2 s | asked. It reads the trees the derive writes, and one not written yet is main's, which names no such number |
| `web-vendor-licenses` | under 1 s | asked |
| `crate-layers` | 4 s | asked. A module one branch adds and the map another brings conflict in no line, so nothing before the queue said that the module had no crate |
| `embed-manifest-stamp` | under 1 s | not asked: it compares the headers with a manifest the derive writes, and would refuse every branch that commits a header and leaves the manifest to the queue, as it should |
| `license-ssot` | under 1 s | not asked: it asks cmake where each dependency's tree is, which fetches one the store lacks |
| `spec-snapshot` | 13 s | not asked: over 5 s |

**What is asked is what the change reaches,** by the members' own triggers, from the commit it shares with the target
as the checkout knows it to the commit submitted. The rule that a path no gate classifies selects every gate is not
applied: telling such a path takes the triggers of every gate, about ten seconds, and a member whose trigger it is not
in does not read it.

**Where there is no verdict the push goes, and the hook says why.** The commit submitted is not the one checked out, or
the checkout differs from it; the checkout does not know the target; a gate could not run (3), ended in another way, or
was not done in time. Only a violation refuses.

**What it does not find.** A red that comes of main having moved since the branch left it, or of the trees the derive
writes, is still found in the queue.

## Amendment, 2026-12-26: the compile of the workspace is two commands, so that it needs less memory at once

On the landing of item 1039 the unit of `workspace-compiles` ran for 18 minutes and waited 31 for a place. It asks
for its declared 18 GiB and its share of a batch, 20,228 MB, and few build machines can give one run that much. So
its size costs a landing more than its length.

**What it needs it needs for one crate.** A check of the workspace compiles the library of `sce-build` in three
forms. Read on 2026-12-26, with `scripts/measure_compile_peaks.py` on two cores and the commands below:

| compile | peak, MB | from, s | to, s | peak at, s |
|---|---|---|---|---|
| `sce-build`, built for the build scripts that link it | 9,867 | 98 | 487 | 376 |
| `sce-build`, checked | 4,775 | 166 | 330 | 328 |
| `sce-rust-tests`, checked, after the build | 4,851 | 799 | 868 | 866 |
| `sce-build`, checked with its unit tests, second command | 6,404 | 153 | 294 | 290 |
| `sce-rust-tests`, with its unit tests, second command | 4,619 | 13 | 93 | 91 |
| `sce-rust-scenarios`, with its unit tests, second command | 3,028 | 121 | 166 | 165 |

No other compile took 3,200 MB. One command, `cargo check --workspace --all-targets`, starts the three forms as soon
as what they depend on is there. It needed 14,194 to 15,842 MB on eight cores, and 14,509 where at most seven
compiled at once.

**So the gate's script runs two commands, one after the other.** `cargo check --workspace --lib --bins --examples`
compiles what no test is part of, the build with it. `cargo check --workspace --all-targets`, the command there was,
finds that done and compiles the tests, and it alone answers the gate's question. On two cores the first needed
11,078 MB and the second 8,558.

The first asks for the examples because cargo turns on the features the dev-dependencies ask for only where a target
that may use them is asked for. Without one, 17 packages resolve to other features than in the second command, and
they and all that depends on them would be compiled twice. As it stands the two took 2,616 s of processor time,
where the one command had taken 2,448 on an earlier tree.

**What it rests on, and what would break it.** The plain check still starts beside the build. It was over 46 s
before the build's code generation reached its peak. A check that is not over by then adds its 4,775 MB to the
build's 9,867: a slower front end of the check does it, or a faster one of the build, or more cores for its code
generation. The second command rests on the same: its three largest came nearly one after another, and are 14,051 MB
together.

A total does not say which of this happened. The peaks of the one command were explained equally well by the build
beside the plain check and by the build beside the unit tests. So one asks the program that names what stood at the
peak:

```
python3 scripts/measure_compile_peaks.py
```

It runs the commands it reads out of the gate's script, in an empty target directory, and prints for each what the
run needed, what stood there at that moment, and the start, peak and end of the largest compiles. It needs as much
memory as the unit, and as many cores to say anything of the unit. No lane runs it. A test holds its own cases and
that it reads the script as it stands (`the_probe_of_the_workspace_compile_passes_its_own_cases`).

**The declared memory stays 18 GiB until the unit is read on its eight cores,** since a unit that ends at its
declared figure is a red that is not run again. After that it is the reading with 2 GB above it.

**What was not taken.**

- **Fewer compiles at once.** A lint of `sce-build` alone needed 7,094 MB with one compile at a time, 10,218 with
  two, and a check of it 10,623 with six. What counts is which two stand together, and only one compile at a time
  would bound that, which puts 2,448 s in a row.
- **Two units.** The one without `sce-build` still builds its library, for the build scripts, which is the largest
  compile there is. Both would compile the dependencies they share, or wait for each other in one target directory.

**What is given up.** An error in a test is found after the first command and not beside it. An error in a library
ends the gate before the tests are compiled, so the errors those have are not in the same log.

**How long it stands.** ADR 0245 cuts `sce-build` into crates and gives the largest compile 8 GB after its first
landing, 5 after its second and under 2 after its third. The order of the two commands buys less with each, and the
number of compiles at once begins to count. The program above says when one command does.

## Amendment, 2026-12-26: the build of the generator has a command of its own, and the unit asks for 13 GiB

The unit was read twice on the machines that judge a landing, after the two commands above:

| the two commands, read | needed, MB | took, s | cores used |
|---|---|---|---|
| from nothing, with `scripts/measure_compile_peaks.py` | 11,078 | 2,616 of processor time | 2 |
| the unit in a landing, on a busy machine | 7,257 | 1,295 | 2.3 on average |
| the unit over the whole tree | 10,093 | 695 | 3.8 on average, 13.8 at most |

The largest with 2 GB above it is 13 GiB, where the entry asked for 18. A unit that ends at its declared figure is a
red that is not run again, so the figure must not rest on which compiles happened to meet. The first command started
the build of `sce-build` and its plain check together, 14,642 MB, and only their lengths kept the peaks apart.
Cargo's order does not: the two wait for the same crates.

**So the build has a command before the others.** `cargo check --workspace --test <one test>` asks for one small test
of `sce-feature-conformance`, whose build script links the generator. Cargo builds the generator for it, and no crate
the test is compiled with is one of the generator's, so no check of the generator can start. The two commands of the
amendment above follow as they were. They find the build done, because the features of the crates it is made of are
resolved from what is the same in all three: every package of the workspace, one list of features, and a target that
may use the dev-dependencies.

The registry's self-test holds this at the commit (`the-generator-is-built-before-it-is-checked`), off the script and
the manifests: the first command names tests alone, their crate checks no package under `sce-build/`, a build script
among what it compiles links the generator, and the commands after it ask for the same workspace and features. A crate
cut out of `sce-build` is one of those packages from the commit that adds it.

**What is bounded now, and what is not.**

| command | the largest that can meet | together, MB |
|---|---|---|
| first | `sce-build` built, alone | 9,867 |
| second | `sce-build` and `sce-rust-tests`, checked | 9,626 |
| third | `sce-build`, `sce-rust-tests` and `sce-rust-scenarios`, checked with their unit tests | 14,051 |

The third is over the figure and stays so. Its three can start together, and came to their peaks 44, 78 and 137 s
after their starts, the smallest first. The reading that used up to 13.8 cores was of every command, this one with
them, and needed 10,093 MB. A need read above 12 GiB is the time to look at what stands at its peak, and the remedy
is a command more for one of the three.

**What it costs.** A compile that ran beside the build of the generator now waits for it. That is the check of the
generator, 65 s of wall time, and it meets there what waited for the build in any case: the trees the build scripts
write and the check of `sce-rust-tests`, 70 s on two cores. So the unit is expected to take under a minute longer, and
nothing longer where a compile cache answers for the build. No run of the three commands had been read when this was
written. The 695 s above is what the next one is set beside.

**What was not taken.** Building the generator without optimisation (ADR 0245) lowers the build to about 7 GB. That
is no reason to let it stand beside its check again: both then spend their time in the same front end, so their peaks
come closer together, about 11.9 GB for the two, and any third compile beside them has 1.4 GB left.

## Amendment, 2026-12-26: what a build script links has one form, and the root manifest states it

The amendment above says that the second and the third command find the generator built, because the features of the
crates it is made of are resolved from what is the same in all three. The features are the same and the second command
built it again. The unit's program (`scripts/measure_compile_peaks.py`) read the three commands from an empty target
directory with the generator in no compile cache, on six compiles at once:

| command | took, s | processor time, s | the generator |
|---|---|---|---|
| first | 284 | 458 | built, from 65 to 248 |
| second | 575 | 1,525 | built again, from 40 to 282, 235 s of processor time; checked beside it, from 129 to 248 |
| third | 448 | 1,404 | checked with its tests |

The second build held up all that waits for it, the trees of the build scripts and the crates that compile them, and it
stood beside the check of the generator, 11,548 MB together. That is the meeting the command of its own was to prevent.

**Why.** Cargo compiles the crates of a build script without debug information "when possible" (its reference, the
default of `build-override`). It is possible where the command does not also compile the crate for the target. The
run of a build script counts as such a crate: where the target needs `proc-macro2` as well, with the same features, the
two sides share one run of its build script, and that run is the target's, with debug information. The setting is part
of what a crate is named by, and the names of the crates it links are part of its own. So one shared run renames every
crate above it on the build script's side, the generator last. The first command compiles nothing for the target that
needs `proc-macro2` or `crc32fast`, and the second does. This is read off the sources of the pinned cargo
(`rebuild_unit_graph_shared`) and agrees with what the second command compiled again. Of 194 crates without a build
script of their own that the first had built it built 50 again. Each of the 50 links a crate that has a build script,
and every crate that links `proc-macro2` is among them.

**So the root manifest states it:** `[profile.dev.build-override]` has `debug = false`. That is the value cargo took
already wherever nothing was shared, so the crates compiled that way keep their names and what a compile cache holds of
them. No other command names them otherwise now: a check of one package, a lint of the workspace and a run of the
goldens in the dev profile find the same generator wherever they resolve the same features for it.

The registry's self-test holds the statement beside the other conditions of the first command, and
`every_package_of_the_generator_is_built_alike` holds the table to this one line. It states no level (ADR 0245).

**What it costs.** A crate that a build in the dev profile needs on both sides was compiled once and is compiled twice
where it was shared, and a build script that runs for both sides runs twice. `cargo build` of `sce-codegen` has up to
33 such crates, `syn`, `regex` and `sha2` with what they link the larger of them. A check and a lint compile a crate for the
target in another form in any case, so they lose the shared runs alone: that of the parser's C sources and of the
SQLite library are the long ones. The tests, whose crates are at level 1 for the target and at 0 for a build script,
shared nothing before.

**What was not taken.**

- **Debug information on both sides,** which would give one form too and keep the sharing. Every crate of a build script
  would then be compiled with it, and each of the ten build scripts that link the generator would link it.
- **A first command that compiles for the target what the second does.** That is the second command, and the check of
  the generator beside its build with it.
- **One resolution of features for every command** (`resolver.feature-unification`). It is not stable in the pinned
  cargo, and features were not what differed.

Not measured when this was written: the three commands with the statement. The second is expected to end where the
trees of the build scripts and the check of `sce-rust-tests` do, about 240 s sooner.

## Amendment, 2026-12-26: the goldens are judged in the profile `dev`

`forge-goldens` ran its test in the profile every test of the workspace has, `test`, for which the root manifest asks
`opt-level = 1`. That level pays where many test targets run a generator compiled once. This gate runs one target, and
most of what its cases do is start the compilers of the languages the generator writes.

Each row is one run of the test on one tree, with the generator out of every compile cache. Seconds are of processor
time; in brackets they are scaled by a fixed loop each run timed, as in ADR 0245, since the machines differed.

| the generator's level | the level of the crates it links | crates to build | cores | loop | the build | the test | both | memory needed, MB |
|---|---|---|---|---|---|---|---|---|
| 1 | 1 | 1 | 2 | 1.58 | 1,136 | 409 | 1,545 (1,271) | 10,465 |
| 0 | 1 | 8 | 3 | 1.29 | 249 | 454 | 703 (708) | 7,665 |
| 0 | 0 | 213 | 3 | 1.35 | 298 | 415 | 713 (687) | 7,516 |

The compilers the cases start took 385, 410 and 352 s of the test, and its own process 24, 44 and 64. So optimising the
generator wins 40 s back and costs more than 600. The first and the second row found the crates the generator links
built; the third had 213 to build, itself among them, and took part of them from the compile cache, which answered 183
requests of the run and had 176 results made anew. That is what `--profile dev` compiles: it was read with the test
profile set to 0 in the root manifest, for the length of the run.

**So the test is run as** `cargo test --profile dev -p sce-build --features cli --test forge_conformance`, in three
places: the gate, the step of `scripts/regen_all_committed_trees.sh` that the action `regen-forge-goldens` runs, and
the message of a golden that moved, the last two with `UPDATE_GOLDEN=1`. The command a red gate ends with for one case
keeps the profile, as it keeps the features. Without `--profile dev` a person has the same verdict and compiles the
generator once more, at level 1.

Both levels are still held to the goldens: `workspace-tests`, which hosted CI runs after a landing, runs the same test
in the profile `test`.

**What the gate can take from other builds.** Counted with `cargo tree`, not timed.

- **From `workspace-compiles`, no more than before.** It checks the crates of the target, which leaves no code to link,
  and what it does build is for the host.
- **From the build of the program, the small crates.** Before, none of the crates built for the target served both, for
  their levels. Now 125 of 141 do, wherever the two share a compile cache or a target directory. The other 16 are
  `object`, `memchr`, `regex-automata`, `crc32fast`, `smallvec` and `sce-rust-runtime`, which the
  dev-dependencies ask for more features of, and what links one of them. The generator's own library is one, and it is
  the compile that costs. So the gate still compiles its own, and its entry says so (`compiles_generator_apart`).

**What would compile the generator once.** Not equal features: the build of the program would have to ask for what only
tests use, the HTTP sender of `sce-rust-runtime` among them. Cargo turns on what the dev-dependencies ask for in every
test of a package, and of those this test uses `tempfile` alone. In a package of its own, with `sce-build` and
`tempfile` under it, it would link the library the build of the program compiles, and 53 crates only other tests ask for
would not be compiled for it. That is most of the build that is left: where a run found the library and the program
compiled, the build took 24 s, of the 249 of the second row. Not taken here: ADR 0245 is cutting the package at the time
of writing, and the test is 33,000 lines that 19 casefiles of the mutation rounds name by its package.

**What holds it.** The self-test's `a-gate-judges-the-oracles-an-action-writes` compares what the gate runs with what
the action runs by crate, target and now profile, and `a_moved_golden_names_the_command_that_writes_it` in
`forge_conformance` holds the message to the action's step.

**What was not read.** The gate as a unit: it builds the Kotlin runtime's jar besides, and its cases start as many
compilers at once as it has cores. Its cost and its memory in the entry are the ones from before, until a landing has
read them.

## Amendment, 2026-12-27: the commit asks the same gates of what is staged

Forty-seven commits of one stack spelled port 8080 in the deployment texts of tests, which `http-endpoint-ssot`
refuses. The first to say so was the push that submitted the stack, after a clippy of the whole workspace on it, and
the repair made that clippy run again: half an hour, for a search that takes a fifth of a second.

**The commit asks what the submission asks.** `pre-commit` runs `tools/git-hooks/submission_gates.py --staged` as its
last stage. The program is the push's, so are the gates (`at_submission` in their entries), the time all of them have
and what is said of each. An entry that says `at_submission` is asked at both.

**The index is judged, which is what the commit will hold.** Where git finds no tracked file that differs from the
index and none it does not track, that is the checkout, and the gates run in it. Otherwise the index is written out
into a directory of its own and git is told that this is the work tree, so the runner, which finds its tree by asking
git, and the gates run there as they are staged. A repair nobody staged lets no commit through, and neither an edit
nobody staged nor a file nobody added refuses one. `git commit <path>` and `git commit --all` make an index of their
own, and that one is judged.

**A gate is asked where the change can move its verdict.** To the triggers the selection now adds what the gate's unit
reads, which is what the queue keeps its pass under. `http-endpoint-ssot` has every path for a trigger and searches
sources, so a commit of documents asks nothing. The push selects by the same function.

**Only a violation refuses,** with the gate's own words. A gate that could not run, that ended in another way or that
was not done in time says so, as does a registry that cannot be read, and the push that submits the commit asks again.

What the stage takes, read on 2026-12-27 in a warm checkout, each the median of five runs of the hook, whose other
stages took 3 s for the first two rows and 9 s for the third:

| staged | asks | over a copy of the index | in the checkout |
|---|---|---|---|
| a document | none | 0.2 s | 0.2 s |
| a Go source | `http-endpoint-ssot` | 2.3 s | not read |
| a source of the generator's printers | `http-endpoint-ssot`, `cpp-rule-set-text`, `crate-layers` | 8.4 s | 7.1 s |

Writing out the index is 1.7 s for the 275 MB of it. What a commit that asks no gate waits for is Python loading the
registry, whose compiled form the stage keeps in the checkout's git directory: the first commit of a new worktree
compiles it, for half a second. None of the gates builds anything or needs a tool beside those `SUBMISSION_TOOLS`
names, so a new worktree takes no longer for them.

**What it does not find.** `git cherry-pick` and `git rebase` make commits without this hook, so a stack made of other
branches' commits is judged as it is submitted.

## Amendment, 2026-12-27: a hosted gate in an image builds with the processors of its runner

ADR 0145 moved the gates that build C and C++ into pulled images on 2026-11-27. From that day until this amendment
the C++ suite built one step at a time on hosted runners of four processors.

**What was wrong.** `scripts/lib/sce_build_jobs.sh` answers how many jobs a build asks for. On a hosted runner, which
is one job's alone, it answers every processor; elsewhere the processors less the load. It knows the runner by
`RUNNER_ENVIRONMENT`, and an image starts from an environment of its own, into which `scripts/gate` hands the variables
it names. It did not name that one, so the rule took the load of the job's own configure for the work of others.
Nothing was red: a build with one job is right, and slow.

**What says it is the cause** is the line the C++ suite prints of its build, in every one of its four shards:

| run | commit | shard | steps | wall time, min | step time, min | at once |
|---|---|---|---|---|---|---|
| 45851549311, 2026-11-26 | `f950e72c4b` | 1 | 625 | 13.8 | 55.0 | 4.0 |
| | | 2 | 860 | 7.4 | 29.5 | 4.0 |
| | | 3 | 880 | 23.2 | 92.3 | 4.0 |
| | | 4 | 607 | 5.7 | 22.9 | 4.0 |
| 51504664016, 2026-12-24 | `f04127d6ee` | 1 | 723 | 57.7 | 57.7 | 1.0 |
| | | 2 | 947 | 37.4 | 37.4 | 1.0 |
| | | 3 | 952 | 93.6 | 93.6 | 1.0 |
| | | 4 | 667 | 44.9 | 44.9 | 1.0 |

The work grew by a sixth, 200 minutes of steps to 234, and the time from 50 minutes to 234.

**The repair.** `scripts/gate` hands an image what the rule reads, and
`a_gate_in_an_image_is_handed_what_the_rule_reads` holds the two to one list. The rounds over mutants had a second
defect: their jobs never asked the shared compile cache for C and C++, so each compiled again what the C++ suite had
compiled. They ask now, and store nothing, since no run asks for a mutant twice.

**What it is measured by.** The minutes of the step that runs the gate, all shards of a run added up. The cache
answered a different part of each run, so "at once" says more of this repair than the minutes do:

| lane | 2026-11-26, on the runner | in the image, before the repair | in the image, repaired |
|---|---|---|---|
| `cpp-suite`, 4 shards | 74 (45851549311) | 337 (51504664016) | not run yet |
| `w3c-cpp`, 6 shards | 41 (45840393852) | 100 (51982562327) | not run yet |
| `w3c-c11`, 3 shards | 29 (45840393852) | 58 (51982562327, one shard red) | not run yet |
| `cpp-thread-safe-suites` | no run | 13 (52020721997) | not run yet |

**Memory.** The rule counts processors and not memory. That four of the heaviest compiles fit on a hosted runner
rests on the run of 2026-11-26, which built four at once and ended green. No compile was measured alone, and there are
more units since. So a gate says at the end of each build what its processes held at most, with the jobs and the
memory of the machine (`sce_gate_build`). Above three quarters of the machine, the rule has to take memory into
account. The figure leaves out the files the kernel keeps in memory while there is room, which `memory.peak` counts.

## Amendment, 2026-12-27: what a spec ledger claims of the tree is asked before main holds it

On 2026-12-27 the validator of the mesh ledger gave ten violations on main: section 23 and its four parts had no code
and no test bound to them. The commit hook had said nothing, and rightly so. It asks the validator of the staged files
(`ledger-citations --staged`), and a section nothing is bound to is no file's fault: the validator names that question
as not judged there. The gate that asks it of the whole tree is `ci_only`, so no landing did either.

**One gate a ledger, asked where the ledger is touched.** `ledger-refs-<ledger>` asks the pinned validator
`validate-code-refs` of that ledger alone. What touches it is its config, its store, and each file the store binds as
implementing a section or referring to one, read from the store on every call (`ledger` in the entry). The commit and
the push that submits an item ask it, as the amendment of 2026-12-26 says.

**A landing asks all six in the unit of `spec-snapshot`.** The choice is made by what a unit waits and not by what it
computes. In the landing of item 1050 units that run for seconds waited 8 to 11 minutes for a machine and were moved
from one to another. Six units would each have waited like that, and one unit for the six once. As dependencies of `spec-snapshot` they wait for
nothing: that gate is selected by every tree a ledger enrols, so its unit is in the landing already. They add 17 s of
processor time to it.

| ledger | processor time | at submission |
|---|---|---|
| tosa | 0.03 s | asked |
| mesh | 0.9 s | asked |
| wire | 2.7 s | asked |
| scxml | 4.5 s | asked |
| bytesguard | 3.5 s | not asked: the gates asked there have 20 s between them, and it would leave the next one none |
| synth | 5.4 s | not asked: over 5 s |

The times were read on a loaded machine, so they are of the processor and not of the clock. The 2.6 s for five ledgers
that the registry gave until now were read in August.

**The validator is a program a gate asked at submission may start,** the one beside the tools the self-test lists. It
is started by one function of `scripts/lib/ledger_validator.sh`, at the revision a tracked workflow pins, and what it
is asked reads the tree, writes no file and opens no connection. Where a machine lacks it the gate ends as could not
run, which refuses nothing, and the landing judges.

## Amendment, 2026-12-27: a landing asks three tests of the repository

The hosted runs of the main of that day (`ad61dcb353`) had fourteen reds among the tests of the workspace, found hours
after the landing. This amendment takes those of them a landing can ask for in seconds.

**The gate.** `repository-checks` runs three tests of the package `sce-repository-tests`, which links nothing of the
generator (ADR 0245, the amendment of that day), so that its build is a few small crates:

| test | what turns it red | on a build machine |
|---|---|---|
| `every_ledger_binding_names_what_its_file_holds` | a symbol a ledger binds is renamed, or its file is moved | 0.4 s |
| `lowering_decision_ledger` | a decision's row names evidence, a count or a commit the tree no longer has | 3.3 s |
| `a_backend_is_decided_at_every_site_and_listed_once` | a `match` lets a new backend fall through, or a list restates the backends | 11.1 s |

The third stood in `sce-build` for the one name `Language`. It reads the languages now from the generator's own file,
which its build script compiles by its path too.

**It is asked by every landing.** What can change an answer is named by data and not by the tests: a binding names any
file, a row names any path as its evidence or as one that must be gone, and two sweeps read every C++ and every Kotlin
file. A list of paths would be a copy of that, written by hand, and an edit outside it would land unasked. The second
test reads HEAD's history as well, so a kept pass is of one commit.

**What it costs** is not read yet where a landing pays for it. In the one run of the three through bx the build took 24 s
with most of its compiles from the cache and the tests 15 s, with one job at a time. The run held its place for 299 s,
and its log does not say what the rest was. The entry declares 40 s. The gate's first run in the queue replaces it, and
above 85 s the gate does not fit the ceiling and is to be made shorter or to leave the landing.

**What waits.** `no_file_keeps_a_copy_of_the_w3c_registry` takes 3 s and reads comments with the generator's lexer. It
joins when the crate `text` of ADR 0245 is cut, which holds that lexer. Of the other targets, those that ask the
generator for one answer take a build of it for each, and are weighed again when the tests of `sce-build` are grouped.
The sweeps of a minute and more stay with hosted CI.

## Amendment, 2026-12-28: a landing compares the goldens, and hosted CI compiles what is generated

`forge_conformance` asked two things of each document: that the generator writes the golden of tests/forge/expected,
and that what it writes compiles, keeps its lints and runs. The gate `forge-goldens` ran all of it. By the figures of
the amendment on the profile of the goldens, the compilers the cases start took 410 s of processor time and the
generator's own process, which writes and compares, 44. The first question is what this gate is for: a golden the
generator no longer writes lands red on main, and every landing after it is judged on a red base. The second is what
hosted CI judges of everything else that is built, and a follow-up commit repays it.

**The comparing cases are a package of their own**, `sce-forge-goldens`, with `sce-build`, under the features of its
command line, and `syn` as all it is built with. It has one test for each golden, 1,180 of them, and one for each of the
two files a tree of goldens shares. The gate and the action `regen-forge-goldens` run it, in the profile `dev`:
`cargo test --profile dev -p sce-forge-goldens --test forge_goldens`. It starts no compiler, so the unit asks a machine
for no JDK, Go, Kotlin or nightly, and nothing in it can be skipped. Its inputs name the generator's sources and the
documents, and no longer the runtimes or the tests of `sce-build`: an edit of one of those moves no golden and starts
neither the gate nor the action.

**What stays in `forge_conformance`** are the 319 cases that compile, run or lint what is generated, or hold a text to
something other than a golden. `workspace-tests` runs them on hosted CI. So does the author: whoever moves a golden runs
`cargo test -p sce-build --features cli --test forge_conformance` before handing the change over, since no landing will.

**How late a golden that does not compile is seen.** `forge_conformance` is in the first of the four shards of
rust-workspace-tests.yml. In the runs 52081463848 and 52098983555 of 2026-12-27 it ended 38 and 35 minutes after its
shard began, and the shard 43 and 39 minutes after. The shards began 122 and 104 minutes after the push, for a runner
or for the run before, so the answer was there two and a half hours after it. A push that supersedes a waiting run
cancels it, and then the next run answers.

**What holds it.** That every golden is still compared: `every_golden_of_the_directory_is_compared_once` holds the
names of the rows to the files of the directory, both ways, so a golden no row names and a row with no golden each fail
the gate. That the action writes what the gate reads: `a-gate-judges-the-oracles-an-action-writes`, as before, and
`a_moved_golden_names_the_command_that_writes_it`, which moved with the goldens.

**What the gate no longer builds is the program.** `cargo test` built it beside a test of `sce-build`, and
`codegen-build` stood aside in a landing because of that: `forge-goldens` judged that the program links and that it
names no path of a machine. A landing makes the program once, by `[actions.sce-codegen]` of bx.toml, before the judge
starts; its script links it with that command line and looks for the same paths with the same reader before it hands the
program out. So the action judges both now, and `a-prerequisite-says-what-judges-it` counts a check an action's script
makes by its reader (`CHECK_MADE_WITH`). Beside the action stands `forge-goldens`, which compiles the library.

**Not measured yet**: the unit in a landing. It was 490.4 s on 2026-12-25; its entry holds an estimate of 240 until the
first landing has run it.

## Amendment, 2026-12-28: a landing starts no image

Two gates a landing judged ran in the host image (ADR 0145): `embed-manifest-failfast`, four seconds of work, and
`formal-isolation`, which reads the commits with a generator it is given. An image is pulled in the unit that judges
the gate, and built there where no image stands at its address yet, which is the case of every landing that moves its
context. In the judgment of item 828 the first of the two spent some 4,000 seconds on that and judged nothing
(docs/adr/0215).

**A gate that a landing judges names no image.** The self-test refuses one (`a-landing-starts-no-image`): it is hosted
CI's, with `ci_only` and why, or it runs on the machine, with what bx.toml gives every build machine.

- **`embed-manifest-failfast` is hosted CI's.** It holds that the emitter of the public headers' manifest ends red on a
  header clang cannot read, and does not write a manifest of half of it. A landing does not rest on that case: where a
  change moves the manifest, the queue emits it itself, by `regen-embed-manifest`, and an emitter that fails there
  stops the landing. embed-vendor-smoke.yml runs the case on every push of main that touches the emitter or the image,
  and a red is repaid by a follow-up commit.
- **`formal-isolation` stays judged, on the machine.** No later commit repays it, since it judges how commits are cut.
  What the image held for it was libxml2, which the generator is linked with. bx.toml declares the package
  (`libxml2-dev`, in `packages` of `[platform.linux]`), so every build machine has it, and it has to: the landing
  compiles the generator there. The entry asks bx for it as well, and the script says which package is missing, and how
  to get it, before it looks for a generator. The hosted lane runs the same script on the runner, whose image holds the
  library, as nl-ir-closure.yml has all along.

What is given up: the generator `formal-isolation` runs with is linked with the libxml2 of each machine, where it was
the image's. It reads commits and manifests and validates no document, so no answer of it comes from that library.

**Measured in the first landing after it** (2026-12-28, 57 commits): `formal-isolation` ran 359 s, where it had run 472 in
the landing before, in the image. So the image was no more than a third of it, and the entry's estimate is 3. Read in the
code, the judge started a process of git for each configuration of the models manifest and each commit, some 6,700 of
them, before it looked at what a commit changes. 3 of the 57 changed a module, which is what a configuration is read
for. Since then a range is read by three processes, however many commits it has, and a configuration for a commit that
changes a module. The gate and the judge each end with a line of the seconds of their parts. Which part the 359 s were
is not known: the first landing with those lines says it.

## Amendment, 2026-12-28: what a line of commits owes is read of its change

A session checked its commits by a list it kept by hand, and handed them on as judged. In one night six unit tests of
`sce-gen-formal` were red that no run had started, and two crates held lints that no run had read. The list was wrong
in the one way nobody can see from it.

**`scripts/lib/owed_checks.py <base>..<head>` names the checks and starts none.** It reads the change: the packages,
the modules whose source moved, the test files, and the tests that name a file that moved. Beside each check it says
which run of bx answers it for this content, or that none does. Its head says what a run has to show to be an answer: a
run of an edited tree, a filter that matched nothing and a program that never ended are none.

**What it would have asked, and what that costs.** Ten branches, their heads of 2026-12-28, by the processor seconds
runs of the same programs took. What the branches had spent by then on runs of their own, those of earlier heads
included, is 23,757 s in 82 runs.

| Branch | Commits | Files | Tests owed, in programs | Seconds | Spent by hand |
|---|---|---|---|---|---|
| `harness-line-on-1340` | 35 | 202 | 101 | 8,804 | 2,645 |
| `suite-includes` | 4 | 37 | 58 | 4,413 | 2,869 |
| `one-read-per-shape` | 7 | 42 | 23 | 3,267 | 3,058 |
| `one-run-every-lint` | 2 | 24 | 12 | 2,444 | 0 |
| `bazel-materialized-trees` | 3 | 27 | 6 | 909 | 3,649 |
| `history-overlaps-by-bisection` | 1 | 7 | 4 | 788 | 2,250 |
| `one-compile-command` | 1 | 5 | 6 | 580 | 4,191 |
| `kit-answers-nobody` | 1 | 1 | 1 | 474 | 474 |
| `filter-rows-held-once` | 1 | 1 | 1 | 30 | 4,621 |
| `kit-sends-as-it-joins` | 1 | 2 | 0 | 0 | 0 |
| together | 56 | 348 | 212 | 21,709 | 23,757 |

The rule for a name that several files have was made narrower after this count: such a name counts by its directory. It
takes one check of 133 s from these ten, and each find of the third row below was asked again and is still found.

The number of filters is not the price. The unit tests of a package are one program, and 294 of them ran in 2.4 s: the
rest of such a run is the compile and the link. So the price is counted by the program.

**Which reason found the red ones.** The red runs since 2026-12-26 that bx kept, 68 commits: for each
red test and each crate that was refused or did not compile, the nearest reason that has it asked for. A check that two
reasons ask for stands in the seconds of both.

| Reason a check is owed | Seconds for the ten | Red found | In commits | A run is owed |
|---|---|---|---|---|
| a test file that changed | 5,855 | 58 tests | 28 | yes |
| a module that changed | 6,971 | 12 tests | 5 | yes |
| a file that a test names | 11,351 | 5 tests | 5 | yes |
| a module that test files share | 553 | none | 0 | no: named only |
| a package that changed: its lint | 2,836 | 32 crates | 31 | at the stack |
| no reason of these | | 27 tests | 7 | |

- *What the table does not say.* A red run is recorded only where somebody chose to run it, and what was chosen was
  mostly the file just written. So the first row is flattered, and the third is held down: those are the checks the
  lists by hand left out.
- *The lints are owed once*, by the line that is submitted (`--stack`), because one lint of the workspace covers every
  branch in it. A branch is told which packages it will read. That lint has to name the features of its gate: without
  them it reads no code behind `ffi`, `remote-cache`, `wss` and `alloc`.
- *What the one lint cannot say.* Cargo warns of a crate among `[dependencies]` that only the tests of a package use,
  but a run of all targets passes two of them: one that only the unit tests use, and one that a crate among the
  `[dev-dependencies]` takes too. A landing of 2026-12-28 was sent back for one of the second kind, 47 minutes in, that
  the lint of the workspace had passed. So `--stack` reads the commands of `workspace-compiles` and has each one owed
  that refuses a warning and asks for fewer than all targets. The gate has one such command, its second, which compiles
  nothing after its first (the amendment of 2026-12-28 on the compile of the workspace).
- *What no reason finds.* Of the 27, 21 are tests of what the generator writes, red by a change of the generator that
  they name nowhere; five judge every file of the repository and one every document. No text joins such a test to such a
  change. The run of the whole suite in hosted CI is what finds them, and this program does not replace it.

**The three reasons refuse on one condition: the program's list replaces the lists by hand.** The ten branches owe
21,709 s of tests by it, where they spent 23,757 s by hand, so it costs nothing as long as nobody runs the old list
beside it. Run beside one, it doubles what is asked of the build machines, and that is not what was decided. So a
reason that found red refuses, the dearest too: a file that a test names.

**What reopens it: fifty commits judged by the program.** Each answer it leaves holds, by reason, how many checks were
green, red and without a run (`found`). After fifty, a reason that refused and never found a red run is `UNPAID`: it is
named and refuses nothing.

**No green reads as more than it is.** Where a file the generator is made of changed, the answer says beside its rows
that the whole suite judges generated text and that hosted CI runs it after the landing. Which files those are is read
of the build of the generator's program, as the gates read it.

**Asked once, read by whoever has seconds.** An answer takes most of a minute, and a hook has ten seconds. So the
program leaves its answer under git's common directory, by the name of the head, of what was asked, and of the digest
of the files that decide; `--answered <commit>...` reads it. It covers the commits of its line. The content of a commit
never changes, so a green answer stays. One of another version of the program is no answer, and no fault of the author
either: where the other version was green, the reader says so, ends with 3, and names the command that asks this
version in the author's checkout. That starts no run, since the runs answer by content. It is a note between programs
of one machine and no lock: whoever writes the file by hand has answered to nobody.

**What holds it**: the program's own cases, which `a_line_of_commits_names_the_checks_it_owes` runs.

## Amendment, 2026-12-28: a third cut of the generator does not pay, and a library is a module only where one is built

The generator was cut twice for the sake of `workspace-compiles` (docs/adr/0245). This says what the edges that are left
would save, so that the question is not computed again until the figures move.

**What a line costs after the second cut**, in processor seconds of the gate's three commands together, one run each, on
one core: 1,009 after a line of the core, 768 after a line of the emitter, 821 after a line of the Rust runtime, and
1,897 from empty.

**Which landings would feel a cut.** Read from main for the 16 days before 2026-12-28: 1,757 commits in 121 landings.
590 commits and 90 landings change something the generator is compiled from. 78 of the 90 change the core. The emitter,
the judges and every build script stand on it, so there no cut above it spares anything.

| Edge that would go | Spared where it helps | Landings it helps | Spared by a landing on average |
|---|---|---|---|
| The formal judges on the emitter | 35 of 768: the judges are not checked again | 10, where the emitter moved and neither the core nor the judges | 3 s |
| The build scripts on the printers of the languages they do not write | about 370 of 768: the scripts 238, the emitter they link 75, the scenarios' library 52, the commands 9 | 1, where only such a printer or its templates moved (29 commits) | 3 s |
| The formal judges on the Rust runtime | 37 of 821 | 3, where the runtime moved and nothing of the generator | 1 s |

**None is cut.** The second is the largest by far where it helps, and the largest rework: the entry of the emitter would
have to be handed its printers by whoever links it. The question is open again when more landings leave the core alone.

**What pays more is no edge.** The library of `sce-rust-scenarios` was checked again after every line of the generator,
52 of the 768 s and 53 of the 1,009, though its build script had written the same tree. The same library with its unit
tests came from the compile cache. The manifest stated `crate-type = ["cdylib", "rlib"]`, for the module the wasm32
lane loads, and a type stated there is a type of every build. sccache keeps no crate that has a type other than `rlib`
and `staticlib`, since the system linker makes those from inputs it does not know. It looks at the types and not at
what is asked for, so a check is refused as well (src/compiler/rust.rs of sccache 0.18.0, which the build machines run).
docs/adr/0237 counted 46 s of this library among those the cache had and did not give in time. The cache never had it.

**So a library states `rlib`, and the build that wants a module asks for it**, by
`cargo rustc --lib --crate-type cdylib`, as the C++ build has the generator's static library (docs/adr/0242). What
builds the scenarios' module and the browser node's is scripts/gates/wasm32-scenarios.sh. It spares up to 52 s in a
landing that changes the generator and leaves that tree as it was, so at most 39 s by a landing on average: where the
generator writes the tree otherwise, the library is compiled for a reason.

Three members keep a `cdylib` in their manifests. `sce-build-wasm` is built by wasm-pack, which refuses a package that
states none. `sce-mls-capi` and `sce-rust-peer-capi` are loaded by other languages, whose builds and tests each make the
library by `cargo build`; neither is among the 25 largest compiles after any of the lines above.
`a_library_is_linked_as_a_module_only_by_the_build_that_asks_for_one` holds the list.

## Amendment, 2026-12-28: the compile of the workspace is one command again

**Why there were three.** The amendments of 2026-12-26 on this gate parted the command so that the generator's library,
built for the build scripts that link it, did not stand beside its own check: 9,867 and 4,775 MB. One command had
needed 14,194 to 15,842 MB. The generator was one crate then.

**What that rests on is gone.** ADR 0245 has cut it into crates. The largest compiles of the workspace, each at its
peak, as `scripts/measure_compile_peaks.py` read them on 2026-12-27, one compile at a time:

| crate | built, MB | checked, MB | checked with its unit tests, MB |
|---|---|---|---|
| `sce-gen-core` | 3,625 | 2,233 | 3,085 |
| `sce-gen-emit` | 2,765 | 1,618 | 2,072 |
| `sce-rust-scenarios` | | 3,329 | 3,162 |
| `sce-rust-tests` | | 2,026 | 2,010 |

The four checks with unit tests are 10,329 MB together, and they stand in one command, the last, in either form.

**Read on eight cores,** both on 2026-12-28, from an empty directory, with a compile cache that answered nothing:

| the script | took, s | processor time, s | cores used | needed, MB | the whole run needed, by bx, MB | waited for a core |
|---|---|---|---|---|---|---|
| three commands | 837 | 1,959 | 2.3 | 11,421 | 11,866 | 31.6% |
| one | 575 | 2,049 | 3.6 | 10,313 | 10,570 | 23.4% |

**So the script runs one command,** `cargo check --workspace --all-targets --keep-going`. It ends 262 s sooner. The
first of the three took 344 s at 1.3 cores: it waited for the core and then for the emitter, and what could have been
compiled beside them stood in the commands after it.

- **Each form was read once,** on a machine it shared, and the three commands waited longer for a core. So the 262 s
  are not all the form's. By the model below the difference is 125 s with nothing waited for.
- **It was to be taken if it ended sooner and needed no more than the three,** which was settled when their figure was
  known and its own was not. The condition written first was a need of 11 GB at most. The three do not meet that
  themselves, so it would have refused both forms.
- **The readings are of a tree in which a build script links no judge** (ADR 0245, the amendment of 2026-12-28 on
  that). Where it still links them, `sce-gen-formal` and `sce-build` are built as well before the longest scripts
  start. That was not read.
- **The generations of the declared trees came from their store.** A landing that changes the generator runs them.
  After one line of the emitter the one command took 364 s and 1,273 s of processor time, and needed 9,287 MB.

**A second command compiles nothing and asks what the first cannot answer.** Cargo's `unused_dependencies` names a crate
among a package's `[dependencies]` that its library and programs do not use. It says so in a check of every target too,
but for two kinds:

- **One that only the unit tests use.** A check of every target checks the library again with its unit tests, and cargo
  counts that check as one of the library.
- **One that a crate among the `[dev-dependencies]` takes too.** That second check stands on those crates, and cargo says
  nothing of a crate that another one brings in as well, since it may be named to turn a feature on. The dependency the
  landing of 2026-12-28 was sent back for was of this kind.

The second of the three commands asked for no test, and that is what the landing was told by. The script now asks
`cargo check --workspace --lib --bins --examples --keep-going` after its one command, and past a red one. All it asks for
was made by then, with the same features: `--examples` has cargo count the `[dev-dependencies]` in. On crates of the
test's own it names both kinds, twice in a row, and compiles nothing; the second kind through sccache as well
(`a_dependency_only_tests_use_is_named_where_no_test_is_asked_for`). How long it takes in this workspace was not read.

**What one command gives up is a bound.** It has the check of a library beside the check of it with its unit tests. Of
all compiles that wait for none of the others the largest are, with each at its peak, those of 1,000 MB and more:

| the script | four compiles, MB | eight compiles, MB |
|---|---|---|
| three commands | 10,329 | 14,282 |
| one | 11,809 | 17,953 |

At the peak of its reading both checks of `sce-rust-scenarios` stood together, 5,013 MB, beside tests of
`sce-forge-conformance`. At that of the three commands it was three of the four checks named above, beside such tests.

**`peak_gb` stays 13.** It is the largest reading with 2 GB above it, 12.6.

**What was computed before,** in GB, and in seconds of the compiles' own time: the units of the tree laid over the cores
sixty times, with their lengths and their order varied. The first figure is the median, the one in brackets is reached
by one in twenty:

| the script | eight cores | four cores |
|---|---|---|
| three commands | 9.1 (11.4), 408 s | 6.5 (8.1), 619 s |
| two: libraries and programs, then every target | 9.4 (11.5), 355 s | 6.4 (8.1), 550 s |
| two: the generator's build, then every target | 9.3 (11.2), 390 s | 6.6 (8.7), 603 s |
| one | 9.7 (11.3), 283 s | 6.9 (8.4), 523 s |

The one command's need was read between its two figures, and that of the three at the second. The times were read at
twice what was computed: neither run had the eight cores to itself. The one command is the shorter by both.

**What holds it.** The self-test's `every-target-is-checked-by-one-command` holds the script to that command and the one
after it, with the features of the lint and `--keep-going`. It takes the place of
`the-generator-is-built-before-it-is-checked` and of the rule that a command before the last refuses no warning (ADR
0053, the amendment of 2026-12-28): there is none before it. The statement of `debug` for what a build script links stays in the root manifest, and
`every_package_of_the_generator_is_built_alike` holds it as before: it gives every command one generator, those a person
runs among them.

**What was not taken.**

- **Two commands that compile.** By the figures computed they need no less than one and take longer.
- **Four compiles at once.** It is the one thing here that lowers the need, by some 3 GB, and it takes 240 s more. The
  need decides how long a landing waits for a place, so this is the choice to come back to if it grows.

## Amendment, 2026-12-28: a library of generated text has no test target

**What was found.** The one command asks for every target, and cargo takes a library with a test target for two: the
library, and the library with its unit tests. Read with `scripts/measure_compile_peaks.py`, eight cores asked and nine
given on a shared machine, a compile cache that answered nothing, after one line of the emitter: 370 s, 1,294 s of
processor time. Two of the second checks were of libraries that hold what the generator wrote:

| the library, checked with its unit tests | CPU s | need, MB | from, to (s) | its tests |
|---|---|---|---|---|
| `sce-rust-scenarios` | 53 | 3,247 | 200, 272 | 8, of the replay |
| `sce-rust-tests` | 34 | 2,001 | 307, 352 | none |

The second was the last link of the longest chain. It waits for the crates the tests name, `sce-rust-scenarios` among
them, and in the last tenth of the time little ran beside it.

**What is decided.** A library whose build script links the generator states `test = false` and `bench = false` in its
`[lib]`, and its tests are files of `tests/`. Both are stated because `--all-targets` asks for a library with its unit
tests on either. Beside the two these are `sce-forge-conformance`, `sce-deploy-conformance`, `sce-feature-conformance`
and `sce-browser-node-kit`, whose libraries hold no test. The eight tests of the replay are
`backends/rust/scenarios/tests/replay.rs`: each asks for what the library offers its callers.

**What stays as it is.** Four libraries with generated text among their modules are written by hand for the rest, and
their unit tests read their private parts: `sce-rust-mesh`, `sce-rust-world`, `sce-server-suite` and `sce-specs`.

**What it gives up.** A `#[test]` written into one of the six libraries is run by nothing, so none may be there.

**What was not read.** The compile without the two checks. They are 87 s of processor time less by the table; how much
shorter the command is depends on what else waits, and is for the next reading.

**What holds it.** `a_library_of_generated_text_has_no_test_target`, which reads the members and their dependencies of
cargo, and holds the four to a list with their reasons.

## Amendment, 2026-12-31: a filter takes a test, and a test of the derived tree is hosted CI's

**What was found.** Two kinds of check that no run could answer held four lines of commits back. A module that is
compiled for tests alone and holds no test of its own had its name owed as a filter, which takes no test, and a run
that takes none is no pass. And a test that compares the models an action of `bx.toml` derives with what declares them
is red on every branch that declares a new one, since the queue derives them and a branch does not.

**What is decided.** A filter that takes no test is widened to every unit test of its target: what such a module changes
is told by the tests of those that use it, and no text says which those are. A target with no test owes none, and the
lint compiles it. A test that judges derived files says so above it (`// judged-after-derivation: <action>`); where a
changed file is an input of that action, its failure is named beside the answer and refuses nothing.

**What it gives up.** Such a test failing for a reason of the branch's own is not refused at the pick: hosted CI finds it
after the landing. **What holds it.** The cases of `owed_checks.py --self-test`.
