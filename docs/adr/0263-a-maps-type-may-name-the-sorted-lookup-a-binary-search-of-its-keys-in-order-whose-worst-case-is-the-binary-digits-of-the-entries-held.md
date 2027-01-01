# ADR 0263 — A map's type may name the sorted lookup, a binary search of its keys in order, whose worst case is the binary digits of the entries held

- Status: Accepted (2027-01-01), under the owner's standing rule: the most long-term correct, textbook structure,
  cost ignored, decided and not asked.
- Requested by: a downstream consumer on the Rust lane whose machine walks a list of up to 16384 texts and looks each
  up in a map of 1024 keys of 36 bytes. Its cost terms charge a lookup every entry of the map (ADR 0169), about 1.24e9
  ticks against a default budget of 2^26, so the document declares a `sce:budget` for work it does not do. Range
  queries and views are not asked for.
- Amends, each gaining an "Amended by: ADR 0263" line: ADR 0108 (D2, D4 "Storage", D8), ADR 0169 (R4, the cost
  table) and ADR 0207 (D5, beside the order it keeps).
- Related: ADR 0086 (a bound is part of a type; section 16.3, storage is named), ADR 0154 (storages a host lends),
  ADR 0207 (a type may name the order a map is walked in).

## Context

The declared cost of an operation is a worst case proven over every lane that lowers it (ADR 0169, R4). A map's
lookup is charged `1 + n * (1 + k) + k` for `n` entries and a key of `k` cells, because the lanes' hash indexes are
expected constant and not constant in the worst case: a peer may choose keys that share one cell, and the C11, C++ and
Rust lanes probe linearly (ADR 0108, D8). The figure is honest for a hash index and wrong for a consumer whose bound is
large and whose walk is long: the product of the two bounds is what a walk is charged.

Nothing a document can say today changes which structure finds a key. ADR 0207 keeps a sorted array of positions, but
in the order a comparison of the document names, and the obligation that the comparison is a strict total order (D3
there) is not yet built, so a lookup that halved under it would rest on a claim the build does not check.

## Decision

### D1. The type names its lookup

`map<K, V, lookup:sorted>[B]` and `set<K, lookup:sorted>[B]`. The word follows the order where a type names both,
`map<K, V, order:Before, lookup:sorted>[B]`. A type that names no lookup keeps the hash index, and nothing changes for
it: its spelling, its code, its cost. The lookup is part of the type, as a bound is: two maps of two lookups are two
types, and a map is taken whole only into a place of its own lookup.

It is the type and not the deployment that says so, because the cost is the type's: a verdict over a document's budget
cannot depend on how a build places it (ADR 0169). A lane either lowers the type with that cost or refuses the document.

### D2. What is searched

The keys in the order of their atoms (ADR 0108, D1), the runtime's own total order of a key: numbers by value, texts
and byte strings by their bytes, a record by its fields in turn. It is total by construction over every key type, so no
obligation of the document's is needed, and it hashes nothing, so no seed and no adversarial case. The order is the
index's own: a walk, a saved state and a snapshot are in the order the map had, that of the puts or of the comparison
its type names. Nothing a document or a host sees changes but the cost.

### D3. What a lane keeps

Beside the entry slots, an array of the slots' links in the order of the keys. A lookup halves it. A put of an absent
key and a remove move the positions after the key's, as a named order's array does (ADR 0207, D5). A map copied into a
larger one takes its positions over, by the rank of each slot in the walk, without comparing a key: a copy is charged
its entries and no search of them.

### D4. The Rust runtime

A storage wrapper, `Sorted<S>` over `Inline` or `Heap`, whose index is the array of D3 and whose owned storage is
itself. `MapStorage` names two storages beside it: `ByKey`, which searches keys in order, and `Plain`, which does not.
An algorithm lent a map of the sorted lookup states the marker `SearchedByKey` on the storage it is generic over, so a
host cannot hand it a map whose search the type's cost does not bound; a map the function builds is kept in the storage
its own type names, over the lent one's owned storage. A generated machine names `Sorted<SceStorage>`.

A host that hands a map of the sorted storage to a parameter whose type names no lookup pays, in that call, the search
and the move of D3 in place of a probe: the document's cost is of the types it declares.

### D5. The cost

`KeyedSearch`, one more contract of the build's table: one and a tick for each halving of the entries and cell of the
keys read, `1 + h * (1 + k) + k` with `h` the binary digits of the entry count (`placing_comparisons`), and the count
itself where it has no value at the build, which is never fewer. A put and a remove add the move of the positions
(`KeyedOrder`). For the request's numbers, `n = 1024` and `k = 36`, a lookup is about 444 ticks in place of 37925.

### D6. Lanes

The Rust machine and algorithm lower it, and so does the Interpreter, whose library keeps the canonical texts of the
keys sorted and halves them, so that its lookup is what the cost says. C11, C++, Kotlin, Go, Python and Swift refuse by
name (`generate/unsupported-feature`): each joins in the change that gives it the array. A map of the sorted lookup is
held by a statechart's variable and an algorithm's parameter, local and return. It is refused, by name, as a field of
a schema or a record, as a map whose values lie in stripes (ADR 0206), and as a table a deployment keeps by its rows
(ADR 0249), whose storage records what moved and keeps no order of its keys.

## Consequences

- A document that declared a budget for a lookup's slack can remove it by changing the type.
- A put and a remove of a sorted map cost a move of the positions; a map written often and read rarely is better left
  hashed.
- The comparison of two keys is atom by atom and hashes nothing; a hash index is still the better average.

## Alternatives rejected

1. **A storage the deployment names** (a `deployment` entry saying which maps are sorted). The cost, and so the
   verdict on a document's budget, would depend on the deployment that builds it.
2. **Charging the hash index its expected cost.** ADR 0169, R4: a contract is the worst case, and a peer chooses keys.
3. **A binary search under the document's comparison** (ADR 0207's array). The obligation that the comparison is a
   strict total order whose ties are equality is not built, so a lookup would miss a held key where a comparison is not
   one; and it would tie the lookup to a walk the consumer does not ask for.
4. **A balanced tree.** It moves nothing on a put, and holds links per entry, a rebalancing rule per lane and a
   worst case of the same order; the sorted array is what ADR 0207 already keeps, and a bounded map's moves are
   within the linear cost a hashed put is already charged.
