# Suite image

x-sce-schema-status: pre-release

The suite image is the binary surface a test suite's documents are read into
(docs/adr/0242, D3). It is registered in SCE_WIRE_CONTRACTS.md, and its status
follows that registry. The producer and the only reader of this version is
`sce-build/src/suite_image.rs`.

## Layout

Every integer is little-endian. A **str** is a `u32` number of the string table,
counted from 0. A **list** is a `u32` count followed by that many entries.

| Part | Content |
|---|---|
| magic | 8 bytes, `SCE-IMG` and a zero byte |
| version | `u16`, 1 |
| flags | `u16`, 0 |
| sections | `u32` count, then for each a `u32` kind, a `u32` offset from the start of the image and a `u32` length |

The sections stand in ascending order of their kind, each starting where the one
before ends, and no byte follows the last. A reader refuses a version, a flag, a
section or an order it does not know.

| Kind | Section |
|---|---|
| 1 | string table: a list of strings, each a `u32` length in bytes and that much UTF-8; each distinct string once, in the order it is first used |
| 2 | provenance: str the digest of the generator's source closure, str the digest of the suite's document closure |
| 3 | components: a list of components |

### A component

| Field | Form |
|---|---|
| name | str |
| events | list of str, in ascending order of the names; an event's id is its position plus 1, and 0 is the null event |
| states | list of: str name, `u16` parent, `u16` last descendant, `u16` kind (top two bits) over the initial transition |
| histories | list of: str name, `u16` parent (top bit: deep), `u16` default transition |
| transitions | list of: `u16` source (top bit: internal, next: has content), `u16` targets |
| pool | list of `u16`: each list of targets, its count first |
| initial | `u16`, the document's initial transition |
| bounds | five `u32`: configuration, enabled, history defaults, depth, entry walk |
| first written | list of `u16`: for each state, and one past the last, its first written transition |
| triggers | list of `u16`: for each transition, the position of its events in the next list, or 0x3FFF |
| trigger events | list of `u16`: each distinct list once, its count first, the events ascending |

The rows are those of `sce/engine/tables.h` (docs/adr/0224, section 1), bit for
bit: an absent id is 0x3FFF, a target is a state, a history (top bit), a position
of the pool (next bit) or 0x7FFF for none. The rows come from
`DocumentTables::of` on the component as the lowering of the test profile leaves
it (docs/SCE_TEST_PROFILE.md section 12.3), the same function every backend's
machine is printed from.

## What it does not hold yet

The behaviour program, the matcher trees, the type descriptors, the codec
programs and the tables of configurations, test cases and the suite are added by
later revisions of docs/adr/0242. No build emits an image of a suite before it
can emit all of it.

## Determinism

The same components and the same provenance give the same bytes.
