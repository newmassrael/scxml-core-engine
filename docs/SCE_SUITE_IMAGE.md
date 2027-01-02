# Suite image

x-sce-schema-status: pre-release

The suite image is the binary surface a test suite's documents are read into
(docs/adr/0242, D3). It is registered in SCE_WIRE_CONTRACTS.md, and its status
follows that registry. The producer and the only reader of this version is
`sce-build/src/suite_image.rs`.

## Layout

Every integer is little-endian. A **str** is a `u32` number of the string table,
counted from 0. A **list** is a `u32` count followed by that many entries. An
**optional** is a byte 0, or a byte 1 followed by the value. A **bool** is a byte
0 or 1.

| Part | Content |
|---|---|
| magic | 8 bytes, `SCE-IMG` and a zero byte |
| version | `u16`, 1 |
| flags | `u16`, 0 |
| sections | `u32` count, then for each a `u32` kind, a `u32` offset from the start of the image and a `u32` length |

The sections stand in ascending order of their kind, each starting where the one
before ends, and no byte follows the last. A reader refuses a version, a flag, a
section or an order it does not know, and a number that names what is not there.

| Kind | Section |
|---|---|
| 1 | string table: a list of strings, each a `u32` length in bytes and that much UTF-8; each distinct string once, in the order it is first used |
| 2 | provenance: str the digest of the generator's source closure, str the digest of the suite's document closure |
| 3 | types: a list of type descriptors |
| 4 | components: a list of components |
| 5 | configurations: a list of configurations |
| 6 | test cases: a list of test cases |
| 7 | suite: an optional suite |
| 8 | templates: a list of templates |

### A type descriptor

A `u8` tag and its fields. A descriptor names another by its number in the list,
which is below its own, so no walk of a type loops. Each distinct descriptor
stands once. An integer type is a `u8` width (8, 16, 32 or 64) and a bool signed.

| Tag | Type | Fields |
|---|---|---|
| 0 | bool | none |
| 1 | integer | an integer type |
| 2 | float | `u8` width, 32 or 64 |
| 3 | text | `u32` most bytes of UTF-8 |
| 4 | byte string | `u32` most bytes |
| 5 | enum | str name, integer type, bool strict, list of (str variant, `i128` number) |
| 6 | record | str name, list of (str field, `u32` type) |
| 7 | union | str name, str tag key, `u32` tag enum, list of (str variant, `i128` number, optional `u32` record) |
| 8 | optional | `u32` element |
| 9 | list | `u32` element, `u32` most elements |

A type of any other form is refused by name where the suite is read.

A **value** is a `u8` tag and its content: 0 bool, 1 `i128` integer, 2 str text, 3
a `u32` length and that many bytes, 4 str the name of an enum's variant.

### A component

| Field | Form |
|---|---|
| name | str, its machine's name |
| events | list of str, in ascending order of the names; an event's id is its position plus 1, and 0 is the null event |
| states | list of: str name, `u16` parent, `u16` last descendant, `u16` kind (top two bits) over the initial transition |
| histories | list of: str name, `u16` parent (top bit: deep), `u16` default transition |
| transitions | list of: `u16` source (top bit: internal, next: has content), `u16` targets |
| pool | list of `u16`: each list of targets, its count first |
| initial | `u16`, the document's initial transition |
| bounds | five `u32`: configuration, enabled, history defaults, depth, entry walk |
| ceiling | `u32`, the microsteps a macrostep is cut at (docs/adr/0242, D6) |
| invocations | list of: `u16` state, str PTC id; in document order (P9) |
| first written | list of `u16`: for each state, and one past the last, its first written transition |
| triggers | list of `u16`: for each transition, the position of its events in the next list, or 0x3FFF |
| trigger events | list of `u16`: each distinct list once, its count first, the events ascending |
| program | the behaviour of the component (below) |

The rows are those of `sce/engine/tables.h` (docs/adr/0224, section 1), bit for
bit: an absent id is 0x3FFF, a target is a state, a history (top bit), a position
of the pool (next bit) or 0x7FFF for none. The rows come from
`DocumentTables::of` on the component as the lowering of the test profile leaves
it (docs/SCE_TEST_PROFILE.md section 12.3), the same function every backend's
machine is printed from.

### A configuration

str name; `u32` the MTC's component type; list of (str PTC id, `u32` component
type); list of component types, each a `u32` component of section 4, list of str
ports, list of (str port, `u32` capacity) and list of str timers; list of
connections, each two endpoints (str component, str port); list of mappings, each
an endpoint and a str system port; list of str module parameters; list of system
ports, each str id, list of input messages and list of output messages (str name
in the test log, str event name, `u32` record type), optional `u32` bound of the octets message
type in and out, and list of map parameters (str name, `u32` type, `u8` 0 with a
str module parameter or 1 with a value).

### Codec programs

A codec message type's program (docs/adr/0242, D3) is bytes of its own, little-endian, its texts and byte strings a
`u32` length and the bytes. Its first byte is the encoding: 1 is CBOR. The image does not hold programs yet, and no
content-line or positional program is written.

A CBOR program is a list of entries in the order of the record view's fields (`u8` key, `u8` required, shape) and
then the list of their places in ascending key order. A shape is a `u8` tag and its body: 0 an integer (`u32` bits,
`u8` signed); 1 a float (`u32` bits); 2 a decimal (`u8` precision, `u8` scale); 3 a truth value; 4 a text (`u32` most
bytes); 5 a byte string (`u32` most bytes, `u8` exact); 6 an enum (`u8` closed; the variants are the descriptor's); 7 a
record (list of fields, each its id, `u8` optional, `u8` with or without the default bytes a map that lacks the key
reads, and shape; then their places in key order); 8 a union (list of cases, each its variant's name and `u8` with or
without the record's shape); 9 a list (`u32` most, `u32` fewest, shape); 10 an element that may be absent (shape).

### A test case

str name, optional str description, `u32` configuration of section 5.

### A suite

str name; optional str version; list of module parameters (str id, `u32` type,
optional value, optional str description, bool secret); list of features (str
name, list of str required); list of executions, each `u32` test case of section
6, optional `i64` guard in microseconds, optional `u32` most rounds of one
instant, and optional selection. A selection is a `u8` 0 and a `u32` feature, 1
and a list of selections that all hold, or 2 and a list of which one holds
(ADR 0057), 64 deep at most.

### A program

What the component's statements and conditions mean, as trees of one closed set.
Each node is a `u8` tag and its operands; a **block** is a list of the steps of
executable content, and a **statement list** a list of statements.

| Field | Form |
|---|---|
| variables | list of (str id, `u8` 0 and an instruction: the value it starts at; or `u8` 1 and `u32` type: the module parameter of the variable's name, read as a value of that type) |
| states | one per state row, in order: list of blocks run on entry, list of blocks run on exit |
| transitions | one per transition row, in order: optional instruction (the `cond`), optional list of instructions (the values a receive branch matches its template with), optional branch, statement list run as the branch is taken, block |

A **branch** is a `u8` 0 receive (str port, optional template: str alias, str
unit, str event, list of str argument variables, optional `u32` octets bound), 1
timeout (str timer) or 2 done (str PTC id).

A **class** is a `u8` kind and a `u8` width: 0 bool, 1 unsigned and 2 signed
integer (8, 16, 32 or 64), 3 float (32 or 64), 4 text, 5 byte string, 6 a value
compared and moved whole (an enum, a record, a list, an optional value). Width 0
for a kind that has none.

An optional value is the value itself where present and null where absent.

| Tag | Instruction | Operands |
|---|---|---|
| 0 | bool | bool |
| 1 | integer | class, `i128` |
| 2 | real | class, str the decimal text |
| 3 | text | str |
| 4 | bytes | `u32` length and that many bytes |
| 5 | null | none |
| 6 | name | str: a name bound in the program |
| 7 | field | str: a variable of the component |
| 8 | payload | none: `_event.data` |
| 9 | member | instruction, str |
| 10 | index | instruction, instruction |
| 11 | UTF-8 of a text | instruction |
| 12 | prefix operator | `u8` operator (0 negate, 1 plus, 2 not, 3 bit not), class, instruction |
| 13 | binary operator | `u8` operator (below), class of the operands, class of the result, two instructions |
| 14 | join of texts | two instructions; an integer is written in decimal |
| 15 | choose | condition, consequent, alternate: only the chosen one is evaluated |
| 16 | otherwise | value, fallback, evaluated only where the value is absent |
| 17 | total operation | `u8` operation (below), class, list of instructions (docs/adr/0063) |
| 18 | checked operation | `u8` operation (below), class, list of instructions; it fails instead of answering |
| 19 | length | instruction: the elements of a list, the UTF-8 bytes of a text |
| 20 | round | instruction: half away from zero |
| 21 | floor | instruction |
| 22 | call | instruction (the callee), list of instructions |
| 23 | empty list | none |
| 24 | record | list of (str member, instruction) |
| 25 | bounded | `u32` most bytes, instruction: fails where it is longer |
| 26 | guarded condition | instruction, statement list run where it fails, the condition then false |

Binary operators, by number: add, subtract, multiply, divide, remainder, equal,
not equal, less, greater, less or equal, greater or equal, and, or, bit and, bit
or, bit xor, shift left, shift right, shift right unsigned. Checked operations:
add, subtract, multiply, divide, remainder, negate, narrow, index, shift left,
shift right, shift right unsigned. Total operations are numbered as
`sce-build/src/forge/ring_ops.rs` lists its vocabulary.

| Tag | Statement | Operands |
|---|---|---|
| 0 | assign | instruction (the place), instruction |
| 1 | append | `u32` capacity, place, value, statement list run where it is full |
| 2 | clear | place |
| 3 | log | str label, optional instruction |
| 4 | set verdict | `u8` verdict (0 pass, 1 inconclusive, 2 fail, 3 none), optional instruction (the reason) |
| 5 | start timer | str timer, `u8` 0 its default, 1 `i128` microseconds, or 2 two instructions, the seconds as a quotient |
| 6 | stop timer | str timer |
| 7 | dynamic error | str why |
| 8 | raise execution error | str reason, str message |
| 9 | receiving | statement list, statement list run where an expression of the first fails, the block then ending |
| 10 | condition failed | `u32` number of the `<if>` |
| 11 | bind the taken message | none |

A step of a block is a `u8` 0 and a statement, 1 an `<if>` (list of (condition,
block), block of the `<else>`), 2 a `<send>` (str port, str template unit, str
event, list of instructions, the template's arguments) or 3 a `<foreach>` (str
item, optional str index, instruction: the list as it is when the loop begins,
block). The loop's variables are read as `name`.

A branch that reads parts of its message reads them as `member` and `index` of
`payload`; one that reads the message whole carries `bind the taken message`.

A reader follows instructions, statements and blocks 256 deep at most.

| Tag | Instruction (template only, beside those above) | Operands |
|---|---|---|
| 27 | subject | none: the value a matcher is asked about |
| 28 | parameter | str: a formal parameter of the template |
| 29 | list | list of instructions: its elements |
| 30 | union value | str variant, optional instruction: its record |
| 31 | apply | str template unit, list of instructions: its value, or, where the first is what is matched, whether it matches |
| 32 | replaced | `u32` index, `u32` length and that many octets, instruction: the byte string replaced |

### A template

The section of the templates (kind 8) is a list of: str name (its unit's), `u32`
type, list of (str parameter, `u32` type), matcher, optional instruction (the
value a specific template sends). A matcher reads the matched value through
`subject`; a field or a union's case record is `member` of it, an element
`index`, and an optional value is the value itself where present.

| Tag | Matcher | Operands |
|---|---|---|
| 0 | always matches | none |
| 1 | compare | comparison (0 equal, 1 at least, 2 at most), instruction (the position), instruction |
| 2 | count | comparison, `u32`, bool (characters of a text, else octets or elements), instruction |
| 3 | another template | str unit, instruction (the position), list of instructions (the parameters) |
| 4 | absent | instruction |
| 5 | present | instruction, matcher |
| 6 | absent or | instruction, matcher |
| 7 | case of a union | instruction, str variant, optional matcher (of the case's record) |
| 8 | all | list of matchers |
| 9 | any | list of matchers |
| 10 | not | matcher |

## What it does not hold yet

The codec programs and imported algorithm bodies are added by later revisions of
docs/adr/0242. A component that needs an instruction this version has none for
is refused by name. `sce_build::compile_suite_image` reads a suite's closure; no
command writes an image and nothing runs one.

## Determinism

The same documents and the same provenance give the same bytes.
