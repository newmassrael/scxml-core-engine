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
  (`backends/rust/forge-runtime/src/chain.rs`, `backends/rust/forge-runtime/src/table/walker.rs`); by D6, the
  module of a set's shared bodies (`sce-build/src/forge/shared_bodies.rs`, `compile_rust_shared_bodies` of
  `sce-build/src/lib.rs`, `generate --with-imports` of `sce-build/src/cli/mod.rs`) and the Rust templates
  `shared_view.rs.jinja2` and `shared_bodies.rs.jinja2`.
- Amended: 2026-12-14 (D6: a body a set shares is printed in a module of the set no codec's gate covers, its
  signature names no codec of its group, and a function's name holds its digest in lower case).
- Amended: 2026-12-17 (D2: the scan keeps and notes by the rank its admission reads, at a downstream consumer's
  request SR19).
- Amended: 2026-12-17 (D1 and D3: a scan is handed its admission beside its rule, and a set prints each rule its
  chains state once, in its module of shared bodies, at a downstream consumer's request SR25).
- Amended: 2026-12-18 (D7: a chain's read walks it through its hook, handed the rule of its site and a keep that
  holds what the read keeps and notes; a chain that carries a value is scanned by its table, at a downstream
  consumer's request for one chain walker per image).
- Amended: 2026-12-20 (D7: the runtime's walkers judge each entry by one call to its admission, which notes only
  the identities whose repeat it refuses, at a downstream consumer's request to spend fewer instructions on the
  judgement of an entry).
- Amended: 2026-12-20 (D4: the arms of a dispatching codec that are one shape are read by one body whatever their
  build makes of them: a view that reaches no chain, the entry points of a hot body, and a codec its build lists as a
  table whose forms no table states, at a downstream consumer's request for one read of its declarations alike).
- Amended: 2026-12-22 (D7, eighth amendment: the keep holds a keeper of bodies as a type, which keeps the body of
  a kept identity as its codec's view where the walk reads it, docs/adr/0180, D6, amendment of 2026-12-22; at a
  downstream consumer's request to read such a body once).
- Amended: 2026-12-22 (D7, ninth amendment: a read by the document's own set reads each chain straight, the walker's
  loop with that set a constant, held in place at a site of a codec its build declares hot; at a downstream
  consumer's request to read the chains of a get in fewer instructions). Amended 2026-12-23: the admission of a read
  is a type its caller names (`ByDocument`, `BySet`, `SceCursor::read_frame_by`), not a test of the reader's set
  at run time, so an image whose reads all name the document's set links no walker.
- Amended: 2026-12-25 (D7, tenth amendment: which bodies a view keeps as their views, and where, is data its read
  hands the walk, of one type for the set's bodies, in place of the eighth amendment's keeper type for each view; at a
  downstream consumer's request, whose images that type grew by 5,792 to 8,048 bytes).
- Amended: 2026-12-25 (D7, eleventh amendment: what the ninth and the tenth amendment cost the images of the same
  consumer, read off their listings part by part, and the parts of it that bought nothing taken back; the loop of a
  chain is held in place where its build names the chain, and no longer wherever its codec is hot).
- Amended: 2026-12-26 (D7, twelfth amendment: the rest of that account's copies that stood at sites no build names; the
  rank of an entry is read by one function out of line, a keep of no bodies is one null word, and an entry is copied
  into its slot once).
- Amended: 2026-12-26 (D7, thirteenth amendment: where a chain's first entry ends is held with that entry, by the keep
  of a view that holds it apart, and no walk asks whether an entry is the first counted: a compiler that sees the
  question answered alike in every turn but the first holds the loop twice).
- Amended: 2026-12-26 (D7, fourteenth amendment: a walk that is refused leaves its chain without judging how it ended,
  so no turn of its loop reads what the turn before it declared, the second state for which a compiler held the loop
  twice; and the frame probe holds the walks of its set to five by type, where three was the compiler's fold).
- Amended: 2026-12-26 (D7, fifteenth amendment: the site of a chain its build names reads the chain's one last entry
  in place, before the walk its set shares, and holds no loop; a name asks for a chain that knows one identity, and
  reaches the arms read by one body with the named one; at a downstream consumer's request to read a chain of one
  entry in place for the bytes of one entry). Amended 2026-12-27: the body of that entry is judged by the step every
  walk calls, and no longer where the entry is read.
- Amended: 2026-12-26 (D7, sixteenth amendment: a chain's site is a number, the digest of its two names, held by the
  rule by value, so no constant of a chain holds an address; a set two of whose chains are one number is refused on
  every backend, and one function answers the names; at a downstream consumer's request to have the relocated data of
  its chains gone).
- Amended: 2026-12-27 (D7, seventeenth amendment: a set's body names its codec by a number over the codecs of every
  generation, and a read none of whose codecs has it refuses the entry by name, where it read the body by whichever
  codec stood at the place).
- Amended: 2026-12-28 (D4: two views are of one shape where their fields agree in order, type and gate; where an input
  of a codec they embed comes from, and the place that codec is read into, are handed to the shape's read; at a
  downstream consumer's request for one read of its declarations of a key expression and of a token). Amended the same
  day: the place of every field is, and the read answers nothing, for the stack a value read asks of its caller.
- Amended: 2026-12-26 (D4 and D6: arms that know other identities are read by one body; what a chain knows and what a
  view keeps of it are handed to the shape's read, and a read that names a codec some builds leave out is shared by
  none, at a downstream consumer's request for one read of its undeclarations alike). Amended 2026-12-27: what the
  shared bodies weigh in an image with no heap, the three causes for which such an image had grown, and the test that
  holds its size.
- Amended: 2027-01-01 (D4: the one read of a shape is `#[inline]`, not `#[inline(never)]`: sharing a read's source
  does not decide whether a view's read holds it, at a downstream consumer's refusal of a pin that added a call to
  each declaration it received).
- Amended by: docs/adr/0229 (2026-12-14): a backend other than Rust prints each set and each chain's rules as
  constants of the codec's own header.
- Amends: docs/adr/0180, D6 (how a printed view keeps an entry of its chain); docs/adr/0173, decision 5 (where a
  chain's admission is printed) and decision 4 (a chain that carries a value keeps no typed rule, D7);
  docs/adr/0195 (the judge is a value the keep holds, D7); docs/adr/0227 (a view a set reads alike with others is
  stored whole, D4);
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
(`super::<entry>`), which is where the chain's scan and keep name the shared admission; the chain prints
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

Amendment of 2026-12-17, at a downstream consumer's request (SR19): the keep above read each entry's identity a
second time, after the admission had read it to judge the entry, and a later gate on the chain (`has`) was noted
by a third test of each entry in a `Noted` judge the view declared. Both now read the rank the admission found.
`ChainAdmit::admit` answers, beside whether the entry is shown, the rank of its identity among those the chain
knows (`EntryAdmitted`, `ChainAdmit::rank`: the bits below it of a dense admission, its place in a listed one), and
`ChainAdmit::noted` answers the same without judging for a hook that reads for an observer. `walk_chain_with` is
handed a `Kept<'n, E>` beside its judge, which replaces `KeepByIdentity`: the slot of each rank and the slots,
and, where a gate asks for an identity, the kind of each rank and where the first entry of each kind stands
among the entries counted. The entry is moved into its slot once the walk has carried what it carries, so the
keep copies nothing and calls nothing, and an entry the admission refused is neither kept nor noted, since it is
not counted. A view states each table as a constant the admission makes,
`&const { <ADMIT>.by_rank::<N>(&[(identity, place), ...]) }`, `N` the count of the identities the document
knows; `by_rank` leaves out an identity this build does not know, so the rows carry no `cfg` and a table that
names a place no view has does not compile. The view's notes of the chain are made after the scan of the count it
answers and of the first entry of each kind (`ChainNotes::scanned`), so a gate, and a group of the codec that
places a part by where the first entry of a kind stands (docs/adr/0180, D6), read what they read before; the
view declares no `Noted` for them. The kinds are noted by rank only where the admission knows every identity
the gates ask for in every build and the identity a gate compares is the whole one the admission reads (the
mandatory mark among the bits of `entry-id`, read from its lowest bit); elsewhere they are noted entry by entry
as before. No byte case moves: the slots hold the last entry of each identity, a gate reads whether one was
counted, and a part is placed where it was. Held by `chain::tests` in the runtime
(`a_rank_is_an_identitys_place_among_those_the_chain_knows`,
`notes_taken_by_rank_answer_as_notes_taken_entry_by_entry`) and by
`a_gate_on_an_identity_the_admission_knows_reads_the_notes_the_scan_takes_by_rank` in
`sce-build/tests/a_chain_states_which_entries_it_admits.rs`.

Amendment of 2026-12-17, at the same consumer's request (SR27; docs/adr/0229, D8): the rank is an identity's place
among those the document states, in every build, so a gate on an identity known under a feature is noted by rank as
any other, and `by_rank` gives an identity the build leaves out its kind; `kept_by_rank` gives it no slot. A site that
also judges by the list's law, or whose gates ask for what no rank says, hands the scan the runtime's judges, alone
or as a pair, and declares no struct: `Noted` is gone from every generated view.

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

Amendment of 2026-12-17, at a downstream consumer's request (SR25): the table above held the admission beside the
rule, so two chains shared one only where they admitted alike, and a set whose chains are scanned alike and admit
differently held the rule once per admission: about 20 tables of one image repeated the same 40 bytes. What a chain
admits is no more part of how it is scanned than its site is. `ChainScanTable` holds the rule alone, the
`ChainTable` and the carrier's place, and `walk_chain_with` is handed the admission as a value after it, an
`impl Admits`: `&'static ChainAdmit`, or `AdmitsEvery` where the document states none, so the scan of such a chain
still links no judgement. `ChainScanTable::admitting` and the type parameter the admission was are gone.

The rule names no codec: its ranges are bits of a number and its carrier is a place among an entry's fields. So the
set counts each rule over all its chains, whatever codec their entries are of and whatever each admits, and one two
chains or more state is printed once, as `pub(super) static CHAIN_SCAN_<digest>` in the set's module of shared
bodies (D6), which no codec's gate covers, handed up by each codec that names it as a shared admission that reads a
body is (docs/adr/0229, D9). The entry codec's module, where this decision printed the table, would have held the
rule once per entry codec. Every form of a chain names it: the view's printed scan, the one body of the views read
alike (D4), and the row of each table of the codec, the owned value's, the view's and the parts', which printed
`LAYOUT_<CHAIN>_SCAN` each. A chain alone in its rule, a set one of whose codecs bears the module's name, and a
document generated alone print the rule with the chain, as before. A codec's shape (D4) asks of each chain that its
set share its rule and share its admission or state none, each apart, so views whose chains read a body by a codec
may now be read by one body too.

No answer of a scan moves: the same rule ends the chain at the same entry, and the same admission judges each. A
scan takes one argument more, a constant address its caller passes.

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
enumerated field, and each chain scanned by a rule its set shares (D3) and judged by an admission its set shares
(D1), or by none.

*Amended 2026-12-27: a codec whose value holds a type of its own is keyed by nothing.* The fields a gate decides
together are held in a type their codec declares (docs/adr/0065 §6 R4b), and the read of the codec's view makes a
value of it. The one read of two codecs alike but for their names named that type in the module of shared bodies,
which knows none of it, so the two did not compile as one set. The count reads of each codec whether its value holds
such a type (`SetCodec::grouped`), and such a codec reads by its own body.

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
reading it as data would make the body read a flag a codec does not have. (Replaced by the amendment of 2026-12-28
below: the body reads no flag by name, but the bits its caller names, and a codec without the flag names none.)

Where the body is printed, what its signature names and how it is named are D6's (amendment of 2026-12-14), which
replaces the first codec's printing of it and its `read_shaped_<digest>` name.

Amendment of 2026-12-20, at a downstream consumer's request: the read of its Declare message held 4,108 bytes, where
the same work in another implementation holds 1,592; about 900 of them were each kind of declaration's own read, and
885 the walk of each chain and the judgement of its entries, both held once per kind. The undeclarations of a
subscriber, a queryable and a token read one identifier and one chain of extensions alike, and the other
implementation reads them by one body. The consumer asked (a) whether the arms of a dispatching codec that read one
shape can be read by one body, and (b) whether the walk of a chain can be held once, what differs between the arms
handed as values, so long as a read of a declaration executes no more instructions than it does.

What kept arms of one shape apart was found by test
(`sce-build/tests/a_set_reads_the_arms_of_one_shape_by_one_body.rs`), and it is three conditions, none of them the
count of the set's shapes, which groups such arms already:

- A view whose read reaches no chain was given no shape at its generation, though the set counted it in a group: the
  one body was printed only for a view whose read walks a chain. The tree's declaration set reads its undeclarations
  of a subscriber, a queryable and a token so, an identifier and an extension body their caller's `Z` gates, and
  its declarations of a subscriber and a token, an identifier and a wire expression; each arm printed its own read.
- A body on the build's hot path shared nothing (`none hot` above), so a build whose hot roots reach a dispatcher
  read each of its arms by a body of its own.
- A codec the build lists as a table was refused as one its table reads, though a codec whose forms no table states
  is printed in every build (docs/adr/0180, D1). An arm its caller hands a flag is such a codec, so a build that makes
  its cold codecs tables read each such arm by a body of its own.

Being an arm of a dispatching codec, and keeping an entry of a chain, kept no arm apart: arms of one shape that a
build reads by no table and holds in no hot body read by one body already. The declaration of a queryable and the two
of a key expression are each of a shape of their own by their documents: the first holds two fields more and a flag
the others are not handed, and the other two an identifier of sixteen bits where the others hold thirty-two.

- Every view of its own (one that holds a list, an embedded body or a variant) whose read names its codec only by its
  chains' sites is read by the one body of its shape. Where no read of the view reaches a chain, the body is a read
  handed no site and no hook (docs/adr/0195), `read` of the shape's type, and the view's `read` calls it; its
  `read_into` stores the value whole, as for any view this decision reads.
- A codec is read by its table where its build makes it a table and a table states its forms
  (`rust_table::why_not_a_table`). The codecs of one shape answer the second part alike, so where one is printed
  every one is.
- The entry points of a hot body are read by the one body of its shape, as any printed body's are. Its forms held in
  place (docs/adr/0140) stay its own and are held where a hot body reads it: no form held in place calls the one
  body, so no site a hot body holds gains a call. A dispatcher's entry points read each arm by its entry point, one
  call for the arm a frame holds; that call is now into the one body, out of line, where it was into the arm's own
  read.
- (b) is the structure D7 holds already. A chain is walked by `walk_chain_with`, one function out of line for each
  entry walk, hook and admission type, handed the rule of its site, which holds the site, the scan table, the
  admission and the slots its view keeps entries in, as a value (D7, amendment of 2026-12-18), and each entry is
  judged by one call to `ChainAdmit::admit`, out of line and generic over nothing (D7, amendment of 2026-12-20). The
  arms of one shape name the same entry walk, hook and admission type, so they walk by one instance, and the one body
  holds the per-entry judgement where it was. Nothing is taken out of line per entry.

What a read answers does not move: each field is read as it was, each refusal is the one it was, and each entry is
shown to the hook at its own arm's site and kept in its own arm's view. A read of an arm executes the instructions it
did and the call it made, unless the compiler held the arm's own read in place in its one caller: such a read gains
one call and its return, which a body two arms or more read holds out of line (docs/adr/0137).

Amendment of 2026-12-26, at a downstream consumer's request: the read of its declaration was one body of 3,947 bytes,
some 2,650 of them the arms of nine kinds, and none of its nine arms read by a body of a shape, though the
undeclarations of a subscriber, a queryable and a token differ in the rule of their chain's site and in the name of
their view alone, and that of a key expression in keeping nothing besides. Three conditions kept them apart, each
written for a walk that was held in the body itself, and each stale since D7 hands the walk the rule of its site and a
keep:

- **An admission set the document states** (docs/adr/0199, S3) refused the codec a shape. A set is a value of the
  codec's own module (`ADMISSION_STRICT`) its reader is handed; no read of a view names one.
- **A body the chain reads by a codec its document names** refused it (`reads_a_body_of`), and so did an admission no
  other chain of the set states. Both are in the type of the rule the view hands its read (`ChainSiteRule<A>`), which
  the read need not know: it is generic over the admission it is handed.
- **The identities the chain knows** were in the key of the shape, though they are in that rule as well. What a view
  keeps of them is not: the read of a view that keeps held the slots, and named the codec a kept body is read by.

So a chain hands its read what it knows, where nothing in the read asks for one identity by itself: the chain states an
admission, its entry takes no input of its caller, no gate of the codec asks for a kind of entry
(`extensions.has(…)`, which the walk notes by the rank of an identity), and the view does not hold the chain's first
entry apart. Of such a chain the key of a shape leaves out the identities, and an import a codec names for the bodies
of such identities alone; and the key of every codec leaves out its admission sets. A codec whose read, told so, still
names a codec some builds of the set leave out has no key.

- **What is handed.** The one body is generic over the admission of each such chain (`A0: Admits`), is handed the rule
  of the site as it was, and, where a codec of the group keeps an entry or a body of the chain, the keep of the walk
  beside it (`_keep_<chain>: &mut Kept<…>`). Each arm holds its slots in its own `read_with`, or in the place its view
  is read into, makes the keep over them and hands it, one that keeps nothing a keep of no slots; the answer of the
  read holds no field for them. Where no codec of the group keeps, the read makes the keep of nothing itself, and its
  signature is the one it had. `SetViewReads::hands_the_keep_of` answers which it is for the group, so the read of each
  arm names one signature.
- **A view that is read into a place** is read so by the shape's body too: the slots are the fields of the place, so a
  body the walk reads where its view is kept (D7, eleventh amendment) is read there still.
- **One instance.** The admission is a type, so an image holds the one body once for each type of it a caller hands.
  The tables of a set are one type and its bodies another (`SetBodies`, D7, tenth amendment), so the arms whose bodies
  the set reads hand rules of one type and are read by one instance. An arm that keeps a body whose codec some builds
  leave out names the set's bodies in the builds that have it and a type of its own module in the others (docs/adr/0180,
  D6, amendment of 2026-12-25): there it has an instance of its own, where it had a body of its own. An arm whose chain
  its build names for its last entry to be read in place hands a rule of its own type, and so do the arms of its shape
  that admit the same (D7, fifteenth amendment): those are one instance, and one that admits otherwise is another.
- **A chain that is always there** keeps its identities in the key: its view holds the first entry apart
  (`NonEmptyListView`, D7, thirteenth amendment), as a local of the read, and the keep that holds it is made there.
- **A codec some builds leave out** (D6) is named by no shared read: the module of shared bodies is compiled in every
  build. Before this amendment a group whose codecs a feature gates together would have printed a read the module does
  not compile without it, which no set had met. A codec whose read names, once what it hands is left out, a codec that
  is not in every build of the set (`module_gates`) shares none; the codec of a kept body, which the read no longer
  names, may be gated.

The heads of a set (D5) refuse a codec that states an admission set too. That condition is as stale as the first above
and is left as it is: a head is written into every write of a hot body, so sharing one there is a call where there is
none now, and it is not what was asked.

What a read answers does not move, as above. An arm that hands a keep makes it where its read made it, and the one
body reads it through a pointer as the walk does.

Amendment of 2026-12-27: a downstream consumer's image with no heap grew by 1,056 bytes between a base before the
amendment of 2026-12-26 and one after it, though that amendment was made to have its arms read by fewer bodies, and a
consumer that takes no build that grows stayed on the older base. The bytes were counted by symbol on an image of the
tree's own of the same form: a declaration of nine arms, three of them declarations of one shape and four
undeclarations of another, read by one function by the document's own set, on x86_64 with `opt-level = 3`, one codegen
unit, fat LTO and no unwinding. The code of the program, the runtime and the core library, in bytes:

| what the image reads | before | after | repaired |
|---|---:|---:|---:|
| the declaration, its build naming a chain (D7, fifteenth amendment) | 6,427 | 6,999 | 6,242 |
| the declaration, its build naming none | 6,078 | 6,186 | 5,788 |
| one declaration alone | 2,575 | 2,928 | 2,736 |
| one undeclaration alone | 2,614 | 2,682 | 2,682 |

- **The shared bodies were not the cause.** An image that reaches every arm holds each of them once where it held three
  or four reads, and is smaller for it. Three other things stood in it twice, and each is gone:
  - the read and the judgement of the body of the entry a named chain reads in place, a copy of the step every walk
    calls: 346 bytes (D7, fifteenth amendment, amended 2026-12-27, which says what the copy had bought);
  - the check of a text by words, which held routines of its own for lengths core's check, linked beside it, answers
    as well: 251 bytes over core's check alone, and 59 now (docs/adr/0128, amended 2026-12-27);
  - the default of a body made in the place of an arm and then overwritten whole by the read of its shape, 154 to 167
    bytes for three arms (docs/adr/0227, amendment of 2026-12-27; the 22 bytes its correction of 2026-12-28 gave back
    are in the last column).
- **An image that reaches one reader of a shape pays for the shape.** Its one body is out of line all the same
  (`#[inline(never)]`), so the call, and the value it answers by, are bytes the arm's own read did not have: 161 and 68.
  The generator does not see which arms a program reaches, and the compiler, which does, is given no word that says
  "in line where there is one caller": with the hint, with no attribute and with `#[inline(always)]` the image that
  reaches every arm grew by 43 to 490 bytes. The body stays out of line, for the image that reads what was shared.
- **The size is held.** `sce-build/tests/a_no_heap_image_reads_its_declarations_in_a_held_size.rs` builds the four
  images and holds each to its figure, 32 bytes either way, and the two that reach every arm to no more than they
  weighed before. A change that moves one says what the bytes bought.

Amendment of 2026-12-28, at the same consumer's request: its declarations of a subscriber, a queryable and a token
read by one body now, and that of a key expression by another, though the four do the same reads in the same order: a
header, an identifier, a wire expression and a chain the header decides. The header of the last holds no flag for the
side its wire expression was declared on, so its document binds that input to nothing, and the expression is read as
the arm its document calls the default; the other three hand it a bit of the header. A token a node learns of comes as
a message of two records, the key expression and then the token, so one such message ran both bodies.

**Two views are of one shape where their fields agree in order, in type and in gate.** What else a read of them names,
the view hands it, and it is one of three things: the rule of a chain's site and the keep of its walk (amendment of
2026-12-26); where an input of a codec the view embeds comes from; and the place that codec is read into. A view that
differs in anything else, a width, a gate, a bound, the codec an import names, is of another shape. ADR 0136 says it of
a codec, one function for its body, and ADR 0137 of the sites that read it, out of line where they are two; two codecs
of one shape are two sites of one read, and the read is out of line for them as it is for those.

- **The input of an embedded codec.** Each input a codec takes is bound at its import to a flag of the codec that
  embeds it (`<sce:flag-bind source="header.N">`, `<sce:variant-dispatch flag="header.M">`), to an input of that
  codec's own, or, where it is the tag of a variant, to nothing, which hands it the tag of the arm the variant holds by
  default. The first and the last are one form of value: some bits of a field read before it, or a constant. The view
  hands the read that form (`HandedInput`, a shift, a mask and what is or'ed in, three bytes), and the read applies it
  to the field. For a constant the mask is none, and the field is the first one of flags the read has read, whose value
  then counts for nothing: the read names a field each of the views has, and no flag one of them may not have.
- **What stays a part of the shape.** An input bound to one of the codec's own, which the read is handed under its name;
  a constant in a view that reads no field of flags before the codec it embeds; and the field an input is read off,
  since the read names it. So does an input a chain hands its entries: the list a view holds of the chain keeps it for
  its own walks, so it is a part of what the view holds and not of its read alone.
- **A flag no read reads is no part of it**: neither its name nor its bits, nor that the document declares it. A read
  reads a flag that a gate or an import whose inputs are not handed names, and one the document fixes, which the frame
  is held to.
- **Handed only where two views of the shape differ.** An input every view of the shape binds alike is read as it was,
  by the shift and the mask in the read's text (`SetViewReads::hands_the_inputs_of`).
- **The place of an embedded codec is handed too**, a borrow of the field of the view that holds it, and the read reads
  the codec there. The read answered it by value before, and each view moved it into place, which is what docs/adr/0227
  keeps every other view that holds a body from doing. A view whose shape hands such a place is read into its place
  through the shape's read, as one that hands a keep is. (Since the second amendment of the day, below, the place of
  every field is handed, and the read answers nothing.)
- **Nothing rests on two views being laid out alike.** Each hands borrows of its own fields; the read names no type of
  theirs.
- **What it costs.** A view that shares its read hands it three bytes for each input that differs and one address for
  each codec it embeds, and the read shifts a field by a number it was handed where it shifted it by one of its text.
- **What it buys**, on the images of the amendment of 2026-12-27, in bytes of code, which the test holds them at since.
  An undeclaration embeds no wire expression, so the image that reads one stays:

  | what the image reads | before | after |
  |---|---:|---:|
  | the declaration, its build naming a chain | 6,242 | 6,007 |
  | the declaration, its build naming none | 5,788 | 5,494 |
  | one declaration alone | 2,736 | 2,668 |
  | one undeclaration alone | 2,682 | 2,682 |

- **The stack it gives back.** The function that reads the frame holds the view besides its own locals, and an arm made
  of a value read is held there twice, once where the value is answered and once where it stands. Its frame, in bytes,
  read off the instructions that open it, which the test holds beside the code:

  | what the image reads | before | after |
  |---|---:|---:|
  | the declaration, its build naming a chain | 800 | 480 |
  | the declaration, its build naming none | 800 | 448 |
  | one declaration alone | 368 | 304 |
  | one undeclaration alone | 320 | 320 |

Second amendment of 2026-12-28: what the read answered besides, the fields that hold no body, it answered as a value,
a struct of the module each view took apart and stored in its own fields. An answer that does not fit the registers is
written where the caller says, so each site of such a read held a slot for it beside the view, and an arm that embeds
nothing and keeps nothing, which docs/adr/0227 made of that value, held the whole view twice. The frame of the function
that reads a declaration is what a stack is sized by, and a consumer's grew by such a slot.

**The read stores each field where the view that calls it holds it, and answers nothing.** It is handed a borrow of
every field of the view, the entries a view keeps that no keep it hands is made over among them, in the order the
document states the fields, and its type is a name alone (`pub(super) struct ShapedView<DIGEST>;`). So a view of a shape
is read into its place whatever it holds, its value read is that read into its default, and a body its set reads so is
read where it stands and made of no value (docs/adr/0227, amendment of 2026-12-28).

- **Every field, and not the wide ones alone.** A number answered in a register would spare its address. Two numbers
  and a list are what the reads of a declaration answer, so any answer in registers would have to be told apart by
  width for each target, a fact of the machine the generator does not have. It was not measured.
- **What it costs.** One address for each field: the frame of the read itself is up to 16 bytes larger. The default of
  an arm that embeds nothing and keeps nothing is made again before it is read, as every other arm's is.
- **What it buys**, on the same images, code and frame in bytes, which the test holds them at since:

  | what the image reads | code before | code after | frame before | frame after |
  |---|---:|---:|---:|---:|
  | the declaration, its build naming a chain | 6,007 | 5,855 | 480 | 448 |
  | the declaration, its build naming none | 5,494 | 5,391 | 448 | 384 |
  | one declaration alone | 2,668 | 2,639 | 304 | 256 |
  | one undeclaration alone | 2,682 | 2,653 | 320 | 272 |

What a read answers does not move: the values, the first refusal and its place among the others, and the entries a hook
is shown, in their order.

Amendment of 2027-01-01: the same consumer measured a regression and would not move its pin. Its rule is that speed,
size and instruction count do not get worse, and the request this decision answered said so of a declaration's read:
no more instructions than it took. The one body of a shape was `#[inline(never)]`, so an arm whose read the compiler
had held in place in its one caller, as this decision noted it could, gained a call: 66 instructions more on each
declaration received in the consumer's count, in which two bodies of shapes stood as functions of their own.

**Sharing the source of a read does not decide whether it is inlined.** The one body is `#[inline]`, and the compiler
says, at the build's optimization level and with the callers it sees, whether a view's read holds it or calls it. The
merge stays: one text, one type, one place a field is read. What it no longer does is say what the image holds.
ADR 0137's rule, out of line where two sites read a body, is for a body a document declares; here the second site is
made by the generator, and is not a reason it may act on.

- **What the compiler did**, on the images of the amendment of 2026-12-27, fat LTO, one codegen unit: at
  `opt-level = 3` and at `"s"` alike it held the body in every reader, and no image holds a function of a shape. The
  test holds that for `opt-level = 3`.
- **What it costs**, code and frame in bytes, before and after. An image that reaches every arm holds the body once
  for each arm again, and one that reaches one arm no longer pays a call for a body nothing else reads:

  | what the image reads | 3, code | 3, frame | "s", code | "s", frame |
  |---|---:|---:|---:|---:|
  | the declaration, its build naming a chain | 5,855 to 6,161 | 448 to 448 | 5,598 to 5,932 | 448 to 448 |
  | the declaration, its build naming none | 5,391 to 5,969 | 384 to 416 | 5,185 to 5,619 | 384 to 416 |
  | one declaration alone | 2,639 to 2,589 | 256 to 272 | 2,409 to 2,357 | 272 to 288 |
  | one undeclaration alone | 2,653 to 2,595 | 272 to 288 | 2,673 to 2,583 | 288 to 288 |

  Each figure that reaches every arm is still under what it weighed before the arms were read by one body, 6,427 and
  6,078 at `opt-level = 3`. The `"s"` figures were measured once, and no test holds them.
- **What it does not do.** A build that wants the one copy and will pay the call has no word for it. None has asked:
  the two requests this decision has served are one consumer's, and the second is the constraint the first stated.
  A heads write two codecs share (D5) is out of line as before; the consumer's writes did not move.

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

Where the head is printed and how it is named are D6's (amendment of 2026-12-14), which replaces the first codec's
printing of it and the upper case of its digest.

### D6. A body a set shares is printed in a module of the set no codec's gate covers

Amendment of 2026-12-14, at the same consumer's request, after a build of its regenerated codecs failed in two
ways, both of D4 and D5 as first written. Its crate denies every warning, and the body's name held its digest in
upper case (`write_shaped_AB1A50DE3449E6F9`), which `non_snake_case` refuses. And it compiles each codec module
under a feature of its own (`codec-keep-alive`, `codec-response`, ...), so a build that enables one codec and not
the first of its group by name, which printed the body, refused the call the codec made into a module the build
did not compile (E0433).

A body two codecs or more of a set read or write alike (D4, D5) is an item of a module of the set that is no codec's,
`shared_bodies` (`sce-build/src/forge/shared_bodies.rs`, `MODULE`), beside the codec modules, which each codec
names it by as it names a sibling (`super::shared_bodies::<item>`). Each codec of a group prints the body in the
text it hands up (`GeneratedOutput::shared`) and in no file of its own, and calls it from its own module; the
set's module is every item its codecs hand up, each once by its name, in the order of the names
(`compile_rust_shared_bodies`; `generate --with-imports` writes it once per directory of the run). No codec
prints a body another reads, so no codec's build needs another codec's module, whatever feature gates it.

The body's signature names nothing of a codec of the group. A read of views (D4) is a type of the module,
`ShapedView<DIGEST>`, a name that holds no field, whose `read_into_with` (`read_into` where no read of the views
reaches a chain) is the read: each view hands it the place of each of its own fields, at the types the view holds them
at, and the read stores each there (second amendment of 2026-12-28 of D4). Its hook is bounded by the bounds of the
view's hook trait (`ChainHook` of each chain's entry and the hook trait of each codec the read hands its hook to), each named by its codec's path, which every hook of the view's own trait meets; a view whose trait
asks for a codec through a trait of its own module, a codec its build compiles under a feature, shares no read. A
write of heads (D5) is a free function, `write_shaped_<digest>`, handed each field as its value.

A name holds the digest of the item's text in the case its kind is named in: a function's in lower case
(`write_shaped_ab1a50de3449e6f9`), a type's and a `static`'s in upper case (`ShapedViewAB1A50DE3449E6F9`,
`CHAIN_SCAN_<DIGEST>`), each the first 64 bits of the SHA-256 of the text, from one helper (`digest`,
`upper_digest`). A codec whose body would print otherwise names an item of another name, which its own generation
hands up: no codec reads by another's body, and a body the module holds is the text a codec printed for itself.

An item that names a name of its codec's module (an item the module declares, or a name a `use` line of it brings
in that the item does not carry) or, as a function, `Self`, does not compile in the shared module. Such a body is
no body of the set's: the codec is printed again with each of its bodies its own (`SharedItem::foreign_name`), so
the module never holds an item that does not compile there. Each item carries the `use` lines of the names it
names bare (the runtime's, and each imported codec's view), which the module keeps where an item names them.

The shared module reads the codecs the bodies read (the entry codec of a chain, a wire expression), which every
codec of the group imports. A consumer declares the module under no codec's feature, and compiles beside it the
codecs those bodies read wherever it compiles the module; a codec the set's own documents gate by a feature is never
one of them (D4, amendment of 2026-12-26), and one the consumer gates itself is not unless every codec of a group is
gated with it. A set one of whose codecs bears the module's name shares no body (`names_the_module`).

The shared admissions that read no body (D1) stay in the entry codec's module: every chain that names one imports
that module already, so no gate of a codec that names them separates them from it. A shared rule (D3, amendment of
2026-12-17) is an item of the shared module, since the chains that state it may read entries of different codecs.

Only the Rust lane prints a body a set shares: the Go, Kotlin, Swift, C, C++ and Python codecs print each body in
the codec's own unit, and no item of theirs is named by a digest. Their units are not gated module by module by a
build feature either, so nothing there takes this rule.

### D7. A chain's read walks it through its hook, handed the rule of its site and a keep

Amendment of 2026-12-18, at a downstream consumer's request (one chain walker per image): the walk of a chain was
`walk_chain_with`, handed eight arguments at every site: the reader, the scan table, the admission, the site, the
hook, the inputs the first entry is read with (`ChainScan`), the keep, and an `Option` of a judge; its answer was a
`ChainScanned` of the count and where the first entry ended. A chain that carried a value from one entry to the next
and stated no admission kept a typed rule (docs/adr/0173, decision 4, `ChainScanByType::CarriesATest`), so an image
held a second walker, `walk_chain`, for it, and `KeepFirst`, a judge the walker called through a trait object to
keep a chain's first entry.

A site's rule is now one `static` the codec prints beside its scan table, `<CODEC>_<FIELD>_SITE_RULE`, a
`ChainSiteRule<A>` made by `ChainSiteRule::new`: the site, the scan table, what the chain admits (`A`: `&'static
ChainAdmit`, or `AdmitsEvery` where the document states none), and the two tables by rank D2 made, the slot of each
rank and the kind of each rank, each `&[]` where the view keeps or notes nothing by rank. Every generated read of a
chain whose rule is data calls `ChainHook::walk` with the reader, that rule and a keep, and nothing else of the site
is an argument. `walk` is a provided method of `ChainHook` whose body is the runtime's walker, `walk_chain_with`, so
a hook that names none walks by it, and a hook may name a walker of its own for every chain it is handed, telling
the chains apart by `ChainSiteRule::site`. A hook that does answers what the runtime's answers of each frame: the
walker it names is a hook's to state, not the generator's. The one body of the views a set reads alike (D4) is
handed each chain's rule, `_rule_<field>`, in place of its site.

The keep, `Kept<'n, E, K>`, a local of the site's read, holds what the read keeps and notes of the chain: the inputs
the next entry is read with, which the walk's own `advance` rewrites; the slots of the kept entries (`keeping`);
where the first entry of each kind stands (`noting`); where the view holds the chain's first entry (`heading`); and
what judges each entry by what no rank says, a law's judgement or the kinds a gate tests entry by entry, as the one
trait object every such site hands (`judging`, docs/adr/0195). It notes where the first entry counted ends
(`first_end`; since the thirteenth amendment only where the view holds that entry), so the walk answers its count
alone, a `u32`. `KeepFirst`, `ChainScan`, `ChainScanned` and
`Kept::nothing` are gone; the view's judges are the law's and `NoteKinds`, alone or as the runtime's pair, as D2
left them.

The walker takes each step in one order: read the entry; stop where its read failed; read its carrier; read the rank
of its identity once (`Admits::rank`, `ChainAdmit::rank_of`); judge it (`Admits::admits`); show it to the hook where
it is shown; stop where the judgement or the hook refused it; count it; carry what it carries; keep and note it by
its rank; and ask the table whether another follows. `ChainAdmit::rank_of`, `ChainAdmit::judge` and
`ChainAdmit::admits` are public and out of line: `judge` answers whether an entry whose rank is read is shown or
read past, or the entry it refused with its identity, its mark and why (`RefusedEntry`), so a walker a hook names
records the refusal itself; `admits` records it in the reader. Each takes the carrier beside the rank, since the
refusal names the identity the carrier holds and a set may read a body by it. The walker of a table's chain
(`table/walker.rs`) answers `EntryAdmitted` of their composition, `ChainAdmit::admit`, as before.

`ChainScanByType::CarriesATest` is gone: a chain that carries a value from one entry to the next is scanned by its
table whether it states its admission or not, its inputs held in the keep and rewritten by its walk's own `advance`,
so every chain whose rule is a range of a carrier its entry answers is walked through its hook. A chain whose end
flag is of no carrier its entry answers (`FlagOfNoCarrier`) still keeps its typed rule and the runtime's
`walk_chain`, which takes the reader, the hook and the same keep and takes its steps in the same order: no rule of
it is data a walker could be handed, so it is the smallest second form, and no fixture of the tree has one.

The consumer asked whether a chain of another entry codec, whose entries carry a value from one to the next, is read
as an extension entry is, its input carried by the keep. Its input is carried by the keep, and its chain is walked
through its hook by the one walker with the rule of its site; its entries are not read as the extension entry is.
They are another codec, of another view and another read, so the walk `W` the walker is generic over differs, and
the compiler makes one instance of the walker per entry walk, hook, admission and count of inputs: one source, one
instance for the extension entries (no input, an admission) and one for that chain (one input, none). A walker that
held one instance for both would read an entry through a function it is handed, a pointer the stack bound of a
bare-metal image does not follow (docs/adr/0136).

The consumer asked too that each entry be read into the slot its rank keeps, and that no slot of a refused entry be
read. It is not done. The rank is read off the entry's carrier, a field of the entry, so it is known only once the
entry is read; to read the entry into its slot, the walker would need where the carrier lies before the read, a
second statement of the entry's layout beside its read, which the entry's codec states once (Zero Duplication). So
the entry is read into a local and moved, once, into its slot after it is counted: a move and no copy, the one copy
being a chain's first entry that the view keeps both as its first entry and in a slot (`E: Clone`). A refused entry
is not counted, so it is neither kept nor noted, and no slot holds one.

No answer of a read moves: each entry is read, judged, shown, counted, kept and noted as it was, and a chain that
carried a value is read by its table as by its typed rule. A site prints one `static` more, five words, and its call
takes four arguments, not eight.

Amendment of 2026-12-20, at a downstream consumer's request: the consumer counted the instructions a get takes, whose
chain holds two known entries, and asked that the judgement of an entry spend fewer on the common path. The walker
above took three calls out of line for each entry (`ChainAdmit::rank_of`, then `ChainAdmit::admits` and under it
`ChainAdmit::judge`), each read the entry's identity off its carrier again, and the last was handed a copy of the
site.

- The runtime's walkers judge an entry by one call, `Admits::admit`, which answers `EntryAdmitted`, whether the
  entry is shown and the rank of its identity, as the walker of a table's chain did already. For an admission the
  document states it is `ChainAdmit::admit`, public, out of line and generic over nothing, which reads the identity
  once and holds the reading of its rank and the judgement in place (docs/adr/0219, amendment of 2026-12-12: a shell
  no larger than a call, a core out of line). `Admits::rank` and `Admits::admits` are gone. `ChainAdmit::rank_of`,
  `ChainAdmit::judge` and `ChainAdmit::admits` stay the steps a walker a hook names may take, each holding the one
  body of the judgement in place.
- The judgement is not held in place in the walker. The walker is one instance for each entry walk, hook and
  admission, and each would hold a copy of it, where this decision keeps one for each program.
- The judgement notes in the scan's `seen` only an identity whose second entry refuses the frame, which the
  admission's constant says of each rank where the program is compiled (`ChainAdmit::new`), so a chain whose
  document refuses no repeat notes nothing. The fact is read off that constant by the one judgement and is not a
  type of the rule: a type that held it would be a second admission type, or a parameter of `ChainAdmit`, which the
  row of a table's chain, of one type for every chain, could not name.
- The read of a known identity's body asks the set for a codec only where the set names a body, and the document for
  one in one pass over the bodies its rules name. The read itself is one function out of line, called only for an
  identity whose body a codec reads. A body found by its rank with no pass at all would take a word of bits by rank
  in every admission, past the eight words an admission is held to (docs/adr/0229, amendment of 2026-12-15).
- The rule's decision after each entry (`RuleScan::after`) holds the body of `RuleScan::next` in place, so it is
  one call and not two.

The consumer asked too that the body of a known identity, which the judgement reads, be handed to the hook, so that
the code after the read need not read it again. It is not done here. The judgement reads a body by a function its
rules name and drops the view it read; to hand that view on, the hook's `entry` would take a view of each body codec,
a type no judgement generic over nothing can name, or a keep would hold the body's view in place of the entry, which
changes what a view keeps and what every backend's kept accessor answers (docs/adr/0229, D4). Either is a decision
of its own. The second is taken by the eighth amendment below and docs/adr/0180, D6, amendment of 2026-12-22.

No verdict moves, and no entry is shown, kept or noted otherwise; no generated code changes.

Second amendment of 2026-12-20, at the same consumer's request: a known entry's body, the source info for one, was
read by the judgement and read again by the consumer's hook, so the read the image spends on each such entry was two
where one decides the frame. The body is read once, by the code that knows its type, and its view handed to the hook.

- The judgement of an entry decides what is no body's: an unknown identity, mandatory or not, the reserved value and a
  refused repeat, as it did. Whether a body is whole is decided by the one read of it, after the judgement and before
  the entry is shown, and a body its codec refuses, or whose bytes left unread the set refuses, refuses the frame with
  the refusal it did (`Refusal::MalformedBody`, `Refusal::UnreadBody`). An observer's read judges no entry, so it reads
  no body.
- The generated codec declares, for each chain a codec reads a known body of, a type of its own module, its bodies
  (`{Codec}{Field}Bodies`, `ChainBodies`): a `match` on the rank of the entry's identity, one arm for each identity
  whose body a codec reads, under the `cfg` it is known under, each the runtime's one read of a known body
  (`read_known_body::<W, H>`) at the walk of the codec the set the reader carries names for it, where it names one,
  and else at the document's. That read reads the body as a frame of its own and hands the view it read to the hook
  (`BodyHook<'f, V>::body`, whose default does nothing), so the hook is shown the view the judgement of the body made.
  The admission and its rules hold no read of a body: `ChainRules` is the reserved value alone, `SetBody` names its
  codec and no read, and `KnownBody`, `BodyRead` and `read_body` are gone.
- The bodies are named by the type of the admission the rule of the chain's site holds, `AdmitsReading<B>`, beside the
  admission itself, so the walker of a chain whose bodies a codec reads is an instance of its own, monomorphised at
  them and at the hook; no function pointer and no trait object stands for a read, and a chain none of whose bodies a
  codec reads walks by the instance it did (`Admits::Bodies` is `()`). The rule's type and `ChainHook::walk` keep
  their parameters, so a generated read and a hook's own walker name them as they did.
- A table's walker reads a known body through its hook: the generated hook trait answers `read_table_body` by the
  bodies of each chain of its codec, and the hook trait of each codec it hands its hook to, as it answers
  `show_table_entry`, and the adapter a table is handed calls it (`TableHook::read_body`, whose default reads none).
- The hook trait of a codec asks for the `BodyHook` of each view a body of its chains is read as, through a trait of
  its module where the view is read only in a build with a feature, as it asks for a gated codec's hook trait. Every
  type is one of none, `()` among them.
- An admission is then what judges the entries and names no codec besides its entry codec, so an admission the chains
  of a set state alike is printed once in its entry codec's module, whatever bodies each chain reads (D1); the item
  of the set's module of shared bodies that held an admission that reads a body (docs/adr/0229, D9) is gone, and an
  admission that read none keeps its name. A view whose chains read a body is read by no body of a shape it shares
  (D4), since the rule of its site names a type of its own module.

No verdict moves: each entry is judged, its body read, shown, kept and noted as it was, and an observer reads every
frame whole. A consumer's hook that implements a codec's hook trait implements `BodyHook` for each body view it
asks for, an empty `impl` where it reads nothing of the body.

Third amendment of 2026-12-20, at a downstream consumer's request: the second amendment named the bodies of each
chain by a type of the chain's own module, and its site's admission by `AdmitsReading<{Codec}{Field}Bodies>`. The
walker is generic over that admission, so each chain that read a body was a walker of its own: in the consumer's
image the instances of `walk_chain_with` went from 2 (1,833 bytes) to 15 (16,696 bytes), three chains of
undeclarations at 1,216 bytes each and five envelopes at 768 bytes each, every one the same instructions over
another type. What tells one such chain from another is which codec reads the body of which identity, and that is
data.

- The codecs the chains of a set over one entry codec read a body by are counted once, beside the admissions those
  chains state (D1), and numbered in the order of their documents' names. The entry codec's module prints one type
  that reads them, its bodies (`{Entry}Bodies`, `ChainBodies`): a `match` on a codec's number whose arm is the
  runtime's one read of a known body at that codec's walk, under the `cfg` of the features any identity it is read
  for is known under, and the number of each codec by its document's name, by which a set names it. Its trait
  (`{Entry}BodiesHook`) asks of a hook the `BodyHook` of each view a body is read as.
- Each chain that reads a body admits by `AdmitsReading<super::{entry}::{Entry}Bodies>`, and the admission holds as
  data the number of the codec the body of each rank is read by (`AdmitsReading::new(&ADMIT, NUMBERS)`), a constant
  of the chain's module (`{CODEC}_{FIELD}_BODIES`), `NO_PLACE` for a rank the document reads by no codec. A set that
  names a codec for an identity reads its body by that codec's number, whatever the chain's
  (`ChainBodies::numbered`, `ChainBodies::read_ranked`). The walker is then one instance for each entry walk and hook
  over the chains that read a body, beside the one over those that read none, which keep `&'static ChainAdmit`:
  two for the chains of a set over one entry, as before the second amendment.
- A table's walker hands its hook the identity it judged beside the site (`TableHook::read_body(reader, (site, id),
  set, rank, entry)`), so the bodies read by the set's codec for the identity and by the chain's number for the
  rank; the generated hook trait's `read_table_body` takes the same, and a `ChainHookOf` reads by
  `.reading::<B>(numbers)`.
- The judgement reads no body; each body is read once, after the judgement and before the entry is shown, and its
  view shown to `BodyHook`; a set's codec is read where the reader carries the set; an identity known under a
  feature has its body read only under it. No function pointer and no trait object stands for a read: the number
  chooses an arm of one `match`.
- What it costs. One instance asks of its hook every view the bodies over its entry are read as, so the hook trait
  of a codec one of whose chains reads a body asks for the `BodyHook` of each view any chain of the set over the
  same entry reads a body as, not only its own chains' views. Bounds of each codec's own and one instance cannot
  both hold: an instance is monomorphic in its bounds, so a hook that answers only its own codec's views needs an
  instance of its own, which is what this amendment removes. A hook that answers the whole set, as the consumer's
  does, and one that implements `BodyHook` for every view, `()` among them, see no change; a hook written for one
  codec alone adds an empty `impl` for each other view. The trait of a codec none of whose chains reads a body asks
  for nothing new. And the entry codec's module names the walk of each codec a body over it is read by, so a consumer
  compiles those codecs' modules wherever it compiles the entry codec's, an arm read only under a feature under that
  feature's `cfg`.
- A document generated alone is a set of one: each chain that reads a body prints its own bodies
  (`{Codec}{Field}Bodies` and `{Codec}{Field}BodiesHook`) in its codec's module, numbered alike. A chain one of
  whose codecs is past the 255 numbers a `u8` holds beside `NO_PLACE` reads by its own as well. A view whose
  chains read a body is still read by no body of a shape it shares (D4): its site's rule names its own numbers.

No verdict moves, and no byte a codec reads or writes.

Fourth amendment of 2026-12-20, at the same consumer's request: after the third amendment the consumer measured its
image for thumbv7em again. The instances of `walk_chain_with` went from 2 (1,833 bytes) to 3 (5,605 bytes), since
the chains over the extension entry that read no body walked by `&'static ChainAdmit` and those that read one by
`AdmitsReading<{Entry}Bodies>`; `ChainAdmit::admit` went from 1,695 bytes to 786; four instances of
`read_known_body` added 798 bytes; and each codec printed a `{CODEC}_{FIELD}_BODIES` constant beside its site's
rule. The consumer's criterion: two instances of the walker, one for each entry codec, the walks and the judgement no
larger together than 1,833 and 1,695 bytes, and no instruction more on the path of an entry whose body no codec
reads.

- **One admission type.** Every chain that states an admission admits by `AdmitsReading<B>`, and `&'static
  ChainAdmit` is no admission type any more. Every chain of a set over one entry codec that states an admission,
  those that read no body among them, names the entry's bodies (`{Entry}Bodies`) where the set prints them, so the
  walker is one instance for each entry walk and hook: a chain is told from another by data alone.
- **The numbers are a table of the entry's bodies, and the admission holds their place.** The number of the codec
  the body of each rank is read by, `NO_PLACE` for a rank no codec reads, is a table of the type that reads the
  bodies (`ChainBodyNumbers::NUMBERS`): the run of each admission over the entry laid in it end to end, by rank,
  each distinct run once. `ChainAdmit::reading(at)` gives an admission the place its run starts, a `u16` held in
  the padding beside its four bytes, `NO_BODIES` where the chain reads no body, so the constant keeps its size and
  points at nothing. A first form of this amendment held the numbers as a slice of the admission: two words on the
  host, a pointer and a length on the target, and every admission that read a body a relocation in `.data.rel.ro`,
  the cost docs/adr/0229 (amendment of 2026-12-15) removed, which the consumer measured growing again (824 bytes).
  `AdmitsReading::new(&ADMIT)` takes the admission alone and refuses, as the rule's `static` compiles, an
  admission whose run passes the end of its bodies' table. The walker's body step is one test, that the bodies read
  (`ChainBodies::READS`, false for `()`, a constant of the instance) and that the admission holds a place
  (`ChainAdmit::reads_bodies`, one comparison of a number): an entry of a chain that reads none takes that test
  and no call. Where it holds one the step is `read_entry_body`, out of line, one instance for each bodies type and
  hook, which reads the number at the place plus the entry's rank: the read of a body stays out of the walker, as
  the judgement does.
- **The judgement stays out of line and generic over nothing.** `ChainAdmit::admit` is `#[inline(never)]`: held in
  place it would be a copy in every instance of the walker, 786 bytes each in the consumer's image, where out of line
  it is one copy for the program.
- **What chains state alike is printed once.** The numbers are part of an admission's value and of the digest it is
  named by, so the chains of a set that state one admission and read their bodies by the same codecs share it in
  the entry codec's module (D1), and the run of numbers they read by is in the entry's table once, however many
  admissions read by it. The place is no part of the digest: within one entry's table it is the numbers' alone, and
  an admission is shared only among the chains over one entry, printed in that entry's module, so one name never
  stands for two places. No chain prints numbers of its own. The rule of a chain's site is the chain's own, since
  it holds the site a hook tells its chains apart by, and holds no numbers.
- **A codec's module is named only where it is compiled.** The entry's bodies name the module of each codec a body
  over the entry is read by, which the entry codec's document does not import. Each arm, and the trait that asks a
  hook for the codec's view, is under the `cfg` of the builds the codec is read in: those of the features its
  identities are known under, where each is known under one, and those in which its module is compiled, as the
  set's documents gate the imports of it (an import a codec names only in arms or for identities under features is
  compiled in a build with one of them, reached from the codecs no codec imports). A consumer that gates a codec's
  module under a feature no document states is a choice the documents cannot see; it gates the entry codec's module
  under the same feature, or states it in a document, as `docs/SCE_CODEC_CONSUMER_MIGRATION.md` says.
- **What it costs.** The hook trait of every codec with a chain that states an admission over an entry whose set
  reads a body asks for `{Entry}BodiesHook`, though none of its own chains reads one: the alternative the third
  amendment rejected is taken, since a bound of each codec's own is an instance of its own. A hook that answers the
  whole set, as the consumer's does, sees no change. A chain that states no admission walks by `AdmitsEvery`, an
  instance of its own, as before. A document generated alone is a set of one: a chain of it that reads a body reads
  by its own type, and one that reads none by `()`.

No verdict moves, and no byte a codec reads or writes.

Fifth amendment of 2026-12-20, at the same consumer's request: after the fourth amendment the consumer measured its
x86_64 image (a `no_std` staticlib at opt-level 3 and fat LTO) 2,332 bytes larger than before the amendments of the
day: code 1,208 bytes, read-only data 460 and `.data.rel.ro` 664, of which each of its 23 site rules was 56 bytes, a
`static` of seven words (the pointers to its site, its scan and its admission, and two slices of places), each word
relocated. Its four `BodyHook` impls are empty. Its criterion: no growth, and no instruction more on the path of an
entry.

- **A body no hook looks at is judged by its codec alone.** `BodyHook` states whether it looks at the view (`const
  SHOWS: bool`, required; `()` says `false`). What reads the bodies of a set is split by what depends on the hook:
  `ChainBodies` is generic over no hook (`READS`, `CODECS`, `NUMBERS`, `judge`), and `ChainBodiesShown<'f, H>`
  answers whether `H` looks at any of them (`SHOWN`) and reads a body to show it (`read`). The walker's body step
  (`body_step::<B, H>`) calls `judge_entry_body::<B>`, one function for the set's bodies, generic over no walk and
  no hook, where `B::SHOWN` is false, and `read_entry_body::<B, H>` where it holds; each finds the body by its
  admission in one function generic over nothing (`ChainAdmit::known_body`). So an image whose body hooks are all
  empty, as the consumer's are, holds no read of a body generic over its hook, and a body costs what its
  validation costs, the read by its codec's walk. The bodies are one type for the set (`SetBodies` in its module of
  shared bodies), numbered once, and an admission holds where an entry's body starts beside the place of its numbers
  (`ChainAdmit::reading(at, body_at)`), in the padding it had.
- **A known identity's entry is answered in its walk, every other by the whole judgement.** `ChainAdmit::admit` is
  held in place and answers the entry of an identity a dense admission knows and the build reads, not yet seen where
  its repeat is refused and holding no reserved value the reader's set refuses, by a test of one bit and one count of
  bits (`admitted_known`); every other entry, of an unknown identity, refused, of a listed admission or of a frame
  that has failed, is judged by `admit_judged`, `#[inline(never)]` and generic over nothing, one copy for the
  program. Both answer every entry alike. The walk asks its keep once, before the first entry, whether it keeps
  anything with an entry (`Kept::keeps`); a keep that keeps nothing is told where the first entry ends
  (`Kept::ended`, gone since the thirteenth amendment) and handed no entry.
- **The rule of a site is a constant of places.** `ChainSiteRule<A>` is the site (its pointer, until the sixteenth
  amendment made it a number), the place of its scan
  (`u16`) and what it admits: `AdmitsReading<T, B>`, the places of its admission and of the runs of the slot and
  the kind its view keeps each rank in (three `u16`, `NO_PLACES` for none), or `AdmitsEvery<T>`, nothing. The
  places are in the set's tables, `T: ChainTables` (`SCANS`, `ADMITS`, `PLACES`): `SetChains` in the set's
  module of shared bodies, or `{Codec}Chains` in the module of a codec generated alone. Each scan, admission and
  run of places is printed once in them, named by the digest of its expression (`SCAN_`, `ADMIT_`, `PLACES_`),
  whatever chains state it; the rules an admission states are folded into the expression of its value
  (`ChainAdmit::ruled`). A codec names its rule in a `const`, and the read hands the walker the rule by value: 16
  bytes on x86_64 and 12 on thumbv7em. No rule is a `static`, so no image holds or relocates one; the
  shared `CHAIN_SCAN_*` and `CHAIN_ADMIT_*` statics and each codec's `_SCAN`, `_ADMIT`, `_RULES` and
  `_SITE_RULE` are gone. A place past its table is refused where the rule or the view's places are made.
- **Why each walk grew.** `walk_chain_with` changed by a few lines across the commits of the day (2fe5f7b28cc,
  5c8620a10cc, 2d51d058a44, bf10191f335, ab442e4c6ad, f2b6da5350b); what grew is what it holds in place. At
  2fe5f7b28cc the walk ranked each entry in place (`ChainAdmit::rank`, no attribute, held in place by the
  optimizer) and called the judgement (`admits`) with the rank and the entry's bytes. 5c8620a10cc made the two one
  call that reads the identity once and answers the rank beside whether the entry is shown (`EntryAdmitted`), so the
  rank's read left the walk and an answer of three fields took the place of a `bool`. 2d51d058a44 put the read of a
  known body in the walk: `read_body`, then `read_known` with a closure, then the generated bodies' read, a `match`
  on the number of the body's codec that reads each body by its codec's walk and shows it to the hook, each held in
  place, so every instance of the walker held a copy of every body read of its entry. bf10191f335 handed that read
  the admission's numbers as well, still in place. ab442e4c6ad moved the read out of line (`read_entry_body::<B, H>`)
  behind a test of `READS` and of the admission's place, which left in the walk the test and a call of six
  arguments, most of them on the stack on thumbv7em; f2b6da5350b changed no line of the walk. The source shows no
  other change to what a walk holds between those commits, so the growth the consumer measured (517 and 766 bytes
  on its two walks) is the answer of the judgement and the call of the body's read with its arguments. What of them
  depends on neither the walk nor the hook is out of line now: the whole judgement (`admit_judged`), the finding of
  a known body (`known_body`) and the judgement of a body no hook looks at (`judge_entry_body::<B>`). Held in place
  are the loop, the entry's read (the walk), the show (the hook), the answer of a known identity, which saves the
  call, and the keep.
- **What the probe reads.** `scripts/codec_frame_probe.sh` reads the bodies set handed a hook whose `BodyHook`s are
  empty (`Quiet`) beside the one that looks (`Lender`). It holds the image to one instance of the walker for each
  entry codec and hook, one judgement of an admission, one read of a body shown to a hook, one judgement of a body
  no hook looks at and no read of a body generic over `Quiet`, at thumbv7em (opt-level `s`, LTO) and at the
  consumer's profile (`[profile.consumer]`: x86_64, opt-level 3, fat LTO), and prints at both the bytes of the
  walks and judgements and the image by section (`text`, `rodata`, `.data.rel.ro`, `data`, `bss`), holding the
  data of the chains' site rules to none. Those bytes are this amendment's measurement; the consumer's criterion is
  judged on its own image.
- **What it costs.** Every `impl BodyHook` states `SHOWS`. A codec's hook trait asks for the `BodyHook` of each
  view any chain of the set reads a body as (`SetBodiesHook<'f>`), not only those over its own entry. A hand-written
  walk takes the rule by value and states `A::Bodies: ChainBodiesShown<'f, Self>`. The set's tables are named by
  the digests of what they hold, so a chain that states a new scan, admission or run of places adds an entry to
  `SetChains`, and the places a rule holds are numbers into it: a rule is read with its set's tables, never alone.

No verdict moves, and no byte a codec reads or writes.

Sixth amendment of 2026-12-21, at the same consumer's request: its x86_64 disassembly of the walk over its extension
entry, after the fifth amendment, held 446 instructions where the walk before the amendments of 2026-12-20 held about
230. By source: a prologue of about 80, which sliced the view's runs of places out of the set's table by a count of
the bits of the admission's words (`ChainAdmit::stated`) and tested the bounds of the table and `NO_PLACES`; about
50 of the answer of a known identity held in place (`admitted_known`), a second count of bits, the test of `seen`,
of the reserved value and of the table of admissions, after which every other entry still called `admit_judged`;
the keep's copy of an entry by its `Clone` (a jump table over the entry's variants) and the call through the judge,
where the walk before had moved the entry into its slot; and, out of the walk, `known_body`, which searched the
set's bodies comparing the names of sites and of codecs for each body. Its criterion: with hooks that look at
nothing, no walk larger than before the amendments (818 and 1,015 bytes, x86_64, opt-level 3), and nothing out of
the walks larger than the judgement and the three reads of a body were (1,695 and 233 bytes).

- **A walk reads no run of places before its first entry.** `Admits::placed(rank)` answers the slot and the kind of
  one rank, a load from the set's table at the run's start and the rank, `usize::MAX` where the rule names no run
  or the entry no rank; `Admits::places_by_rank` answers whether it names any, which the walk asks its keep once
  (`Kept::keeps`). Each is read where an entry is kept, and no count of bits is taken in the walk.
- **Each entry is admitted by one call out of line.** The walk reads the rule's admission once and calls
  `ChainAdmit::admit`, which is `admit_judged`, for each entry where the chain states one; `admitted_known` and
  `Admits::admit` are gone. The count of the bits below an identity that gives its rank stays, one copy for the
  program (in `admit_judged`; since the twelfth amendment in a function of its own, which that calls): a table from
  identity to rank for each admission of a set would hold 128 bytes for each, more than the one count it saves.
- **The keep moves an entry into its slot.** `Kept::counted` notes the kind and moves the entry into its slot in
  place; where a judge is handed each entry, or the view holds the chain's first entry apart and this is it, it calls
  `keep_judged`, one function out of line for each entry type, which judges, notes and copies. A walk whose view
  does neither holds no copy by `Clone` and no call through the judge.
- **A set's body is a number.** `SetBody { site, id, number }`: the generator prints the number as
  `codec_number(<B as ChainBodies>::CODECS, "<document>")`, the place of the document's name among the codecs of the
  chain's bodies, evaluated with the set's `static`, `NO_PLACE` where that list holds no codec of the name, which
  reads as a set that names none, as before. `ChainAdmit::known_body` takes `NUMBERS` alone, compares no name, and
  asks the set (`AdmissionSet::body_number`, `body_of` since the seventeenth amendment, `#[inline(never)]`) only where
  it names a body; the set compares the identity, an integer, before the site. The site is compared by its names there,
  where the identity is the entry's: a number of the site would be a field of `ChainSite`, a value a consumer's hook
  writes and matches (the site is itself the number since the sixteenth amendment, and compared as one).
- **What the probe reads.** `scripts/codec_frame_probe.sh` reads, besides the bodies set, the walks set
  (`codec_walks_*`): the shapes of the consumer's chains, read by a hook whose `ChainHook::entry` notes each entry
  and whose `BodyHook`s look at nothing (`Observer`). `SCE_PROBE_DUMP=1` prints the disassembly of the walks, the
  judgement, `known_body`, `judge_entry_body` and each `read_known_body` at both profiles.
- **What it costs.** A hand-written walk calls `rule.admission()` and `ChainAdmit::admit` in place of
  `Admits::admit`, and keeps by `rule.placed(rank)` in place of the runs `places()` answered. A `SetBody` written
  by hand names its codec's number (`codec_number`; since the seventeenth amendment it is made by `SetBody::of`).

No verdict moves, and no byte a codec reads or writes.

Seventh amendment of 2026-12-21, at the same consumer's request: after the sixth amendment the consumer measured its
`no_std` x86_64 image 1,734 bytes larger than before the amendments of 2026-12-20. Its walk over the extension entry
was 1,401 bytes (818 before) and over the query's 1,075 (1,015 before). Beside the walks it held `keep_judged` for
each entry type (413 and 773 bytes), called by every walk. The read of a known body was `read_known_body` three
times (715 bytes), `known_body` (248), `judge_entry_body` (224), `AdmissionSet::body_number` (152) and
`refuse_body` (64), 1,403 bytes where the three reads of a body and their two callers were 512. Its disassembly
showed why. The keep was a value in memory holding a trait object for its judge and an `Option` for where the first
entry is held, so every walk tested both, spilled the keep and called `keep_judged`. The old walk handed its judge
as an argument, which the optimizer folded away. And each kept entry's slot was read from the set's table with a test
of the table's bound.

- **Whether a keep judges and holds the first entry apart are its types.** `Kept<'n, E, K, J = (), F = NoFirst>`:
  `Kept::judging(judge)` makes `J` the judge's type, `Kept::heading(&mut first)` makes `F` `&mut Option<E>` (since
  the thirteenth amendment `HeldFirst<E>`, that place and where the entry ends).
  `Judge::judges()` answers `false` for `()` alone, and `HoldsFirst::HOLDS` `false` for `NoFirst` alone, so
  a walk whose view does neither holds no test of them, no call of a judge and no copy of an entry. A view that
  judges calls its judge by its type. `keep_judged` is gone. `walk_chain`, `walk_chain_with` and `ChainHook::walk`
  take the keep as `&mut Kept<'_, E, K, impl Judge<E>, impl HoldsFirst<E>>`, and a generated read binds its keep as
  `Kept<'_, E, K, _, _>`. No view the consumer's set prints both judges and holds its first entry apart, so this
  adds no instance of a walk to it. `Judge` stays a trait an object can be made of.
- **A known body is read in one function for the set's bodies.** `ChainBodies::judge(number, reader)` reads the
  body `reader` holds by the codec of the number and drops the view, answering whether a codec has the number. Each
  arm is `judge_known_body::<W>(reader)`, the read of the codec's view and nothing else, as the old `read_body` was.
  `judge_entry_body::<B>` holds the finding of the body (`ChainAdmit::known_body`, now `#[inline(always)]` and
  generic over `B`) and makes the body's frame. It judges what the codec refused and the bytes it left unread
  (`body_verdict`) once for every codec, and calls `refuse_body` only where the body is refused.
  `read_known_body` is the read of a body a hook is shown, and only that.
- **Bodies no set chooses ask no set.** `ChainBodies::CHOSEN_BY_SETS` is `true` by default. The generator prints
  `false` on the bodies of a set or codec none of whose admission sets names a body's codec, and `()` says
  `false`. Where it is `false`, `known_body` reads the number the chain's table holds for the rank and calls no
  `AdmissionSet::body_number`, so an image whose sets name no body holds no call of it. A set made by hand that
  names a body of such a chain reads as a set that names none.
- **A kept entry's places and its rule's admission are read with no test of a bound.** `AdmitsReading::new`
  asserts its admission lies in `T::ADMITS`, and `placing` asserts each run holds a place for every rank the
  admission states. The fields are private, so `Admits::admission` reads the table unchecked. A rank is a witness,
  `Rank<T>`: the place of the admission that made it and a rank below the count of identities it states, its fields
  private, made by the runtime alone and only of a rank that admission's judgement answered.
  `ChainSiteRule::admit(reader, carrier, &mut seen)` answers it (`SiteAdmitted { shown, rank }`), and
  `ChainSiteRule::placed(Option<Rank<T>>)`, a safe function, reads the runs unchecked where the rank is of its own
  admission's place and places the entry nowhere where another admission made it. In a walk that test is of two equal
  values, since the walk hands the rule the rank it took from it. No consumer writes `unsafe`, and `Admits` stays
  sealed. A rank as a bare number was refused: it would put the proof on every walk written by hand, an `unsafe fn`
  to save a test of a bound.
- **A view is not made `Copy`.** The consumer asked for entry views copied as memory. An entry's arms are mostly
  views of codecs with no list, body or variant, and such a view is the codec's value (`pub type XView = X`).
  Making them `Copy` would make the value `Copy` exactly where its codec holds no list or body. Whether a value is
  `Copy` would then follow the shape of its schema, so a codec that gains a list or a body would break its
  consumers' source, and each `.clone()` of such a value, generated or written by a consumer, would trip
  `clippy::clone_on_copy`. A value API that unstable is not worth the size. After the first decision a walk copies
  an entry only where its view holds the chain's first entry apart (one walk of the consumer's). If that walk is
  still too large when measured, the remedy is to move the entry and not copy it: fill the slot from the entry held
  apart, or the other way round, so that no entry needs two owned copies.
- **What it costs.** A hand-written walk or `ChainHook::walk` override states the keep's two types as above, a
  hand-written `ChainBodies` implements `judge(number, reader) -> bool` with `judge_known_body::<W>(reader)`
  arms and `_ => false`, and a hand-written walk admits each entry by
  `rule.admit(reader, carrier, &mut seen)` and keeps it by `rule.placed(admitted.rank)`.

No verdict moves, and no byte a codec reads or writes.

Eighth amendment of 2026-12-22, at the same consumer's request: its read of a get read the body of the timestamp
twice, once by the walk to judge it and once by its own code from the entry the view kept. The second amendment of
2026-12-20 left the choice between handing the body's view to the hook and keeping it in place of the entry, as a
decision of its own. It is taken here: the keep holds the body's view (docs/adr/0180, D6, amendment of 2026-12-22, which
states what the field holds, the feature rule, the observer's read and the printed form). What the field holds stands.
How the walk keeps it, the points below, is replaced by the tenth amendment.

- **The keeper is a type of the keep.** `Kept<'n, E, K, J = (), F = NoFirst, B = NoBodies>`, and
  `Kept::keeping_bodies(keeper)` makes `B` the keeper's type, as `judging` and `heading` make `J` and `F` (seventh
  amendment). `KeepsBodies<'f, H>` says whether the keeper keeps a body at all (`KEEPS`), how many slots it holds after
  the slots of the entries (`SLOTS`), whether it keeps the body of a slot (`keeps`), and `keep`, which reads the body
  by the codec of its number, shows it to the hook and keeps it. `NoBodies` keeps none, so a walk whose view keeps
  no body holds no test of it.
- **The walk asks the rule for the entry's places once and the keeper for the body.** `walk_chain_with` reads
  `rule.placed(rank)` once for each admitted entry, where the view keeps or notes, and hands it to both
  `body_step_keeping` and `Kept::counted`. `body_step_keeping` calls `keep_entry_body` where the keeper keeps the
  slot's body and the reader carries a set, and `body_step` otherwise. `keep_entry_body` is one function out of line
  for each keeper and hook; it finds the body (`ChainAdmit::known_body`), has the keeper read and keep it, and records
  a refusal as the entry's. A slot past the entries' is no entry's, so `Kept::counted` writes nothing to it.
- **The generator prints the keeper.** It prints one for each chain that keeps a body as its view:
  `{Codec}{Chain}Kept`, a borrow of each such field, bound to the hook trait of the chain's bodies. Its `keep` matches
  the slot. Where the number is the document's codec, it reads the body once and keeps that view. Where a set chose
  another codec, it reads the body by the set's bodies (`ChainBodiesShown::read`) and then by the document's codec
  for the field, none where that codec refuses. A slot it does not keep is read by the bodies as before.
- **What it costs a hand-written walk.** An override of `ChainHook::walk` takes the keep as
  `&mut Kept<'_, E, K, impl Judge<E>, impl HoldsFirst<E>, impl KeepsBodies<'f, Self>>` and calls
  `walk_chain_with::<W, Self, A, _, K>`. A generated read binds its keep as `Kept<'_, E, K, _, _, _>` where it keeps
  a body. A walk that keeps no body keeps its text but for the turbofish.
- **What the runtime counts.** `a_body_the_view_keeps_is_kept_as_its_view_by_the_walks_one_read` counts the calls
  of the out-of-line body steps (`crate::calls`, compiled in the runtime's own tests alone): one `keep_entry_body`
  for each entry of the kept identity, and no `judge_entry_body` or `read_entry_body`. That is a count of calls,
  not of instructions.

No verdict moves, and no byte a codec reads or writes. An observer's read keeps no body, where it kept the entry
(docs/adr/0180, D6, amendment of 2026-12-22).

Ninth amendment of 2026-12-22, at the same consumer's request: a get spends its decode in the walk of its extension
chains. The consumer wrote the read of those chains by hand as one straight loop at the call site, for the set its
participant reads by: the header read, a `match` on the identity whose arms are the known identities, each keeping
its entry or field and reading its body once, the unknown mandatory identity one cold refusal, every other identity
read past, and the loop ended on the flag. Its measurement of that spike, not of this code: a get from 11,418 to
10,643 Ir, the decode of the asking side from 2,087 to 1,559 and of the answering side from 1,477 to 1,031. It asked
for that loop.

- **A read by the document's own set reads each chain straight.** The walker is an interpreter of two inputs, the
  rule of the chain's site and the set the reader judges by. At a site the rule is a constant. For a participant's
  read by the document's own set, the set is a constant too. The loop the consumer wrote is the walker specialized to
  those two constants: a partial evaluation of it. It is made here by the compiler from the walker's one text and not
  printed. `walk_chain_with` and the straight read are one loop, `walk_chain_by`, generic over the admission of the
  read at the judgement of an entry. For the document's set, the entry is judged in place by
  `ChainAdmit::admit_by_document`, the steps of `admit_judged` with the set the constant `AdmissionSet::DOCUMENT`. The
  admission is read off the site's rule, so its identities, mark, reserved range and repeats are constants where the
  rule is, the rank of a known identity a count of the bits of a constant, and no call is made to judge an entry. At a
  site held in place whose chain states one identity, the rank is one comparison (ADR 0173, decision 4, amendment of
  2026-12-25).
- **The admission of a read is a type (amended 2026-12-23).** The caller of a read names it:
  `SceCursor::read_frame_by(admission, hook, read)` with `ByDocument`, a unit type that holds no set, or
  `BySet(&set)`, a set named at run time. Both implement the sealed `Admission`. The read sets its reader's set to the
  one the admission states, whatever set the cursor carries, and hands `read` the hook as `JudgedBy<S, H>`. Its
  `ChainHook::walk` is the admission's walk: for `ByDocument` the straight read alone, for `BySet` the walker alone. A
  read by `ByDocument` handed a set does not compile (`ByDocument(&set)` is no expression of the type). As first
  written, the amendment chose the straight read at run time: `walk_chain_straight` tested
  `reader.admission().judges_as_document()` and fell back to `walk_chain_with`. So every hot site linked the walker
  in its other branch, and an image that only ever read by the document's set carried both. The consumer measured
  that at 1.2 to 2.5 KB more in each of its images. The test is gone, and so are `judges_as_document`,
  `walk_chain_straight`, `Admits::STRAIGHT` and `ChainSiteRule::straight`. Which walk a site links is a fact of the
  types its build names. An image whose every read names `ByDocument` holds no instance of `walk_chain_with` and no
  `admit_judged`. An image links the walker where some read in it names `BySet` or reads with a hook that names no
  admission (`ChainHook::walk`'s own walk, which is the walker's, its set data). A build chooses by naming the type,
  which a `cfg` of its own may pick. The consumer's build picks `ByDocument` for its participant's reads unless the
  feature that names sets at run time is on, and `BySet` otherwise. Its discovery reads keep the hook's own walk, so
  they instantiate the walker only for their own codecs, since it is generic over the walk and the hook. A read by a
  codec's dispatch names the admission by `dispatch_by` (docs/adr/0202, amendment of 2026-12-25).
- **Why the loop is not printed.** A loop the generator prints for each site would be a second walker, written in
  the templates. Only a test would hold it equal to the runtime's, and every later change to the walk, as the eighth
  amendment made, would be made twice. The compiler's specialization of the one loop over constant inputs is the
  program such a print would be, and the source keeps one walker. Its equality with the walker holds by
  construction, and the tests below hold it as well.
- **Where it is held, and the rule of size** (replaced by the eleventh amendment: a codec declared hot holds no loop,
  and a build names the chain whose loop is held in place). A site of a codec its build declares hot, one of the hot
  roots the build states (`InlineDecode::Codecs`, docs/adr/0140), holds the straight read in place. The generator
  prints its rule's admission as `Straight<A>` (`Straight::of(..)`). A read by `ByDocument` walks it from
  `ChainHook::walk` down (`#[inline(always)]`), so the loop stands in the view's read that calls it, its locals in
  that read's frame, and no frame is stacked for the walk. Every other site read by `ByDocument` walks by the straight
  read's one instance out of line (`walk_chain_by_document`), which the sites of one admission share as they share the
  walker. Whether a site is held is a type too: `Straight<A>`'s sealed walk by the document is the loop in place, and
  every other admission's is the call out of line. A build that declares no codec hot prints no `Straight`. A hot
  site's image grows by its loop, held in place once for each chain site the hot codecs read. The rule is the hot list
  the build already states, so there is no new option. Whether the consumer's images grow is measured on them with the
  probe of its images, and the measurement is recorded here when it is taken.
- **What the straight read does not serve.** A read by `BySet`, an observer's read and a read whose hook names no
  admission are walked by `walk_chain_with`, out of line, each entry judged by the set the reader carries.
  `Straight<A>` is walked by them at `A` (`Admits::Walked`, `ChainSiteRule::walked`), so a hot site's walker is the
  instance its cold sites share and no second instance is made. The judgement out of line of the second amendment of
  2026-12-20 (`admit_judged`) stays: that walker still judges by it.
- **The body step stays out of line.** An entry whose body a codec reads calls the body step of its set, as in the
  walker (`body_step`, `body_step_keeping`), and that step reads the body once. Its read is a `match` over every
  codec of the set's bodies. Held in place, it would be a copy of that `match` at each hot site, for the instructions
  of one call per body read.
- **Repeats are judged as the walker judges them.** The reader keeps the last entry of an identity whose document
  lets it repeat (`repeat="last"`, the default) and refuses the frame at the second entry of one whose repeat it
  refuses (`repeat="refuse"`, `Refusal::Repeated`). The straight read does the same: it changes no rule.
- **Who sees it.** The signature of `ChainHook::walk` does not change, and its own walk is the walker. A hook that
  names a walker of its own is handed the rule of a hot site as `ChainSiteRule<Straight<A>>` and walks it as
  before. `JudgedBy` walks by its admission and not by such a walker. `Admits` gains `Walked` and `walked`, and it
  stays sealed. `ChainAdmit::refuse_body` is named `record_refusal`, since it now records the refusal of an entry the
  straight read judges too.
- **Tests.**
  - `a_read_by_the_documents_set_answers_what_the_walker_answers_of_every_frame` (the runtime). It reads every
    frame of up to two bytes, and 4,096 frames from a fixed generator. It uses four admissions: one that reads and
    keeps a body and refuses a repeat and a reserved value, one a build leaves identities out of, one that states
    one, and none. Each is read at a site held out of line and at one held in place. A read by `ByDocument` must
    answer what the walker answers for a reader of the document's set. A read by `BySet` must answer what the hook's
    own walk answers under four sets, call for call. Every case holds the count, the verdict, the refused entry,
    what is left, the entries shown and the body kept equal. The calls are counted (`crate::calls`): a read by
    `ByDocument` makes no call of the judgement out of line.
  - `a_frame_read_by_an_admission_is_judged_by_the_set_it_states` (the runtime) holds that `read_frame_by` judges
    by the admission's set and not by the cursor's.
  - A `compile_fail` example on `ByDocument` holds that such a read handed a set does not compile.
  - `a_read_by_the_documents_set_answers_what_the_walker_answers_of_the_corpus_and_its_neighbours` (the conformance
    crate). It reads the corpus of `codec_admission_push` and `codec_admission_request`, and each frame cut short and
    with each byte changed: by `ByDocument`, and by `BySet` under every set. Each read is held to a cursor's read
    of the same set, with equal views, kept bodies, refused entries, and entries and bodies shown.
  - `a_chain_named_in_place_is_read_straight_there_and_answers_what_its_walker_answers` (the generator) holds that a
    build prints `Straight` for the chain it names in place and for no other (the eleventh amendment; it held a hot
    build to print it). It compiles the set and reads 40,000 frames by `ByDocument`, by `BySet` and by a plain
    cursor.
  - `scripts/codec_frame_probe.sh` holds the object: its two reads by `ByDocument`
    (`sce_codec_frame_bodies_*_by_document_decode`) link two instances of `walk_chain_by_document` and none of
    `walk_chain_with` over their hook. Neither reaches `walk_chain_with` or `admit_judged`, which the same chains
    read with a hook that names no admission reach.

No verdict moves, and no byte a codec reads or writes.

Tenth amendment of 2026-12-25, at the same consumer's request: the eighth amendment made its thumbv7em images larger.
It measured three of them, their RAM unchanged, 5,792, 8,048 and 7,952 bytes over its earlier pin. In the smallest, the
walker of its two entry codecs was two bodies of 1,128 and 913 bytes and became four of 1,564, 1,359, 1,313 and
1,160, and `keep_entry_body` came in twice, 645 and 616 bytes. The second read of a body that the eighth amendment had
removed was 320 and 154 bytes. The cause is the eighth amendment's first point. The keeper is a type of the keep, the
walker is generic over it, and the generator prints one keeper for each view that keeps a body. So the chains over one
entry codec, which the third to fifth amendments of 2026-12-20 had brought to one instance, were again one instance
for each chain that keeps a body beside the one for those that keep none.

What differs between two views is not a type. It is which identities they keep the bodies of, and where. This is the
data the keep's slots already are for entries (`slots: &mut [&mut Maybe<E>]`), and it is handed as they are.

- **A set's bodies state one type of keep.** `ChainBodies` gains `type Keeps<'n, 'f: 'n>: KeepsBodies`. It is
  `()` where no view of the set keeps a body, and else `KeptBodies<'n, P>`: a slice of pairs, each the identity of an
  entry, whole, and an arm of `P`. `P` is a sum the generator prints beside the set's bodies (`{Set}BodiesKept`),
  one arm for each codec whose view some view of the set keeps a body as, and each arm a borrow of the place, `&mut
  Maybe<View>`. It is a sum of borrows and not of views, so an arm is a discriminant and a pointer whatever the view's
  size. The last parameter of `Kept` is this type, named from the rule's admission (`KeepsOf<'_, 'f, A>`), so
  `walk_chain_with::<W, H, A, K>` has no parameter left that differs between two views of one admission type.
- **The walk reads nothing of it.** The walker hands the keep's places to the body step, out of line, as one pointer
  more, and tests nothing. A view that keeps no body holds an empty slice. A set none of whose views keeps a body
  hands a `()`.
- **The codec's arm of the body step keeps the view** (replaced by the eleventh amendment). `ChainBodies::judge` and
  `ChainBodiesShown::read` take the places and match the number of the codec, as before. The arm of a codec some view
  keeps a body as reads the body once, then looks for the entry's identity among the places and moves the view into
  the one it finds, where that place is of its codec (`judge_kept_body`, `KeptBodies::of`). The arm of any other codec
  is as it was. So the lookup is made only for a body whose codec some view of the set keeps, after the read, and
  stands once in the set and not once in each walk. `keep_entry_body`, `body_step_keeping`'s test of the slot,
  `NoBodies`, `KeepsBodies::SLOTS` and the printed `{Codec}{Chain}Kept` are gone.
- **A kept body takes no slot.** The runs of places by rank (`PLACES`) number the slots of entries alone. The eighth
  amendment numbered the bodies' slots after them.
- **A body another codec reads.** Where the reader's set names another codec than the document's, the set's codec
  judges the body and its arm finds no place of its own for the identity. The body step then reads it by the
  document's codec for the field (`keep_by_document`), none where that codec refuses it. It is compiled only for bodies
  whose codec a set may choose (`ChainBodies::CHOSEN_BY_SETS`).
- **A set that reads the kept codec only in some builds.** Where a view keeps a body in every build, but the entry's
  bodies read its codec only under a feature (the codec of an identity another chain knows under one), the chain names
  its bodies by a name of its own, `{Codec}{Chain}Bodies`: the set's type where the feature is on, and where it is off a
  type that reads the kept codec itself and hands every other number to the set's. In the build that turns the feature
  off, that chain is one instance of its own. No golden of the tree stands so. The case is served because a set that has
  it must compile and keep the body.
- **What it costs the stack.** A read that keeps bodies holds one pair for each, an identity and a borrow, 16 bytes at
  thumbv7em, in place of the borrow the keeper held. The body step of an arm that keeps holds the view it read until it
  is moved, as the keeper did. No view is held twice, and the walker's frame holds one pointer.
- **What the consumer's image gains and does not.** The walker is one instance for each walk, hook and admission type
  again, and the step that keeps a body is the step that judges it. What stays of the growth over a runtime that
  kept the entry is the lookup and the move, once for each kept codec of the set. The consumer measured three of its
  images on 2026-12-25 against its earlier pin, their reads naming `ByDocument`. The tree before this amendment is
  10,812, 13,400 and 13,224 bytes of flash over the pin and this amendment 6,799, 6,623 and 6,575, so it takes 4,013,
  6,777 and 6,649 off, with no byte of memory moved. Its bar for moving its pin, that no image is larger than at the
  pin, is not met by this amendment alone. The rest is of other changes since that pin, and is repaired apart.
- **What the consumer's receive path executes.** Its second condition is that the path takes no more instructions than
  at that pin. This is read from the code and not measured; the consumer measures it. The pin is older than the eighth
  amendment: its views kept the entry in the slot of its rank, and read the body a second time after the walk had judged
  it. Against that, a frame with a kept body no longer moves the entry and no longer reads the body again. What can add
  instructions is the arm of a kept codec: it compares the entry's identity with those of the places, moves the view it
  read into the place, and takes the body's verdict before it keeps the view, where its caller takes it again. A chain
  that keeps no body of that codec has nothing to save, and pays the verdict and a search of no places. The search can
  be settled when the code is printed, with no other instance of the walker: which place an identity has is the
  chain's, so the chain's table can number it by rank, as it numbers the slots of entries, and the body step loads the
  index. It can be no constant of the walker or of the arm, which serve every view of the set. None of this is built.
- **What holds it.** `scripts/codec_frame_probe.sh` reads the walks set at thumbv7em and at the consumer's x86_64
  profile. Of its twelve chains over one entry codec, two keep the body of the stamp, one the body of the origin and
  nine none. The script holds the twelve to one instance of the walker, which they are by their types. It is 1,094
  bytes at thumbv7em and 1,754 at x86_64. The commit before this amendment printed three, of 1,066, 1,104 and 1,104
  bytes, and of 1,767, 1,930 and 1,945. The step that judges a body and the one that reads it grew, since they keep it
  now: 330 to 516 and 390 to 556 bytes at thumbv7em, 477 to 909 and 417 to 751 at x86_64. The whole library went from
  47,850 to 45,920 bytes, and from 84,856 to 81,311. The count was printed then and not held, which is how the eighth
  amendment passed.
- **What the count does not say.** The set's other four chains are over an entry that is handed an input. The walk of
  such an entry is a type of its chain (`{Codec}{Chain}Walk`), as the judge of its chain's law is, so each of the four
  asks for an instance. It is so before this amendment and at the consumer's pin too, and this amendment does not
  change it. The image holds two: one for the three chains that state an admission, 1,100 bytes and 2,018, and one for
  the chain that states none, 488 and 947. The three are one because the compiler folds functions of equal code; the
  instrument is a static library, which no linker reads. A build that does not fold them holds one for each chain, and
  so do chains whose entries' inputs are bound by different constants. The script held the sixteen chains to three
  instances, equal ones folded, until 2026-12-26: three was the compiler's fold and no statement of the types, and it
  holds five since (fourteenth amendment). A walk named by what it binds and not by its chain would make the three one
  by type; it is not built.

No verdict moves, and no byte a codec reads or writes. A body is read once, and the order of the refusals, of what a
hook is shown and of what is kept stands. The generated text of a chain's read, of the set's bodies and of a codec that
keeps a body moves.

Eleventh amendment of 2026-12-25, at the same consumer's request: it built its three x86_64 images (opt-level 3, fat
LTO, position-independent) on the tenth amendment, nearly every read of its participant naming `ByDocument`, and
measured them 6,799, 6,623 and 6,575 bytes over its earlier pin, which is older than the eighth. It asked for an
account whose sum closes. The account is read off the listings of its images, symbol by symbol: the growth of the
code's symbols is within 66 bytes of the growth of its section in each image, and the sections make the figures above.
The figures below are of the first image unless they say otherwise. What a listing shows is counted; what was built
nowhere is said to be an estimate. The changes are not measured on an image here: the consumer measures its images
again on them.

- **A site hands its walk the rule its codec states, whole.** The ninth amendment handed every walk out of line
  `rule.walked()`, a rule made of the parts of the one the site holds. For `AdmitsEvery` and `AdmitsReading`, which are
  every site not read in place, that is the same value, but it is no constant any more: each of the 17 sites built it
  in its frame, 39 to 54 bytes of code where the earlier pin had 7, 590 bytes in all; the walk of the entry codec
  one site alone reads, which the compiler had folded at its one rule, read the rule at run time and held the
  branches it never takes, 263 bytes. `Admits::walked` is asked of the rule now and not of the admission. The two
  admissions a walk judges by answer the rule they were handed, and `Straight` alone makes one, of the admission it
  wraps. What the ninth amendment made it for stays: a walk out of line is an instance at `Admits::Walked`, so a site
  read in place and every other site of its admission share one, and no rule brings a second walker.
- **The body step finds a body's place once, reads the view there and judges once.** The arm of a codec a view keeps a
  body by, as the tenth amendment has it, read the view as a value, took the body's verdict, looked for the place of
  the entry's identity and moved the view into it, and the step took the verdict again for the entry. The consumer's
  step, two of whose codecs its views keep a body by, went from 530 bytes to 1,221. Of the 691 more, 376 are the two
  arms': the place looked for 106, written 105, the view built whole on the stack 75 and copied out of it 90. The
  verdict, in three copies and no longer one, is 117, and what is live across an arm and so spilled and loaded again
  is 111. The last 87 are the rule a refused body names, 57, and what is left. Counted in the step alone, what it calls
  left out, a body kept took 139 instructions in place of 95 for one of the two codecs and 130 in place of 88 for the
  other, and one no view keeps 95 in place of 91. The pin read a kept body a second time, outside the step.
  The step now asks the keep for the place of the entry's identity before it chooses the codec, once
  (`KeepsBodies::place`), and hands it to the arm (`ChainBodies::judge`, `ChainBodiesShown::read`), which reads the
  view into it where it is a place of that codec's: a view read where it stands by its read into a place
  (`judge_body_in_place`, docs/adr/0227), and one that is a value stored whole (`judge_kept_body`). The arm judges
  nothing, and the step judges the body once after it. By an estimate off the same listing, built nowhere, that takes
  back about 440 bytes of the step and about 30 instructions of each body kept.
- **What a place holds of a body refused.** The tenth amendment kept a view only of a body read whole, which is why its
  arm judged. A body refused refuses its frame, and a view whose frame is refused is not to be read, whatever a field
  of it holds (docs/adr/0227). So the place of a refused body holds what the read made of it, as every place a view is
  read into does. One refusal refuses no frame: a set that reads a body by another codec than the document's judges it
  by that one, and the document's, whose view the field holds, may refuse it. The step leaves that place none
  (`keep_by_document`, `KeptPlace::leave_none`), as it did.
- **What stays of the tenth amendment's reason.** What a view keeps is data and no type: the keep of every chain of the
  set is of one type, the step is generic over the set's bodies alone, and the place is found by a search of the
  pairs the site hands the walk, so nothing here differs between two views but what those pairs hold. What it costs is
  what the tenth amendment refused this order for: a body no view keeps, and a chain that keeps none, now pays the
  lookup, which for a chain that keeps none is the test of a length. Against it stood the lookup, the verdict and the
  copy in each arm, which that amendment stated and did not count.
- **An image does hold a rule.** The fifth amendment said that no image holds or relocates one, since none is a
  `static`. The consumer's pin held each as an anonymous constant whose address the site passes, 23 rules of 16 bytes
  in the relocated read-only data, 29 in its other images, and that is the form this amendment returns to: 16 bytes
  and 7 at the site against 39 to 54 at the site.
- **The loop of a chain is held in place only where its build names the chain** (replaced by the fifteenth amendment:
  no site holds a loop, and a named one reads one entry in place). This replaces the ninth amendment's
  rule of size, by which every chain of a codec the build declares hot held it. Hot says that a read is made for every
  message, and what it buys is a call less and the reads below held where they are made. A loop in place is a second
  copy of the walk in each read that holds it, and the consumer's hot list of three names had bought four: 738 bytes
  in the read of its put, 620 in its delete's, 673 in its push's and 467 in that of the frame header, beside the 1,337
  bytes of the straight walk its other sites share. Nobody had asked for them by name, and no source line said so. So a
  codec declared hot holds none of its chains' loops: each is walked by the one instance its set shares, as a cold
  one's is.
- **What the loop buys, counted and estimated.** Along the read of the consumer's delete (its own read, which the
  image calls directly, `read_into_with`), for a chain of one entry its document knows, kept, whose body no codec
  reads, and with what the entry's own view executes left out, the listings show 465 instructions at the pin and 191
  with the loop in place, both counted. By the walk its set shares it is about 328, an estimate: the walk and its close
  are counted, 244, and what the read around them would then be is not, since no such image was built. A further entry
  costs 282 at the pin, 98 in place and 145 by the shared walk. A frame with no chain costs 61 at the pin and 52 with
  either.
- **Where the name is said.** A build lists the chains it walks in place, each `<codec>.<chain>`
  (`BodyReadSites::inline_chains`, `generate --inline-chain`), and names none by default. It could be said by the type
  of the read's admission, where the caller already says who judges (`ByDocument`). But a read hands its hook to every
  chain below it, so a loop asked for at the read of a push would stand in the put, the delete and each body they
  hold too, at sites nobody named; and each view so read would have two instances of its read where a caller that asks
  stands beside one that does not. A name in the list reaches one chain of one codec. The rule of that chain's site is
  printed with `Straight` and with a comment that says what the name costs, so the price stands in the source of the
  site that pays it. `hot` has no part in it, in either direction.
- **Which reads hold the loop.** Those of the chain's codec itself, `read_with` and `read_into_with`, of which one is
  the body and the other its call, whoever calls them: a codec that holds this one, a dispatcher or the consumer. No
  parent need be named, and none grows, nor does an arm beside it. The codec need not be hot and is not made so.
  Where it is hot, by its own name or because a hot body holds it, its form held in place (`read_with_inline`) is by
  that alone a second copy of its read in each hot site, and that copy holds the loop as well, over the walk held in
  place (`{Codec}HeldWalk`, docs/adr/0140). At the pin the walk held in place stood in that form alone, so a codec
  named hot as a root, whose parent was not hot, gained nothing by it: its own read called the shared walk. The
  consumer measured that at 0, 0, 0 and 32 bytes less over four images.
- **What a name costs besides the loop.** An arm read by the one body of its shape (D4) leaves it for a body of its
  own, since the one body is handed rules of one type; the arms left share theirs as before (until the fifteenth
  amendment, by which the name reaches the arms of that body). A codec off the hot path
  is kept printed, as `--printed` keeps one (docs/adr/0180, D1): a table is read by an interpreter, which has no site a
  loop could stand at. The form the build gives its other cold codecs (`--cold-codecs`, docs/adr/0203) does not reach
  it: under `tables` and `smaller` it is printed, states no layout and is priced in no form, and each of the others is
  written as where the build lists this codec under `--printed`.
- **What stays of the one walker.** The loop in place is the runtime's one loop with its inputs constant, no text of
  its own, so the ninth amendment's reason holds. A chain not named, of a hot codec too, is walked over its list's own
  walk (`{Codec}Walk`), so the hot sites that held a loop of their own are now callers of the one instance. A read of
  a named chain's codec by `BySet`, or by a hook that names no admission, walks at `Admits::Walked`, the instance the
  other sites share. One door stays, and it is said here: such a read, where it reaches the form held in place of a
  codec that is hot and named, walks over `{Codec}HeldWalk`, an instance of its own, as every hot chain did under
  docs/adr/0140. An image whose reads name `ByDocument` holds none.
- **What a hot site pays.** The form held in place of a hot codec whose chain is not named now calls the shared walk,
  and that walk reads each entry by the entry's entry point, where the loop in place read it held in place. This is
  not measured: no read of the consumer's image reaches such a form.
- **What the probe reads, so that the next such growth is seen here.** The rule made at each site and the verdict in
  three copies stood in the probe's image too, and nothing was red: `scripts/codec_frame_probe.sh` printed the bytes
  of its walks and judgements and held none. The loop of a hot chain could not stand in it: it read each chain by an
  entry point of its own, off goldens, and no golden is printed with a build's list. It now generates and reads one
  message, the shape a consumer's image takes: `codec_walks_message`, one dispatch over eight codecs of the walks set,
  each with a table of identities of its own, two hot, one with its chain named and five cold, by `ByDocument` and by
  a hook that names no admission. A loop held at a chain nobody named is refused by a relation and needs no figure:
  the two reads of one message differ in the walk their sites call and in the loops held in place, and a loop in place
  is that walk with its site's rule constant, so the read by the document may be larger by one walk for each chain
  named and no more. The rule made at each site and the verdict in three copies stand in both reads alike, so no
  relation shows them: the bytes of the read by the document, of its walk and of the judgement of a body are held to
  figures (`message.budget`), in both directions and at both profiles, as the footprint probe's are. A figure is no
  ceiling to raise: the commit that moves one re-pins it and says what the bytes bought or gave back.
- **Tests of the name.** Four tests held it, and hold what the fifteenth amendment makes of it, which lists them.

No verdict moves, and no byte a codec reads or writes.

Twelfth amendment of 2026-12-26, at the same consumer's request: the account of the eleventh named copies that no site
of a build had asked for, besides those it took back. The rule since is one: code stands more than once only at a site
its build names. The bytes below are counted in the listing the eleventh amendment reads; what a change gives back is
not measured here.

- **The rank of an entry is read by one function.** The rank is the count of the identities below the entry's own. Its
  body was held in place in every function that reads one, so that a judgement calls nothing for it (amendments of
  2026-12-20). In the straight read, whose judgement is held in place in its walk, that made a copy in every walk: 108
  bytes in the consumer's put, 105 in its delete and 185 in the walk of its query's chain, with others in its push, its
  frame header and the walk its other chains share, beside the one in `admit_judged`. The eleventh amendment took the
  loops of four of them away, and with each the copy it held. `ChainAdmit::rank_counted` is now the one copy, out of
  line and generic over nothing. The straight read out of line calls it, the judgement by a set (`admit_judged`) calls
  it, and so does a walker a hook names (`ChainAdmit::rank_of`, which reads the identity off the carrier in place). A
  chain its build names to be walked in place holds the count there, or the one comparison of a chain that states one
  identity (docs/adr/0173, decision 4): there the admission is a constant.
- **What it costs.** Each entry judged out of line makes one call more. In the walk by a set named at run time this
  gives back one of the calls the amendment of 2026-12-20 removed, and a program that links that walk and no straight
  read had one copy before and has one now: it pays the call and gains no bytes. One function was chosen over two so
  that every program holds the count once, whichever walks it links. The instructions are not measured.
- **A keep of no bodies is one null word.** The tenth amendment gave every keep the places its view keeps bodies in, a
  slice, so a site whose view keeps none writes an empty one: an address that is not null and a length, 18 bytes of
  code where the consumer's site had 35 for the whole keep, at each of 17. `KeptBodies` holds `Option` of the slice.
  None is one word of zeros, which the compiler stores with the zeros of the keep beside it, and leaves the length
  unwritten. The keep is as large as it was, so no frame grows, and its type is one for every view as it was. The body
  step tests the address where it tested the length, once for each body a codec reads. What a site gives back is an
  estimate off the listing, about 13 bytes, and built nowhere.
- **The slots and the notes stay slices.** They would give back the same at each site that keeps no entry, and the walk
  would test two addresses more for each entry its view keeps, which is the path the consumer counts.
- **An entry kept is copied into its slot once.** The walk hands the entry it read to `Maybe::set`, which assigned the
  arm of an enum. The listing shows what became of it: the walk made the arm in its own frame, a copy of the entry's
  40 bytes beside a flag, and moved the arm with its padding from there into the slot, 14 instructions of 70 bytes and
  a room of 47 bytes in the frame, in each walk that keeps an entry. `set` now writes the value where it lies in the
  slot and the flag after it (docs/adr/0180, D2, amendment of 2026-12-26). By the same listing that is half the
  instructions and about 30 bytes less in each such walk, an estimate. The write asks for no room of its own. The
  frame of that walk was 280 bytes under six saved registers in the listing; what it is after this is read by
  `scripts/codec_frame_probe.sh`, and is not recorded here before it is read.

No verdict moves, and no byte a codec reads or writes.

Thirteenth amendment of 2026-12-26: the same consumer built its images at the twelfth. The two straight walks of its
extension entries came out at 1,577 and 1,583 bytes, where they were 1,337 and 1,562 before the count of a rank left
them. The listing says why: each held its loop twice. The read of an entry, the call of `rank_counted`, the body step,
the show and the keep stood once for the first entry and once for every later one, about 700 bytes of each walk. The
walker by a set held them once.

- **What made the compiler copy the loop.** One test of it asked whether the entry was the first counted
  (`Kept::ended`, `count == 1`), to note where the first entry ends. A test that is true in the first turn and in no
  later one is what LLVM takes a loop's first turn out for: the later turns no longer make it. It does so where the
  loop is small enough, which the straight read's was not until the twelfth amendment made it smaller. That this test
  is the reason is read off the listing, where the first copy stores the end with no test and the second tests the
  count for nothing else.
- **The end of the first entry is held with that entry.** It is asked for by a view that holds its chain as its first
  entry and the list after it, to start that list at (docs/adr/0180, D6), and by no other. So the place of the entry
  and where it ends are one value, `HeldFirst`, the type `Kept::heading` gives the keep, and `first_end` is asked of
  that keep alone. A keep of any other view has no word for it, one word less at each site that hands one, and its walk
  no store and no test. `Kept::ended` is gone.
- **Whether an entry is the first is asked of what holds one.** `HoldsFirst::awaits` answers whether the place is still
  empty, a load the walk makes at each turn, where the count was compared with 1. A view that holds its first entry
  hands the place empty, as every generated read does. So no walk of the runtime asks its keep what is true in its
  first turn alone, whichever keep it is handed. The scan beside the keep still did (fourteenth amendment).
- **What holds it.** `scripts/codec_frame_probe.sh` reads each walk out of line of its x86_64 image and refuses one
  that calls the judgement of an entry, or the rank of one, at more places than one, since the shape of the source says
  only that this reason is gone and the image says whether another took its place. The shape is held by a test of the
  keep's size.
- **What it gives back.** By the listing about 700 bytes in each of the two walks of that consumer, an estimate until it
  builds them. The first entry of a chain is read by the steps it was, and a later one by one test less.

No verdict moves, no byte a codec reads or writes, and no generated text.

Fourteenth amendment of 2026-12-26: the codec frame probe was first run on the eleventh to the thirteenth amendment
together after they had landed, and it refused them. At the consumer's profile eight walks out of line called the
judgement of an entry, or the rank of one, at two places. The read of the message by the document's own set, whose build
names one loop to be held in place, was 1,837 bytes larger than the plain read of it, where one loop is 1,357. The same
consumer's listing, of an image built on that runtime, shows it in both of its walks, 1,324 and 1,181 bytes: 591 and 518
of them are the first turn a second time.

- **What the compiler took the first turn out for.** The scan carried from one turn of the loop to the next whether the
  last entry read had declared another (`RuleScan::more`), and a refusal left the loop for the judgement of how the
  chain ended, which reads it. It is false before the first entry. On a chain that ends on a flag it is true whenever a
  later turn begins, since the loop goes on only where the flag was set. A compiler sees that where it knows that the
  chain ends on a flag: in a walk that has one site, whose rule is a constant to it (eleventh amendment); in a loop held
  in place; and in a set whose scans all end on a flag, as that consumer's do. The listing says so: a refusal in the
  first copy answers at once, and one in the second calls `close_by_rule`.
- **What the thirteenth amendment missed.** It took away one state that the first turn alone finds as it is, and said
  that no walk held another. This one stood beside it. The probe reads the image for the copy and not the source for a
  reason, and names no reason, so it refuses the next one too.
- **A walk that is refused leaves without asking how its chain ended.** Each step of the loop that finds the frame
  refused answers the count there. No answer moves by it: `close_chain` records by `SceReader::fail`, which keeps the
  first refusal, and the reader of a refused frame has no byte left, so on such a frame it changed nothing. What an
  entry declares is now read in the turn that read the entry and, after the last turn, by the judgement of the end. No
  turn is handed it.
- **The two loops whose rule is a type decide by the same scan.** `read_chain_into` and `walk_chain` each held the state
  too, and wrote out the tests of the scan a third and a fourth time. They have the scan now (`RuleScan::ending`,
  `RuleScan::declared`), with how the chain ends and its depth as constants and the flag of an entry as their rule
  answers it, and judge how the chain ended by the one function out of line. The walk leaves at a refusal as the others
  do. The eager read keeps the entry whose read is refused, as it did, and is refused in the same turn. How large either
  is for it has not been measured.
- **What the script held of the four chains over an entry that is handed an input.** Four statements of the probe were
  refused, and one of them stated a bound that was wrong. The walk of such a chain is a type of its chain, so the four
  ask for an instance each (tenth amendment), and the script held the set's sixteen chains to three instances because
  the compiler had folded three of those into one. It folded them while a site made its rule anew at each call and its
  walk read it. Since the eleventh amendment a site hands its rule whole, as a constant of its read; a walk of one site
  has that site's places written into it, and no two of the four are equal code. The set's five walks weigh 3,368 bytes
  at thumbv7em where the three weighed 2,682, and 6,981 at the consumer's profile where they weighed 4,719. At the
  consumer's profile two of the five hold their loop twice, and that part goes with this amendment. At thumbv7em none
  does, and what they weigh more is what the constant costs a set of this shape: it was handed for a walk of many sites,
  which gives bytes back. The script holds five, by type, which no compiler's fold moves. **Open, and not wanted now:**
  a walk named by what it binds and not by its chain would make the three that state an admission one by type. The
  consumer's image whose listing was read holds one chain of that shape, and nothing for it to share with.
- **What it gives back.** By the listing 591 and 518 bytes in the two walks of that consumer, an estimate until it
  builds them. The first entry of a chain is read by the steps it was, so a frame of few entries is read in as many
  instructions. In the probe's own image at that profile the read of the message by the document's set gave back 551
  bytes, the walk its chains share 63 and the text of the whole 6,621 (96,450 to 89,829); the plain read did not move.
- **What stands eight bytes from its bound, and what moves it.** The read of the message by the document's own set is
  now 1,286 bytes larger than the plain read at the consumer's profile, where the relation of the eleventh amendment
  allows 1,294; at thumbv7em it is 584 of 976. The allowance is no figure anybody chose. It is the size of the walk out
  of line in the same image, once for the one chain the build names, so it falls when that walk does. The 1,286 stand
  in one function whole, the one that holds the message's sites and the loop in place (5,219 bytes to 3,933): that loop,
  less the call the plain read makes at its site, and what a call of the one walk costs more or less than a call of the
  other at the seven other sites. How the 1,286 divide over these has not been read.
  - The loop and the walk are one source, so a change of the walk moves both sides, and not by as much: this amendment
    took 551 bytes from the one and 63 from the other.
  - A loop held twice, or one at a chain nobody named, passes the bound by hundreds of bytes. That is what the relation
    is for, and the cause is taken away, as here.
  - A few bytes past it can come from three things that are no loop too many: the walk became smaller by what a loop in
    place cannot use, such as a shorter entry and exit of the function; the loop spills more registers in the large
    function it stands in; or another release of the compiler lays either out otherwise. That a loop in place is no
    longer than the walk is what we expect of a compiler, and no law.
  - **Nothing here is widened.** The relation has no term for slack, and one added would hide as much of the next loop
    held twice. Whoever meets the refusal reads first which side moved, by the reads and the walk pinned in
    `message.budget`, and then the listing. Where the loop grew, what made it grow goes. Where only the walk shrank or
    the compiler changed, the expectation no longer holds, and an amendment states another from the listing.

No verdict moves, no byte a codec reads or writes, and no generated text.

Fifteenth amendment of 2026-12-26, at the same consumer's request: three of its undeclarations each hold a chain whose
document knows one identity, and nearly every frame ends with that one entry. A build that named one of the chains
(eleventh amendment) got the whole loop at its site, which the consumer measured at 800 bytes more in one image: the
turn the frame takes, and beside it the turns it does not. It asked for the one turn in place, for a first byte that is
that entry's head with the flag that says another follows clear, and for the walk its set shares for every other frame,
the two and the walker answering alike.

- **What a named chain's site holds.** One comparison of the frame's next byte with a constant, the bits of the
  identity and of the flag, and, where they are the one entry and the last, the read of that entry: its codec, the
  judgement of its identity, its body, the show and the keep, every one of them at constants of the site. A frame that
  begins otherwise is walked by the straight read out of line that every other site of the admission shares
  (`walk_chain_by_document`), and so is one that is empty there. No site holds a loop. The answers are one text: a turn
  of any walk of the runtime is `read_entry`, and the entry in place is that turn once. The chain has ended after it,
  since the entry declares no other and the chain ends on that flag, so nothing judges how it ended.
- **Where the constant comes from.** The first byte is no field an entry codec states of itself, for which docs/adr/0173
  (decision 4, amendment of 2026-12-25) left the head out. It is known to the chain: its scan table holds the place of
  the carrier among the entry's fields and the bit of the flag, and its admission the place of the identity in the
  carrier and the one identity it states. Where the carrier is the entry's first field and both lie in its first byte,
  the byte is known. `SoleLast` computes it from the two tables (`sole_head`) in the constant of the site's rule, so a
  chain with no such byte does not compile, and one a feature leaves the identity out of is read by the shared walk.
- **The loop in place is gone.** `Straight`, the admission of a site that held it, is out of the runtime: no generated
  text prints it since a name buys an entry, and a type no build makes is code no gate reads. The rank of an entry is
  counted by `rank_counted` alone, as the twelfth amendment left it but for such a site.
- **How the site says it.** The rule of the site is printed at `SoleLast<Tables, Bodies, ADMIT, SCAN>` in place of
  `AdmitsReading<Tables, Bodies>`, the two places constants of the type, so the byte is a constant whatever the compiler
  knows of the rule it is handed. A read by the document's own set (`ByDocument`) takes the short road; one by a set
  named at run time (`BySet`), and a hook that names no admission, walk by the walker as before.
- **What reads the entry.** The walk its list names, by a second function of it (`ListWalkWith::read_into_in_place`):
  what the first does, unless the entry codec is on the build's hot path, whose walk then reads the entry by the form
  held in place (docs/adr/0140). A site that reads an entry in place therefore names no walk of its own, and
  `{Codec}HeldWalk`, by which the form held in place of a hot codec held its loop, is read by a chain whose scan reads
  its rule as a type of its own and by no other: the door the eleventh amendment left open is closed. The body of the
  entry is read and judged where the entry is, by the arm of its codec.

  *Amended 2026-12-27: the body is judged by the one step, out of line, every walk calls.* The entry itself, its
  identity and its flag are read at the site as before; the body its identity names is read and judged by the step the
  set's walks call for each entry (`judge_entry_body`), so `read_entry` holds one form of it. An image that names a
  chain holds the walk its set shares as well, for every other frame, and with it that step, so the judgement at the
  site was a second copy of code the image had. What it bought and what it cost, on an image with no heap that reads
  the nine arms of a declaration and names one undeclaration's chain (x86_64, `opt-level = 3`, fat LTO): the copy was
  346 bytes, and a whole read of that undeclaration with its one entry took 467 instructions with it and takes 512
  without it. The entry read in place had won 59 instructions, from the 526 of the loop in place that a name gave
  before; the copy was 45 of them, and 14 are left. The downstream consumer whose images these figures stand for takes
  no build that grows, and counts instructions within that, so the bytes decide. The copy is not kept as a choice of a
  build here: it would be one, made by the build that names the chain, where an image has the bytes to give.
- **A name asks for a chain that knows one identity.** One that knows two has no entry to name, and one that knows none
  shows none. The loop in place was what a name of such a chain gave, and it is not given in another form under the same
  name. `codegen/inline-chain-not-walkable` refuses it before a file is written and says how many identities the chain
  knows and what to do: drop the name, or state one `<sce:known>`. It refuses as well a chain that ends with its
  frame, one whose identity or flag is not in the first byte of its entry, and one whose one identity holds the flag
  that says another follows, each by what it lacks.
- **What a name reaches.** The arms read by one body with the named one (D4), whose chains admit the same. A shape's one
  body is handed the rule of each arm's site, so a rule of one arm alone would be a second instance of the whole body
  for the bytes of one entry. The arms that admit otherwise, such as one that knows no identity, hand the rule they had:
  the entry in place is of the one identity the named chain knows. Which arms are read by one body is known where the
  build's forms are, so the reach is decided there and not where the name is read (`rust_reads_last_in_place`). A build
  that prints the named arm otherwise than the others, as the one it keeps printed beside tables, has the name reach
  that arm alone.
- **What it is expected to give, and what is not known yet.** The consumer estimates 170 to 190 instructions for one
  undeclaration where it counts 532, and 250 to 350 bytes in place of 800. Both are estimates until it builds its
  images. The figures of the frame probe that move by it (`message.budget`: the read by the document, and its walk) are
  measured with it.
- **What was asked and not taken.** A constant by which a hook says that it reads the head of an entry alone, so that
  the entry need not be built (estimated at 63 instructions). The view an entry is shown as is the hook's contract with
  every codec (`ChainHook::entry`), and it would need a second one.

No verdict moves, and no byte a codec reads or writes.

Sixteenth amendment of 2026-12-26, at the same consumer's request: in its position-independent library the two texts of
each chain's site, and the rule that points at the site, were 1,424 bytes of relocated data with 89 addresses in them,
29 % of all of it. No code of that library prints one of the texts: a walk hands the site on and never looks inside it,
and a hook asks it one question, which chain this is.

- **A site is a number.** `ChainSite` holds a `u32` and no address, `Copy`, compared and matched as one, so a hook
  writes `match site { CODEC_FIELD_SITE => .., _ => .. }` and names no text. Its `Debug` prints the number. A rule holds
  its site by value, as do a table's chain, a set's body (`SetBody`) and a refused entry (`HeldRefusal`), and
  `ChainSiteRule::site` answers it. A rule by `AdmitsReading` is 12 bytes of alignment 4 on every target, where it was
  16 with an address in it on x86_64.
- **The number is the first 32 bits of the SHA-256 of `<codec>.<field>`**, the codec's document name and the chain's
  `id`, the high byte first. It is of the two names alone, so a codec generated by a run of its own states the number it
  states in any set, and no chain's number moves when another joins the set or leaves it.
- **How wide.** The chance that some two of N chains come to one number, and the bytes of a rule:

  | chains | 16 bits | 32 bits |
  |---:|---|---|
  | 32 | 0.8 % | 1 in 9,000,000 |
  | 100 | 7 % | 1 in 870,000 |
  | 300 | about 1 in 2 | 1 in 96,000 |
  | bytes of a rule | 10 | 12 |

  A collision asks an author to rename a chain, so at 16 bits a protocol of 100 chains would meet it once in 14 times
  and be asked for a name that says nothing of the wire. The two bytes more are 58 for the consumer's 29 rules. No two
  of the 59 chains this tree's documents declare, nor of the 32 of the consumer's, are one number at either width.
- **Two chains of one number are refused, on every backend.** A hook could not tell the entries of one from the
  other's. `manifest/chain-site-collision` names both chains and the number, at the later one with the earlier as its
  related place, and the repair is a rename of either chain, or of its codec: neither name is on the wire. Whether two
  chains collide is a fact of the documents and not of a backend, so a backend whose site is the two names refuses the
  same set, and a document accepted by one is refused by no other for it. It is asked wherever a set is seen: by the one
  walk of a run's documents (`import_closure::walk`), by the compile of a document set, by the check of several
  documents (`check_forge_files`), by the compile of one document over what its imports reach
  (`cross_kind_check::check`), and by the module of shared bodies of a build that generates its set one document at a
  time, whose items hold every chain of the set.
- **The one case left open: codecs generated by runs of their own and compiled together**, with no module of shared
  bodies made of them. No run sees two of their chains together, so none can refuse the pair. What a hook of such a
  crate then sees, where two of them are one number: a `match` with an arm for each constant is told by `rustc` that the
  second arm is unreachable (`unreachable_patterns`, a warning, an error where warnings are denied), and a chain of `if`
  shows the entries of both chains to the arm of the first constant, without a word, unless the entries of the two are
  of two types and so of two hooks. A build that generates its codecs apart holds them to each other by naming them to
  one `check`, or by printing their shared bodies.
- **The names are read in one place.** `chain_site_name(site)` answers the codec's document name and the chain's `id`,
  or `None` for a number of none of its chains: one function of the set, in its module of shared bodies, over the chains
  of every codec of the set; a codec generated alone prints its own. It holds one text, every name written on end, and
  for each chain its number and where its two names end in that text (`ChainSiteNames`, `chain_site_text`), so an image
  that calls it holds no table of addresses, and one that calls it nowhere holds none of the text. The set's function
  names each chain by its text and its number alone, so it names no item of a codec some builds leave out.
- **What keeps it so.** `ChainSiteRule::new` holds, where a rule is made, that the alignment of the rule is less than
  an address's, so a field that brings an address back does not compile, for every rule of every generated codec. On a
  target whose addresses are 4 bytes wide the alignment of a number is an address's, so there the assertion says
  nothing; the rule is one source on every target, so a target of 64 bits holds it for all.
- **Which backends.** Rust, and C11, whose chains' rules and sets' bodies held the two texts by address too. There a
  site is a `uint32_t` (`sce_forge_chain_site_t`), the header of the codec names it by a macro,
  `{CODEC}_{FIELD}_SITE`, which a `switch` takes as a label, and `{codec}_chain_site_name` answers the names of the
  chains of that codec: a C11 set has no module of its own, and a header holds the few chains of one codec, so it
  compares the site with each. And C++, whose rules held them too: `::SCE::Forge::ChainSite` is an enumeration over
  `std::uint32_t`, the struct of the codec names a chain's by a constant, `chain_site_of_{field}`, and its
  `chain_site_name` answers the names, in the way of C11. Go, Kotlin, Python and Swift keep the two names: no loader
  writes their constants.

The site was a number once before in this ADR's reasons (docs/adr/0199, D6), and refused: a small integer is not unique
across codecs generated apart, and a digest is an identity only with a probability. Both hold, and the second is why the
refusal is part of the decision: within a set the digest is an identity because a set in which it is none is not
generated.

No verdict moves, and no byte a codec reads or writes.

Seventeenth amendment of 2026-12-27: a set's body held the number of a codec and not among which codecs it is one. A
generation numbers the codecs its chains over one entry codec read bodies by in the order of their documents' names, so
a codec that joins the set moves the number of each after it. One document generated in two sets, both compiled into
one program, has one site for its chain in both. A set of the one named on a read of the other then named whichever
codec had that number there, and the body was read by it and admitted or refused by its verdict, without a word. It has
been so since the sixth amendment; the sixteenth made it wider, since two chains of one number are one site too.

- **A set's body names its codec by a number over the codecs of every generation.** The codecs a type of bodies reads by
  (`ChainBodies::CODECS`) are numbered from a number of their own, the digest of the list: the 64-bit FNV-1a of the
  names in the order of their places, each ended by a zero byte, folded into 32 bits (`codecs_numbered_from`),
  evaluated in constants alone. A codec's number is that one and its place in the list. A `SetBody` holds it where it
  held the place alone, and is made by `SetBody::of::<B>(site, id, "<document>")`: the field is private, so no set
  states a number of no list. It is 16 bytes, as it was: the number stands in the room the alignment of the identity
  left beside the place.
- **A read refuses the entry it cannot understand.** `SetBody::number_among::<B>` takes the number the read's own codecs
  are numbered from, a constant of its type, off the set's. What is left is the place where it is less than the length
  of the list, no codec where it is that length (a name the list does not hold, which reads as a set that names none, as
  before), and else a number of another list, `Refusal::ForeignSetBody`. `ChainAdmit::known_body` records it as the
  entry's refusal, so the frame is refused (`CodecError::ChainEntryRefused`), the entry is not shown, no codec reads the
  body and no view keeps it. An entry the set names no codec for is read as before.
- **What it costs.** No byte of data. A read by the document's own set (`ByDocument`) holds no set and compares nothing;
  one by a set that names no body asks it nothing; and a program whose documents' sets name no body holds none of it
  (`CHOSEN_BY_SETS`, the seventh amendment). The read of a body whose codec its set names finds it out of line as
  before (`AdmissionSet::body_of`), and makes one subtraction before the comparison it made. No image was measured with
  it.
- **Why the read of a body is the place.** Nobody knows a pair of a set and a codec before it. A set is a value
  wherever it is handed over: `BySet` holds one, and so does a cursor that admits by one (`SceCursor::admitting`), and
  what is read by it is known where it is read. A frame may hold codecs of several lists, and one read by a set whose
  bodies are of another chain is read right.
- **Rust alone states a number.** A set's body holds the read of its codec itself on every other backend.
- **What stays open.** Two lists of codecs whose digests lie closer to each other than their length: a set of the one is
  then read by a codec of the other, at odds of the length of the list in 2^32 for each pair of lists, where two
  sites are one at odds of one in 2^32. Two generations whose codecs are the same in the same order, two different
  chains of which come to one number: the case the sixteenth amendment leaves open, with its remedy, naming the codecs
  of both to one `check`. And a read none of whose own documents' sets names a body, handed a set that does: such a
  read asks no set (the seventh amendment), and reads the body by its document's codec. One document states the same
  sets in every generation, so this takes a document that changed between the two, or a set built by hand.

A verdict moves: a body a set of another generation names a codec for is refused by name, where it was judged by
whichever codec stood at the place. No byte a codec reads or writes moves.

## Alternatives

- **A digest of 64 bits of the codecs beside the place, in each `SetBody` (D7, seventeenth amendment, the form first
  written).** Rejected: a `SetBody` is 24 bytes by it, 8 more for each body a set names, and the lookup is handed
  another two words. It refuses what the number refuses, at smaller odds of taking one list for another; the chain of
  the same body is named by a number of 32 bits already.
- **One digest for each set, compared once where the set is handed to the read (D7, seventeenth amendment).** Rejected:
  where a set is handed to a cursor or to a read, no codec is known, and the first that is known is the one whose decode
  begins, so the comparison would be made once for each frame, whether it holds a chain or not, and not for the rare
  body such a set names. And one digest for a set whose chains read by several lists is one of the whole generation: a
  set whose list for the chain read is the same would be refused for another list's difference.
- **The generation as a type of the set, so that a wrong pair does not compile (D7, seventeenth amendment).** Rejected:
  a refusal by the compiler is worth more than one at run time, but the type reaches only a read that names its
  admission as a type. For a set handed to a cursor it would be a parameter of the cursor and of the reader, so of the
  signature of every generated read and of every function of the runtime that is handed one, an instance of each for
  each generation a program holds. It would save no byte of data, and the one subtraction. A type can still be added
  to `BySet` beside the number.
- **Look the codec up by its name, or by a digest of its name, where the body is read (D7, seventeenth amendment).**
  Rejected: the set of another generation would then be read by the codec of that name here, but each body read would
  search the names, and a name says that a codec is called so and not that it reads the bytes the other generation's
  does.
- **Put the names of the chains into the digest of the list as well (D7, seventeenth amendment).** Rejected: a set reads
  right wherever the codecs are the same, whichever chains read by them, and would be refused there.
- **Read the body as under a set that names no codec for it (D7, seventeenth amendment).** Rejected: the set says that
  the document's codec is not the one to read it by, and nobody would learn that the set was not followed.
- **The place of the chain among the chains of its set, as the site (D7, sixteenth amendment; the form of the
  request).** Rejected: two codecs generated by runs of their own would both say 0, as every codec whose set is not
  known would, and a chain that joins the set would move the numbers of the others.
- **The number of the codec and the place of the field in it (D7, sixteenth amendment).** Rejected: the codec's number
  is the same question again.
- **A number the document states, for each chain or for one that collides (D7, sixteenth amendment).** Rejected: an
  author would keep a registry by hand across documents, and an attribute that overrides the digest would be a second
  way to say what a rename says.
- **A `match` of the site that answers two `&'static str` (D7, sixteenth amendment).** Rejected: a compiler lays it out
  as a table of addresses, which brings the relocations back into the image that asks for a name.
- **Refuse a pair on the backends that state the number alone (D7, sixteenth amendment).** Rejected: a set would be
  accepted for Go and refused for Rust, for a fact of neither.
- **Hold the loop of a chain of several identities in place under the same name, beside the one entry of a chain of one
  (D7, fifteenth amendment).** Rejected: one name would buy one of two things by a fact of the document the build does
  not state, and the second of them had no use left that anybody measured.
- **Reach by a name the codec it names alone (D7, fifteenth amendment).** Rejected: the arms of its shape would be read
  by a second instance of one body, which costs what the short road saves.
- **Hold the loop in place at every chain of a codec declared hot (D7, ninth amendment).** Replaced by the eleventh:
  measured, it grew a consumer's image by the loops of four chains, of which it wanted none.
- **Say it by the type of the read's admission (D7, eleventh amendment).** Rejected: the type reaches every chain below
  the read, and the loop would stand at sites the caller did not name.
- **Hold it in place where the generator finds it the smaller or the hotter.** Rejected: which chain a build's traffic
  passes is the build's to know, and the generator would decide a price its author does not see.

- **Hold the one body of a shape in each arm's form held in place, or call it from there (D4, amendment of
  2026-12-20).** Rejected: held in each it is a copy per arm, which saves nothing, and called it adds a call where a
  hot body holds its arm in place today.

- **Print the one body once for each set of identities, or keep what a view keeps in the body's answer (D4, amendment of
  2026-12-26).** Rejected: the first is the state that was measured; the second makes the body's type hold the union
  of what its arms keep, so it names every codec one of them reads a body by, whatever build has it, and each arm
  moves what the walk could have written into its view.
- **Cut the arms of a shape into the one body by the tag of the dispatcher (D4, amendment of 2026-12-26).** Rejected:
  the views of the arms are types of their own a consumer names, and the sites the hook is shown name each codec.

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
- **Group only the codecs a consumer gates under one feature (D6).** Rejected: which feature gates which module is
  the consumer's choice, made in its build and not in the documents, so the generation would read the consumer's
  gates and print one tree per set of gates; a group would then hold only the codecs of one gate, and a family of
  bodies that spans features, the case measured, would share nothing.
- **Print the body in the first codec's module and declare that module under every feature of its group (D6).**
  Rejected: the consumer's gates would follow the generator's choice of a first codec by name, which moves when a
  codec joins the set, and a build would compile a codec it asked to leave out.
- **Read each entry into the slot its rank keeps (D7).** Rejected: the rank is a field of the entry, so the walker
  would read where the carrier lies before the entry, a second statement of the entry's layout beside its read.
  The entry is moved into its slot once it is counted, and no refused entry is kept.
- **Hand the walker a function that reads an entry, so the walks of two entry codecs are one instance (D7).**
  Rejected: a function a walker is handed is a pointer the stack bound of a bare-metal image does not follow
  (docs/adr/0136); one source and one instance per entry walk is the walker's cost.
- **Keep the site, the table and the admission as arguments and the inputs beside the keep (D7).** Rejected: each
  is a fact of the site and not of the read, and a walker a hook names would take eight arguments that a generated
  read could hand it otherwise than in one order.
- **Keep a type of bodies for each chain (D7, third amendment of 2026-12-20).** Rejected: the walker is generic over
  the admission that names the bodies, so each such chain is an instance of its own, the cost measured.
- **Name each rank's read by a function pointer, or the bodies by a trait object (D7, third amendment of
  2026-12-20).** Rejected: a pointer is a call the stack bound of a bare-metal image does not follow
  (docs/adr/0136), and a trait object is a pointer and a table; a number chooses an arm of a `match` the compiler
  sees whole.
- **Read the bodies of every chain over an entry, those that read none among them, by the entry's bodies (D7, third
  amendment of 2026-12-20).** Rejected by the third amendment: the hook trait of every codec over the entry would ask
  for each body view of the set, though none of its chains reads one. Taken by the fourth: the walker is then one
  instance and not two, the consumer's criterion, and a hook that answers the whole set sees no change.
- **Keep `&'static ChainAdmit` an admission type for the chains that read no body (D7, fourth amendment of
  2026-12-20).** Rejected: the walker is generic over the admission, so it is an instance more for each entry, the
  cost measured.
- **Hold the read of a body, or the judgement, in place in the walker (D7, fourth amendment of 2026-12-20).**
  Rejected: each would be a copy in every instance of the walker; out of line it is one copy, and an entry whose
  body no codec reads takes one test and no call.
- **Hold each admission's numbers as a slice of the admission (D7, fourth amendment of 2026-12-20).** Rejected: a
  slice is a pointer and a length, so every admission that reads a body is a relocation and the constant grows past
  the seven words docs/adr/0229 holds it to. A place in the entry's table is a number in the admission's padding.
- **Put the place of an admission's numbers in its digest (D7, fourth amendment of 2026-12-20).** Rejected: an
  admission is shared only over one entry, whose table places each run once, so the place adds nothing to tell two
  admissions apart, and it would rename an admission whenever another chain's run joins the table before its own.
- **Make the shared body generic over the codecs it reads (D6).** Rejected: the module then names no codec, but
  each call names the codecs again, the instructions are one copy per codec after monomorphisation, and the cost the
  sharing removes comes back.

- **A type of the keep for each view that keeps a body (D7, eighth amendment, replaced by the tenth of
  2026-12-25).** Rejected: the walker is generic over the keep, so each such view is an instance of the walker and of
  the step that keeps, the cost measured.
- **A function pointer or a trait object that keeps a body, handed to the one walker (D7, tenth amendment).** Rejected:
  a pointer is a call the stack bound of a bare-metal image does not follow (docs/adr/0136), and what differs between
  two views is places and not code.
- **A place that holds a view, a sum of the views by value, which the read moves into its field after the walk (D7,
  tenth amendment).** Rejected: each read that keeps a body would hold the largest view of the set, and the body step
  too, and each body would be moved twice and matched once more in every view's read. A borrow is a pointer whatever
  the view.
- **A set of bits of the kept ranks and an erased pointer with the codec's number (D7, tenth amendment).** Rejected: the
  pointer is written through by a type the number only claims, which is `unsafe` the sum of borrows needs none of.
- **Record in the walk that a body was kept and read it again after the walk (D7, tenth amendment).** Rejected: it is
  the second read the eighth amendment removed.
- **Find the body's place by its slot in the walk, as an entry's is (D7, tenth amendment).** Rejected: the walker would
  load and test the slot before the body step and keep it live across the step in every instance, for chains that keep
  none too, where the lookup by identity stands once, out of line, in the arm of a codec that is kept.
- **Look for the place before the codec is chosen, once for every arm (D7, tenth amendment).** Rejected there: a body
  no view keeps, and a chain that keeps none, would pay the lookup. Taken by the eleventh amendment, once a listing
  showed what each arm paid in place of it.
- **Read a kept view that is a value into its place as well, by one form of the arm (D7, eleventh amendment).**
  Rejected: its read into a place stores its value whole over a default the place was made holding first, the store
  docs/adr/0227, amendment of 2026-12-18, removed everywhere else.
- **Hand the arm the place through `ListWalk`, by a read into a place beside its read (D7, eleventh amendment).**
  Rejected: every walk of every codec would print one more function, for the few codecs whose views keep a body by
  them; the arm that keeps names the view's own read.
- **One slice of places for each kept codec, in a struct the set states (D7, tenth amendment).** Rejected: every keep
  of the set, those that keep no body among them, would hold two words for each such codec, where one slice of a sum
  holds two words in all.
- **A read generic over where an input comes from (D4, amendment of 2026-12-28).** Rejected: each view that takes it
  from another place would make an instance of its own, which is the copy the one read is there to remove.
- **Let the view work the input out and hand its value (D4, amendment of 2026-12-28).** Rejected: the field it is read
  off is read by the read, so the view would read the header apart, each view its own copy of those statements, and
  hand the read a header it has read.
- **Read the branch of a chain a flag decides by a function of the runtime, out of line (D7, asked for by a downstream
  consumer, 2026-12-28).** Rejected: most records of its traffic hold no chain, and the bytes of that branch lie between
  the ones each record runs, so the function that reads eight kinds of record was to lose them. It was written and
  measured on the images of D4, beside the amendment of 2026-12-28: the function that reads the declaration fell by 87
  bytes in a build that names a chain and by 20 in one that names none, and the four images grew by 76, 143, 86 and 78
  bytes, for each holds the function of a chain a view keeps of, 83 bytes, or that of one it keeps nothing of, 82, or
  both. No image is to grow for it. A choice of the build that names the chain, whose bytes that build then pays, is left open.
- **Lay two views of a shape out alike and read one as the other (D4, amendment of 2026-12-28).** Rejected: the claim
  that two types are laid out alike is one the compiler checks nowhere, and the read needs none: it takes borrows of
  the fields it fills.
- **Share only the front of the two reads, up to the body they embed (D4, amendment of 2026-12-28).** Not taken: the
  views agree in what follows it too, so a front apart would leave a read of the rest in each view and make two calls
  where one is made.

## Tests

- `sce-build/tests/a_set_reads_the_arms_of_one_shape_by_one_body.rs` (D4, amendment of 2026-12-20): the tree's
  declaration set reads its undeclarations of a subscriber, a queryable and a token by one body and its declarations
  of a subscriber and a token by another, each handed no site and no hook, and compiles, every warning denied; a
  dispatcher's three undeclarations of one shape, each a chain that keeps an entry, read by one body in a build that
  names no hot root, one whose hot root is the dispatcher (each arm holding its own form held in place) and the three
  builds of its cold codecs, and a frame of each, read through the dispatcher, keeps the entry and shows it at that
  arm's own site.
- `sce-build/src/forge/shared_view_reads.rs`, `tests` (D4, amendment of 2026-12-20): the arms of the tree's
  declaration dispatcher are grouped by what they read; (amendment of 2026-12-26) codecs that differ in the identities
  their chain knows, in what they keep of it, in the codec a body of it is read by and in their admission sets are one
  shape, each handing its keep where one of them keeps, and the identities stay in the key where a gate asks for a
  kind of entry and where a chain is always there.
- `sce-build/tests/arms_that_know_other_identities_are_read_by_one_body.rs` (D4, amendment of 2026-12-26): nine arms
  of a declaration, each with two admission sets, four undeclarations of which three keep a body and one knows no
  identity, and three declarations of which one knows an identity, compiled under a feature; the module of shared
  bodies holds two reads, in a build with no hot root, one whose hot root is the declaration and one that keeps its
  cold codecs printed; the count of shared reads is stated for each lane; the set compiles, every warning denied, with
  the feature and without it, and shares no read that names a codec the feature gates; and each arm's frames are
  judged by its own identities, shown at its own site and kept in its own view. By the amendment of 2026-12-28 the four
  declarations are one shape, though the header of a resource's holds no flag for the side of its wire expression:
  each hands the one read the place its expression stands at and what says its side, and none the input they take
  alike, and each value of the two bits of a header reads the expression by the side that arm's own document says, into
  a place that held the other. By the second amendment of that day neither read answers a value, each view hands it the
  place of every field, and the declaration reads each of the eight arms where its view holds it, in every build that
  prints them; an arm its build reads by a table is made of its value read
  (`an_arm_its_build_reads_by_a_table_is_made_of_its_value_read`).
- `sce-build/src/forge/shared_view_reads.rs`, `tests` (D4, amendment of 2026-12-28): codecs that take an embedded
  codec's tag from one bit of their header, from another and from none are one shape, whatever flags no read reads
  their headers hold; one that takes it from another field, and two whose gates ask other bits, are of others; and
  `backends/rust/forge-runtime/src/view.rs`, `tests`: a handed input is the bits its view names, or its constant
  whatever the field holds.

- `sce-build/tests/a_no_heap_image_reads_its_declarations_in_a_held_size.rs` (D4, amendment of 2026-12-27; D7,
  fifteenth amendment, amended 2026-12-27): an image with no heap that reads a declaration of nine arms, in a build that
  names a chain and in one that names none, and an image that reads one arm alone, each weigh what they are measured
  at (`the_code_that_reads_a_declaration_is_held_to_its_measure`).
- `backends/rust/forge-runtime/src/chain.rs`, `tests`: the keep keeps the last entry of each named identity in
  its slot and nothing of another; it keeps by the identity whole, its mandatory mark among its bits; two keeps with
  different tables keep by one function; the keep of the first entry keeps a chain's first entry once.
- `sce-build/src/forge/shared_admissions.rs`, `tests`: an admission two chains state is shared and one a single
  chain states is not; the name is the digest of the value, and each part of the value moves it; an admission that
  reads a body by a codec its document names is never shared.
- `sce-build/tests/a_set_prints_an_admission_its_chains_state_alike_once.rs`: a set of two chains of one admission
  and one of another prints one admission in the entry's module, which both chains' scans and keep name, and the
  one rule all three state in its module of shared bodies, which each scans by, handed its admission and its own
  site (D3), and the third prints its own admission; chains over two entry codecs name one rule, and each compiles
  beside the shared module without the other; the tables of a codec name the shared rule and state none; no chain
  of the set declares a judge, the one that keeps nothing keeping its first entry by
  `KeepFirst`; a set where one chain states it and a document generated alone share nothing; the set
  compiles with `rustc` and its chains are judged by the shared admission as each would be by its own.
- `sce-build/tests/a_chain_states_which_entries_it_admits.rs` and
  `sce-build/tests/a_chain_is_admitted_by_a_set_its_reader_chooses.rs`: a view that only keeps declares no judge,
  and its keep's table holds each kept identity whole, in its slot, a featured one under its `cfg`.
- `backends/rust/forge-runtime/src/chain.rs`, `tests`, and `table/walker_tests.rs`: a scan is handed the site
  its hook is shown each entry at, and the table's row names it.
- `sce-build/src/forge/shared_view_reads.rs`, `tests`: two codecs that differ in their name and a flag's default
  have one shape, one whose identifier is of another width another; a set one of whose codecs bears the name of
  the module of shared bodies shares no read (D6), and `shared_head_writes.rs` no head.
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
  states is not; the name is the digest of the value, and each part of the value moves it.
- `backends/rust/forge-runtime/src/chain.rs`, `tests`: one table of a rule scans two chains that admit differently,
  each by the admission its scan is handed.
- `backends/rust/forge-conformance`'s `forge_chain_admission` and `forge_chain_admission_sets` read the views
  that keep, with and without the `gated-known` feature.
- `sce-build/src/forge/shared_bodies.rs`, `tests` (D6): a function's name takes the digest in lower case and a
  type's in upper case; the module holds each item once and refuses two texts of one name; an item that names an
  item or a brought-in name of its codec's module, or `Self` as a function, is named, and one that names only
  what it carries is not.
- `sce-build/tests/a_set_reads_the_views_of_one_shape_by_one_body.rs` and
  `sce-build/tests/a_set_writes_the_heads_of_one_shape_by_one_body.rs` (D6): the one body is the one item of
  the shared module, which names no codec of its group, and each codec calls it there; every function of the set
  and of the module is named in snake case; each codec of the group compiles, every warning denied, beside the
  shared module and its own imports alone.
- `backends/rust/forge-runtime/src/chain.rs`, `tests` (D7): a hook that names a walker of its own walks every
  chain it is handed and one that names none walks by the runtime's
  (`a_hook_walks_its_chains_by_the_walker_it_names`); a judgement by an entry's rank answers the entry it
  refuses (`a_judgement_by_an_entrys_rank_answers_the_entry_it_refuses`); a chain's first entry is kept both as
  its first and in its slot; the walker stops at a failed read; one function of a scan judges by each judge its
  keep holds.
- `backends/rust/forge-runtime/src/chain.rs`, `tests` (D7, amendment of 2026-12-20): the steps of a judgement answer
  what its one call answers of every verdict (`the_steps_of_a_judgement_answer_what_its_one_call_answers`); an
  admission notes only the identities whose repeat it refuses
  (`an_admission_notes_only_the_identities_whose_repeat_it_refuses`); an identity whose body no codec reads is shown
  unread beside one whose body is read
  (`an_identity_whose_body_no_codec_reads_is_shown_unread_beside_one_whose_body_is_read`).
- `backends/rust/forge-runtime/src/chain.rs`, `tests` (D7, second amendment of 2026-12-20): a known body is
  read once in a walk and its view is the hook's, shown before its entry; a body the hook refuses refuses the frame;
  an observer reads none (`a_known_body_is_read_once_in_a_walk_and_its_view_is_the_hooks`); and
  `table/walker_tests.rs`: a table's walker reads each known body once through its hook
  (`a_views_table_reads_each_known_body_once_and_shows_its_view_to_the_hook`).
- `sce-build/src/forge/shared_admissions.rs`, `tests` (D7, second amendment of 2026-12-20): an admission holds no
  part of a chain's bodies, and the text it is named by keeps the name of one that read none.
- `backends/rust/forge-conformance`'s `forge_chain_admission_sets` (D7, second amendment of 2026-12-20): the hook
  is shown each known body as the view its codec read, by the set's codec where the set names one, before the entry
  (`the_hook_is_shown_each_known_body_as_the_view_its_codec_read`).
- `backends/rust/forge-runtime/src/chain.rs`, `tests` (D7, third amendment of 2026-12-20): the chains over one
  entry read their bodies by one type at their own numbers, a set's codec by its number whatever the chain's
  (`the_chains_over_one_entry_read_their_bodies_by_one_type_at_their_own_numbers`).
- `sce-build/src/forge/shared_chain_bodies.rs`, `tests` (D7, third amendment of 2026-12-20): the codecs of the
  chains over one entry are numbered once by their documents' names, each read under the features of the
  identities it is read for.
- `sce-build/tests/a_set_prints_an_admission_its_chains_state_alike_once.rs` (D7, third amendment of 2026-12-20):
  two chains over one entry that read bodies by two codecs admit by the one bodies type the entry's module prints,
  each with its own numbers, and print no bodies of their own; compiled, the walk each chain's read hands its hook is
  one instance for both (`the_chains_over_one_entry_that_read_bodies_are_walked_at_one_type`).
- `sce-build/tests/a_set_prints_an_admission_its_chains_state_alike_once.rs` (D7, fourth amendment of 2026-12-20):
  a chain over the entry that reads no body admits by the entry's bodies, its admission holding no place, and is
  walked by the one instance the chains that read do
  (`the_chains_over_one_entry_that_read_bodies_are_walked_at_one_type`); chains that read alike share one
  admission, printed once, and one that reads by another codec prints its own, each holding the place of its run in
  the entry's one table, which holds each run once and is the only module that prints numbers
  (`an_admission_and_the_numbers_it_holds_are_printed_once`); the arm of a
  codec read for an identity known under a feature, and every line that names its module, is under the feature, and
  the set compiles with the feature off and the module left out and with it on
  (`a_body_read_under_a_feature_is_named_only_in_the_builds_that_read_it`).
- `backends/rust/forge-runtime/src/chain.rs`, `tests` (D7, fourth amendment of 2026-12-20): an admission that
  holds no place reads no body, whatever bodies type its chain names, and each admission reads at its own place of
  one table (`the_chains_over_one_entry_read_their_bodies_by_one_type_at_their_own_numbers`); an admission that
  reads a body differs from one that reads none by a number, the size of an admission without it
  (`an_admission_that_reads_a_body_holds_a_number_and_no_pointer`), and the constant stays within seven words
  (`an_admission_of_identities_below_128_points_at_nothing`); an admission whose run passes its bodies' table is
  refused where its rule is made (`an_admission_whose_numbers_run_past_its_bodies_table_is_refused`).
- `sce-build/src/forge/shared_admissions.rs` and `shared_chain_bodies.rs`, `tests` (D7, fourth amendment of
  2026-12-20): an admission is told by the numbers of the codecs its bodies are read by and holds their place, which
  is no part of its name; an admission is shared over one entry at that entry's place
  (`an_admission_is_shared_over_one_entry_at_that_entry_s_place`); the numbers of the chains over one entry are
  one table, each run once (`the_numbers_of_the_chains_over_one_entry_are_one_table_each_run_once`); and a build
  gate prints as the `cfg` of the builds it holds.
- `sce-build/src/forge/generator/rust_view.rs`, `tests` (D7): a chain that carries a value is scanned by its
  table, with and without an admission.
- `sce-build/tests/a_chain_is_scanned_by_one_routine_over_its_rule_as_data.rs` and the tests of the printed
  read (D7): every chain is walked through its hook with the rule of its site and its keep, the rule names the
  site, the table and the admission, and a chain that carries a value prints no typed rule.
- `backends/rust/forge-runtime/src/chain.rs`, `tests` (D7, fifth amendment of 2026-12-20): a hook whose
  `BodyHook`s show nothing has each body judged once by its codec, its refusal kept, and a hook that shows a body has
  it read for it (`a_hook_that_shows_no_body_has_each_body_judged_once_without_it`); an entry answered in the walk
  is answered as the whole judgement answers it, for every carrier below 256 of dense and listed admissions
  (`an_entry_answered_in_place_is_judged_as_the_whole_judgement_judges_it`); a keep that only notes or only holds
  the first entry is handed each entry (`a_keep_that_only_notes_or_only_holds_the_first_entry_is_handed_each_entry`);
  a site's rule is its site and its places in its set's tables, and a set's places are its runs one after the other
  (`a_sites_rule_is_its_site_and_two_places_in_its_sets_tables`, `a_sets_places_are_its_runs_one_after_the_other`);
  a scan, an admission or a run of places past its set's table is refused where the rule is made
  (`a_rule_whose_scan_lies_past_its_sets_table_is_refused`, `an_admission_past_its_sets_table_is_refused`,
  `a_view_whose_places_run_past_its_sets_table_is_refused`).
- `sce-build/src/forge/chain_tables.rs` and `shared_scans.rs`, `tests` (D7, fifth amendment of 2026-12-20): an
  entry of a set's tables is named by its table and the digest of its value, each table numbers its entries in the
  order of their names and the runs of places follow one another (`an_entry_is_named_by_its_table_and_its_value`,
  `each_table_numbers_its_entries_and_runs_follow_one_another`); a scan is told by the digest of its value
  (`a_scan_is_told_by_the_digest_of_its_value`).
- `sce-build/tests/a_set_prints_an_admission_its_chains_state_alike_once.rs`,
  `a_chain_is_admitted_by_a_set_its_reader_chooses.rs` and the tests of the printed read (D7, fifth amendment of
  2026-12-20): a set prints each scan, admission and run of places once in `SetChains`, each rule is a `const` that
  names its places there, and the set compiles and walks its chains over one entry by one instance; a document
  generated alone prints its own `{Codec}Chains`.
- `scripts/codec_frame_probe.sh` (the `nostd-mcu` gate; D7, fifth amendment of 2026-12-20): the image holds no read
  of a body generic over a hook whose `BodyHook`s are empty, one judgement of a body for the set's bodies, one walk
  for each entry codec and hook and no data of a site rule, at thumbv7em and at the consumer's x86_64 profile.
- `backends/rust/forge-runtime/src/chain.rs`, `tests` (D7, tenth amendment of 2026-12-25): a body is kept as its view
  by the one read that judges it (`a_body_the_view_keeps_is_kept_as_its_view_by_the_walks_one_read`) and by the one
  read that shows it (`a_kept_body_its_hook_looks_at_is_shown_and_kept_by_one_read`); views that keep different bodies
  and one that keeps none hand the walk keeps of one type
  (`views_that_keep_different_bodies_and_none_hand_the_walk_keeps_of_one_type`); two bodies of one codec are kept each
  in the place of its identity
  (`two_bodies_kept_as_views_of_one_codec_are_kept_each_in_the_place_of_its_identity`); and one a set reads by another
  codec is kept as the view of the document's
  (`a_kept_body_a_set_reads_by_another_codec_is_kept_as_the_view_of_the_documents`).
- `sce-build/src/forge/generator/rust_view.rs` and `shared_chain_bodies.rs`, `tests` (D7, tenth amendment): a kept
  body is kept by its identity and in no slot (`a_body_kept_as_its_view_is_kept_by_its_identity_and_in_no_slot`); the
  bodies of a set state one sum of the places its views keep bodies in
  (`the_bodies_of_a_set_state_one_sum_of_the_places_its_views_keep_bodies_in`), an arm for each codec a kept identity's
  document names (`the_codecs_a_body_is_kept_as_the_view_of_are_those_a_kept_identity_s_document_names`); and a chain
  whose set reads the kept codec only in some builds reads by a name of its own
  (`a_kept_body_its_set_reads_in_some_builds_is_read_by_a_name_of_its_chain`).
- `sce-build/tests/a_set_prints_an_admission_its_chains_state_alike_once.rs` (D7, tenth amendment): compiled, two
  chains whose views keep the bodies of different codecs, and one that keeps none, hand their hook one walk and one
  type of keep (`the_chains_whose_views_keep_different_bodies_are_walked_by_one_instance`).
- `scripts/codec_frame_probe.sh` (the `nostd-mcu` gate; D7, tenth amendment): the twelve chains of the walks set over
  one entry codec, three of them keeping a body and of two codecs, are walked by one instance of the walker, and its
  sixteen chains by five, by type (three once equal functions were folded, until the fourteenth amendment).
- `backends/rust/forge-runtime/src/chain.rs`, `tests` (D7, eleventh amendment): the place of a body is looked for
  once, whatever codecs read it (`the_place_of_a_body_is_looked_for_once_whatever_codecs_read_it`); a kept body is read
  at the address its view is kept at, over what the place held, and judged by no arm
  (`a_kept_body_is_read_where_its_view_is_kept_and_judged_by_no_arm`); and the place of a body the document's codec
  refuses, whose frame is read on, is left none
  (`a_kept_body_a_set_reads_by_another_codec_is_kept_as_the_view_of_the_documents`).
- `sce-build/src/forge/generator/rust_view.rs`, `tests`, and
  `sce-build/tests/a_set_prints_an_admission_its_chains_state_alike_once.rs` (D7, eleventh amendment): a kept view that
  is a value is stored whole and any other is read into its place, in the arms alone and in a set that keeps one of each
  (`a_kept_body_is_stored_whole_where_its_view_is_a_value_and_else_read_in_place`,
  `the_chains_whose_views_keep_different_bodies_are_walked_by_one_instance`, which holds them to one walker besides).
- `backends/rust/forge-runtime/src/codec.rs` and `chain.rs`, `tests` (D7, eleventh amendment): the runtime makes a
  rule of the parts of another at the site read in place alone
  (`a_site_hands_its_walk_the_rule_its_codec_states_whole`, which reads the source), and the rule a walk is handed is
  the site's, at one type for a site read in place and every other
  (`a_site_read_in_place_and_every_other_hand_one_walk_one_rule`).
- `scripts/codec_frame_probe.sh` (the `nostd-mcu` gate; D7, eleventh amendment): a message of many chains, generated
  with a build's lists, is walked by one instance out of line in each of its two reads, holds in place no loop its build
  does not name, and weighs what `message.budget` says, at both profiles.
  `sce-build/tests/generate_with_imports.rs`,
  `the_message_the_codec_probe_weighs_is_generated_by_the_lists_it_states`, holds the message's document and lists to
  each other where no MCU target is.
- `backends/rust/forge-runtime/src/chain.rs`, `tests` (D7, twelfth amendment): the rank of an entry is read by one call
  of the one count, once for each entry, in the walk by a set and in the straight read out of line
  (`a_rank_is_read_by_one_shared_call_in_every_walk_out_of_line`); and a keep of no bodies finds no place and is no
  larger than one of some (`a_keep_of_no_bodies_holds_no_place_and_takes_no_word_to_say_so`).
- `backends/rust/forge-runtime/src/table/layout.rs`, `tests` (D7, twelfth amendment): a `Maybe` written by `set` is the
  one `some` makes of the value, over none and over another value, for values of each size and alignment
  (`a_maybe_set_is_the_one_made_of_the_value_whatever_it_held`).
- `backends/rust/forge-runtime/src/chain.rs`, `tests` (D7, thirteenth amendment): a keep that holds no first entry is
  its inputs, its slots and its kinds and no word more, and one that holds it a place and a word more
  (`a_keep_that_holds_no_first_entry_has_no_word_for_where_it_ends`); one that holds it says where it ends, from where
  the scan began (`a_scan_answers_where_the_first_entry_it_counted_ends`).
- `scripts/codec_frame_probe.sh` (the `nostd-mcu` gate; D7, thirteenth amendment): each walk out of line of the x86_64
  image calls the judgement of an entry, or the rank of one, at one place, so its loop stands in it once. A walk of
  each kind that makes the call is the control.
- `backends/rust/forge-runtime/src/chain.rs`, `tests` (D7, fourteenth amendment): a walk refused at its second entry,
  by the entry's read, the admission, the codec of its body or the hook, calls no judgement of how the chain ended
  (`a_walk_judges_no_end_of_a_chain_an_entry_of_which_is_refused`); and a loop whose rule is a type judges how its
  chain ended by the same call, where that may be refused and nowhere else
  (`a_loop_whose_rule_is_a_type_judges_how_its_chain_ended_as_every_loop_does`).
- `backends/rust/forge-runtime/src/chain.rs`, `tests` (D7, fifteenth amendment): the entry in place is told by its
  first byte, the identity and the flag (`the_last_entry_of_a_chain_of_one_identity_is_told_by_its_first_byte`), is
  read by its walk's read in place (`the_entry_a_site_reads_in_place_is_read_by_its_walks_read_in_place`), and a chain
  with no such entry has no such rule (each assertion of `sole_head` by a test of its own).
- `sce-build/tests/a_set_prints_an_admission_its_chains_state_alike_once.rs` (D7, fifteenth amendment): the frames of
  three chains of one identity, in builds that say nothing of them, name their codecs hot, name their chains, and name
  both, read by the document's set as a type, by `BySet` and by a plain cursor, are answered alike: bytes, count,
  refusal and what is kept (`a_chain_of_one_identity_read_every_way_answers_what_its_walker_answers`).
- `sce-build/tests/arms_that_know_other_identities_are_read_by_one_body.rs` (D7, fifteenth amendment): the name of one
  undeclaration's chain reaches the two that admit the same and not the one that knows no identity, the four read by one
  body still (`the_name_of_a_chain_reaches_the_arms_that_admit_the_same`), and every arm reads every frame as in the
  build that names none (`every_arm_reads_every_frame_alike_whether_its_build_names_a_chain_or_none`).
- `sce-build/tests/a_set_reads_the_arms_of_one_shape_by_one_body.rs` (D7, fifteenth amendment): the reach follows the
  forms the build prints (`the_name_of_a_chain_reaches_the_arms_read_by_one_body_with_its_own`).
- `sce-build/src/forge/body_reads.rs`, `tests` (D7, fifteenth amendment): each refusal of a name, by what the chain
  lacks (`a_chain_with_no_one_last_entry_is_refused_by_what_it_lacks`), and a name asks no codec to be hot
  (`a_chain_named_for_its_last_entry_is_one_that_knows_one_identity`). `sce-build/tests/generate_with_imports.rs`: the
  command does as the library
  (`the_last_entry_of_a_chain_is_read_in_place_only_where_the_run_names_it`,
  `a_chain_named_leaves_the_other_cold_codecs_the_form_the_run_names`).
- `scripts/codec_frame_probe.sh` (the `nostd-mcu` gate; D7, fifteenth amendment): the read of one chain at a site its
  build names reaches no walker and does reach the straight read out of line, so the site holds no loop, and the
  message's read by the document is larger than the plain one by no more than one walk for the chain its build names.

- `backends/rust/forge-runtime/src/records.rs`, `tests` (D7, sixteenth amendment): a site is its number
  (`a_site_is_its_number`), and the names of the chains are read off the one text by where they end
  (`a_chains_names_are_read_off_the_one_text_by_where_they_end`).
- `sce-build/src/forge/chain_site.rs`, `tests` (D7, sixteenth amendment): the number is the first 32 bits of the digest
  of the names (`a_site_is_the_first_32_bits_of_the_digest_of_its_names`), and two chains of one number, a pair found by
  trying names, are refused by name (`two_chains_of_one_number_are_refused_by_name`).
- `sce-build/tests/a_chain_is_named_to_its_hook_by_a_number_of_its_set.rs` (D7, sixteenth amendment): the pair in two
  documents neither of which imports the other is refused by the walk, by the check of several documents and by the
  compile of a set, on every backend (`two_documents_of_a_set_whose_chains_are_one_number_are_refused`), and in one
  document, or in two a third embeds, by its compile (`a_document_that_reaches_two_chains_of_one_number_is_refused`);
  the names are answered once (`the_names_a_number_stands_for_are_answered_once`).
- `sce-build/src/forge/shared_bodies.rs`, `tests` (D7, sixteenth amendment): the module holds the names of the set's
  chains, and refuses two of one number (`the_module_holds_the_names_of_the_sets_chains`).
- `sce-build/tests/a_set_reads_the_views_of_one_shape_by_one_body.rs` and the two tests of a set of arms name the codec
  of each entry by `shared_bodies::chain_site_name`; `backends/rust/forge-conformance`'s `forge_chain_admission_sets` asks
  each codec generated alone for its own chain and for the other's.
- `backends/rust/forge-runtime/src/chain.rs`, `tests` (D7, seventeenth amendment): a set whose number none of the
  read's codecs has refuses the entry, and no codec reads the body, for a hook that looks at a body and for one that
  looks at none (`a_set_that_numbers_other_codecs_is_refused_and_no_codec_reads_the_body`).
- `sce-build/tests/a_set_prints_an_admission_its_chains_state_alike_once.rs` (D7, seventeenth amendment): compiled, one
  document generated in two sets that number its codecs differently is read by each under its own set, and refused
  under the other's; a set written by hand that names no body, which is of no generation, reads every chain of both as
  the document's own does (`a_set_of_another_generation_is_refused_and_not_read_by_its_number`).

## Consequences

- A generated Rust tree whose set holds two printed views or more that are one shape but for where an input of a codec
  they embed comes from, or but for a flag no read of them reads, moves (D4, amendment of 2026-12-28): the module of
  shared bodies gains the one body and each such view reads by it. So does one whose set shares a read of a view that
  embeds a codec: the read takes the place of that codec and answers no field of it, and the view is read into its
  place through it. By the second amendment of that day every set that shares a read of a view moves: the read takes
  the place of every field and answers nothing, and the view is read into its place through it. No view's type, no
  function a consumer calls and no answer of one moves.
- Every generated Rust codec whose document names a set that reads a body by a codec moves (D7, seventeenth amendment):
  the body is `SetBody::of` its chain's bodies.
- Every generated Rust codec with a chain moves (D7, sixteenth amendment): its site's constant is a number, its rule
  and its tables hold the site by value, and a codec generated alone prints `chain_site_name`. A set with a chain prints
  that function in its module of shared bodies, once. A hook that read `site.codec` or `site.field` asks the function.
- Every generated Rust codec with a chain its view scans moves (D7, fifth amendment of 2026-12-20): its site's rule is
  a `const` of places, its statics of a scan, an admission and a rule are gone, and its set's module of shared bodies
  holds the set's tables (`SetChains`) and bodies (`SetBodies`); a document generated alone prints `{Codec}Chains`
  and `{Codec}Bodies` in its module. The `nostd-mcu` gate builds the codec frame probe a second time, at the
  consumer's x86_64 profile.
- A generated Rust tree whose set holds two views or more of one shape that reach no chain, two hot bodies or more of
  one shape, or two codecs or more of one shape that its build lists as tables and no table states, moves (D4,
  amendment of 2026-12-20): the module of shared bodies gains the one body and each such view reads by it.
- A generated Rust tree whose set holds two printed views or more that are one shape but for what their chains know and
  keep, or but for the admission sets their documents state, moves (D4, amendment of 2026-12-26): the module of shared
  bodies gains the one body and each such view reads by it. A set that shares a read that names a codec one of its
  documents gates by a feature loses that read.

- A generated tree whose set holds two chains or more of one admission over one entry codec moves: the entry's
  module gains the shared admission and each such chain loses its own. No golden of the tree holds such a set.
- Every printed view that keeps an entry moves: its `Noted` is gone, and its kept locals are slots. A printed view that keeps its chain's first entry and nothing else moves too: its `Noted` is gone where
  the site neither judges by a law nor notes a kind, and holds `KeepFirst` where it does.
- Every generated Rust codec with a chain its view scans or its table states moves: its scan table names no site,
  and its scan or its row names it. A set whose chains state one rule prints it once in its module of shared bodies,
  and each such chain and each table of its codec prints none.
- A generated tree whose set holds two codecs or more of one shape moves: the first prints the one body and each
  calls it. No golden of the tree holds such a set.
- A generated tree whose set holds two envelopes or more of one head shape moves: the first prints the one head and
  each calls it, and none of them prints `write_envelope`. No golden of the tree holds such a set: the tree's
  request has a flag a parent sets, and its response another field list.
- A reader of a generated module finds a shared admission by its name in the entry codec's module; the chain's
  doc comment says where it is.
- Every generated Rust codec a chain of which reads a known body by a codec moves (D7, second amendment of
  2026-12-20): it prints the chain's bodies, its site's rule admits by `AdmitsReading`, its rules and sets name no
  read, and its hook trait asks for each body view's `BodyHook`. Every hook trait gains `read_table_body` and its
  adapter `read_body`. No golden of the tree reads a body by a codec.
- Every generated Rust hook trait moves (D7, third amendment of 2026-12-20): `read_table_body` and the adapter's
  `read_body` take the identity beside the site. A generated tree whose set holds a chain that reads a body moves:
  its entry codec's module prints the bodies, the chain's module its numbers. No golden of the tree reads a body by
  a codec, so the goldens move by the signature alone.
- Every generated Rust codec with a chain that states an admission moves (D7, fourth amendment of 2026-12-20): its
  site's rule admits by `AdmitsReading<B>`, `AdmitsReading::new(&ADMIT)`, `B` the entry's bodies where its set
  reads a body over the entry and `()` where not; an admission of a chain that reads a body ends `.reading(at)`,
  the type that reads the bodies prints the table of their numbers (`impl ChainBodyNumbers`), and no
  `{CODEC}_{FIELD}_BODIES` is printed. `read_table_body` and the adapter's `read_body` take the place of the
  rank's number in that table, `place: usize`, in place of the rank, and the hook trait of a codec whose chain
  states an admission over an entry its set reads a body of asks for `{Entry}BodiesHook`.
- A generated Rust tree whose set shares a body (D6) gains one file, `shared_bodies.rs`, beside its codec
  modules, and its consumer declares `mod shared_bodies` under no codec's feature; the first codec of each group
  no longer prints the body, and each call names `super::shared_bodies`. A consumer that generates its set one
  document at a time collects `GeneratedOutput::shared` of each and writes `compile_rust_shared_bodies` of them.
  No golden of the tree holds such a set.
- Every generated Rust codec with a chain its view scans moves (D7): it prints the rule of each chain's site, and its
  read builds a keep and calls `ChainHook::walk`; a chain that carries a value prints a scan table and no typed
  rule. A consumer whose code names `walk_chain_with`'s eight arguments, `ChainScan`, `ChainScanned`,
  `KeepFirst` or `Kept::nothing` moves to the rule and the keep (`docs/SCE_CODEC_CONSUMER_MIGRATION.md`).
