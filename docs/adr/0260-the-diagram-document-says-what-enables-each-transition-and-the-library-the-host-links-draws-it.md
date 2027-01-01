# ADR 0260 -- The diagram document says what enables each transition, and the library the host links draws it

- Status: Proposed
- Date: 2027-01-02
- Scope (when landed): `schemas/sce-diagram.v1.schema.json` and its producer (`sce-build/crates/diagram`), the page
  rendering of a test component's branch (`sce-build/src/forge/pseudo.rs`), and the library of ADR 0242.
- Amends, as the steps below land: ADR 0242 (D1).
- Related: ADR 0242, ADR 0245, ADR 0258.
- Requested by: a downstream consumer that draws the figures itself and must show on each arrow the `sce:receive`,
  `sce:timeout` or template branch that takes it.

## Context

What the tree holds:

- A figure's arrows carry the **number of a row** of the table under the figure, and a brief arrow says where its
  transitions are described (`sce-build/crates/diagram/src/diagram/route.rs`, `labels`). No arrow of any statechart
  writes an event name, which is what keeps figures fitted to a page at the minimum type size.
- The row is the transition as the statechart page writes it (`TransitionRef::page_lines`). For a test component the
  page writes `-> <target>` and, on a line under it, `branch receive <port> template <name> args ...` or
  `branch timeout <timer>` (`render_test_branch` in `sce-build/src/forge/pseudo.rs`). It does not write
  `sce:value-redirect`, which the branch stores (`TestBranch::value_redirect`), so a figure and a page leave out a
  statement of the document. (Read in the source, not run.)
- `sce-codegen diagram --format json` writes the figures as `sce-diagram.v1`, whose arrows hold label strings and keys
  and whose rows hold lines of text. A host that wants the trigger has to parse the page's text.
- The library of ADR 0242 is decided and not built; the only C ABI today lowers ECMAScript expressions
  (`sce-build/crates/facade/ffi.rs`).

## Decision

### D1. The diagram document states every transition's trigger once, as data

`sce-diagram.v1` gains a top level member `transitions`, one entry for each transition of the document, drawn, in a
box's lines or only briefly:

```json
{"key":{"state_id":"requesting","transition_index":0},
 "trigger":{"kind":"receive","port":"sut","template":"EveryMatcher","args":["elapsed_limit"]},
 "guard":"elapsed < 5"}
```

- `trigger.kind` is `event` (with its descriptors as written), `eventless`, `receive` (port, and template and args where
  the branch has them; none is receive any), `timeout` (timer) or `default` (a history's). `guard` is the `cond` or
  native guard as written, left out where there is none. A done branch is an `event`, `done.invoke.<id>`.
- The producer derives it from the transition by one exhaustive match, the one the page uses.
- The arrows and rows keep naming transitions by key, so a host labels an arrow, brief or not, by looking up the keys
  it already has. Rows and arrows hold no second copy.

### D2. The printed figure keeps row numbers

The request is read as "the branch can be read off the arrow". It is by its number and row today, and a host that
draws its own figure now has it structured. Printing the words on the arrow is **refused**: it would re-lay every
statechart figure of every consumer, and the fit guarantee would then depend on event and template name lengths, for
a consumer that draws the figure itself. A figure style with trigger labels, if a person needs it on paper, is a
later record with its own fit rule, for every statechart alike and not for test components.

### D3. The page writes the value redirect

The branch line gains `redirect` with its text, last on the line as free text is, so the table row and the page say
everything the branch does. The pseudocode reader (`sce-build/src/forge/unpseudo.rs`) names no construct of a test
component, so the round trip of the page is not affected; what it does with such a page is for the landing to check.
A figure set of a component that redirects changes; the migration record says so.

### D4. The library emits `sce-diagram.v1`

The library of ADR 0242 gains a third entry point beside reading a suite and checking a document: given a document,
the host's reader function and a root, and the page options of the command line, it answers either the refusals as
diagnostic records or the bytes of `diagram.json`, the same bytes `sce-codegen diagram --format json` writes for the same
closure and options. One function serves both, and the host reads files by the same seam the suite read does, so the
drawing is of the content the run was made from, which its `source_hash` shows (ADR 0258 D3).

Why: a host with no compiler and no program of SCE's that loads a suite and watches it (ADR 0258) needs the diagrams
of the very documents it loaded, and the governed surface already exists. It is an optional feature of the library's
crate (`diagram`), which links `sce-gen-diagram`; the header declares the function in every build and a build without
the feature refuses it by name, as a build without `xsd` refuses a read.

Not chosen. **SVG from the library**: a host draws; the command line writes SVG. **A diagram from the run image**: the
image holds behaviour and no layout, and a figure is of documents. **Adding it to the ECMAScript lowering's ABI**: that
library is linked into the engine, which has no use for layout.

## Refused

- A diagram of a document the parser refuses, or of a forge kind that is set as a table, by the CLI's own refusals.
- A second spelling of keys or triggers for the library.

## Landing order

1. `transitions` in the document and its schema; a test that every key named anywhere in a figure has one entry.
2. The redirect on the page, with the reader, and the figure change.
3. The library entry point, after ADR 0242 order step that builds the library, held by a test that its bytes equal the
   command line's over every statechart and test component of the fixtures.
