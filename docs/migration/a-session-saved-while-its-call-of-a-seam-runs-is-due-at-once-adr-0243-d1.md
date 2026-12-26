# A session saved while its call of a seam runs is due at once, ADR 0243 D1

A call of a seam that waits ends with the process that runs it, and the restore of its session makes it again under the
identity it had. The store kept the call's deadline as the moment the session comes due, or nothing for an operation
without `within`, so a session whose process was killed or stopped during its call waited for that moment or for an
input. `Checkpoint::earliest_due` now answers `DUE_AT_ONCE` for it, and the next process loads it at its first look at
what is due.

## Who it concerns

- A server whose machines call a seam operation of `waits="true"` from a keyed pool, a generated one included.
- A host of its own over `checkpoint::next_wake` and `checkpoint::wake_due` that keeps such a session in memory while
  its call runs.
- No other host: a session with no such call is due when it was.

## What to do

- Over a pool, nothing. After a start, expect the world of the seam to be asked at once for each call the process
  before left running, and not at the call's deadline or the session's next input.
- A host of its own passes over the sessions it holds in memory when it reads what is due, as it does already for one
  whose last checkpoint held an envelope not yet released.
- A session saved by the version before keeps the due it was saved with until its next checkpoint.
