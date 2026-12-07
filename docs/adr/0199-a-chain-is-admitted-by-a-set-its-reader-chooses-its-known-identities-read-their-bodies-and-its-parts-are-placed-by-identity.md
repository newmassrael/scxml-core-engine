# ADR 0199 — A chain is admitted by a set its reader chooses, its known identities read their bodies, and its parts are placed by identity

- Status: Accepted (2026-12-07), under the owner's standing rule: the most long-term correct, textbook structure,
  cost ignored.
- Requested by: a downstream consumer, 2026-12-07, whose reader judges every extension chain by hand because the
  document's admission (ADR 0173 decision 5) states one rule per chain and cannot state the rest of its rule.
- Amends: ADR 0173 decision 5 (which entries a chain admits), ADR 0180 D6 (a view keeps an entry by identity).
- Related: ADR 0072 (a variant arm may name a build feature), ADR 0128 (one reader per frame, its first refusal the
  frame's), ADR 0130 and ADR 0171 (a chain's entries are shown to a hook at a site), ADR 0195 (a scan is handed
  what it judges by as a value).

## Context

A chain that states its admission (`unknown-mandatory="refuse"`, `mandatory-flag`, `<sce:known id repeat keep>`)
refuses an entry of an identity it does not know and marked mandatory, and a second entry of an identity whose
repeat it refuses. A participant of a real protocol needs more than that one rule, and each of the following is
written by hand today in the consumer's reader:

1. The rule is chosen when the frame is read, not when the codec is generated: a session reads by the lenient rule
   of one peer implementation or by a strict one, and a discovery reader refuses or reads past an unknown mandatory
   entry. The document can name the rules, and cannot let a read choose one.
2. An identity is known only in a build with a feature (a shared-memory marker is known only where the
   shared-memory transport is built), and unknown, so refused when marked mandatory, elsewhere.
3. A known identity's body has a shape of its own (a timestamp, a target of 0 to 2, a source info), and a body
   that is not of that shape is the frame's refusal. Whether the bytes a body's fields leave unread are refused is
   again a choice of the rule.
4. One value of the entry's encoding is reserved, and refused under the strict rule.
5. A refusal names the entry it refused and why: an unknown mandatory identity, the reserved encoding, a body that
   is not of its shape. `CodecError::ChainEntryRefused` says none of it.
6. Each chain of a frame is judged by its own rule, in the order it is read, and the first entry refused is the
   frame's.

On the written side the chain's parts are a list the sender fills, so the sender stages each known entry in a slot
of its own and copies them into the list in wire order. The document already names each known identity and, with
`keep`, the field that holds its entry.

The consumer asked, besides, for a chain's site to be a number (a generated `ChainSiteId`), because a hook that
tells chains apart compares two strings per entry.

## Decision

**D1. A document names admission sets, and a read chooses one.** A codec document may declare, as children of its
root, one or more

```xml
<sce:admission-set name="strict" unknown-mandatory="refuse" reserved="refuse" unread-body="refuse"/>
```

`name` is a build-feature-shaped name (`[a-z][a-z0-9-]*`), distinct within the document. `unknown-mandatory` is
`refuse` (the default) or `read-past`; `reserved` is `read` (the default) or `refuse`; `unread-body` is `read-past`
(the default) or `refuse`. The defaults are the rule of ADR 0173 decision 5 unchanged, so a document that names no
set reads as it read. The Rust module of the codec holds one `pub static ADMISSION_<NAME>:
sce_forge_runtime::codec::AdmissionSet` per set, its name the upper snake case of `name`.

The runtime's `AdmissionSet` is three booleans, its constant `AdmissionSet::DOCUMENT` the defaults. A read is
handed the set by its hook, the value the caller already chooses per read and per chain (ADR 0130): `ChainHook`
gains the provided method `admission(&self, site) -> &'static AdmissionSet`, `AdmissionSet::DOCUMENT` unless the
hook says otherwise, and the runtime's `Admitting<H>` is the hook `H` read under one set for every chain. A hook
answers per site, so a frame whose chains are of several codecs judges each by the set its hook gives that chain.
The table walker asks the same of its `TableHook`, which answers it per entry type as it answers `admits`.

The set is a value of the read and not a type of it: one scan instance judges every set (ADR 0195), and a codec
that states no admission asks for none, its scan's admission being `AdmitsEvery`, whose judgement is no code.

**D2. A chain may reserve a value of its carrier.** `<sce:tlv-chain reserved-flag="<carrier>.<flag>"
reserved-value="V">` names a flag of the carrier the chain's `entry-id` reads, one bit or more, and the value of it
that is reserved. Both or neither; only on a chain that states its admission
(`codec/chain-admission-incomplete` otherwise). An entry whose carrier holds `V` in that flag is refused under a
set that refuses the reserved value, first, whatever its mandatory flag says and whether its identity is known; a
set that reads it judges the entry as if nothing were reserved. A known identity whose own bits hold the reserved
value is refused at validation, by `codec/chain-known-id-outside-identity` with the reason written out.

**D3. A known identity may name a build feature.** `<sce:known id feature="name">` is spelled and means what
ADR 0072's `<sce:arm feature>` does: the identity is known only in a build with that Cargo feature, the name in
the same grammar and read by the same rule. In a build without it the identity is unknown, so its entry is refused
when marked mandatory and read past otherwise, and the view keeps no entry of it. The Rust backend writes the
feature's `#[cfg]` through the helper ADR 0072 writes an arm's with on the identity's element of every table of the
admission (its known identities, the bodies it reads, the entries the view keeps); the view's `keep` field exists
in every build, so no public type depends on the build's features.

**D4. A known identity may name the codec its body is read by.** `<sce:known id body="alias">` names an imported
codec, one whose decode takes no input. The body is the bytes the entry occupies after its identifier carrier,
which is then the entry codec's first field and of a whole number of bytes; it is read by that codec's view, as a
frame of its own. A read the body codec refuses is the entry's refusal; bytes it leaves unread are refused where
the set refuses them and read past otherwise. A body codec that states its own length (a VLE length and the fields
after it) is how a document says which bytes a body's fields must fill: the bytes after them are the unread ones.

The read is data the runtime's one judgement reads: a table of `KnownBody { id, read }`, `read` a generated
function that reads the body codec's view and drops it. The judgement is one function, out of line, for every chain
that states its admission (ADR 0173 decision 5), and the body's read is an indirect call to a function the
generator wrote, as a judge of ADR 0195 is.

**D5. A refusal names its entry and its reason.** The order of the judgement is fixed: the reserved value (where
the set refuses it), then the identity (known: its repeat, then its body; unknown: refused where it is marked
mandatory and the set refuses that, read past otherwise). A refusal records `CodecError::ChainEntryRefused` in the
frame's reader, as it did, and is handed to the hook:

```rust
fn refused(&mut self, site: ChainSite, refused: RefusedEntry) {}
```

`RefusedEntry { identity, mandatory, why }`: the identity as the admission reads it (the mandatory flag clear),
whether the entry was marked mandatory, and `why`, one of `Refusal::UnknownMandatory`, `Reserved`, `Repeated`,
`MalformedBody(CodecError)` and `UnreadBody`. The reader keeps its first refusal and a failed frame judges
nothing more, so the hook is handed the first entry refused and no other: the chains are judged in the order the
frame is read, a carrier's chain before the chain of a message it carries, and the first offender is the frame's.
`Admitting<H>` keeps that refusal for its caller (`Admitting::refusal`).

`CodecError` is unchanged: it is one byte, `Copy`, and the result of every read; a variant that carried the entry
would widen every one of them for the few reads that ask why a chain refused.

**D6. A chain's site stays its codec and field, and no `ChainSiteId` is generated.** The consumer asked for the
site as a number so that its hook could tell its chains apart without comparing strings, which it needed only to
judge each chain by its own rule. D1 and D5 move that rule into the document and hand the hook the site of the one
refusal, so the hook has no site to tell apart per entry. A number would besides be the wrong shape for what a
site is. A small integer per chain is unique within one generation and not across codecs generated apart and linked
into one program (ADR 0171 names sites by codec and field so that they need no registry); the address of the
chain's static rule is not stable either, since two identical rules may be one constant after the linker folds
them (ADR 0173), and a table route names its rule as an associated constant, which has no address of its own; a
hash of the names is an identity only with a probability. `ChainSite` keeps its two `&'static str`.

What a consumer does need is to name a site without spelling it: a hook that tells two chains apart writes the
codec's document name and the field's id again, and nothing holds the copy to the document. So each chain's site is
a public constant of its codec's module, `pub const {CODEC}_{FIELD}_SITE: ChainSite`, one per chain, its name the
upper snake case of the codec's and the field's names as the chain's scan table is named; the scan table, the
typed rule of a chain whose scan is no table, and a view's table all name it. A constant is no symbol of the image,
so a codec whose consumer names none of them is the size it was.

**D7. A chain's parts may be placed by identity.** `<sce:tlv-chain place="by-identity">`, on a chain that states its
admission and where every `<sce:known>` names its `keep` field, makes the chain's value in the codec's parts a
generated `{Codec}{Chain}Placed`: one `Maybe` of the entry per known identity, named by its `keep` and in the order
the document states them, which is the wire order, and `forwarded`, the entries the sender forwards unread. The
writer writes the present ones in that order, then the forwarded ones, and sets each entry's flag that ends the
chain by its place, as it sets it today by the entry's index. The sender gives each entry whole, its identity
included; the type names the slot, and the writer writes what is in it. A read is unchanged: the view keeps each
known entry in its `keep` field (ADR 0180 D6) and its list holds every entry.

What the placed value is, so that every value of it has a frame (ADR 0065 §6 R2):

- `forwarded` is a `Bounded` run of at most the chain's `max-depth` less its places, so the places and the
  forwarded entries together are never past the chain's bound; the runtime's `placed_entries` checks that sum
  when the build compiles it. A chain that knows more identities than its `max-depth` is refused.
- A value that places no entry writes no chain. A chain gated by `sce:present-if` is there where its parts place
  an entry, and its gate's flag is derived from that, so the parts hold the placed value itself and no flag of it.
  A chain ended by an entry flag holds one entry at least wherever it is there, so a placed one is gated.
- The placed value's `Default` places nothing and forwards nothing, and its `entries()` is the walk the
  encode writes, which the form trait of the parts presents as the chain's entries.
- No `keep` of a placed chain is `forwarded`, the member the forwarded entries are in.
- A table writes a list of the parts by the run it is laid out as (ADR 0180, D5), and the places are no run: a
  codec with a placed chain is written printed, and `rust_table` says so as the reason no table states it.
- A placed chain is a member of the parts of its own: a gate group that holds it, or a law its entries say an
  input by, is refused by name.

Each is refused at validation as D9 says: `place` without the admission, or a `<sce:known>` without its
`keep`, is `codec/chain-admission-incomplete`; an ungated chain ended by an entry flag, or more identities than
the depth, is `validation/attribute-rule-violated` on `place`.

**D8. Rust prints all of it; every other backend refuses it by name.** As ADR 0173 decision 5 is printed: only a
backend that shows a chain's entries to a hook reads as a participant. Every other backend refuses a codec that
states an admission set, a reserved value, a body, a feature or a placed chain with `generate/unsupported-feature`,
the construct named, in the sentence the conformance schedule reads (`codec_construct_refusal`), and records it in
`docs/SCE_ACCEPTED_SUBSET.md` §2.24.

**D9. No new diagnostic code.** Each refusal at validation is of a kind a code already names: a malformed or
unknown value is `validation/attribute-rule-violated` or `validation/invalid-attribute`; a reserved flag or a body
named without the admission it is a part of is `codec/chain-admission-incomplete`; a known identity that holds the
reserved value is `codec/chain-known-id-outside-identity`, its reason written out.

## The form the build takes

- Data, not code. The rules a chain adds to its admission are one `ChainRules` constant per chain that states
  any (the reserved mask and bits, where the body starts, the body table), which its `ChainAdmit` points to:
  `ChainAdmit` grows by one word, `None` for a chain that states none of it. The judgement is the one function
  ADR 0173 made, which reads them.
- A codec that states no admission is generated as it was but for two additions its text gains: the public site
  constant of each chain (D6), which is no symbol of the image, and the two hidden answers of its hook trait,
  `table_admission` and `table_refused`, by which the hook a view's table is handed answers the walker's
  `admission` and `refused` for the entry type it names, as `table_admits` answers `admits` (ADR 0180, D4). Its
  scan calls no judgement and those answers are never called. A hook's `admission` and `refused` are
  provided methods, so every hook written against ADR 0130 compiles unchanged.
- No allocation: a set is a `static`, a refusal a value of three words, a body read borrows the frame.

## Consequences

- The consumer deletes its hand-written admission (the identity tables, the body rules and the judgement of each
  chain), keeping only its answer for a message id the build has no codec for, and states its rules as two sets.
- On the written side it deletes the slots it stages each chain's entries in, and the copy of them into a list.
- The XSD gains `<sce:admission-set>`, three attributes on `<sce:tlv-chain>` and two on `<sce:known>`; the AST
  gains the matching optional fields. Both surfaces are pre-release and the change is additive. The chain's
  `reserved-flag` and `reserved-value` come with steps 1 to 4 of the order below, and its `place` with step 5.
- `ChainHook` and `TableHook` gain provided methods; `ChainAdmit` gains `ruled`. Recorded in
  `docs/SCE_CODEC_CONSUMER_MIGRATION.md`.

## Order of the work

1. The runtime: `AdmissionSet`, `RefusedEntry`, `Refusal`, `ChainRules`, `KnownBody`, the judgement in D5's order,
   the hook methods, `Admitting`, the table walker; its unit tests.
2. The grammar: the XSD, the model, the parser, the AST schema, the pseudo form and its reading back.
3. The Rust generator: the sets, the rules, the body reads, the features' `#[cfg]`; the other backends' refusal.
4. The fixtures and the document vectors, one per set.
5. D7, the placed parts and their writer.

## Alternatives considered

- **The set as a parameter of each view's read.** Every read of every view would take one more argument, those of a
  codec that states no admission included, and a frame of several codecs would take one set for all its chains.
  The hook is already the value a read is handed per chain. Refused.
- **The set as a type parameter of the read.** One instance of the scan per set, which ADR 0195 removed for the
  judge. Refused.
- **A `CodecError` variant that carries the refused entry.** Widens every read's result (above). Refused.
- **The body read by the entry codec's own arm.** An arm is chosen by the entry's encoding, not by its identity: a
  timestamp and a source info are both length-prefixed bytes. Refused.
- **A `ChainSiteId`.** D6.
- **The forwarded entries in a list of unbounded length, the sum checked when the parts are written.** The write
  would refuse a value, and the encode of a codec whose every value has a frame refuses none. Refused.
- **Placing every chain that states its admission by identity.** It would change the parts of every such codec,
  whose senders write lists today. Opt-in by `place`. Refused as a default.
