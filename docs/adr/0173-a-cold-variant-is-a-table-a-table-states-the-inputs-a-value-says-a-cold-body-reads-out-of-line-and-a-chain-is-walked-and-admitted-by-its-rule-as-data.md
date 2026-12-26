# ADR 0173 — A cold variant is a table whose arm is a row, a table states the inputs a value says, a cold body reads its fields out of line, a chain is walked by one routine over its rule as data, and the document says which entries a chain admits

- Status: Proposed (2026-11-30). Accepted per decision on the criteria of section "Acceptance", which are fixed here,
  before any measurement of this record, in the form of ADR 0171: a decision whose step passes them is accepted with no
  further acceptance step; a step that fails one is followed first by the record that repairs that axis.
- Date: 2026-11-30
- Amends: ADR 0155 (a cold codec is a table): a codec that dispatches a variant is a table whose variant is a row
  (decision 1), and a table states the flag inputs a value says, a count with an offset and a gate group (decision 2). ADR 0140 section 1 and ADR 0138 (forms held in place only on the hot path; one function out of line where
  a copy bought nothing): a cold body printed as an entry point reads and writes each field through one function of the
  runtime (decision 3). ADR 0136 section 1 and ADR 0171 decision 5 (a chain is read by one routine per rule; the rule
  names its site): the scan of a view's chain is one routine per entry walk and hook, its rule data (decision 4). ADR
  0130 and ADR 0155 section 5 (the hook refuses what the consumer does not admit; no document states the refusal of a
  mandatory unknown extension): the document states which identities a chain knows and what it does with a mandatory one
  it does not, and the walk judges it before the hook is shown an entry (decision 5).
- Amended by: ADR 0180 (proposed 2026-12-02), each on the landing of the step that moves it: decision 1's variant row
  reads its arm into the value's `#[repr(C, uN)]` variant at the offsets its table states; decision 2's inputs a value
  says are fields its table reads; decision 3 is the form of a codec the build keeps printed off its hot path by name;
  decisions 4 and 5 are its chain row, whose admission may name the field each known entry is kept in. ADR 0195
  (proposed 2026-12-06), decision 2: what decision 4's scan hands each entry it counts to is a value it is handed, not
  a type it is instantiated at. ADR 0228 (2026-12-14): decision 3's writes take the sink itself, generic over it and
  made once for each sink, where they took a sink object and were made once for each error, and the write of a run
  presents the sink to the one write of a walked run's slices. ADR 0225, D7 (2026-12-18): decision 4's chain that
  carries a value from one entry to the next is scanned by its table whether it states its admission or not
  (`ChainScanByType::CarriesATest` is gone), and the scan of every chain whose rule is data is a walk through the
  view's hook, handed the rule of the chain's site and a keep.
- Related: ADR 0100 sections 1.1 and 1.2 (the masked tag and dispatch at every use, landed 2026-11-30 as the request
  SR6 of the same lane), ADR 0171 decisions 2 and 6 (an arm's entry; the length of an embedded body), ADR 0128 (every
  read total, one verdict), ADR 0137 (a body is read by one function placed by its sites), ADR 0077 section 7 (storage
  profiles).
- Requested by: a downstream bare-metal consumer, 2026-11-30 (its codec size lane's requests SR1 to SR5), under the
  owner's standing rule: the most long-term correct, textbook structure, cost ignored, decided by measurement.

## Context

The consumer's codec job on its cooperative no-std image is 63,994 B against the C implementation's 36,890 B for the
same protocol. Read by line table, about 13 KB of it is lines of this runtime held in place per field of a printed
body, and the rest is the printed bodies of codecs ADR 0155 leaves printed and the consumer's hand code above the
codecs. Five shapes keep them:

- **A cold codec that dispatches a variant is printed** (`NotATable::Codec(CodecShape::Variant)`), however cold it
  is: the declaration (nine kinds), the interest, the OAM, the transport's init, open, close, keep-alive and join, and
  the scouting messages. With them their arm entries (ADR 0171 decision 2) are printed bodies.
- **The session and declaration bodies keep their writes printed** (the declaration and undeclaration bodies, the
  interest body, the init and open bodies). The request read the reason as a bound their encodes refuse; decision 2
  records what it is.
- **A cold body printed as an entry point holds the runtime's field forms in place.** A cold codec ADR 0155 does not
  make a table (a view of its own type, a gate that reads a chain's kinds, a disjunction) is printed in the forms ADR
  0140 holds in place for the hot path: `take_array::<1>` and the inline VLE fast path at each field. Of the 11,994 B
  of runtime lines in the consumer's cold and hand bodies, most are these.
- **A view's chain scan is one instance per chain rule.** `walk_chain::<W, C, H, K>` is generic over the rule `C`,
  whose site, end, depth, flag and carries are constants; the consumer's image holds seven instances of 80 to 136 B,
  each walking the same entry type with the same hook.
- **Admission is judged by hand at every site.** No document states which extension identities a chain knows or that
  an unknown one marked mandatory refuses the message (ADR 0155 section 5 left it to the hook for that reason). The
  consumer judges each chain by hand, per site (4,406 B): which identities the site knows, the refusal of a mandatory
  one it does not, the rule for a repeat.

## Decision

### 1. A cold codec with a variant is a table whose variant is a row (SR1)

A cold codec (ADR 0155 section 1) that dispatches a variant is a table when its envelope's fields are rows ADR 0155
section 2 states and every arm's body is itself a table. Its table gains a row `Read::Variant` that names the tag as a
bit range of an earlier row (with the excepted bits of a masked tag cleared, ADR 0100 section 1.1) and a static
`VariantTable`: the arms in ascending tag order, at most sixteen, each its tag, its body's table and the inputs the
envelope binds into it (`VariantArm { tag, table, inputs }`: a declaration's arms take the envelope's flags), and the
default.
`read_table` reads the tag, finds the arm by a search over the arms, tells the value which arm it holds
(`TableOut::arm(row, index)`, a store like the others) and reads the arm's table into the value's arm; a tag no arm
names is the default's, read as the default's table, or refused as the printed read refuses it where the variant has no
default.
`write_table` writes the envelope's rows and the arm's rows, the arm the source names. An arm's entry of a cold codec
(ADR 0171 decision 2) is one call of the runtime's `write_table_arm(sink, envelope_table, envelope_rows, arm, arm_rows)`.

A variant stays printed, and the generator says so by name, where an arm's body is not a table (its reason is the
body's, `NotATable::Arm { arm, reason }`), where an arm or the default imports a body dispatched by its caller's
tag (ADR 0100 section 1.2, whose default is held as a checked pair the walker does not build), and where the variant's
tag is no bit range of an earlier row. A view of its own type stays printed (ADR 0155 section 2).

### 2. A table states the inputs a value says, a count with an offset and a gate group (SR2)

Corrected 2026-11-30, before any code of it landed. The request read that the session and declaration bodies keep
their writes printed because an encode can refuse a byte string's or a text's bound (`NotWrittenByTable::MayRefuse`).
Neither the conformance set's bodies nor the consumer's generated tree hold such an encode: every one is total
(`encode_source` answers the sink's error), since a bound the wire states is held by the field's type (ADR 0077
section 3) and a value past it cannot be made. A writer that checks bounds would be reached by no document, and is not
built. What keeps those bodies printed is read from the generator's reasons:

- **the value says a flag input** (`NotWrittenByTable::SaysInput`): the open body and the declaration and
  undeclaration bodies, whose embedded key expression or gated fields say the flag their parent writes;
- **a row is derived from such an input** (`NotWrittenByTable::Derive`): the interest body's `header.N`;
- **a gate group** (`CodecShape::GateGroup`): the init body, whose `S` gates two fields held as one;
- **a count with an offset** (`UnstatedField::OwnForm` for `sce:length-arith`): the init body's identifier, whose
  count is a nibble plus one.

Decided: the table states each of them. The writer is handed the inputs the value says (`TableSource` answers them,
and a derive row takes one as it takes a row); a row's count states its arithmetic, applied by the read and inverted
by the derive of the write; the rows a gate group holds share its gate, and the value's store holds the group. A form
of these that a table cannot state soundly keeps its codec printed, by name. A codec whose encode can refuse stays
printed as `MayRefuse`, as ADR 0155 section 3 has it.

### 3. A cold body printed as an entry point reads and writes its fields out of line (SR3)

In a set that names its hot roots, a body outside the hot closure that is printed (a cold codec that is not a table, a
cold codec's view of its own type, and their writes) reads each field through the runtime's
`cold::{read_u8, read_vle_u32, read_vle_u64, take_slice}` and writes it through `cold::{put_u8, put_vle, put_slice}`:
each `#[inline(never)]` and generic over nothing but the sink's error (`&mut SceReader<'f>`; `&mut dyn SceSink<Error =
E>`, of which a program has two), each recording the reader's first refusal as the reads it replaces do (ADR 0128).
Generated, for a field of a cold body:

    let flags = ::sce_forge_runtime::cold::read_u8(r);
    let id = ::sce_forge_runtime::cold::read_vle_u64(r);

The forms ADR 0140 holds in place (`take_array::<1>`, the inline VLE) are the hot closure's, as before. A set that
names no hot root has said no read is cold, and is printed as today.

### 4. A view's chain is scanned by one routine per entry walk and hook (SR4)

`walk_chain` is an `#[inline(always)]` shell over `#[inline(never)] walk_chain_with::<W, H, K>(reader, rule, hook,
scan)`, where `rule` is the chain's `&'static ChainScanTable`: the site (ADR 0171 decision 5), the end and the depth,
the bit range of the entry's identifier carrier that is the flag, and the bit ranges the chain carries from one entry
to the next, which ADR 0155 section 5's `ChainTable` already states (one type, not two). The entry walk answers its
entry's identifier carrier, the number the rule's ranges are bits of. The hook is shown the site as it is today
(`ChainSite`, compared by value), so the consumer's hooks are unchanged. A chain whose flag or carry is not a bit
range of the carrier keeps its typed rule, and the generator says so by name.

Amended 2026-11-30 (the lane's request SR7). The consumer measured `walk_chain_with`'s instance whose hook is `()`
at 2,289 B, and at 1,394 B for its admitting hook. The four typed `walk_chain` copies the instances replaced were
545 B in all. The rule's values (the end, the depth, whether the chain states its admission) were branches inside
the loop that never change, and the compiler copied the whole loop, with the entry's read, once for each value. What
the rule decides is now made out of the loop, each part one function out of line and generic over nothing, shared by
every instance: whether another entry is read, the admission, the carry and the flag after an entry, and the guards
after the loop. An instance is the loop of the entry's read, its carrier and the hook's show. It holds no branch on
the rule to copy, and a hook that reads as an observer (`ChainHook::ADMITS` false) calls no admission. (ADR 0229 D2,
amended 2026-12-17, moved that answer from the hook to the read's cursor, `SceCursor::observing`.)

Amended 2026-12-02 (the lane's size request after SR7). The consumer measured `RuleScan` on two Cortex-M images at
588 B (`admits` 370, `after` 138, `next` 52, `close` 28), linked whole by an image with one or two chains. Read
from the code, three things made those functions general where no image needed them to be:

- **The admission was a runtime branch on the table** (`Option<&ChainAdmit>`), so an image whose hook reads as a
  participant linked the judgement whether or not any of its chains states one. The judgement found an identity by a
  binary search over pairs of 64-bit keys, and read the identity and the mandatory mark each by a variable 64-bit
  shift, which on a 32-bit core is a sequence of its own.
- **`after` interpreted the table's carries**, which no generated scan table holds: a chain that carries is scanned by
  its typed rule (`ChainScanByType::CarriesATest`), and the walk's `advance` states the carry for every later walk of
  the list in any case.
- **The flag that ends the chain was read by a variable 64-bit shift** of the entry's carrier.

Decided:

- **What a chain admits is the type of its table's admission.** `ChainScanTable<A = AdmitsEvery>`, `A: Admits`
  (sealed): `AdmitsEvery` for a chain whose document states no admission, whose `admits` is `true` and inlined, so
  its scan calls nothing; `&'static ChainAdmit` for one that states it, judged by `ChainAdmit::admit`, one function
  out of line and generic over nothing for every such chain. The scan is `walk_chain_with::<W, H, J, A, K>`, and the
  generated `static` of a chain that states its admission names `ChainScanTable<&'static ChainAdmit>`. A program
  links the judgement only where a chain states one; one with chains of each kind on one entry walk and hook holds two
  instances, one of which calls no admission. The instance holds no branch on it for the compiler to copy the loop by.
- **The scan carries what its walk's `advance` carries**, as `walk_chain` does. A scan table states no carry, and
  `ChainScanTable::new` refuses one where its `static` is made, so it does not compile. `RuleScan` reads the chain's
  `ChainTable` and nothing else: `next`, `after` (the flag, then `next`) and `close`. The count is the instance's,
  kept in the one test of the frame that also hands the entry to the judgement of a law (ADR 0065 §6 R8, amended the
  same day: the law's step is one function per law).
- **A flag is tested where it lies in the carrier**: the flag that ends the chain and the mandatory mark are masks the
  constructors compute (`Span::in_place`), read with no shift. The known identities, at most `KNOWN_IDENTITIES`, are
  searched in one pass, a loop of one comparison; `ChainAdmit::new` also refuses an identity outside the bits its
  `id` reads, which no entry could have.

The constraint of SR7 holds: no value of the rule is a branch in an instance's loop, and no rule is inlined into an
instance. What an image links is what its chains state: `next`, `after` and `close` for any chain scanned by its
table, and the judgement only where a chain states its admission.

Amended 2026-12-06 (ADR 0195, decision 2). What the scan hands each entry it counts to, the law's judgement or what
the view notes of the chain, was the type `J`, which each site that notes something declares, so each such site was
an instance of its own and the count of instances grew with the sites. It is a value: `walk_chain_with::<W, H, A,
K>(reader, rule, hook, scan, judge)` and `walk_chain::<W, C, H, K>(reader, hook, scan, judge)`, with `judge:
Option<&mut dyn Judge<W::Entry<'f>>>`, `None` where nothing is judged. The admission stays a type, for the reason
above. An instance is one per entry walk, hook and admission.

Amended 2026-12-25, at a consumer's request. Three of its codecs each hold a chain whose document knows one entry, a
part of the message that may be left out. The consumer counted 525 instructions on x86-64 for one such message, at the
runtime it was built with: 206 in `walk_chain_with`, 103 in the judgement of the entry, 95 in the step that reads its
body, 60 in `cold::read_u8` and 61 in `memcpy`. It asked that a first head which is that entry's constant, with the
flag that says another follows clear, be answered at once, and that every other head go to the walker, with the same
answers.

- **It is one more use of the straight read, and no second path beside the walker** (replaced for a named chain by
  ADR 0225, D7, fifteenth amendment, 2026-12-26: its site tells the entry by its first byte and reads that entry alone,
  by the one text of a turn every walk has; the byte is known from the chain's scan and admission, not from its entry
  codec). At a site its build names to be
  walked in place, a read by the document's own set holds the loop there with the chain's rule a constant (ADR 0225,
  D7, ninth and eleventh amendments). The case asked for is that loop's first turn, and every other head is its later
  turns, so the answers are the walker's by one text. A test of the head before the loop would need the entry's first
  byte apart from the read of the entry, which an entry codec does not state (its identifier is a field at a place,
  not a byte of the frame), and would be a second text to hold equal to the first.
- **The property is that the document states one identity**, whatever the codec, the body or the keep. In such a chain
  an entry after the first is a repeat or one the chain does not know, so the frame of one entry is the ordinary frame,
  and its rank is known once its identity is. In a chain of several identities the rank says which entry it is, the
  place of its slot and of its body's codec, so it has to be found. That chain is read in place at such a site as well
  and gains nothing further here.
- **The rank is one comparison.** At a site held in place, `ChainAdmit::rank_held` compares the identity with the one
  the document states (`ChainAdmit::sole`), both constants of the site, where it shifted and tested a word of bits and
  counted those below. A chain of several identities reads its rank as before. A walk out of line reads the admission
  it is handed and asks for the rank by the one call every such walk makes (`rank_counted`, ADR 0225, D7, twelfth
  amendment): there the one identity would have to be found at each entry. The site is told by its type (`SoleLast`,
  whose one entry is such a site's since ADR 0225, D7, fifteenth amendment), so nothing is chosen at run time.
- **How a chain ended is judged by a call only where it may be refused.** `RuleScan::close` calls the judgement where
  the last entry read declares another, or where the chain ends with its frame at a depth, and answers every other
  chain with no call: those are the cases in which `close_chain` can refuse. The judgement is handed three values and
  not the scan, so no walk keeps its scan in memory for that call. This is every walk's, one of a table's chain among
  them, not a site's of one identity alone. A walk refused in its loop asks nothing of how the chain ended, since the
  frame keeps its first refusal (ADR 0225, D7, fourteenth amendment, 2026-12-26).
- **What a consumer states to get it.** Its build names the chain (`BodyReadSites::inline_chains`, `--inline-chain`;
  ADR 0225, D7, eleventh amendment, before which naming the codec hot gave it, and fifteenth amendment, since which the
  name asks for the chain's one last entry in place and for no loop), and its read names the document's own set as a
  type (`ByDocument`). A chain it does not name is walked by one instance for its sites: the
  straight read's for a read by `ByDocument`, the walker's for one by `BySet`, by an observer or by a hook that names
  no admission. A site not named does not get the comparison in place of its walk: every unit would hold it, and
  nobody asked for its bytes.
- **What it costs.** A named site holds one entry's read in place (the loop, until ADR 0225, D7, fifteenth amendment),
  which is the cost of the name and not of this amendment. Neither the bytes of such a site, nor what the close's test
  adds to each walk, nor the instructions of the read as it is now have been measured. `scripts/codec_frame_probe.sh` reads one chain of one identity three ways, by the
  walker, by the straight read out of line and by the one in place (`sce_codec_frame_sole_*_decode`), and prints the
  bytes of each. The figures are recorded here when they are taken, on it and on the consumer's images.
- **What the other two counts are.** The runtime the consumer counted at lacks ADR 0227's amendment of 2026-12-22, by
  which a view that keeps an entry is read where its place stands; before it, such a view was built apart and copied
  whole, as one its set reads by a table or by a body it shares still is. Read from the code, that copy is the
  `memcpy`, and it is every such view's and not a chain's of one identity.
  `cold::read_u8` is decision 3's read of a field in a codec off the hot path: naming the codec hot takes it out of that
  codec's own reads, and not out of its body's codec, which the bodies of the set read as its own build form has it.
- **What is not decided.** The request is of Rust's read. The write of a chain asks no rank and judges no admission, so
  the comparison has no place there. The other backends judge each entry by a loop over the identities the chain knows,
  in one function of their runtimes, and have neither a hot list nor a read whose set is a type, so they have no site
  this form could stand at. They are left as they are, and whether they carry a like cost has not been counted.
- **Tests.**
  - `a_chain_of_one_identity_read_in_place_answers_what_the_walker_answers` (the runtime). It reads every frame of up to
    two bytes, which is every head with every body of one byte, and every frame of three and four bytes drawn from ten,
    by chains that state one identity in each form an admission holds it in, at both ends, with a depth and without. By
    the document's set, in place and out of line, and by four sets named at run time, each read answers the walker's
    count, verdict, refused entry, bytes left, entries shown and body kept.
  - `the_rank_a_site_held_in_place_reads_is_the_rank_the_admission_states`,
    `a_chain_of_one_identity_makes_this_many_calls` and
    `how_a_chain_ended_is_judged_by_a_call_only_where_it_may_be_refused` (the runtime) hold the comparison to the rank,
    the read in place to one call of the body step and none of the judgement or the close, and the close to its cases.
  - `a_chain_of_one_identity_read_straight_answers_what_its_walker_answers` (the generator) generates three codecs of
    one identity, hot and cold, and reads 21,618 frames by each: the view, the verdict, the refused entry and every call
    of a hook that is shown each entry and each body are the same by a cursor, by `ByDocument` and by `BySet`.

No verdict moves, and no byte a codec reads or writes.

### 5. The document says which entries a chain admits, and the walk judges it (SR5)

A `<sce:tlv-chain>` may state its admission: `unknown-mandatory="refuse"` with `mandatory-flag="<carrier>.<flag>"`,
the bit of the entry's identifier carrier that marks an entry mandatory, and one `<sce:known id="..." repeat="..."/>`
per identity the chain knows, its id the carrier's identity bits with the mandatory bit cleared. `repeat="last"`
(the default) shows every occurrence in chain order, so a hook that keeps by identity holds the last;
`repeat="refuse"` refuses the frame at a second occurrence. The generator prints per chain a `static ADMIT:
ChainAdmit { known: &'static [(u64, Repeat)], mandatory: Span }` in the rule, and the walk judges each entry before the
hook is shown it: an unknown mandatory entry, or a refused repeat, is the frame's verdict
(`CodecError::ChainEntryRefused`, ADR 0128); an unknown entry not marked mandatory is read past and not shown. The hook
keeps entries only.

The rule is the participant's: a hook says whether it reads as one (`ChainHook::ADMITS`, true by default; since the
amendment of 2026-12-17 of ADR 0229 D2 the read's cursor says it, `SceCursor::observing`), and a hook that reads for an observer of the traffic (an analyzer reporting a mandatory extension nobody implements) sets it false
and is shown every entry, as today. The eager decode (`read_chain_into`, `read_chain_table`) reads what the peer sent,
as today: it is the observer's read. Only the Rust backend shows a chain's entries to a hook (ADR 0130); every other
backend refuses a document that states admission, by name, until it prints a hook.

## Consequences

- Decisions 1 to 3 move no golden of a set that names no hot root. Decision 4 moves the Rust goldens of every view
  whose chain is scanned (the rule becomes a static); decision 5 adds a grammar element and moves no golden whose
  document does not use it.
- The runtime gains `VariantTable`, `write_table_arm`, the `cold`
  module, `walk_chain_with`, `ChainScanTable` and `ChainAdmit`, each with unit tests over tables written by hand.
- A cold read costs a call per field and the walker's dispatch; a hot read costs what it costs.

## Alternatives considered

- **Compare a hook's sites by the address of the rule's static** (the request's form). Rust does not promise that two
  statics of equal content keep distinct addresses under every optimisation, and the hook's signature would change for
  no gain over comparing a two-pointer value. Refused: the site stays a value. (It is a value of 32 bits since ADR 0225,
  D7, sixteenth amendment, 2026-12-26.)
- **A writer that checks a row's bound** (the request's form of decision 2). No document's encode refuses a bound,
  since the field's type holds it; such a writer would be reached by nothing. Refused.
- **Judge admission in the eager decode too.** The observer that reads a capture must still see a mandatory extension
  no one implements; the decode reads what the peer sent and the participant's seam judges it, which is the hook.
- **Hold a variant's default dispatched by its caller's tag in a table.** The default is a checked pair (ADR 0100
  section 1.2) whose constructor refuses a body that does not match the tag; a store by index would build it field by
  field. Refused for this record: such a variant stays printed by name.

## Acceptance

Each decision is accepted on all of these, at its landing:

- the Rust goldens of sets that name no hot root are unchanged (decisions 1 to 3), and the goldens decision 4 moves
  compile and round-trip;
- a conformance set with hot roots named compiles with and without views, its codec vectors and round trips hold, and
  its public declarations are the same text as with no tables;
- no hot body calls `read_table`, `write_table`, `write_table_arm`, `walk_chain_with` or a
  `cold::` function;
- the generator's list of codecs that are tables and why the others are not names every new reason;
- the consumer measures its codec job and its client on the landing's SHA, its wire tests (the C differential, the
  corpus, writer against builder, reader against decode) unchanged.

## Order of the changes

1. This ADR.
2. Decision 4 (SR4), then decision 5 (SR5) on it: both are the chain's.
3. Decision 3 (SR3).
4. Decision 1 (SR1), then decision 2 (SR2) on it: both are the table's.

The three lines are independent and land as each is ready, one SHA each to the consumer.
