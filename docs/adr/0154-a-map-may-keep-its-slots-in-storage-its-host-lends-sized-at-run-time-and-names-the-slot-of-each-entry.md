# ADR 0154 — A map may keep its slots in storage its host lends, sized at run time, and names the slot of each entry

- Status: Accepted (2026-12-05, by the owner's delegation to the main session). Proposed 2026-11-28, written under
  the owner's standing rule (the most long-term correct structure, textbook in its foundations, cost ignored; decided,
  not asked) at the request of a downstream consumer, whose request named the decisions below; each is decided by the
  textbook rule. The acceptance takes D1, D3 and D4 as written, amends D2 (a 64-bit generation, a slot that would
  wrap retired, one 16-byte layout on every target) and makes its index SCE's one generational index, which ADR 0111
  D4's `SlotIndex` takes too, and decides the open question (C11 offers both lent storages); the section "Amended on
  acceptance (2026-12-05)" says each. The Rust step (Order of work, step 2) landed beside the proposal, and the
  acceptance's Rust and C11 steps land with it.
- Date: 2026-11-28
- Amends, once accepted (each amended document gains an "Amended by: ADR 0154" line in the landing that moves it):
  - ADR 0108 D4 "Storage": two storages a host lends, and a limit below the bound that the storage, not the
    document, sets (D1);
  - ADR 0108 D2: a host reads the slot each entry is held in; a document still sees no slot (D2);
  - ADR 0108 D4 "Storage" and D8: a map an algorithm builds for itself, and the copy a walk takes, is kept in the
    owned storage of the map it follows, which is that map's own storage for every storage that holds its slots
    (D3);
  - `docs/SCE_ACCEPTED_SUBSET.md` §2.15, the paragraph "Rust's map";
  - `docs/SCE_CODEC_CONSUMER_MIGRATION.md`, a section for the landing;
  - added on acceptance: ADR 0111 D4, whose `SlotIndex` is this record's index (64 bits, retired, one layout), and
    the link table ADR 0111 D1 saves as its generations, which widen with it; `docs/SCE_ACCEPTED_SUBSET.md`, the
    paragraph of the buffer pool; ADR 0110 D3, whose set gains a lent map.
- Scope: the Rust leaf crate `sce-portable-bytes` (`map`, and on acceptance `slot_index`), the Rust runtime's saved
  state, the Rust generator's algorithm lowering of a map (`sce-build/src/forge/rust_algorithm_map.rs`) and the Rust
  conformance harness. The C11 runtime (`sce/forge/map.h`, and on acceptance `sce/slot_index.h`), its conformance
  harness and the `c11-mcu` gate are step 3, and the buffer pool's templates of both lanes take the one index; no
  other lane changes (D4).
- Related: ADR 0082 (an algorithm writes into storage its caller holds), ADR 0086 (a bound is part of a type), ADR 0108
  (a map; D2, D4, D8), ADR 0111 D4 (a pool made over storage its caller holds, its count a value under the bound, and
  a slot index of a number and a generation).

## Context

A consumer is moving a session's tables (its subscribers, the replies it waits for, the declarations of its remote,
its queries, its tokens, its tables of ids) from hand-written code onto the map a generated algorithm writes
(`BoundedMap<K, V, N, S>`). Its C ABI is `no_std` and has no heap: when a session opens it borrows, from the
session's memory, as many rows of each table as the session's configuration gives, it allocates nothing after
that, and a table configured empty costs no byte.

What exists, checked at `0386870fe29`:

- **A map's storage is sealed, three ways.** `MapStorage` is `Inline` (`N` slots and `2N` index cells in the map
  value), `Heap` (grown under the crate's `alloc` feature) and `Linear` (`N` slots in the value, no index). A table
  bounded at the most any configuration allows reserves that bound in every session that holds it, however few rows
  the session was configured for, or it needs an allocator.
- **The generated algorithm is generic over the storage already.** It takes each map `&` or `&mut` as
  `BoundedMap<K, V, N0, S0>` with `S0: MapStorage` (ADR 0108 D4, amended 2026-11-21). But it builds each map of
  its own in `S0` and takes the copy a walk needs by `Clone`, both of which assume that a map of `S0` can be made
  from nothing.
- **No operation moves an entry** (ADR 0108 D8): a put takes a free slot, a remove gives it back, a rebuild of the
  index rewrites cells only. But the slot is not visible. A host that keeps state of its own beside each row (a
  handle table of its ABI) has no stable number for the row, and `MapCursor` names a slot with no generation, so a
  number kept past a remove names whatever entry takes the slot next.
- **ADR 0111 D4 has the pattern.** A pool is made over storage its caller holds, `Pool::over(bytes, c, l)`, its
  count `c` a run-time value under the build bound, refused past it; a slot crosses an interface as a `SlotIndex`,
  a number and a generation.

## The textbook structure

- **A container with no allocator is built over memory its caller owns.** Its capacity is the length of what it was
  given, and it never grows (the C idiom `init(buffer, length)`; in Rust, a container that holds a `&'a mut [T]`
  and lives no longer than `'a`). ADR 0082 and ADR 0111 D4 already give SCE this shape for lists and pools.
- **The type holds the bound, the value the limit** (ADR 0111, U16): one saved state means one thing on every build,
  and storage never grows.
- **A handle that crosses an interface is a generational index** (the slot-map pattern, ADR 0111): a number alone is
  reused once its slot is freed (ABA); a number paired with a generation that moves on each free is refused when
  stale.
- **A borrow is a lifetime.** In Rust a value made over borrowed memory carries the borrow's lifetime in its type,
  so the compiler refuses any use of it past the memory.

## Decision

### D1. Two more storages, in runs the host lends: `Lent<'a>` and `LentIndexed<'a>`

- **`Lent<'a>`** keeps the map's slots in a run of `LentSlot<K, V>` its host lends for `'a`, and no index: a lookup
  compares the key with each key the map holds, as `Linear`'s does, and hashes no key.
- **`LentIndexed<'a>`** keeps the slots in a run of `LentIndexedSlot<K, V>` and the hash index in a run of
  `LentCell`s, twice as many cells as slots, probed as `Inline`'s index is (ADR 0108 D8), so a full map leaves it
  half empty.
- **The limit is the run's length.** `BoundedMap::over(seed, slots)` (and `over(seed, slots, cells)` for
  `LentIndexed`) builds the empty map; its limit `c` is `slots.len()`, `0 <= c <= N`, read by
  `BoundedMap::limit()` (`N` in every other storage). A run of more than `N` slots is refused where the map is
  built (`LendRefused::PastBound`), and a run of cells shorter than `2c` likewise (`LendRefused::IndexShort`); a
  longer run of cells is used to `2c`. The cells are emptied where the map is built, so a run lent again holds
  nothing of the map it was lent to before. A put of an absent key into a map that holds `c` entries answers
  `Full`, which means here what ADR 0108 D4 says it means: storage is exhausted.
- **The map value holds no slot.** It holds its seed, the ends of its order, its free list, its count and the runs
  (each a start and a length), so its size does not depend on `N`, and a map lent no slot (`c = 0`) borrows no byte.
  `with_seed`, `FromSeed` and `empty_like` in a lent storage build that map, lent nothing, so `with_seed` stays a
  `const fn` for every storage.
- **What a document or a host sees is what it sees of an `Inline` map given the same operations**: the order, what
  each operation answers, the saved form and equality with a map of another storage, as the sentence that says it of
  `Linear` (ADR 0108 D4, amended 2026-11-22). Lent `c < N` slots, the map answers `Full` at `c` where an inline
  map does at `N`.
- **The host's types.** `LentSlot<K, V>`, `LentIndexedSlot<K, V>` and `LentCell` are public, each with an
  `EMPTY` constant and an `empty()` `const fn` to build a run from, and each `#[repr(transparent)]` over the slot
  or the cell the map reads, whose fields stay private. A map dropped drops the entries it left in its run
  (`LentSlot::holds_entry` is then false for every slot).
- **The storage stays sealed**; both are implemented inside the module, and the map's algorithm is still written
  once.
- **The shape of `MapStorage`.** The trait names a storage's slots by a generic associated type,
  `Slots<K, V, const N: usize>`, for keys and values of any type. A storage that carries `'a` would hold a
  `&'a mut [Slot<K, V>]`, which is a type only where `K: 'a` and `V: 'a`, and an implementation may not add to a
  generic associated type a bound its trait does not declare. Two shapes were open. The trait could take the key
  and the value (`MapStorage<K, V>`), so an implementation states `K: 'a`; every bound in the runtime, the saved
  state and each generated algorithm's signature would then spell `S0: MapStorage<K0, V0>`, for nothing the three
  storages that hold their own slots need. Or the lent storages hold each run by its start and its length, the
  lifetime in a marker: the outlives bound was proved where the map was built, by the `&'a mut [LentSlot<K, V>]` it
  took, and the map cannot outlive `'a`. This record takes the second: `MapStorage` keeps its shape and a generated
  signature takes a lent map unchanged. Its cost is one module-private type, the region, with two `unsafe` blocks
  (the shared and the exclusive slice it gives out) and the `Send` and `Sync` of the `&mut [T]` it stands for; the
  start is a raw pointer, so the region is invariant in its element type as the borrow is. The tests hold the
  invariants the blocks rest on: the run's address and length are the host's, the map takes no more slots than the
  run holds, and the host's slot and cell are laid out as the slot and the cell the map reads.

### D2. A host reads the slot an entry is held in, in the storages it lends

- **`MapSlot` is SCE's one generational index, `SlotIndex`** (amended on acceptance): `#[repr(C)] { slot: u32,
  reserved: u32, generation: u64 }`, `Copy`, 16 bytes laid out alike on every target, the number at offset 0, a word
  that is always zero at offset 4 and the generation at offset 8; C11's `sce_map_slot_t` is the runtime's
  `sce_slot_index_t`, the same bytes. A Rust test holds its size and offsets, and `_Static_assert` over `offsetof`
  holds the C11 type's. The number is below the map's limit, so a host indexes an array of its own of `c` rows by it.
- **An entry stays in its slot from the put that inserts it to the remove that takes it out.** In the code: a put
  of an absent key takes the first free slot or the next slot never taken and links it last; a put of a present key
  writes the value where it stands, as `get_mut` and a nested write do (ADR 0108 D12 item 2); a remove unlinks its
  own slot and frees it; a rebuild of the index and a reseed rewrite cells and stamps and no slot; a `Heap` map that
  grows moves its memory but numbers its slots as before. ADR 0108 D8 says no operation moves an entry; this record
  makes that a promise a host may rely on.
- **The generation belongs to the storages that name their slots.** `MapStorage::Generation` is what each slot keeps
  of how many times it was freed: `u64` for `Lent` and `LentIndexed` (amended on acceptance; `u32` as proposed), `()`
  for `Inline`, `Heap` and `Linear`. The
  slot handle is offered where a host lends the slots and needs it, the request that brought this record; no use of
  the three storages that hold their own slots asks for one, and such a use, when one comes, adds the generation to
  its storage then. So an `Inline`, `Heap` or `Linear` slot is as large as before this record and a position
  (`MapCursor<()>`, the default of `MapCursor<G>`) is one `u32`, which a test holds by `core::mem::size_of`, and
  nothing they do changes: a clear gives the slots back, and a clone copies the slots and the index as they stand.
- **The operations, in the lent storages.** `put` keeps its answer everywhere. Where `S::Generation` is `u64`:
  `put_slot` answers `(PutOutcome, Option<MapSlot>)`, the slot the entry is in after the put (`None` with
  `Full`); `slot_of(key)` answers the slot of a key held; `MapCursor::<u64>::slot()` the slot of a position of a
  walk; `at_slot(MapSlot)` the entry in a slot, `Option<(&K, &V)>` (`Option<&K>` for a set). Elsewhere they do not
  compile.
- **The generation moves each time a slot is freed** (a remove, a clear). `at_slot` answers `None` for a number of
  another generation, a slot that holds no entry, or a number past the slots the map took; so where a generated
  algorithm removed an entry and put another in its slot, the number the host kept for the first finds nothing.
  (Amended on acceptance.) The generation does not wrap: a slot whose generation would reach `SlotIndex::RETIRED`
  (C11 `SCE_SLOT_GENERATION_RETIRED`, `u64::MAX`) is retired as it is freed. It goes on no free list, no put takes it
  again, and it counts as taken toward the limit, so a map whose free list is empty and whose every slot was taken
  answers `full` below its limit; no slot is named twice by one generation, and "a stale number reads nothing" holds
  without an exception. A position of a lent map carries the generation it was read at, and `key_at` and `value_at` of
  one whose slot was freed and taken again panic, as a position read before a write of its map already does, rather
  than read the other entry.
- **A clear of a lent map frees every slot it took**, in order, so the slots of the entries it held move their
  generations and the next puts take the slots from the first, the order in which a map that gives its slots back
  takes them again; a slot the clear moves to the retired generation, or finds retired, it frees onto no list.
- **What it costs.** A slot of a lent map holds eight bytes more than the same slot without a generation before
  alignment (amended on acceptance; four as proposed): a `uint32` key and value, no index, 32 bytes where `Linear`
  holds 20 on a target that aligns a `uint64` to 8. A position of a lent map is a `u32` and a `u64`. A slot never
  freed is of generation 0, as a link to no slot is 0.

### D3. A map's copy, and a map an algorithm builds beside one, is kept in the map's owned storage

- **`MapStorage::Owned`** names the storage a copy of a map is kept in: the storage itself for `Inline`, `Heap`
  and `Linear`; `Linear` for `Lent` and `Inline` for `LentIndexed`, which hold their slots in the value and find
  a key the same way. A run is lent to one map, so a copy has no run of its own; and the lent storages exist for
  hosts with no heap, so `Heap` is no answer.
- **`to_owned_storage()`** copies a map into its owned storage: each entry in the slot it holds, the free list, the
  order and the seed. For a storage that is its own owned storage the copy is the slots and the index copied as they
  stand, as a clone always was; for a lent storage each slot is copied without its generation, which the copy, naming
  no slot, does not keep, and `LentIndexed`'s index is built again at twice the bound from the slots' stamps, no key
  hashed again. `Clone` is that copy where it is of the same type, `S: MapStorage<Owned = S>`, so a map whose host
  lends its slots is not `Clone`, and a clone of every other map is what it was.
- **What builds a map from nothing takes storage that holds its slots.** `widened_map`, the saved state's
  `map_from_saved` and `set_from_saved`, and `SavedValue` for a map or a set require `S: MapStorage<Owned = S>`.
  A host writes a lent map's saved form with `map_to_saved`, which takes any storage, and restores one by clearing
  it and putting the entries a map read back holds.
- **The generated Rust algorithm** builds each map of its own in `<S0 as MapStorage>::Owned`, the owned storage of
  the map its seed is drawn from, where it built them in `S0`, and a walk whose body writes its map walks
  `to_owned_storage()`, where it walked `clone()`. For a caller that lends `Inline`, `Heap` or `Linear` nothing it
  does changes; a caller that lends a map whose host lends its slots gets an algorithm that compiles and keeps its
  own maps in storage of their declared bounds, as an inline caller's does. The conformance harness runs every
  algorithm fixture that takes a map on `Inline`, `Lent` and `LentIndexed` maps.

### D4. Lanes

Rust lands with this record. C11 follows (Order of work, step 3). The heap lanes (C++, Kotlin, Go, Python, Swift, the
Interpreter) grow a map's storage and have no host that lends a run; nothing changes there, and a `MapSlot` is a
host API of the two lanes that hold a map in bounded storage.

## Not in scope

- A run that grows, or a lent map lent another run: a new run is a new map.
- A document reading a slot. ADR 0108 D2 stands for documents: no handle, slot or position leaves a map into a
  document's value.
- A lent map restored from a saved form in place, beyond the clear and the puts D3 names.

## Consequences

- A session lends each table exactly the rows its configuration gives, from memory it already holds, allocates
  nothing after it opens, and a table configured empty costs the map's few words and no slot.
- A host keeps an array of its own beside each table, indexed by `MapSlot::slot`, and a stale number reads nothing.
- A map in `Inline`, `Heap` or `Linear` storage is as large and does what it did (D2); a lent map's slot holds a
  generation, and its clear walks the slots it took.
- Code generic over `S: MapStorage` that clones a map now names `to_owned_storage()`, or bounds `S: MapStorage<Owned
  = S>`; `widened_map` and the saved-state readers take that bound. The generated Rust of an algorithm that holds a
  map changes as D3 says; no committed generated tree holds one.

## Alternatives rejected

1. **`MapStorage<K, V>`.** It states `K: 'a` with no `unsafe`, at the price of the keys and values in every bound of
   every crate and every generated signature, which the three storages that hold their own slots never needed (D1).
2. **`Inline` with a run-time limit.** It reserves `N` in every session whatever the limit, which is what the
   consumer cannot afford.
3. **`Heap` with a capacity.** It needs an allocator, which the consumer's ABI has none of after a session opens.
4. **A host allocator behind the map.** Rust's allocator trait is not stable, and "nothing is allocated after open"
   is a property of memory lent once, not of an allocator's discipline.
5. **The cursor's slot number alone as the handle.** It is reused once its slot is freed (ADR 0111, alternative 7).
6. **A generation in every storage.** It names the slot of a map of any storage, and costs every slot four bytes and
   every position four, eight where alignment rounds them (a `uint64` key and value with an index, 40 bytes to 48),
   on maps whose hosts never read a slot; with the generation the acceptance made 64 bits, eight bytes a slot and a
   position. The slot handle is an extension point added where its use is; the second use adds it to its storage
   (D2).
7. **`Clone` of a lent map into a map lent nothing, or a panic.** The first loses every entry silently; the second
   fails at run time what the type can refuse.

## Order of work

1. This record.
2. (Landed beside the proposal; amended on acceptance as D2 now says.) Rust: `Lent`, `LentIndexed`, `LentSlot`,
   `LentIndexedSlot`, `LentCell`,
   `LendRefused`, `BoundedMap::over`, `limit`; `MapStorage::Generation`, `MapSlot`, `put_slot`, `slot_of`,
   `at_slot`, `MapCursor::slot` and the clear that frees, in the lent storages; `MapStorage::Owned`,
   `to_owned_storage` and `Clone` through it, a clone of the other storages the copy it was; the
   saved-state readers bounded to owned storage; the generator's walk copy and working locals in owned storage; the
   conformance harness on the three storages. The map module's tests hold each lent storage to an inline map's
   answers over a long sequence of operations, the limit, a map lent nothing, the refusals, a slot kept until its
   remove, a stale number, a run lent again, the drops, the invariants of the region, and the size of a slot and a
   position in the storages that name no slot.
3. (Lands with the acceptance.) C11, in `backends/c/forge-runtime/include/sce/forge/map.h`: the same contract, both
   lent storages (the open question, decided).
   - The layout names what keeps a map's slots (`sce_map_storage_t`: `SCE_MAP_OWNED`, `SCE_MAP_LENT`,
     `SCE_MAP_LENT_INDEXED`), where a lent map's value holds its runs and where its slot keeps its generation, and the
     layout of the map of the same type that holds its own arrays. The runs a host lends, the slots, the index cells
     (none for `SCE_MAP_LENT`) and the limit, are `sce_map_runs_t`, held beside the core in the lent map type
     `prefix##_lent_t`, not in `sce_map_core_t` as proposed: a map that holds its own arrays then keeps the size and
     the layout it had, as D2 asks of the storages that name no slot. The accessors (`sce_map_slot_`,
     `sce_map_index_`, `sce_map_cells_`) read the run of a lent map; the cells are twice the limit
     (`sce_map_limit`); a put compares the count with the limit; a map that keeps no index finds a key by its order,
     comparing keys and hashing none.
   - `SCE_MAP_DECLARE`, `SCE_MAP_NESTED_DECLARE` and `SCE_SET_DECLARE` declare `prefix##_lent_slot_t` (the slot
     and its `uint64_t` generation), `prefix##_lent_t` (the core, the runs and the value a read at an absent key
     gives), `prefix##_init_over(map, seed, slots, len, c)` and `prefix##_init_over_indexed(map, seed, slots, len,
     cells, cells_len, c)`, refusing `c` past the bound, a run shorter than `c` and cells fewer than `2c`
     (`false`, the map as it was), and `prefix##_lent_put`, `prefix##_lent_put_slot`, `prefix##_lent_remove` and
     `prefix##_lent_put_entry`.
   - The header gains `sce_map_slot_t`, the runtime's `sce_slot_index_t` (`sce/slot_index.h`), with
     `sce_map_put_slot`, `sce_map_slot_of`, `sce_map_slot_at` and `sce_map_at_slot`; a remove and a clear move a
     lent slot's generation on and retire it at `SCE_SLOT_GENERATION_RETIRED`.
   - The generator: a C11 algorithm already takes each map as `sce_map_core_t *`, the core every map type begins
     with, so its signature does not change, and a lent map is lent to it as any other. A walk's copy and a map
     local are kept in storage the caller holds, of the inline type of their bound: `sce_map_copy_for_walk` copies
     a lent map's slots into the map of its type that holds its own arrays, through the layout's `owned`, its links,
     keys and values and no generation (D3). The conformance harness runs every algorithm fixture that takes a map on
     the inline, the lent and the indexed lent map, and the `c11-mcu` gate weighs and runs a program that lends the
     algorithm `any_above` a map of each lent storage (`lent_map_any_above`, ADR 0110 D3).
4. No other lane (D4).

## Open questions

None. The one the proposal left, whether C11 offers the storage with no index as well as the indexed one, is decided
on acceptance: it offers both (below).

## Amended on acceptance (2026-12-05)

Accepted by the owner's delegation to the main session, under the standing rule. What the acceptance changed, and why:

1. **D1, D3 and D4 are accepted as written.**
2. **D2: the generation is 64 bits, a slot that would wrap is retired, and the index has one layout.** As proposed,
   the generation was a `u32` counted modulo 2^32. Under the LIFO free list a host that removes and puts one key
   again and again reuses one slot, and that slot, freed 10^4 times a second, wraps 2^32 in about five days: a number
   a host kept from before the wrap then names the entry that holds the slot, the ABA case the generation exists to
   refuse. A 64-bit generation is out of reach of any uptime, and retiring the slot that would reach
   `SlotIndex::RETIRED` closes the case without an exception: a retired slot goes on no free list, is never taken
   again, and counts as taken toward the limit. The index is `#[repr(C)] { slot: u32, reserved: u32, generation:
   u64 }`, 16 bytes laid out alike on every target: the reserved word, always zero, places the generation where a
   `uint64` aligned to 8 sits whatever a target aligns a `uint64` to, so a C ABI and a Rust host read one set of
   bytes. A Rust test holds its size and its offsets, and C11 holds them by `_Static_assert` over `offsetof`.
3. **One generational index for all of SCE.** ADR 0111 D4's `SlotIndex`, the name a buffer pool's lent slot crosses
   an interface by, takes the same shape and the same rules (recorded there as "Amended 2026-12-05: one generational
   index"). The type is defined once in Rust, `sce_portable_bytes::SlotIndex` (`slot_index.rs`), and once in C11,
   `sce_slot_index_t` in `sce/slot_index.h` of the C runtime; `MapSlot` is a name of it, and a generated pool
   names it (`pub use ::sce_portable_bytes::SlotIndex`; C11 `typedef sce_slot_index_t <pool>_slot_index_t`), its
   generation word 64 bits (atomic where the target has 64-bit atomics, the critical section where it has none) and
   its retired slot never lent again. The link table ADR 0111 D1 saves as its generations saves each as 64 bits, and
   a restore that would advance an entry to the retired generation retires it;
   `docs/SCE_CODEC_CONSUMER_MIGRATION.md` says what a consumer
   changes. The names and the calls of `SlotIndex` stay; only its width and its rules move.
4. **The open question is decided: C11 offers both lent storages**, the run of slots with no index and the run of
   slots with a run of index cells, as Rust does. A host with few rows and no time to hash picks the first, one with
   many rows the second; the consumer's C ABI holds both, and one contract and one set of tests serve them.
5. **What lands with the acceptance.** The Rust changes of item 2 and 3 (`SlotIndex`, the map's generation and
   retirement, the pool's index); C11 step 3 in `sce/forge/map.h` as Order of work step 3 now says; the C
   conformance harness on the inline, the lent and the indexed lent map; the `c11-mcu` gate's lent map; and the
   pools of both lanes through their templates only, never by hand in generated code.
6. **A bounded collection's handle is the same index, and there is no other.** "One generational index" leaves no
   exception, so the handle of a `bounded-collection` (SCE Protocol-Synthesis RFC, section synth-5-L), which packed
   a 16-bit slot and a 16-bit generation into a `u32` and masked the generation on a wrap, moves to it. Its
   generation wrapped after 65536 removes of one slot, and a handle kept from before the wrap then read what took the
   slot. The Rust handle is `pub type <Name>Handle = ::sce_forge_runtime::portable::SlotIndex`, the C11 handle
   `typedef sce_slot_index_t <name>_handle_t`; the C++, Go, Kotlin, Python and Swift backends, which have no shared
   runtime type to name, emit the slot's number and a 64-bit generation, laid out as `sce_slot_index_t` where the
   language lays a struct out (C++ holds the layout by `static_assert`, Go by a blank word). Each backend keeps a
   64-bit generation per slot and the same rule: a remove or an eviction moves the slot's generation on, a slot it
   would move to the retired generation is retired, an insert takes the lowest slot that is free and not retired,
   and a retired slot counts as taken toward the capacity. Under `oldest-wins` an eviction that retires its slot
   evicts the next oldest, so an insert is refused only by a collection whose every slot is retired. The capacity's
   bound moves from 16 bits to a `u32` below the number of the name no slot has. A search for `generation` in
   `tools/codegen/templates`, `backends/rust` and `backends/c` finds no other generational handle: the buffer
   pool's lent slot is item 3's, its in-process `sce_slot_handle_t` holds a slot's state and number and no
   generation, and the word's other uses name no slot (a key's generation, a provider's generation of text, a
   changelog's identity).
7. **A defect found and fixed: `oldest-wins` evicted the lowest occupied slot, not the oldest entry.** Item 6's
   reading of each backend's eviction found that all seven took the lowest occupied slot for the oldest entry. That
   holds only until the first eviction or the first remove: into two slots, the third insert evicts the first and
   takes slot 0, and the fourth then evicted slot 0 again, the third, keeping the second; an entry put in a slot a
   remove freed was evicted before the older entry beside it. A collection meant to keep its newest entries lost
   them. A collection under `ordering="insertion"` now keeps its entries' insertion order as an intrusive doubly
   linked list over its slots: each slot holds the slot filled just before it and the one filled just after it, and
   the collection holds the head, the oldest, and the tail, the newest. An insert links its slot at the tail and a
   remove or an eviction unlinks its slot, each in O(1), and an overflow evicts the head. No time stamp or counter
   orders the slots, so nothing wraps, and a retired slot is never filled, so it is never linked and the head is
   never one. A link that names no slot is a sentinel: `u32::MAX`, the number no slot has, in Rust and C++, and -1
   where the language indexes by a signed integer (Kotlin, Python, Swift); C11 and Go hold a slot's number plus one
   and 0 for none, so a table in zeroed storage is an empty order as it is an empty table. The rule is written once
   in each runtime, `sce_portable_bytes::SlotOrder<N>` (`slot_order.rs`, reached as
   `::sce_forge_runtime::portable::SlotOrder`) and `sce_slot_order_t` with `sce_slot_order_link_t` in
   `sce/slot_order.h` of the C runtime, and once in each other backend's template, as two private helpers beside
   the slot helpers. The operations and their signatures do not change. Every backend runs the case that caught it:
   four inserts into two slots leave the third and the fourth, an overflow after a remove evicts the oldest entry
   still held, and over three slots a remove in the middle leaves the others in their order (the C11, C++, Go, Kotlin
   and Python drivers of `a_collection_keeps_the_order_its_entries_were_inserted_in`, the Rust probe crate of
   `c6_bounded_collection_rust_emit`, and Swift's `BoundedCollectionUnitTests` over `BcRecentTable` and the
   three-slot `BcWindowTable`). Decided, by what the document declares: under `ordering="insertion"` a collection is
   walked in the order its entries were inserted in, whatever its overflow policy. Iteration had walked the occupied
   slots in slot order, which is not the order of insertion once a freed slot is taken again: after inserts a, b and
   c, a remove of a and an insert of d into a's slot, it visited d, b, c. So the list above is kept whenever the
   ordering is `insertion`, the default, and not only under `oldest-wins`; the walk goes from its head to its tail,
   and an entry in a slot taken again comes where it was inserted: b, c, d. Each collection states the rule once,
   as its first slot and the slot after a slot (`first_slot`/`next_slot` in Rust, C++ and Python, with `walk` in
   Rust and Python;
   `firstSlot`/`nextSlot` and `walk` in Kotlin and Swift; `FirstSlot`/`NextSlot` in Go;
   `<name>_first_slot`/`<name>_next_slot` in C11, the capacity naming no slot), and its iteration (`iter`,
   `begin`/`end`, `ForEach`, `_foreach`, `__iter__`, `iterator`, `makeIterator`) and an algorithm's `<sce:foreach>`
   over it both follow that walk, so the two cannot disagree; the runtimes add `SlotOrder::after` and
   `sce_slot_order_after` for the step. Every backend runs the case that catches it: inserts a, b, c, a remove
   of a and an insert of d into a's slot, and the walk is b, c, d (the `walks_its_entries_in_insertion_order` drivers
   beside the eviction ones, the Rust probe's `an_entry_in_a_reused_slot_is_walked_where_it_was_inserted`, and
   Swift's `testIterationWalksTheEntriesInTheOrderTheyWereInserted`, which had asserted the slot order). A C11
   collection under `ordering="insertion"` and `reject` or `diagnostic-event` holds the links too: its struct grows
   by its links and its order.

   A second defect, found by the same reading: `sorted-by(index-by)` walked the occupied slots in slot order. The
   RFC's `sorted-by(index-by)` promises a walk in the order of the index field, and slot order is that only while
   the entries arrive in ascending order and no slot is taken again: after inserts of the keys 3, 1 and 2 into an
   empty table, the walk visited 3, 1, 2. Decided: under `sorted-by(index-by)` a collection is walked in ascending
   order of its index field, and entries of equal keys in the order they were inserted in, so the order is total
   and does not move an entry already held. The order is kept as an index over the slots maintained on insert and
   remove, in the list above: the runtimes' type is renamed `SlotOrder` (`sce_slot_order_t`), since it now holds
   an order of slots that is not always the order of insertion. An insert links its slot after the last linked slot
   whose key is not above its own, searching back from the tail, or first when every key is above it
   (`SlotOrder::insert_ordered`, `sce_slot_order_insert_ordered` with the collection's own comparison of two
   slots' keys, and a `link_by_key` helper in each other backend); a remove or an eviction unlinks its slot as
   before. Searching back from the tail makes ties land after their equals and an insert in ascending order O(1).
   The insert is O(n) in the number of entries held, which the capacity bounds; a structure with a logarithmic
   insert (a balanced tree or a skip list threaded through the slots) would need more links a slot and a
   rebalancing step in every backend, for a gain only at capacities well above those a bounded collection is
   declared with, and an insert into a collection is already O(n) in its search for a free slot. The walk, the
   iteration and `<sce:foreach>` follow the list unchanged, so they agree under every ordering, and every
   collection now keeps the list. The key is an integer or an enumeration, compared by its value (an
   enumeration's underlying value in Rust, Kotlin and Swift, where its type does not order it): a float, a boolean,
   a text or a byte string as the index field of a sorted collection is refused with the build's documents in
   hand, before any backend renders it (`collection/ordering-sorted-index-not-orderable`), since the backends
   would not order them alike (a NaN, a text by its UTF-8 bytes against its UTF-16 units). Every backend runs the
   case that catches it: inserts of the keys 3, 1 and 2 walk 1, 2, 3, a second 2 is walked after the first, and
   after a remove of 1 an insert of 0 into its slot is walked first (the `walks_sorted_by_its_key` drivers of
   `a_collection_keeps_the_order_its_entries_were_inserted_in` for C11, C++, Go, Kotlin and Python, the Rust
   probe's `a_sorted_table_walks_its_entries_in_ascending_order_of_the_key` and the runtime's own test of
   `SlotOrder::insert_ordered`, and Swift's `testASortedCollectionWalksInAscendingOrderOfItsKey` over
   `BcSortedTable`).
