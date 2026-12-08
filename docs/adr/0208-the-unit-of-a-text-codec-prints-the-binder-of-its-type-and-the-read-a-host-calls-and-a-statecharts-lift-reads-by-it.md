# ADR 0208 — The unit of a text codec prints the binder of its type and the read a host calls, and a statechart's lift reads by it

- Status: Accepted (2026-12-08), under the owner's standing rule: the most long-term correct, textbook structure, cost
  ignored.
- Requested by: a downstream consumer, for the texts a function of its host reads outside any statechart (a rate, a
  time, a key expression, a locator, a selection of interfaces), on a target with no heap. Eight rows of its census
  wait on a typed read a host can call.
- Built: on Rust, the one lane that reads a text by a plan (ADR 0163, "Decided while building step 6", item 10), in
  the landing that adds this record.
- Amends: ADR 0163, "Decided while building step 6", items 6 and 7 (where the binder of a text codec is printed, and
  what a lift's statement holds), which gains an "Amended by: ADR 0208" line.
- Related: ADR 0163 (D3, a rule binds its parts to a value; D6, one reader and one binder over the plan, in bounded
  space with no heap; D12, a statechart reads a text into a value), ADR 0086 (section 16.3: a value's storage is its
  holder's), ADR 0097 (a generated tree is a build output), ADR 0149 (the scanners a plan's points hold).

## Context

What exists, read from the tree at `21843283940`:

- **The unit of a text codec is its plan.** `sce-build` prints a codec of `sce:encoding="grammar"` as a Rust unit that
  holds the scanners of its points, its nodes and `PLAN`
  (`tools/codegen/templates/forge/rust/codec_grammar.rs.jinja2`). The runtime's one walker,
  `sce_forge_runtime::grammar::text::read`, reads a text by a plan and hands each token and each begun place to a
  `Bind`, by the number of its site.
- **The binder is printed only where a statechart lifts.** The lowering of `<sce:lift codec>` printed the binder into
  the machine, as `<Machine><Codec>TextBind`, over the machine's own types (ADR 0163, "Decided while building step 6",
  item 7), with the workspace and the steps as arrays of the statement's frame (item 6).
- **A host that reads a text from a function has no binder.** It can name `PLAN` and call the walker, and must then
  write `impl Bind` by hand: a `match` on site numbers. A site's number is the order the build met it in (item 1), and
  no name. A grammar that gains a field before another renumbers every site after it; the hand-written binder still
  compiles, and writes each token into the field that held the number before. Nothing refuses it: the defect is a
  value in the wrong field of a record.
- **A second binder would be the same decision twice.** The steps from a site to its place in the value (a field by
  its name, an option through its present value, a list through its last element, a union through its case) are a
  reading of the plan and the type. Written once in the machine and once for a host, the two would have to agree, with
  no judge of it.

## Decision

**D1. The unit of a text codec prints the one binder of its type.** Below `PLAN`, the unit declares `Binder`, private
to it, and its `impl Bind`: one arm of `token` for each site a token is read at and one arm of `begin` for each site a
place is begun at, each written to where the site's steps lead, as item 7 states them. The arms are printed from the
plan the same generation printed (`forge::grammar_codec::RustBinder`), so a grammar that moves a site moves its arm in
the same unit: no file outside the unit holds a site's number. A site no arm names ends in `disagrees()`, a defect of
the generator.

**D2. The unit names the type it reads into.** `Value` is the codec's `sce:type` as the units of its imports declare
it (`super::<record>::<Record>Payload`, a union's or an enum's own type), spelled by the helpers every printer of a
unit's types shares (`forge::schema_unit_type`). Where the type holds a text, a byte string or a list, `Value` takes
the storage of its holder as its parameter, `Value<SceStorage>`, as the record's own unit does (ADR 0086, section
16.3): a caller with no allocator names `Inline`.

**D3. `read` is the entry point.**

```rust
pub fn read<'w, SceStorage: ListStorage, const TABLES: usize>(
    text: &str,
    workspace: &'w mut Workspace<TABLES>,
) -> Result<Value<SceStorage>, Refusal<'w>>
```

The read starts from a blank value of the type (D6), walks `PLAN` with the binder over it, and returns the value only
where the walk succeeds: nothing of a refused text reaches the caller (ADR 0163, D6). The refusal is the runtime's
`Refusal` (its code, the byte offset, the bound broken, and the place as the steps the pointer is written from); it
borrows the workspace, where the steps are. The names are the unit's own, with no prefix of the codec: a unit is a
module, and its caller writes `codec_semver_text::read`.

**D4. The workspace is one value the caller holds, sized by the unit.** The runtime gains
`grammar::text::Workspace<TABLES, DEPTH>`: `TABLES` bytes for Reps's tables and `DEPTH` steps. The unit names it at
its plan's depth, `Workspace<TABLES>`, and prints `const fn workspace_bytes(len)`, the bytes of tables a text of at
most `len` bytes takes, so a caller writes `Workspace::<{ workspace_bytes(64) }>::new()` and names no constant of the
plan. The bound is the plan's, held in both directions:

- a workspace whose tables hold less than the empty text's does not compile (an assertion in a constant of `read`);
- a text longer than the tables serve is refused before a byte is read, as `TooLong`, its bound and its offset the
  longest length they serve (`grammar::text::longest_text`) and its place the whole value. The runtime's `read_in`
  does both and then calls `read`, the walker over slices, which stays for a caller that sizes its tables when it
  runs.

A plan that tabulates no point takes no tables, and its workspace serves every text.

**D5. A statechart's lift reads by the same entry point.** The lowering of `<sce:lift codec>` prints no binder and
names no plan. Its statement holds a workspace of the unit's, sized by `workspace_bytes(N)` at the bound `N` of the
text it reads, calls the unit's `read`, and makes the value read the machine's by the crossing a payload received from
another machine already takes from a unit's types to a machine's (`composed_lowering::from_unit`), in the storage the
machine holds its own in; the location is replaced whole only where the read succeeds, and a refusal is written as
before. So a text is bound to its type in one place, whoever reads it. The judge of the statement is unchanged: check
4 is still held at the text's bound (item 2), and a lift never meets D4's refusal, since its tables serve its text's
bound.

**D6. Every type a unit holds has a blank value.** A read starts from one and a begun place is written as one: zero
for a number and a decimal, `false`, the first variant of an enum, the empty text, byte string and list, an absent
option, a record of such values, and a union in its first case. A grammar binds texts and integers (ADR 0163, D3), but
a union's first case may be one no rule reads, and its record may hold any type a unit holds, so the blank value is
defined over all of them and not over the types a grammar binds. A type no unit holds a value of leaves the codec
without a binder, refused by name on the codec (`generate/unsupported-feature`). No diagnostic code is added.

**D7. The unit is `no_std` with no heap.** It names `::core`, the runtime's `grammar::text` (the feature
`grammar-text`) and `sce_portable_bytes`, and nothing of `alloc` or `std`. `scripts/check_noalloc_codec.sh` compiles
the units of a fixture codec, with a caller of its `read` whose workspace is on its stack, as a `#![no_std]` crate
with the `alloc` feature off.

**D8. Lanes.** Rust alone, the one lane of `forge::print::TEXT_CODEC_LANES`. Every other lane prints no reader of a
text codec and refuses a lift by one as before; the entry point is each lane's to print when it gains the reader.

## Consequences

- A regenerated Rust machine that lifts by a codec no longer declares `<Machine><Codec>TextBind` and names neither the
  plan nor the runtime's `read`; what it reads, writes and refuses is the same, and
  `scenarios/static_lift_version.json` is unchanged.
- The value a lift reads is written once in the unit's types and crossed once into the machine's, where it was written
  into the machine's directly: a walk of the value, linear in its size, on a statement that is no hot path (ADR 0163,
  D6: no hot text codec is printed yet).
- Every name added is additive: `Value`, `Workspace`, `workspace_bytes` and `read` in a codec's unit; `Workspace`,
  `longest_text` and `read_in` in the runtime. `PLAN` and the walker over slices keep their form, so a host that wrote
  its own binder still compiles; it is the form this record replaces, and `docs/SCE_CODEC_CONSUMER_MIGRATION.md` says
  how.
- The helpers that spell a unit's types (`rust_payload_path`, `rust_union_type`, `rust_scope_type` and their siblings)
  moved from the view's printer to `forge::schema_unit_type`, where the view's printer and the binder both read them.

## How it is held

- A host crate reads by the entry point:
  `backends/rust/scenarios/tests/a_host_reads_a_text_by_the_entry_point_of_its_codec.rs` reads versions by
  `codec_semver_text::read`, naming no site and no plan's table, and holds the refusals to the ones the lift's
  scenario keeps.
- The binder moves with the grammar: `the_binder_moves_with_the_grammar_it_is_printed_from`
  (`sce-build/tests/a_text_grammar_is_checked_to_read_every_text_one_way.rs`) compiles one record under two grammars
  that read its fields in the two orders, and each unit's arm of a site writes the field that site reads.
- One binder: `rust_writes_a_lift_by_a_codec_as_a_read_by_its_plan`
  (`sce-build/tests/a_text_is_lifted_by_the_grammar_of_its_codec.rs`) holds the machine to the unit's `read` and to
  declaring no `Bind`.
- The workspace: the runtime's tests of `longest_text` and `read_in`
  (`backends/rust/forge-runtime/tests/a_text_is_read_by_the_plan_of_its_grammar.rs`), the read counted to take nothing
  from the heap.
- `no_std`: D7's crate, compiled by the gate `codec-no-alloc`.

## Alternatives considered

- **Exporting the machine's binder.** A host would depend on a machine to read a text, and the binder's types are that
  machine's own. Refused: the codec is the unit that knows its type.
- **Naming each site by a constant of the unit**, and leaving the binder to the host. A renumbered site would then
  follow its name, but the steps from a site to its place are still written by hand, once per host, and a list read
  through its last element or a union through its case is where a hand-written binder errs. Refused: the build holds
  the plan and the type, and prints what follows from both.
- **A second binder for the machine's types**, kept beside the unit's. Two readings of one plan with no judge that
  they agree. Refused; the crossing from a unit's types to a machine's exists, and a lift takes it.
- **`read` over two slices**, the tables and the steps, as the walker takes them. The caller would have to know the
  plan's depth, and steps too short are a panic where a type can say them. Refused for the entry point; the walker
  keeps that form for a caller that sizes its tables when it runs.
- **A workspace the read allocates.** No heap is the request. Refused.
- **The value through a parameter the read writes.** A refused text would leave what it had read so far in the
  caller's value, which ADR 0163, D6 forbids. Refused: the value is returned, and only where the read succeeds.
- **A blank value only for the types a grammar binds.** A union whose first case no rule reads would leave its codec
  without a binder for a reason its author cannot see in the grammar. Refused (D6).
