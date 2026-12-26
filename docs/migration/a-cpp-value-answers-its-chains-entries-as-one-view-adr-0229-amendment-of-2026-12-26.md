# A C++ value answers its chain's entries as one view (ADR 0229, amendment of 2026-12-26)

The struct of a codec whose chain states which entries it admits, and whose fields are gated on that chain's entries
(`extensions.has(0x12)`) or decided with it by one flag, did not compile: its accessor read a member the value holds
nowhere. It compiles now.

## Who it concerns

It concerns a C++ consumer that calls `chain_entries_<chain>()` of a codec whose chain states which entries it admits,
and either names the type it answers or reads its `data()`. No byte a codec reads or writes moves.

## What to do

- `chain_entries_<chain>()` answers a `::SCE::Forge::ChainEntries<Entry>`, which was a
  `::SCE::Forge::Span<const Entry>`. `size()`, `empty()`, `[at]` and a range `for` read it as they read the span; a
  consumer that wrote `const auto` for it changes nothing.
- It has no `data()`: a value may hold one entry of the chain as its place among the others, so the entries are not
  always one array. To find where an entry `kept_<keep>()` answered stands, compare its address with `&entries[at]`
  in place of taking it from `data()`.
