# A C11 value answers its chain's entries by a count and an entry at a place (ADR 0229, amendment of 2026-12-26)

The header of a codec whose chain states which entries it admits, and whose fields are gated on that chain's entries
(`extensions.has(0x12)`) or decided with it by one flag, did not compile: its accessor read a member the value holds
nowhere. It compiles now.

## Who it concerns

It concerns a C11 consumer that calls `<codec>_<chain>_entries(self, &len)` of a codec whose chain states which entries
it admits. A consumer that calls `<codec>_kept_<keep>`, `<codec>_<chain>_shows` or `<codec>_decode_admitting` alone
changes nothing. No byte a codec reads or writes moves.

## What to do

- **`<codec>_<chain>_entries` is gone.** `<codec>_<chain>_entry_count(self)` answers how many entries the value holds,
  and `<codec>_<chain>_entry_at(self, at)` the one at `at`, `NULL` past the last, in the order the frame holds them:

  ```c
  for (size_t at = 0u; at < msg_extensions_entry_count(&msg); ++at) {
      const msg_extensions_entry_t *entry = msg_extensions_entry_at(&msg, at);
      /* what the loop did with entries[at] */
  }
  ```

- Take no entry's address as a place in an array: a value may hold one entry of the chain as its place among the
  others, and `entry_at` answers that one from a constant. An entry a kept identity names is the one `entry_at` answers
  at its place, so the two compare equal.
