# ADR 0207 — A map's type may name the comparison its keys are walked in, a strict total order over its key judged where the type is declared

- Status: Accepted (2026-12-08), under the owner's standing rule: the most long-term correct, textbook structure,
  cost ignored, decided and not asked. Amended 2026-12-09 (D5): the cost of the array is a contract of the build's
  table, `KeyedOrder`, read beside a put's and a remove's search, on ADR 0169's R4 (its item 7).
- Amended by: ADR 0263 (2027-01-01): a map's or a set's type may name `lookup:sorted`, a binary search of its keys
  in order, with its own cost contract (`KeyedSearch`); the hash index is what a type that names no lookup keeps.
- Requested by: a downstream consumer that moves a protocol stack's logic into SCE documents. Its table of what fits
  (the row "Walks in key order") holds four tables whose logic reads a map in the order of its keys: protocols put on
  the wire in ascending order, a lost link's tokens dropped lowest id first, the replies of a fetching merge ordered
  by key, and the leaves of an administration tree. The walk ADR 0108 gives is in the order each key was first put,
  so each of them keeps a second structure by hand or sorts a copy on every walk.
- Amends, each in the landing that moves it (each amended document gains an "Amended by: ADR 0207" line there):
  - ADR 0108 D2 (a map's order is its type's: the order each key was first put, unless the type names a comparison,
    D1 and D4 here), D5 (a walk follows that order), D8 (an ordered map keeps its walk in a sorted array of its
    slots' positions, D5 here) and Alternatives rejected, 3 (order by key, reopened for the rows that read in it);
  - `sce-build/src/forge/value_type.rs`'s grammar (ADR 0086, section 1): a map and a set take an order (D1);
  - `docs/SCE_ACCEPTED_SUBSET.md` §2.15, "Map and set variables" and "Iterating a map", and its appendix, the code of
    D7;
  - `SCE_ERROR_CONTRACT.md`: the code of D7;
  - ADR 0169 D2: the generic obligations gain the laws of a comparison a map type names (D3);
  - `apis/forge-ast.v1.schema.json`: a map's and a set's object gain an optional `order` (additive, the surface
    being `pre-release`, `SCE_WIRE_CONTRACTS.md`).
- Related: ADR 0086 (a bound is part of a type), ADR 0108 (maps), ADR 0133 (a statement is total where the build
  proves it), ADR 0151 D2 (the one comparison of every type, which a view orders by), ADR 0154 (a map in storage its
  host lends), ADR 0164 (a list as a key), ADR 0166 D2 (an order handed to a generic as an algorithm parameter,
  `before`), ADR 0169 (proof obligations), ADR 0194 (a view sought in its total order).

## Context

ADR 0108 D2 orders a map's entries by when their key was first put, and its Alternatives rejected, 3, refused to
order them by key because no table of the consumer read one in key order. The consumer's later rows do. Four of them
read a table in the order of its keys, and with the walk in first-put order each must either keep a second map in step
(a list of the keys, sorted by an algorithm after each put) or copy the table and sort the copy where it walks it:

- the protocols a session offers are written on the wire in ascending order of their id;
- a lost link's tokens are dropped lowest id first, with a second map kept in step today;
- the replies a fetching merge collects are handed on in the order of their key;
- the leaves of an administration tree are listed in the order of their names.

A second map kept in step is two writes that must agree, which is the duplication ADR 0108 D8's single structure was
chosen to avoid; a sort on every walk costs the table's size times its logarithm on every walk, and on C11 a copy of
the table's bound on a frame, which the lane's frame rule refuses.

What an order is has two textbook answers. A sorted container is given its order as a strict weak ordering, a
predicate `less(a, b)` (C++ `std::map<Key, T, Compare>`; Stepanov and McJones, "Elements of Programming", 2009,
chapter 4), or as a three-way comparison (Java's `Comparator`, Rust's `Ord`). SCE already hands a generic its order
as the first: an algorithm parameter named `before` (ADR 0166 D2). And SCE already has one comparison of every type,
total by construction (ADR 0151 D2), by which a view, a key of a graph and a page are ordered; it orders a record by
its fields in the order its schema declares them, ascending.

## Decision

### D1. A map's order is part of its type, and the type names it

```text
T ::= … | map<K, T>[B] | map<K, T, order:<alias>>[B] | set<K>[B] | set<K, order:<alias>>[B]
```

A map or a set whose type names no order is walked in the order each key was first put (ADR 0108 D2, unchanged). One
whose type names `order:<alias>` is walked in the order of the comparison `<alias>` names (D2): its entries stand in
the order in which, for any two of them, the one whose key the comparison puts first comes first. `<alias>` is the
alias of an algorithm the document imports: in a statechart `<sce:import kind="algorithm" as="KeyBefore"/>`, in an
algorithm document an algorithm it imports, and in a generic document an algorithm parameter (ADR 0166 D2), which
each instance replaces by its argument.

```xml
<sce:import kind="algorithm" src="protocol_before.scxml" as="ProtocolBefore"/>
<data id="offered" sce:type="set&lt;uint16, order:ProtocolBefore&gt;[16]"/>
<data id="replies" sce:type="map&lt;record:ReplyKey, record:Reply, order:ReplyBefore&gt;[max_replies=64]"/>
```

The order is part of the type, as a bound is (ADR 0086): two map types are one type only when their keys, their
values, their bounds and their orders are one, and two orders are one when both are the put order or both name one
comparison document, by its identity as a record's schema is named (ADR 0108 D6 item 4). A map is taken whole only
into a place of its own order: a whole-map `<assign>`, an algorithm's map return taken whole, and a map lent to an
algorithm's slot whose order is another are refused where they are written, the misfit naming the two orders. A map
is not sorted again on the way: what a copy would do in silence is a walk and a put the document writes.

The order is judged where the type is declared, with the key it orders (D2): a statechart's variable where the
variable is judged, an algorithm's parameter, local and return where the algorithm's slots are.

### D2. The comparison is `before(a, b)`, an algorithm of two keys that answers `bool` and never fails

The algorithm an order names takes exactly two parameters, each of the map's key type, and returns `bool`:
`KeyBefore(a, b)` is `true` exactly when `a` is walked before `b`. Each parameter is of the key type as an
argument of it is held to a parameter: a number of its width, a `bool`, a value of the enum the key's document
declares, a text or a byte string whose parameter bound, where it states one, is at least the key's (ADR 0192 D3), and
a record of the schema the key's record is, named by the import of the same document. It declares no `may-fail`, so
the build proves it never fails (ADR 0133) and a put stays the statement it was; and it has no `inout` slot. A type
whose order names no import, an import that is no algorithm, or an algorithm of another shape is refused at its
declaration as `validation/map-order-comparison` (D7), naming the type, the alias and what does not fit.

A predicate, not a three-way answer: it is the form a generic is already handed an order in (ADR 0166 D2), the form
of a strict weak ordering in the textbook, and a binary search needs nothing else, one call per probe. A three-way
answer would need a standard enum and would let a comparison answer `equal` for two keys the map holds apart, which
D3 forbids anyway.

### D3. It is a strict total order whose ties are the key's equality, and the build proves it

For all keys `a`, `b` and `c` of the key type:

1. irreflexive: `before(a, a)` is `false`;
2. transitive: `before(a, b)` and `before(b, c)` give `before(a, c)`;
3. connected: where `a` and `b` are not one key (ADR 0108 D1, by their atoms), `before(a, b)` or `before(b, a)`.

So for two keys that are not one, exactly one of them is before the other, and the entries of a map have exactly one
arrangement in its order: every lane walks a map in the same order whatever structure keeps it (D5), and a scenario
compares one trace across them. That a comparison is such an order is a property of a function over a type of up to
2^64 values and more; no reading of its declaration decides it. It is a generic obligation of ADR 0169 D2, derived for
every comparison a map type names, with nothing for the document to declare: the property is the construct's own.
It is discharged by Kani on the comparison's generated Rust function over symbolic keys of the key type. Every key is
bounded (ADR 0108 D1), so the bounded proof covers the type, and the three laws are each a check of at most three
keys. ADR 0151 D2's comparison is such an order, proved once (`backends/rust/formal-spec/compare.rs`,
`is_total_order`), and a comparison written as its specialisation is discharged by the same proof.

What a lane does with a comparison that breaks these laws, before its obligation is discharged or under an exemption
ADR 0169 D4 grants, is bounded by D5: the walk order is then unspecified, and nothing else is.

### D4. What the order changes

- `<foreach>` over the map (ADR 0108 D5) and an algorithm's `<sce:foreach in>` walk it in its order, and the loop's
  `index` is the position in that order. Walking in key order is a walk of the map: no other statement is added.
- A put of an absent key puts it at its place in the order and answers `inserted`. A put of a present key replaces
  its value where it stands: the key is unchanged, so its place is. A remove takes the entry out and leaves the rest in
  their order; a clear empties the map. A full map answers `full` as before (ADR 0108 D4).
- The saved form (ADR 0108 D8) lists the entries in the order, and the snapshot gives the host its view in it.
  Restoring a saved map puts each entry in turn, so a restored map is in its order whatever order the saved form
  lists, and a saved form with a key twice or past the bound is refused as before.
- The comparison is called only by a put of an absent key, `O(log n)` times. A lookup (`has`, `m[k]`), a replace,
  a remove, a walk, the saved form and the snapshot call it never.

What it does not change: a key's equality and the lookup that finds it (ADR 0108 D1 and D8: the keyed index, or
`Linear`'s scan), the outcomes, the bound, the seed, a map lent in storage its host sizes (ADR 0154), and that two
maps are not compared.

### D5. Each lane keeps the walk in a sorted array of the slots' positions beside the lookup it has

An ordered map holds its entries in the slots and finds a key through the lookup ADR 0108 D8 gives every map, so
which entries it holds never depends on the comparison. In place of the doubly linked order of D8 it keeps an array
of at most the bound's positions, each the index of a live slot, ascending in the order:

- a put of an absent key takes a free slot as before, finds its place by a binary search under the comparison (the
  first position whose key the new key is before, `O(log n)` calls), and moves the positions after it up by one;
- a remove finds its slot's position by scanning the array for the slot's index, which compares integers and calls
  no comparison, and moves the positions after it down by one;
- a replace and a lookup leave the array alone; a walk reads it from the first position to the last.

A put therefore costs `O(log n)` calls of the comparison and a move of at most `n` slot indices, two or four bytes
each, and the array is of the bound's length and nothing else, so a lane without a heap (Rust `Inline`, `Linear` and
the lent storages of ADR 0154, C11) holds it where it holds the slots. The array holds each live slot exactly once by
construction, a put inserting its own slot's index and a remove deleting by index: a comparison that breaks D3 can
misplace an entry in the walk, and it can neither lose one, nor hold a key twice, nor pass the bound, nor reach
outside the storage.

(Amended 2026-12-09.) **What the array costs is a contract of its own, exact at the bound.** ADR 0169's cost table
(D2 item 5, `OPERATION_COSTS`) states a keyed operation's search as `KeyedAccess`, `1 + n` for a key that is a
number (a text key's bytes are in it since its fifth amendment of 2026-12-31), and the array's work
does not fit in it: a put of an absent key into a map of `n - 1` entries moves up to `n - 1` positions after its
search, and a remove scans up to `n` positions for its slot's and moves those after it. So the table states that
work as `KeyedOrder`, `1 + n` steps, one for each position scanned or moved, and the cost analysis
(`sce-build/src/forge/cost_term.rs`, read by an algorithm's budget and a macrostep's) reads, for a map whose type
names its order:

- a put as `KeyedAccess` and `KeyedOrder` over its bound, and the calls of the comparison that place an absent
  key: the binary search halves fewer than `n` positions once a call, so it calls the comparison at most once for
  each binary digit of `n` (`placing_comparisons`, seven at a bound of 64), each call its tick and the term of the
  comparison over two keys, and `n` calls where the bound has no value at the build;
- a remove as `KeyedAccess` and `KeyedOrder`, and no call of the comparison (D4);
- a lookup, a replace's search, a clear and a walk as a map of the put order.

A put of a present key pays for the move it does not make, as every term bounds the worst case. Rust's count of
the steps (ADR 0169's R4 item 6) holds each put and remove of a map walked by a named order, in every storage, to
these terms (`sce-build/tests/a_keyed_access_costs_no_more_than_its_contract.rs`).

The Interpreter's map is already the array of its entries in walk order (ADR 0108 D10): a put of an absent key into
an ordered map inserts the entry at the place the same binary search finds, rather than at the end. Each heap lane
(C++, Kotlin, Go, Python, Swift) keeps the same array beside its own table when it lands. A lane may later keep the
order in another structure over its slots, a B-tree among them, where a measured bound makes the move dominate: a
strict total order has one arrangement, so no structure changes what is walked (Open questions, 2).

### D6. Where an ordered map stands

Wherever ADR 0108 D7 admits a map: a `sce-static` variable, the value of a map (`map<K, set<K2, order:B>[N2]>[N]`), an
algorithm's parameter, local and return. An event schema's field and every wire position stay refused
(`validation/map-in-wire-position`). An algorithm lent an ordered map walks it in its order, and its slot names the
order by its own import of the comparison, which the crossing holds to be the statechart's document (D1). A map an
algorithm builds for itself takes the order its type names.

### D7. Diagnostic codes

- `validation/map-order-comparison` (new): the order a map's or a set's type names is no comparison of its key (D2):
  no import goes by the alias, the import is no algorithm, or the algorithm does not take two keys of the key's type,
  does not return `bool`, declares `may-fail`, or has an `inout` slot. Stage `validation`, no fix: which
  comparison the author meant is theirs.
- `generate/unsupported-feature` (existing): an ordered map on a lane that does not lower one yet (D8), naming the
  type and this record.
- The existing refusal of a misfit (a whole-map `<assign>`, a return taken whole, a map lent): two orders that are not
  one, the misfit naming both (D1).

### D8. Lanes

The Interpreter, Rust and C11 land first, in that order, as ADR 0108 D10 landed maps: the consumer's targets are Rust
and C11, and the Interpreter is the reference every scenario is compared with. C++, Kotlin, Go, Python and Swift
follow, one landing each. Until a lane lands, a document that declares an ordered map is refused for that lane as
`generate/unsupported-feature` before anything of it is rendered, by one row of the table of what each lowering holds
(`ComposedLowering::map_orders`), so the refusal and the landing are one line per lane. The checker judges an
ordered map before any lane lowers one, as it judged a map before (ADR 0108, Order of work, step 3).

## Not in scope

- A range query, the first key at or after a value. A sorted map makes it a binary search, and it is a decision of
  its own, which ADR 0108 left out of scope.
- An order chosen where the map is walked rather than in its type (Alternatives rejected, 2).
- Matching a text key beyond equality and order.

## Consequences

- The four rows read their tables in key order by a `<foreach>` over one map, and drop the second structure each
  keeps.
- A put into an ordered map costs `O(log n)` calls of a document's algorithm and a move of at most `n` small
  integers, and a remove a scan and a move of at most `n`, each stated exactly in the build's cost table
  (`KeyedOrder`, D5 as amended 2026-12-09); a lookup costs what it did. The array of positions costs the bound's
  slot indices per ordered map, in place of the two link indices per slot of the put order.
- Every comparison a map names carries an obligation the landing gate discharges (ADR 0169).
- Every lane gains a sorted insert and a remove by index in its map type, and a row of the table of what it lowers.

## Alternatives rejected

1. **The one comparison of every type (ADR 0151 D2) as the only key order** (`order:key`). It needs no algorithm and
   is total by construction. It orders a record by its fields in the order its schema declares them, ascending, so a
   row whose order is another (the newest first, a second field before the first, a timestamp before an id) would
   declare its key record again in the order of its walk, the key's shape following the walk rather than the data.
   A standard comparison per key type, which a document names without writing one, is Open questions, 1.
2. **An order chosen at the walk** (`<foreach sce:order-by="...">`). Every walk sorts, `O(n log n)`, into a copy of
   the bound, which a C11 frame may not hold; the saved form and the snapshot keep the put order, so a host reads the
   map in another order than the document walks it; and two walks of one map may disagree.
3. **The comparison decides membership** (a tree keyed by the comparison, as `std::map` and `java.util.TreeMap`
   are). A lookup would cost `O(log n)` calls of a document's algorithm where the index costs one hash, and a
   comparison that broke D3 would lose or duplicate entries. ADR 0108 D8's lookup stays the map's, and the order is
   only the walk's (D5).
4. **A three-way comparison** answering a standard enum (D2).
5. **A B-tree on every lane now.** At the bounds the rows state (sixteen to a few thousand) a move of slot indices is
   cheaper in code and in time than a tree's nodes, and on a microcontroller the code is what counts (ADR 0108 D4,
   `Linear`). A sorted array is a B-tree of one node; a lane may move to a deeper one by a later record without
   changing what is walked (D5).
6. **Keep the links and walk them to the place of a new key.** `O(n)` calls of the comparison for each put, where a
   binary search makes `O(log n)`.

## Order of work

1. This record. (Landed 2026-12-08.)
2. The grammar, the type's identity and the judgment: `order:<alias>` read, printed, serialized (the forge-AST's
   `order`), mangled, substituted in an instance and held by the fit (a misfit of order) in
   `sce-build/src/forge/value_type.rs` and its readers; `validation/map-order-comparison` judged on a statechart's
   map variable at every depth, the comparison counted as a use of its import; and the row `map_orders` of
   `ComposedLowering`, `false` on every lowering, so every lane refuses an ordered map by name. Tests: the reading
   and printing of each spelling and its refusals, each refusal of the judgment, and each lane's refusal. (Landed
   2026-12-08: the generic's type argument and the algorithm's slot refuse an ordered map by name until step 7.)
3. The Interpreter: the library's put of an absent key inserts at the place the binary search finds, the descriptor
   of an ordered map names the comparison, and a restore puts each entry. The scenario `static_map_key_order.json`:
   puts out of order walked in order, a replace that keeps its place, a remove and a put again that takes its place by
   key, a full map, and a set. (Landed 2026-12-08. The descriptor names the comparison where it is called, in a put:
   a read, a replace and a remove are handed the descriptor of ADR 0108 D10 and call none, D4. The Interpreter keeps
   no saved state of a `sce-static` machine, so it restores none; the scenario holds no restore step, and the restore
   of D4 is each generated lane's.)
4. Rust: the runtime's map takes its order as a type parameter, the put order its default, with the sorted array of
   D5 in every storage; the machine names a unit type whose comparison calls the generated algorithm. (Landed
   2026-12-08. The array of D5 stands where the slots' links to the entry before stood: read by position those
   fields are the sorted positions, and the links to the entry after stay threaded in the order, so a walk, a cursor
   and every storage are as they were and a map of a named order is as large as one of the put order. A restore puts
   each entry; a copy and a widening keep the positions and call no comparison. The unit type is
   `<Machine><Alias>Order`, declared once and made the order of each type of key it is named over. A comparison
   that builds a map of its own takes the seed of that map from its caller, ADR 0108 D8, which a map has none to
   hand where it puts a key: the Rust machine refuses it by name as an order.)
5. C11: the map macros take a comparison and declare the array of positions. (Landed 2026-12-08.
   `SCE_MAP_ORDERED_DECLARE`, `SCE_MAP_NESTED_ORDERED_DECLARE` and `SCE_SET_ORDERED_DECLARE` take the comparison, a
   function of the addresses of two keys as the map holds them, kept in the type's layout; the macros of the put
   order hand none. As on Rust the array stands where the slots' links to the entry before stood, in the map that
   holds its arrays and in the lent one, so the layouts and the sizes are as they were. A map taken whole links each
   entry after the one before it and calls no comparison, since the build holds the two to one order (D1); a restore
   puts each entry. The machine's type is named by the comparison's function,
   `sce_static_map_<key>_<value>_<bound>_by_<comparison>_t`, which is the program's one name for the comparison's
   document, so two machines that order a map of one shape by one comparison hold one type; its header includes the
   comparison's and declares the function the map calls, one for each type of key the comparison orders. A
   comparison that takes its caller's seed is refused by name, as on Rust.)
6. The obligation of D3: derived by `sce-codegen formal obligations` and discharged by Kani. (Waits for ADR 0169's
   order of work, step 4, which builds that command and the obligation manifest: until it lands no build derives an
   obligation, so the laws of a comparison are its author's to keep and nothing here checks them.)
7. Algorithms: an ordered map's slot, local and return, the order named by the algorithm's own import and held to the
   statechart's at the crossing; a generic's algorithm parameter as an order. (Landed 2026-12-08 for the judgment, the
   crossing, the Interpreter, Rust, C11 and generics. An algorithm's order is judged by the rule of D2 that a statechart's
   is, over what each reads of its import (`sce-build/src/forge/map_order.rs`). At the crossing the slot's order is
   read as the alias the statechart imports the same comparison document under, so the fit of D1 compares two
   aliases of one document as equal and refuses every other pair; a statechart that imports one comparison document
   twice names it by the first of its imports. A slot ordered by a comparison the statechart does not import leaves
   the algorithm one no statechart calls, and a call that hands it a map is refused as that call, naming the slot
   and the alias the algorithm imports the comparison under, before the map is judged as a value read where none
   is; a list handed to an algorithm no statechart calls is refused the same way. The scenario
   `static_map_key_order_lent.json`: a map written in place, a map returned in another order than the one lent, and a
   set an algorithm builds for itself. A generated
   lane walks one in an algorithm in the landing that lists it in `ALGORITHM_MAP_ORDER_BACKENDS`, and until then
   refuses the algorithm where it renders it and the statechart's call where it lowers it, by name. Rust is listed:
   a Rust type names a comparison where it is declared, a machine's in the machine's file, so a function is generic
   over the order of a map it is lent and of the destination it writes, held to an order of the key, and the build's
   judgment at the crossing is what holds the caller's order to the slot's document; a map the body builds is walked
   in a unit type the algorithm's unit declares, which it declares for every order its maps name, so a caller that
   is no statechart has a type to lend a map in. C11 is listed: a map lent and a destination are the address of the
   caller's map, whose layout carries its comparison, so the signature names no order, and a map the body builds is
   held in the type of step 5, named by the function the algorithm's own import of the comparison is called by and
   declared in the algorithm's header under the guards a machine's header shares. On both, a comparison that takes
   its caller's seed is refused by name, as in a machine. A generic's algorithm parameter is an order: naming it in
   a map's type is its use, the check once holds the signature it declares to a comparison of the key by the rule of
   D2 (`map_order::declared`), an order that names nothing of the generic is refused where the generic is read, and
   each instance imports the argument under the parameter's name, so a lane lowers the instance as it lowers a
   written algorithm. The fit of a comparison a generic imports itself is read of that import, and is judged at
   each instance. A type argument that holds an ordered map names the comparison by the importer's alias: the
   instance imports that document under an alias of its own, and its identity holds the comparison by its document,
   as D1 names an order.)
8. C++, Kotlin, Go, Python, Swift, one landing each.

## Open questions

1. A standard comparison per key type, the ascending order of ADR 0151 D2 as a standard algorithm a document imports
   (`sce:std/collection/ascending`), which needs a generic whose class grants the house order; ADR 0166's `key`
   grants equality only.
2. A B-tree, or another structure over the slots, on a lane whose measured bound makes the move of D5 dominate.
