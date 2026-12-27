# ADR 0251 — A mutation round shares its build with the casefiles of the same tests, a night judges what was judged longest ago within a budget, and a red the push should have found is a defect of the selection

- Status: Accepted (2026-12-27), D2 and D3 with the conditions the review set. D1 is built; nothing else of it is.
- Date: 2026-12-27
- Scope: `.github/workflows/mutation-rounds.yml`, `scripts/gates/mutation-rounds.sh`, `scripts/mutate`,
  `scripts/lib/mutation_rounds_cost.sh`.

## Context

A push judges the casefiles it could have changed, at most 16 jobs of them, and leaves the rest to a daily sweep of a
seventh of the corpus. That sweep does not run: a seventh is 120 to 145 jobs, 8600 to 11200 job minutes, 38 to 90 hours,
and it is due every 24. Of nine finished sweeps five were replaced while they waited. The corpus is 634 casefiles in
about 950 jobs, 72000 job minutes.

**Where the minutes go.** Read from the logs of the two sweeps 51180011917 and 50926213926: the 228 jobs of 276 whose
baseline was green, 17686 minutes. The setup is from a job's first line to its green baseline; the restore build of the
last case, from the last verdict to the end, is the only one a log shows apart.

| runner | jobs | cases | minutes | setup, sum | setup, median and most | one case | its restore build |
|--------|-----:|------:|--------:|-----------:|-----------------------:|---------:|------------------:|
| ctest | 77 | 192 | 7772 | 3887 | 34 to 56, 129 | 20 | 12 |
| cargo | 111 | 571 | 8416 | 1772 | 14, 55 | 12 | 5 |
| go, pytest, gradle, swift | 40 | 174 | 1498 | 690 | 15 to 44, 44 | 5 | 2 |

- **The setup is 36% of all minutes.** With one setup for each set of tests a slice names, 3137 of its 6349 minutes
  remain: 18% of the whole is what sharing can save within a slice, and less where a set's cases fill more than one job.
- **The restore builds are about 28%**, taking a case's restore for the one the logs show. After each case the tree is
  built once more to show that the baseline is back, and the next mutant is built on that.
- The two causes of a slow ctest build that were repaired since (one processor of four, no compile cache in the image;
  ADR 0196, the amendment of 2026-12-27) are in these figures and not on main yet. They cut the setup and both builds.

So sharing the build is worth doing and is not the saving that decides everything: the restore builds are more.

## Decision

### D1. One job judges the casefiles that run the same tests

A job of the matrix holds a list of casefiles of one runner whose `mutation_ctest`, `mutation_tests` or like lines are
the same text, up to the minutes a job is scheduled into. The gate takes a list already (`SCE_MUTATION_ROUNDS`), and the
second casefile's baseline build finds the tree the first one restored. 634 casefiles name 438 such sets. A casefile
too long for one job is cut into shards as now.

Each casefile keeps its own verdict: a red one stops itself and not the next, except where its restore failed, which
ends the job, and the casefiles not begun are said to have no verdict.

As built: `scripts/mutate --declares` names the suite in one line, the selector with the environment and Miri where a
casefile declares them, since each moves the baseline. The lane gives a casefile to the first open job of its suite
with room for its cases, by the cost model, and a casefile that joins a job costs a push none of its 16. A casefile
that bounds its test binaries itself (`mutation_timeout`) has its job alone, for the promise of a shared job does not
count its bound. A round that a signal ended is taken for one whose restore failed.

### D2. The restore build is made once for a casefile, not once for a case

Within a casefile the sources are put back and compared with the snapshot after each case, as now, and the next mutant
is built on them: the build compiles the file put back and the file changed in one step. After the last case the tree
is built restored and hashed. The hash is of every product a later casefile of the job reads, the generator, the
libraries and what the tests load among them, and not of the test programs alone. Where one differs from the
baseline's, no verdict of the casefile stands: it is judged again with a build after each case, which says which case
left what, and the job begins its next casefile from a tree built anew.

A casefile that differed is named in the report and on the page of D3 with the product that did, and is judged with a
build after each case from then on, until its casefile or its targets move: it is not judged twice every time in
silence.

**What it gives up.** A build after each case shows, before case n is judged, that nothing of case n-1 is left in the
products. Without it the verdict of case n rests on the build system having seen case n-1 undone, by the time of the
file put back. The hashes at the end find a remainder that lasts; one that a later case's build happens to wipe is not
found, and a verdict between the two could be another case's. The build that is to be trusted for this is the one
every other verdict of the repository rests on.

Built only after D1, and only if the minutes are still there once the compile cache answers: a restored file is a
compilation the cache has seen. The first sweep on main with the two repairs decides it, by the same column of the table
above.

### D3. A night judges what was judged longest ago, within a budget

Each round leaves its casefile's verdict, the commit, the day and the minutes; a last job joins them to the page of the
night before, one line a casefile, and leaves the page as an artifact (as ADR 0250 D3 does, and for its reasons). The
next night takes from that page:

1. the casefiles with no verdict, then the red, then the green by the age of their verdict, the oldest first;
2. each with others of its set of tests while the job has room, for they cost their cases alone;
3. until 3000 job minutes are planned, by the minutes each casefile took last, and by the cost model where it never ran.

The missing and the red take at most half of the budget, and in each half the oldest goes first: a sweep had 50 reds
in 141 jobs, and a red that is judged again each night would stop the cycle. Eight jobs at once end 3000 minutes in
about seven hours, so no night replaces another. The page says the age of the oldest verdict and how many nights the
cycle takes at the minutes measured: 24 at today's.

### D4. A push judges what it could have changed, as now

What its limit of 16 jobs defers is marked on the page as without a verdict since that commit, so the next night takes
it first.

### D5. A red found at night is asked why the push did not find it

For a casefile that was green at commit G and is red at N, the gate's own selection is asked over the paths of G..N. It
names the casefile: a push deferred it or never ran it, and the night did its work. It does not: the selection missed
it, and the page says so with the casefile and the range, as a defect of what the casefile declares it reads.

## Order

1. The harness repairs, landed apart.
2. The two repairs of the build on main, then one sweep: the table again.
3. D1, then D2 if the table asks for it, each with the minutes of the same slice before and after.
4. D3 and D5 together, since both read the page. D4 with them.

## Rejected

- **The whole corpus every night:** 72000 minutes on 20 runners are 60 hours.
- **Fewer casefiles:** nothing says yet which of them say the same thing.
- **One build tree for all sets of tests:** the trees differ in the build outputs they ask for, and a job that builds
  the closure of all of them builds more than any one needs.

## What this does not know

How much of a cargo round's builds the compile cache can answer: `sce-build` is one crate and a mutant of it compiles it
whole. What a set's second casefile saves when it is run: the figures above are from jobs that never shared.
