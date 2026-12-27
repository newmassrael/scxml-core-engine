# ADR 0250 — A run of a model checker is judged once for what it reads: a lane keeps the runs of main by a key of the run and not of the judge, says each answer it reads with the run it came from, and shares out only what is missing

- Status: Accepted (2026-12-27), with what the review asked written into D1, D3 and the order. Built: each run of the
  two lanes says that it starts, that it ends and how long it took, and both lanes keep their runs
  (`scripts/lib/kept_runs.py`, `scripts/gates/genmc-queue.sh`, `scripts/gates/formal-models.sh`,
  `sce-build/crates/formal/src/formal/kept_runs.rs`).
- Date: 2026-12-27
- Amends, when built: ADR 0230 D2 (what a key holds) and D5 ("no lane reads the store"), for the store of a lane alone;
  ADR 0120 D3 (parts of a fixed count) for the two lanes named here.
- Builds on: ADR 0169 D6 (a record is keyed by everything its answer is a function of, nothing expires by time, what is
  no verdict is never kept, a sample is judged again), ADR 0226 D2 (a unit reads what it is staged with and no more).
- Scope: the lanes `genmc-queue` and `formal-models`: their workflows, `scripts/gates/genmc-queue.sh`,
  `scripts/gates/formal-models.sh`, and the runners `tlc.rs` and `apalache.rs` of `sce-build/crates/formal`.

## Context

- **genmc-queue has reached no verdict since 2026-11-28.** 306 runs in three parts, each cut at 80 minutes and, since
  2026-12-24, at 240. Which run takes the hours is not known: a part said nothing until its last run had ended.
- **formal-models: part 1 of 3 is cut at 150 minutes**, parts 2 and 3 end. Read from run 52015185817: 421 runs in about
  266 minutes, and four of them take 190: the Houdini entry of `DoorFlat` 63, `StoreQueue_two_fences.cfg` 58,
  `StoreQueue_live.cfg` 43, `StoreQueue_live_without_fairness.cfg` 28. The parts are spread by the states a run records,
  and those four are not where the states are.
- **Both lanes ran one run at a time** on a runner of four processors. The repair is written and has not landed on
  main (ADR 0196, the amendment of 2026-12-27 on a hosted gate's processors), so every minute here is to be read again.
- **Hardly any landing changes what is judged.** Of the 59 landings from 2026-12-20 to 2026-12-27, 9 touched
  `docs/formal`, none `tools/formal`, and 6 the queues' headers and harnesses.
- **The keys there are do not help.** ADR 0226's and ADR 0230's hold the digest of the generator's sources, every
  crate of them, and about 43 of the 59 touched one. Nearly every landing would move every key.

## Decision

### D1. What is kept is a run of a pinned tool

The unit is one run of TLC, of Apalache or of GenMC, not a unit of a manifest. Its key is what its answer is a
function of: the tool's pin and its Java runtime's, the arguments, and each file it is staged with by name and sha256,
the classes the judge gives TLC among them. The generator's digest is **not** in it: the generator writes the staged
files and the arguments, which are in the key, and reads the answer, which is read again by the generator of the day,
from the whole output the record holds. So a repaired reader judges an old run anew, and no change of the generator
that leaves a run as it was makes it again. ADR 0230's own store, a developer's, keeps its key.

The pins of TLC, Apalache, GenMC and Java are fields of the key by name, each with its version and the digest it is
admitted by, so a key says which tool answered. That a kept output is judged by the reader of the day is held by a test:
a stored output that passes turns red when the reading of it is changed, and no checker is started for it.

For GenMC the staged file is the text `clang -E -P` gives of the harness or mutant with the gate's flags, so a header
moves the runs that read what changed in it, and a comment moves none. An `assert` writes its file and its line into
that text, which would make a new key of every directory the gate works in and of every line added above, so both are
one constant in the text a run is named by. GenMC gives clang flags of its own, which its version fixes; a source that
asked for a macro of GenMC's could read them and the key would not show it, so the gate refuses one. The digest of
GenMC and of clang is that of the program the gate starts.

A run that is asked for a graph, whose answer is not its output alone, is made every time.

### D2. What is never kept

A run that ended with no verdict: out of memory, cut, refused by its parser, not started. And a violation found by more
than one worker, which the threads choose (ADR 0230 D4); so a run declared to violate is made with one worker, and its
answer is then a function of its key as a holding run's is. The same holds of a run that ends because an action left a
variable with no value: TLC ends as it does on an error of its own, but the variables it names are the answer such a run
is declared to give, so of one worker it is kept too.

The workers are in the record and not in the key. A record of one worker answers a run given any number; one of more
answers no run given one, since a run is given one worker where its depth is read, and only one worker's search tells it.

That GenMC explores in one fixed order is to be shown by
making each harness's runs twice before the first record is kept.

### D3. The store of a lane is an artifact of its last run of main

Every part leaves the records it made as an artifact, also when it is cut, and a last job, which runs whatever the parts
ended with, joins them to the store it began from and leaves the whole as one artifact of 90 days. A record names the
run, the commit, the seconds and the workers it was made with. An artifact and not the Actions cache: the cache of this
repository is at its limit and drops what was not read lately, and a lost store costs hours.

**Only a run of main writes it.** Two things hold that, and a test reads both out of the workflow and the script. The
job that joins runs on `refs/heads/main` alone and never for a pull request. And the reader does not trust a name: it
asks the platform for the runs of this workflow of this repository on the branch `main` whose event is a push or a
dispatch, and takes an artifact from such a run by the run's number. A pull request's run has the event
`pull_request`, whatever its branch is called and whichever fork it comes from, so what it leaves under the same name is
never listed. A pull request reads main's store and writes none.

**The records made still count.** The store read is the newest joined one that has not expired, whatever its run ended
with: a red run's records are answers too, and an answer that is not the declared one is kept where D2 keeps it, and is
red again from the store, by name, until what it reads moves. Beside it the reader takes the parts' own artifacts of each later run of
main, for a run that ended before its join. So a cut part loses the runs it was in and no other, and the next one goes
on from there: the lane reaches its verdict after some number of runs even where one run cannot hold it. Only where 90
days passed with no run of main is there nothing to read; the lane then starts from nothing, says so in its report, and
fills the store again over as many runs as it takes.

### D4. The report says what was read

A run read from the store is said on a line of its own, with the run and the commit it was made at. The last line counts
them: so many made, so many read, the oldest made on such a day. A green that read everything says so.

### D5. What is missing is shared out by the seconds it took

One job plans: it lists the keys, takes out what the store answers and spreads the rest, the longest first, over as many
parts as hold each to about 30 minutes, at most eight. The seconds are the record's under the run's name, for a run
whose key moved took about as long before; a run never timed counts as the longest there is. Nothing missing is no
part, and the plan's job is the whole lane.

For `formal-models` what is shared out is a unit of the manifest: an inductive entry makes its second run out of what the
first answered, and Houdini each of its runs out of the one before, so which runs a unit lacks is not known until it is
judged. The part that judges a unit reads those of its runs the store answers. The fixtures of the judges, the
quantities and the tests run by name keep nothing and are a job of their own.

A part cut at its limit names the runs it was in, from the lines each run now prints as it starts and ends. A run that
is longer than a job's limit alone is found that way, by name, and is repaired in its model: no split of the lane
helps it.

### D6. What holds the store to the truth

No clock judges the corpus again; the schedule of `formal-models` goes. In its place each run of a lane makes again the
record made longest ago that fits beside what it has to make. An answer that differs is a red that names both, and the
store is dropped whole, since a key that does not hold everything is not wrong once. A pin that moves moves every key it
is in, so a tool found unsound takes its answers with it.

## Order

1. Each run says that it starts and ends (written).
2. One run of each lane on main with four processors: the seconds of all 727 runs. The table goes into this record.
3. genmc-queue's store, plan and report, with a test that a header's change moves the runs that read it and no other,
   that a record cut short is not read, that what a pull request leaves is not read, and that the parts of a run that
   never joined are.
4. The same for `formal-models`: the runners first, with the test that a change of the generator moves no key and a
   change of a staged file, an argument or a pin does, and the test of D1 that a kept output is judged by the reader of
   the day.

## Rejected

- **A schedule** (one judgement a night): it judges the same bytes again and says nothing new.
- **ADR 0226's key with the formal crate's digest alone in place of the generator's:** the formal crate moved 5 times
  in the 59 landings and is what the lane judges with, but a key must then name which sources matter, a list a new
  call escapes. D1 needs no such list.
- **More parts of the present kind:** four runs hold 190 of 266 minutes; a part cannot be shorter than its longest run.
- **A longer limit:** 80 to 240 minutes changed no verdict.

## What this does not know

Whether one GenMC run takes hours or many take minutes; what TLC's four long runs take with four workers; how large a
record is (a run's output is not measured). Step 2 answers the three, and 3 waits for it.
