# ADR 0199 — A chain is admitted by a set its reader chooses, its known identities read their bodies, and its parts are placed by identity

- Status: Accepted (2026-12-07), under the owner's standing rule: the most long-term correct, textbook structure,
  cost ignored.
- Requested by: a downstream consumer, 2026-12-07, whose reader judges every extension chain by hand because the
  document's admission (ADR 0173 decision 5) states one rule per chain and cannot state the rest of its rule.
- Amends: ADR 0173 decision 5 (which entries a chain admits), ADR 0180 D6 (a view keeps an entry by identity).
- Amended: 2026-12-10, a known identity is whole and a set reads a body by a codec of its own (below).
- Amended: 2026-12-17, a known body is read by the runtime's one read at the walk of its codec, once for each body
  codec (D4; below).
- Amended: 2026-12-17, a reader's set may refuse every entry its chain does not know (below).
- Amended: 2026-12-17, an identity a build leaves out keeps its rank and is noted (D3; ADR 0229, D8).
- Amended: 2026-12-27, the refusal of a set as a type parameter of the read is withdrawn for the two kinds of
  admission a read names, and stands for a type of each set (ADR 0225, D7, ninth amendment; below).
- Amended: 2026-12-31, a chain states what the document's own rules do with an entry of the value it reserves, and a
  set leaves the value to its chain (D1, D2; below).
- Amended by: ADR 0225, D7, sixteenth amendment (2026-12-26): the site is a number on the Rust backend, and a set in
  which two chains are one number is refused on every backend; what D6 says a site holds is withdrawn, its public
  constants stand.
- Amended by: ADR 0229 (2026-12-14): a backend whose decode walks a cursor judges a chain in that walk, the admission
  carried in the read's cursor, by the one judge of its runtime; D6's tie of the judgement to a hook is withdrawn.
  Its D2, amended 2026-12-17, carries the Rust backend's set and refusal in the cursor too, so what D1, D5 and D8
  below say a hook answers (`ChainHook::admission` and `refused`, `Admitting`, `table_admission`,
  `table_refused`) is withdrawn; what the sets and the refusals are, and the order of the judgement, stand.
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
in every build, so no public type depends on the build's features. Since 2026-12-17 the Rust admission states every
identity in every build and is told those it leaves out (`ChainAdmit::lacking`, ADR 0229 D8): the verdicts are those
above, and the scan notes the entry of such an identity, so a gate on it (`has`) reads one shape in every build.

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

Withdrawn 2026-12-26 for the Rust backend (docs/adr/0225, D7, sixteenth amendment): the two texts are what a loader
relocates in every image, and no image reads them. The site is the hash. That it is an identity only with a probability
is answered by the generator, which refuses a set where it is none.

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
  judge. Refused; amended 2026-12-27, below: a read names the kind of its admission as a type, and not its set.
- **A `CodecError` variant that carries the refused entry.** Widens every read's result (above). Refused.
- **The body read by the entry codec's own arm.** An arm is chosen by the entry's encoding, not by its identity: a
  timestamp and a source info are both length-prefixed bytes. Refused.
- **A `ChainSiteId`.** D6.
- **The forwarded entries in a list of unbounded length, the sum checked when the parts are written.** The write
  would refuse a value, and the encode of a codec whose every value has a frame refuses none. Refused.
- **Placing every chain that states its admission by identity.** It would change the parts of every such codec,
  whose senders write lists today. Opt-in by `place`. Refused as a default.

## Amendment (2026-12-10): a known identity is the whole identity the wire carries, and a set reads a known identity's body by a codec of its own

Requested by the same downstream consumer, 2026-12-10, as two requests: SR11, that a known identity state its
mandatory mark, required, and SR12, that a set read a known identity's body by a stricter codec, wanted. Decided by the
owner the same day under the standing rule (the long-term, textbook structure, cost ignored): both in full. The
amendment changes how D5 reads an identity and adds to D1 and D4; the decisions' core, a set chosen per read and one
judgement over data printed from the document, is unchanged, so it amends this ADR rather than replacing it.

### Context

D5 reads an entry's identity with its mandatory flag cleared, so an identity a chain knows is known whatever its flag
says. The two upstream readers of the protocol the fixtures model match an extension by the whole identifier they read:

- zenoh-pico switches on `_Z_EXT_FULL_ID(header)`, the header masked by `0x7F`: the extension's number, its
  mandatory flag and its encoding, everything but the flag that says another extension follows;
- zenoh compares `iext::eid(header)`, the header without that flag, against the `ID` of each extension a message
  declares, and that `ID` is built by the declaration macros `zextunit!(id, mandatory)`, `zextz64!(id, mandatory)`
  and `zextzbuf!(id, mandatory)` from the number, the mandatory flag and the encoding together. An identifier no
  declaration matches is skipped where it is not marked mandatory and refuses the message where it is.

The declarations the repository's documents model: shared memory `zextunit!(0x2, true)`, the timestamp and the
source info `zextzbuf!(.., false)`, QoS `zextz64!(0x1, false)`, a request's target `zextz64!(0x4, true)`. Two
consequences follow that D5 reads otherwise. On a chain that declares an identity not mandatory, an entry of it sent
with the flag set is an unknown mandatory extension upstream and refuses the message; D5 admits it. On a chain that
declares a request's target, `0x34` on the wire, an entry `0x24` is an unknown extension not marked mandatory
upstream, read past with its body never read; D5 reads its body, and refuses the frame where the body is not of its
shape.

### A1. A known identity is whole, and states its mark

`<sce:known id="V" mandatory="true|false">`: `mandatory` is required on every `<sce:known>`, with no default. The
identity the chain knows is `V`, the bits `entry-id` reads with the mandatory flag clear (the encoding among them
where the entry's carrier holds one), and the mark together, whole, as the wire carries it: for an entry of
`codec_zenoh_ext_entry` the header without `Z`, the `0x7F` of zenoh-pico. An entry is of a known identity only
where all of it matches the declaration. An entry whose mark is not the one its identity states is judged exactly as
an entry of an identity the chain does not know, in D5's order after the reserved value: refused
(`Refusal::UnknownMandatory`) where its flag is set and the set refuses an unknown mandatory entry, read past
otherwise, shown to no participant's hook, kept in no `keep` field, its body not read, and no first entry of its
identity, so a later entry that bears the mark is no repeat. `RefusedEntry::identity` is the identity whole, the
mark as the entry bore it.

The mark is required because a document states what its chain declares: an extension's declaration always says
whether it is mandatory, and either default would be a claim about the protocol the document does not make, silently
wrong for every extension of the other kind. Every document, fixture and inline document of the repository states it,
read from the upstream declaration the document models where its comments or this ADR name one, `false` where the
document models no protocol.

**The form it takes.** `ChainAdmit::identity` stops clearing the mark: the identity span of a `ChainAdmit` holds
the mark's bit, which `ChainAdmit::new` asserts, and its table of known identities names each one whole. Nothing
else of the runtime changes: one table of identities, one lookup, one judgement. The generator composes the whole
identity from the stated `id` and `mandatory` (`AdmissionSpans::whole`). A `<sce:known id>` that sets the
mandatory flag is still `codec/chain-known-id-outside-identity`: the mark is stated apart, once.

### A2. A known identity's encoding is the one its body codec implies

Where the entry codec's variant chooses its arm by bits of the identifier carrier that are all bits of the identity,
whole (its tag is the carrier, read by no peeked byte and with no flag left out), the identity states its encoding:
the arm its bits select reads the bytes after the carrier, which are the body. A body codec, of a `<sce:known body>`
or of a set's `<sce:body>`, agrees with it where it is that arm's codec; it is refused where it is another arm's
codec, or where it is a codec of no arm that presents something for an arm that presents nothing or nothing for an arm
that presents something. An identity whose bits select no arm of a variant with no default is refused where a body is
named for it. The refusal is `validation/attribute-rule-violated` of the attribute that names the codec.

What is not judged, and why: between two codecs that each present something and are no arm's codec, whether the body
is a number or a length and its bytes (the Z64 and ZBuf encodings) is the codec's own reading and no fact the document
states apart from it. Judging it by the shape of the codec's first field would be a guess, and a guess that refuses a
correct document is worse than a check that is not made. Where the arm's own codec is named, the agreement is exact.

### A3. A set reads a known identity's body by a codec of its own (SR12)

`<sce:admission-set name="strict"><sce:body chain="C" id="V" codec="A"/></sce:admission-set>` reads, under that
set, the body of the identity the chain `C` knows as `<sce:known id="V">` by the imported codec `A`, in place of
the document's body codec where it names one, from the same byte (D4). All three attributes are required. The body is
held to every rule of a `<sce:known body>`: the chain states its admission, it knows the identity, its carrier is the
entry's first whole-byte field, the codec is a codec import whose decode takes no input, and its encoding agrees with
the identity's (A2). A set names each identity of a chain once. A body that codec refuses is the entry's refusal
(`Refusal::MalformedBody`), and the bytes it leaves unread are refused where the set refuses them.

`chain` is required although the request's example named only `id`. A set is a value one hook hands every chain of
a frame (D1), chains of other codecs among them, and an identity is an identity of one chain: a codec may hold two
chains that know the same number. An implicit chain would make a document whose meaning changes, or that becomes
ambiguous, when a second chain is added, so the set names the chain as the runtime keys it, by site.

**The form it takes.** `AdmissionSet` gains `bodies: &'static [SetBody]`, each a `SetBody { site, id, codec,
read }`: the chain's site, the identity whole, the name of the codec's document and the read of its view.
`AdmissionSet::body_of(site, id)` finds one, and the judgement asks it before the chain's own body table. Two sets
are equal where their rules and the codecs they read each body by are, not by the address of a read. A chain whose
document reads no body but that a set reads one of is ruled from the byte its body starts at
(`ChainRules::reading(body_at, &[])`). The Rust generator prints, for each set's body, a function of the codec's
module that reads it by the codec's view, and the set's `static` with its bodies. Sets are printed only where views
are: a set is judged only by a view's read (D5), and its bodies read by view types that exist only there. The codec a
set's body names is named in every build of the codec's module and held by none of its types.

**Other surfaces.** The grammar gains the element `<sce:body>` inside `<sce:admission-set>`, the forge AST
`AdmissionSetDecl.bodies` and `SetBodyDecl`, the pseudocode a `body C V codec A` line under its set, and its
reader the same. Every other backend refuses a codec whose chain states admission by name before it reaches a set
(D8), so a set's body, which names a known identity of such a chain, is refused with it.

### Diagnostics

No new diagnostic code (D9). A `<sce:known>` without `mandatory`, or a `<sce:body>` without one of its
attributes, is `validation/missing-attribute`, and the grammar refuses it first where the build checks it
(`xml/schema-validation`). A `<sce:body>` of a chain that states no admission, of an identity the chain does not
know, of a codec no body may be read by or that disagrees with the identity's encoding, and one identity named twice
in a set are `validation/attribute-rule-violated` of `chain`, `id` or `codec`. Making `mandatory` required is
not additive on the grammar and the forge AST; both are pre-release (SCE_WIRE_CONTRACTS.md), where that is allowed.

### Alternatives rejected

- **A mark as a rule beside the identity** (`ChainRules` holding a table of `KnownMark { id, mandatory }`, the
  identity still read with its flag cleared, an identity that states no mark known whatever its flag says). This was
  the first form of SR11. It keeps two readings of one identity, matches neither upstream reader where the mark is not
  written, and adds a second table and a second lookup that only restate the first table's keys.
- **An optional `mandatory` with a default.** Either default is wrong for one of the two kinds of extension a
  protocol declares, and silently so: a document that forgot the attribute would read as a document that chose.
- **An explicit `encoding` attribute on `<sce:known>`.** The identity's own bits already state the encoding where
  the entry's carrier holds one; a second statement could only agree with them or contradict them. What can disagree
  is the body codec, and A2 judges that.
- **Judging the Z64 and ZBuf encodings between codecs of no arm by their fields.** A guess at what the codec reads,
  which would refuse correct documents.
- **A set's bodies kept in the chain's rules, keyed by the set.** The set's meaning would live in each chain's
  `static`, its equality would be one of addresses, and a hand-built set could not name a body. A set's own table,
  keyed by site and identity, keeps a set one value.
- **`<sce:body id>` with the chain implied.** Ambiguous where a codec holds two chains that know one number, and a
  document's meaning would change when a chain is added.
- **A set that may read the body of an identity the chain does not know, or by a codec of another encoding.** A set
  chooses how lenient a reader is with what the protocol leaves to it; which identities exist and how their bodies are
  framed is the protocol's, stated once by the chain.
- **Printing the sets' `static`s where no view is printed.** Nothing would judge by them, and their bodies' reads
  name view types that build does not print.

### Fixtures and tests

`codec_admission_push` states its shared memory entry `0x02` mandatory and its timestamp and source info not, and
names the set `audit`, which reads the source info's body by `codec_admission_source_info_zid`, a codec that reads
its length and `zid` and leaves the rest unread. `codec_admission_request` states its QoS entry `0x21` not
mandatory and its target `0x24` mandatory (`0x34` on the wire), and keeps the target in `target`.
`forge_chain_admission_sets.rs` holds each set to a QoS entry marked mandatory, a target entry not marked, a shared
memory entry not marked (read past, kept nowhere) and the audit set's body read and its unread bytes refused; the
corpus case of `codec_chain_admit` whose known identity `0x1` is sent marked mandatory is refused there
(`numerical_reference.json`, written again by `gen_cases.py`). The generator's tests hold the required mark, the
set's bodies and every refusal above.

## Amendment (2026-12-17): a known body is read by its codec's view, once for each body codec (SR20)

Requested by a downstream consumer, 2026-12-17, measuring its client image. D4 read each known body by a generated
function, one for each chain and identity (and, for a set's body, one for each set), each the same call of the same
codec; where the body codec's view is the codec itself, that call reached the builder form of the codec (`read_into`
of its `In<Lent>`), a read the image linked for nothing else. Every such function read one codec in one way, so
the image held one copy of the read for each place that named it.

**Decision.** The `read` of a `KnownBody`, and of a set's `SetBody` (A3), is `read_body::<W>`, the runtime's one
read of a body, at `W`, the walk every list of the body codec reads its entries by (`{Codec}Walk`, ADR 0136,
ADR 0140): it reads the codec's view as a list of that codec reads each entry and drops it. One instance is
linked for each body codec, whatever the chains, identities and sets that name it, and it is the read an image
that keeps an entry of that codec links already. No generated function reads a body: a chain's rules, a shared
admission (ADR 0229, D9) and a set's bodies name the instance by the path of the body codec's module. A body
codec is one whose decode takes no input (D4), so its walk carries none and is always printed beside its view.

What a body is, which bytes it occupies, the order of the judgement (D5), what a refusal records and the bytes a
body leaves unread are unchanged: the read is the same read of the same codec from the same bytes, so every byte
case and every verdict stays as it was. Two `SetBody` values stay equal by their codec's name, not by the address
of their read (A3).

**Alternatives rejected.** One generated function for each body codec, printed in the module of the codec's
first chain or the set's module of shared bodies: it is a copy of what the runtime can state once for every
codec, and it would need a home that every chain naming the codec can reach in every build. Reading the body by
the codec's builder form, as the alias views did: it links a read the image needs for nothing else.

**Tests.** `a_chain_is_admitted_by_a_set_its_reader_chooses.rs` holds a chain's rules, a view's table and a set's
body to `read_body` at the body codec's walk and refuses a printed read function;
`a_set_prints_an_admission_its_chains_state_alike_once.rs` holds a shared admission and an admission printed alone
to the same read; `shared_admissions.rs` holds the context of a shared admission to the read its codec answers;
the runtime's `chain` tests read every known body by `read_body`.


## Amendment (2026-12-20): a known body is read once in a walk, and its view handed to the hook

Requested by a downstream consumer, 2026-12-20: a known entry's body was read by the judgement and read again by the
hook that needed its value. The body is now read once, after the entry's judgement and before the entry is shown, by
a type the generated codec declares for the chain, which reads it by the codec the set names or the document's, at
the runtime's one read of a known body (`read_known_body` at the codec's walk), and hands the view it read to the
hook (`BodyHook`). The chain's rules, a shared admission and a set's bodies hold no read, and `read_body`,
`KnownBody` and `BodyRead` are gone (docs/adr/0225, D7, second amendment of 2026-12-20). What a body is, which
bytes it occupies, the order of the judgement (D5), what a refusal records and the bytes a body leaves unread are
unchanged.

## Amendment (2026-12-17): a reader's set may refuse every entry its chain does not know (SR26)

Requested by a downstream consumer, 2026-12-17, whose reader of one kind of frame admits nothing it has no name for
and so kept a hand-written judge beside the sets. D1's sets say what an unknown entry marked mandatory does, and an
unknown entry not marked is read past by every one of them.

**Decision.** The Rust runtime's `AdmissionSet` gains `refuse_unknown`: an entry of an identity the chain does not
know refuses the frame whether it is marked mandatory or not. `AdmissionSet::DOCUMENT` and every set a document names
hold it `false`, so every read judges as it did. A reader makes the set that holds it of any set it has, in a
constant: `static CLOSED: AdmissionSet = ADMISSION_STRICT.refusing_unknown();`, and names it on its cursor
(ADR 0229, D2). The order of the judgement (D5) is unchanged: the rule is read where the identity was not found, after
the mark, so a marked entry is refused as `Refusal::UnknownMandatory` as before, and one not marked as the new
`Refusal::Unknown`.

It is a reader's and not a document's: whether a peer may send what the document does not name is said by who reads,
and the sets of a document are what its readers share. The other backends' runtimes do not hold it; a
`<sce:admission-set>` attribute that states it is to be added with all of them at once, since a document's set reads
the same on every backend.

**Tests.** `a_set_may_refuse_every_entry_its_chain_does_not_know` and
`an_admission_judges_alike_whether_it_holds_its_identities_as_bits_or_listed` of the runtime's `chain` tests, and
`a_readers_set_may_refuse_every_entry_a_chain_does_not_know` of `forge_chain_admission_sets.rs`.

## Amendment (2026-12-27): a read names the kind of its admission as a type, and no set is one

A downstream consumer found that the alternatives above still refuse "the set as a type parameter of the read" while
the Rust runtime reads by `SceCursor::read_frame_by(admission, hook, read)` with `S: Admission`, a type parameter of
the read (ADR 0225, D7, ninth amendment as amended 2026-12-23), and a dispatch by one of its own (ADR 0202, amendment
of 2026-12-25). Neither record said that it reversed this one.

**What was refused.** A type for each set, so that a program that reads by three sets holds three instances of the
scan of every chain. ADR 0195 (decision 2) had just made the judge of a scan a value because its type made the count
of instances grow with the sites, and a set as a type would have made it grow with the sets.

**What is there now.** `Admission` is sealed and has two types: `ByDocument`, which holds no set, and
`BySet(&'static AdmissionSet)`, whose set is a value. So the count does not grow with the sets a document names or a
reader makes: every set but the document's own is read by the one type `BySet`, and its walk is the shared walker,
which judges by the set the reader carries, as decided here. This part of the refusal stands: there is no type of a
set.

**What is reversed.** The parameter is there, and it does make instances. The hook of a read is handed as
`JudgedBy<S, H>`, so the read of a view is made once for each kind of admission named over it: a program that names
both reads each such view by two instances, and holds the walker beside the straight read. A read whose hook names no
admission is an instance of its own beside them, as it was before. This record refused the parameter without weighing
that a kind can bound the count at two.

**What is measured in its favour, and what is not.** The figures are the consumer's, and ADR 0225 holds them:

- the straight read by the document's set, written by hand at the call site, took a get from 11,418 to 10,643
  instructions. That is a measurement of the consumer's spike and not of this repository's code;
- the first form of the ninth amendment, which chose the straight read by a test at run time and had no type
  parameter, put 1.2 to 2.5 KB more in each of its images, since every hot site linked the walker in its other branch.
  That is the measured ground for a type over a test;
- the images whose reads name `ByDocument` are measured since, 2026-12-25, each against the consumer's older pin and
  with every amendment between them in the figure. No image was built that differs in the type alone, so what the type
  saves by itself is not measured;
- what a program that names both kinds pays for the second instance of a view's read is not measured either.

So the reversal rests on the cost measured of the alternative it replaced and on a bound of two that the sealed trait
holds, and not on a measurement of the type alone. The decision and its tests are in ADR 0225, D7, ninth amendment.

## Amendment (2026-12-31): a chain states what the document's own rules do with the value it reserves

Requested by a downstream consumer, 2026-12-28, whose reader refuses the reserved encoding whichever rules it reads
by. A read that names no set judges by the document's own rules, and D2 gave those one answer for every chain: the
reserved value is read. So the reader named a set whose one difference from the document's rules was that value, and
paid for a set carried through the read where the document's rules are the straight read (ADR 0225, D7, ninth
amendment).

**Decision.** `<sce:tlv-chain reserved-flag reserved-value reserved="refuse|read">`: `reserved` is what the chain's own
rule does with an entry of the value, stated only beside the two attributes that name it. `read` is the default and
what every document says that does not write it. `refuse` refuses the entry where the read is judged by the document's
own rules, first, as D5 orders it.

A set's rule of the reserved value is one of three, and no longer a boolean: it reads it, it refuses it, or it leaves
it to the chain. The set of the document's own rules leaves it; it judges chains of several codecs, its own answer
could be right for one of them only, and each chain now has one. A set a document names never leaves it: its
`reserved` stays `refuse` or `read` with `read` the default, so no document changes its meaning, and a reader who
names a lenient set still reads what the chain's own rule would refuse.

**What it is in each runtime.** The set's field is `reserved`, of an enum `ReservedRule` (C11:
`sce_forge_reserved_rule_t`); the chain's rules hold whether the chain refuses. One function of each runtime answers
whether an entry is refused for the value, by an exhaustive match of the three.

- On Rust the chain's rule is a call in the constant of its admission (`ChainRules::refusing_reserved`), which panics,
  at compile time, of a chain that reserves nothing. An admission holds, in a byte that was padding, the bits of the
  rules it refuses by, so an entry is judged by one test of the set's rule against them. The straight read asks
  whether any chain of the codec's table refuses (`ChainTables::REFUSES_RESERVED`, a constant), and where none does
  its set is one that reads the value, so the test is no code.
- The other runtimes hold it as a boolean of the chain's rules: beside the shift on C11 and C++, in what was padding,
  and as a field the generated file writes only where it is true on Go, Kotlin, Python and Swift.

A Rust codec none of whose chains states it is generated as it was, but that the sets its document names are written
with the enum where they held the boolean.

**What it weighs.** On x86_64, in the images `a_no_heap_image_reads_its_declarations_in_a_held_size.rs` holds, a
declaration of nine arms, every chain of which states `refuse`, reads in 48 bytes of code more than the same
declaration that does not (5,903 to 5,855 where the build names a chain, 5,439 to 5,391 where it names none), and in
the same frame (448 and 384). The four images that do not state it weigh to the byte what they weighed. RAM is not
measured by that test; a chain's rule is a constant and adds no `static`.

**Alternatives refused.**

- *A fourth word of the document for its sets, `reserved="as-stated"`.* A named set exists to say a rule whatever the
  chain says; one that leaves it is the document's own.
- *The document's own rules refuse every reserved value.* It would refuse frames that documents in use read.
- *The reserved value as an unknown mandatory identity.* The reserved value is judged first and refuses an entry that
  is not marked mandatory; an identity does neither.

**Tests.** The runtime's `chain` tests hold every admission, set and entry to a verdict worked out apart, the four
reads (the walker and the straight read, each through a cursor and in place) and an observer's, and refuse rules that
refuse a value they do not reserve. `codec_admission_request` states `refuse` and `codec_admission_push`, whose
chain it carries, states nothing: the corpus holds, on every backend, an entry of the value on each, marked mandatory
and not, by the document's rules and by every set.
