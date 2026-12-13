# ADR 0225 — A set prints an admission its chains state alike once, and a view keeps its chain's entries by one judge its table of slots instructs

- Status: Accepted (2026-12-11, at a downstream consumer's request, under the owner's standing rule: the most
  long-term correct structure, textbook in its foundations, cost ignored; decided, not asked).
- Date: 2026-12-11
- Requested by: a downstream consumer, 2026-12-11, measuring the size of its image. The generated Rust codecs of
  one of its builds grew two images by about 2.5 KB each, and two parts of that growth were measured: (S1) the
  `static` admission of each chain, 27 of 64 bytes each, ten of them holding one value (no known identity, one
  reserved value) and two others another; (S2) the judge each printed view declares beside its scan to keep the
  entries it names a field for, one monomorphic `Judge` impl per view and per form, 144 to 222 bytes each.
- Scope: the Rust generator's chain views (`sce-build/src/forge/generator.rs`,
  `sce-build/src/forge/generator/rust_view.rs`), the count of a generated set
  (`sce-build/src/forge/body_reads.rs`, `sce-build/src/forge/shared_admissions.rs`), the Rust codec template
  (`tools/codegen/templates/forge/rust/codec.rs.jinja2`) and the Rust runtime's chain scan
  (`backends/rust/forge-runtime/src/chain.rs`, `backends/rust/forge-runtime/src/table/walker.rs`).
- Amends: docs/adr/0180, D6 (how a printed view keeps an entry of its chain); docs/adr/0173, decision 5 (where a
  chain's admission is printed); docs/adr/0227 (a view a set reads alike with others is stored whole, D4);
  docs/adr/0126 (a head a set writes alike with others is written by one body, D5).
- Related: docs/adr/0137 (a fact of the set is counted once and handed to each generation); docs/adr/0140 (a hot
  body is printed a second time as a form held in place); docs/adr/0195 (the judge is a value the scan is handed);
  docs/adr/0199 (admission sets, reserved values, bodies, features).

## Context

A chain that states which entries it admits is judged by a `ChainAdmit` its view's scan table points at
(docs/adr/0173, decision 5). Each chain printed its own `static`, named after its codec and field. A Rust
`static` is an item with an address of its own, which the compiler and the linker never merge with another of
equal content, so a set whose chains state one admission held that one value once per chain. The admission is a
value of the chain's entries, not of the chain's site: two chains of one entry codec that state the same known
identities, the same spans and the same reserved value judge every entry alike.

A printed view keeps the last entry of each identity it names a field for (`<sce:known keep>`,
docs/adr/0180, D6) in the one scan of the chain its read makes. The scan is handed one judge as a trait object
(docs/adr/0195), and each view declared a struct of its own, `Noted`, whose `judge` read the entry's identity
and compared it with each kept identity in turn. Every such struct is a type, and its `judge` an instance, of its
own; a hot body is printed a second time as a form held in place (docs/adr/0140), which declared a second one. What
differed between the instances was data: which identities a view keeps, and in which of its locals.

A second question was asked: whether the loop that fills the kept slots and the `Noted` judge are two linked
mechanisms of which one makes the other redundant. They are one: the two places in a generated module that fill
kept slots are the `Noted` of the view's read and the `Noted` of its form held in place, the one text printed
twice. A view its table reads keeps an entry by a different mechanism, the `KeptEntry` places its `ChainAdmit` carries,
which the runtime's walker copies the entry into (docs/adr/0180, D6); a printed view does not use it, and this
decision does not change it.

## Decision

### D1. An admission two chains of a set state alike is printed once, in its entry codec's module

What the chains of a generated set state alike is a fact of the set, counted once with the sites its bodies are
read from (`BodyReadSites::count`, docs/adr/0137) and handed to each generation. For each chain of a codec
generated with its view whose admission resolves over an entry codec of the set, the count takes the admission's
value (`SharedAdmission`): its known identities, ascending, each with its repeat rule and the build feature it is
known under; the identity's shift and mask; the mandatory mark's bit; the reserved range and value; and, where a set
of the chain's document reads a body of it by a codec of its own, the byte bodies start at. Nothing of the chain's
site is part of it: not its codec, its field, or the fields it keeps entries in.

An admission two chains or more of one entry codec state is printed once, in that entry codec's module, as
`pub(super) static CHAIN_ADMIT_<digest>` with its rules `CHAIN_RULES_<digest>` where it has any. The digest is
the first 64 bits of the SHA-256 of the value's canonical text, so the name of an admission does not move when a
chain joins or leaves the set. Every chain over an entry codec already names its module as a sibling
(`super::<entry>`), which is where the chain's scan table and keep name the shared admission; the chain prints
no `static` of its own. Two values of one entry whose digests agree are both left with their chains.

An admission one chain states stays with that chain, as it was: moving it would save nothing. An admission that
reads a body by a codec its document names is never shared, since the read is a function of that chain's own
module. A document generated alone is a set of one and shares nothing. The shared `static` is `#[allow(dead_code)]`:
a chain whose view the build states as a table judges by the table's own constants and names none, so a build may
hold a shared admission no chain names, which the linker removes.

### D2. A view keeps its chain's entries by one judge its table of slots instructs

The runtime holds the one judge that keeps entries, `KeepByIdentity<'n, E>`, generic over the entry type only. A
view states its keep as data: the admission an identity is read by, the place of the carrier it is read off, a
`&'static [(u64, usize)]` of each kept identity, whole, and the slot it is kept in, and the slots, a
`[Maybe<E>; N]` local. An identity known only in a build with a feature has its row under the feature's `cfg`,
as it has in its admission (docs/adr/0199, D3), which replaces the `knows` check each kept step made. After the
scan each slot is taken into the local of its field, so the view's value is built as before.

A view that holds its chain as its first entry and the list after it (an always-present chain of one entry or
more, such as one that ends at the entry whose flag is clear) keeps that first entry in its scan too. Where it
also keeps entries by identity, the keep holds the first entry as well (`keeping_first`), so keeping the first
entry is no reason to declare a judge. Where it keeps nothing else, the runtime's keep of the first entry,
`KeepFirst<'n, E>`, also generic over the entry type only, keeps it, and `KeepByIdentity` holds that same keep for
its first entry. A site whose scan only keeps hands the keep alone and declares no struct and no impl. A site that
also judges by the list's law or notes a later gate's kind declares `Noted` as before, which holds the keep as a
field and hands it each entry. A view's read and its form held in place hand the one judge, so the
answer to the second question is that both places keep by one function, and nothing is left to remove.

### D3. A chain's scan is handed its site beside its table

Amendment of 2026-12-13, at the same consumer's request: the scan tables of ten chains of one image differed only
in the site they named. A chain's site, the codec and field a hook is shown each entry at (docs/adr/0171), is a
value of the read that scans the chain, not of the chain's rule. `ChainScanTable` holds the rule alone, how the
chain ends, its depth, the bits of its entry's carrier that end it and its admission, and `walk_chain_with` is
handed the site as a value beside it. A chain a table states names its site in its row (`Form::Chain`'s `site`),
which the walker hands each entry's show and admission. No answer of a scan moves: the hook is shown each entry at
the site it was, and a refusal names the codec it named.

A scan table is then a value of the set as an admission is (D1). The count takes, for each chain of a codec
generated with its view whose entry codec is of the set and whose scan reads its rule as data, the table's value
(`SharedScan`): how the chain ends, its depth, the flag's bits, the carrier's place, the inputs each entry is
handed and the admission, which is named by its own digest. A table two chains or more of one entry codec state is
printed once, in that entry codec's module, as `pub(super) static CHAIN_SCAN_<digest>`, the first 64 bits of the
SHA-256 of its canonical text, and each such chain's scan names it there beside the chain's own site. A table that
judges by an admission is shared only where its admission is, so it points at the admission printed beside it; one
whose admission stays with its chain stays with it too. A table one chain states, a chain whose scan reads its rule
as a type, a chain whose view the build states as a table, and every chain of a document generated alone print
what they printed. The shared `static` is `#[allow(dead_code)]` for the reason D1 gives.

### D4. The views of a set read alike are read by one body

Amendment of 2026-12-13, at the same consumer's request: a set of message bodies of one wire form (a header, a
ZInt identifier, a wire expression and a chain of extensions) printed one view read per codec, the same code but
for the codec it named, and the bodies with no wire expression and the closing body each another such family.

Two codecs of a set whose models are one but for their name, their source line, their test vectors and the default
of each flag (`value`, which a write writes and no read reads), and whose imports are one but for their paths, read
a frame alike. The shape is counted with the set (`SetViewReads`, beside D1 and D3): each codec generated with its
view whose read names its own codec only by its chains' sites is keyed by that model and those imports, each
import by the codec it names, and the codecs of one key are a group. A codec is keyed only where its read names
nothing of its own beyond its sites: no variant, grammar, CBOR map, content line, admission set, repeat or
enumerated field, and each chain scanned by a table its set shares (D3), whose admission is shared with it (D1).

At its generation each codec of a group reads, of the set, which codecs of its group its build prints alike: none
hot (docs/adr/0140), a table (docs/adr/0180) or inlined at every site (docs/adr/0136), each printed in the crate of
the set, their fields read in one form, and no merge of a feature's two texts. Of those, the first by name prints
the body as `pub(super) fn read_shaped_<digest>`, out of line (docs/adr/0137), handed the site of each chain as a
parameter (`_site_<field>`) beside the scan's table, and each, the first among them, reads by it: its
`read_with` passes its own sites and builds its view of the fields the body read. `read_into_with` stores that
value whole, as a view read by its table does (docs/adr/0227, which this amends for such a view: a body read alike
by several views is not printed a second time to be read in place). The digest is the first 64 bits of the
SHA-256 of the body's parameters and text, which each codec of the group renders as the first does and names the
body by, so a codec whose read would differ names a body that does not exist and its build is refused by the
compiler, never read by another's body.

What a read answers does not move: each field is read as it was, each refusal is the one it was, and each chain's
entries are shown to the hook at the codec's own site, which names the codec a refusal is told of. A codec of no
group, of a group of one live codec, or of a document generated alone reads by its own body as before.

A shape that differs only in a value its read takes from the frame, such as a wire expression's mapping read off
the header in one codec and fixed in another, is another shape: the value is a part of the import's dispatch, and
reading it as data would make the body read a flag a codec does not have.

### D5. The heads of a set written alike are written by one body

Amendment of 2026-12-13, at the same consumer's request, measuring the write side: the envelopes of one wire form
(a header, a ZInt identifier, a wire expression and a chain of extensions, before a variant read off the next
byte) printed one `write_envelope` per codec (docs/adr/0126), the same code but for the names of their fields.

A codec whose writes before its variant's body read its fields alone prints them apart (docs/adr/0126), over the
values its fields hold. Two such heads write alike where the codecs' models are one less their variants, their
imports one less those only an arm names, and the fields the head reads only as a value (an integer of a fixed
width or a ZInt, no carrier of flags, no gate, no length, no body, no fixed value) named apart, where nothing else
of the codec names them. The key is D4's (`shape_key`) of that model, each such field renamed by its place, and the
shape is counted with the set (`SetHeadWrites`, beside D4). A codec is keyed only where its head names nothing of
its own: its generation prints the head apart, it lowers no form to its parts, no parent sets a flag of it (whose
type, `{Codec}Overrides`, is its own), and no list it holds is held to a law or placed by identity, whose types are
named after it. Whether a codec's head is so is answered by its own generation, read once with its imports when the
set is counted, as whether a table states it is (docs/adr/0203).

At its generation each codec of a group reads which codecs of its group its build prints alike: none a table, each
printed in the crate of the set, their fields written in one form (each cold, or none), and no write asked inlined
(`--inline-encode`) and no merge of a feature's two texts. Of those, the first by name prints the head as
`pub(super) fn write_shaped_<digest>`, out of line as a body two codecs write by is, each parameter named by its
field's place (`_s<place>`), and each, the first among them, calls it with its own fields before it writes its
arm's body. The function returns the sink's error alone where nothing in the head refuses, whatever the arms can, so
the text does not move with the arms. The digest is D4's, of the function's signature and text; a codec whose head
would print otherwise names a body that does not exist, and its build is refused by the compiler, never written by
another's body.

What a write writes does not move: each byte, each refusal (a `CodecError` variant, which names no codec) and the
order of each chain's entries are what the codec's own head wrote. A codec of no group, of a group of one live
codec, or of a document generated alone writes its head by its own `write_envelope` as before.

A head that differs in a field a part of the codec reads by name, such as a length another field is measured by, is
another shape: the field's name is a part of the text that reads it. A head of another field list, such as an
envelope with no identifier or with a field of another width, is another shape too, however alike its bytes look.

## Alternatives

- **Merge equal `static`s after generation, by the linker or a pass over the generated text.** Rejected: a Rust
  `static` has an address of its own and is never merged by the toolchain, and a text pass would decide a fact of
  the set after the generation that owns it.
- **Print every admission as a `const` and let the compiler promote it.** Rejected: a promoted constant is placed
  where each use is and is merged only when the compiler sees both uses in one unit, which it does not for sibling
  modules of a crate compiled in parts, and the scan table that points at it needs one address.
- **Number the shared admissions of an entry in order.** Rejected: a number moves when a chain joins the set, and
  every chain that names one moves with it. A digest moves only with the value.
- **Keep a closure per view.** Rejected: each closure is a type of its own and its call an instance of its own, the
  cost measured.

## Tests

- `backends/rust/forge-runtime/src/chain.rs`, `tests`: the keep keeps the last entry of each named identity in
  its slot and nothing of another; it keeps by the identity whole, its mandatory mark among its bits; two keeps with
  different tables keep by one function; the keep of the first entry keeps a chain's first entry once.
- `sce-build/src/forge/shared_admissions.rs`, `tests`: an admission two chains state is shared and one a single
  chain states is not; the name is the digest of the value, and each part of the value moves it; an admission that
  reads a body by a codec its document names is never shared.
- `sce-build/tests/a_set_prints_an_admission_its_chains_state_alike_once.rs`: a set of two chains of one admission
  and one of another prints one admission in the entry's module, which both chains' scans and keep name, and the
  one scan table both state, pointing at it, which each scans by at its own site (D3), and the third prints its
  own; no chain of the set declares a judge, the one that keeps nothing keeping its first entry by
  `KeepFirst`; a set where one chain states it and a document generated alone share nothing; the set
  compiles with `rustc` and its chains are judged by the shared admission as each would be by its own.
- `sce-build/tests/a_chain_states_which_entries_it_admits.rs` and
  `sce-build/tests/a_chain_is_admitted_by_a_set_its_reader_chooses.rs`: a view that only keeps declares no judge,
  and its keep's table holds each kept identity whole, in its slot, a featured one under its `cfg`.
- `backends/rust/forge-runtime/src/chain.rs`, `tests`, and `table/walker_tests.rs`: a scan is handed the site
  its hook is shown each entry at, and the table's row names it.
- `sce-build/src/forge/shared_view_reads.rs`, `tests`: two codecs that differ in their name and a flag's default
  have one shape, one whose identifier is of another width another; a body is named by the digest of its text.
- `sce-build/tests/a_set_reads_the_views_of_one_shape_by_one_body.rs`: three codecs of one shape are read by the
  one body the first prints, each handing its own site, and a fourth of another shape and every codec generated
  alone by its own; the set compiles with `rustc` and each view reads the frame and shows each entry to its hook
  at its own codec's site.
- `sce-build/src/forge/shared_head_writes.rs`, `tests`: two heads that differ in their codec's name, a flag's
  default, the name of a field read only as a value and their arms have one key, one whose identifier is of another
  width another, and a codec with no variant none; a field another part of the codec names keeps its name.
- `sce-build/tests/a_set_writes_the_heads_of_one_shape_by_one_body.rs`: two envelopes of one head shape write it
  by the one body the first prints, each with its own fields, and a third of another shape and every envelope
  generated alone by its own `write_envelope`; the set compiles with `rustc` and each envelope writes again the
  frame it read.
- `sce-build/src/forge/shared_scans.rs`, `tests`: a scan table two chains state is shared and one a single chain
  states is not; the name is the digest of the value, and each part of the value, its admission among them, moves
  it.
- `backends/rust/forge-conformance`'s `forge_chain_admission` and `forge_chain_admission_sets` read the views
  that keep, with and without the `gated-known` feature.

## Consequences

- A generated tree whose set holds two chains or more of one admission over one entry codec moves: the entry's
  module gains the shared admission and each such chain loses its own. No golden of the tree holds such a set.
- Every printed view that keeps an entry moves: its `Noted` is gone or holds the keep, and its kept locals are
  slots. A printed view that keeps its chain's first entry and nothing else moves too: its `Noted` is gone where
  the site neither judges by a law nor notes a kind, and holds `KeepFirst` where it does.
- Every generated Rust codec with a chain its view scans or its table states moves: its scan table names no site,
  and its scan or its row names it. A set whose chains of one entry codec state one table prints it once in the
  entry's module, and each such chain prints none.
- A generated tree whose set holds two codecs or more of one shape moves: the first prints the one body and each
  calls it. No golden of the tree holds such a set.
- A generated tree whose set holds two envelopes or more of one head shape moves: the first prints the one head and
  each calls it, and none of them prints `write_envelope`. No golden of the tree holds such a set: the tree's
  request has a flag a parent sets, and its response another field list.
- A reader of a generated module finds a shared admission by its name in the entry codec's module; the chain's
  doc comment says where it is.
