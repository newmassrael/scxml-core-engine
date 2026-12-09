# SCE Error Contract

Machine-readable error format produced by `sce-codegen --error-format=json`.
Consumed by upstream automation — LangGraph triage nodes, IDE language
servers, CI repair bots, and any other consumer that needs to branch on
SCE's rejection signals without parsing human text.

This document is the **wire contract**. It must move only in the directions
defined in [§8 Evolution Policy](#8-evolution-policy). The on-disk
enforcement is `forge::diagnostic::tests::diagnostic_goldens_are_byte_stable`
— a byte-level golden check that fires on any accidental drift.

## 0. Counterpart documents

- **Positive-form acceptance spec**: `docs/SCE_ACCEPTED_SUBSET.md`
  enumerates the SCXML subset SCE accepts and partitions every
  `DiagnosticCode` into author-preventable (acceptance boundary) vs
  I/O / infrastructure (diagnostic-only). Adding a new `DiagnosticCode`
  variant without listing it there fails the
  `acceptance_doc_covers_every_code` test. Read it together with this
  contract when deciding whether a new rejection signal is earned.

## 1. Streams

| Stream | Content |
|---|---|
| **stdout** | On success: a single JSON manifest line per run (see [§10](#10-stdout-manifest)). On failure: empty. Never carries diagnostics. |
| **stderr** | Exactly one NDJSON diagnostic per line when `--error-format=json`. In `human` mode, free-form text. |

Consumers **must** split the two streams by fd. A parser that reads
stdout looking for errors is reading the wrong stream.

**A diagnostic does not imply failure.** Most do — the record is emitted
and the process exits non-zero — but some verdicts are reached at
generation time and are obliged to let the run finish: W3C SCXML §5.9.1
requires an unevaluable `cond` to raise `error.execution` at runtime
rather than be refused at build time, so the document must still
generate. Such a run emits its records on stderr **and** its manifest on
stdout, and exits `0`. No severity field carries this: [§10.2](#102-stream-discipline)
already makes the exit code the thing that says whether stdout is valid,
so `records + exit 0 + manifest` and `records + non-zero exit + empty
stdout` are already distinguishable. A consumer that treats any record
as fatal will refuse documents the W3C conformance suite requires.
`sce-codegen --lint` is the opt-in that promotes the reportable ones to
fatal, for authors who have no conformance excuse for carrying them.

## 2. Record shape

```json
{
  "v": 1,
  "id": "fnv1a:dd04a37de468ffb4",
  "generator": "6c1e0b7a9f2d4c58e3a1b0d9c7f6e5a4b3c2d1e0f9a8b7c6d5e4f3a2b1c0d9e8",
  "code": "validation/invalid-attribute",
  "stage": "validation",
  "message": "sce:field: unknown sce:type value 'blob' (expected: u8, u16, u32)",
  "location": {"file": "checkout.scxml", "line": 42, "col": 3},
  "actual": "blob",
  "fix": {"kind": "replace_one_of", "candidates": ["u8", "u16", "u32"]}
}
```

All fields except `v`, `id`, `generator`, `code`, `stage`, and `message`
are optional. Omitted fields are absent from the JSON entirely (not
`null`). Consumers **must** ignore unknown fields for forward
compatibility.

### 2.1 Field semantics

| Field | Type | Guarantee |
|---|---|---|
| `v` | integer | Schema version. Currently `1`. First key in every record. |
| `id` | `fnv1a:<16hex>` | Content hash over `(code, stage, location.file, key_fragments)`. Same semantic error → same id, **independent of message rewording**. Use for dedup, caching, "seen this before" checks. Shared across producers — see [§2.1.1](#211-key-fragments-and-the-id-namespace). |
| `generator` | 64 lowercase hex digits, or `unavailable` | Digest of the sources the producer that emitted the record was built from — for `sce-codegen`, the same value [§10](#10-stdout-manifest)'s manifest carries as `generator` and `--version` reports in parentheses; for the C++ runtime, the digest its build takes of the files under `sce/`. Two builds of the same sources stamp the same value whatever commit they were made at, and an edit to any of them moves it; the stamp is never the commit. Present on **every** record, because a rejected run writes no manifest (stdout is empty, [§1](#1-streams)): on the failure path this record is the only thing the consumer receives. [§8.1](#81-stability) tells consumers to pin a specific commit rather than rely on `v1` while the schema is `pre-release`, and that is unfollowable if the payload does not name the generator it came from. `unavailable` when the build could not read its sources (vendored crate, release tarball). |
| `code` | slash-path string | Closed enum. See [§5 Code Catalog](#5-code-catalog). Consumers dispatch on `code`, never on `message`. |
| `stage` | lowercase / kebab-case string | Pipeline stage. Routes to the correct repair loop. See [§4 Stage Taxonomy](#4-stage-taxonomy). |
| `spec` | string | Specification anchor (e.g. `"W3C SCXML 3.13"`). Present when the rule is spec-derived. Enables LLM grounding. |
| `message` | English prose | Human-readable one-liner. **Not** machine-parsed. Not part of `id`. |
| `location` | object | Source location when known. See [§2.2](#22-location-object). |
| `expanded_from` | object | The `<sce:use>` whose parameters synthesised `actual`. Present only when a preprocessor assembled the rejected value. See [§2.3](#23-expanded-values). |
| `related` | array of objects | The other sites a relation-shaped rejection involves, each with a `role`, a `location` and optionally the `actual` token at that site. Absent when the rejection is a fault at one site. See [§2.4](#24-related-sites). |
| `expected` | array of strings | Non-repair expectation metadata (parser expectations like `"identifier"`, cardinality constraints like `"1"`). **Never** carries a candidate list for substitution — that role belongs to `fix`. The two fields are disjoint by contract (see [§3.2](#32-no-overlap-between-fix-and-expected)). |
| `actual` | string | The observed value that triggered rejection, **as the document spells it**: a token a consumer finds on `location.line` (see [§3.1.1](#311-locating-the-edit)). Absent when the rejected value is not in the document — a CLI argument, a value SCE computed, something missing. A *description* of the value (`reserved word 'return' used as a value`, `integer literal 300, which overflows uint8`) belongs to `message`; a computed limit belongs to `expected`. On a record with no `location` (the `cli` stage) the invocation is the document, and `actual` is the argument as given. |
| `fix` | object | Structured repair proposal. The sole channel for repair signals. See [§3 Fixes](#3-fixes). |
| `spec_provenance` | array of objects | NL→IR Mapping Roadmap Items 6+7+8 — spec-document anchors that justify the rejected node (`doc_id` + optional `rev`/`section`/`page`), in document order. SCE never infers this: the anchors are the `sce:provenance` the author wrote, carried verbatim. Which node's anchors, and what an absent field means, are fixed by [§2.1.2](#212-which-anchor-a-diagnostic-carries). |
| `question_kind` | string (enum) | NL→IR Mapping Roadmap Item 6 — coarse routing label so IDE / triage tooling can dispatch on the *kind* of question the diagnostic raises (`implicit_default` / `ambiguous_mapping` / `cross_doc_conflict` / `unit_unspecified` / `unknown_vocabulary` / `structural`). Extensible — consumers must treat unknown values as `structural`. Absent on purely structural rejections that map cleanly onto `code` alone. |

### 2.1.1 Key fragments and the id namespace

`id` is a **shared namespace, not a per-producer one**. Two producers
emit records for the same document — the Rust `sce-codegen` CLI and the
C++ runtime parser, which conforms to this same schema — and a consumer
reading both (the W3C harness generates with one and loads with the
other) must fold one logical error into one entry. That only holds if
both derive the id from the same inputs, so `key_fragments` carry a
rule:

> A key fragment must be a value **SCE itself determined** — a name
> from the document, a resolved path, a search trail, an enforced
> limit, an SCE-authored classification.

Text produced by a third-party parser is not such a value. It differs
between the two XML engines (roxmltree here, pugixml in the runtime
parser) and shifts when either is upgraded, so hashing it makes `id`
unreproducible for the same document — across producers, and across a
dependency bump within one producer. `xml/parse` therefore carries **no**
fragments (a document has one parse failure; `code|stage|file` names
it), and `xml/xinclude-malformed` / `xml/template-malformed` key on the
href or template name alone, with the engine's reason travelling in
`message`. The same rule empties `generate/template-load` and
`generate/template-render`, whose only payload is the template
renderer's own text — an audit of all 212 fragment-bearing arms found
those two, and every other `detail` in the set is a sentence SCE
writes itself.

`tests/parsing/CrossProducerDiagnosticId_test.cpp` is what enforces
this: it runs both producers over one fixture document and compares the
records. A leaf that hashes something the other producer cannot
reproduce reds it.

### 2.1.2 Which anchor a diagnostic carries

> A diagnostic carries the `spec_provenance` of the **innermost
> anchored node enclosing its source location**, whenever one exists.
> An empty `spec_provenance` means exactly one thing: **no enclosing
> node carried an anchor.**

*Enclosing*, not *exact node*, and that is the substantive half. The
case it is chosen for: the author anchors `<state id="s0">` at §3.4.2
and the complaint is about a `<transition>` inside it. Exact-match
answers nothing; the honest answer is *this transition lives inside a
state anchored at §3.4.2*, which is the paragraph a reviewer opens.
Anchors therefore read down the containment chain: annotating a region
annotates everything the region governs.

The second half is the one a consumer can build on: **an absent field
has one meaning, not two.** It never means "this stage does not carry
anchors" or "the raising code did not have the node in hand". A
consumer may read absence as *nothing enclosing this location is
anchored to a specification*, and act on it, without knowing which
stage produced the record or how SCE is structured internally.

⚠ **Which codes it holds for is a lookup, not an assumption.** An
absent field is only self-describing for a code that carries at all,
and until 2026-09-14 nothing let a consumer tell the difference: the
table separating *cannot carry* from *not yet wired* was a
compile-time constant in Rust source, so on the wire absence was
indistinguishable across three cases — no enclosing anchor (what this
clause promises), a code whose subject is argv or the filesystem and
can never carry, and a code nothing has wired yet.

```
sce-codegen provenance-roster   # <code> <carries|never|unknown|pending> <reason>
```

publishes that table, one line per code. **Read absence as this clause
says for any code the roster reports as `carries`**; for a code it
reports as `never`, the reason column says why the field could not
have been filled, and absence records that rather than an unanchored
document.

⚠ `unknown` and `pending` are both claims about SCE, not about the
code, and neither may be read as `never`. `unknown` means no scenario
has exercised the code, so nothing is known either way. `pending`
means the opposite of ignorance: a run has exercised it, the field
came back empty, and the cause is that its producer does not yet
thread a position the record could be anchored from — owed work, and
expected to become `carries`. Reading either as `never` is the
stronger sentence on evidence nobody has, which is why this column has
four values rather than two. The guarantee is stated with the lookup
that settles it rather than asserted flat, because a contract a reader
cannot check is one they will trust anyway.

⚠ The roster is also the honest measure of how much of this contract
is exercised, and the count is deliberately not written here. The
roster learns that a code carries by RUNNING it, so the exercised set
moves every time a scenario lands, and a number copied into prose goes
stale in silence. This paragraph did exactly that: it said an
unexercised code publishes `never`, which is the reading the clause
directly above forbids. Count the wire instead —

```
sce-codegen provenance-roster | cut -f2 | sort | uniq -c
```

— where `unknown` counts what nobody has looked at yet and `pending`
counts what SCE has looked at and owes. That tally is a statement
about how far this contract has been carried, never a property of the
codes it counts.

What computes the answer is `anchor_index::AnchorIndex`, built while
the document is parsed and carried on the model. It is keyed by
position rather than by IR node because this clause is: an anchored
region is a span of the author's document, and which spans SCE
happens to lower to IR nodes is the internal detail the paragraph
above promises a consumer never has to know. One consequence reaches
the wire and is worth stating — an anchor on an element SCE has no IR
node for, `<datamodel>` say, still encloses everything inside it.

Extents are the elements' real ones, taken while the XML tree is in
hand. The IR records where a node starts and nothing records where it
ends, so extents reconstructed from it would read a parent's closing
tags as belonging to its last child — the one node that has certainly
ended by then.

⚠ Positions are the parse's own: rows in the *expanded* document. A
stage that has already remapped to authored coordinates is in a
different space and must ask before remapping, not after. Every
document without `<xi:include>` or `<sce:use>` makes the two spaces
identical, which is why this is stated rather than left to be noticed
— the mistake is invisible in every test that does not expand.

The lookup is wired where a stage's rejections *leave* it, not at each
site that raises one. `analyzer::can_generate_static` — the gate both
pipelines share, and the only route to
`scxml_references::validate` — resolves every rejection it returns.
`lint_statechart` is the second such boundary, covering the three
design-time lints; `unhandled_declaration_findings` resolves as well,
because it is a second door onto two of those rejections rather than a
step inside the first. `validate_no_std_compatibility` is the third,
covering the four `codegen/no-std-*` axes. One call covers every code
raised inside a boundary, including ones added later, which is the
property a list of call sites cannot have.

The third boundary is a different *kind* of stage from the first two
and is listed to say so: it rejects on a **target property**, not on
the document. The same SCXML compiles for every other backend and is
refused only for `-l rust --no-std`, because that runtime links no
allocator. So its rejections reach it only on documents every earlier
stage accepted, and a scenario that exercises it must survive the
whole pipeline rather than be caught partway.

`locate_codegen_error` is the last of them, and it covers the stage
that renders. Every backend's `generate_*` returns through that one
helper, so one call anchors all six and anchors a seventh added later.
What it can anchor is bounded by what the raise knew: the refusals
that inspect the MODEL run before any template is loaded and name the
element they are about (`GenerateError::unsupported_at`), while a
minijinja failure is raised after the DOM is gone and has no element
to name. That is why the position on that variant is an `Option` and
not a promise — and why it is ONE variant rather than two. Splitting
it would need a line between "the document is wrong" and "SCE does
not cover it", and that line does not survive its own first case: a
mesh-rpc `<invoke>` compiled for Rust is a legal document, a gap in
SCE's coverage, and a thing written at a row, all three at once.

⚠ **A boundary is not always available, and where it is not the
producer resolves.** `ecmascript_acceptance::refusals` is the fourth
resolution point and the first that is not a boundary: its records are
`RefusedExpression`, which never becomes a `Located` and reaches the
wire through its own `SingleDiagnostic` impl. There is therefore no
later point that still knows which document the record came from —
`SingleDiagnostic` assembles a diagnostic out of the record alone. So
the walk resolves as it builds each record, through
`SCXMLModel::enclosing_anchors`, which is `with_enclosing_anchor`'s
counterpart for a rejection that is not a `Located`. Both go through
one private predicate, so the coordinate-space precondition above is
tested in one place rather than copied into a second.

⚠ A boundary can only answer about a location the record carries, and
that is half the wiring rather than a detail of it. All seven lint
codes raised with a file and no row until Item 8 Atomic 3; the
resolver call at their boundary would have returned every one of them
unchanged while reading as wired, because a positional lookup has
nothing to answer from when the record names no position. So a stage
owes its rejections a coordinate before it owes them an anchor —
`SCXMLModel::locate` is the one place that decides which coordinate
space that is, and `with_enclosing_anchor` reads what it wrote.

⚠⚠ That trap recurred verbatim at the third boundary, which is the
reason it is written here as a rule and not as one atomic's anecdote:
all four `codegen/no-std-*` axes also raised with a file and no row.
Three read a position off a structure the model already held; the
fourth could not, because BasicHTTP `<send>` detection kept only the
boolean `needs_http_send` and discarded the site it had just seen. A
flag that answers *whether* without recording *where* cannot be
anchored later, and re-deriving the site at the gate would duplicate a
predicate two other modules own. The repair belongs where the flag is
set — `SCXMLModel::http_send_location`, written in the same statement,
the shape `script_engine_causes` already established beside
`needs_script_engine`.

⚠ A code counts as carrying when the **contract** holds at every site
that raises it, which is not the same as a mechanism being present at
every site. A site also satisfies it by raising on a document kind
that has no anchors at all: a **non-statechart Forge kind** (codec,
mesh binding, event schema, and the rest) has nowhere to write
`sce:provenance`, so its empty field is already the true answer.
Several wire codes are deliberately shared across both pipelines —
`validation/invalid-reference` is one — and the distinction is what
makes them reachable at all.

⚠⚠ **"Forge document" was the wrong name for that set, and this
sentence used to use it.** `ForgeDocument` is a `oneOf` over eighteen
kinds and `ForgeKind::Statechart` is one of them, so a statechart *is*
a Forge document in the parser's and the AST envelope's sense — and it
carries provenance on `State`, `Transition` and `Action`. Read the old
wording literally and the admissible case swallowed the statechart
pipeline, which is the one place the anchor must actually be resolved.
Measured 2026-09-11, when a guard written against the old wording
failed against the checked-in schema and the failure was the wording.
The set the case means is the seventeen non-statechart kinds, and
`a_forge_document_has_no_anchor_for_a_diagnostic_to_carry`
(`sce-build/src/forge/diagnostic.rs`) holds it: it walks each kind's own `$ref` closure, selects kinds by
their `kind` discriminant rather than by a list kept in the test, and
proves its own walk by first finding the provenance the statechart
branch does carry.

### The check that holds this clause

> For any document that produced an anchor index, every diagnostic
> whose location lies inside an anchored region reaches the wire with a
> non-empty `spec_provenance`.

`every_diagnostic_inside_an_anchored_region_carries_it`
(`sce-build/src/forge/diagnostic.rs`) asserts exactly that, and it is the **primary** guard for §2.1.2 — the
per-code roster below is a coverage report beside it, not the contract.
The difference matters. A roster answers "has this code been shown to
carry", which is a question about the codes someone thought to list,
fed by a hand-maintained list of pipeline stages; a stage added later
that raises on an anchored node and forgets to resolve breaks the
clause while every roster entry stays as true as it was. The invariant
takes no view on which code appeared or which stage produced it:
whatever came out, if it points inside a region the document anchored,
it carries that anchor. Removing any one resolver reds it, naming the
code and the row.

Parse failures sit outside it structurally rather than by exemption:
the index is built at the end of a successful parse, so a document that
does not parse produces no anchored region for the premise to be true
of. That is the same split RFC §4.1 states from the other side, and it
is why the four mid-parse sites thread by hand.

⚠ **The contract is stated in full; the producer side reaches it
incrementally.** The coverage report that tracks that is
`forge::diagnostic::anchor_carriage`, and as of Item 8 Atomic 8
it is keyed on **(code, pipeline)** rather than on the code alone.
That key is the substantive part. The contract's answer for a code
*depends* on which pipeline raised it, so one answer per code had to be
wrong for one of them — and it was wrong in the direction that
misleads, filing every code the non-statechart kinds raise as "not
demonstrated", which reads as work outstanding when the case above had
already settled it.

Each axis is answered by the thing that actually decides it:

- **Forge kinds** — one answer, every code, backed by the
  anchorless-kind proof. Not a shortcut past per-code work; there is
  no per-code work on that axis, because such a document holds no
  provenance for any record to carry.
- **Statechart** — per code, and earned by executing a document.
  Twenty-two codes carry today; the rest are registered with the
  reason.

⚠⚠ Keying by axis is also what lets the roster stop guessing
**membership** — which pipeline raises a given code. It never answers
that, and it no longer needs to: a code the statechart pipeline never
raises is vacuously fine on that axis and proven fine on the other. Three
source censuses tried to answer it on 2026-09-11 and disagreed with each
other, because the module that constructs an error variant is not the
pipeline that raises it.

That roster is compile-time exhaustive over `DiagnosticCode` — a code
that neither carries nor registers fails the build — and the
accompanying test demonstrates every carrying claim by executing it
rather than asserting it, and reds a registration that has gone stale.
The roster lives in a test rather than in prose here for one reason:
prose about coverage goes stale silently, and this is a repository
where a field declared in May stayed empty for four months while every
gate was green.

⚠ A registration is **a statement about evidence, not about work**,
and the axis key is what makes that reading available. It says only
that no scenario has yet raised the code on an anchored *statechart*
document. It does not claim the statechart pipeline raises the code at
all — for one that only the Forge kinds raise there is nothing to do
and never was, and the other axis already says so. The interesting
residue is the codes **both** pipelines raise —
`validation/invalid-reference` is one — because those cannot rest on
the anchorless-kind case alone: the contract asks that it hold at
*every* site, so their statechart sites have to resolve on their own
merits.

⚠⚠ **Those groups are described without counts on purpose, and this
is the finding rather than an omission.** The split has now been
derived three times — twice on 2026-09-11 during Atomic 3, once
independently during Atomic 4 — and no two derivations agreed:
211/92/30 against 200/94/30, with the unresolved remainder moving from
25 to 34. Each attempt classified a code by the *module* that
constructs its error variant, and each mis-assigned a different chunk,
because module is not pipeline. The first read `generator.rs` as a
Forge file; the third read `lib.rs` as a statechart file, when
`lib.rs` hosts the entry points of **both** pipelines and its 41
apparently-statechart codes are mostly `Link*` / `Mem*` / `Worker*`
cross-document validators.

So: a per-code pipeline census by source text is **not a sound basis**,
and no roster entry should be placed from one. What would be sound is
an answer derived from execution rather than from text — the shape the
roster already uses for its carrying claims, where a code earns its
classification by a document being run through the real pipeline. The
structural fact the Forge group rests on needs no census and should be
asserted once on its own terms: `forge::parser` builds no
`AnchorIndex` and `forge::model` holds no provenance field, so for a
Forge document the resolver's answer and the empty field coincide by
construction. Should Forge ever gain `sce:provenance`, that one
assertion is what should go red.

Those 211 are registered today under a reason that calls them
remaining work, which is the one thing a work list must not do about
its own members. Splitting that reason into its real classes — each
proved structurally, never by 211 hand-placed labels — is what the
next atomic owes. The 30 both-pipeline codes are why the split must be
*derived*: they are reachable from a statechart document, so they
cannot claim the Forge exemption, and the slash-path prefix does not
distinguish them (`validation/invalid-reference` and
`validation/invalid-attribute` are both in that set).

### 2.2 Location object

```json
{"file": "checkout.scxml", "line": 42, "col": 3}
```

`line` and `col` are optional; `file` is required when the object is present.

`col` is 1-based and counts characters. When the record carries `actual`,
`col` is the column at which `actual` begins on `line`: the value of an
attribute, not the attribute's name, when the value is what the record
reports. When it carries none, `col` is the column of the element the
record stands on. Every refusal placed at a node of a document, forge or
statechart, is placed by this rule (`forge::parser::located`), and
§3.1.1's guard holds a record's own `actual` to its `col` as well as its
`line` (docs/adr/0106, item #81).

A refusal of a deployment (`deploy.yaml`) stands at the key it names: the
key path each refusal is about (`DeployError::key_path`) is looked up in a
marked reading of the deployment's text, and the record is placed at the
deepest key of that path the author wrote, or where its `actual` is written
on that key or a parent of it. A refusal that is about no key (the file
could not be read, a count over the whole deployment ran past a ceiling)
names the file alone; a YAML syntax refusal carries serde's row in its
message.

`file` names the document **as the caller named it** — the path passed
to `check` / `generate`, not its basename. A consumer opens it to apply
a fix, and `file` is one of the id's hash inputs, so a producer that
shortens it cannot share a dedup key with one that does not. Artifacts
are the other way round: an SCE-MAP marker or a provenance record lands
in generated source, so it carries the basename rather than baking one
machine's checkout into the tree. Same document, two spellings, chosen
by who reads them.

A statechart written in-line, in an `<invoke>`'s `<content>`, is no file
of its own, and a record about it is placed where its author wrote it:
`file` is the document that holds its text, `line` and `col` the row of
what the record names there, and a record about the whole child (it
holds no state, a backend cannot render it) stands on the child's root
element. A record that cannot be placed names the document and the
child inside it, `<document>#<invoke path>` (the ids of the `<invoke>`s
that lead to the child, outermost first, joined by `/`), the provenance
spelling of the child with the document spelled as the caller named it.
Never the `<parent>__sce_synth_invoke__<id>.scxml` a run writes into its
output, which is a copy for a later build step and not where the child
is edited. A standard statechart (`sce:std/...`) is a document of the
library and is named by its library name.

Mesh errors currently omit `location` — their coordinates are the
machine / binding / target names carried by the error fields themselves.

### 2.3 Expanded values

`<xi:include>` and `<sce:use>` run before parsing, so a rejection can
name a value the pipeline assembled rather than one an author typed.
`location` still points at real source — but at the *template* row,
which carries the parameterised shape:

```
counter.scxml:12   <transition event="tick" target="tick_{$n}"/>
main.scxml:19        <sce:use template="counter.scxml" n="1"/>
```

Rejecting the expansion `tick_1` gives `actual: "tick_1"`,
`location: counter.scxml:12`, and `expanded_from: main.scxml:19`. All
three are true and none is redundant: `actual` is what failed to
resolve, `location` is where that value takes its shape, and
`expanded_from` is what chose the parameters — the only coordinate that
distinguishes this expansion from its siblings.

Two consequences for consumers:

- **`actual` need not occur in `location`'s row when `expanded_from`
  is present.** That row holds `tick_{$n}`. Outside this case it does
  occur there, and [§3.1.1](#311-locating-the-edit) is what enforces
  it.
- **No substitution `fix` accompanies such a record.** Rewriting the
  template row would change every expansion of the template, so no
  local edit repairs the failure — the case [§3](#3-fixes) already
  spells as "`fix` absent". The repair is the author's judgment
  between fixing the template, the call site's parameters, or the
  document the expansion refers into, and the three coordinates are
  what let a consumer state that choice.

### 2.4 Related sites

Some rejections are a relation between two places rather than a fault
at one: a call whose argument types contradict an earlier call of the
same name, a field that must precede another, a cycle through several
documents. One `location` can name only one of them, and folding the
others into `actual` as prose (`here disagree with (uint32) on another
transition`) hands the consumer a sentence where it needed a
coordinate.

`location` and `actual` keep naming the one site the consumer edits —
the later call, the field out of order. Every other place the relation
involves is an entry of `related`:

```json
"related": [
  {"role": "conflicting-use", "location": {"file": "door.scxml", "line": 12, "col": 9}, "actual": "notify"}
]
```

- `role` says what the site is to the record. It is a closed set, so a
  consumer dispatches on it as it does on `code`; a new role is an
  additive change ([§8](#8-evolution-policy)).
- `location` has the shape of the record's own.
- `actual`, when present, is the token at that site the relation is
  about, held to the rule the record's `actual` is
  ([§3.1.1](#311-locating-the-edit)).

| `role` | The site is |
|---|---|
| `conflicting-use` | another use of the same name whose shape the record's contradicts — the use that fixed the shape first |
| `also-refused` | another site the same rule refuses, reported with this record rather than as one of its own because one repair covers them all |
| `must-follow` | a site that must come after the record's own in the document and does not — the field a flags carrier has to be declared before |
| `reached-from` | a site in another document that names the record's document — an `<sce:import>`, the `src` of an `<invoke>`, or an entry of a hybrid `<invoke>`'s `sce:candidates` — through which `sce-codegen generate --with-imports`, or `orchestrate --with-imports` and `check --with-imports` over a document set, reached it, or through which the parse of a statechart read a child it starts. One entry per step, the document named on the command line first, so the entries read as the chain of documents that brought the refused one into the run. A document named on the command line carries none, and its records are the ones `generate` gives it alone. A child that a statechart's parse reads and refuses refuses the statechart with the child's own record — its code, its message, its row in the child's file — whose entries name the `src` or the `sce:candidates` entry the parse read it through, `actual` being that reference as written; it is never reported as a child that needs a script engine |
| `referent` | the element the record's site names — a transition's target state — when the relation between the two is what is refused: `validation/feature-gate-escapes` places the record on the element that names and this site on the state some configuration removes while the element stays (ADR 0057 §5) |
| `destination` | the element the record's element is read under, when it was written under another: `validation/misplaced-element` places the record on the misplaced element and this site on the element its `move_element` fix moves it under, `actual` being that element's tag as written |

`related` is not part of `id`: which other sites a relation reaches is
a fact about the document around the error, not about the error.

## 3. Fixes

`fix` is the **sole channel** for repair signals. Whenever the producer
can name a change that would satisfy the rejected constraint — single
value, closed candidate list, attribute to add — the payload lives on
this field, never on `expected`. Consumers drive repair by dispatching on
`fix.kind` and reading the variant's payload.

`fix` is absent only when no structured repair can be named — e.g. an
`Io` failure, a template-render crash, or a cardinality violation that
requires a redesign rather than a local edit. Absence means "no
structured repair on the wire"; it does **not** mean "look elsewhere".
There is no fallback from `fix` to `expected`.

### 3.1 Fix variants

| `kind` | Payload | Semantics |
|---|---|---|
| `add_attribute` | `element`, `attr` | Add the named attribute to the named element. For deploy.yaml errors, `element` is a dotted path (`machines.x.bindings.y`). Deterministic. |
| `rename_duplicate` | `what`, `id` | The id `id` of kind `what` appears more than once; rename one occurrence. Under `validation/folded-code-identifier` the id is one name with another of its kind in snake_case, camelCase or PascalCase, or is no name in one of them; rename it wherever the document names it. Deterministic. |
| `remove_fields` | `location`, `fields[]` | At the config path `location`, remove every key in `fields`. Deterministic. |
| `replace_with` | `to` | Replace the value carried in the record's `actual` field with `to`. Emitted when exactly one legal replacement exists — e.g. `==` → `===` under strict equality, or a `<sce:import kind>` declaration corrected to the imported file's real kind. Deterministic. |
| `replace_one_of` | `candidates[]` | Replace `actual` with one of `candidates`. Emitted when the producer knows the closed set of legal values (attribute-value enums, cross-reference resolution, supported language list) but cannot pick a single answer — the consumer or human chooses from the list. |
| `add_one_of` | `element`, `attrs[]` | Add one of the listed `attrs` to `element`. Used for "require either X or Y" constraints (e.g. `<send>` needs `event` or `eventexpr`). Choice-based. |
| `rewrite_codec_format` | `format`, `entries[]` (each `id`, `type`) | Rewrite the CBOR or content-line codec document into codec format `format` (ADR 0055 section 8): declare `sce:codec-format="<format>"` on the root, set the `sce:type` of the entry named `id` to `type` for each of `entries`, and remove every `sce:required`. Emitted by `validation/codec-format-superseded` only, where the rewrite is the one format 1 says of each entry: several edits, none of them a choice. `sce-codegen codec-format <document>` prints the document so rewritten. Deterministic. |
| `move_bound_into_type` | `element`, `attrs[]`, `type` | Move a bound written as an attribute into the type of the declaration `element` names (ADR 0086 section 1.3): remove every attribute of `attrs` (the bound, then the `sce:limit` that names it) and write `type` as the declaration's type, its outermost bound in the bracket (`[N]`, or `[name=N]` where a `sce:limit` named it). Emitted by `validation/bound-attribute-superseded` only, a record that does not stop the run ([§1](#1-streams)): the attribute means exactly what the bracket means, so the edit is no choice. `sce-codegen bound-spelling <document>` prints the document so rewritten. Deterministic. |
| `move_element` | `element`, `under` | Move the element written as `element` (the record's `actual`), with everything inside it, under the element written as `under`, whose position the record's `destination` site gives ([§2.4](#24-related-sites)). Emitted by `validation/misplaced-element` only, where the parse asked another element of the document for an element of that name: the move is to where the name is read, not a rename. Deterministic. |

The variant name encodes the *shape* of the repair: deterministic
variants can be applied without further judgment; choice variants
(`replace_one_of`, `add_one_of`) require the consumer or human to pick
from the closed candidate set.

A choice variant's set is never empty. There is no choosing from
nothing, so a producer that reaches that state has found no repair
rather than a degenerate one, and the record carries no `fix` at all —
the spelling [§3](#3-fixes) already defines for that case. Consumers
therefore never have to decide what `"candidates": []` means, and the
producer cannot ship the two readings of it from different sites.

### 3.1.1 Locating the edit

Every `fix` names an edit the consumer performs on the document in
[`location.file`](#22-location-object), and every `actual` names a
token the consumer looks for there — a record without a repair is still
read by someone searching for the value it reports. Two properties make
that possible, and both are enforced against the emitted corpus by
`sce-build/tests/diagnostic_fix_is_applicable.rs`, over **every record
carrying `actual`**, fix or no fix, rather than asserted here:

- When the record carries `location.line`, the value in `actual` occurs
  on that line, and when it carries `location.col` as well, `actual`
  begins at that column (`line[col-1..]` starts with it). A coordinate
  on an enclosing element — the `<send>` around the offending `<param>`,
  say — sends the consumer to a line the token is absent from.
- When it does not, `actual` occurs exactly once in the document, since
  a whole-file search is then the only locating strategy the wire
  offers.

The one exemption is a value a preprocessor assembled
([§2.3](#23-expanded-values)): it carries `expanded_from`, and its row
holds the parameterised shape instead. A value that is not in the
document at all is not exempt — it is not an `actual`
([§2.1](#21-field-semantics)).

The same target replays each substitution proposal against the CLI:
applying it must clear the record's `id`.

Consumers holding a dispatch table keyed on `fix.kind` may safely
enumerate these — the set only grows in backward-compatible ways
([§8](#8-evolution-policy)).

### 3.2 No overlap between `fix` and `expected`

`fix` and `expected` are **disjoint**: no diagnostic record ever
carries the same information in both fields. A consumer that needs a
repair signal reads `fix`; a consumer that needs to know what the
producer was grammatically expecting reads `expected`. The two fields
describe orthogonal aspects of a rejection and are interpreted
independently.

Concretely:

- `validation/invalid-attribute`, `validation/invalid-reference`,
  `validation/unsupported-kind`, `validation/invalid-direction`,
  `cli/unknown-language`, `mesh/topology-machine-not-found`,
  `mesh/codegen-unsupported-transport`, and similar codes with a
  closed legal-value enumeration populate `fix.candidates` (or
  `fix.attrs`) and leave `expected` absent. The candidate list is
  never duplicated across both fields.
- `expression/parse-mismatch` populates `expected` with a grammar
  production name (e.g. `"identifier"`) and leaves `fix` absent — the
  parser expectation is diagnostic metadata, not a substitution
  candidate.
- `mesh/external-ambiguous-event-group` populates `expected` with the
  required cardinality (e.g. `["1"]`) and leaves `fix` absent — the
  number is a rule description, not a replacement value for `actual`.
- `expression/type-mismatch` populates `expected` with the declared type
  of the place the value flows into (e.g. `["uint16"]`) and leaves `fix`
  absent — which value belongs there is the document's meaning.
  `expression/argument-count-mismatch` populates `expected` with the
  number of arguments the callee takes (e.g. `["2"]`), a cardinality as
  above, and carries no `actual`: the arity is no text of the document.
  `expression/literal-out-of-range` populates `expected` with the type the
  literal takes (e.g. `["uint8"]`) and `actual` with the literal as
  written, a leading minus included; no `fix` — which value is meant is
  the document's. `expression/regexp-too-large` populates `expected` with
  the bound `regexp_nfa_states` the build was held to (e.g. `["1024"]`)
  and `actual` with the regular expression as written, the count of its
  automaton's states in the message; no `fix` — whether to move the bound
  (`sce-codegen --limit`) or to write the expression otherwise is the
  author's (docs/adr/0149, D2).
- `validation/attribute-rule-violated` populates `expected` with the
  rule a legal value satisfies (e.g. `["positive integer"]`) and leaves
  `fix` absent. It is `invalid-attribute`'s other half: a value outside a
  closed set is `invalid-attribute` with the set as candidates, and a
  value that breaks a rule no list states is this code. ⚠ The two used
  to be one code carrying one comma-joined string, and the wire split
  the string on commas into candidates — so a rule such as "rational
  literal: integer, decimal, or `num/denom`" reached consumers as three
  replacement values (measured 2026-09-21: ~100 of 134 sites). A rule no
  written value breaks — how many children an element holds, as a
  `<sce:value-list>` of one matcher — carries no `actual`: the count is
  no text of the document, and the message states it.

Consumers that want "the closed set of legal values" should always read
`fix`. Consumers that want "what the producer was grammatically expecting
at this position" should read `expected`. These needs never coincide.

## 4. Stage taxonomy

| Stage | Source | Role |
|---|---|---|
| `xml` | XML / XSD parser | Document well-formedness and schema validation. |
| `validation` | Forge semantic validator | `sce:kind`-specific structural rules. |
| `expression` | Expression transpiler | Stateless-subset rejections, ECMAScript unsupported constructs. |
| `import` | `<sce:import>` resolver | Cross-file dependency resolution. |
| `manifest` | Dependency graph builder | Cycle detection and directory scans. |
| `generate` | Template engine | Jinja2 load/render failures. |
| `io` | Filesystem boundary | Read/write errors that are not associated with a specific pipeline stage. |
| `cli` | Command-line driver | Argument parsing, workspace layout, unsupported languages. |
| `mesh-deploy` | deploy.yaml parser | YAML syntax, schema version, duplicate machines. |
| `mesh-external` | vsomeip.json / zenoh.json5 resolver | Name resolution, schema conflicts. |
| `mesh-topology` | Target / binding resolver | Send-target coverage, pattern capability, binding field validation. |
| `mesh-codegen` | Mesh template engine | Transport-specific rendering and collision checks. |
| `formal` | Formal judges (`sce-codegen formal`) | A models or proofs manifest judged against the tree it describes, and the pinned tools it runs (docs/adr/0146). |

### 4.1 Pipeline routing

`stage` is the repair-routing key for consumers. Its value is determined
by the `sce:kind` attribute on the `<scxml>` root, *not* by whether
the document happens to parse successfully:

| `sce:kind` value                       | Pipeline         | Diagnostic source          |
|----------------------------------------|------------------|----------------------------|
| absent                                 | SCXML parser     | `xml/parse` / `validation/*` |
| `"statechart"`                         | SCXML parser     | `xml/parse` / `validation/*` |
| known forge kind (e.g. `"lookup"`)     | Forge            | `xml` / `validation` / ... |
| unknown value (e.g. `"bogus"`)         | Forge            | `xml/schema-validation`    |

The last row is a contract guarantee. An author who wrote
`sce:kind="bogus"` intended a forge document, so the failure must
surface through the forge pipeline — where the bundled XSD identifies
the violation and the `message` field enumerates the legal values.
Reporting such a failure through the SCXML parser's XML stage would
mis-route repair consumers and is explicitly forbidden.

Malformed XML that never reaches the root attribute list falls back
to the SCXML parser: intent cannot be inferred, and the SCXML
parser's XML-level diagnostic is the least-wrong answer.

The on-disk enforcement of this rule is
`tests/error_format_json.rs::json_mode_routes_unknown_sce_kind_through_forge_pipeline`.
The routing primitive is `sce_build::classify_document` in
`sce-build/src/lib.rs`.

## 5. Code catalog

The full enumeration of `code` values, grouped by the pipeline that
produces them. The set is extended additively — a code is never renamed
or repurposed without a schema bump ([§8](#8-evolution-policy)).

**The tables below are generated**, from the golden record each code
emits plus `DiagnosticCode::spec_anchor`. They were hand-maintained
until 2026-08-12, and by then named 96 of 346 codes while opening with
the sentence above: fifteen stages had no row at all, and no test read
this file in either direction, so the claim had nothing holding it up.
Completing the table by hand would have created a second enumeration to
keep true beside `ALL_DIAGNOSTIC_CODES`, which is the shape that went
stale in the first place. Regenerate with:

```
UPDATE_EXPECT=1 cargo test -p sce-build error_contract_catalog
```

The `Stage` column is the record's `stage` field, which is **not** the
code's prefix — for most codes the two differ, so a consumer must branch
on `stage` rather than on the text before the slash. The table is the
count; a number written here would be a second one nothing re-measures,
which is how this sentence came to say 250 of 346 while the table held
252 of 376 (measured 2026-09-22).

The `Fix?` column names the `fix.kind` the code's golden carries, or
`no` where the record has none. A code emitted from sites that name
different repairs lists each, separated by `/`: `fix` is a property of
the failure, not of the code, and a single value would be a claim the
goldens do not support.

The `Spec` column names the authoritative section that defines the rule
being enforced. An empty `Spec` column means the code records an
operational failure (I/O, template render, argument parsing) rather
than a specification violation. Section references come from
`DiagnosticCode::spec_anchor` in `sce-build/src/forge/diagnostic.rs` and
must point at a real section — adding a plausible-looking anchor for a
rule that is not actually documented there is strictly worse than
leaving the column empty, because consumers ground hallucinated
references against a real document and drift silently.

<!-- BEGIN GENERATED: code catalog -->

### 5.1 Forge

| Code | Stage | Fix? | Spec |
|---|---|---|---|
| `algorithm/append-past-capacity` | `validation` | no | SCE Forge §4.12 |
| `algorithm/append-target-not-buffer` | `validation` | no | SCE Forge §4.12 |
| `algorithm/append-type-mismatch` | `validation` | no | SCE Forge §4.12 |
| `algorithm/bc-mutation-forbidden` | `validation` | no | SCE Protocol-Synthesis RFC §5.A + §5.L |
| `algorithm/call-arg-count-mismatch` | `validation` | no | SCE Protocol-Synthesis RFC §5.A + §5.L |
| `algorithm/call-target-method-unknown` | `validation` | `replace_one_of` | SCE Protocol-Synthesis RFC §5.A + §5.L |
| `algorithm/call-target-unknown` | `validation` | `replace_one_of` | SCE Protocol-Synthesis RFC §5.A + §5.L |
| `algorithm/codec-call-without-may-fail` | `validation` | no | ADR 0205 D3 |
| `algorithm/const-fold-budget-exceeded` | `generate` | no | SCE Protocol-Synthesis RFC §5.F |
| `algorithm/const-integer-failure` | `generate` | no | SCE Forge §3.4.1 |
| `algorithm/const-not-foldable` | `generate` | no | SCE Protocol-Synthesis RFC §5.F |
| `algorithm/const-yield-type-mismatch` | `generate` | no | SCE Protocol-Synthesis RFC §5.F |
| `algorithm/foreach-source-bc-with-bytes-item-type` | `validation` | no | SCE Protocol-Synthesis RFC §5.A + §5.L |
| `algorithm/foreach-source-not-iterable` | `validation` | no | SCE Protocol-Synthesis RFC §5.A + §5.L |
| `algorithm/inout-on-may-fail` | `validation` | no | ADR 0108 D6 |
| `algorithm/local-shadows-param` | `validation` | no | SCE Protocol-Synthesis RFC §5.A |
| `algorithm/lvalue-unsupported` | `validation` | no | SCE Protocol-Synthesis RFC §5.A |
| `algorithm/param-unbounded` | `validation` | no | ADR 0169 D2 |
| `algorithm/require-without-may-fail` | `validation` | no | SCE Forge §3.4.1 |
| `algorithm/return-missing` | `validation` | no | SCE Protocol-Synthesis RFC §5.A |
| `algorithm/statement-after-else` | `validation` | no | SCE Forge §4.12 |
| `algorithm/test-vector-unsupported-kind` | `validation` | no | SCE Protocol-Synthesis RFC §5.B |
| `algorithm/undeclared-integer-failure` | `validation` | no | SCE Forge §3.4.1 |
| `algorithm/while-unbounded` | `validation` | `add_attribute` | ADR 0169 D2 |
| `bound-expr/constant` | `validation` | no | ADR 0192 D1 |
| `bound-expr/no-parameter` | `validation` | no | ADR 0192 D1 |
| `bound-expr/not-comparable` | `validation` | no | ADR 0192 D2 |
| `bound-expr/value-out-of-range` | `validation` | no | ADR 0192 D4 |
| `broadcast-log/deploy-limit-unresolved` | `validation` | `replace_one_of` |  |
| `broadcast-log/element-size-unbounded` | `validation` | no |  |
| `broadcast-log/element-type-not-a-kind` | `validation` | `replace_one_of` |  |
| `broadcast-log/producers-many-unsupported` | `validation` | no |  |
| `broadcast-log/progress-unreachable` | `validation` | no |  |
| `broadcast-log/progress-unreachable-on-backend` | `generate` | no |  |
| `broadcast-log/runtime-missing` | `generate` | no |  |
| `broadcast-log/slots-not-a-divisor-of-the-stamp-space` | `generate` | no |  |
| `broadcast-log/wrap-bound-below-deploy-minimum` | `generate` | no |  |
| `broadcast-log/wrap-bound-unstated` | `generate` | no |  |
| `codec/capacity-invalid` | `validation` | no | ADR 0077 §7 |
| `codec/chain-admission-incomplete` | `validation` | no | SCE Forge §4.6.5 + ADR 0173 decision 5 |
| `codec/chain-known-id-duplicate` | `validation` | no | SCE Forge §4.6.5 + ADR 0173 decision 5 |
| `codec/chain-known-id-outside-identity` | `validation` | no | SCE Forge §4.6.5 + ADR 0173 decision 5 |
| `codec/chain-mandatory-flag-not-carrier-bit` | `validation` | no | SCE Forge §4.6.5 + ADR 0173 decision 5 |
| `codec/constraint-on-derived-element` | `validation` | no | SCE Forge §4.6 + ADR 0100 §1.1, §3 |
| `codec/dma-alignment-unsatisfiable` | `validation` | no | SCE Protocol-Synthesis RFC §5.B |
| `codec/encode-may-fail-without-refusal` | `validation` | no | SCE Forge §4.6 |
| `codec/flag-bind-carrier-after-embed` | `validation` | no | SCE Protocol-Synthesis RFC §5.B |
| `codec/flag-bind-duplicate-input` | `validation` | no | SCE Protocol-Synthesis RFC §5.B |
| `codec/flag-bind-input-not-declared` | `validation` | `replace_one_of` | SCE Protocol-Synthesis RFC §5.B |
| `codec/flag-bind-source-not-resolved` | `validation` | no | SCE Protocol-Synthesis RFC §5.B |
| `codec/flag-bind-width-mismatch` | `validation` | no | SCE Protocol-Synthesis RFC §5.B |
| `codec/flag-input-unbound` | `validation` | no | SCE Protocol-Synthesis RFC §5.B |
| `codec/group-feature-shape` | `validation` | no | SCE Protocol-Synthesis RFC §5.B |
| `codec/list-cannot-move` | `validation` | no | SCE Forge §4.6 |
| `codec/peek-byte-flag-layout-mismatch` | `validation` | no | SCE Protocol-Synthesis RFC §5.B |
| `codec/present-if-refs-later-field` | `validation` | no | SCE Protocol-Synthesis RFC §5.B |
| `codec/repeat-count-refs-later-field` | `validation` | no | SCE Protocol-Synthesis RFC §5.B |
| `codec/undeclared-encode-refusal` | `validation` | no | SCE Forge §4.6 |
| `codec/variant-arm-inner-mid-undeclared` | `validation` | no | SCE Protocol-Synthesis RFC §5.B |
| `codec/variant-arm-mid-mismatch` | `validation` | no | SCE Protocol-Synthesis RFC §5.B |
| `codec/variant-arm-unreachable` | `validation` | no | SCE Protocol-Synthesis RFC §5.B |
| `codec/variant-default-overlay-arm-not-declared` | `validation` | `replace_one_of` | SCE Protocol-Synthesis RFC §5.B |
| `codec/variant-dispatch-arm-tag-unmatched` | `validation` | no | SCE Forge §4.6 + ADR 0100 §1.2 |
| `codec/variant-dispatch-arms-not-distinguishable-without-default` | `validation` | no | SCE Protocol-Synthesis RFC §5.B |
| `codec/variant-dispatch-bit-width-mismatch` | `validation` | no | SCE Protocol-Synthesis RFC §5.B |
| `codec/variant-dispatch-carrier-after-embed` | `validation` | no | SCE Protocol-Synthesis RFC §5.B |
| `codec/variant-dispatch-flag-has-static-value` | `validation` | no | SCE Protocol-Synthesis RFC §5.B |
| `codec/variant-dispatch-flag-not-resolved` | `validation` | `replace_one_of` | SCE Protocol-Synthesis RFC §5.B |
| `codec/variant-duplicate-default-arm` | `validation` | no | SCE Protocol-Synthesis RFC §5.B |
| `codec/variant-feature-on-required-arm` | `validation` | no | SCE Protocol-Synthesis RFC §5.B |
| `codec/variant-no-default-arm` | `validation` | no | SCE Protocol-Synthesis RFC §5.B |
| `codegen/c11-unkept-value-has-no-place` | `generate` | no | ADR 0175 D11 |
| `codegen/c11-wide-assignment-aliases-argument` | `generate` | no | ADR 0175 D11 |
| `codegen/feature-lifting-mismatch` | `generate` | no |  |
| `codegen/feature-selection-required` | `generate` | no |  |
| `codegen/generic-kind-backend-emit-missing` | `generate` | no |  |
| `codegen/inline-decode-codec-ambiguous` | `generate` | no | ADR 0140 |
| `codegen/inline-decode-codec-not-in-set` | `generate` | no | ADR 0139 |
| `codegen/mcu-class-kind-on-non-mcu-language` | `generate` | no |  |
| `codegen/no-std-fs-load-not-supported` | `generate` | no | SCE Protocol-Synthesis RFC §5.J.2 |
| `codegen/no-std-http-not-supported` | `generate` | no | SCE Protocol-Synthesis RFC §5.J.2 |
| `codegen/no-std-internal-queue-unbounded` | `generate` | no | ADR 0076 |
| `codegen/no-std-invoke-not-supported` | `generate` | no | SCE Protocol-Synthesis RFC §5.J.2 |
| `codegen/no-std-scheduler-unbounded` | `generate` | no | ADR 0132 |
| `codegen/no-std-script-not-supported` | `generate` | no | SCE Protocol-Synthesis RFC §5.J.2 |
| `codegen/standard-host-bound-relation` | `generate` | no | ADR 0109 D17 |
| `codegen/standard-host-type-not-served` | `generate` | no |  |
| `codegen/text-codec-not-served` | `generate` | no | ADR 0185 D8 |
| `collection/capacity-unresolved` | `validation` | `replace_one_of` | SCE Protocol-Synthesis RFC §5.L |
| `collection/element-type-not-a-kind` | `validation` | `replace_one_of` | SCE Protocol-Synthesis RFC §5.L |
| `collection/index-by-field-missing` | `validation` | `replace_one_of` | SCE Protocol-Synthesis RFC §5.L |
| `collection/multi-writer-without-atomics` | `validation` | no | SCE Protocol-Synthesis RFC §5.L |
| `collection/ordering-sorted-index-not-orderable` | `validation` | `replace_one_of` | SCE Protocol-Synthesis RFC §5.L |
| `collection/ordering-sorted-requires-index-by` | `validation` | no | SCE Protocol-Synthesis RFC §5.L |
| `collection/overflow-policy-oldest-wins-requires-ordering-insertion` | `validation` | no | SCE Protocol-Synthesis RFC §5.L |
| `expression/argument-count-mismatch` | `expression` | no | SCE Forge §3.4 |
| `expression/empty` | `expression` | no | SCE Forge §3.4 |
| `expression/go-ternary-unsupported` | `expression` | no | SCE Forge §3.4 |
| `expression/inline-kind-not-a-value` | `expression` | no | SCE Forge §3.4 |
| `expression/invalid-lvalue` | `expression` | no | SCE Forge §3.4 |
| `expression/invalid-regexp` | `expression` | no | ADR 0149 D2 |
| `expression/lex` | `expression` | no | SCE Forge §3.4 |
| `expression/literal-not-callable` | `expression` | no | W3C SCXML §B.2 |
| `expression/literal-out-of-range` | `expression` | no | SCE Forge §3.4 |
| `expression/member-of-non-record` | `expression` | no | SCE Accepted Subset §2.2 |
| `expression/namespace-not-a-value` | `expression` | no | W3C SCXML §B.2 |
| `expression/namespace-not-callable` | `expression` | no | W3C SCXML §B.2 |
| `expression/optional-read-unproven` | `expression` | no | SCE Accepted Subset §2.15 |
| `expression/parse-mismatch` | `expression` | no | SCE Forge §3.4 |
| `expression/property-not-callable` | `expression` | `replace_with` / no | W3C SCXML §B.2 |
| `expression/regexp-too-large` | `expression` | no | ADR 0149 D2 |
| `expression/strict-equality` | `expression` | `replace_with` | SCE Forge §3.4 |
| `expression/type-coercion` | `expression` | no | SCE Forge §3.4 |
| `expression/type-mismatch` | `expression` | no | SCE Forge §3.4 |
| `expression/unexpected-token` | `expression` | no | SCE Forge §3.4 |
| `expression/union-read-unproven` | `expression` | no | ADR 0092 §6.1 |
| `expression/unknown-enum-variant` | `expression` | `replace_one_of` | SCE Accepted Subset §2.2 |
| `expression/unknown-identifier` | `expression` | `replace_one_of` / no | W3C SCXML §B.2 |
| `expression/unknown-member` | `expression` | `replace_one_of` / no | SCE Accepted Subset §2.2 |
| `expression/unsupported-builtin` | `expression` | `replace_one_of` | W3C SCXML §B.2 |
| `expression/unsupported-construct` | `expression` | no | SCE Forge §3.4 |
| `expression/unsupported-string-escape` | `expression` | no | SCE Forge §3.4 |
| `extern/abi-mismatch` | `validation` | `replace_with` | SCE Protocol-Synthesis RFC §5.I |
| `extern/ordering-unspecified` | `validation` | `replace_one_of` | SCE Protocol-Synthesis RFC §5.I |
| `extern/signature-mismatch` | `validation` | `replace_with` | SCE Protocol-Synthesis RFC §5.I |
| `extern/symbol-not-in-whitelist` | `validation` | `replace_one_of` | SCE Protocol-Synthesis RFC §5.I |
| `extern/target-plugin-symbol-conflict` | `validation` | no | SCE Protocol-Synthesis RFC §5.I |
| `generate/extern-not-importable` | `generate` | no | ADR 0174 D3 |
| `generate/extern-path-malformed` | `generate` | no | ADR 0174 D3 |
| `generate/extern-unused` | `generate` | no | ADR 0174 D3 |
| `generate/inline-child-unreturnable` | `generate` | no |  |
| `generate/invalid-config` | `generate` | no |  |
| `generate/journal-facts-in-child` | `generate` | no | ADR 0114 D1 |
| `generate/source-hash-unavailable` | `generate` | no |  |
| `generate/template-load` | `generate` | no |  |
| `generate/template-render` | `generate` | no |  |
| `generate/unsupported-feature` | `generate` | no |  |
| `grammar/binding-mismatch` | `validation` | no | ADR 0163 D3 |
| `grammar/canonical-spelling-not-read` | `validation` | no | ADR 0163 D2 |
| `grammar/conversion-mismatch` | `validation` | no | ADR 0163 D3 |
| `grammar/empty-token` | `validation` | no | ADR 0163 D2 |
| `grammar/not-ll1` | `validation` | no | ADR 0163 D2 |
| `grammar/read-value-not-printable` | `validation` | no | ADR 0163 D2 |
| `grammar/recursive-rule` | `validation` | no | ADR 0163 D2 |
| `grammar/scan-table-too-large` | `validation` | no | ADR 0163 D2 |
| `grammar/scanner-too-large` | `validation` | no | ADR 0163 D2 |
| `grammar/terminals-overlap` | `validation` | no | ADR 0163 D2 |
| `grammar/tokens-merge` | `validation` | no | ADR 0163 D2 |
| `grammar/unbound-token` | `validation` | no | ADR 0163 D2 |
| `graph/duplicate-graph` | `validation` | no | ADR 0165 D1 |
| `graph/endpoint-type-mismatch` | `validation` | no | ADR 0165 D1 |
| `graph/expression-may-fail` | `validation` | no | ADR 0165 D1 |
| `graph/label-may-overflow` | `validation` | no | ADR 0165 D6 |
| `graph/no-result` | `validation` | no | ADR 0165 D3 |
| `graph/result-aliases-input` | `validation` | no | ADR 0165 D3 |
| `graph/result-bound-below-nodes` | `validation` | no | ADR 0165 D6 |
| `graph/result-target` | `validation` | no | ADR 0165 D3 |
| `graph/result-type-mismatch` | `validation` | no | ADR 0165 D3 |
| `graph/roots-type-mismatch` | `validation` | no | ADR 0165 D2 |
| `graph/table-not-map` | `validation` | no | ADR 0165 D1 |
| `graph/unknown-graph` | `validation` | no | ADR 0165 D3 |
| `graph/unweighted` | `validation` | no | ADR 0165 D3 |
| `graph/weight-not-unsigned-integer` | `validation` | no | ADR 0165 D1 |
| `import/file-not-found` | `import` | no |  |
| `import/kind-mismatch` | `import` | `replace_with` |  |
| `import/not-forge` | `import` | no |  |
| `import/read-error` | `import` | no |  |
| `inductive/bound-below-least-value` | `validation` | no | ADR 0164 D3 |
| `inductive/member-name-taken` | `validation` | no | ADR 0164 D2 |
| `inductive/member-not-recursive` | `validation` | no | ADR 0164 D2 |
| `inductive/uninhabited` | `validation` | no | ADR 0164 D2 |
| `io/filesystem` | `io` | no |  |
| `link/backpressure-undeclared` | `validation` | no | SCE Protocol-Synthesis RFC §5.C |
| `link/class-unsupported-on-target` | `validation` | `replace_one_of` | SCE Protocol-Synthesis RFC §5.C |
| `link/deploy-role-listener-without-scxml-accept-side-role` | `validation` | no |  |
| `link/framer-missing` | `validation` | no | SCE Protocol-Synthesis RFC §5.C |
| `link/framer-ref-not-declared` | `validation` | `replace_one_of` | SCE Protocol-Synthesis RFC §5.C |
| `link/framing-length-field` | `validation` | no | ADR 0111 D2 |
| `link/inbound-event-queue-unsized` | `validation` | no | SCE Protocol-Synthesis RFC §5.N |
| `link/link-class-unknown` | `validation` | `replace_one_of` | SCE Protocol-Synthesis RFC §5.C |
| `link/listener-link-not-paired-with-established-sibling` | `validation` | no | SCE Protocol-Synthesis RFC §5.C |
| `link/pool-ref-not-declared` | `validation` | `replace_one_of` | SCE Protocol-Synthesis RFC §5.C |
| `link/pool-slot-smaller-than-framer-max` | `validation` | no | SCE Protocol-Synthesis RFC §5.C |
| `link/role-listener-with-non-session-arming-trust-class` | `validation` | no |  |
| `manifest/artifact-path-collision` | `manifest` | no |  |
| `manifest/c-identifier-collision` | `manifest` | no |  |
| `manifest/circular-dependency` | `manifest` | no |  |
| `manifest/duplicate-document-name` | `manifest` | no |  |
| `manifest/io` | `manifest` | no |  |
| `mcu/driver-header-not-found` | `validation` | no | SCE Protocol-Synthesis RFC §5.2 |
| `mcu/section-attribute-name-invalid` | `generate` | no | SCE Protocol-Synthesis RFC §5.2 |
| `mcu/section-attribute-on-non-mcu-target` | `generate` | no | SCE Protocol-Synthesis RFC §5.2 |
| `mem/alignment-not-power-of-two` | `validation` | `replace_one_of` | SCE Protocol-Synthesis RFC §5.E |
| `mem/cache-line-alignment` | `validation` | no | SCE Protocol-Synthesis RFC §5.E |
| `mem/cache-policy-unsupported-on-no-dcache-core` | `validation` | `replace_one_of` | SCE Protocol-Synthesis RFC §5.E |
| `mem/dcache-line-size-not-power-of-two` | `validation` | `replace_one_of` | SCE Protocol-Synthesis RFC §5.E |
| `mem/inter-pool-padding-not-emitted` | `validation` | no | SCE Protocol-Synthesis RFC §5.E |
| `mem/pool-section-conflict` | `validation` | `replace_one_of` | SCE Protocol-Synthesis RFC §5.E |
| `mem/pool-too-large` | `validation` | no | SCE Protocol-Synthesis RFC §5.E |
| `mem/reassembly-pool-variant-missing-max-fragments` | `validation` | no | SCE Protocol-Synthesis RFC §5.M |
| `mem/reassembly-pool-variant-missing-timeout` | `validation` | no | SCE Protocol-Synthesis RFC §5.M |
| `mem/reassembly-slot-size-below-declared-mtu` | `validation` | no | SCE Protocol-Synthesis RFC §5.M |
| `mem/slot-size-not-alignment-multiple` | `validation` | `replace_one_of` | SCE Protocol-Synthesis RFC §5.E |
| `obligation/budget-over-unbounded-cost` | `validation` | no | ADR 0169 D2 |
| `obligation/cost-over-budget` | `generate` / `validation` | no | ADR 0169 D2 |
| `obligation/exemption-matches-nothing` | `validation` | no | ADR 0169 D4 |
| `obligation/exemption-not-exemptible` | `validation` | no | ADR 0169 D4 |
| `obligation/exemption-without-reason` | `validation` | no | ADR 0169 D4 |
| `obligation/property-undeclared` | `validation` | no | ADR 0169 D3 |
| `obligation/state-unbounded` | `validation` | no | ADR 0169 D2 |
| `pool/cache-maintenance-misplaced` | `validation` | no | SCE Protocol-Synthesis RFC §5.E |
| `pool/cache-pre-arm-invalidate-missing-on-speculative-core` | `validation` | no | SCE Protocol-Synthesis RFC §5.E |
| `pool/sample-callback-signature-non-borrow` | `validation` | no | SCE Protocol-Synthesis RFC §5.E |
| `pool/sample-take-without-stage-pool` | `validation` | `replace_one_of` | SCE Protocol-Synthesis RFC §5.E |
| `pool/sample-typestate-attributes-disabled` | `validation` | no | SCE Protocol-Synthesis RFC §5.E |
| `pool/speculative-prefetch-flag-missing` | `validation` | no | SCE Protocol-Synthesis RFC §5.E |
| `pool/stage-copy-accept-rejected-under-forbid` | `validation` | no | SCE Protocol-Synthesis RFC §5.K |
| `pool/stage-copy-policy-error` | `validation` | no | SCE Protocol-Synthesis RFC §5.K |
| `profile/element-untraced` | `validation` | no | SCE Accepted Subset §2.17 |
| `profile/event-prefix-of-another` | `validation` | no | SCE Accepted Subset §2.17 |
| `profile/event-structure` | `validation` | no | SCE Accepted Subset §2.17 |
| `profile/evidence-unanchored` | `validation` | no | SCE Accepted Subset §2.17 |
| `profile/interface-not-closed` | `validation` | no | SCE Accepted Subset §2.17 |
| `profile/name-limit` | `validation` | no | SCE Accepted Subset §2.17 |
| `profile/name-style` | `validation` | no | SCE Accepted Subset §2.17 |
| `queue/alloc-in-isr` | `generate` | no | SCE Protocol-Synthesis RFC §5.P |
| `queue/allocator-progress-missing` | `validation` | no | SCE Protocol-Synthesis RFC §5.P |
| `queue/atomic-width-contradicts-target` | `generate` | no | SCE Protocol-Synthesis RFC §5.P |
| `queue/atomic-width-unstated` | `generate` | no | SCE Protocol-Synthesis RFC §5.P |
| `queue/close-not-for-storage` | `validation` | no | SCE Protocol-Synthesis RFC §5.P |
| `queue/deploy-limit-unresolved` | `validation` | `replace_one_of` | SCE Protocol-Synthesis RFC §5.P |
| `queue/element-type-not-a-kind` | `validation` | `replace_one_of` | SCE Protocol-Synthesis RFC §5.P |
| `queue/full-policy-not-for-storage` | `validation` | no | SCE Protocol-Synthesis RFC §5.P |
| `queue/intrusive-link-field-removed` | `validation` | `remove_fields` | SCE Protocol-Synthesis RFC §5.P |
| `queue/no-atomics-across-cores` | `generate` | no | SCE Protocol-Synthesis RFC §5.P |
| `queue/owner-queue-in-two-contexts` | `validation` | no | SCE Protocol-Synthesis RFC §5.P |
| `queue/participants-unresolved` | `validation` | no | SCE Protocol-Synthesis RFC §5.P |
| `queue/progress-insufficient-for-isr` | `generate` | no | SCE Protocol-Synthesis RFC §5.P |
| `queue/progress-unreachable` | `validation` | no | SCE Protocol-Synthesis RFC §5.P |
| `queue/progress-unreachable-on-backend` | `generate` | no | SCE Protocol-Synthesis RFC §5.P |
| `queue/segmented-needs-alloc` | `generate` | no | SCE Protocol-Synthesis RFC §5.P |
| `queue/storage-not-exactly-one` | `validation` | no | SCE Protocol-Synthesis RFC §5.P |
| `queue/storage-runtime-missing` | `generate` | no | SCE Protocol-Synthesis RFC §5.P |
| `queue/target-atomics-unknown` | `generate` | no | SCE Protocol-Synthesis RFC §5.P |
| `queue/wrap-bound-below-deploy-minimum` | `generate` | no | SCE Protocol-Synthesis RFC §5.P |
| `queue/wrap-bound-unstated` | `generate` | no | SCE Protocol-Synthesis RFC §5.P |
| `reassembly/binding-on-unpaired-listener` | `validation` | no | SCE Protocol-Synthesis RFC §5.M |
| `reassembly/expected-fragmentation-rate-high` | `validation` | no | SCE Protocol-Synthesis RFC §5.M |
| `reassembly/max-fragments-insufficient-for-mtu` | `validation` | no | SCE Protocol-Synthesis RFC §5.M |
| `reassembly/peer-id-not-zid-on-established-session` | `validation` | no | SCE Protocol-Synthesis RFC §5.M |
| `reassembly/per-peer-quota-build-invariant-violated` | `validation` | no | SCE Protocol-Synthesis RFC §5.M |
| `reassembly/stage-copy-wcet-exceeds-slot-budget` | `validation` | no | SCE Protocol-Synthesis RFC §5.M |
| `reassembly/trust-class-missing-on-fragmenting-link` | `validation` | no | SCE Protocol-Synthesis RFC §5.M |
| `reassembly/untrusted-link-binding` | `validation` | no | SCE Protocol-Synthesis RFC §5.M |
| `scxml/accept-side-role-without-listener-link` | `validation` | no |  |
| `scxml/accept-side-states-without-role-declaration` | `validation` | no |  |
| `scxml/always-false-guard` | `validation` | no |  |
| `scxml/contradictory-unhandled-declaration` | `validation` | no |  |
| `scxml/dead-transition` | `validation` | no |  |
| `scxml/duplicate-session-role-declaration` | `validation` | no |  |
| `scxml/generated-name-collision` | `validation` | no | SCE Accepted Subset §2.14.1 |
| `scxml/non-exhaustive-event-handling` | `validation` | no |  |
| `scxml/null-datamodel-forbids-construct` | `validation` | no | W3C SCXML §B.1 |
| `scxml/on-sample-event-name-conflict` | `validation` | no | SCE Protocol-Synthesis RFC §5.E |
| `scxml/on-sample-invalid-parent` | `validation` | no | SCE Protocol-Synthesis RFC §5.E |
| `scxml/on-sample-link-duplicate-in-state` | `validation` | no | SCE Protocol-Synthesis RFC §5.E |
| `scxml/on-sample-link-not-declared` | `validation` | `replace_one_of` | SCE Protocol-Synthesis RFC §5.E |
| `scxml/on-sample-link-wrong-kind` | `validation` | `replace_one_of` | SCE Protocol-Synthesis RFC §5.E |
| `scxml/parent-send-without-parent` | `validation` | no | W3C SCXML §6.2.4 |
| `scxml/recording-intercepted` | `validation` | no | W3C SCXML §3.13 |
| `scxml/self-send-discarded` | `validation` | no | W3C SCXML §6.2.4 |
| `scxml/send-delay-invalid` | `validation` | no | W3C SCXML §6.2.4 |
| `scxml/shadowed-transition` | `validation` | no |  |
| `scxml/stale-unhandled-declaration` | `validation` | no |  |
| `scxml/static-datamodel-rule` | `validation` | no | SCE Accepted Subset §2.15 |
| `scxml/static-log-unloggable-value` | `validation` | no | SCE Accepted Subset §2.15 |
| `scxml/top-level-script-unloaded` | `validation` | no | W3C SCXML §5.8 |
| `scxml/transition-function-dead-end` | `validation` | no | SCE Accepted Subset §2.21 |
| `scxml/transition-function-rule` | `validation` | no | SCE Accepted Subset §2.21 |
| `scxml/transition-function-unmatched-descriptor` | `validation` | no | SCE Accepted Subset §2.21 |
| `scxml/undeclared-interface-event` | `validation` | no | SCE Accepted Subset §2.16 |
| `scxml/unknown-session-role-kind` | `validation` | `replace_one_of` |  |
| `scxml/unreachable-state` | `validation` | no |  |
| `scxml/unsupported-datamodel` | `validation` | `replace_one_of` | W3C SCXML §3.2 |
| `tensor-graph/argument-not-constant` | `validation` | no | ADR 0177 D5 |
| `tensor-graph/constant-digest-mismatch` | `validation` | no | ADR 0177 D5 |
| `tensor-graph/extension-not-admitted` | `validation` | no | ADR 0177 D2 |
| `tensor-graph/graph-not-acyclic` | `validation` | no | ADR 0177 D5 |
| `tensor-graph/operator-not-admitted` | `validation` | `replace_one_of` | ADR 0177 D4 |
| `tensor-graph/profile-not-admitted` | `validation` | no | ADR 0177 D2 |
| `tensor-graph/shape-mismatch` | `validation` | no | ADR 0177 D5 |
| `tensor-graph/unpredictable-reachable` | `validation` | no | ADR 0177 D2 |
| `tensor-graph/value-redefined` | `validation` | no | ADR 0177 D5 |
| `test-profile/branch` | `validation` | no | SCE Test Profile §8.2 |
| `test-profile/component-construct` | `validation` | no | SCE Test Profile §8.2 |
| `test-profile/datamodel` | `validation` | no | SCE Test Profile §11.2 |
| `test-profile/done-branch` | `validation` | no | SCE Test Profile §8.2 |
| `test-profile/duration` | `validation` | no | SCE Test Profile §4.7 |
| `test-profile/export-name` | `validation` | no | SCE Test Profile §9.5 |
| `test-profile/invoke` | `validation` | no | SCE Test Profile §8.2 |
| `test-profile/literal` | `validation` | no | SCE Test Profile §11.4 |
| `test-profile/matcher-type` | `validation` | no | SCE Test Profile §11.4 |
| `test-profile/message-event-name` | `validation` | no | SCE Test Profile §11.3 |
| `test-profile/message-read` | `validation` | no | SCE Test Profile §4.4 |
| `test-profile/module-parameter` | `validation` | no | SCE Test Profile §11.8 |
| `test-profile/module-parameter-written` | `validation` | no | SCE Test Profile §11.5 |
| `test-profile/native-code` | `validation` | no | ADR 0091 §3 |
| `test-profile/port-connection` | `validation` | no | SCE Test Profile §11.6 |
| `test-profile/port-direction` | `validation` | no | SCE Test Profile §11.5 |
| `test-profile/port-lists` | `validation` | no | SCE Test Profile §11.6 |
| `test-profile/ptc-invocation` | `validation` | no | SCE Test Profile §11.6 |
| `test-profile/record-fields` | `validation` | no | SCE Test Profile §11.4 |
| `test-profile/script-engine` | `validation` | no | ADR 0091 §3 |
| `test-profile/send` | `validation` | no | SCE Test Profile §8.2 |
| `test-profile/specific-template` | `validation` | no | SCE Test Profile §6.2 |
| `test-profile/template-float` | `validation` | no | SCE Test Profile §11.4 |
| `test-profile/template-parameter` | `validation` | no | SCE Test Profile §11.4 |
| `test-profile/trace-port` | `validation` | no | SCE TTCN-3 Lane §10.2 |
| `test-profile/trace-test-case` | `validation` | no | SCE TTCN-3 Lane §10.2 |
| `test-profile/trace-text` | `validation` | no | SCE TTCN-3 Lane §10.2 |
| `test-profile/trace-type` | `validation` | no | SCE TTCN-3 Lane §10.2 |
| `test-profile/trace-value` | `validation` | no | SCE TTCN-3 Lane §10.2 |
| `timer/period-below-tick-rate` | `validation` | no | SCE Protocol-Synthesis RFC §5.D |
| `traceability/meta-generated-source-line-marker-missing` | `generate` | no | SCE Protocol-Synthesis RFC §5.O |
| `traceability/sce-map-attribute-stripped` | `generate` | no | SCE Protocol-Synthesis RFC §5.O |
| `traceability/scxml-line-range-missing` | `generate` | no | SCE Protocol-Synthesis RFC §5.O |
| `traceability/sourcemap-source-hash-mismatch` | `generate` | no | SCE Protocol-Synthesis RFC §5.O |
| `traceability/state-id-collision` | `generate` | `replace_one_of` | SCE Protocol-Synthesis RFC §5.O |
| `traceability/symbol-name-exceeds-c-identifier-limit` | `generate` | no | SCE Protocol-Synthesis RFC §5.O |
| `type-param/added-field-without-default` | `validation` | no | ADR 0166 D3 |
| `type-param/algorithm-param-contract` | `validation` | no | ADR 0166 D2 |
| `type-param/argument-cycle` | `import` | no | ADR 0166 D3 |
| `type-param/argument-missing` | `import` | no | ADR 0166 D3 |
| `type-param/argument-outside-class` | `import` | no | ADR 0166 D3 |
| `type-param/argument-unknown` | `import` | no | ADR 0166 D3 |
| `type-param/class-not-held` | `validation` | no | ADR 0166 D4 |
| `type-param/field-shape-unmatched` | `validation` | no | ADR 0209 D3 |
| `type-param/instance-as-event` | `validation` | no | ADR 0166 D3 |
| `type-param/instance-breaks-its-generic` | `validation` | no | ADR 0166 D5 |
| `type-param/instance-name-collision` | `generate` | no | ADR 0166 D6 |
| `type-param/kind-not-parametric` | `validation` | no | ADR 0166 D1 |
| `type-param/parameter-unused` | `validation` | no | ADR 0166 D1 |
| `type-param/revision-changes-parameters` | `validation` | no | ADR 0166 D3 |
| `type-param/shape-arms-overlap` | `validation` | no | ADR 0209 D3 |
| `type-param/unknown-parameter` | `validation` | no | ADR 0166 D1 |
| `validation/attribute-rule-violated` | `validation` | no |  |
| `validation/audit-entry-schema` | `validation` | no | ADR 0109 D14 |
| `validation/bound-attribute-superseded` | `validation` | `move_bound_into_type` | ADR 0086 §1.3 |
| `validation/bytes-comparison-not-equality` | `validation` | no |  |
| `validation/bytes-max-size-violation` | `validation` | no |  |
| `validation/codec-format-superseded` | `validation` | `rewrite_codec_format` | SCE Forge §4.6 |
| `validation/colliding-code-identifier` | `validation` | no | SCE Accepted Subset §2.14 |
| `validation/count-mismatch` | `validation` | no |  |
| `validation/cross-kind-circular-dependency` | `validation` | no |  |
| `validation/cross-kind-field-not-found` | `validation` | `replace_one_of` |  |
| `validation/cross-kind-type-mismatch` | `validation` | no |  |
| `validation/default-covers-not-a-value-space` | `validation` | `remove_fields` | SCE Accepted Subset §2.2 |
| `validation/default-covers-tested-variant` | `validation` | `remove_fields` | SCE Accepted Subset §2.2 |
| `validation/default-covers-unknown-variant` | `validation` | `replace_one_of` | SCE Accepted Subset §2.2 |
| `validation/deployment-value-assigned` | `validation` | no | ADR 0109 D12 |
| `validation/duplicate-context-object` | `validation` | `rename_duplicate` |  |
| `validation/duplicate-id` | `validation` | `rename_duplicate` |  |
| `validation/duplicate-requirement-id` | `validation` | no |  |
| `validation/dynamic-features` | `validation` | no |  |
| `validation/empty-collection` | `validation` | no |  |
| `validation/empty-value` | `validation` | `add_attribute` |  |
| `validation/encoded-size-overflow` | `validation` | no | ADR 0101 §4.4 |
| `validation/enum-no-variants` | `validation` | no |  |
| `validation/enum-unsupported-underlying-type` | `validation` | no |  |
| `validation/enum-value-not-declared` | `validation` | `replace_one_of` |  |
| `validation/enum-variant-duplicate-name` | `validation` | no |  |
| `validation/enum-variant-duplicate-value` | `validation` | no |  |
| `validation/enum-variant-value-overflows-underlying` | `validation` | no |  |
| `validation/event-name-grammar` | `validation` | no | W3C SCXML §3.12.1 |
| `validation/event-payload-field-unknown` | `validation` | `replace_one_of` |  |
| `validation/event-schema-on-builtin-event` | `validation` | no |  |
| `validation/exactly-one-attribute` | `validation` | no |  |
| `validation/feature-condition-malformed` | `validation` | no |  |
| `validation/feature-condition-redundant` | `validation` | no |  |
| `validation/feature-declared-twice` | `validation` | no |  |
| `validation/feature-gate-escapes` | `validation` | no |  |
| `validation/feature-gate-unsupported` | `validation` | no |  |
| `validation/feature-model-cycle` | `validation` | no |  |
| `validation/feature-model-imported-twice` | `validation` | no |  |
| `validation/feature-model-not-read` | `validation` | no |  |
| `validation/feature-name-invalid` | `validation` | no |  |
| `validation/feature-requirement-undeclared` | `validation` | no |  |
| `validation/feature-selection-incomplete` | `validation` | no |  |
| `validation/feature-selection-undeclared` | `validation` | no |  |
| `validation/feature-selection-without-model` | `validation` | no |  |
| `validation/feature-undeclared` | `validation` | no |  |
| `validation/feature-variant-ill-formed` | `validation` | no |  |
| `validation/folded-code-identifier` | `validation` | `rename_duplicate` | SCE Accepted Subset §2.14.2 |
| `validation/host-handle-scope` | `validation` | no | ADR 0111 D3 |
| `validation/host-handle-type` | `validation` | no | ADR 0111 D3 |
| `validation/incompatible-attributes` | `validation` | no |  |
| `validation/input-assigned` | `validation` | no | ADR 0172 D1 |
| `validation/input-initialized` | `validation` | no | ADR 0172 D1 |
| `validation/input-range` | `validation` | no | ADR 0172 D1a |
| `validation/input-type` | `validation` | no | ADR 0172 D1 |
| `validation/input-unread` | `validation` | no | ADR 0172 D2 |
| `validation/invalid-attribute` | `validation` | `replace_one_of` |  |
| `validation/invalid-direction` | `validation` | `replace_one_of` | SCE Forge §3.3 |
| `validation/invalid-reference` | `validation` | `replace_one_of` |  |
| `validation/journal-read-schema` | `validation` | no | ADR 0114 D5 |
| `validation/journal-value-assigned` | `validation` | no | ADR 0114 D1 |
| `validation/kind-basis-malformed` | `validation` | no |  |
| `validation/kind-not-inline-eligible` | `validation` | `replace_one_of` | SCE Accepted Subset §2.1 |
| `validation/lift-location` | `validation` | no | ADR 0087 §2.1 |
| `validation/lift-path-bound` | `validation` | no | ADR 0087 §2.4 |
| `validation/lift-text` | `validation` | no | ADR 0087 §2.1 |
| `validation/link-dial-invoke` | `validation` | no | ADR 0111 D1 |
| `validation/link-opened-untaken` | `validation` | no | ADR 0111 D1 |
| `validation/link-row-typed-twice` | `validation` | no | ADR 0111 D1 |
| `validation/lower-count-misplaced` | `validation` | `replace_with` | ADR 0086 §15 |
| `validation/lower-count-past-bound` | `validation` | no | ADR 0086 §15 |
| `validation/malformed-code-identifier` | `validation` | no | SCE Accepted Subset §2.14 |
| `validation/malformed-identifier` | `validation` | no | W3C SCXML §3.3.1 |
| `validation/map-in-wire-position` | `validation` | no | ADR 0108 D7 |
| `validation/map-key-type` | `validation` | no | ADR 0108 D1 |
| `validation/map-order-comparison` | `validation` | no | ADR 0207 D2 |
| `validation/mesh-rpc-duplicate-target` | `validation` | no | SCE Mesh §9.5 |
| `validation/mesh-rpc-missing-target` | `validation` | no | SCE Mesh §9.5 |
| `validation/mesh-rpc-reserved-param` | `validation` | no | SCE Mesh §9.5 |
| `validation/migration-chain-broken` | `validation` | no | ADR 0109 D11 |
| `validation/migration-not-total` | `validation` | no | ADR 0109 D11 |
| `validation/migration-shape-unreadable` | `validation` | no | ADR 0109 D11 |
| `validation/migration-type-change` | `validation` | no | ADR 0109 D11 |
| `validation/misplaced-element` | `validation` | `move_element` |  |
| `validation/missing-attribute` | `validation` | `add_attribute` |  |
| `validation/missing-context` | `validation` | no |  |
| `validation/missing-element` | `validation` | no |  |
| `validation/model-answer-schema` | `validation` | no | ADR 0087 §4.1 |
| `validation/native-action-argument` | `validation` | no |  |
| `validation/native-action-placement` | `validation` | no |  |
| `validation/native-action-release` | `validation` | no |  |
| `validation/native-action-signature-conflict` | `validation` | no |  |
| `validation/numeric-parse` | `validation` | no |  |
| `validation/open-bound-misplaced` | `validation` | no | ADR 0206 D2 |
| `validation/open-bound-unproved` | `validation` | no | ADR 0206 D5 |
| `validation/open-value-assigned` | `validation` | no | ADR 0206 D1 |
| `validation/payload-record-schema` | `validation` | no | ADR 0109 D9 |
| `validation/principal-record` | `validation` | no | ADR 0116 D3 |
| `validation/print-location` | `validation` | no | ADR 0185 D6 |
| `validation/print-refusal` | `validation` | no | ADR 0185 D4 |
| `validation/provenance-duplicate` | `validation` | no |  |
| `validation/provenance-malformed` | `validation` | no |  |
| `validation/quote-refused` | `validation` | no | ADR 0116 D4 |
| `validation/removed-attribute` | `validation` | `remove_fields` | SCE Mesh §13 |
| `validation/render-bound` | `validation` | no | ADR 0087 §3.1 |
| `validation/render-holes` | `validation` | no | ADR 0087 §3.1 |
| `validation/require-either` | `validation` | `add_one_of` |  |
| `validation/reserved-code-identifier` | `validation` | no | SCE Accepted Subset §2.14 |
| `validation/reserved-context-id` | `validation` | no |  |
| `validation/sce-attribute-unread` | `validation` | `remove_fields` |  |
| `validation/seam-below-cycle` | `validation` | no | ADR 0170 D1 |
| `validation/seam-call` | `validation` | no | ADR 0170 D8 |
| `validation/seam-init-success` | `validation` | no | ADR 0170 D1 |
| `validation/seam-modifies-not-a-field` | `validation` | no | ADR 0170 D1 |
| `validation/seam-modifies-repeated` | `validation` | no | ADR 0170 D1 |
| `validation/seam-modifies-undeclared` | `validation` | no | ADR 0170 D1 |
| `validation/seam-name-taken` | `validation` | no | ADR 0170 D1 |
| `validation/seam-outcome-undeclared` | `validation` | no | ADR 0170 D1 |
| `validation/seam-type-unbounded` | `validation` | no | ADR 0170 D1 |
| `validation/secret-request-field-unmarked` | `validation` | no | ADR 0193 D6 |
| `validation/send-operand-type` | `validation` | no | SCE Forge §4.5 |
| `validation/singleton-violation` | `validation` | no |  |
| `validation/text-template-fence` | `validation` | no | ADR 0087 §3.1 |
| `validation/text-template-hole` | `validation` | no | ADR 0087 §3.1 |
| `validation/transform-output-cycle` | `validation` | no |  |
| `validation/typed-invoke-request` | `validation` | no | SCE Accepted Subset §2.12 |
| `validation/typed-invoke-schema` | `validation` | no | SCE Accepted Subset §2.12 |
| `validation/unexpected-child-element` | `validation` | `replace_one_of` |  |
| `validation/union-cases` | `validation` | no | ADR 0092 §1.1 |
| `validation/union-tag-collision` | `validation` | no | ADR 0092 §1.1 |
| `validation/unknown-sce-attribute` | `validation` | `replace_one_of` | SCE Accepted Subset §2.2 |
| `validation/unknown-scxml-attribute` | `validation` | `remove_fields` | W3C SCXML §A.1 |
| `validation/unresolved-placeholder` | `validation` | no |  |
| `validation/unsupported-kind` | `validation` | `replace_one_of` | SCE Forge §3.2 |
| `validation/wrong-pipeline` | `validation` | no | SCE Forge §4 |
| `view/aggregate-may-overflow` | `validation` | no | ADR 0151 D1 |
| `view/assigned` | `validation` | no | ADR 0151 D9 |
| `view/backend-unsupported` | `generate` | no | ADR 0151 D11 |
| `view/binding-mismatch` | `validation` | no | ADR 0151 D9 |
| `view/bound-without-order` | `validation` | no | ADR 0151 D2 |
| `view/cycle` | `validation` | no | ADR 0151 D3 |
| `view/expression-may-fail` | `validation` | no | ADR 0151 D1 |
| `view/filtered-table-flows-out` | `validation` | no | ADR 0151 D10 |
| `view/page-mismatch` | `validation` | no | ADR 0194 D4 |
| `view/parameter-not-keyed` | `validation` | no | ADR 0194 D2 |
| `view/parameter-type-mismatch` | `validation` | no | ADR 0194 D2 |
| `view/parameter-unused` | `validation` | no | ADR 0194 D1 |
| `view/parameterized-view-read` | `validation` | no | ADR 0194 D10 |
| `view/relation-cycle-through-exclusion` | `validation` | no | ADR 0151 D5 |
| `view/result-key-not-unique` | `validation` | no | ADR 0151 D2 |
| `view/table-without-visibility` | `validation` | no | ADR 0151 D6 |
| `view/viewer-mismatch` | `validation` | no | ADR 0151 D6 |
| `worker/inbox-inline-removed` | `validation` | `remove_fields` | SCE Protocol-Synthesis RFC §5.P |
| `worker/inbox-queue-not-single-consumer` | `validation` | no | SCE Protocol-Synthesis RFC §5.P |
| `worker/inbox-ref-unknown` | `validation` | `replace_one_of` | SCE Protocol-Synthesis RFC §5.P |
| `worker/link-rx-ref-unknown` | `validation` | `replace_one_of` | SCE Protocol-Synthesis RFC §5.D |
| `worker/outbox-ref-unknown` | `validation` | `replace_one_of` | SCE Protocol-Synthesis RFC §5.D |
| `worker/outbox-target-suffix-invalid` | `validation` | `replace_with` | SCE Protocol-Synthesis RFC §5.D |
| `worker/outbox-target-wrong-kind` | `validation` | `replace_one_of` | SCE Protocol-Synthesis RFC §5.D |
| `worker/scheduler-unsupported` | `validation` | no | SCE Protocol-Synthesis RFC §5.D |
| `worker/shared-mutable-state` | `validation` | no | SCE Protocol-Synthesis RFC §5.D |
| `xml/file-not-found` | `xml` | no |  |
| `xml/parse` | `xml` | no |  |
| `xml/preprocessor-not-run` | `xml` | no |  |
| `xml/schema-validation` | `xml` | no | SCE Forge XSD |
| `xml/template-cycle` | `xml` | no |  |
| `xml/template-malformed` | `xml` | no |  |
| `xml/template-missing-attribute` | `xml` | `add_attribute` |  |
| `xml/template-missing-param` | `xml` | `add_attribute` |  |
| `xml/template-not-found` | `xml` | no |  |
| `xml/template-read-error` | `xml` | no |  |
| `xml/template-too-deep` | `xml` | no |  |
| `xml/template-unknown-param` | `xml` | no |  |
| `xml/wrong-root-element` | `xml` | no |  |
| `xml/xinclude-cycle` | `xml` | no |  |
| `xml/xinclude-malformed` | `xml` | no |  |
| `xml/xinclude-missing-href` | `xml` | `add_attribute` |  |
| `xml/xinclude-not-found` | `xml` | no |  |
| `xml/xinclude-read-error` | `xml` | no |  |
| `xml/xinclude-too-deep` | `xml` | no |  |
| `xml/xinclude-unsupported` | `xml` | no |  |

### 5.2 CLI

| Code | Stage | Fix? | Spec |
|---|---|---|---|
| `cli/acceptance-lapsed` | `cli` | no |  |
| `cli/closure-input-unusable` | `cli` | no |  |
| `cli/create-output-dir` | `cli` | no |  |
| `cli/diagram-does-not-fit` | `cli` | no |  |
| `cli/diagram-unavailable` | `cli` | no |  |
| `cli/format-failed` | `cli` | no |  |
| `cli/format-style-not-found` | `cli` | no |  |
| `cli/formatter-unavailable` | `cli` | no |  |
| `cli/generator-source-drift` | `cli` | no |  |
| `cli/generator-source-unverifiable` | `cli` | no |  |
| `cli/invalid-format-option` | `cli` | `replace_one_of` |  |
| `cli/invalid-suite-package` | `cli` | no |  |
| `cli/json-serialization` | `cli` | no |  |
| `cli/missing-metadata-field` | `cli` | no |  |
| `cli/not-a-directory` | `cli` | no |  |
| `cli/profile-unusable` | `cli` | no |  |
| `cli/project-root-not-found` | `cli` | no |  |
| `cli/pseudo-unavailable` | `cli` | no |  |
| `cli/query-no-match` | `cli` | no |  |
| `cli/read-input` | `cli` | no |  |
| `cli/requirement-closure-broken` | `cli` | no |  |
| `cli/reserved-host-type` | `cli` | no |  |
| `cli/scxml-generate` | `cli` | no |  |
| `cli/unknown-language` | `cli` | `replace_one_of` |  |
| `cli/unknown-script-engine` | `cli` | `replace_one_of` |  |
| `cli/unsupported-language` | `cli` | `replace_one_of` |  |
| `cli/unsupported-script-engine` | `cli` | `replace_one_of` |  |
| `cli/usage` | `cli` | no |  |
| `cli/write-output` | `cli` | no |  |
| `forge/generated-output-changed` | `cli` | no | SCE Protocol-Synthesis RFC §6.2.6 |
| `forge/source-hash-input-uncovered` | `cli` | no | SCE Protocol-Synthesis RFC §6.2.6 |
| `forge/source-hash-mismatch` | `cli` | no | SCE Protocol-Synthesis RFC §6.2.6 |
| `forge/source-hash-walk-unbounded` | `cli` | no | SCE Protocol-Synthesis RFC §6.2.6 |
| `type-param/argument-flag-in-a-set` | `cli` | no | ADR 0166 D6 |
| `type-param/uninstantiated` | `cli` | no | ADR 0166 D6 |

### 5.3 Mesh

| Code | Stage | Fix? | Spec |
|---|---|---|---|
| `deploy/accept-rate-config-missing` | `mesh-deploy` | no | SCE Protocol-Synthesis RFC §5.K |
| `deploy/keepalive-jitter-budget-missing` | `mesh-deploy` | no | SCE Protocol-Synthesis RFC §5.K |
| `deploy/link-burst-absorption-insufficient` | `mesh-deploy` | no | SCE Protocol-Synthesis RFC §5.K |
| `deploy/link-burst-pps-missing-on-isr-dispatch` | `mesh-deploy` | no | SCE Protocol-Synthesis RFC §5.K |
| `deploy/link-driver-class-mismatch` | `mesh-deploy` | `replace_one_of` | SCE Protocol-Synthesis RFC §5.K |
| `deploy/link-driver-unknown` | `mesh-deploy` | `replace_one_of` | SCE Protocol-Synthesis RFC §5.K |
| `deploy/link-endpoint-not-exactly-one` | `mesh-deploy` | no | ADR 0111 D1 |
| `deploy/link-expected-p99-exceeds-mtu` | `mesh-deploy` | no | SCE Protocol-Synthesis RFC §5.K |
| `deploy/link-listener-not-bound` | `mesh-deploy` | no | ADR 0111 D1 |
| `deploy/link-listener-not-declared` | `mesh-deploy` | `replace_one_of` / no | ADR 0111 D1 |
| `deploy/link-mtu-below-driver-floor` | `mesh-deploy` | no | SCE Protocol-Synthesis RFC §5.K |
| `deploy/link-mtu-missing-on-fragmenting-link` | `mesh-deploy` | no | SCE Protocol-Synthesis RFC §5.K |
| `deploy/link-not-declared-in-deploy` | `mesh-deploy` | `replace_one_of` | SCE Protocol-Synthesis RFC §5.K |
| `deploy/link-not-declared-in-forge` | `mesh-deploy` | `replace_one_of` | SCE Protocol-Synthesis RFC §5.K |
| `deploy/link-rx-dispatch-worker-tick-on-high-burst` | `mesh-deploy` | no | SCE Protocol-Synthesis RFC §5.K |
| `deploy/queryable-document-invalid` | `mesh-deploy` | no | SCE Protocol-Synthesis RFC §5.R |
| `deploy/queryable-key-duplicate` | `mesh-deploy` | no | SCE Protocol-Synthesis RFC §5.R |
| `deploy/queryable-key-invalid` | `mesh-deploy` | no | SCE Protocol-Synthesis RFC §5.R |
| `deploy/queryable-name-invalid` | `mesh-deploy` | no | SCE Protocol-Synthesis RFC §5.R |
| `deploy/queryable-reply-invalid` | `mesh-deploy` | no | SCE Protocol-Synthesis RFC §5.R |
| `deploy/scheduler-incompatible-with-worker-count` | `mesh-deploy` | no | SCE Protocol-Synthesis RFC §5.K |
| `deploy/scheduler-rx-busy-poll-invalid` | `mesh-deploy` | no | SCE Protocol-Synthesis RFC §5.Q |
| `deploy/scheduler-session-runtime-not-applicable` | `mesh-deploy` | no | SCE Protocol-Synthesis RFC §5.Q |
| `deploy/scheduler-worker-threads-invalid` | `mesh-deploy` | no | SCE Protocol-Synthesis RFC §5.Q |
| `deploy/session-arming-fields-on-non-arming-link` | `mesh-deploy` | no | SCE Protocol-Synthesis RFC §5.K |
| `deploy/session-arming-quota-missing` | `mesh-deploy` | no | SCE Protocol-Synthesis RFC §5.K |
| `deploy/session-arming-quota-vs-peer-table-invariant-violated` | `mesh-deploy` | no | SCE Protocol-Synthesis RFC §5.K |
| `deploy/stage-copy-policy-unknown` | `mesh-deploy` | `replace_one_of` | SCE Protocol-Synthesis RFC §5.K |
| `deploy/stateless-accept-extern-not-whitelisted` | `mesh-deploy` | `replace_one_of` | SCE Protocol-Synthesis RFC §5.K |
| `deploy/stateless-accept-key-rotation-shorter-than-lifetime` | `mesh-deploy` | no | SCE Protocol-Synthesis RFC §5.K |
| `deploy/stateless-accept-required-on-untrusted-source` | `mesh-deploy` | no | SCE Protocol-Synthesis RFC §5.K |
| `deploy/worker-slot-budget-missing` | `mesh-deploy` | no | SCE Protocol-Synthesis RFC §5.K |
| `deploy/worker-stack-budget-missing` | `mesh-deploy` | no | SCE Protocol-Synthesis RFC §5.K |
| `link/concurrent-count-exceeds-scheduler-slots` | `mesh-deploy` | no | SCE Protocol-Synthesis RFC §5.N |
| `link/per-link-budget-exceeds-tick-period` | `mesh-deploy` | no | SCE Protocol-Synthesis RFC §5.N |
| `mesh/codegen-cpp-router-unsupported` | `mesh-codegen` | no | SCE Mesh §10.4 |
| `mesh/codegen-durable-receipt-unsupported` | `mesh-codegen` | no | SCE Mesh §10.11 |
| `mesh/codegen-event-name-collision` | `mesh-codegen` | no |  |
| `mesh/codegen-host-core-unsupported` | `mesh-codegen` | no | SCE Mesh §19 |
| `mesh/codegen-journal-mismatch` | `mesh-codegen` | no | ADR 0114 D1 |
| `mesh/codegen-journal-read-refused` | `mesh-codegen` | no | ADR 0114 D5 |
| `mesh/codegen-keyed-pool-unsupported` | `mesh-codegen` | no | SCE Mesh §14.4 |
| `mesh/codegen-open-instances-unsupported` | `mesh-codegen` | no | ADR 0113 D7 |
| `mesh/codegen-persistence-without-saved-state` | `mesh-codegen` | no | SCE Mesh §10.11 |
| `mesh/codegen-pool-with-rpc-client-unsupported` | `mesh-codegen` | no |  |
| `mesh/codegen-principal-unproved` | `mesh-codegen` | no | ADR 0116 D10 |
| `mesh/codegen-subscribable-cursors-exceed-body` | `mesh-codegen` | no | ADR 0152 D4 |
| `mesh/codegen-subscribable-mismatch` | `mesh-codegen` | no | ADR 0152 D1 |
| `mesh/codegen-subscriptions-unsupported` | `mesh-codegen` | no | ADR 0152 D9 |
| `mesh/codegen-template-read` | `mesh-codegen` | no |  |
| `mesh/codegen-template-render` | `mesh-codegen` | no |  |
| `mesh/codegen-unsupported-language` | `mesh-codegen` | `replace_one_of` | SCE Mesh §7 |
| `mesh/codegen-unsupported-transport` | `mesh-codegen` | `replace_one_of` | SCE Mesh §8 |
| `mesh/deploy-child-duplicate-site` | `mesh-deploy` | no | SCE Mesh §21 |
| `mesh/deploy-child-entry-shape` | `mesh-deploy` | `remove_fields` | SCE Mesh §21 |
| `mesh/deploy-child-generated-id` | `mesh-deploy` | no | SCE Mesh §21 |
| `mesh/deploy-child-partitioned` | `mesh-deploy` | no | SCE Mesh §21 |
| `mesh/deploy-child-pooled-parent` | `mesh-deploy` | no | SCE Mesh §21 |
| `mesh/deploy-child-undeclared` | `mesh-deploy` | no | SCE Mesh §21 |
| `mesh/deploy-child-unknown-invoke` | `mesh-deploy` | `replace_one_of` | SCE Mesh §21 |
| `mesh/deploy-child-unknown-parent` | `mesh-deploy` | `replace_one_of` | SCE Mesh §21 |
| `mesh/deploy-config-invalid` | `mesh-deploy` | no | ADR 0109 D12 |
| `mesh/deploy-config-missing` | `mesh-deploy` | no | ADR 0109 D12 |
| `mesh/deploy-config-unknown` | `mesh-deploy` | `replace_one_of` | ADR 0109 D12 |
| `mesh/deploy-cross-target-reply-not-supported` | `mesh-deploy` | no | SCE Mesh §14.6 |
| `mesh/deploy-delivery-conflict` | `mesh-deploy` | no | SCE Mesh §10.12 |
| `mesh/deploy-discovery-not-supported` | `mesh-deploy` | no | SCE Mesh §3.3 |
| `mesh/deploy-duplicate-machine` | `mesh-deploy` | no | SCE Mesh §14 |
| `mesh/deploy-invalid-auth-policy` | `mesh-deploy` | no | SCE Mesh §16.7 |
| `mesh/deploy-invalid-custom-tcp-socket` | `mesh-deploy` | no | SCE Mesh §16.8.3 |
| `mesh/deploy-invalid-dds-qos` | `mesh-deploy` | no | SCE Mesh §8.2 |
| `mesh/deploy-invalid-dedup-window` | `mesh-deploy` | no | SCE Mesh §10.5 |
| `mesh/deploy-invalid-instances` | `mesh-deploy` | no | ADR 0113 D7 |
| `mesh/deploy-invalid-journal` | `mesh-deploy` | no | ADR 0114 D4 |
| `mesh/deploy-invalid-liveliness` | `mesh-deploy` | no | SCE Mesh §16.7 |
| `mesh/deploy-invalid-members` | `mesh-deploy` | no | ADR 0113 D4 |
| `mesh/deploy-invalid-ordering-timings` | `mesh-deploy` | no | SCE Mesh §10.6 |
| `mesh/deploy-invalid-outbound-buffer` | `mesh-deploy` | no | SCE Mesh §10.10 |
| `mesh/deploy-invalid-receipt` | `mesh-deploy` | no | SCE Mesh §10.11 |
| `mesh/deploy-invalid-reply-from` | `mesh-deploy` | no | SCE Mesh §14.6 |
| `mesh/deploy-invalid-retry-policy` | `mesh-deploy` | no | SCE Mesh §16.7 |
| `mesh/deploy-invalid-server-response-deadline` | `mesh-deploy` | no | SCE Mesh §9.5 |
| `mesh/deploy-invalid-sessions` | `mesh-deploy` | no | SCE Mesh §14.4 |
| `mesh/deploy-invalid-store-binding` | `mesh-deploy` | no | ADR 0182 D1 |
| `mesh/deploy-invalid-subscribable` | `mesh-deploy` | no | ADR 0152 D1 |
| `mesh/deploy-parse` | `mesh-deploy` | no | SCE Mesh §14 |
| `mesh/deploy-partition-barrier-timeout-invalid` | `mesh-deploy` | no | SCE Mesh §14 |
| `mesh/deploy-partition-duplicate-name` | `mesh-deploy` | no | SCE Mesh §14 |
| `mesh/deploy-partition-empty` | `mesh-deploy` | no | SCE Mesh §14 |
| `mesh/deploy-partition-machine-not-listed` | `mesh-deploy` | no | SCE Mesh §14 |
| `mesh/deploy-partition-multi-device` | `mesh-deploy` | no | SCE Mesh §14 |
| `mesh/deploy-partition-name-not-identifier` | `mesh-deploy` | no | SCE Mesh §14 |
| `mesh/deploy-partition-partial-coverage-requires-default` | `mesh-deploy` | no | SCE Mesh §14 |
| `mesh/deploy-partition-pool-machine` | `mesh-deploy` | no | SCE Mesh §14 |
| `mesh/deploy-partition-synth-infix-collision` | `mesh-deploy` | no | SCE Mesh §14 |
| `mesh/deploy-partition-transport-binding-unsupported` | `mesh-deploy` | no | SCE Mesh §14 |
| `mesh/deploy-partition-uncovered-unit` | `mesh-deploy` | no | SCE Mesh §14 |
| `mesh/deploy-partition-unit-duplicate` | `mesh-deploy` | no | SCE Mesh §14 |
| `mesh/deploy-platform-class-os-mismatch` | `mesh-deploy` | no | SCE Mesh §14 |
| `mesh/deploy-pool-binding-field-not-supported` | `mesh-deploy` | `remove_fields` | SCE Mesh §14.4 |
| `mesh/deploy-pool-dispatch-without-member` | `mesh-deploy` | `remove_fields` | SCE Mesh §14.4 |
| `mesh/deploy-pool-empty-member-list` | `mesh-deploy` | no | SCE Mesh §14.4 |
| `mesh/deploy-pool-invalid-placeholder` | `mesh-deploy` | no | SCE Mesh §14.4 |
| `mesh/deploy-pool-missing-member-list` | `mesh-deploy` | no | SCE Mesh §14.4 |
| `mesh/deploy-pool-not-supported-by-transport` | `mesh-deploy` | no | SCE Mesh §14.4 |
| `mesh/deploy-read` | `mesh-deploy` | no |  |
| `mesh/deploy-receipt-without-persistence` | `mesh-deploy` | no | SCE Mesh §10.11 |
| `mesh/deploy-scxml-invoke-cross-device-transport` | `mesh-deploy` | no | SCE Mesh §9.6 L1393 |
| `mesh/deploy-scxml-invoke-target-conflict` | `mesh-deploy` | no | SCE Mesh §9.6 |
| `mesh/deploy-server-pool-not-supported` | `mesh-deploy` | `remove_fields` | SCE Mesh §14.4 |
| `mesh/deploy-sessions-key-not-in-request` | `mesh-deploy` | no | SCE Mesh §14.4 |
| `mesh/deploy-someip-liveness-service-id-overflow` | `mesh-deploy` | no | SCE Mesh §16.4 |
| `mesh/deploy-someip-liveness-service-id-pin-collision` | `mesh-deploy` | no | SCE Mesh §16.4 |
| `mesh/deploy-someip-liveness-service-id-pin-out-of-range` | `mesh-deploy` | no | SCE Mesh §16.4 |
| `mesh/deploy-someip-machine-liveness-service-id-overflow` | `mesh-deploy` | no | SCE Mesh §16.7 |
| `mesh/deploy-someip-machine-liveness-service-id-pin-collision` | `mesh-deploy` | no | SCE Mesh §16.7 |
| `mesh/deploy-someip-machine-liveness-service-id-pin-out-of-range` | `mesh-deploy` | no | SCE Mesh §16.7 |
| `mesh/deploy-someip-scxml-invoke-service-id-overflow` | `mesh-deploy` | no | SCE Mesh §9.6 |
| `mesh/deploy-someip-scxml-invoke-service-id-pin-collision` | `mesh-deploy` | no | SCE Mesh §9.6 |
| `mesh/deploy-someip-scxml-invoke-service-id-pin-out-of-range` | `mesh-deploy` | no | SCE Mesh §9.6 |
| `mesh/deploy-stage-pool-not-declared` | `mesh-deploy` | `replace_one_of` | SCE Protocol-Synthesis RFC §5.E |
| `mesh/deploy-stage-pool-transport-mismatch` | `mesh-deploy` | `remove_fields` | SCE Protocol-Synthesis RFC §5.E |
| `mesh/deploy-stage-pool-wrong-kind` | `mesh-deploy` | `replace_one_of` | SCE Protocol-Synthesis RFC §5.E |
| `mesh/deploy-subscribable-audience-not-open` | `mesh-deploy` | no | ADR 0152 D1 |
| `mesh/deploy-subscribable-not-durable` | `mesh-deploy` | no | ADR 0152 D9 |
| `mesh/deploy-subscribable-unsigned` | `mesh-deploy` | no | ADR 0152 D3 |
| `mesh/deploy-unknown-binding-field` | `mesh-deploy` | `replace_one_of` | SCE Mesh §14 |
| `mesh/deploy-unsupported-version` | `mesh-deploy` | `replace_one_of` | SCE Mesh §14 |
| `mesh/distributability-r1-shared-write` | `mesh-deploy` | no | SCE Mesh §16.3 |
| `mesh/distributability-r2-cross-region-transition` | `mesh-deploy` | no | SCE Mesh §16.3 |
| `mesh/event-schema-mismatch` | `mesh-deploy` | no |  |
| `mesh/external-ambiguous-event-group` | `mesh-external` | no |  |
| `mesh/external-conflicting-event-field-kinds` | `mesh-external` | no |  |
| `mesh/external-conflicting-event-schema` | `mesh-external` | no |  |
| `mesh/external-empty-event-entry` | `mesh-external` | no |  |
| `mesh/external-empty-event-group` | `mesh-external` | no |  |
| `mesh/external-named-reference-without-config` | `mesh-external` | no |  |
| `mesh/external-parse` | `mesh-external` | no |  |
| `mesh/external-read` | `mesh-external` | no |  |
| `mesh/external-reserved-someip-id-keys` | `mesh-external` | `remove_fields` |  |
| `mesh/external-someip-field-on-non-someip-transport` | `mesh-external` | `replace_with` |  |
| `mesh/external-unresolved-names` | `mesh-external` | no |  |
| `mesh/io` | `io` | no |  |
| `mesh/partition-barrier-timeout-without-root` | `mesh-deploy` | no | SCE Mesh §14 rule 12 |
| `mesh/partition-parallel-root-ambiguous` | `mesh-deploy` | no | SCE Mesh §14 rule 12 |
| `mesh/partition-parallel-root-non-host` | `mesh-deploy` | no | SCE Mesh §14 rule 12 |
| `mesh/partition-parallel-root-not-in-machines` | `mesh-deploy` | no | SCE Mesh §14 rule 12 |
| `mesh/partition-parallel-root-undesignated` | `mesh-deploy` | no | SCE Mesh §14 rule 12 |
| `mesh/partition-wire21-custom-tcp-unimplemented` | `mesh-deploy` | no | SCE Mesh §16.5 |
| `mesh/topology-absolute-source-path` | `mesh-topology` | no |  |
| `mesh/topology-binding-without-authenticator` | `mesh-topology` | `add_attribute` | SCE Mesh §14 |
| `mesh/topology-event-binding-unused` | `mesh-topology` | `remove_fields` | SCE Mesh §14 |
| `mesh/topology-invalid-binding-field` | `mesh-topology` | no | SCE Mesh §14 |
| `mesh/topology-machine-lifetime-subscription-unsupported` | `mesh-topology` | no | SCE Mesh §13 |
| `mesh/topology-machine-not-found` | `mesh-topology` | `replace_one_of` | SCE Mesh §14 |
| `mesh/topology-missing-binding-field` | `mesh-topology` | `add_attribute` | SCE Mesh §14 |
| `mesh/topology-open-machine-named-literally` | `mesh-topology` | no | ADR 0113 D2 |
| `mesh/topology-ordering-cannot-be-guaranteed` | `mesh-topology` | no | SCE Mesh §10.6 |
| `mesh/topology-pattern-capability-violation` | `mesh-topology` | no | SCE Mesh §9 |
| `mesh/topology-pool-param-name-missing` | `mesh-topology` | no | SCE Mesh §14.4 |
| `mesh/topology-receiver-not-declared` | `mesh-topology` | no | SCE Mesh §9 |
| `mesh/topology-receiver-source-parse` | `mesh-topology` | no |  |
| `mesh/topology-receiver-source-read` | `mesh-topology` | no |  |
| `mesh/topology-request-over-store-binding` | `mesh-topology` | no | ADR 0182 D5 |
| `mesh/topology-subscription-source-unbound` | `mesh-topology` | `replace_one_of` | SCE Mesh §13 |
| `mesh/topology-uncovered-events` | `mesh-topology` | no | SCE Mesh §9 |
| `mesh/topology-unresolved-targets` | `mesh-topology` | no | SCE Mesh §9 |
| `timer/slot-overflow` | `mesh-deploy` | no | SCE Protocol-Synthesis RFC §5.D |
| `view/parameterized-view-subscribed` | `mesh-codegen` | no | ADR 0194 D10 |

### 5.4 Formal

| Code | Stage | Fix? | Spec |
|---|---|---|---|
| `formal/allowlist` | `formal` | no | ADR 0169 D14 |
| `formal/derivation-narrowed` | `formal` | no | ADR 0169 D7 |
| `formal/declaration` | `formal` | no | ADR 0146 D1 |
| `formal/import-changed` | `formal` | no | ADR 0220 D4 |
| `formal/import-clash` | `formal` | no | ADR 0220 D4 |
| `formal/import-cycle` | `formal` | no | ADR 0220 D4 |
| `formal/import-undeclared` | `formal` | no | ADR 0220 D4 |
| `formal/import-unresolved` | `formal` | no | ADR 0220 D4 |
| `formal/discharge-mismatch` | `formal` | no | ADR 0169 D5 |
| `formal/discharge-unattested` | `formal` | no | ADR 0169 D6 |
| `formal/grandfather-grew` | `formal` | no | ADR 0169 D9 |
| `formal/grandfather-stale` | `formal` | no | ADR 0169 D9 |
| `formal/isolation` | `formal` | no | ADR 0115 D11 |
| `formal/no-paths` | `formal` | no | ADR 0156 D16 |
| `formal/obligation-undischarged` | `formal` | no | ADR 0169 D7 |
| `formal/no-translation` | `formal` | no | ADR 0115 D7 |
| `formal/proof-incomplete` | `formal` | no | ADR 0179 D4 |
| `formal/proof-unsound` | `formal` | no | ADR 0179 D4 |
| `formal/property-refused` | `formal` | no | ADR 0115 D15 |
| `formal/schedule-not-a-behaviour` | `formal` | no | ADR 0178 D7 |
| `formal/seam-harness-incomplete` | `formal` | no | ADR 0170 D5 |
| `formal/tool-out-of-memory` | `formal` | no | ADR 0146 D1 |
| `formal/tool-unavailable` | `formal` | no | ADR 0146 D1 |
| `formal/tool-undecided` | `formal` | no | ADR 0217 D3 |
| `formal/verdict` | `formal` | no | ADR 0146 D1 |

<!-- END GENERATED: code catalog -->

## 6. Exit codes

Exit status is a coarse routing signal; `code` is the finer one.
A non-zero exit with no NDJSON record is a contract violation.

That last sentence is a claim about *every* way this process can
end, including the ones no pipeline stage produces: an unparseable
command line and a query that matched nothing both leave through
here, and both carry a record. `1` and `20` are the two statuses
that exist for those, and the table below is the whole set — a
status outside it is a defect, not an undocumented convention.
Pinned by `sce-build/tests/exit_status_contract.rs`, which reads
this table and probes the real binary.

Two rows can name one code — an exact code and the `family/*` that
contains it. **The exact row wins.** Without that rule the table is
not a function from code to status, and a consumer branching on it
would have to guess; `cli/query-no-match` is the case that exists.

| Code | Meaning |
|---|---|
| `0` | Success. |
| `1` | `cli/query-no-match` — a well-formed query against a well-formed artifact that matched nothing. Not a failure of the run: the tool looked and the answer was "none". Separate from `20` so a build gate can assert "this state lowered to something" without a JSON parser. `test-profile/trace-text`, `test-profile/trace-test-case`, `test-profile/trace-port`, `test-profile/trace-type`, `test-profile/trace-value` — `check-trace` read the suite and the trace, and the trace does not fit the suite (docs/SCE_TTCN3_LANE.md §10.2): the same class of answer, the inputs read and the answer no, as `grep` and `diff` exit 1. `formal/declaration`, `formal/verdict` — a formal judge read its manifest and the tree it describes, and the answer is no: the manifest is not as the tree is, or a run answered otherwise than declared (docs/adr/0146, D1). `formal/isolation` — `sce-codegen formal isolation` read the commits of the ranges it was given, and one changes what a check says beside what the check judges, or names no reason for it (docs/adr/0115, D11). `formal/property-refused` — `sce-codegen formal properties` read a machine's properties, and a property says nothing it can be held to: an assumption about the machine itself, or a guarantee that reads nothing of the machine or holds though a part of it is made stronger (docs/adr/0115, D15). `formal/no-paths` — `sce-codegen formal paths` read a machine's documents, or a suite of its paths and the lanes' runs of it, and the answer is that no path runs: the selection came back empty, or a lane replayed none of the suite (docs/adr/0156, D16). `formal/proof-unsound`, `formal/proof-incomplete` — `sce-codegen formal theorems` read a theorem's modules, and a module takes a formula on trust (an `OMITTED` step, an `AXIOM`, or an `ASSUME` outside the theorem's assumptions module), or tlapm left an obligation unproved (docs/adr/0179, D4). `formal/schedule-not-a-behaviour` — `sce-codegen formal schedules` read a simulation host's schedules and the deployments they ran, and the door of a run is not a behaviour of the promise it is held to: a defect of the host, the generated world or the runtime (docs/adr/0178, D7). `formal/seam-harness-incomplete` — `sce-codegen formal seams` read the body of a seam, and before any harness runs it is refused, since a harness unwound to constant bounds would be no complete proof of it: it keeps state other than its fields, holds a loop of no constant bound, decides other than on a world call's result, calls outside its world, or is shared (docs/adr/0170, D5). `formal/allowlist` — `sce-codegen formal allowlist` read a downstream checkout at its pin, and a file is not what the allowlist accepts: a generated file whose bytes are not the pinned generator's, a seam's body that declares or calls what the generator did not write, a shared `static`, an exemption with no reason or new to the list, or a file in a language the checker does not read (docs/adr/0169, D13 and D14). `formal/import-*` — `sce-codegen formal models` (or `theorems`) read a models manifest's imports and the manifests they name, and the answer is no: an import resolves to no manifest the judge may read, takes a module its manifest does not declare, brings a name another module holds, leads back to a manifest on the way to it, or no longer gives the digest the manifest records (docs/adr/0220, D4). `forge/generated-output-changed` — a check (`--check`, `--assert-unchanged`) did the whole generation in memory, read the files on disk, and the answer is that some are not as the run leaves them: the inputs read and the answer no, as `diff` and `rustfmt --check` exit 1, its stdout empty and nothing written (docs/adr/0111, D6). |
| `1` | `cli/query-no-match` — a well-formed query against a well-formed artifact that matched nothing. Not a failure of the run: the tool looked and the answer was "none". Separate from `20` so a build gate can assert "this state lowered to something" without a JSON parser. `test-profile/trace-text`, `test-profile/trace-test-case`, `test-profile/trace-port`, `test-profile/trace-type`, `test-profile/trace-value` — `check-trace` read the suite and the trace, and the trace does not fit the suite (docs/SCE_TTCN3_LANE.md §10.2): the same class of answer, the inputs read and the answer no, as `grep` and `diff` exit 1. `formal/declaration`, `formal/verdict` — a formal judge read its manifest and the tree it describes, and the answer is no: the manifest is not as the tree is, or a run answered otherwise than declared (docs/adr/0146, D1). `formal/isolation` — `sce-codegen formal isolation` read the commits of the ranges it was given, and one changes what a check says beside what the check judges, or names no reason for it (docs/adr/0115, D11). `formal/property-refused` — `sce-codegen formal properties` read a machine's properties, and a property says nothing it can be held to: an assumption about the machine itself, or a guarantee that reads nothing of the machine or holds though a part of it is made stronger (docs/adr/0115, D15). `formal/no-paths` — `sce-codegen formal paths` read a machine's documents, or a suite of its paths and the lanes' runs of it, and the answer is that no path runs: the selection came back empty, or a lane replayed none of the suite (docs/adr/0156, D16). `formal/proof-unsound`, `formal/proof-incomplete` — `sce-codegen formal theorems` read a theorem's modules, and a module takes a formula on trust (an `OMITTED` step, an `AXIOM`, or an `ASSUME` outside the theorem's assumptions module), or tlapm left an obligation unproved (docs/adr/0179, D4). `formal/schedule-not-a-behaviour` — `sce-codegen formal schedules` read a simulation host's schedules and the deployments they ran, and the door of a run is not a behaviour of the promise it is held to: a defect of the host, the generated world or the runtime (docs/adr/0178, D7). `formal/seam-harness-incomplete` — `sce-codegen formal seams` read the body of a seam, and before any harness runs it is refused, since a harness unwound to constant bounds would be no complete proof of it: it keeps state other than its fields, holds a loop of no constant bound, decides other than on a world call's result, calls outside its world, or is shared (docs/adr/0170, D5). `formal/allowlist` — `sce-codegen formal allowlist` read a downstream checkout at its pin, and a file is not what the allowlist accepts: a generated file whose bytes are not the pinned generator's, a seam's body that declares or calls what the generator did not write, a shared `static`, an exemption with no reason or new to the list, or a file in a language the checker does not read (docs/adr/0169, D13 and D14). `formal/discharge-mismatch` — `sce-codegen formal discharges` read the hand-written manifests and the obligations the generator derives of the documents, and the two do not name one set: an obligation a person's proof or model discharges that no entry names, or an entry that discharges what is not derived, what the generator's own dischargers take, or that does not conclude (docs/adr/0169, D5). `forge/generated-output-changed` — a check (`--check`, `--assert-unchanged`) did the whole generation in memory, read the files on disk, and the answer is that some are not as the run leaves them: the inputs read and the answer no, as `diff` and `rustfmt --check` exit 1, its stdout empty and nothing written (docs/adr/0111, D6). |
| `1` | `cli/query-no-match` — a well-formed query against a well-formed artifact that matched nothing. Not a failure of the run: the tool looked and the answer was "none". Separate from `20` so a build gate can assert "this state lowered to something" without a JSON parser. `test-profile/trace-text`, `test-profile/trace-test-case`, `test-profile/trace-port`, `test-profile/trace-type`, `test-profile/trace-value` — `check-trace` read the suite and the trace, and the trace does not fit the suite (docs/SCE_TTCN3_LANE.md §10.2): the same class of answer, the inputs read and the answer no, as `grep` and `diff` exit 1. `formal/declaration`, `formal/verdict` — a formal judge read its manifest and the tree it describes, and the answer is no: the manifest is not as the tree is, or a run answered otherwise than declared (docs/adr/0146, D1). `formal/isolation` — `sce-codegen formal isolation` read the commits of the ranges it was given, and one changes what a check says beside what the check judges, or names no reason for it (docs/adr/0115, D11). `formal/property-refused` — `sce-codegen formal properties` read a machine's properties, and a property says nothing it can be held to: an assumption about the machine itself, or a guarantee that reads nothing of the machine or holds though a part of it is made stronger (docs/adr/0115, D15). `formal/no-paths` — `sce-codegen formal paths` read a machine's documents, or a suite of its paths and the lanes' runs of it, and the answer is that no path runs: the selection came back empty, or a lane replayed none of the suite (docs/adr/0156, D16). `formal/proof-unsound`, `formal/proof-incomplete` — `sce-codegen formal theorems` read a theorem's modules, and a module takes a formula on trust (an `OMITTED` step, an `AXIOM`, or an `ASSUME` outside the theorem's assumptions module), or tlapm left an obligation unproved (docs/adr/0179, D4). `formal/schedule-not-a-behaviour` — `sce-codegen formal schedules` read a simulation host's schedules and the deployments they ran, and the door of a run is not a behaviour of the promise it is held to: a defect of the host, the generated world or the runtime (docs/adr/0178, D7). `formal/seam-harness-incomplete` — `sce-codegen formal seams` read the body of a seam, and before any harness runs it is refused, since a harness unwound to constant bounds would be no complete proof of it: it keeps state other than its fields, holds a loop of no constant bound, decides other than on a world call's result, calls outside its world, or is shared (docs/adr/0170, D5). `formal/allowlist` — `sce-codegen formal allowlist` read a downstream checkout at its pin, and a file is not what the allowlist accepts: a generated file whose bytes are not the pinned generator's, a seam's body that declares or calls what the generator did not write, a shared `static`, an exemption with no reason or new to the list, or a file in a language the checker does not read (docs/adr/0169, D13 and D14). `formal/discharge-mismatch` — `sce-codegen formal discharges` read the hand-written manifests and the obligations the generator derives of the documents, and the two do not name one set: an obligation a person's proof or model discharges that no entry names, or an entry that discharges what is not derived, what the generator's own dischargers take, or that does not conclude (docs/adr/0169, D5). `formal/grandfather-grew`, `formal/grandfather-stale` — a judge read the grandfather list, its base's and the obligations derived, and the list holds an entry its base's does not outside the commit that introduces its kind, or one whose obligation passes now, is derived no more or is of another kind (docs/adr/0169, D9). `forge/generated-output-changed` — a check (`--check`, `--assert-unchanged`) did the whole generation in memory, read the files on disk, and the answer is that some are not as the run leaves them: the inputs read and the answer no, as `diff` and `rustfmt --check` exit 1, its stdout empty and nothing written (docs/adr/0111, D6). |
| `1` | `cli/query-no-match` — a well-formed query against a well-formed artifact that matched nothing. Not a failure of the run: the tool looked and the answer was "none". Separate from `20` so a build gate can assert "this state lowered to something" without a JSON parser. `test-profile/trace-text`, `test-profile/trace-test-case`, `test-profile/trace-port`, `test-profile/trace-type`, `test-profile/trace-value` — `check-trace` read the suite and the trace, and the trace does not fit the suite (docs/SCE_TTCN3_LANE.md §10.2): the same class of answer, the inputs read and the answer no, as `grep` and `diff` exit 1. `formal/declaration`, `formal/verdict` — a formal judge read its manifest and the tree it describes, and the answer is no: the manifest is not as the tree is, or a run answered otherwise than declared (docs/adr/0146, D1). `formal/isolation` — `sce-codegen formal isolation` read the commits of the ranges it was given, and one changes what a check says beside what the check judges, or names no reason for it (docs/adr/0115, D11). `formal/property-refused` — `sce-codegen formal properties` read a machine's properties, and a property says nothing it can be held to: an assumption about the machine itself, or a guarantee that reads nothing of the machine or holds though a part of it is made stronger (docs/adr/0115, D15). `formal/no-paths` — `sce-codegen formal paths` read a machine's documents, or a suite of its paths and the lanes' runs of it, and the answer is that no path runs: the selection came back empty, or a lane replayed none of the suite (docs/adr/0156, D16). `formal/proof-unsound`, `formal/proof-incomplete` — `sce-codegen formal theorems` read a theorem's modules, and a module takes a formula on trust (an `OMITTED` step, an `AXIOM`, or an `ASSUME` outside the theorem's assumptions module), or tlapm left an obligation unproved (docs/adr/0179, D4). `formal/schedule-not-a-behaviour` — `sce-codegen formal schedules` read a simulation host's schedules and the deployments they ran, and the door of a run is not a behaviour of the promise it is held to: a defect of the host, the generated world or the runtime (docs/adr/0178, D7). `formal/seam-harness-incomplete` — `sce-codegen formal seams` read the body of a seam, and before any harness runs it is refused, since a harness unwound to constant bounds would be no complete proof of it: it keeps state other than its fields, holds a loop of no constant bound, decides other than on a world call's result, calls outside its world, or is shared (docs/adr/0170, D5). `formal/allowlist` — `sce-codegen formal allowlist` read a downstream checkout at its pin, and a file is not what the allowlist accepts: a generated file whose bytes are not the pinned generator's, a seam's body that declares or calls what the generator did not write, a shared `static`, an exemption with no reason or new to the list, or a file in a language the checker does not read (docs/adr/0169, D13 and D14). `formal/discharge-mismatch` — `sce-codegen formal discharges` read the hand-written manifests and the obligations the generator derives of the documents, and the two do not name one set: an obligation a person's proof or model discharges that no entry names, or an entry that discharges what is not derived, what the generator's own dischargers take, or that does not conclude (docs/adr/0169, D5). `formal/grandfather-grew`, `formal/grandfather-stale` — a judge read the grandfather list, its base's and the obligations derived, and the list holds an entry its base's does not outside the commit that introduces its kind, or one whose obligation passes now, is derived no more or is of another kind (docs/adr/0169, D9). `formal/discharge-unattested` — a judge read a record of the integrator's namespace of the discharge cache that no executor of the integrator attests: signed by a key `docs/formal/executors.json` does not name, or with a signature that does not verify (docs/adr/0169, D6). `forge/generated-output-changed` — a check (`--check`, `--assert-unchanged`) did the whole generation in memory, read the files on disk, and the answer is that some are not as the run leaves them: the inputs read and the answer no, as `diff` and `rustfmt --check` exit 1, its stdout empty and nothing written (docs/adr/0111, D6). |
| `1` | `cli/query-no-match` — a well-formed query against a well-formed artifact that matched nothing. Not a failure of the run: the tool looked and the answer was "none". Separate from `20` so a build gate can assert "this state lowered to something" without a JSON parser. `test-profile/trace-text`, `test-profile/trace-test-case`, `test-profile/trace-port`, `test-profile/trace-type`, `test-profile/trace-value` — `check-trace` read the suite and the trace, and the trace does not fit the suite (docs/SCE_TTCN3_LANE.md §10.2): the same class of answer, the inputs read and the answer no, as `grep` and `diff` exit 1. `formal/declaration`, `formal/verdict` — a formal judge read its manifest and the tree it describes, and the answer is no: the manifest is not as the tree is, or a run answered otherwise than declared (docs/adr/0146, D1). `formal/isolation` — `sce-codegen formal isolation` read the commits of the ranges it was given, and one changes what a check says beside what the check judges, or names no reason for it (docs/adr/0115, D11). `formal/property-refused` — `sce-codegen formal properties` read a machine's properties, and a property says nothing it can be held to: an assumption about the machine itself, or a guarantee that reads nothing of the machine or holds though a part of it is made stronger (docs/adr/0115, D15). `formal/no-paths` — `sce-codegen formal paths` read a machine's documents, or a suite of its paths and the lanes' runs of it, and the answer is that no path runs: the selection came back empty, or a lane replayed none of the suite (docs/adr/0156, D16). `formal/proof-unsound`, `formal/proof-incomplete` — `sce-codegen formal theorems` read a theorem's modules, and a module takes a formula on trust (an `OMITTED` step, an `AXIOM`, or an `ASSUME` outside the theorem's assumptions module), or tlapm left an obligation unproved (docs/adr/0179, D4). `formal/schedule-not-a-behaviour` — `sce-codegen formal schedules` read a simulation host's schedules and the deployments they ran, and the door of a run is not a behaviour of the promise it is held to: a defect of the host, the generated world or the runtime (docs/adr/0178, D7). `formal/seam-harness-incomplete` — `sce-codegen formal seams` read the body of a seam, and before any harness runs it is refused, since a harness unwound to constant bounds would be no complete proof of it: it keeps state other than its fields, holds a loop of no constant bound, decides other than on a world call's result, calls outside its world, or is shared (docs/adr/0170, D5). `formal/allowlist` — `sce-codegen formal allowlist` read a downstream checkout at its pin, and a file is not what the allowlist accepts: a generated file whose bytes are not the pinned generator's, a seam's body that declares or calls what the generator did not write, a shared `static`, an exemption with no reason or new to the list, or a file in a language the checker does not read (docs/adr/0169, D13 and D14). `formal/discharge-mismatch` — `sce-codegen formal discharges` read the hand-written manifests and the obligations the generator derives of the documents, and the two do not name one set: an obligation a person's proof or model discharges that no entry names, or an entry that discharges what is not derived, what the generator's own dischargers take, or that does not conclude (docs/adr/0169, D5). `formal/grandfather-grew`, `formal/grandfather-stale` — a judge read the grandfather list, its base's and the obligations derived, and the list holds an entry its base's does not outside the commit that introduces its kind, or one whose obligation passes now, is derived no more or is of another kind (docs/adr/0169, D9). `formal/discharge-unattested` — a judge read a record of the integrator's namespace of the discharge cache that no executor of the integrator attests: signed by a key `docs/formal/executors.json` does not name, or with a signature that does not verify (docs/adr/0169, D6). `formal/derivation-narrowed`, `formal/obligation-undischarged` — a judgment read the obligations the candidate's generator derives, the manifest the base's generator wrote of the same documents and the integrator's records, and an obligation the base derived is derived no more with no commit that changes the deriver alone and gives its reason, or an obligation that is not grandfathered has no passing discharge attested under its key (docs/adr/0169, D7). `forge/generated-output-changed` — a check (`--check`, `--assert-unchanged`) did the whole generation in memory, read the files on disk, and the answer is that some are not as the run leaves them: the inputs read and the answer no, as `diff` and `rustfmt --check` exit 1, its stdout empty and nothing written (docs/adr/0111, D6). |
| `2` | `xml/*` |
| `3` | `validation/*` |
| `4` | `expression/*` |
| `5` | `import/*` |
| `6` | `manifest/*` |
| `7` | `generate/*`, and `formal/no-translation` — `sce-codegen model` read a document that carries a construct with no translation into its model over Appendix D, and wrote no model (docs/adr/0115, D7): the class of a generator's refusal of a construct it does not lower. |
| `8` | `io/filesystem` (forge I/O) |
| `10` | `mesh/deploy-*` |
| `11` | `mesh/topology-*` |
| `12` | `mesh/codegen-*` |
| `13` | `mesh/io` |
| `14` | `mesh/external-*` |
| `15` | `formal/tool-*` — a formal judge could not run: a pinned tool or its runtime is missing, or is not the one pinned, or TLC cannot read a model that writes a literal past its integers (`formal/tool-unavailable`; docs/adr/0156, D17), or ran out of the memory the judge gave it (`formal/tool-out-of-memory`; the judge is given more with `--memory`, a Java tool as its heap and the memory off it, Apalache as its heap alone, tlapm as a bound on each process) (docs/adr/0146, D1; docs/adr/0179, D5), or a clock ended it before it decided: the judge's wall-clock guard ended a run of tlapm, or a clock of tlapm's own ended a back end on an obligation no count of work bounds (`formal/tool-undecided`; docs/adr/0217, D3). No verdict about the manifest. |
| `20` | `cli/*` (CLI-boundary errors), including `cli/usage` — the command line itself did not parse |

## 7. Determinism guarantees

- **No timestamps, no wall-clock**, no PIDs, no absolute paths other
  than those the user passed in.
- **No ANSI / color escapes** in JSON mode — ever.
- **Field order** within a record is fixed: `v`, `id`, `generator`,
  `code`, `stage`, `spec`, `message`, `location`, `expanded_from`,
  `related`, `expected`, `actual`, `fix`, `spec_provenance`,
  `question_kind`.
- **One record per line.** A record never contains a raw `\n`.
  Consumers may split stderr on `\n` without a JSON parser lookahead.
- **`id` stability**: rewording a `thiserror` `#[error]` template
  does not shift `id`. Only changing the hashed semantic fields
  (code, stage, file, key_fragments) does — and those fields are
  producer-independent by [§2.1.1](#211-key-fragments-and-the-id-namespace),
  so the same document yields the same id whichever producer read it.

## 8. Evolution policy

**Additive-only at v1**:

- Adding a new `code` ✔ (consumers must treat unknown codes as "unknown;
  inspect `stage` for routing, fall back to `exit_code` family").
- Adding a new `Fix` variant ✔ (consumers must ignore unknown `kind`).
- Adding a new optional field ✔ (consumers must ignore unknown keys).
- Adding a new `Stage` variant ✔ (unknown stage → inspect `code` prefix).

**Requires `v` bump**:

- Renaming or removing any code, stage, or Fix variant.
- Changing the semantics of an existing field.
- Making a previously-optional field required or vice versa.
- Changing `id` hash inputs or algorithm (including FNV → successor).

When `v` bumps, the previous format stays available for at least one
minor release behind a compatibility flag.

### 8.1 Stability

Schema `v1` is currently marked `pre-release`. While `pre-release`,
non-additive shape changes are permitted without a `v` bump —
downstream consumers should pin to a specific commit rather than rely
on `v1` stability. Every record names the generator that produced it in
`generator` ([§2.1](#21-field-semantics)), as the digest of its sources,
so a consumer can check a payload against the commit it pinned (the build
of that commit reports the same digest) instead of assuming they match;
without that field the instruction in this paragraph would be one a
consumer had no way to act on, since a rejected run writes no manifest
to read the generator from. The flip to `stable` is a deliberate editorial act,
not an automated threshold: a maintainer decides the schema has
settled (e.g. an external consumer has committed to the format, or
the surface has been stable long enough that further churn is
unlikely) and lands a single commit that updates both `SCHEMA_STATUS`
and the schema file's `x-sce-schema-status`. Once `stable`, §8's
evolution rules apply strictly — any non-additive change requires a
`v2` schema coexisting with `v1` for at least one minor release
cycle.

The current status is encoded in `SCHEMA_STATUS` at
`sce-build/src/forge/diagnostic.rs` and emitted as `x-sce-schema-status`
at the top of `schemas/sce-diagnostic.v1.schema.json`, so downstream
consumers can read the signal without linking the crate. The
`schema_file_declares_status` test asserts the two agree; any change
to the const must update the schema file (or vice versa) in the same
commit.

This surface is one row in the cross-surface stability registry
`SCE_WIRE_CONTRACTS.md`, which states the shared `pre-release` policy
and flip-to-`stable` procedure for every wire surface.

## 9. Reference implementation

- Trait: `sce_build::forge::diagnostic::ToDiagnostics`
- Record: `sce_build::forge::diagnostic::Diagnostic`
- JSON Schema: `schemas/sce-diagnostic.v1.schema.json` — draft-07
  validator input for consumers that do not link the sce-build
  library. Drift is caught by
  `json_schema_enums_match_rust_source_of_truth` in
  `sce-build/src/forge/diagnostic.rs`: the test reads the schema at
  compile time (via `include_str!`) and asserts that `properties.code.enum`
  and `properties.stage.enum` match `DiagnosticCode::as_str` and
  `Stage::as_str` in source order.
- Spec anchors: `DiagnosticCode::spec_anchor` in
  `sce-build/src/forge/diagnostic.rs` maps each code to the
  authoritative section. Emission sites route through the method;
  the per-code table here is the documented counterpart.
- Goldens: `sce-build/src/forge/diagnostic.rs` →
  `diagnostic_goldens_are_byte_stable` test.
- Non-overlap invariant: `sce-build/src/forge/diagnostic.rs` →
  `non_overlap_class`, `fix_carries_candidates_emitters_obey_non_overlap`,
  `expected_is_metadata_emitters_obey_non_overlap`. The classification
  `match` is exhaustive over `DiagnosticCode`, so adding a new code
  fails the build until the author places it in one of the three
  buckets — the contract cannot drift from the implementation.
- CLI integration: `sce-build/tests/error_format_json.rs` (forge/CLI
  boundary) and `sce-build/tests/mesh_error_format_json.rs` (mesh
  codegen via `--deploy`).
- Emitter: `sce-build/src/cli/mod.rs` →
  `ErrorFormat::emit_and_exit` and `cli_exit`.
- Flag naming rationale: `docs/adr/0001-error-format-flag-naming.md`
  documents the alternatives considered for the `--error-format`
  flag and the reason the current spelling is compatible with future
  wire shapes (SARIF, protobuf).

## 10. Stdout manifest

On success, `sce-codegen generate`, `sce-codegen check` and
`sce-codegen orchestrate` each write exactly one JSON line to stdout —
nothing more, nothing less. The wire schema is
`schemas/sce-manifest.v1.schema.json`; the surface's stability status
is registered in `SCE_WIRE_CONTRACTS.md`. The shape is:

```json
{
  "v": 1,
  "kind": "generate",
  "generator": "6c1e0b7a9f2d4c58e3a1b0d9c7f6e5a4b3c2d1e0f9a8b7c6d5e4f3a2b1c0d9e8",
  "artifacts": [
    {"path": "/abs/path/foo_sm.rs"}
  ],
  "needs_script_engine": true,
  "needs_event_scheduler": true,
  "script_engine_causes": [
    {"kind": "transition-guard", "state": "idle",
     "location": {"file": "m.scxml", "line": 7, "col": 5}},
    {"kind": "datamodel-variable-init", "var": "retry",
     "location": {"file": "m.scxml", "line": 5, "col": 15}}
  ],
  "rejected": {"spec": "W3C SCXML 5.8", "name": "untestable_doc"},
  "deploy": {"static_analyzer": "coverity"}
}
```

### 10.1 Fields

| Field | Type | Semantics |
|---|---|---|
| `v` | integer | Schema version. Currently `1`. Bumped under the same policy as the error contract ([§8](#8-evolution-policy)). |
| `kind` | string | Which subcommand produced this manifest. Consumers branch on this before deserialising into a subcommand-specific shape. `"generate"` or `"check"`; the enumeration is `ManifestKind` and the schema's `kind.enum` is pinned to it. |
| `generator` | string | Digest of the sources of the `sce-codegen` build that produced these artifacts (64 lowercase hex digits), or `"unavailable"` when the build could not read its sources (vendored crate, release tarball). The crate version is frozen pre-1.0 and identifies nothing, so this is the field to record when attributing a committed artifact to a generator — reading it here costs no extra invocation and replaces a hand-maintained version sidecar. Identifies the sources the generator was compiled from, uncommitted edits included: two builds of the same sources report the same value whatever commit they were made at. `sce-codegen verify-generator --root <checkout>` says whether a checkout holds those sources. Also available as `sce-codegen --version`. |
| `document_kind` | optional object `{name, declared, basis_recorded}` | Which kind the run read its one document as: `name` is the `sce:kind` spelling of the kind it compiled, `declared` is `false` exactly when the root carries no `sce:kind` and the document was read as a statechart by default (SCE_FORGE.md §3.2), and `basis_recorded` is whether the root states why the document is that kind in a `<sce:kind-basis>` (docs/SCE_ACCEPTED_SUBSET.md §2.10.1). Published because the default is silent — a well-formed statechart produces no diagnostic, so an author who meant a forge kind and forgot the attribute, or wrote it outside the SCE namespace, received an acceptance about a different kind with nothing on it saying so. Present on a single-document `generate` or `check`; a document set holds several kinds and omits it, and so does `generate --with-imports`, whose run is the set of documents it reached. |
| `artifacts` | array of `{path}` objects | Absolute path of every file written during the run, in emission order. Entries are objects (not bare strings) so the schema can grow additively — future fields (`size`, `hash`, `artifact_kind`) must extend the object without a `v` bump. |
| `needs_script_engine` | bool | Whether the compiled machine embeds ECMAScript requiring a runtime engine. |
| `needs_event_scheduler` | bool | Which driving entry point the machine requires of its host: `true` means the runtime's `tick()`, `false` means `step()` is enough. `tick()` drains the delayed-send scheduler **and** ticks invoked child sessions; `step()` does neither. A machine carrying a `<send delay>` / `<cancel>`, or a session-bearing `<invoke>`, driven by `step()` alone loses those events with no error and no diagnostic — the symptom is events that never arrive, which is why the answer is published rather than left to be read off the runtime's source. Always present, so `false` is an answer rather than an absent field. |
| `runtime_requires` | optional array of strings, each `"lua"` \| `"dom"` \| `"http"` \| `"clock"` \| `"log"` \| `"real"` \| `"ownership"` | **What the machines this run wrote need linked beside them** that the header-only contracts of their runtime do not provide: `lua` the Lua 5.4 state the data model is evaluated in, `dom` the Lua binding of the XML DOM, `http` the BasicHTTP client, `clock` the link-time clock `_sce_clock_now_ms` delayed sends are measured by, `log` the seams `_sce_log_write` and `_sce_log_real` a `<log>` and the runtime's diagnostics are written through (docs/adr/0110; the last three implemented by a platform tier of the runtime, or by the host), `real` the seams `_sce_real_text` and `_sce_real_read` a real number is written as text and read out of text through (implemented by the runtime's text unit, or by the host), `ownership` the seam `_sce_ownership_trap` a machine that takes a sample through `<sce:on-sample>` reports a violation of the borrow to (`sce/sample.h`, docs/adr/0110 D2; implemented by a platform tier, or by the host). The set the backend decided while rendering the machines (`RuntimeRequirement`, `sce-build/src/generator.rs`), listed in that order, each named once; every generated file includes a requirement's interface exactly when the set names it. `needs_script_engine` and `needs_event_scheduler` do not answer this: neither says whether the DOM binding or the HTTP client is linked, and the scheduler flag says how the machine is driven, not that it reads the clock. `sce-codegen --plan --plan-requires` states the same set to a build that asks before generating, and `backends/c/runtime/CMakeLists.txt` maps each name to the library that implements it (`sce_c_link_runtime`, ARCHITECTURE.md "What a machine links"). Present exactly when a `generate` or `orchestrate` run has one target language whose backend states its machines' requirements, which today is C11, and then present even when empty: `[]` means the machines link nothing but the header-only runtime. Absent for every other backend, which links its engine through libraries a build names for every machine, and on `check`, which writes no machine and may span backends. |
| `needs_mesh_router` | optional bool | Whether the host must register a Mesh router — the Event I/O Processor `sce:mesh` (SCE_MESH.md §mesh-18) — before it runs the machine. `true` when the document sends to a Mesh peer (a static `<send target="#peer">`) or requests one (`<invoke type="sce:mesh-rpc">`, which the same router serves through its `sce:mesh-rpc` door) and the run targeted a backend whose Mesh traffic the host serves: every backend but C++, whose core routes it through its own transport router. Unregistered, such a send or request raises `error.execution` as any host processor without a handler does (§scxml-6.2.5), so the need is published here rather than found at the first send. Present on a single-backend run; omitted on a multi-backend `check`, whose answer is per-backend. |
| `child_mesh_routers` | optional array of objects | The `<invoke type="scxml">` sites whose child needs a Mesh router of its own (SCE_MESH.md, Child Sessions in Mesh; docs/adr/0043): the child sends to a peer or requests one, or starts a child that does. Each is `{invoke, documents, children?}`: the invoke's `id`, the stem of each document the site may start (the `src`'s, `""` for a child written inline, each candidate's for a hybrid `<invoke>`), and the child's own such sites, which the router answered for the child must answer in turn. The machine asks its host's factory of children's routers (`register_child_mesh_routers` and its spellings) each time such a site starts a child, with the id and the stem; a host that answers none leaves the child's peer sends to raise `error.execution` in the child. Present on a single-backend run of one statechart with such a site; omitted (not `[]`) otherwise. |
| `needs_parent` | optional bool | Whether the machine sends to its parent session (`<send target="#_parent">`) and so can only run as a child: started on its own, every such send raises `error.communication` (§scxml-6.2.4). The document is valid SCXML and builds; whether a parent exists is a fact about the deployment, so a single-document run publishes the need rather than judging it. The same fact is compiled into the generated machine, where a host that would rather not start such a machine as a root asks for it: a root-start query on every engine (`root_start_refusal` / `rootStartRefusal` / `RootStartRefusal`, and `<name>_root_start_refusal()` in C11) answers the refusal, and the checked start beside it (`initialize_as_root` and its spellings) refuses and starts nothing. The plain start is unchanged, so the refusal is opt-in. The checked start refuses for a second reason too, after this one: a machine whose script session cannot be established ([§11](#11-a-script-session-that-cannot-be-established)), which the plain start refuses as well (Rust's and C++'s `RootStartRefusal::ScriptSession`, beside `NeedsParent`; Go's `RootStartScriptSession`, beside `RootStartNeedsParent`; Kotlin's `RootStartRefusal.ScriptSession`, beside `RootStartRefusal.NeedsParent`; Python's `RootStartRefusal.ScriptSession`, beside `RootStartRefusal.NEEDS_PARENT`; the other engines as docs/adr/0096 lands them). Present exactly when the run is one statechart document; a document-set run omits it, because its answer depends on who invokes whom and is not the union of its documents'. |
| `parent_sends` | optional array of objects | **Which** sites made `needs_parent` true: `{event?, state, decisions?, location?}` per literal `<send target="#_parent">`, in the order written; `event` is absent where the site uses `eventexpr`. `decisions` lists the ids of the open questions (`sce:unresolved`) marked on the site itself, in the order written: the draft wrote `#_parent` because a send needs a target, and the owner has not said who the caller is. A value chosen without an answer (`sce:assumed`) is applied and is not one, so it lists nothing; the field is omitted (not `[]`) where no question is open. A consumer that plays the design reads it to say an example is blocked by that decision and not that the machine had no parent. Present exactly when `needs_parent` is `true`; omitted (not `[]`) otherwise. A `targetexpr` resolves at runtime and is not a site. |
| `computed_routes` | optional array of objects | The sibling list for the sends `parent_sends` leaves out: **every `<send>` that writes a `typeexpr` or a `targetexpr`**, whose destination is decided by the datamodel when it runs. `{event?, state, location?, reads?, decisions?}` per site, in the order written; `event` is absent where the site uses `eventexpr`. `reads` lists the document's declared data items the route expressions name, in the order first written (found by the ECMAScript lexer, so a name after a `.` is a property and not an item; a route that goes through a function or `_event` data is not traced further). `decisions` lists the ids of the open questions (`sce:unresolved`) marked on the send itself or on any data item in `reads`, each once; a value chosen without an answer (`sce:assumed`) is not one. `reads` and `decisions` are omitted (not `[]`) where empty. A consumer that plays the design reads it to say a run that failed at such a site is blocked by that decision and not that the design is wrong: the draft wrote `targetexpr="callerTarget"` because a send needs a target, and the owner has not said who the caller is. Omitted (not `[]`) where the document has no computed route. |
| `unresolved` | optional array of objects | Every `sce:unresolved` / `sce:assumed` marker of the document the run read, statechart or forge kind: the records `sce-codegen unresolved` prints (`{node_path, node_type, action_type?, kind, id, reason?, candidates?, location?, house_rule?}`), in the same order and built by the same reader. `house_rule` is `true` on an `sce:assumed` whose id is a house rule of the authoring profile the run was given, and absent otherwise and from every run given no profile. A marker blocks only `--strict-unresolved`, so a run over a document with an open question succeeds; this is where its result says so. On a document-set run, the markers of every member — statecharts first, then forge documents, each in input order — each record naming the file it was written in in `location`. Omitted (not `[]`) when there are none. |
| `open` | optional array of objects | What the run still leaves to a person: `{kind, message}` for an open question, a value chosen without the specification, the places that apply a house rule of the run's authoring profile (`house-rule`: the owner's standing answer, cited by its id in `sce:assumed`, said apart from a value chosen without one and counted per rule), an event-schema import the statechart does not hold itself to (`interface`), an event the machine sends itself with no target that a caller can send too (`self-delivered`, W3C SCXML 6.2.4: the external queue), a parent the machine needs (`sends to #_parent`), a processor the host must serve — the sentences built once from `unresolved`, the statechart's imports and closed declaration, `parent_sends` and `host_processor_causes` (`sce-build/src/open_matters.rs`), in that order. `interface` is said only of a statechart that imports at least one event-schema and does not declare `sce:interface="closed"` (docs/SCE_ACCEPTED_SUBSET.md §2.16): the default interface is open and a statechart with no schema says nothing, but schemas written to describe the boundary and no declaration holding the statechart to them is a mismatch worth a line. `accepted` means the product found nothing to refuse, not that the design is finished. The acceptance report prints the same sentences at the top of its block B and the acceptance record keeps them. Omitted (not `[]`) when there are none. A document-set run reports the open questions, assumed values and open interfaces of its members, and not a parent or a host processor: those stay one document's answer, since the union would name a parent none of the members may lack. |
| `profile` | optional object `{name?, sha256, judged, guidance?, house_rules?}` | The authoring profile the run was given (`--profile`, `docs/SCE_ACCEPTED_SUBSET.md` §2.17) and how many documents it judged: `name` is the profile's own label when it has one (a label, not identity), `sha256` is the digest of the profile file's bytes (its identity, and what an acceptance record pins), `judged` is the number of documents of the run the profile was applied to: the ones it asks something of (a statechart when some setting reaches statecharts, a forge document when some setting reaches its kind), so a profile of house rules and guidance alone gives `0`, `guidance` is how many instructions the profile handed to whoever writes the document, none of which anything checks (omitted when it handed none, so `accepted` under a profile with guidance is not read as though the guidance had been held to), `house_rules` is `{held, cited}`: the rules the profile holds and how many DISTINCT of them this run's documents cite with `sce:assumed` (a rule applied at three places is one; a marker naming an id the profile does not hold is none). Omitted when the profile holds no rule. It is here because the product cannot see a rule applied WITHOUT its citation: a draft that applied every rule and cited none reads, in the rest of the manifest, as one that applied none, and the acceptance record then names no applied rule. `cited` is an explicit `0`, not a field left out. Omitted when no profile was given, so a run held to none is not mistaken for one that passed; `0` says a profile was given and nothing in the run was a document it reaches. A run that fails the profile emits no manifest — its findings, `profile/*` records, are the answer. |
| `script_engine_causes` | optional array of objects | **Why** `needs_script_engine` is `true` — one record per construct that forced the engine in. Present exactly when the flag is `true`; omitted (not `[]`) otherwise, so a pure-static manifest carries no new bytes. See [§10.4](#104-script-engine-causes). |
| `host_duties` | optional array of objects | **What the machine depends on its host performing** (`docs/adr/0038`): one `{machine, action, state, on, released_by?}` per site that states a `<sce:action>` of `effect="duty"`, in the order of the sorted states and, within a state, `entry`, `exit`, `initial`, `history-default`, then its transitions. `machine` is the document's stem, so a document-set run's records are told apart; `on` is the position (`entry`, `exit`, `transition`, `initial` or `history-default`; consumers must tolerate values added later); `released_by` names the action that gives the duty back, when the document names one. A notice is not listed. Omitted (not `[]`) when the machine states no duty. Published and not enforced: a consumer that wires a host decides whether to gate on it. |
| `script_engine_language` | optional string, `"lua"` \| `"ecmascript"` | **Which kind** of engine the host must supply. Present when `needs_script_engine` is `true` **and** the run targeted a single backend; absent on a multi-backend run, because `check` sweeps every language and the answer is per-backend. Rust, Go, Python and C11 receive expressions SCE lowered to Lua at generation time. C++ and Kotlin receive the author's ECMAScript source and hand it to the injected engine as it stands, so their engine must evaluate ECMAScript — and both default to one (`SCE_SCRIPT_ENGINE=quickjs`, `W3CTestBase.DEFAULT_ENGINE=rhino`). Until 2026-08-27 this field was the constant `"lua"` for every target, so a C++ or Kotlin host obeying it built the wrong engine; `docs/SCE_LUA_TRANSLATION_SEAM.md` carries the per-backend table and `sce-build/tests/script_engine_language_parity.rs` holds the value to what the artifact actually carries. |
| `holder` | optional object | The object a transform keeps its `previous()` values in, by the names the target backend gave it: `holder` (its type), `outputs` (the record one activation returns), `new`, `reset`, `update`, and — only when a field read through `previous()` is also `sce:retain` — `restored`, which starts the holder from the values the host stored. Present exactly when `generate` emitted one; omitted otherwise, and never on `check`, which sweeps backends whose names differ. A transform is pure functions unless an output reads a field through `previous()`, and then the host must drive it through the holder — construct one, call `update` once per activation — because only the holder keeps what the next activation reads. Which of the two a document is follows from its content, not its `sce:kind`, so a host cannot tell without this. Decided by `forge::generator::transform_holder`, the call the generator itself makes (`docs/SCE_ACCEPTED_SUBSET.md` §3.4.1). |
| `unreadable_variables` | optional array of objects | The typed `<data>` declarations the run emitted **no typed reader** for, each `{var, reason}` plus `language`, `spelling`, `with` and `location` where they apply. Omitted when every typed declaration got one. A reader that is not there looks, from the host's side, like one the generator forgot, so the absence carries its cause: `type-disagreement`, `not-an-expression` (a `json` reader names the variable in an expression), or a spelling some backend cannot use — `keyword` (no escape reaches it: C++, Rust `self`/`Self`/`super`/`crate`, or a C library macro or implementation-reserved name a C++ translation unit expands, such as `EOF` or `__LINE__`), `not-an-identifier`, `member-collision` (the generated type already carries the name), `duplicate-spelling` (another variable folds to it). Where a language can escape a keyword it does — Rust `r#`, Kotlin backticks, a trailing `_` in Python — and the reader exists. Existence is decided once for every backend by `sce-build/src/reader_names.rs`, so a reader never exists in one backend's output and not another's; `reason` is an open discriminator. |
| `rejected` | optional object | Present only when the input triggered a W3C-spec rejection (currently `W3C SCXML 5.8`, "untestable manifest") and stub files were written in place of generated code. Absence means clean generation. Fields: `spec` (e.g. `"W3C SCXML 5.8"`) and `name` (the document's `name` attribute). |
| `rejected_documents` | optional array of objects | `generate --with-imports` only: every document of the run that a W3C-spec rule rejected, in the order the run generated them, each `{document, spec, name}` — `document` the document as the run generated it, `spec` and `name` as in `rejected`. Omitted when none was rejected, and on a run of one document, which says it in `rejected`. |
| `deploy` | optional object | Declarations read out of `--deploy` that SCE records without acting on. Omitted whole when the run had no deploy or the deploy declared none of them, so a deploy-unaware manifest carries no new bytes. See [§10.5](#105-deploy-declarations). |
| `formatter` | optional object `{tool, version}` | The external formatter that shaped the emitted artefacts, as the run resolved it — e.g. `{"tool":"clang-format","version":"19.1.1"}`. A formatter is an input of the bytes like the generator, so a run that used one names it beside `generator`: the generator pins its major (clang-format 19 for C++, and a run that cannot find it fails with `cli/formatter-unavailable` rather than emitting differently-shaped bytes), and this records which build of it ran. Omitted when the run formatted nothing — `--no-format`, or no C++ emitted. See `docs/SCE_CODEGEN_DETERMINISM.md` §9. |

### 10.2 Stream discipline

- On **failure** the manifest is not emitted; stdout is empty and the
  NDJSON diagnostic on stderr is the sole signal. Consumers must
  treat stdout as valid only when the process exit code is `0`.
- No legacy prose is emitted. Anything grepping for `Generated:`,
  `Needs ScriptEngine:`, `Document rejected:`, or `Reason:` in
  stdout is reading a format that was removed in v1 and will never
  return — pinned by
  `tests/error_format_json.rs::stdout_does_not_emit_human_prose`.
- The manifest is one line — no pretty-printing, no trailing
  whitespace, terminated by a single `\n`.

### 10.3 On-disk enforcement

- Schema: `schemas/sce-manifest.v1.schema.json`, registered as a wire
  surface in `SCE_WIRE_CONTRACTS.md`.
- Structs: `Manifest`, `ManifestKind`, `ArtifactEntry`, `RejectedInfo`,
  `DeployInfo`, `LanguageVerdict` in `sce-build/src/manifest.rs`;
  `ScriptEngineCauseRecord` in `sce-build/src/script_engine_analyzer.rs`.
  They live in the library rather than beside the CLI so the
  schema-lockstep guards run where the cross-surface registry test can
  reach them.
- Emitter: `build_manifest` in `sce-build/src/cli/mod.rs`, the
  single construction point for both subcommands, reached from
  `emit_generate_manifest` at every `cmd_generate` exit and from
  `cmd_check` / `cmd_check_document_set`.
- Tests: `manifest.rs::tests` pins the producer constants to the schema
  file and validates produced records against it, positively and
  negatively;
  `tests/error_format_json.rs::stdout_emits_single_json_manifest_on_success`
  (positive pin) and `::stdout_does_not_emit_human_prose` (negative
  pin); `tests/cli_check.rs` and `tests/cli_check_cross_doc.rs`
  validate emitted `check` manifests — single-document and
  document-set — against the schema through the real binary.

### 10.3.1 `check` manifests

`sce-codegen check` reaches the verdict `generate` would and writes
nothing. Two fields carry that difference:

- `artifacts` is always `[]`. This is the subcommand's contract, not a
  property of the input — pinned by
  `tests/cli_check.rs::check_writes_no_file_anywhere`, which also
  re-lists the working directory and the input's directory to confirm
  no file appeared in either.
- `languages` is present only on a `check` manifest: one verdict per
  backend, each `{"language", "status"}` plus a `code` when the status
  is `"rejected"`.

The exit code splits the two refusal axes. A **document-axis** refusal
(`xml/*`, `validation/*`, `scxml/*`, and `expression/*` but the two
below) is fatal — the document is wrong under every backend, stdout
stays empty per [§10.2](#102-stream-discipline).
A **backend-axis** refusal (`generate/*`, `codegen/*`, and the two
expression refusals a single backend's emitter raises —
`expression/go-ternary-unsupported` and `expression/type-coercion`) is
fatal only when the operator named the backend with `--language`, so
`check -l X` and `generate -l X` always agree; that agreement is swept
over the fixture corpus by
`tests/cli_check.rs::check_and_generate_agree_on_every_document_and_backend`.
Without `--language` every backend is checked, the per-backend verdict
rides `languages`, and the exit is `0`: "only the Rust backend can
lower this document" is an answer, not a failure.

⚠ The axis is a property of the refusal
(`Diagnostic::refuses_one_backend`), not of the route that reached it.
A forge document's expressions are name-checked inside each backend's
transpile, so an undeclared operand or enum variant arrives once per
backend — and was recorded as six backend rejections with exit `0`
until the axis was read off the record (measured 2026-09-21).

#### 10.3.1.1 Document sets

The producer a `check` run mirrors is the one its invocation shape
names. A lone document is checked against `generate`; a **document
set** — any `--scxml`, `--forge`, or `--deploy` — is checked against
`orchestrate`, so the cross-doc registry is built and the
§synth-5-K / §synth-5-M deploy validators fire instead of
silent-skipping. Both routes emit the same `kind: "check"` record.

This matters because `orchestrate` has no no-write mode: it requires an
`--output-dir` and materialises the whole build into it, so asking
"is this system valid?" used to cost a tree of artifacts. Two claims
keep the routes honest, both swept in
`tests/cli_check_cross_doc.rs`:

- `check … ≡ orchestrate …` on exit code and diagnostic code, over
  every deploy variant × backend
  (`check_and_orchestrate_agree_on_every_document_set_and_backend`).
  The sweep asserts that the refusing variants refuse on every backend
  that lowers the set, so agreement cannot be satisfied by two commands
  that both skip the validators.
- Nothing is written
  (`check_over_a_document_set_writes_no_file_anywhere`), asserted
  against a control run of `orchestrate` over the same set that does
  write.

The document-set route is also the only one that can hold a
cross-document **name** to account. `<sce:rx-pool ref>`,
`<sce:tx-pool ref>` and `<sce:stage-pool ref>` on a link kind name a
buffer-pool document, and every consumer of those refs — the
§synth-5-K burst-absorption check, the §synth-5-M reassembly check,
the §synth-5-C slot-size-vs-framer check — resolves them by joining on
that name and **skips the link when the join misses**. Skipping is
right for a partial topology and wrong for a typo, which looks
identical at those layers; the result was that a one-character slip in
a pool ref switched the MCU capacity validators off instead of failing
the build. Only this route is handed the whole build, so only it can
tell the two apart: it refuses an unresolved ref with
`link/pool-ref-not-declared` before the deploy validators run, which
is the same join `deploy.yaml`'s `stage_pool:` has always been held to
(`mesh/deploy-stage-pool-not-declared`). A ref resolves either through
the build's input documents or through the link's own `<sce:import>`.
Single-document `generate` keeps its tolerance — it is handed one file
and cannot know what else the build declares.

On this route `needs_script_engine` describes the **set**: the union
over its statechart inputs, which is the form the question takes for a
build system deciding whether to link an engine. `-I` and `--no-std` are
refused rather than accepted and ignored — the multi-doc compile entry
point resolves includes relative to each document with no search path and
renders no `no_std` variant, so honouring them would answer a question no
producer can reproduce.

`--strict-unresolved` and `--lint` are accepted on a set, by `check` and by
`orchestrate` alike, and mean there what they mean on one document: the
same two functions run, in the same order, before anything is compiled or
written, so a verdict `check` reaches under them is one its producer can be
asked for (`cli_orchestrate_check_parity` holds the two command lines to the
same flags). `--strict-unresolved` refuses the first `sce:unresolved` of any
member (statecharts first, then forge documents, each in input order);
`--lint` reports every design-time finding of the first statechart that has
any, and ends the run on a refused expression, where a set is otherwise
refused at its first finding. A set with no statechart in it is refused
`--lint` rather than passed by a check that never ran.

### 10.4 Script-engine causes

`needs_script_engine` alone tells a consumer that a machine lost its
pure-static lowering, but not what cost it. A build that gates on the
flag — an MCU target with no engine to embed, a deployment that must
stay deterministic and replayable — then fails with nothing to act on.
`script_engine_causes` names the construct, so the gate can point at a
line of SCXML.

This is a **non-fatal degradation report**, the same role `rejected`
plays: generation succeeded, but the output is weaker than the author
may have intended. It is carried here rather than as a diagnostic
because diagnostics have no severity — every record on stderr is a
rejection by construction ([§1](#1-streams)) — and because a clean run
is pinned to an empty stderr. Falling back to the script engine is a
supported outcome (`static_hybrid`); falling back *silently* is what
this field ends.

Each record is `{"kind": "<token>", …anchors, "location": {…}}`. `kind`
is a stable kebab-case token; consumers dispatch on it and **must**
tolerate unknown values, since new constructs may be added.

`location` is the offending element's own `{file, line, col}` — the same
[location object](#22-location-object) a diagnostic carries, so tooling
anchors a degradation exactly as it anchors a rejection. It is absent
only for a cause with no single element to blame (a `<script src=…>` the
parser could not read).

The identifier anchors are optional and flat — at most one per record,
so a consumer reads `cause.state` / `cause.invoke` without matching on a
nested union:

| Anchor | Present on |
|---|---|
| `state` | Causes owned by a state or one of its transitions. |
| `var` | `datamodel-variable-init` — the `<data id>`. |
| `param` | `send-param-expr` — the `<param name>` (alongside `state`). |
| `invoke` | Invoke-anchored causes — the `<invoke id>`. |

| `kind` | Construct |
|---|---|
| `datamodel-variable-init` | `<data>` with an `expr` / `src` / content initializer. |
| `global-script` | Top-level `<script>`. |
| `unresolved-external-script` | `<script src=…>` the parser could not load (WASM `parse_string`). |
| `transition-guard` | `<transition cond=…>` evaluated by the engine. **A typed `_event.data` guard that did not lower natively lands here** — see below. |
| `send-namelist` | `<send namelist=…>`. |
| `send-param-expr` | `<send><param expr=…>` that is not a static literal. |
| `send-dynamic-attr` | `<send>` with `eventexpr` / `targetexpr` / `delayexpr` / `typeexpr` / `contentexpr` / `idlocation`. |
| `send-content-expr` | `<send><content>text</content>` whose text is an expression of the document under `datamodel="ecmascript"`. A literal (`21`, `'s'`, `{"k": 7}`) is its value at build time and other text the string it spells, so neither is a cause. |
| `if-condition`, `elseif-condition` | `<if cond=…>` / `<elseif cond=…>`. |
| `assign-action` | `<assign>`. |
| `log-expr` | `<log expr=…>`. |
| `inline-script-action` | Inline `<script>` executable content. |
| `cancel-expr` | `<cancel sendidexpr=…>`. |
| `foreach-action` | `<foreach>`. |
| `hybrid-invoke` | `<invoke srcexpr=…>` / `contentexpr`. |
| `static-invoke-namelist` | `<invoke namelist=…>`. |
| `mesh-rpc-srcexpr` | `<invoke type="sce:mesh-rpc">` with an `srcexpr` target. |
| `mesh-rpc-request-expr` | `<invoke type="sce:mesh-rpc">` whose request is evaluated when it starts: a non-literal `<param>`, or an `idlocation` its id is written to. |
| `host-invoke-expr` | An `<invoke>` the host runs (`--host-invoker`) whose request is evaluated when it starts: `srcexpr`, `namelist`, `<content expr>`, or a non-literal `<param>` — or that writes its id to an `idlocation`. |
| `donedata-param`, `donedata-content` | `<donedata>` `<param>` / `<content expr=…>`, or `<donedata><content>text</content>` whose text is an expression of the document, read as `send-content-expr` reads a `<send>`'s. |
| `child-invoke-needs-script-engine` | A statically-invoked child whose own analysis required an engine. |

**Typed guards.** A `cond` reading `_event.data.<field>` from an
imported EventSchema lowers to a native payload comparison and needs no
engine ([`docs/SCE_ACCEPTED_SUBSET.md`](docs/SCE_ACCEPTED_SUBSET.md)
§3.4). When it *cannot* — the guard also references a datamodel
identifier or a function call, which has no binding inside the generated
`matches!`, or the schema declares an enum-typed field — the document
stays legal and keeps the engine, and the fallback appears here as
`transition-guard`. A guard that does not parse as a Forge expression at
all (e.g. `==` instead of `===`) is a *rejection*, not a cause: it never
reaches the manifest.

The producer is `script_engine_analyzer::analyze`. The parser stores its
result on the model in the same statement that sets
`needs_script_engine`, which is that result's boolean projection — so the
flag and the cause list cannot disagree, and neither is recomputed
downstream from a model a later pass has touched
(`script_engine_analyzer::tests::model_flag_agrees_with_stored_causes`).
`ScriptEngineCauseKind::to_wire` is an exhaustive match: a new cause
variant does not compile until its wire `kind` is chosen.

### 10.5 Deploy declarations

`script_engine_causes` and `rejected` report what the *document* cost.
`deploy` reports what the *deployment* declared — keys under
`deploy.yaml`'s `build:` block that change no emission and gate no
build.

| Field | Type | Semantics |
|---|---|---|
| `static_analyzer` | optional string | Which commercial analyzer the deployment declares it relies on for the ownership contract: `"pc-lint-plus"` or `"coverity"`. Omitted when unstated. |

These exist here because a declaration nothing reads is
indistinguishable from a typo. SCE Protocol-Synthesis RFC §synth-5-E is explicit that
`build.static_analyzer` is "descriptive rather than load-bearing" and
that SCE "does not verify or gate on the claim" — so no diagnostic
fires, no emission changes, and no build fails for its absence. What
would otherwise be left is a key the author writes and the build never
acknowledges, which is the silently-inert shape §2.4 forbids. Echoing
it here is the whole of SCE's part: deploy review reads the declaration
off the build rather than off the author's word.

**When the key is present.** `deploy` appears on a run that applied the
deploy to a state machine. It is absent — even with `--deploy` and a
declaration — when the run never reached that point: a forge document
(`sce:kind="codec"` and friends) takes a pipeline where deploy-derived
model mutations do not apply, and a document rejected under §scxml-5.8
exits before them. In both cases SCE processed no deployment, and
saying otherwise would attribute a declaration to a build that did not
consult it.

The vocabulary is closed, and the closure is the spec's. §synth-5-E
rules out Polyspace (its in-source comments justify findings rather than
describe function behaviour) and Clang-Tidy (the typestate macros expand
to nothing on a C build, so it cannot report the violations it would be
mandated for). Both are refused at parse time with the recognized names
in the diagnostic — vocabulary validation, not adjudication of the
claim.

Producer: `DeployInfo::from_facts` in `sce-build/src/cli/mod.rs`,
fed by `sce_build::DeployFacts` from `apply_deploy_model_mutations`.
Tests: `tests/deploy_static_analyzer.rs` — each recognized value is
asserted to reach the manifest *and* to differ from the other, so a
reader reporting a constant fails; and the emitted code is asserted
identical to a run whose deploy gained only a YAML comment, so nothing
may come to depend on the key.

## 11. A script session that cannot be established

A generated machine whose document needs a datamodel establishes its
script session as the first step of every start: create the session, load
the shared library into it (the ECMAScript semantics, the JSON builtins and
the DOM read surface where the backend has one), then bind the system
variables `_sessionid`, `_name` and `_ioprocessors` (§scxml-5.10). That is
the one place a session is made (docs/adr/0096).

When a step fails, the start is refused: no state is entered, no executable
content runs, no event is taken, the inbox is not opened, and what the steps
made is released. The failure is neither a diagnostic nor an `error.*`
event. It is the platform's, and the document's means of handling an error
would run in the session that failed, so it goes to the host that started
the machine, typed, in the idiom of its language that a caller cannot drop
without saying so. It names the step that failed, `create`, `library` or
`system-variables`, and carries the engine's words.

The same refusal answers every start:

- the resumed start (`enter_at` and its spellings), with the
  `ConfigurationRejection` variant `ScriptSessionUnavailable` carrying the
  failure;
- the checked root start ([§10.1](#101-fields), `needs_parent`), with the
  refusal `ScriptSession` beside `NeedsParent`;
- an invoked child's start: the parent keeps no child, raises
  `error.execution` on its internal queue with data naming the invoke and
  the step, and raises no `done.invoke` for it, the path a `src` or a
  `namelist` that cannot be read takes (§scxml-6.4). The parameters the
  parent evaluated are handed to the child and applied by its start, after
  its `<data>`, so a child's session is made by the child.

| Backend | Plain start | Failure type | Status |
|---|---|---|---|
| Rust | `initialize(&mut self) -> Result<(), P::StartFailure>`, `#[must_use]` | `ScriptSessionFailure { stage, message }`, `#[non_exhaustive]`, the engine's `message` under `std` only (a `no_std` build has no engine and holds the step alone); a policy without a script engine has `Infallible`, so its start is `.unwrap_or_else(\|never\| match never {})` | landed |
| C++ | `[[nodiscard]] std::optional<SCE::ScriptSessionFailure> initialize()`; `static constexpr bool START_MAY_BE_REFUSED` is `false` for a machine without a script engine, whose host may `static_assert` it | `SCE::ScriptSessionFailure { ScriptSessionStage stage; std::string message; }` (`common/ScriptSessionFailure.h`), `describe()` the sentence; `initializeAsRoot` answers `RootStartRefusal::ScriptSession(failure)` beside `RootStartRefusal::NeedsParent`; `enterAt` answers a `Core::ConfigurationVerdict` equal to `ConfigurationRejection::ScriptSessionUnavailable` and carrying the failure | landed |
| Go | `Initialize() error`, which answers nil for a machine without a script engine (its policy's `NeedsScriptEngine` is `false`) | `*sce.ScriptSessionFailure { Stage ScriptSessionStage; Message string }` (`backends/go/runtime/script_session.go`), an `error` whose `Error()` is the sentence; `ScriptSessionStageCreate`, `ScriptSessionStageLibrary`, `ScriptSessionStageSystemVariables`; an engine's `CreateSession` names the `library` step by answering `*sce.ScriptLibraryNotLoaded`; `InitializeAsRoot` answers `RootStartNeedsParent` or an error that `errors.Is` `RootStartScriptSession` and `errors.As` the failure; `EnterAt` answers a `ConfigurationVerdict` whose `Rejection` is `ConfigurationScriptSessionUnavailable` and whose `ScriptSessionFailure` is the failure | landed |
| Kotlin | `initialize()` and `start(scope)` throw `ScriptSessionUnavailableException`, which a machine without a script engine never throws; `start` establishes the session on the caller's thread, before it launches its coroutine | `com.sce.runtime.ScriptSessionFailure(stage: ScriptSessionStage, message: String)` (`backends/kotlin/runtime/src/commonMain/kotlin/com/sce/runtime/ScriptSession.kt`), whose `toString()` is the sentence, carried as `ScriptSessionUnavailableException.failure`; `ScriptSessionStage.CREATE`, `LIBRARY`, `SYSTEM_VARIABLES`, each `toString()` the step's name; an engine's `createSession` names the `library` step by throwing `ScriptLibraryNotLoadedException`; `initializeAsRoot` and `startAsRoot` answer `RootStartRefusal.ScriptSession(failure)` beside `RootStartRefusal.NeedsParent` (still spelt `RootStartRefusal.NEEDS_PARENT`); `enterAt` answers a `ConfigurationVerdict` whose `rejection` is `ConfigurationRejection.SCRIPT_SESSION_UNAVAILABLE` and whose `scriptSessionFailure` is the failure | landed |
| Python | `initialize()` raises `ScriptSessionUnavailable` before the run is marked running or its inbox opened; every Python machine is built over a script engine and makes its session at the start, so any start may raise it | `sce_runtime.ScriptSessionFailure(stage: ScriptSessionStage, message: str)` (`backends/python/runtime/sce_runtime/script_session.py`), a frozen dataclass whose `str()` is the sentence, carried as `ScriptSessionUnavailable.failure`; `ScriptSessionStage.CREATE`, `LIBRARY`, `SYSTEM_VARIABLES`, each `str()` and `.value` the step's name; an engine's `create_session` names the `library` step by raising `ScriptLibraryNotLoaded`; `initialize_as_root` answers `RootStartRefusal.ScriptSession(failure)` (the class `RootStartScriptSession`) beside `RootStartRefusal.NEEDS_PARENT` (the one value of `RootStartNeedsParent`, also spelt `RootStartRefusal.NeedsParent` for its class); `enter_at` answers a `ConfigurationVerdict` whose `rejection` is `ConfigurationRejection.SCRIPT_SESSION_UNAVAILABLE` and whose `script_session_failure` is the failure | landed |
| Swift | `initialize() throws`, which throws a `ScriptSessionFailure` and nothing else, and never for a machine without a script engine (its policy's `establishScriptSession` answers nil); a child's `ChildEngine.initialize() throws` the same | `SceRuntime.ScriptSessionFailure { stage: ScriptSessionStage; message: String }` (`backends/swift/runtime/Sources/SceRuntime/ScriptSession.swift`), an `Error` that is `Equatable` and `Sendable`, whose `description` is the sentence; `ScriptSessionStage.create`, `.library`, `.systemVariables`, each `description` the step's name; the generated machine names the step by which of its three steps threw, with the engine's words (`LuaError.message`); `initializeAsRoot` throws `RootStartRefusal.scriptSession(failure)` beside `RootStartRefusal.needsParent`; `enterAt` answers `ConfigurationRejection.scriptSessionUnavailable(failure)` | landed |
| C11 | every `_init*` (`_init`, `_init_with_clock`, `_init_with_basic_http`, `_init_with_actions`, `_init_with_host_*`, `_init_invoked`, `_init_with_parent`) returns `<name>_start_status_t`, declared `SCE_WARN_UNUSED` (`warn_unused_result`, `sce/portability.h`); `<NAME>_START_OK` is 0, and the enum holds `<NAME>_START_SCRIPT_SESSION_UNAVAILABLE` only for a machine with a script engine and `<NAME>_START_HOST_ACTIONS_INCOMPLETE` only for one that declares acts | `<NAME>_START_SCRIPT_SESSION_UNAVAILABLE`, the machine left cleared, not running and with no Lua state; `const sce_script_session_failure_t *<name>_script_session_failure(const <name>_t *)` reads `sce_script_session_failure_t { sce_script_session_stage_t stage; char message[SCE_MAX_SCRIPT_SESSION_MESSAGE_LEN]; }` (`sce/script_session.h`, 160 bytes by default, the engine's words cut to them), NULL when the start did not fail there; `SCE_SCRIPT_SESSION_STAGE_CREATE`, `_LIBRARY`, `_SYSTEM_VARIABLES`, named by `sce_script_session_stage_name`; `<name>_init_with_session_id` answers `SCE_START_REFUSAL_SCRIPT_SESSION_UNAVAILABLE`; `<name>_init_at` answers `<NAME>_CONFIG_SCRIPT_SESSION_UNAVAILABLE` | landed |

Rust producer: `do_initialize_data_model` in
`tools/codegen/templates/rust/scriptengine_helpers.rs.jinja2`, which the
engine's `initialize`, `initialize_as_root` and `enter_at` call through
`StatePolicy::initialize_data_model`; the child's start is
`helpers::invoke_processing::start_child`. Tests:
`backends/rust/runtime/tests/a_machine_whose_script_session_fails_does_not_start.rs`
(the engine, over a hand-written policy) and
`backends/rust/tests/tests/a_machine_whose_script_session_fails_does_not_start.rs`
(a generated machine over a script engine double that fails each step on
request); mutation casefile
`sce-build/tests/mutations/a_rust_machine_whose_script_session_fails_does_not_start.cases`.

C++ producer: `initializeDataModel` in
`tools/codegen/templates/scriptengine_helpers.jinja2`, which
`StaticExecutionEngine::initialize`, `initializeAsRoot` and `enterAt` call
before the inbox opens; the session is created by
`IScriptEngine::createSessionChecked`, which names the `create` or `library`
step (`createSession` is its yes-or-no answer), and what runs after the start
asserts the session is there (`assertScriptSession`). A parent hands an
invoked child the script engine it was given and the parameters it
evaluated, and the child's start applies them; the child's start is
`start_child_or_refuse` in `tools/codegen/templates/invoke_methods.jinja2`,
and a Mesh worker reports a child it cannot start as a failed bring-up. Test:
`tests/integration/AMachineWhoseScriptSessionFailsDoesNotStartAotTest.cpp`
(a generated machine over a double of the build's engine that fails each step
on request); mutation casefile
`sce-build/tests/mutations/a_cpp_machine_whose_script_session_fails_does_not_start.cases`.

Go producer: `InitializeDataModel` in
`tools/codegen/templates/go/scriptengine_helpers.go.jinja2`, which
`Engine.Initialize`, `InitializeAsRoot` and `EnterAt` call through
`StatePolicy.InitializeDataModel` before the run is marked running; it
establishes the session in `establishScriptSession`, then applies the
`<data>`, the parameters the parent handed it and the top-level `<script>`,
in that order, and what runs after the start asserts the session is there
(`assertScriptSession`). The child's start is `start_child_or_refuse` in
`tools/codegen/templates/go/invoke_methods.go.jinja2`, whose
`error.execution` data is `sce.ChildStartRefusal`. Tests:
`backends/go/runtime/script_session_test.go` (the values a refusal hands its
host) and
`backends/go/tests/integration/a_child_may_send_many_events_in_one_tick/a_machine_whose_script_session_fails_does_not_start_test.go`
(a generated machine over a double of the Lua engine that fails each step on
request); mutation casefile
`sce-build/tests/mutations/a_go_machine_whose_script_session_fails_does_not_start.cases`.

Kotlin producer: `establishScriptSession` in
`tools/codegen/templates/kotlin/scriptengine_helpers.kt.jinja2`, which takes
the three steps through the runtime's `StateMachineEngine.makeScriptSession`;
`StateMachineEngine.initialize`, `start`, `initializeAsRoot`, `startAsRoot`
and `enterAt` call it before the run is marked running or its inbox opened,
`start` on the caller's thread before it launches its coroutine. The generated
`declareDatamodel` then applies the `<data>`, the parameters the parent
handed it and the top-level `<script>`, in that order, and what runs after the
start asserts the session is there (`assertScriptSession`). The child's start
is `StateMachineEngine.startInvoke`, which ends a refused child's invoke in
`refuseChildStart` with the `error.execution` data
`ScriptSessionFailure.childStartRefusal`. Tests:
`backends/kotlin/tests/src/test/kotlin/com/sce/runtime/ScriptSessionFailureTest.kt`
(the values a refusal hands its host) and
`backends/kotlin/tests/src/test/kotlin/com/sce/integration/AMachineWhoseScriptSessionFailsDoesNotStartTest.kt`
(a generated machine over a double of the Lua engine that fails each step on
request); mutation casefile
`sce-build/tests/mutations/a_kotlin_machine_whose_script_session_fails_does_not_start.cases`.

Python producer: `Engine._establish_script_session` in
`backends/python/runtime/sce_runtime/engine.py`, which takes the three steps
through the injected `IScriptEngine` and releases a session an earlier run
left readable first; `Engine.initialize`, `initialize_as_root` and `enter_at`
call it before the run is marked running or its inbox opened, and the
engine's construction makes no session. The generated `initialize_datamodel`
(`tools/codegen/templates/python/scriptengine_helpers.py.jinja2`) then declares
the top-level `<data>`, each one the parent handed a value for with that value
in place of its own (docs/adr/0098), the early-bound state `<data>` and the
top-level `<script>`, in that order. Nothing after the start makes a session:
the Lua engine's `SessionNotFoundError` is not a `ScriptError`, so content that
reaches a session that is not there propagates rather than being taken as
`error.execution`. The child's start is `ScxmlInvoke.start`, called from
`execute_pending_invokes` in
`tools/codegen/templates/python/invoke_methods.py.jinja2`, which ends a
refused child's invoke in `Engine.refuse_child_start` with the
`error.execution` data `ScriptSessionFailure.child_start_refusal`. Tests:
`backends/python/tests/integration/script_session/test_a_script_session_failure_names_its_step.py`
(the values a refusal hands its host, and the Lua engine's library step) and
`backends/python/tests/integration/a_child_may_send_many_events_in_one_tick/test_a_machine_whose_script_session_fails_does_not_start.py`
(a generated machine over a double of the Lua engine that fails each step on
request); mutation casefile
`sce-build/tests/mutations/a_python_machine_whose_script_session_fails_does_not_start.cases`.

Swift producer: `establishScriptSession` in
`tools/codegen/templates/swift/script_engine.swift.jinja2`, a requirement of
`StatePolicy` that a policy without a script engine answers nil for;
`Engine.initialize`, `initializeAsRoot` and `enterAt` ask it before the run is
marked running or its inbox opened, every start and not only one whose
document declares `<data>`. The generated `initializeDataModel` then declares
the `<data>`, a value the parent handed a variable taking the place of that
`<data>`'s own, and runs the top-level `<script>`; what runs after the start
reads the session through `scriptSession`, whose absence stops the process at
a precondition. The child's start is `startChildSession` in
`backends/swift/runtime/Sources/SceRuntime/Invoke.swift`, which the parent's
generated start of the invoke asks, keeping no child when it answers false,
and which raises the `error.execution` whose data is
`ScriptSessionFailure.childStartRefusal`. Tests:
`backends/swift/runtime/Tests/SceRuntimeTests/ScriptSessionFailureTests.swift`
(the values a refusal hands its host, and the engine's half over a scripted
policy) and
`backends/swift/tests/Tests/IntegrationTests/AMachineWhoseScriptSessionFailsDoesNotStartTests.swift`
(a generated machine whose steps are failed on request through
`sceScriptSessionFault`, a seam the generated machine compiles into a debug
build alone and a parent hands to its children); mutation casefile
`sce-build/tests/mutations/a_swift_machine_whose_script_session_fails_does_not_start.cases`.

C11 producer: `establish_script_session` in
`tools/codegen/templates/c/state_machine.c.jinja2`, whose body is
`lua_establish_session` in `tools/codegen/templates/c/scriptengine.jinja2`:
the Lua state from the build's factory (`SCE_LUA_STATE_FACTORY`, a device's
own allocator, `luaL_newstate` when the build names none), the standard
libraries opened in a protected call, every chunk of the shared library run
and its answer read, then the system variables bound, nothing raised in the
machine for a step that fails. `_init_construct`, behind every `_init*`,
`_init_with_session_id`, `_init_at` and the restore, and `_init_with_parent`,
an invoked child's start, call it after the session's identity is written
and before the machine is marked running, then declare the datamodel
(`lua_declare_datamodel`: the `<data>`, the early-bound state `<data>` and
the top-level `<script>`, in that order); the values a parent hands a child
are taken by that declaration, each top-level `<data>` they name declared
with its handed value in place of its own (docs/adr/0098). A machine whose start was refused takes no event: its
`_step` counts what the host raised as unseen. The child's start is
`refuse_unstarted_child` in `tools/codegen/templates/c/invoke_methods.jinja2`,
whose `error.execution` data names the invoke and the step. Test:
`backends/c/tests/integration/test_a_machine_whose_script_session_fails_does_not_start.c`
(the generated machine over the build's Lua, made by a factory that fails
each step on request); mutation casefile
`sce-build/tests/mutations/a_c11_machine_whose_script_session_fails_does_not_start.cases`.
