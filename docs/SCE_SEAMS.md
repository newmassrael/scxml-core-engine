# Developing with seams

This document is the one a developer follows to build a system from SCE documents and seams: when a piece of the system
is a seam, how its document is written, how a statechart calls it, what is generated from it, how its body is written
so that the generated harness proves it, how the proof is run, how a machine's model is composed with it, how it is
tested under the simulation host, and what is not judged yet. It states what the tree does; the reasons are in the
records each section names, ADR 0170 (`docs/adr/0170-*.md`) first, cited by its decisions (D1 to D8) and by the titles
of its amendments. Every element, attribute, command, flag and path below is the tree's; where a record and the tree
disagree, this guide follows the tree.

Amended by ADR 0243 (D1, D2 and D6): an operation may wait, and one that waits may pull another system's changes; a
call of one may be made for the entry of a journal (sections 2.6, 3.2 and 3.7).

The running example is `backends/rust/seam-conformance/documents/badge.scxml`, a seam whose abstract state and world
state hold a text, with a body in Rust (`src/badge_bodies.rs` of that crate) and one in C11 (`c11/badge.c`), both
declared in `docs/formal/seams.json` and proved. Where the badge has no instance of a construct, the guide quotes the
document of the tree that has one: `stdlib/link/link_tx.scxml` (an init, a handle, a declared failure, a named bound),
`stdlib/link/link_lend.scxml` (a record an operation answers), `backends/rust/seam-conformance/documents/stock.scxml`
(a time an operation returns within, and the statechart `shop.scxml` that calls it) and `measure.scxml` beside it (a
pure seam).

## 1. What a seam is, and when to write one

A system is written as documents, which hold every decision it makes, seams, which move bytes, readiness and time
between the documents and the world and decide nothing, and a deployment that names them (ADR 0156 D1). A seam's body
is the only code of the system that is neither generated nor written in a document, and it is proved against the
seam's contract by a harness the generator writes (ADR 0170, "Consequences"; D3 and D4).

**Thin.** A deployment is thin when every property it claims holds with every seam replaced by the havoc of its
contract: each call answers any value the contract admits (ADR 0169 D10 and D11). A seam that decides nothing those
properties depend on is thin whatever its code looks like. What a body must keep is a narrower, syntactic condition,
ADR 0170 D5: the condition under which the generated harness, whose loops are unwound to constant bounds, is a complete
proof of the body (section 5). In short, a body keeps no state but its fields, loops only to constant bounds, branches
only on what a call of its world answered, and calls nothing but its world, its own operations and a closed list of
copying and measuring functions.

**What goes elsewhere.**

| The piece of the system | Where it is written | Why there |
|---|---|---|
| A decision: which state is next, a retry, a deadline, which outcome is acted on | a statechart | its model is judged (section 7); a body that decides is refused by D5 clause 3 |
| A computation of values (arithmetic, a lookup, a value read out of another) | an algorithm (`sce:kind="algorithm"`), whose `<sce:ensure>` is written in its `<sce:signature>` in the form a seam's is (ADR 0170, "Amended in order step 2", item 8) | generated from its document; no hand-written body |
| A wire format | a codec | generated from its document |
| What touches the world: a driver's transmit, a clock's reading, a socket, a function of a library outside SCE | a seam | the one place hand-written code stands, held to the seam's contract |

**The kinds of seam.**

- **A seam with a world** declares the world below it (handles, a world state, calls) and, where it keeps one, an
  abstract state; the badge, `link_tx` and `link_lend` are such seams (D1).
- **A pure seam** declares no abstract state, no `<sce:init>`, no handle, no world state, no world call and no seam
  below, so each operation is a function of its arguments. Its Rust body is proved by Kani and also verified by Verus
  against a specification written from the same contracts (ADR 0170, "Amended in order step 7", items 1 to 7). The
  example is `measure.scxml`.
- **A seam above another** imports the seams below it; each operation of a seam below is a world call of the seam
  above, and the proof of the stack composes (ADR 0170, "Amended for the first seam written above another", item 2).
  The example is `backends/rust/seam-conformance/documents/sender.scxml`, above `link_tx`. It is generated for Rust
  alone: the C11 interface refuses a seam above another by name.
- **A library seam** is a function of a library's own whose callers are not generated machines (a C ABI over Rust
  bodies). It answers a declared refusal where its precondition does not hold, and it learns that from its world,
  never from a book of its own (D8, last bullet; "Amended in order step 5", item 10). The example is
  `backends/rust/seam-conformance/documents/tx_slot.scxml`.
- **The standard seams** are documents of the standard library, imported by their `sce:std/` names:
  `sce:std/clock/monotonic_clock.scxml` (its C11 body `backends/c/runtime/seams/monotonic_clock.c`, through which the
  POSIX clock reads its milliseconds), `sce:std/link/link_tx.scxml`, the copying transmit of a link driver (Rust bodies
  in `backends/rust/link-runtime/src/link_tx_bodies.rs`, a C11 body in `backends/c/runtime/seams/link_tx_copying.c`),
  and `sce:std/link/link_lend.scxml`, the lending transmit, which hands the world the range of a slot the link's pool
  lends (Rust `LoopbackLinkLend` in `backends/rust/link-runtime/src/link_lend_bodies.rs`, C11
  `backends/c/runtime/seams/link_lend_loopback.c`). Each is proved as any seam is, by its entries in
  `docs/formal/seams.json` ("Amended in order step 4", items 11 and 12; "Amended in order step 5", item 9).

**One state, one seam.** Operations that read or change one abstract state are operations of one seam: the induction
that proves a body is over the runs of that one module ("Amended for the first seam written above another", item 3).
Two operations of one transport, an open and a transmit, are two operations of one seam, and a statechart that calls
only one of them imports that seam and calls that one.

## 2. Writing the seam document

The badge, whole but for its licence lines and its leading comment:

```xml
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="seam" name="badge">
  <sce:world>
    <sce:world-state>
      <sce:field name="shown" type="string[8]" initial=""/>
    </sce:world-state>
    <sce:call name="show">
      <sce:param name="text" type="string[8]"/>
      <sce:modifies field="shown"/>
      <sce:ensure cond="shown === text"/>
    </sce:call>
  </sce:world>
  <sce:state>
    <sce:field name="holder" type="string[8]" initial=""/>
  </sce:state>
  <sce:operation name="issue">
    <sce:param name="name" type="string[8]"/>
    <sce:require cond="len(name) &gt; 0"/>
    <sce:modifies field="holder"/>
    <sce:modifies field="world.shown"/>
    <sce:ensure cond="holder === name &amp;&amp; world.shown === name"/>
  </sce:operation>
  <sce:operation name="read" result="string[8]">
    <sce:ensure cond="result === old(holder)"/>
  </sce:operation>
</scxml>
```

### 2.1 The root and the name

A seam is a document of its own kind, `sce:kind="seam"`, declared once and read by every place that names it (D1). Its
`name` is the stem of its file, as every forge kind's is, and it names everything generated from it: `Badge`,
`BadgeWorld`, `BadgeCaller` in Rust, `badge_issue` and `badge_world_show` in C11 ("Amended in order step 2", item 1).
A name that a language reserves, or that meets another name of one scope of the interface, is refused for that
language alone (`generate/unsupported-feature`, item 12 there).

### 2.2 The types a seam holds

Every value a seam holds or passes is of a bounded type, so its contract module is finite (D1; "Amended in order step
2", item 2; "Amended for a call that carries a byte string and a text", item 1; "Amended in order step 5", item 1;
"Amended 2026-12-08: a seam takes a value that may be absent and a list of a count", item 1):

| Type | Written | Where it may stand |
|---|---|---|
| a truth value | `bool` | anywhere |
| a fixed-width integer | `uint8`, `uint16`, `uint32`, `uint64`, `int8`, `int16`, `int32`, `int64` | anywhere |
| an enumeration | `enum:<alias>`, the alias of an `<sce:import kind="enum">` | anywhere |
| a byte string of at most N bytes | `bytes[N]` | anywhere but as an element of a fixed array |
| a UTF-8 text of at most N bytes | `string[N]` | anywhere but as an element of a fixed array |
| a fixed array | `list<T>[N..N]`, `T` one of the first three | anywhere |
| a value that may be absent | `optional<T>`, `T` one of the first five | anywhere but a function of the world |
| a list of at most N values | `list<T>[N]`, `T` one of the first five | anywhere but a function of the world and a record's field |
| a handle | `handle:<name>` or `optional<handle:<name>>` | a world call's parameter or result alone |
| a record | `record:<alias>`, the alias of an `<sce:import kind="event-schema">` | an operation's result alone (section 2.7) |

Any other type is refused when the document is read, `validation/seam-type-unbounded` (exit 3), and the message lists
the types admitted. In the document's XML a `<` inside an attribute is written `&lt;`: `list&lt;uint32&gt;[4..4]`.

`optional<T>` and `list<T>[N]` are the statechart's own types of those names (ADR 0055, ADR 0086), and a contract
reads them by the same words (section 2.7). A list's `N` is at least 1, and it and the bound of a byte string or a
text that a list or a value that may be absent holds are written numbers, never named bounds. `list<T>[N]` holds
zero to `N` values; a least count between the two (`list<T>[2..8]`) is refused, and a contract states one as a
clause, `len(xs) >= 2`. Nothing nests further: no optional list, and no list of lists or of optional values.

**A bound may have a name** that a deployment moves: `bytes[frame_max=64]` is 64 bytes unless the build is given
another number for `frame_max` (`sce-codegen --limit frame_max=2048`, or `Generation::limit` of `sce-codegen-build`).
One name moves every bound written with it, in the seam, in a seam above it and in the machine that holds the value.
The type the interface makes of a named bound is named by its name, `<Seam>BytesFrameMax` in Rust and
`<seam>_bytes_frame_max_t` in C11, so a body compiles unchanged at every number ("Amended for the first seam written
above another", item 4).

### 2.3 The abstract state and its initial values

`<sce:state>` holds the fields of the abstract state, each `<sce:field name type initial>`. It is the external resource
the model declares for the seam, and nothing else of the seam's state reaches the model (D1); a seam with no state of
its own leaves it out, as `stock.scxml` does. An initial value is a literal of its field's type: `true` or `false`, a
decimal integer in the type's range, a variant's name, `N` such literals separated by commas for a fixed array, and
the empty string alone for `bytes[N]` and `string[N]` ("Amended in order step 2", item 3). A value that may be absent
starts at `null` or at a literal of its element; a list of a count starts empty, `initial=""`, or at the literals of
its first values, separated by commas and no more than its bound, and one of byte strings or texts starts empty
("Amended 2026-12-08: a seam takes a value that may be absent and a list of a count", items 2 and 3). The badge holds
the name of its holder, empty at first.

### 2.4 The world below the seam

`<sce:world>` is what the body may use below the seam (D1):

- **`<sce:handle name>`**: an opaque value the world gives and takes back. No contract reads it, and the body can only
  move it (section 4).
- **`<sce:world-state>`**: fields, written as the abstract state's are, which the world's contracts speak of. They are
  often history variables no deployment keeps, such as `link_tx`'s count of the frames sent.
- **`<sce:call name result>`**: a call the body may make, with `<sce:param name type>` children and its own
  `<sce:require>` and `<sce:ensure>`. A call's precondition is an obligation of the body; its postcondition is what
  the body may assume. A call's contract reads its parameters, `result` and the world state's fields by their names,
  and its `<sce:modifies field>` children list the world state's fields it may change, by the same names (section 2.7,
  "The frame").
- **`<sce:function name result>`**: a function of the world, a call of no contract and no frame that answers the same
  value for the same arguments, with `<sce:param name type>` children. Its parameters and its result are `bool`, a
  fixed-width integer, `bytes[N]` or `string[N]`. The contracts of the init and of the operations apply it by its
  name, `hmac(key_id, message)`; a world call's contract does not. It is what a component the seam does not compute
  but that is functional is to a contract, a MAC or a signature check: only that equal arguments give equal answers
  (ADR 0170, "Amended 2026-12-07: the host features are standard seams", items 2 and 3). The body calls it as any world
  call; the Kani harness answers it from a memo, so a body that answers another value than the world's breaks a
  postcondition that applies it. A name the contract language applies (`len`, `slice`, `old`) is refused,
  `validation/seam-name-taken`, and a function shares one scope of names with the calls.

The badge's world is a display: `show(text)` leaves the display showing `text` (`shown === text`).

### 2.5 The init

`<sce:init result="enum:<alias>">` is the operation that makes the body's state. Every variant of its result but one is
a declared failure, `<sce:fails outcome>`, and the one left is the success the generated `init` answers its state for;
an init with none or more than one such variant is refused, `validation/seam-init-success` ("Amended in order step 2",
item 6). On success the abstract state is the declared initial state. Its contract reads its parameters, `result` and
`world.<field>`, and its frame lists the fields of the world state it may change, each as `world.<field>`: the
abstract state it makes is the declared initial state, so its frame names none of it. `link_tx` has one, over the
standard `sce:std/seam/init_outcome.scxml`:

```xml
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="seam" name="link_tx">
  <sce:import kind="enum" src="sce:std/link/tx_result.scxml" as="tx_result"/>
  <sce:import kind="enum" src="sce:std/seam/init_outcome.scxml" as="init_outcome"/>
  <sce:world>
    <sce:handle name="frame_buffer"/>
    <sce:world-state>
      <sce:field name="sent" type="bytes[frame_max=64]" initial=""/>
      <sce:field name="frames" type="uint64" initial="0"/>
    </sce:world-state>
    <sce:call name="transmit" result="enum:tx_result">
      <sce:param name="bytes" type="bytes[frame_max=64]"/>
      <sce:modifies field="sent"/>
      <sce:modifies field="frames"/>
      <sce:ensure cond="result === tx_result.sent ? sent === bytes : sent === old(sent)"/>
      <sce:ensure cond="result === tx_result.sent ? frames === old(frames) + 1 : frames === old(frames)"/>
    </sce:call>
  </sce:world>
  <sce:state>
    <sce:field name="open" type="bool" initial="true"/>
  </sce:state>
  <sce:init result="enum:init_outcome">
    <sce:fails outcome="refused"/>
  </sce:init>
  <sce:operation name="tx" result="enum:tx_result">
    <sce:param name="frame" type="bytes[frame_max=64]"/>
    <sce:require cond="open"/>
    <sce:modifies field="world.sent"/>
    <sce:modifies field="world.frames"/>
    <sce:ensure cond="result === tx_result.sent ? world.sent === frame : world.sent === old(world.sent)"/>
    <sce:ensure cond="result === tx_result.sent ? world.frames === old(world.frames) + 1 : world.frames === old(world.frames)"/>
  </sce:operation>
</scxml>
```

### 2.6 Operations

`<sce:operation name result>` declares one operation (D1):

- `<sce:param name type>` for each parameter, in order;
- an optional `result`, a type of section 2.2 (no handle);
- `<sce:fails outcome>` for each declared failure, a variant of the result's enumeration the caller must handle; a
  failure that is no variant of it is `validation/seam-outcome-undeclared`;
- `<sce:returns within>`, the time within which the operation returns, a duration as a timer writes one (`us`, `ms`,
  `s`, `m`), held as microseconds ("Amended in order step 2", item 7); `stock.scxml`'s `restock` returns within
  `500us`;
- `<sce:require cond>`, preconditions over the parameters and the abstract state;
- an optional `waits="true"`, which declares that a call of the operation ends off the engine's thread (ADR 0243,
  D1; section 3.7); `false` where it is not written;
- an optional `pull="true"` with `page="<alias> ..."`, on an operation that waits, which declares that it reads the
  changes another system made after a cursor (ADR 0243, D2; section 3.8): its result is the library's
  `sce:std/journal/pulled.scxml` and no other, its first parameter is `cursor`, `bytes[journal_cursor]`, and each
  alias of `page` is an event schema the seam imports, a record a change of the page may be;
- `<sce:modifies field>` for each field the operation may change, its frame: a field of the abstract state by its
  name, a field of the world state as `world.<field>`, and a field of a seam below by the path its contracts read it
  by (section 2.7, "The frame");
- `<sce:ensure cond>`, postconditions over the parameters, `result`, the abstract state after the call by its fields'
  names, the world state after it as `world.<field>`, and `old(e)`, the value of `e` when the operation was called.

`stock.scxml` is a seam of a world and no abstract state, with both a postcondition over the result and a bound on time:

```xml
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="seam" name="stock">
  <sce:world>
    <sce:call name="take" result="uint16">
      <sce:param name="wanted" type="uint16"/>
      <sce:ensure cond="result &lt;= wanted"/>
    </sce:call>
    <sce:call name="put">
      <sce:param name="count" type="uint16"/>
    </sce:call>
  </sce:world>
  <sce:operation name="reserve" result="uint16">
    <sce:param name="wanted" type="uint16"/>
    <sce:require cond="wanted &gt; 0"/>
    <sce:ensure cond="result &lt;= wanted"/>
  </sce:operation>
  <sce:operation name="restock">
    <sce:param name="count" type="uint16"/>
    <sce:returns within="500us"/>
    <sce:require cond="count &gt; 0"/>
  </sce:operation>
</scxml>
```

### 2.7 The contract language

A `cond` is written in the expression language of ADR 0115 D10, the language of an algorithm's `<sce:require>`,
extended for contracts ("Amended in order step 2", items 1 to 5):

- equality is strict, `===` and `!==`; `==` is refused (`expression/strict-equality`);
- an enumeration's value is `<alias>.<variant>`, the alias its import gives;
- `len(b)` is the length of a byte string, or of a text in UTF-8 bytes; `slice(b, from, to)` is its bytes from `from`
  up to `to`, counted from 0; `x[i]` is an element of a fixed array;
- a list of a count is read as a statechart reads one: `len(xs)` is its count and `xs[i]` its element at `i`, counted
  from 0 and read within the count, which the clause keeps (`len(xs) > 2 && xs[2] === t`); an element that is a byte
  string or a text is measured, sliced and compared as one that stands alone; `xs === ys` compares two lists whole,
  equal where their counts and their elements are ("Amended 2026-12-08: a seam takes a value that may be absent and
  a list of a count", item 3);
- a value that may be absent is read as a statechart reads one (ADR 0055): `null` is the absent value; `x === null`
  and `x !== null` ask whether it is absent; `x === y` holds of two absent values and of two present and equal ones,
  and `x === 5` where `x` is present and holds 5; `x ?? d` is its value, or `d` where it is absent; `x.value` is its
  value where the clause itself proves it present (`x !== null && x.value > 0`, `x === null || x.value > 0`, the
  branch of a conditional), and `expression/optional-read-unproven` anywhere else; a byte string or a text that may
  be absent is read by the same words, its `x.value` and `x ?? d` a byte string or a text (`len(x.value) > 0`,
  `x.value === xs[0]`), and two of them equal where both are absent or hold the same bytes (item 2 of the same
  amendment);
- a byte string or a text is only copied, sliced, measured and compared: a literal of one and the reading of one byte
  (`b[i]`) are refused (`expression/unsupported-construct`), so the contract module may explore it over a small domain;
- `old(e)` stands in a postcondition alone, of one argument, never nested and never of `result`; elsewhere it is
  `expression/unsupported-construct`;
- `result`, `world` and `old` are the contract's own names: a parameter or a field so named, two names of one scope,
  and a handle and a field of one name are refused, `validation/seam-name-taken`;
- a record's field is `result.<field>`; a seam below is read as `world.<alias>.<field>` (its abstract state) and
  `world.<alias>.world.<field>` (its world state);
- a function of the world is applied by its name in the contract of the init and of an operation (section 2.4); in
  a world call's it is `expression/unsupported-builtin`.

In the XML, `<`, `>` and `&&` are written `&lt;`, `&gt;` and `&amp;&amp;`, as the badge's `issue` writes its
postcondition.

**The frame.** An operation, the init and a world call each list the fields they may change, one
`<sce:modifies field>` a field, and every field they do not list keeps its value (D1, after Borgida, Mylopoulos and
Reiter; ADR 0170, "Amended 2026-12-07: the frame is stated"). An element that lists none changes nothing. The badge's
`issue` lists `holder` and `world.shown`, and its `read` lists nothing, so `read` leaves the holder and the display as
they were: `result === old(holder)` and `result === holder` mean the same to it. Every check reads the one list: the
contract module chooses the listed fields and leaves the rest `UNCHANGED`, the generated worlds choose only what a call
lists, and each harness asserts after the init and after each operation that every unlisted field of the abstract
state, the world state and each seam below is as it was. A frame names whole fields: a name that is no field in the
element's scope is `validation/seam-modifies-undeclared` (an abstract field in an init's or a world call's frame
among them), a value that is no field's name (`old(...)`, `result`, a parameter, `frame[0]`) is
`validation/seam-modifies-not-a-field`, and a field listed twice is `validation/seam-modifies-repeated`. A
postcondition that requires an unlisted field to change cannot hold, and every body is refused: the repair is the
frame or the postcondition.

### 2.8 A record an operation answers

An operation may answer a record: `result="record:<alias>"`, the alias of an event-schema document the seam imports,
each field of which is a `bool`, a fixed-width integer, an enumeration the seam imports by the alias the record's own
import gives it, a `bytes[N]` or `string[N]` of a written bound, or an `optional` of any of those (ADR 0170, "Amended
2026-12-07: the host features are standard seams", item 5; "Amended 2026-12-08: a seam takes a value that may be
absent and a list of a count", item 1). A list is no field of a record. A postcondition reads it field by field. In Rust a record that holds a byte string or a
text is its payload held inline, `<record>::<Record>Payload<::sce_forge_runtime::portable::Inline>`. A record is an answer only: as a parameter it is refused as an
unbounded type ("Amended in order step 5", item 1). `link_lend`'s `complete` answers which range it asked the world
about and what the world said (`sce:std/link/lend_completion.scxml`):

```xml
<sce:operation name="complete" result="record:lend_completion">
  <sce:require cond="busy &gt; 0"/>
  <sce:modifies field="busy"/>
  <sce:modifies field="first"/>
  <sce:modifies field="world.finished_slot"/>
  <sce:modifies field="world.finished_generation"/>
  <sce:modifies field="world.returned"/>
  <sce:modifies field="world.returned_slot"/>
  <sce:modifies field="world.returned_generation"/>
  <sce:ensure cond="result.slot === old(slots[first]) &amp;&amp; result.generation === old(generations[first])"/>
  <sce:ensure cond="result.outcome === lend_outcome.held ? busy === old(busy) &amp;&amp; first === old(first) : busy === old(busy) - 1 &amp;&amp; first === (old(first) + 1) % 4"/>
  <sce:ensure cond="result.outcome === lend_outcome.held ? world.finished_slot === old(world.finished_slot) &amp;&amp; world.finished_generation === old(world.finished_generation) : world.finished_slot === result.slot &amp;&amp; world.finished_generation === result.generation"/>
  <sce:ensure cond="result.outcome === lend_outcome.held ? world.returned === old(world.returned) &amp;&amp; world.returned_slot === old(world.returned_slot) &amp;&amp; world.returned_generation === old(world.returned_generation) : world.returned === old(world.returned) + 1 &amp;&amp; world.returned_slot === result.slot &amp;&amp; world.returned_generation === result.generation"/>
</sce:operation>
```

### 2.9 A seam below

A seam document imports a seam below it as a statechart does, `<sce:import kind="seam" src="..." as="<alias>"/>`. Each
operation of the seam below is a world call `<alias>.<operation>` of the seam above, whose precondition the body above
keeps and whose postcondition it may assume, and the abstract and world state below are world state above, changed
only by the operations below. A call of an operation below changes only what that operation lists, so an operation
above lists, as `world.<alias>.<field>` or `world.<alias>.world.<field>`, every field below that the calls it makes
may change. A chain of imports that comes back to a seam is refused at the import,
`validation/seam-below-cycle` ("Amended for the first seam written above another", item 2).
`backends/rust/seam-conformance/documents/sender.scxml` is the example.

### 2.10 Reading it

`sce-codegen validate <seam>` reads the document against the grammar and generates nothing; `sce-codegen check <seam>`
reads it as `generate` does (ADR 0111, "Amendment, 2026-12-06: the build entry"). The grammar's elements are in
`schemas/sce-forge-ext.xsd`, under the comment that names ADR 0170 D1.

## 3. Calling a seam from a statechart

A statechart calls a seam through an import and two forms of call, judged against the operation's signature where they
are written (ADR 0170, "Amended in order step 6"; SCE Accepted Subset, §2.11 and §2.12).
`backends/rust/seam-conformance/documents/shop.scxml` calls `stock.scxml` both ways.

### 3.1 The import

```xml
<sce:import kind="seam" src="stock.scxml" as="stock"/>
```

A seam is imported only by a statechart of `datamodel="sce-static"`, since only that data model types every argument at
build time (item 1); an import under another data model is refused (`scxml/static-datamodel-rule`). The seam's Rust
unit is the machine's sibling, `super::<seam>`: a deployment whose seam unit lives in another crate brings it in beside
the machine under that name (`use <crate>::<path>::<seam>;`), as the index of
`tools/codegen/trees/rust-integration.toml` does with `pub use sce_seam_conformance::generated::stock;`. A `no_std`
Rust machine refuses the import. A C11 machine's header includes the seam's, `#include "<seam>.h"`, so the seam's
header is generated beside the machine's or onto its include path (section 4.2).

### 3.2 An operation that answers: `<invoke type="sce:seam">`

```xml
<state id="asking">
  <invoke type="sce:seam" id="reserve" sce:operation="stock.reserve">
    <param name="wanted" expr="want"/>
  </invoke>
  <transition event="done.invoke.reserve" target="counting">
    <assign location="got" expr="_event.data.result"/>
  </transition>
  <transition event="error.seam.contract" target="broken"/>
  <transition event="error.seam.timeout" target="late"/>
</state>
```

- `sce:operation="<alias>.<operation>"` names the operation, and there is one `<param name>` per parameter of it. The
  build derives the call's request (a field per parameter) and its completion (the one field `result`), so each
  argument is held to its parameter and `_event.data.result` is typed by the result (items 2 and 4).
- The call is synchronous unless its operation waits: the machine calls the operation as the invocation starts, and
  its completion, `done.invoke.<id>`, or a breach, goes on the external queue with `_event.invokeid` the invocation's
  id. No cancel reaches a call that is running, and a saved state never holds one (item 6). A world that must wait
  longer than a machine may stand still is called through an operation declared `waits="true"` (ADR 0243, D1), whose
  call a saved state does hold and a cancel does reach (section 3.7).
- Two attributes say more of a call of an operation that waits: `sce:observes="<stream>"` names the observed stream
  the page of an operation that pulls is appended to (section 3.8), and `sce:for="<journal>"` the journal whose entry
  the call carries out (section 3.7).
- A declared failure is a value of the result, which the statechart handles where it reads `_event.data.result`, not
  an error event (item 4). A result that is an enumeration is read against `<alias>.<variant>` of the statechart's own
  import of that enumeration, from the document the seam imports it from ("Amended for the first seam written above
  another", item 1).
- A call carries `bool`, the fixed-width integers, an enumeration, a byte string and a text, each as a parameter and
  as the result, at the seam's bound. It converts nothing between a text and a byte string: a text the machine
  computes, given for a byte-string parameter, is refused ("Amended for a call that carries a byte string and a
  text", items 2 and 3). A handle and a fixed array are not carried: a call of an operation that takes or answers
  one is refused on the call.
- A call carries a `bool`, an integer or a byte string that may be absent as a parameter, and a `bool`, an
  integer, a byte string or a text that may be absent as the result or a field of the record an operation answers
  ("Amended 2026-12-08: a seam takes a value that may be absent and a list of a count", item 7; ADR 0212, "Amended
  2026-12-21: order step 6"). The argument is an expression of the optional type
  (`<param name="limit" expr="ceiling"/>`, or `expr="null"`), no field of the request: each start site hands the
  operation the typed value, and one whose evaluation can fail is refused, so the document assigns it to a variable
  first. A byte string that may be absent is given as a list is, by the name of the variable that holds it
  (`<param name="seal" expr="seal"/>`), since C11 makes the struct that holds one in no expression. A text that may
  be absent given as a parameter, and an enumeration that may be absent, are refused on the call in words of their
  own.
- A call carries a list of a count of fixed-width integers or of texts as a parameter (the same amendment, item 7).
  A list is no value an expression reads, so the argument names the list variable that holds it
  (`<param name="acr" expr="wanted"/>`), whose element, text bound and count are each within the parameter's; a
  variable that may hold more, an expression and a name of no list variable are refused on the call. The list is no
  field of the request: each start site copies the variable into the form the seam takes a list in and lends the
  copy. A list an operation answers and a list of any other element are refused on the call in words of their own.
- An operation that answers a record is carried field by field: its completion holds the record's fields,
  `_event.data.<field>`, each of the field's type and an enumeration's in the statechart's own, in place of
  `_event.data.result` (ADR 0170, "Amended 2026-12-07: the host features are standard seams", item 6).
  `tests/seam_consumer/documents/signer.scxml` reads `_event.data.outcome` and `_event.data.tag` of
  `sce:std/crypto/mac.scxml`'s `tag`. Each field keeps the mark the record's schema declares on it
  (`sce:sensitivity`, ADR 0109 D14): `_event.data.bytes` of `sce:std/crypto/random_source.scxml`'s `draw` is a secret
  value, so a `<log>` of it, or of a value computed from it, writes `sce-secret` in its place ("Amended 2026-12-08:
  the completion of a call keeps the marks of the record it carries").
- What a call may not be is refused where it is written, `validation/seam-call`: a `sce:seam` invoke with no
  `sce:operation` or no `id`; a `src`, `srcexpr`, `typeexpr`, `idlocation`, `namelist`, `autoforward`, `<content>`,
  `<finalize>`, `sce:request`, `sce:result` or deadline parameter (the operation's `within` is the deadline); an alias
  no seam import names; an operation the seam does not declare, or one with no result; a `<param>` the operation does
  not declare, one given twice, or a parameter no `<param>` gives (item 3); `sce:observes` missing or empty on a call
  of an operation that pulls, or written on any other, and a `<param name="cursor">` on such a call; and an empty
  `sce:for`, or one on a call of an operation that does not wait or that pulls.

### 3.3 An operation of no result: `<sce:action>`

```xml
<state id="restocking">
  <onentry>
    <sce:action name="stock.restock" effect="notice"><sce:arg name="count" expr="got"/></sce:action>
    <assign location="got" expr="0"/>
    <raise event="restocked"/>
  </onentry>
  <transition event="restocked" target="granted"/>
  <transition event="error.seam.contract" target="broken"/>
  <!-- A breach ends the block its action is in, so got still holds what
       was reserved when the breach is taken. -->
  <transition event="error.seam.timeout" cond="got === want" target="late"/>
</state>
```

A statechart that imports a seam calls every `<sce:action>` through one: `name="<alias>.<operation>"` of an operation
with no result, one `<sce:arg name>` per parameter. A name that is no operation of an imported seam, an operation with
a result, an argument with no name or of no parameter, and an argument whose evaluation can fail are refused,
`validation/seam-call`; such an argument is assigned to a variable of the parameter's type first (item 8). An argument
whose bound the build does not know, or that is past the parameter's, is refused too ("Amended for a call that carries a
byte string and a text", item 4).

### 3.4 What is checked at the call

The caller of an operation checks each `<sce:require>` and `<sce:ensure>` clause that reads only the operation's
parameters, `result` and the variants of the seam's enumerations, and measures the call by the deployment's clock
against `<sce:returns within>` (item 5). A breach raises:

| Event | When | `_event.data` |
|---|---|---|
| `error.seam.contract` | a checked clause did not hold: a precondition before the body runs, a postcondition after | `{"seam", "operation", "clause"}` |
| `error.seam.timeout` | the call returned later than its `within`; the result is not delivered | `{"seam", "operation", "within_us", "took_us"}` |

From an `<invoke>` the event goes on the external queue in place of the completion; from an `<sce:action>` it is
raised on the internal queue, as every error of executable content is, and ends the block the action is in (items 5,
6 and 8). A clause that reads the abstract state or the world is not checked at run time: it is the premise the body's
proof discharges (section 6), and checking it would need the abstraction function in production code. The badge's
`issue` requires `len(name) > 0`, which reads only its parameter, so its caller checks it; its postcondition reads the
abstract state and the world, so its proof does.

### 3.5 The host the machine calls through

For a Rust machine that imports seams the build writes a trait `<Machine>Seams` with one accessor per import, named by
the import's alias, answering that seam's checked caller, and the machine's `<Machine>Actions` is bound by it:
`pub trait <Machine>Actions: <Machine>Seams`. An action that calls a seam adds no method of its own to
`<Machine>Actions`: what a host writes for it is the accessor of the seam. No invoker is registered for `sce:seam`, no
exit cancels the call, and no recording host is written, since a recorder holds no caller to answer with (item 9;
`sce-build/tests/a_statechart_calls_a_seam.rs`, `the_rust_machine_calls_the_operation_through_its_hosts_caller` and
`an_action_calls_an_operation_of_no_result_through_the_hosts_caller`). The host of `shop.scxml` in
`backends/rust/tests/tests/a_statechart_calls_a_proved_seam_body.rs`, doc comments left out:

```rust
struct Host<T: Stock<Shelf>> {
    stock: StockCaller<T, Shelf, Clock>,
}

impl<T: Stock<Shelf>> ShopSeams for Host<T> {
    fn stock(&mut self) -> &mut dyn StockCalls {
        &mut self.stock
    }
}

impl<T: Stock<Shelf> + 'static> ShopActions for Host<T> {}
```

and the machine made over it, with the proved body `ShelfStock`, a world `Shelf` of the test's and a clock in
microseconds:

```rust
let host = Host {
    stock: StockCaller::new(body, Shelf { on_hand }, clock),
};
let mut engine = sce_rust_runtime::Engine::new(ShopPolicy::new(host));
```

The policy holds the host, so an invocation and an action of one seam reach one body.

The host of a C11 machine is its table of function pointers, `<machine>_actions_t`. For a machine that imports seams
the table has a member per import, named by the import's alias, which answers that seam's checked caller
(section 4.2): `<seam>_caller_t *(*<alias>)(void *user_data)`, asked with the table's `user_data` at each call. The
machine has the table whether or not it writes an `<sce:action>`, and is started with
`<machine>_init_with_actions`, which refuses a table whose member is NULL as it refuses a NULL action. The caller a
member answers is not NULL, and the host keeps it, the body and the world while the machine runs. No request record
and no completion function are declared for the invocation: the machine hands the operation its arguments typed and
queues the outcome itself (ADR 0170, "Amended for a C11 machine that calls a seam", items 4 to 6). The host of
`shop.scxml` in `backends/c/tests/integration/test_a_statechart_calls_a_seam.c`, comments left out:

```c
typedef struct {
    stock_t body;
    stock_world_t shelf;
    stepping_clock_t clock;
    stock_caller_t caller;
} stock_deployment_t;

static stock_caller_t *shop_host_stock(void *user_data) {
    return &((stock_deployment_t *)user_data)->caller;
}
```

and the machine started over it, the caller filled with the body, the world and a clock in microseconds:

```c
deployment.caller.body = &deployment.body;
deployment.caller.world = &deployment.shelf;
deployment.caller.clock = read_clock;
deployment.caller.clock_data = &deployment.clock;

shop_actions_t host;
memset(&host, 0, sizeof(host));
host.stock = shop_host_stock;
host.user_data = &deployment;

static shop_t sm;
if (shop_init_with_actions(&sm, &host) != SHOP_START_OK) {
```

A C11 body is the functions the seam's header declares, so a program links one body of each seam. The call is made
on the stack of the machine's step, which holds the arguments and the answer at the bounds the seam declares for the
length of the call; nothing is allocated, and nothing the body was lent is held once it returns.

A C++ machine calls the same C11 body, through the entries the seam's C11 header declares (section 4.2), and includes
no header of the C11 lane: it declares each entry, and `struct <seam>_caller`, for itself, before its namespace. Its
host is `<Machine>Actions`, which has a pure virtual method per import, named by the import's alias as a method is
spelled, that answers a pointer to the seam's checked caller: `virtual ::<seam>_caller *<alias>() = 0;`. The struct
is one only C completes, so the host never reads through the pointer: the C source that holds the body, its world and
its clock fills the caller and hands the host its address. The machine asks at each call, hands the entry each
argument in its own type, and queues the outcome itself, so no request record, no `<Type>Invoker` for `sce:seam` and
no completion a host calls are declared; only `<Id>Result`, the completion record, is (ADR 0170, "Amended for a C++
machine that calls a seam", items 3 to 6). The host of `shop.scxml` in
`tests/integration/AStatechartCallsASeamTest.cpp`:

```cpp
struct ShopHost : G::shop::ShopActions {
    explicit ShopHost(seam_stock_deployment_t *made) : deployment(made) {}

    ::stock_caller *stock() override {
        ++asked;
        return seam_stock_caller(deployment);
    }

    seam_stock_deployment_t *deployment;
    int asked = 0;
};
```

and the C source that made the deployment, `tests/integration/seam_call/seam_bodies.c`, which is also the one source
of the program that defines the entries:

```c
#define STOCK_SEAM_ENTRIES
#define LABEL_SEAM_ENTRIES
#include "label.h"
#include "stock.h"

struct seam_stock_deployment {
    stock_t body;
    stock_world_t shelf;
    stepping_clock_t clock;
    stock_caller_t caller;
};

struct stock_caller *seam_stock_caller(seam_stock_deployment_t *deployment) {
    return &deployment->caller;
}
```

What a body written in C answers is held to the types the machine holds it in before any of it is delivered: a byte
string of more bytes than its bound, or a number no variant of an enumeration declares, refuses the completion whole,
as `error.execution` where the document takes that event and as nothing where it does not (item 7). A text the
machine hands over ends at its first zero byte, as every text a C function takes does.

### 3.6 Host invocations and what no seam covers

A host-run `<invoke>` of any type other than `sce:seam`, and an `<sce:action>` of a statechart that imports no seam,
keep the forms they had before seams (SCE Accepted Subset §2.11 and §2.12), and each is a premise no seam covers: the
judge of seams lists it for every statechart its manifest names (section 6.4). Seven host features have a standard seam
a statechart calls in their place, whose contract the judge reads (ADR 0170, "Amended 2026-12-07: the host features are
standard seams", and the amendment of 2026-12-09, item 8): `sce-host-random-bytes`
(`sce:std/crypto/random_source.scxml`, `draw`), `sce-host-mac` (`sce:std/crypto/mac.scxml`, `tag`),
`sce-host-cose-verify1` (`sce:std/crypto/cose_verify.scxml`, `verify1`), `sce-host-password-hash` and
`sce-host-password-verify` (`sce:std/auth/password.scxml`, `hash` and `verify`), and `sce-host-credential-issue` and
`sce-host-credential-revoke` (`sce:std/auth/credential.scxml`, `issue` and `revoke`). The host gives each body over its
own key store, random source, password checker and issuer, and the move from the host feature is in
docs/SCE_CODEC_CONSUMER_MIGRATION.md. A statechart that invokes one of these seven features itself is modelled as the
call of the seam's operation, its contract the host's promise (section 7; ADR 0170, "Amended 2026-12-09: a host
feature's invocation is the call of the standard seam that states it"). A statechart that imports a seam is generated
for Rust, for C11 and for C++ over a C11 body; Kotlin, Swift, Go, Python and the Interpreter refuse it by name at the
import (item 11; "Amended for a C++ machine that calls a seam", item 9).

One standard seam has no host feature before it: `sce:std/auth/identity.scxml`, a sign-in through an identity
provider (ADR 0212). Its operation `begin` answers the address to send the person to and the id of a flow the host
holds, and `finish` answers the claims of the token the host verified or one refusal
(`sce:std/auth/identity_finish_outcome.scxml`); the state, the nonce and the verifier of a flow, the provider's keys
and its client secret stay below the seam. It is the first standard seam whose contract spans two calls, so it
states its promises over a world state (section 2.4): a flow is spent at most once, a flow id no begin answered is
`unknown_flow`, and an answer is whole or empty. It is also the first that takes a value that may be absent and a
list of a count: `begin` is given what the document asks of the authentication, a maximum age
(`optional<uint32>`) and the context classes it takes (`list<string[256]>[8]`), the world keeps both with the flow,
and `finish` holds the token to them and answers the time and the class of the authentication, each of which may be
absent (`optional<int64>`, `optional<string[256]>`). "One of the classes asked for" is written as a term for each
place of the list, each behind a test of its count (section 2.7). The host gives the world over its flow store,
its HTTP and signature libraries and its clock; SCE ships none of them.

A value of a schema drafted by a language model is the standard seam `sce:std/model/generation.scxml` (ADR 0239). It
stands beside the host feature `sce-host-model-generate` rather than in its place: its operation `generate` names the
provider by the id the host's configuration gives it, sends only the text of a value of the input schema the document
declares, and answers the record `generation_answered`, an answer the host checked against the answer schema or one
refusal of `sce:std/model/generation_outcome.scxml`, with the record of the call (the provider, the model and its
version, the input schema, and whether the input was sent). Its world state says what left: a call that sent anything
sent the document's input to the provider it named, once, and an `answered` call carries the text the host's check
found a value of the schema. The answer is a personal value. Under the havoc of this contract a document's rules hold
whatever the model answers (ADR 0169, D11), which is the point of the seam: the model decides nothing.

### 3.7 An operation that waits

An operation declared `waits="true"` (ADR 0243, D1) is called from an `<invoke type="sce:seam">` alone, and its call
is a host-run invocation, not a call that ends where it starts. The start site checks the preconditions that read only
the parameters, through the function `admit_<operation>` of the seam's Rust unit (a breach is `error.seam.contract`
and nothing starts), and hands the call to the runner the host gave the root of the tree; the body runs there, and its
result or its breach arrives through the root's inbox, posted to the session that made the call. A saved state holds
the call while it runs, and a restore starts it again with `restarted` set under the identity it had, `[session id,
incarnation, invoke id, start]`, the four things that name every host-run invocation (docs/SCE_HOST_FEATURES.md
section 1, "Identity"). The exit of the state cancels it and tells the runner, and what the call answers after that is
dropped. `<sce:returns within>` is the call's deadline on the engine's clock: a call not completed within it ends with
`error.seam.timeout` and is cancelled.

The seam's world holds a handle `call` beside the handles it declares, which the world makes of the call's identity
(`fn call(&mut self, identity: &[u8]) -> Self::Call`) and the body is handed after the world, so the body passes it to
the world calls that name the call, an exchange's idempotency key among them, and never reads it. A machine that calls
one holds the host it is handed once, as a `SharedHost`: its acts reach the host through that lock, and the bodies of
its generated `<machine>_seam_call_bodies` table run over the same value (`StatePolicy::seam_calls`), so its
`<Machine>Seams` asks `Send`, and an act that comes while a body runs waits for it. The host gives the root of the
tree one `SeamCallRunner` with `Engine::serve_seam_calls`, which serves every session of the tree, a child the root
starts or a restore resumes as much as the root: it is handed each `SeamCall` to run off the engine's thread
(`SeamCall::run`) and told each cancel, as a `SeamCallCancel` that names the session. The reference host's runner is
`sce_rust_host_features::SeamCallThreads`, threads of its own. A machine with no runner serving it raises
`error.execution` where the call starts.

The world of a call that waits is where another system is reached, and for one reached over HTTP the reference host's
exchange is there for it (docs/SCE_HOST_FEATURES.md, section 5, "An exchange a seam's call makes"): a program written by
hand calls `ReferenceHost::exchange_for` in its world, and a generated server gives a world the exchange where
deploy.yaml says so (`servers.<name>.seams.<seam>.exchanges: true`; docs/SCE_SERVER_DEPLOY.md, section 2.6).

A call that carries out the entry of a journal its machine follows says so, `sce:for="<journal>"` (ADR 0243, D6), and
is named by the entry in place of the invocation: `["fact", store identity, position, machine, seam, operation]`, of the
entry the session took last. Every start of the call for that entry hands the world the same identity, a restore's, the
document's next after a transient answer, and a session made again's, so what the world keeps under it (the request an
exchange sent, its idempotency key) is one for all of them; the write that takes the session past the entry lets go of
it. The build refuses a call whose session could take another entry while it runs (docs/SCE_ACCEPTED_SUBSET.md, section
2.8).

What a start again cannot repeat is refused: an operation that waits takes no parameter a request does not carry
(`validation/seam-call`), an `<sce:action>` calls none (`validation/seam-call`), and a seam below another has none.
It is generated for Rust alone: C11 and C++ refuse a call of one, and the C11 header and harness of a seam of one,
with `generate/unsupported-feature` (D10). The model of a machine that calls one holds the call's completion apart
from its start, for a step of the environment (section 7).

### 3.8 An operation that pulls

An operation that waits may pull (ADR 0243, D2): it answers the changes another system made after a cursor, and the
build writes what stands between the answer and the event journal. `tracker.scxml` of the conformance crate declares
one, whose page holds records of two schemas the seam imports:

```xml
<sce:operation name="changes" result="record:pulled" waits="true" pull="true" page="changed removed">
  <sce:param name="cursor" type="bytes[journal_cursor=1024]"/>
  <sce:param name="most" type="uint16"/>
  <sce:returns within="5000000us"/>
  <sce:require cond="most &gt; 0"/>
</sce:operation>
```

`watcher.scxml` beside it calls the operation and names the observed stream the page is appended to:

```xml
<invoke type="sce:seam" id="pull" sce:operation="tracker.changes" sce:observes="tickets">
  <param name="most" expr="most"/>
</invoke>
```

- **The cursor is the platform's.** The start site hands the operation the cursor the session keeps for the stream,
  empty before the first page, and no `<param>` gives it. After `pulled` the session keeps the record's `next`, after
  `cursor_expired` an empty cursor, so that the next call reads the source's whole state again, and after any other
  outcome the cursor it had.
- **The body writes the page** the caller lends it after the parameters (Rust `TrackerChangesPage`), at most
  `journal_page` entries (`TrackerChangesEntry`), each the source's id of the item, the version the source stated of
  the change, empty where it states none, and the change, one variant for each alias of `page`. The checked caller
  holds what it wrote to what it answered: a page is empty and `next` is empty unless the outcome is `pulled`, and
  `changes` is the page's count. The document reads the record alone, never the page: the outcome, whether the source
  has `more`, and `changes`.
- **A change may hold a JSON object of no schema**, `json_object[B, depth D, members K]` or an `optional` of one
  (docs/SCE_ACCEPTED_SUBSET.md, section 2.15), which nothing else of a seam holds. The body makes one of the source's
  text by `sce_rust_runtime::json_object::read`, the one way there is, and answers `malformed` where that refuses the
  text. The object is kept as its canonical text, so an item pulled again in another spelling is the change the stream
  already holds. The payload of such a record is named with `Heap` storage, since the page stands in the frame of the
  body's call, so the crate that holds the seam's unit takes `sce-forge-runtime` with its feature `alloc`.
- **The write is the session's.** The changes are appended to the stream by the write that keeps the session's
  checkpoint, with the cursor past them, each change once for its id and its version (SCE_MESH.md §10.11); a change
  whose version the source does not state is given the SHA-256 of its record.
- **The deployment names the stream**, its schemas and the one machine that pulls into it (`streams.<name>.pull`,
  SCE_MESH.md §14). The stream's schemas are those of the operation's `page`, and each marks the field that holds the
  source's time of change, `sce:valid-time="from"` (docs/SCE_ACCEPTED_SUBSET.md, section 2.8).

## 4. What is generated

A seam document generates its interface for Rust and for C11, the languages of the checkers that prove its bodies
(Kani, CBMC). Every other backend reads and checks a seam document and refuses to generate it, by name
(`generate/unsupported-feature`; D2, "Amended in order step 2", item 9).

### 4.1 The Rust unit

`sce-codegen generate <seam> --language rust --output-dir <dir>` writes `<seam>.rs`, beside the units of the
enumerations it imports, which it names as its siblings (`super::<name>`), so they share one parent module. From the
badge, `backends/rust/seam-conformance/src/generated/badge.rs` holds, doc comments left out here:

```rust
pub trait BadgeWorld {
    fn show(&mut self, text: &BadgeText8);
}

pub trait Badge<W: BadgeWorld>: Sized {
    fn issue(&mut self, world: &mut W, name: &BadgeText8);

    fn read(&mut self, world: &mut W) -> BadgeText8;
}

pub trait BadgeAbstraction {
    fn abstract_state(&self) -> BadgeState;

    fn invariant(&self) -> bool {
        true
    }
}

pub trait BadgeCalls: sce_sealed::Sealed {
    fn issue(&mut self, name: &BadgeText8) -> Result<(), BadgeFault>;

    fn read(&mut self) -> Result<BadgeText8, BadgeFault>;
}
```

- **`<Seam>World`** declares the world's calls, which a deployment implements by an adapter to its stack, below the
  seam (D2). Each handle is an associated type of it, `type <Handle>;` with no bound, so a body generic over the
  world may only move a handle: it knows no constructor, no `Copy`, no `Clone` and no operation of it ("Amended in
  order step 2", item 11; `link_tx`'s `type FrameBuffer;`). For each seam below, it has an accessor answering that
  seam's checked caller ("Amended for the first seam written above another", item 2).
- **`<Seam><W>`** is the trait of the operations a body implements over any world `W`:
  `fn init(world: &mut W) -> Result<Self, <Outcome>>` where the seam declares an init, and one method per operation,
  each taking `&mut self` and `world: &mut W` before its parameters.
- **`<Seam>State`** is the abstract state (`Debug`, `Clone`, `PartialEq`, `Eq`) with `initial()`, and
  **`<Seam>Abstraction`** is what a body gives its proof: `abstract_state` and `invariant`, which answers `true`
  unless the body states a stronger one (D3). A seam of no abstract state has no state type and no `abstract_state`;
  its abstraction keeps `invariant` alone.
- **`<Seam>Fault`**, **`<Seam>Calls`** and **`<Seam>Caller<T, W, C>`** are the machine's side (section 3.4):
  `<Seam>Calls` is sealed and `<Seam>Caller` is its one implementation, holding a body `T`, its world `W` and a clock
  `C: FnMut() -> u64` of microseconds (`new`, `body`, `world`, `into_parts`).
- A `bytes[N]` is `<Seam>Bytes<N>` and a `string[N]` `<Seam>Text<N>` (`<Seam>BytesFrameMax` for a named bound),
  aliases of the portable bounded types, held in place (`SceBytes<N, Inline>`, `SceString<N, Inline>`), which the unit
  names through its runtime (`::sce_forge_runtime::portable`), so the crate that compiles the unit depends on
  `backends/rust/forge-runtime` alone, as `backends/rust/seam-conformance/Cargo.toml` does.
- An `optional<T>` is `Option<T>`, passed and returned as a value, but one of a byte string or a text, which is
  taken by reference (`&Option<<Seam>Text<N>>`) as the one it holds is. A `list<T>[N]` is the bounded list of that
  module held in place, which the unit names as
  `::sce_forge_runtime::portable::BoundedList<T, N, ::sce_forge_runtime::portable::Inline>`, taken by reference and
  returned as a value, its element of a text or a byte string the alias above; a body reads it by `as_slice`
  ("Amended 2026-12-08: a seam takes a value that may be absent and a list of a count", item 4).

### 4.2 The C11 header

`sce-codegen generate <seam> --language c --output-dir <dir>` (`c11` is accepted too) writes `<seam>.h`. From the badge,
`backends/rust/seam-conformance/c11/generated/badge.h` holds, comments left out here:

```c
typedef struct badge_world badge_world_t;

void badge_world_show(badge_world_t *world, const sce_static_string_8_t *text);

typedef struct badge badge_t;

void badge_issue(badge_t *self, badge_world_t *world, const sce_static_string_8_t *name);

sce_static_string_8_t badge_read(badge_t *self, badge_world_t *world);

typedef struct badge_state {
    sce_static_string_8_t holder;
} badge_state_t;

static inline badge_state_t badge_initial_state(void) {
    badge_state_t state = { .holder = { { 0 } } };
    return state;
}

badge_state_t badge_abstract(const badge_t *self);

bool badge_invariant(const badge_t *self);
```

- `struct <seam>_world` is completed by the deployment's adapter, which defines each world call
  `<seam>_world_<call>`; the harness completes it for the proof.
- `struct <seam>` is the body's state, which the body completes (section 5.2). Each operation is
  `<seam>_<op>(self, world, ...)` and the init `<seam>_init(self, world)`; `<seam>_abstract` and `<seam>_invariant`
  are D3's `abs` and `inv`, both the body's to define.
- A handle is a pointer to an incomplete `struct` (`link_tx`'s `link_tx_frame_buffer_t`). A text is held in the
  buffer of its bound and the byte of its terminator, `sce_static_string_<N>_t`, and passed by a pointer; a byte string
  in `sce_static_bytes_<N>_t`; a named bound in `<seam>_bytes_<limit>_t`, filled by `<seam>_bytes_<limit>_of`.
- A seam that holds a byte string includes the C forge runtime's `sce/c/forge/bytes.h`, whose view
  `sce_forge_bytes_view_t` the fill functions read; a seam of texts and integers alone includes nothing of SCE's. The
  build entry links that runtime (section 4.3).
- An `optional<T>` is the struct of `present` and `value` that the C forge runtime's `sce/c/forge/optional.h` declares,
  `sce_optional_<elem>_t`, which the header includes where the seam holds one and declares itself for an enumeration
  and, over the buffer of its bound, for a byte string or a text (`sce_optional_bytes_<N>_t`,
  `sce_optional_string_<N>_t`, each under the guard every unit that holds one shares); it is passed and returned as a
  value, but one of a byte string or a text, which is passed by a pointer to the caller's. A `list<T>[N]` is a struct
  the header declares once, of `items[N]` and the
  count `len`, `<seam>_<elem>_list_<N>_t`, passed by a pointer to the caller's and returned as a value. C11 holds a
  place for an absent value and for each element past the count, which a body reads no value of the contract from
  ("Amended 2026-12-08: a seam takes a value that may be absent and a list of a count", items 4 and 5).
- The header ends with the seam's checked caller, under `#ifdef SCE_SEAM_CHECKED_CALLS`: `<seam>_caller_t`, which
  holds a body, its world, the deployment's clock in microseconds (`sce_seam_clock_fn`) and what the clock is handed,
  and a function per operation, `<seam>_call_<op>(caller, ..., result, fault)`, which takes the operation's
  parameters as its own function takes them, the place of the result where the operation answers one, and the place
  of the fault (`sce_seam_fault_t`), and answers whether the call kept its contract. For the badge:

  ```c
  typedef struct badge_caller {
      badge_t *body;
      badge_world_t *world;
      sce_seam_clock_fn clock;
      void *clock_data;
  } badge_caller_t;

  static inline bool badge_call_issue(badge_caller_t *sce_seam_caller, const sce_static_string_8_t *name,
                                      sce_seam_fault_t *sce_seam_fault);

  static inline bool badge_call_read(badge_caller_t *sce_seam_caller, sce_static_string_8_t *sce_seam_result,
                                     sce_seam_fault_t *sce_seam_fault);
  ```

  The functions are defined in the header (their bodies are left out above, and their lines wrapped). They check what section 3.4 says a
  caller checks, in the order the Rust caller does, and read each clause in 128 bits through `sce/seam_call.h` of the
  C seam runtime: an operation C leaves undefined (an overflow, a division by zero, a reading outside an array) has no
  value, and a clause with no value is a breach, where the Rust caller panics. The value of an absent `optional<T>`
  and an element past a list's count have none either, and a count is read no further than the places its list has,
  since no proof holds what a body answered to its type here. A clause that compares two lists of byte strings or of
  texts whole has no expression in standard C11, and the header of a seam whose call would check one is refused by
  name: such a contract compares them element by element ("Amended 2026-12-08: a seam takes a value that may be
  absent and a list of a count", item 5). The caller is compiled where the
  compiler has a 128-bit integer (`__SIZEOF_INT128__`); elsewhere the header declares the world, the operations and
  the abstraction alone, and a machine that calls the seam stops its compilation with an `#error`. A body and its
  world need none of it ("Amended for a C11 machine that calls a seam", items 2 and 3).
- **The entries**, which a C++ machine calls the seam through (section 3.5), one over each checked call:

  ```c
  int badge_enter_issue(struct badge_caller *sce_seam_caller, const char *name, const char **sce_seam_clause,
                        uint64_t *sce_seam_within_us, uint64_t *sce_seam_took_us);

  int badge_enter_read(struct badge_caller *sce_seam_caller, char *sce_seam_out, size_t sce_seam_outcap,
                       const char **sce_seam_clause, uint64_t *sce_seam_within_us, uint64_t *sce_seam_took_us);
  ```

  An entry is a function of external linkage whose every parameter is a type C and C++ spell alike (their lines are
  wrapped above): a truth value or an integer as it is, a value of an enumeration as the number its document declares
  for it (`uint64_t`), a text as its characters and a NUL, a byte string as its bytes and their count
  (`sce_seam_len_<parameter>`). What the operation answers comes back through places the caller gives: a value
  through `sce_seam_out`, a text into `sce_seam_out` of `sce_seam_outcap` bytes, a byte string into the same with the
  length the body gave in `*sce_seam_outlen`, and a record field by field (`sce_seam_out_<field>`). The entry answers
  the kind of the breach, `sce_seam_fault_kind_t` as an `int`: `SCE_SEAM_FAULT_NONE`, or the breach with its clause
  or its two times in the last three places and every place of the answer as it was. The entries are declared
  wherever the checked caller is and defined by the one C source of a program that defines `<SEAM>_SEAM_ENTRIES`
  before it includes the header, the source that holds the body or one beside it; where the compiler has no 128-bit
  integer that source stops its compilation with an `#error`. An operation over a fixed array has no entry ("Amended
  for a C++ machine that calls a seam", items 1 to 3).

### 4.3 Where they land, and the build entries

A repository chooses where the units are written, as for every generated file. This repository commits its seams'
units as trees of `tools/codegen/trees/`: `seam-conformance.toml` writes the badge's Rust unit into
`backends/rust/seam-conformance/src/generated` and its C11 header into `backends/rust/seam-conformance/c11/generated`;
`link-runtime.toml` writes the standard link seams for `backends/rust/link-runtime`; `runtime-c.toml` writes the C11
headers of the standard seams into `backends/c/runtime/seams/generated`. A consumer generates them through the build
entries of ADR 0111 D6 ("Amendment, 2026-12-06: the build entry"), which take a document of any forge kind:

- **Cargo**: the `sce-codegen-build` crate as a build dependency. `Generation::new().document("<seam>.scxml")`, with
  `.with_imports()` so the enumerations it imports are generated beside it, `.output_dir(...)` under `OUT_DIR`,
  `.limit(name, value)` for a named bound or `.limits_file(file)` for the build's limits file, then `.build()` and
  `write_module_declarations(...)`, whose file the crate
  includes. The language is Rust unless one is named, and a Rust run is written in the include form.
- **CMake**: `sce_add_forge(TARGET <t> DOCUMENTS <seam>.scxml LANGUAGE c11 WITH_IMPORTS)` from `cmake/SCECodegen.cmake`,
  which adds the header to the target and its directory to the target's include path, with `LIMITS name=N` for a named
  bound, each entry passed to every generation of the call as `--limit`, or `LIMITS_FILE file` for the build's limits
  file, passed as `--limits`. `LANGUAGE cpp` is refused for a seam, as
  every backend but Rust and C11 refuses one.
- **Bazel**: the repository rule `sce_codegen_plan` of `scripts/sce_repo.bzl` and the macro `sce_generated_library` of
  `@sce//:sce_codegen.bzl`, through the checkout's channel (ADR 0111, the amendments of 2026-12-08). The plan is
  declared once, in the consumer's MODULE.bazel or WORKSPACE, with the generator as a file, the documents, the language
  and the limits (`limits = ["label_max=16"]`); a BUILD file loads its `PLAN` and names no generated file.

- **Bazel, for Rust**: the macros of `@sce//tools/bazel:generated_library.bzl`, for a consumer that takes SCE as a Bazel
  module (ADR 0238, D5). `sce_generated_library` compiles one document as a crate, `sce_body_library` a seam's body and
  `sce_program` a program over them; the generator is a target of the same build.

`tests/seam_consumer` is the worked example of the first two. Its statechart `documents/kiosk.scxml` imports the seam
`documents/dispenser.scxml`, whose label is a `string[label_max=8]`, and the consumer gives `label_max` 16. Its crate's
`build.rs` generates the statechart and the seam it imports:

```rust
let built = sce_codegen_build::Generation::new()
    .document("documents/kiosk.scxml")
    .with_imports()
    .limit("label_max", 16)
    .output_dir("generated")
    .build()
    .unwrap_or_else(|error| panic!("{error}"));
built
    .write_module_declarations("generated.rs")
    .unwrap_or_else(|error| panic!("{error}"));
```

- `src/lib.rs` includes `generated.rs` in one module, so the machine `kiosk_sm` finds the seam's unit as its sibling,
  `super::dispenser`.
- `src/cup_dispenser.rs` is the body, and `tests/the_kiosk_serves_through_its_dispenser.rs` is the host of section 3.5:
  it hands the machine a `DispenserCaller` of the body over a world and runs it to each of its final states, a
  completion, a broken postcondition and a late return among them.
- The crate depends on what a machine that calls a seam compiles against: `sce-rust-runtime` with its defaults (a breach
  is raised through its `SeamBreach`, which the `std` profile holds) and `sce-forge-runtime`. It depends on
  `sce-portable-bytes` for its own sources, which name the bounded types by that crate.

The C11 side is the probe `seam` of `tests/install_tree_consumer`, a C project that finds an installed SCE's C
runtimes and no C++ tier (`find_package(SCE REQUIRED COMPONENTS seam_runtime_c)`) and calls

```cmake
sce_add_forge(
    TARGET probe_seam
    DOCUMENTS
        "${_sce_probe_seam}/documents/dispenser.scxml"
        "${_sce_probe_seam}/documents/receipt.scxml"
    LANGUAGE c11
    LIMITS label_max=16 code_max=12
)
```

and compiles `c11/cup_dispenser.c` and `c11/receipt_printer.c`, the bodies, and `c11/main.c`, the worlds and the
calls, against the headers with warnings as errors. The second seam, `documents/receipt.scxml`, holds a byte string,
`bytes[code_max=8]`, so its header includes the C forge runtime's `sce/c/forge/bytes.h`. For `LANGUAGE c11`,
`sce_add_forge` links the target with the C forge runtime and the C seam runtime (`SCE::forge_runtime_c`,
`SCE::seam_runtime_c`), which an install ships as exported targets of their own, each under an include root of its
own below `include/sce-c`: the C forge runtime's headers have the names of the C++ runtime's under `include/sce/forge`,
so the two are never on one include path, and a target that links both is refused when its build is generated (ADR 0111,
the amendment of 2026-12-07 on a deployment's limits). That program runs no machine: it calls
the bodies itself and checks what a checked caller checks; a C11 machine that calls a seam through the header's
checked caller is in section 3.5. `scripts/gate install-consumer` builds and runs both. `tests/codegen_build_consumer` and the
probe `forge` generate standard algorithms through the same entries.

A program whose C++ machine calls a seam has a C part, a library of its own, since one target reads one forge
runtime: the seams' C11 headers, their bodies and the source that defines the entries, compiled as C11 and linked
with the C runtimes privately, and the C++ target that holds the machine links the library. `tests/CMakeLists.txt`
builds `static_datamodel_generated_cpp_test` so:

```cmake
add_library(static_datamodel_seam_bodies_c STATIC integration/seam_call/seam_bodies.c)
sce_add_forge(
    TARGET static_datamodel_seam_bodies_c
    DOCUMENTS "${_SEAM_CALL_DOCUMENTS}/stock.scxml" "${_SEAM_CALL_DOCUMENTS}/label.scxml"
              "${_SEAM_CALL_DOCUMENTS}/meter.scxml"
    LANGUAGE c11
    OUTPUT_DIR "${CMAKE_CURRENT_BINARY_DIR}/generated_seam_bodies_c"
)
sce_add_state_machine(
    TARGET static_datamodel_generated_cpp_test
    SCXML_FILE "${_SEAM_CALL_DOCUMENTS}/shop.scxml"
)
target_link_libraries(static_datamodel_generated_cpp_test PRIVATE static_datamodel_seam_bodies_c)
```

The seam's document is given to `LANGUAGE c11` alone; the machine's generation reads it as the import it is and
writes no file for it.

The same program in Bazel is the package `tests/bazel_consumer/seam`, which `scripts/smoke_bazel_consumer.sh` builds and
runs (`scripts/gate embed-vendor`). Two plans are declared, the seams as C11 and the machines that import them as C++,
each machine's plan naming the seam it reads among its `imports`:

```python
sce_codegen_plan(
    name = "seam_bodies_plan",
    codegen = "@sce_codegen//:sce-codegen",
    documents = ["//seam:stock.scxml", "//seam:label.scxml", "//seam:meter.scxml"],
    language = "c11",
)

sce_codegen_plan(
    name = "seam_machines_plan",
    codegen = "@sce_codegen//:sce-codegen",
    documents = ["//seam:shop.scxml", "//seam:desk.scxml", "//seam:gauge.scxml"],
    imports = ["//seam:stock.scxml", "//seam:label.scxml", "//seam:meter.scxml"],
    language = "cpp",
)
```

and the package compiles each plan's files into a library:

```python
load("@sce//:sce_codegen.bzl", "sce_generated_library")
load("@seam_bodies_plan//:plan.bzl", SEAM_BODIES = "PLAN")
load("@seam_machines_plan//:plan.bzl", SEAM_MACHINES = "PLAN")

sce_generated_library(
    name = "seam_bodies",
    srcs = ["seam_bodies.c"],
    hdrs = ["seam_bodies.h"],
    copts = ["-std=c11", "-Wall", "-Wextra", "-Wpedantic", "-Werror"],
    plan = SEAM_BODIES,
)

sce_generated_library(
    name = "seam_machines",
    plan = SEAM_MACHINES,
    deps = ["@sce//:sce_base"],
)
```

The C library is handed the C forge runtime and the C seam runtime as implementation dependencies, as `sce_add_forge`
links them `PRIVATE`. The C runtimes are cc targets in Bazel, and C written by hand against a runtime's headers, with
no plan, is a `cc_library` that names them (`@sce//:sce_forge_runtime_c`, `@sce//:sce_seam_runtime_c`) among its
`deps` or `implementation_deps`; a C++ unit may include both forge runtimes' headers, as the package's
`both_forge_runtimes_probe` does. Bazel 7 reads `implementation_deps` under
`--experimental_cc_implementation_deps`, which the consumer states in its `.bazelrc`. A statechart that starts a child
machine, a C11 machine that needs a compiled tier of the C runtime, and the packaged `embed/` tree are not served by
these rules yet (the amendment's order).

A program whose machine and bodies are Rust is the package `tests/bazel_consumer/rust`, the kiosk of
`tests/seam_consumer` once more, which the same smoke builds and runs (`scripts/gate bazel-trees`). It takes SCE as a
Bazel module, and each document, body and program is a target:

```python
load("@sce//tools/bazel:generated_library.bzl", "sce_body_library", "sce_generated_library", "sce_program")

sce_generated_library(
    name = "dispenser",
    document = "documents/dispenser.scxml",
    limits = {"label_max": "16"},
)

sce_generated_library(
    name = "kiosk",
    imports = [":dispenser"],
    statechart = "documents/kiosk.scxml",
)

sce_body_library(
    name = "cups",
    srcs = [
        "cups/src/cup_dispenser.rs",
        "cups/src/lib.rs",
    ],
    crate_root = "cups/src/lib.rs",
    generated = "cups/src/generated",
    interfaces = [":dispenser"],
)

sce_program(
    name = "serve",
    srcs = ["src/main.rs"],
    bodies = [":cups"],
    crate_root = "src/main.rs",
    interfaces = [":dispenser"],
    machines = [":kiosk"],
)
```

- Each library is a crate of its target's name, and a generated unit is a module of it: `dispenser::dispenser`, and
  `kiosk::kiosk_sm` for the machine. A library of a document that imports others names theirs in `imports`, and gives
  their units beside its own.
- A statechart whose seam has no library named there is not generated, since its generation is given the documents of
  those libraries and no other.
- A named bound gets its number at the library of the document that states it, and every library that imports it is
  generated with that number.
- The body's crate declares the module `generated` with the units of its interfaces, as the crate the judge reads does,
  and the build writes them at the directory `generated` names.
- A library can be named to these macros alone. Another target that depends on one is refused, in the same package too
  (ADR 0238, D2), as the smoke has it for each target of `tests/bazel_consumer/rust/refused.BUILD`.
- The documents a library may be generated from are files of a package. A standard document (`sce:std/...`) has no
  library yet, and neither has a kind whose unit names more than the runtimes, as a link's does.

The generated unit's `source-hash` folds the document, every document it imports and the limits, and the judge of seams
holds the unit a body compiles against to it (section 6.1).

## 5. Writing the body

A body is correct when its init, from any answers its world's contracts admit, returns a refusal its contract admits
or a state `c` with `inv(c)` and `abs(c)` the initial abstract state; and when each operation, from any state `c` with
`inv(c)` and any arguments its precondition admits, returns, keeps every world call's precondition, and leaves `c'`
with `inv(c')` and the result and `abs(c')` as its postcondition admits (Hoare's two obligations, D3). The person
writes `abs` and, where a reachable abstract state admits concrete states no run reaches, `inv`, and writes no
harness, no stub, no world and no assumption: the generator writes those (D3, D4). Obligation 2 starts from any state
`inv` admits, not from the states a bounded run reaches, so a fact of the reachable states a body needs is stated in
`inv` ("Amended in order step 3", item 3).

### 5.1 A Rust body

The badge's Rust body, `backends/rust/seam-conformance/src/badge_bodies.rs`, from its first `use`:

```rust
use crate::generated::badge::{Badge, BadgeText8, BadgeWorld};

/// A badge: the name of its holder, which a display shows; by default no
/// name, the abstract state's initial one.
#[derive(Debug, Default)]
pub struct IssuedBadge {
    holder: BadgeText8,
}

impl<W: BadgeWorld> Badge<W> for IssuedBadge {
    fn issue(&mut self, world: &mut W, name: &BadgeText8) {
        self.holder.clone_from(name);
        world.show(&self.holder);
    }

    fn read(&mut self, _world: &mut W) -> BadgeText8 {
        self.holder.clone()
    }
}

#[cfg(kani)]
impl crate::generated::badge::BadgeAbstraction for IssuedBadge {
    fn abstract_state(&self) -> crate::generated::badge::BadgeState {
        crate::generated::badge::BadgeState {
            holder: self.holder.clone(),
        }
    }
}
```

- The body implements `<Seam><W>` for its type, generic over `W: <Seam>World`, and holds its state in its fields.
- `<Seam>Abstraction` is implemented beside it. Its two functions read only fields of the production build, and it is
  the only item of the file under `cfg(kani)`; `kani::assume` appears nowhere in the file (D3; "Amended in order step
  3", item 8). The badge's state is its abstract state, so `abstract_state` copies the field and `invariant` keeps its
  default.
- A body whose callers are generated machines never checks a precondition again: the machine's model holds them to it
  (section 7). A library seam answers a declared refusal where its precondition does not hold, by asking its world
  (D5 clause 3; D8).

**The condition, as it reads a Rust body** (D5; "Amended in order step 3", item 8). The rule reads the module of the
body's file as the pinned Kani toolchain prints it with `-Zunpretty=expanded`, so no macro hides a loop, a `static` or a
branch, and `?` is read as the `match` it is; the operations are the methods of `impl <Seam><W> for <type>`. A body is
refused, `formal/seam-harness-incomplete` with the file, the type and the clause, when:

1. **it keeps state but its fields**: a field of a type but `bool`, a fixed-width integer, an enumeration of the seam,
   `<Seam>Bytes` or `<Seam>Text`, a handle `W::<Handle>`, an `Option` of a handle, of a scalar or of an enumeration, a
   fixed array of these, or a `BoundedList` held in place (`Inline`) of a scalar, an enumeration, a byte string or a
   text of the seam; a `static` of the crate named or declared; `unsafe`;
2. **it loops past a constant bound**: a `for` over a range whose ends are integer literals or constants of the crate
   written as integer literals is admitted; `while`, `loop`, any other `for` and a cycle of calls among the operations
   are refused;
3. **it decides**: the condition of an `if`, a `match`, an `if let`, a `?` and the left side of `&&` and `||` must read
   at least one result of a world call and nothing but such results, literals and constants, through `let` bindings
   and patterns. A branch whose every other arm panics is no decision (`assert!`, `panic!`, `unreachable!`, an arm that
   panics, as a bounds check or the `unwrap` of a lent handle);
4. **it calls outside its world**: a call is a world call on the world parameter, an operation of the seam on `self` or
   `Self`, a constructor (`Ok`, `Err`, `Some`, `Self`), `new` or `from_slice` of the seam's byte strings, `new` or
   `from_text` of its texts, `core::mem::{replace, swap, take}`, a panic of the core library, or one of `clone`,
   `clone_from`, `as_slice`, `len`, `is_empty`, `copy_from_slice`, `unwrap`, `expect`, `is_some`, `is_none`,
   `is_ok`, `is_err`, `take`, `replace`, `eq`, `ne`. A closure, a macro left after expansion (but `format_args!` in a
   panic's message) and every other call are refused;
5. **it is shared**: `unsafe impl Sync` or `Send` for the type. Such a body is listed as an unjudged premise as well.

The refusals read as the rule writes them, the whole of one as the diagnostic's message:

```text
docs/formal/seams.json: 1 bod(y/ies) are refused before any harness runs, since a harness would not prove them complete: link_tx_bodies.rs: BlockingLinkTx: clause 2: the operation `tx` holds a `loop`, which has no constant bound
```

and the clauses of others:

```text
clause 3: the operation `tx` decides by an `if` on `answer == 0`
clause 4: the operation `tx` holds a closure
clause 1: the operation `tx` names the static `SENT`
```

**The unwinding bound** is one more than the largest constant bound of a loop of the body and every bound of a byte
string and length of a fixed array the seam writes, since copying and comparing them are loops in the library; a fixed
array of integers or truth values counts its bytes, its length times its elements' width, since the core compares such
an array whole ("Amended in order step 3", item 7; "Amended in order step 5", item 11). A list of a count counts as
the fixed array of its bound does. Unwinding assertions are on, so
a bound that does not suffice is a refusal, never a proof of less.

### 5.2 A C11 body

The badge's C11 body, `backends/rust/seam-conformance/c11/badge.c`, from its first `#include`:

```c
#include "badge_body.h"

void badge_issue(badge_t *self, badge_world_t *world, const sce_static_string_8_t *name) {
    self->holder = *name;
    badge_world_show(world, &self->holder);
}

sce_static_string_8_t badge_read(badge_t *self, badge_world_t *world) {
    (void)world;
    return self->holder;
}

badge_state_t badge_abstract(const badge_t *self) {
    badge_state_t state;
    state.holder = self->holder;
    return state;
}

bool badge_invariant(const badge_t *self) {
    (void)self;
    return true;
}
```

and the header it includes, `c11/badge_body.h`, which completes the body's state:

```c
#include "generated/badge.h"

// The name of the badge's holder, a text of at most 8 bytes held in the buffer
// of its bound and the byte of its terminator.
struct badge {
    sce_static_string_8_t holder;
};
```

- The body's files complete `struct <seam>` and define each function the header asks of them: each operation, the init
  where the seam has one, `<seam>_abstract` and `<seam>_invariant` (an answer of `true` where no invariant is
  needed). They define no world call and do not complete `struct <seam>_world`: the harness does both ("Amended in
  order step 4", items 1, 2 and 5).
- The harness includes the seam's header and a copy of the body's file by their absolute paths, so the `struct` the
  body completes must be complete in that file or in a header it includes; a body the harness cannot include so is
  refused.

**The condition, as it reads a C11 body** ("Amended in order step 4", items 4 to 6). The rule reads the goto program
`goto-cc` compiles the body and its harness into, as `goto-instrument --show-goto-functions --json-ui` prints it, so it
reads the program CBMC checks. A body is refused, `formal/seam-harness-incomplete`, one line per refusal naming the
file, the function and the clause, when a function reads a global or a static (clause 1); when a branch reads anything
but what world calls answered and constants, through the locals that hold them, a loop's counter of constant steps
among them (clause 3); when a call is other than a world call, a function of the body's files or of the seam's header,
`memcpy`, `memmove` or `memset`, or goes through a pointer (clause 4); when an instruction starts or ends a thread or an
atomic section (clause 5); or when the body holds an assumption or a name of the checker's (D3).

**Loops in C11.** The pinned CBMC's loop analysis reports no bound, so the rule does not read one: every loop and every
recursion is unwound to one more than the longest buffer the seam holds, a text's counted as `N + 1` for its
terminator, with unwinding assertions on. A loop longer than that fails its assertion and the body is refused by its
harness. A text is copied whole or by a loop of a constant bound: a loop that stops at the terminator branches on a
byte no world call answered, which clause 3 refuses ("Amended for a C11 body that holds a text", item 5).

**Values held to their types.** C11 holds a byte string's length, a text's terminator and an enumeration in bytes a
body can write any value into, so the harness asserts at each world call that what the body hands it is a value of
each parameter's type, and holds the abstract state to its type: assumed where `inv` is assumed, asserted of the state
an init or an operation leaves ("Amended for a C11 body that holds a text", item 4). The badge's second C11 mutant, a
name answered with its terminator overwritten, is refused by that assertion alone.

**One context at a time.** Nothing in C11 holds a body to one context, so every C11 body the rule admits is listed as
an unjudged premise, "admitted as called from one context at a time" ("Amended in order step 4", item 6).

## 6. Proving it

One command judges every body a repository declares, `sce-codegen formal seams`, a command of the formal judge a
repository runs on its own manifest at the SCE revision it pins (D6; ADR 0146).

### 6.1 Registering the body

The seams manifest (`docs/formal/seams.json` here; `schemas/sce-formal-seams.v1.schema.json`, `pre-release`) is
`{"v": 1, "implementations": [...], "statecharts": [...]}`, every path from the root the judge is given (`--root`, the
current directory when absent; no Git is asked, docs/adr/0238, D3), and none leading out of it ("Amended in order
step 3", item 2; "Amended in order step 4", item 9; "Amended in order step 6", item 10). The badge's two entries:

```json
[
  {
    "seam": "backends/rust/seam-conformance/documents/badge.scxml",
    "lane": "rust",
    "crate": "backends/rust/seam-conformance",
    "type": "IssuedBadge",
    "file": "backends/rust/seam-conformance/src/badge_bodies.rs",
    "interface": "crate::generated::badge",
    "mutants": [
      {
        "breaks": "the display is handed the name held before, not the one given",
        "from": "        self.holder.clone_from(name);\n        world.show(&self.holder);\n",
        "to": "        world.show(&self.holder);\n        self.holder.clone_from(name);\n"
      }
    ]
  },
  {
    "seam": "backends/rust/seam-conformance/documents/badge.scxml",
    "lane": "c11",
    "prefix": "badge",
    "file": "backends/rust/seam-conformance/c11/badge.c",
    "interface": "backends/rust/seam-conformance/c11/generated/badge.h",
    "mutants": [
      {
        "breaks": "the display is handed the name held before, not the one given",
        "from": "    self->holder = *name;\n    badge_world_show(world, &self->holder);\n",
        "to": "    badge_world_show(world, &self->holder);\n    self->holder = *name;\n"
      },
      {
        "breaks": "a name of eight bytes is answered with no terminator within its buffer",
        "from": "    return self->holder;\n",
        "to": "    sce_static_string_8_t answer = self->holder;\n    answer.data[8] = 'x';\n    return answer;\n"
      }
    ]
  }
]
```

| Key | Lane | What it names |
|---|---|---|
| `seam` | both | the seam document |
| `lane` | both | `rust` or `c11` |
| `crate` | `rust` | the directory of the package the body is built in |
| `type` | `rust` | the implementing type as the body's module writes it |
| `prefix` | `c11` | the prefix of every name of the seam's header, refused when it is not the header's |
| `file` | both | the file of the body |
| `interface` | both | of a Rust body the module the seam's unit is (`crate::...`), of a C11 body the header |
| `sources` | `c11`, optional | the other C files compiled with the body, whose functions the rule reads as the body's |
| `include` | `c11`, optional | the directories its headers are searched in beside its own (`link_tx`'s C11 body names two) |
| `limits` | both, optional | the numbers its deployment gives each named bound; absent, those of the run (`--limits`) |
| `weight` | both, optional | what its judgement weighs in a plan of parts (section 6.3); absent, one more than its mutants |
| `mutants` | both | the changes the judge must refuse, each `breaks`, `from`, `to`, and `in` where it is made in the seam |

A key the judge does not know, or a key of the other lane, is refused. The interface must be the seam generated at the
implementation's `limits`: its `source-hash` is compared with the one `generate` heads the unit with, and another is the
manifest not as the tree, `formal/declaration` ("Amended for the first seam written above another", item 4). A build
that writes its limits once, in a limits file (`sce-codegen --limits FILE`, docs/adr/0050, "Amended: a build writes
its limits once"), names no `limits` here and gives `formal seams` the file: an implementation that names none is
judged at the limits of the run, and one that names its own is judged at those, whole.
`statecharts` lists the statecharts the repository runs, whose uncovered premises the judge lists (section 6.4).

**Mutants.** Each is a change of the body that breaks what a user relies on, and must be refused: by the condition, by
a harness that fails, or by a cover not satisfied; a mutant of a pure seam's Rust body that the condition admits must be
refused by Kani and by Verus both. `from` must occur in the body's file exactly once and the changed body must build: a
mutant that shows nothing is refused as a declaration (D6; "Amended in order step 3", item 9; "Amended in order step 7",
item 7). Write one for each promise of the contract a body could break, and one for the condition where a body could
be tempted to decide on its own state, as `link_lend`'s last mutant does.

A mutant may name `in`, the seam's document as the implementation's `seam` names it: its `from` must then occur in
that document exactly once, and the harness is written from the changed document over the body as the tree holds it.
Any other file is refused as a declaration.

Such a mutant shows that a proof rests on a frame: `LentTxSlot`'s mutant lists `lent_size` in the frame of the world
call `capacity`, so the generated world changes the room of the slot when the body asks for it, and the frame of
`storage`, which lists no field, is refused. The frame has a mutant of each reader ("Amended 2026-12-07: the frame is
stated", item 6): a body that changes a field of its abstract state its frame does not list, and one that changes a
field of its world, each refused by Kani and by CBMC (`badge`'s `read`, in both lanes); that world call; and the
contract module `LinkTx.tla` with the `UNCHANGED` of its unlisted `state` taken out, which the models manifest
declares as an `incomplete` run that TLC must refuse to explore, naming `state` as the variable the action leaves
unassigned.

### 6.2 The tools

The judge runs only pinned tools, each admitted by its digest, as `tools/formal/toolchain.json` pins them
(`sce-codegen formal toolchain` prints them):

| Tool | Pin | Runs on | Judges |
|---|---|---|---|
| Kani | 0.68.0 | the Rust release `nightly-2026-08-21` | every Rust body |
| CBMC | 6.11.0 | (its own release, under `~/.local/cbmc/6.11.0`) | every C11 body |
| Verus | 0.2026.11.02.8bf68ee | the Rust release `1.99.1` | the Rust body of a pure seam, beside Kani |

`sce-codegen formal install --tool kani` (and `--tool cbmc`, `--tool verus`, or `--tool all`) fetches a pinned tool,
admits it by its digest and puts it where the judge looks; the judge itself never fetches. The Rust releases Kani and
Verus run on are looked for under `~/.local/rust/<release>`, where `scripts/install_rust.sh --declared <release>` of
the SCE checkout puts them (`--declared nightly-2026-08-21`, `--declared 1.99.1`). The judge asks only for the tools
the manifest needs: CBMC where it declares a C11 body, Verus where it declares a Rust body of a pure seam ("Amended in
order step 7", item 10; "Amended in order step 4", item 14).

**Tools a run declares.** A build runs the judge as an action, and what an action reads and does not declare is a fault
of its key. `formal seams --tools <DIR>` names the directory the tools are in, laid out as `~/.local` is
(`kani/<version>`, `verus/<version>`, `cbmc/<version>`, and `rust/<release>` for the releases Kani and Verus run on),
and `--crates <DIR>` the archives of the packages of crates.io the bodies are built from, each
`<name>-<version>.crate` as the registry serves it and cargo keeps it under `registry/cache`
(docs/adr/0238, "Decided while building step 3"). The judge then

- looks for a tool there and nowhere else, and refuses a Kani whose link leads to a Rust release the directory does not
  hold;
- admits each package a unit names by the checksum the workspace's `Cargo.lock` holds, before any body is judged, and
  lays the ones a unit names, and no other, out as the only registry cargo has;
- gives each run of a tool none of the caller's variables, and a home, a cargo home and a directory for what is written
  aside that are the judgement's own;
- reads no discharge kept on the machine: the build that runs it keeps the verdict.

A tool or a package that is not there is `formal/tool-unavailable` (exit 15), which is no verdict. What stays the
machine's is what the platform of an action is: the C library, the shell and the C compiler, found under
`/usr/local/bin`, `/usr/bin` and `/bin`. This repository's Bazel module makes the directory of tools
(`tools/bazel/seam_tools.bzl`).

### 6.3 Running the judge

```sh
sce-codegen formal seams --manifest docs/formal/seams.json --list
sce-codegen formal seams --manifest docs/formal/seams.json --list-units
sce-codegen formal seams --manifest docs/formal/seams.json
```

`--list` judges nothing: it writes every seam document of the work tree with each implementation the manifest names of
it, `<document> rust <crate> <type> <checkers>` or `<document> c11 <file> <prefix> <checkers>`, the checkers `kani`,
`kani,verus` or `cbmc`, and a document no implementation names alone on its line. It is the list of declared seams
ADR 0169 D14's checker is to read. A hidden directory, a build's output and another repository's checkout hold no
document of the tree. `--memory` bounds what Kani or CBMC and each process it starts may use (`auto` by
default).

`--list-units` judges nothing and needs no tool: it prints one JSON line per unit of the judgement
(`schemas/sce-formal-unit-list.v1.schema.json`, the list of `formal models` too), the declaration of the manifest first
and then each implementation, with every file a judgement of it reads by path and sha256 and the key of those, which
moves when one of them moves and only then (docs/adr/0238, D3; ADR 0226). A Rust body's files are its seam's documents,
each package it is built from by a path, whole, the workspace's manifest and lock, cargo's configuration, and each file
a source names outside its package (`#[path]`, `include!`, `include_str!`, `include_bytes!`); a C11 body's are its
seam's documents, the files compiled with it, and every file of its own directory and of each `include` directory. A
header found elsewhere is declared by naming its directory in `include`.

Each implementation is judged in a directory that holds the files of its unit and nothing else, so a file the list lacks
is not there and the body does not build; a document the generator reads outside the unit refuses the judgement. A copy
of the listed files alone, with no repository, is therefore judged as the tree is.

A package of a registry is no file of the tree. The unit names each in `packages`, by its name, its version, its source
and the sha256 of its archive as the workspace's `Cargo.lock` holds them: every one the lock resolves for the body, for
every platform, since cargo reads the manifest of each. The lock is one of the unit's files, so the key holds them. A
body that takes one in a tree with no lock is `formal/declaration`, since nothing says what it is built from; one that
cargo's configuration takes from a directory of the tree is among the unit's files instead.

**Each body in a run of its own.** A build proves again only the body that moved where each is a run of its own
(docs/adr/0238, order step 4):

```sh
sce-codegen formal seams --manifest seams.json --alone '<unit>' > one.json
sce-codegen formal seams --manifest one.json --root <tree>
sce-codegen formal seams --manifest seams.json --root <tree> --refuse-premises --apart '<unit>' --apart '<unit>'
```

A unit is named as `--list-units` names it. `--alone` writes the manifest of that one implementation and judges nothing:
its entry with the version, as a text that an edit of another entry, or of how the manifest is spelled, leaves as it is.
The run over it reads the files of that unit and proves that body. `--apart`, given for every implementation of the
manifest, judges the declaration and the premises alone: it needs no tool, and reads the files the declaration's unit
names. An implementation it is not given, which no run would then judge, and a name of none are `formal/declaration`.
The premise of a C11 body is judged there; the run of the body alone lists it.

The rules of `tools/bazel/seam_verdict.bzl` make these runs the actions of a Bazel build, given the pinned tools as
declared inputs: `sce_seam_body` proves one body over the files it names, `sce_seam_verdict` holds each body's verdict
and the run of the declaration, and `sce_deployment` is the program whose build runs the verdict and fails with it.
`tests/seam_deployment` is a deployment written with them, a Bazel module as a consumer's is. A body that takes a
package of a registry is refused there by the package's name, since no attribute gives an action its archives yet.

**In parts.** A judgement longer than one job of a lane is split (docs/adr/0120, D3; docs/adr/0170, "Amended
2026-12-31"):

```sh
sce-codegen formal seams --manifest seams.json --shard 2/4
```

judges the second of four parts of the implementations. Each part judges the whole declaration and its premises, and
then its own bodies alone, asking only for the tools those need. A body and its mutants are one unit, and the units are
spread largest first, each to the part that has least so far, so every body is in one part and in no other, whichever
machine plans. What a body weighs is its `weight`: write the seconds its judgement took, as the lines `--` of a run say
them, for every body or for none, since the plan compares them. The heaviest body is the least the longest part can be,
so more parts than bring it there gain nothing. No verdict is kept under a weight: a figure measured anew proves no body
again. `--shard` stands beside neither `--alone` nor `--apart`, which split a judgement for a build.

For each implementation the judge reaches these verdicts, printing each as it is reached ("Amended in order step 3",
item 9; "Amended in order step 4", item 7; "Amended in order step 7", item 6):

- `complete`: the condition of section 5 admits the body; a body it refuses is `formal/seam-harness-incomplete` and no
  harness of it runs;
- `init` and `step <op>`: the harness of the init and of each operation holds; Kani's harness is a module the judge
  appends to a copy of the body's file in the copy of the unit's files, CBMC's a translation unit beside a copy of the C11
  body, and the tree is never written;
- `covered`: every cover is satisfied: the init reached and its success, each operation reached with its precondition
  true, and each variant of an enumerated result (or of each enumerated field of a record) reached. A cover no execution
  reaches is a refusal, so no obligation holds because nothing reached it ("Amended in order step 3", item 6);
- `specified`, of a pure seam's Rust body: Verus verifies the specification written from the seam's contracts, whose
  functions are the body's own blocks, and prints no warning. A block that names `self`, `Self` or the world, or reads
  an item of its file, cannot be specified; a pure seam's parameters and results are truth values and fixed-width
  integers ("Amended in order step 7", items 2 to 6);
- each mutant refused.

The judge leaves through the formal family's codes: a body the condition refuses, `formal/seam-harness-incomplete`
(exit 1); a harness, a cover or a mutant that does not hold, `formal/verdict` (exit 1); a manifest not as the tree,
`formal/declaration`; a tool that cannot run, `formal/tool-unavailable` (exit 15), and one out of the memory it was
given, `formal/tool-out-of-memory` (exit 16), neither a verdict about the bodies. Every output is kept whole under `formal/kani`,
`formal/cbmc` and `formal/verus` of the build's target directory.

**The discharge cache.** A body whose every verdict held is kept under the digests of everything it read (the seam
document and every document it imports, every other file of its unit, the generated harness, the limits, the pins
and the reader of the tool's output), in the cache at `$SCE_DISCHARGE_CACHE`, else `~/.cache/sce-formal/discharge`,
and a later run reports it while none of them moved. A refused mutant is a refutation, which is never kept, so every
mutant is judged on every run (D6; "Amended in order step 3", item 10; "Amended in order step 4", item 8).

### 6.4 The unjudged premises

Beside the bodies, the judge lists, for every statechart the manifest's `statecharts` names, each premise no seam
covers: each `<sce:action>` of a statechart that imports no seam, each host-run `<invoke>` of another type than
`sce:seam`, and each seam a statechart imports of which the manifest declares no implementation; and every C11 body, as
called from one context at a time. Each is what ADR 0156's third premise rests on, said in the open ("Amended in order
step 6", item 10; "Amended in order step 4", item 6).

A premise the manifest takes on trust is named in its `assumed`, by what it is and with the reason it gives
(docs/adr/0238, D3): `{"statechart": "<chart>", "act": "<name>", "reason": "..."}` names every `<sce:action>` of the
name in the statechart, `"invocation": "<type>"` every host-run `<invoke>` of the type, `"seam": "<document>"` (from
the root) a seam it imports, and `{"body": "<file>", "reason": "..."}` a C11 body the manifest declares.
The judge lists a premise an entry names as `--   an assumed premise: ...; assumed: <reason>` and one no entry names as
`--   an unjudged premise: ...`. An entry of a statechart the manifest does not name, of a file that is no C11 body it
declares, named twice, or with no reason, and an entry that names no premise the judge finds, are `formal/declaration`:
an exemption that waives nothing would hide the next premise of its name.

Run with `--refuse-premises`, the judge refuses the judgement while a premise no entry names is left, before any tool
is admitted: `formal/premise-unjudged` (exit 1), each premise said. That is the judge the build of a deployment runs;
without the option a premise is listed and judges nothing.

**The list of assumptions only shrinks.** A build has no base to compare a manifest with, so the judge a landing runs
does it: `sce-codegen formal isolation <base>..<head>` (section 6.5) refuses an assumption the manifest at the head
holds and the one its commits left the base with does not, naming it, `formal/assumption-grew` (exit 1), whatever
reason the commit gives (docs/adr/0238, D3). A reason reworded is the same assumption, one taken off is what the rule is
for, and the manifest a range introduces is the first list. A consumer's landing gate runs the same command over the
candidate's range, with `--seams <manifest>` where its manifest is not `docs/formal/seams.json`.

A statechart is read as its build reads it. A fragment it splices by name (`<xi:include href>`, `<sce:use template>`)
is searched in the statechart's own directory and then in each directory `formal seams -I/--include-dir <DIR>` names,
in the order given, as `generate --include-dir` searches it, so a premise a fragment holds is listed as one written in
place is. A statechart whose fragment no directory holds cannot be read, which is a problem of the declaration
(`formal/declaration`).

### 6.5 In this repository

The gate `formal-seams` (`scripts/gates/formal-seams.sh`, `.github/workflows/formal-seams.yml`) installs Kani, Verus
and CBMC and runs the judge on `docs/formal/seams.json`, the workflow in four parts (section 6.3), so a new body is
declared there with the `weight` its judgement takes. It is `ci_only`: no push and no landing runs it, since a
developer's machine need not carry the tools. Hosted CI runs it on each push of `main` whose paths its workflow names,
and `--ci-owed` names it for a change that reaches it; a red there is repaid by a follow-up commit, as for every gate
hosted CI audits after landing (docs/adr/0196, D2). A session that wants the verdict before landing runs
`scripts/gate formal-seams` through bx.

**A seam document is a check.** The judge of what changes a check, `sce-codegen formal isolation` (ADR 0115 D11), reads
a seam document an implementation is held to, whole but for its comments, and the manifest's implementations and
mutants, as checks: a commit that changes one changes nothing else but documents (`docs/**.md`) and names its reason in
a bullet `- Spec: <why>` of its message, and the regenerated units come in a commit after it. What is added (a new seam,
a new implementation) is no change of a check, and a body, its abstraction and its invariant are no check at all: the
judge of seams holds them (D6, "Isolation"; `sce-build/crates/formal/src/formal/isolation.rs`).

### 6.6 A body held to its signatures downstream

A repository downstream of this one judges its bodies with `sce-codegen formal seams` as this one does, and holds its
whole checkout with `sce-codegen formal allowlist --manifest <allowlist.json>` at the revision of SCE it pins
(docs/adr/0169, D13 and D14, and its amendment of 2026-12-07; `docs/formal/README.md`). The allowlist names the seams
manifest, and each body it declares is read as a body of the generator's signatures alone: it uses the generated units
and `core::mem`, declares its constants and the types it implements, implements the seam's operations and abstraction
traits with no function they do not declare, names nothing the generator did not write, and holds no `static`, which
every implementation in the process would share past its fields. A body that breaks one is `formal/allowlist`, by its
file and why; a C11 body is refused whole, since the checker reads Rust alone.

## 7. The model of a machine that calls a seam

A machine is proved alone against the promises of what it is connected to (ADR 0156 D8), and a seam's promise is its
contract module. ADR 0170, "Amended in order step 8", composes a statechart's model with the contracts of the seams it
calls; its fixture is `sce-build/tests/fixtures/formal_seam_call`, a chart `door.scxml` that calls the seam
`gate.scxml` beside it twice.

```xml
<state id="asking">
  <invoke type="sce:seam" id="ask" sce:operation="gate.pass">
    <param name="first" expr="true"/>
  </invoke>
  <transition event="done.invoke.ask" target="again">
    <assign location="got" expr="_event.data.result"/>
  </transition>
  <transition event="error.seam.contract" target="fail"/>
</state>
```

```xml
<sce:operation name="pass" result="bool">
  <sce:param name="first" type="bool"/>
  <sce:require cond="first"/>
  <sce:require cond="open"/>
  <sce:modifies field="open"/>
  <sce:ensure cond="result === open &amp;&amp; open === old(open)"/>
</sce:operation>
```

- **A call is a step of the semantics.** Appendix D (`docs/formal/AppendixD.tla`) gains the states that invoke: once a
  macrostep is done, the states that entered invoke in entry order, in one step of their own, `Call`, before an
  external event is taken. The step takes any answer the seam's contract allows from the state the seam is in
  (`services`): the havoc within the contract of ADR 0169 D10 (items 1 and 3).
- **The precondition is the chart's obligation.** `CallsKeepPreconditions` is checked at every call: every answer the
  calls may give kept every `<sce:require>` of its operation, read over the arguments and the state the seam is in. A
  clause the caller checks at run time answers `error.seam.contract` and leaves the seam as it was (item 2).
- **The chart is judged under the seams' guarantee.** The flat module's part `SeamsKeepContracts` is the guarantee
  that each seam keeps its contract; a run with it holds the chart's properties under it, and a run without it shows
  what they rest on (item 3). `error.seam.timeout` stays an outcome of every call of an operation that declares
  `within`, since no proof of a body bounds its time.
- **A call of an operation that waits completes by a step of the environment.** `Call` makes it at its start and
  holds each outcome, the answer, the breach of a postcondition and the timeout alike, with the state that made the
  call (`awaited`), until `Complete`, a step of the environment under the part `CallsComplete`, puts it on the
  external queue, before or after any other external event; the exit of that state drops it, as the runtime's cancel
  does (ADR 0243 D1). A precondition the call checks is refused at the start, as before. `Waiter.tla`, of
  `waiter.scxml` beside `door.scxml`, passes with the part and waits forever without it.
- **The contract is the contract module's.** A clause is translated once, as the contract module writes it
  (`sce-build/crates/formal/src/formal/seam_model.rs`), and an integer is explored over `IntValues` within its type's range
  (item 4). `sce-codegen contract-module <seam>` writes a seam's contract module on standard output, and `--config` the
  configuration of the run that explores it; `docs/formal/LinkTx.tla` is `link_tx`'s, committed and declared in
  `docs/formal/models.json` as a run that states no property ("Amended in order step 2", item 13).

**Writing and judging the model.** `sce-codegen model <chart> --module <Module>` writes the module, and with `--flat`
and `--assumptions` the flat module and the assumptions module it extends; `--queue-slots` and `--delayed-slots` name
the slots the queues are held in. This repository writes `Door.tla`, `DoorFlat.tla` and `DoorAssumptions.tla` so, with
`--w3c-verdict`, in the step `document-models` of `scripts/regen_all_committed_trees.sh`. The configurations are written
by hand: `docs/formal/Door.cfg` gives `SeamsKeepContracts = TRUE` and checks `NeverFails`, `CallsKeepPreconditions`,
`NoOverflow`, `TypeOK`, `QueueBound` and the property `Refines`. The models manifest declares the runs, among them the
two that take the part out:

```sh
sce-codegen formal models --manifest docs/formal/models.json --only Door
```

judges them: under the guarantee the session passes and every call keeps the gate's preconditions; without it TLC finds
a session that ends in `fail` (`Door_without_contracts.cfg`) and a call made while the gate is shut
(`Door_without_contracts_precondition.cfg`).

**What the model holds of a call** (ADR 0170, "Amended 2026-12-08: the model of a call holds what a call carries"): a
truth value, an integer and an enumeration; a byte string as its bytes and a text as its code points, each explored
over the constants `ByteValues` and `MaxBytesLength` of the document's assumptions module, which a verdict holds
within; a record an operation answers, as a completion that carries its fields; and a function of the world as the
graph of its answers so far, fixed at its first application to each argument. A value that may be absent is held as
the statechart's model holds one (`Values.tla`'s `Absent` and `Present(v)`), and an answer that may be absent is
explored over `Absent` and `Present` of each value of its element; a list of a count a call takes is the sequence the
chart's list variable holds, given by its name, and explored by no outcome (ADR 0212, "Amended 2026-12-21: order step
6"). The contract module explores the same values as sequences (`<<>>`, `<<v>>`; ADR 0170, "Amended 2026-12-08: a
seam takes a value that may be absent and a list of a count", item 5); the model of a call translates the same clauses
over the values the chart holds, as it holds a text as its code points.

**A host feature's invocation** (ADR 0170, "Amended 2026-12-09: a host feature's invocation is the call of the standard
seam that states it"): a host-run `<invoke>` of one of the seven features section 3.6 lists is the call of the seam's
operation, read under the name `host_<seam>` (`host_mac`), every precondition the chart's obligation and no clause
checked at the call. The completion carries the host's result, `error` the empty text where the outcome is the feature's
success and the outcome's name where it is a failure, and the outcome `invalid_argument` is the refusal,
`error.execution` and no completion. The completion is put on the queue at the call, as the reference hosts answer in
the start; a verdict holds of a host that does. A verification that reads its payload as a record (`sce:payload`, item
9) reads the bytes the seam answers by a function of them the model holds the graph of (`host_payload_<R>`), each
reading no record, which completes as `not_a_record`, or one of the records the exploration names for the schema
(`<sce:decoded schema>`).

**What the model refuses by name** (`formal/no-translation`, item 6; that amendment, item 5): an `<invoke>` of a child
session or of a peer; a host-run `<invoke>` of a feature no standard seam states, or one that gives `_sce_deadline_ms`
or writes `src`, `namelist`, `<content>` or `idlocation` (ADR 0170, the amendment of 2026-12-09, item 7), or that reads
a payload as a record the exploration names none of (item 9); an `<sce:action>` of a statechart that imports a seam,
whose breach ends its block; a seam whose state or world state holds a fixed array, a list of a count or a seam
below; a parameter, a result or a record field that is a fixed array, a map or a set, a result or a record field that
is a list of a count, which no call answers; a precondition or an init's contract that applies a function of the
world; and a statechart a properties document observes. `shop.scxml`, which also calls an `<sce:action>`, has no
model yet.

## 8. Testing under the simulation host

A simulation host runs a deployment's generated machines from one seed or one script, on a clock it owns, and chooses
only what their connectors' promises and their seams' contracts allow (ADR 0156 D15; ADR 0178). What it computes, to
the bit, is `docs/SCE_SIM_HOST.md`; the Rust host is `sce_rust_world::sim` (`backends/rust/world`), the C11 host
`backends/c/sim`.

**The simulated world.** A seam's simulated world is generated from its document: `<Seam>SimWorld<C>` implements
`<Seam>World`, and for each world call tries the values its contract admits (the result first, then each world-state
field the call's frame lists, over its type's domain) and keeps every combination its postcondition admits; the chooser
`C` picks one (ADR 0178 D6, amendment A24; `docs/SCE_SIM_HOST.md` section 2.4). The body that runs over it is the real
body, so what a test learns is what the proved body does under every answer the contract allows: one body with the
proof (ADR 0156 D15, "One body with D7"). A hand-written double of a seam is a library seam of its own, and is proved
against the contract before it stands for the seam (ADR 0178 D6).

The Rust host's conformance test,
`backends/rust/world/tests/a_simulation_host_runs_a_deployment_from_a_seed_or_a_script.rs`, runs the kit's machine
`sim_latch` over the seam `tests/forge/conformance/sim_host/latch.scxml`: its host gives the machine a checked caller
of a body over the simulated world, whose chooser is the host's `WorldChoices` (two excerpts of its `latch_host`):

```rust
let chooser: Chooser = Box::new(
    move |module: &'static str, action: &'static str, answers: &[String]| {
        choices.choose(module, action, answers)
    },
);
...
LatchCaller::new(TryLatch, LatchSimWorld::new(chooser), clock)
```

where `choices` is `Host::world_choices()` of the host that runs the machine.

**A seeded run.** A `Host` (`Host::new(start_ms)`) is given its machines (`add_machine`, `add_machine_serving` for a
machine whose host invocations an invocation actor ends), its posters (`add_poster`) and its invocation actors
(`add_invocation`), and runs once: `Host::run` takes a `Run { deployment, strategy, bounds }` and the writer its
schedule is written to. The strategy is `Strategy::Uniform { seed }` or `Strategy::Pct { seed, depth, steps }`; the
bounds (`Bounds`: `steps`, `entries`, `time_ms`, `machine_steps`) end the run at a count, never at a duration. Each
world call a machine's step makes is answered by `below(n)` of its `n` admitted answers, drawn after the draws that
chose the step, and written as a `world_call` entry after the machine's entry, its `module` the seam's contract module
and its `args` the answer (`docs/SCE_SIM_HOST.md` sections 2.4 and 7). A machine whose start calls a simulated world
is refused (`NotRun`), since a start is no step and no script could name the answer.

**Replaying.** Every run writes its schedule, `sce-sim-schedule.v1` (`schemas/sce-sim-schedule.v1.schema.json`), and a
schedule is a script: `read_script(text)` reads its entries and `Strategy::Script(entries)` replays them. A failing
run's seed and schedule reproduce it. A script's `world_call` entry is replayed only where the step it follows made that
call; another call, or an answer the postcondition does not admit, ends the run `refused` at that entry, as
`action_not_offered` or `outcome_not_offered` (`docs/SCE_SIM_HOST.md` section 6; ADR 0178 A26).
`sce-codegen formal schedules --deployments <file> <schedule>...` judges a schedule's door against
`docs/formal/InboxService.tla`; a `world_call` entry is no action of that promise, and the judge passes over it
(`docs/SCE_SIM_HOST.md` section 8).

**Where it stands.** The simulated world is generated for Rust, by `sce_build::seam_sim_world_file` (template
`tools/codegen/templates/forge/rust/seam_sim_world.rs.jinja2`), which `backends/rust/world/build.rs` calls; it is a
function of `sce_build`'s library, which is no interface for another repository (ADR 0111 D6), and no `sce-codegen`
command writes it yet. The C11 host knows the `world_call` entry, and its simulated world, over the C11 world
prototypes, is to come (ADR 0178, "Amendment, 2026-12-05: what order steps 5 and 7 fixed"). Section 9 lists both.

## 9. What is not judged yet

Each of these is a premise the verdicts above rest on, or a part a developer cannot use yet. None is silent: the judge
lists the premises it can see (section 6.4), and the records name the rest.

- **A shared seam.** A seam whose type is `Sync` through interior mutability, or a C11 seam called from more than one
  context (an interrupt among them), is refused by D5 clause 5 (Rust) or listed as admitted for one context at a time
  (C11). Its contract module is its sequential specification, and judging a shared seam by linearizability against it
  is ADR 0197, whose order steps 2 to 6 are not in the tree yet (D5 clause 5; D7). A lending driver whose completion
  comes from an interrupt is such a seam.
- **The flow store of a sign-in.** `sce:std/auth/identity.scxml` states its promises over the history of the world,
  and a deployment's flow store serves several sessions: that the world call `claim` checks a flow and spends it in one
  step is a premise of the world's adapter, judged as a shared seam once the monitor of ADR 0197 is in the tree (ADR
  0212, D6 and order step 5). No body of it is in `docs/formal/seams.json`: the body is the host's, as the bodies of
  the host features' seams are.
- **Liveness of the world.** A contract says what an operation does when it returns; that it returns is the unwinding
  assertion's, and that the world eventually answers is not stated (D7). A model holds `error.seam.timeout` as an
  outcome of every call that declares `within`, and no proof bounds a body's time.
- **The link's receive side and the door's drive and ask.** `sce:std/link` holds the transmit seams `link_tx` and
  `link_lend` and no receive seam; `Link::poll` and `rx` stay hand-written until a receive seam declares them (ADR 0170,
  "Amended in order step 3", item 12). The receive coupling, the typed carriage inside the C11 core, and the drive and
  the ask of the door are ADR 0111 order steps 5 to 7.
- **The lists and the values that may be absent a call does not carry.** A seam takes a list and each check of a
  body holds one, and a statechart's call carries one of fixed-width integers or of texts as a parameter: a list an
  operation answers, a list of any other element and a fixed array are not carried; of the values that may be
  absent it carries a `bool`, an integer and a byte string, and a text where an operation answers one, and no other
  (section 3.2). No body's rule admits building a list (a constructor of the bounded list, `push`), only reading,
  copying and passing one ("Amended 2026-12-08: a seam takes a value that may be absent and a list of a count", items
  6 and 7).
- **A C11 seam above another.** A C11 machine calls a seam through the checked caller of the seam's header, and a
  C++ machine through the entries the header declares over it (section 3.5). A seam above another is generated for
  Rust alone: the world of a C11 seam does not answer the checked caller of a seam below, and the CBMC harness does
  not describe one ("Amended for a C11 machine that calls a seam", item 11), so neither machine calls one.
- **A C++ machine that calls a seam, where the C compiler has no 128-bit integer.** The entries stand over the
  checked caller, which is compiled where the compiler has one; MSVC has none, and the source that defines the
  entries is refused there by name ("Amended for a C++ machine that calls a seam", item 9).
- **What the model refuses.** The cases of section 7's last paragraph have no model yet, among them an `<sce:action>` of
  a statechart that imports a seam. A call that answers a record, a byte string or a text, and a function of the
  world, are modelled (ADR 0170, "Amended 2026-12-08: the model of a call holds what a call carries"), and so is one
  that takes or answers a value that may be absent or takes a list of a count (ADR 0212, "Amended 2026-12-21: order
  step 6").
- **A function of the world in C11 and Verus.** The C11 harness and Verus apply no function of the world, and refuse a
  contract that applies one by name; the Kani harness proves such a body.
- **The C11 simulated world, and a simulated world for a consumer.** Section 8's last paragraph.
- **The contract module of `link_lend`** is not committed beside `LinkTx.tla`: its count of states has not been measured
  by a run of TLC ("Amended in order step 5", item 12).
- **A UTF-8 text in C11.** The C11 harness's texts hold any bytes but the NUL, so that a C11 body which writes a byte
  into a text keeps it UTF-8 is not proved ("Amended for a C11 body that holds a text", item 8).
- **The decision in a seam.** ADR 0169 D11's report of a decision found in a seam (`formal/seam-decision`) is not in
  the tree: no diagnostic has that code. D14's checker is (`formal allowlist`, section 6.6), and a deployment's build
  holding a verdict of every body and premise is the order of work of docs/adr/0238.
- **The wire formats are `pre-release`.** The seams manifest (`schemas/sce-formal-seams.v1.schema.json`), the
  simulation schedule (`schemas/sce-sim-schedule.v1.schema.json`), the discharge record and the authoring grammar
  (`schemas/sce-forge-ext.xsd`) may still change shape non-additively under the policy of `SCE_WIRE_CONTRACTS.md`, which
  is the registry of each surface's status.

## 10. Checklist: a new seam, in order

| Step | Adds | Judged by |
|---|---|---|
| 1. The seam document (section 2) | `<dir>/<name>.scxml`, `sce:kind="seam"`, and the enumerations, records and seams below it imports | `sce-codegen validate <seam>`; `sce-codegen check <seam>` |
| 2. Its interface (section 4) | the Rust unit and, for a C11 body, the header, through `sce-codegen-build`, `sce_add_forge(... LANGUAGE c11 ...)` or `sce-codegen generate <seam> --language rust|c --output-dir <dir>` | the build of the crate or target that includes it |
| 3. The body (section 5) | a Rust type implementing `<Seam><W>` with `<Seam>Abstraction` under `cfg(kani)`, or C11 files completing `struct <seam>` and defining its operations, `<seam>_abstract` and `<seam>_invariant` | step 5 |
| 4. The world adapter | the deployment's implementation of `<Seam>World` (or the C11 world calls) over its stack, below the seam | outside the proof (D7) |
| 5. Its declaration (section 6.1) | an entry in the seams manifest with its mutants, and the statecharts that call it in `statecharts` | `sce-codegen formal seams --manifest <file> --list`, then `sce-codegen formal seams --manifest <file>`, with the tools of section 6.2 installed |
| 6. Its callers (section 3) | `<sce:import kind="seam">`, `<invoke type="sce:seam">` and `<sce:action name="<alias>.<op>">` in `sce-static` statecharts, and the host's `<Machine>Seams` answering a `<Seam>Caller` | `sce-codegen check` of the statechart; the generated machine's build; the unjudged premises the judge lists |
| 7. The model (section 7) | `sce-codegen model <chart> --module <M>` with `--flat` and `--assumptions`, its configurations with `SeamsKeepContracts`, and its entry in the models manifest | `sce-codegen formal models --manifest <file> --only <M>` |
| 8. The simulation test (section 8) | a Rust host test that runs the machines over the seam's simulated world from a seed, and replays a schedule | the test itself |

In this repository the seam document, the manifest's entry and its mutants, being checks, come in a commit of their own
with a `- Spec:` bullet, the regenerated units after it, and the gate `formal-seams` is read on hosted CI after landing
(section 6.5).
