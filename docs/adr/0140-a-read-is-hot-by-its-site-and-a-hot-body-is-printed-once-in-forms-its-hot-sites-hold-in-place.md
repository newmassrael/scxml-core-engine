# ADR 0140 — A read is hot by its site, and a hot body is printed once in forms its hot sites hold in place

- Status: Accepted (2026-11-26), under the owner's standing rule: the most long-term correct, textbook structure, cost
  ignored, decided by measurement. Its figures are the consumer's measurement of ADR 0139 at its landing (section
  "Context").
- Amends: ADR 0139 (section 1, the build names the codecs on its hot path and their body reads are inlined whatever
  their sites; section 4, the runtime's ZInt reads stay out of line): hotness is a property of a read's site, not of
  a codec; the body of a codec named is hot, and so is every read a hot body makes, transitively; a hot body is
  printed once, in forms held in place that every hot site calls, and its entry points are calls of them, which keep
  the rule of ADR 0137 over the cold sites alone; a hot body reads its ZInts held in place. A codec is named by its
  document's stem or by an alias an import of the set gives it. ADR 0138 (section 2, a ZInt is read by one call of
  its reader's one read): a hot body reads a ZInt by the frame reader's read held in place, the same decode; every
  other body keeps the call. ADR 0137 (section 1): the sites that place an entry point are the cold ones.
- Related: ADR 0128 (a frame's reads are total and its verdict is read once), ADR 0136 (a chain is read by one routine,
  dispatched statically), ADR 0061 (`generate --inline-encode`).
- Requested by: a downstream bare-metal consumer, 2026-11-26.
- Amended (2026-11-26): no public type depends on hotness. A list names its entry's one walk, `{Codec}Walk`, at every
  site, and `{Codec}InlineWalk` is withdrawn; the walk reads its entry held in place where the entry codec is hot, a
  property of the codec decided once; a cold scan of a chain of a hot entry reads by `{Codec}ColdScanWalk`, which no
  list names (section "Amendment, 2026-11-26: no public type depends on hotness").
- Amended again (2026-11-26): a hot body is printed in two forms from its one text, and its entry point is its cold
  form, never a call of the form held in place. The entry point's reads call the entry points of what it holds; the
  form held in place reads what it holds held in place. The one walk of a list reads by the entry point at every site,
  `{Codec}ColdScanWalk` is withdrawn, and a hot body's form held in place scans a chain by a walk held in place and
  reads it by a rule held in place, which no list and no public type names (section "Amendment, 2026-11-26: a cold
  read of a hot body expands no hot body").
- Amended by: ADR 0225, D7, eleventh amendment (2026-12-25): the form held in place of a hot body scans a chain by the
  list's one walk, as its entry point does, and by a walk held in place only where the build names the chain
  (`generate --inline-chain`), or where the chain is scanned by a rule of its own type. By its fifteenth amendment
  (2026-12-26) the second is the one case left: the site of a named chain reads the chain's one last entry in place,
  by a second function of the list's one walk, which for a hot entry codec reads by the form held in place, and every
  other frame by that walk out of line.
- Amended by: ADR 0227, amendment of 2026-12-26: the forms held in place of a hot body are four. Its view's read into
  the place its caller names has one too, `read_into_with_inline`, which is the one body of a view that holds a body;
  the `read_with_inline` of such a view is that read into its default. The entry points are as they were.
- Amended 2026-12-28 (section "Amendment of 2026-12-28" below): the cursor gains one read held in place,
  `read_vle_u64_inline`, for a consumer's own code; section 3's "the cursor's reads keep their one form" is so of the
  reads it had.

## Context

The consumer measured ADR 0139 with its hot set named (the transport frame header, the frame, the push, the put, the
extension entry and its unit, ZInt and ZBuf bodies, the timestamp, the encoding), by callgrind over the same window
and on the same image as before:

- the receive path, an 8-byte put, is +22 instructions a message over its baseline, from +31; the push records are
  back at their baseline;
- the codec area grew +1,434 B over its baseline, from +798.

The size is ADR 0139's own doing. A codec it names is `#[inline(always)]` whatever its sites, and hot codecs such as
the extension entry, the ZInt extension and the encoding are read by cold codecs too: the declarations, the
handshake's init body, the delete, the final declaration's chain. Inlined per codec, their bodies were copied into
those cold sites: `read_declare` 1,500 to 2,469 B, `InitBodyIn::read_into` +868, `MsgDelView::read_with` +450,
`read_chain_into::<DeclFinalExtensionsChain>` +435. The workload made none of those reads hot; the attribute did,
because it was put on the codec.

The remaining +22 is in the frame's step: `SceReader::read_vle_inner` (454 B, out of line, ADR 0138) is called for
each message by the frame's read although the frame and its header are named hot, and the frame's sequence number
costs 62 instructions against the baseline's 57. ADR 0139 section 4 kept the runtime's ZInt reads out of line for
every body, hot or not.

The names were accepted only as the stems of the documents, the name the set's count keeps a codec by, while the
consumer's documents import one another under aliases of their own; ADR 0139 section 1 said the `name` of the
document's `<scxml>`, which is not what the count keeps. The refusal listing the set's codecs made the slip plain,
which is what it was for.

## Decision

### 1. Hotness is a property of a site

A site is the read of one codec's body inside another's: an arm of a variant, an embedded body, the entry of a list
or of a chain (ADR 0137 section 1 counts them). Whether a read is on the hot path is a fact of the path the read is
made on, not of the codec read: the extension entry is read hot inside the put and cold inside a declaration, in the
same image.

The build names the hot roots (`generate --with-imports --inline-decode-for`, `InlineDecode::Codecs`). The body of a
codec named is hot, and the site of each read a hot body makes is hot: the closure of the names over the reads of the
set (`BodyReadSites::hot_codecs`, which walks the edges the count keeps, each holder's sites of each codec it holds).
A codec read from a hot site is hot in turn, whatever else reads it. No codec is made hot by a codec it reads: the
closure goes down the reads, never up.

### 2. A hot body is printed once, in forms held in place; its entry points are calls of them

A codec whose body is hot is printed in two forms from its one body:

- the forms held in place, `#[inline(always)]`: `read_into_inline` of a codec that reads into its destination,
  `read_inline` of one built as a value, `read_with_inline` of a view of its own, and the wrappers of each
  (`read_inline` around `read_into_inline`, `read_into_inline` around `read_inline`, a view alias's
  `read_with_inline`). The body is printed in exactly one of them (a view that holds a body prints it in
  `read_into_with_inline`, ADR 0227, amendment of 2026-12-26);
- the entry points `read_into`, `read` and `read_with`, as before, each now one call of its form held in place.

Every hot site calls the form held in place; every cold site calls the entry point. A codec read only from hot sites
still has its entry points, the functions its own `decode` and an external caller reach. A codec no hot body reads
prints what it printed, byte for byte, but for the walk its view's scan of a chain of a hot entry reads by (amendment
below).

The entry point keeps ADR 0137's rule over the sites that call it, the cold ones: none where one site or none calls
it, `#[inline(never)]` where two or more do. The hot sites are not counted: they call the form held in place. So a
body read from hot and from cold sites has its code once in each hot site and once in its entry point, and a cold
body receives only a call. `BodyReadForms` is what the generation of one codec is told: whether its body is hot, and
the sites that call its entry points.

What a hot body reads it reads by the forms held in place, at every kind of site: the arms of its variant, its
embedded bodies, the entries of its lists, its records (ADR 0130), the scan of a view's lists, and the walk of each
list of its own; a list that shares its entry's walk names that one walk, whose read the entry codec decides
(amendment below). The rule a hot body's chain is read by
(ADR 0136) calls the entry's form held in place; the runtime's routine of the chain stays one out-of-line function per
rule, as ADR 0136 dispatches it statically.

### 3. A hot body reads its ZInts held in place

The frame reader gains `read_vle_u16_inline`, `read_vle_u32_inline` and `read_vle_u64_inline`, `#[inline(always)]`,
which hold the reader's one decode of a ZInt in place (`read_vle_held`). `read_vle_inner`, the out-of-line read every
other body calls, is one call of the same held decode, and `codec::read_zint` stays the one body of every ZInt of
every reader: one decode in the source, two placements of it. A hot body prints the forms held in place, every other
body the calls.

The generated reads are made through the frame reader, which a decode names `cursor`; no generated body reads a ZInt
through `SceCursor`, so the cursor's reads, which only a consumer's own code calls, keep their one form.

### 4. A codec is named by its document's stem or by an alias an import of the set gives it

The count keeps each codec by its document's stem and keeps each import alias of the set with the codecs it names.
A name resolves to the codecs it is the stem of or an alias of: one is the codec named, whichever way it was named;
none is refused with `codegen/inline-decode-codec-not-in-set`, as before; two, the stem of one codec and an alias
another's import gives another, or one alias two imports give two codecs, is refused with the new
`codegen/inline-decode-codec-ambiguous`, which names the codecs the name names. Resolving it to either would inline a
codec the build did not measure with no word said, the defect section 2 of ADR 0139 refuses a misspelt name for. The
record carries no location, no `actual` and no `fix`, for the reasons ADR 0139 gives, and is keyed by the name.

### 5. `InlineDecode::Every` is unchanged

`--inline-decode` marks the one function that reads each body `#[inline(always)]`, as ADR 0136 section 4 says, and
prints no form held in place. It is a property of one document, generated with no knowledge of the forms its imports
print, so it cannot call a form an import may not have. `InlineDecode::Codecs` is a property of a set: every document
of the set is generated with the same names and the same count, so a hot body's every child is hot and has its forms.

### 6. The invariants of ADRs 0128 and 0136 hold

Every read stays total, the frame has one verdict, read once, and no generated read returns early or uses `?`. A
form held in place is the same text as the read it replaced, in another place; the chain is dispatched statically by
its rule, whichever form the rule's read calls.

## Consequences

- No golden moves: with no codec named a body is printed in its entry points alone, as ADR 0137 prints it, and the
  ZInt reads are the calls. `--inline-decode` prints what it printed. No committed tree of generated code changes.
- `HotCodecs` answers `named`, `is_hot` and `sites_of`; its `contains` of ADR 0139 is `named`.
  `InlineDecode::inlines` gives way to `InlineDecode::forms`, which answers `BodyReadForms`. `BodyReadSites` holds the
  sites of each holder and the aliases of the set beside the counts.
- The frame reader has three public reads more; their answers are the out-of-line reads' at every length, cut and width.
- One diagnostic code is added, `codegen/inline-decode-codec-ambiguous` (stage `generate`, no fix), in the error
  contract's catalog, the wire schema and the acceptance appendix.
- A build that names hot codecs gets, for each, its body once per hot site and once in its entry point, where ADR 0139
  gave it once per site of every kind; a codec only cold sites read gets nothing more.

## Alternatives considered

- **Keep hotness on the codec (ADR 0139).** Measured: the codec area +1,434 B, the cold readers of hot codecs carrying
  their bodies. Refused.
- **Name hot sites one by one** (a pair of holder and held). The build would have to spell every edge under a root it
  measured, and the edges below a hot body are hot by construction: a hot body that calls out of line pays the call the
  build named it to remove. Refused: the build names roots, the closure follows the reads.
- **Print a copy of the body for each hot parent** (a hot read written into the parent's module). The text would be
  duplicated in the generated tree, once per parent, and a change of the child would move every parent's file. Refused:
  one source body, a form held in place that the compiler copies.
- **Make the entry point the form held in place and add an out-of-line form for cold sites.** Every cold site and
  every consumer that calls the entry point would change name, and the cold path, the larger, would move. Refused: the
  entry points keep their names and ADR 0137's placement; the hot path names its forms.
- **Hold the whole ZInt decode in place at every body.** That is the size ADRs 0137 and 0138 removed. Refused: held in
  place in hot bodies, a call elsewhere.
- **Give `SceCursor` forms held in place too.** No generated body reads through it. Refused until one does.
- **Resolve a name of two codecs to its stem's codec.** A build that meant the alias would measure the stem's codec
  inlined and its own not, with no word said. Refused: the name is refused, and the stem names the codec.

## Measured

To be measured by the consumer at the landing, on the same image and window, with the same hot set named. Expected
direction: the receive path toward its baseline, the frame's step making no call of `read_vle_inner`; the codec area
back toward +798 B over the baseline, `read_declare`, `InitBodyIn::read_into`, `MsgDelView::read_with` and
`read_chain_into::<DeclFinalExtensionsChain>` at their sizes before ADR 0139, each calling the entry point of the hot
codec it reads.

## Order of the changes

1. The runtime: the frame reader's ZInt reads held in place, `read_vle_inner` a call of the same held decode.
2. This ADR, with the amendment lines of ADRs 0137, 0138 and 0139.
3. `sce-build`: the closure and the aliases in `BodyReadSites`, `BodyReadForms`, the forms held in place in the
   template and in every site a hot body reads through, the new diagnostic code, and their tests.
4. The main session runs the runtime's tests, the `sce-build` tests of the body reads, of `generate --with-imports`,
   of the CLI flags, of the diagnostic contract and of the conformance set; no golden is regenerated.
5. The consumer generates its set with its hot codecs named and measures its receive path and its image.

## Acceptance

Accepted on all of these: the Rust goldens are unchanged; a codec read from a hot and a cold body prints both forms
and each parent calls its own; the hot closure is transitive; a hot body reads its ZInts by the reads held in place; a
codec is named by its stem or an import alias, and a name of two codecs is refused; a set with hot codecs compiles
with and without views; the consumer measures its receive path and its image at the landing.

## Amendment, 2026-11-26: no public type depends on hotness

The consumer generated its set with its hot roots named (the transport frame header, the frame, the push) and no
longer compiled. A list a hot body held named `{Codec}InlineWalk` where it shared its entry's walk (section 2), so a hot
view's list field was `ListView<'a, ExtEntryInlineWalk, K>`, inside a `Bounded`, a `Without` or a chain's kinds alike,
where the same list of a cold view, the list a cold entry point reads, and the consumer's own code name
`ListView<'a, ExtEntryWalk, K>`. A list a cold read gave could not be held where a hot view holds one, and a function
the consumer wrote over the list took one of the two. Whether a read is hot is where the read is held in place, a fact
of the build's workload; a type is the interface a consumer writes against, which naming a hot root must not move.

### Decision

1. **No public type depends on hotness.** Every `pub` struct, enum, union, trait, type alias and field the set
   generates is the same text whatever codecs the build names hot. A hot body differs from a cold one only in the
   functions it calls and in the forms held in place it prints (`read_into_inline`, `read_inline`,
   `read_with_inline`, `read_into_with_inline`, `read_vle_u16_inline` and its widths), which are functions.
   `{Codec}InlineWalk` is withdrawn.
2. **A list names its entry's one walk at every site.** A list that shares its entry's walk (ADR 0049, amendment of
   2026-11-25) names `{Codec}Walk` in a hot body and in a cold one alike; a list with a walk of its own names
   `{Codec}{Field}Walk`, as before.
3. **The read of an entry's walk is a property of the entry codec, decided once.** `{Codec}Walk`'s
   `ListWalk::read_with`, which its `read` and a consumer's walk of the list call, calls the entry's
   `read_with_inline` where the entry codec is in the build's hot closure and its `read_with` otherwise. A walk of its
   own serves one list of one body, so its read stays that body's site, as section 2 says.
4. **A scan reads as its site does.** The scan of a hot body's list reads each entry held in place: a repeat calls the
   form held in place in the body, and a chain is scanned by `walk_chain` over the entry's walk, which reads held in
   place since the entry of a hot body is hot (section 1). The scan of a chain of a hot entry in a cold body reads by
   `{Codec}ColdScanWalk`, which the hot codec's module writes beside its walk: the same entry, the same inputs and
   nothing carried, its read the entry point. It is `pub(super)`, seen by the modules of the set and named by no list,
   so it is no part of the public face, and no cold body's scan holds the hot entry's code. A parent learns that its
   entry is hot from the import (`ImportContext::codec_body_hot`, `InlineDecode::is_hot`).

### Consequences

- No golden moves: with no codec named, `{Codec}Walk` reads by the entry point as it did, no module writes
  `{Codec}ColdScanWalk`, and every scan names the walk it named.
- With codecs named, a codec no hot body reads prints what it printed but for one name, the walk its view's scan of a
  chain of a hot entry reads by; without views it prints what it printed, byte for byte.
- A consumer's walk of a list of a hot entry reads each entry held in place wherever the list is held, a cold view's
  included: the walk is one type, and its read is the entry codec's.
- A consumer that named `{Codec}InlineWalk` names `{Codec}Walk`.

### Alternatives considered

- **Keep `{Codec}InlineWalk` and convert between the two.** Every signature a consumer writes over a list would name
  the build's hot roots, and a set generated with other roots would break it again. Refused: the defect itself.
- **A walk generic over the site** (a parameter of `ListView` or of the walk). The site is still in the type. Refused.
- **`{Codec}Walk` reads by the entry point everywhere, and a hot scan reads by a walk held in place that no list
  names.** A consumer's walk of a list on its hot path would call the entry out of line, the call the build named the
  root to remove. Refused: the walk's read follows the entry codec.
- **The scan of a cold body reads by `{Codec}Walk` too.** Its text would be what it was, but `walk_chain` instantiated
  for each cold chain of a hot entry would hold the entry's body, the size section 2 removed. Refused.
- **The chain's scan rule reads the entry** (a read on `ChainScanRule`, as `ChainRule::read` reads the eager entry).
  Every view's chain rule would change shape, and with it every golden that holds a view. Refused while a walk of the
  set's own modules says the read.

### Acceptance

Accepted on all of these: the Rust goldens are unchanged; for each set generated with a codec named hot and with
none, every `pub` struct, enum, union, trait, type alias and field declaration is the same text, file by file; a crate
that names a hot view's list `ListView<'a, {Entry}Walk, 0>`, holds a cold view's list where the hot view holds its own
and walks either compiles against the hot set; a hot entry's walk reads it held in place, a cold scan of a chain of it
calls its entry point, and with no codec named neither changes.

## Amendment, 2026-11-26: a cold read of a hot body expands no hot body

### Context

The consumer generated its set with the hot roots the transport frame header, the frame and the push, and measured it
on the same image and window as before. The codec area is +11,377 B over its baseline, where it was +1,434 B under ADR
0139; the receive path did not move, 4,346.9 against 4,332. The growth is off the hot path, in functions the hot closure
does not hold:

- entry points of codecs in the hot closure, which cold parents call: the wire expression's `read_into` 1,994 B, the
  extension entry's 1,278 B, the encoding's and the ZBuf slice's 1,111 B each, the ZBuf extension's 621 B, the
  extension entry's view `read_with::<()>` 1,211 B and the delete's 1,250 B;
- the entry point of a cold codec with one site, left to the compiler and inlined into its cold parent: the init
  body's `read_into` 863 B, and `read_declare` +1,084 B;
- the one walk's lazy read: `ListIter<ExtEntryWalk>::next` 1,288 B and `walk_chain` over that walk for the delete's
  chain 1,002 B.

Section 2 made an entry point of a hot body one call of its form held in place. A call of an `#[inline(always)]`
function is the function's text, so the entry point held the whole hot body, and through it the whole hot subtree:
every read the hot body makes is the form held in place of the child, held in place again. Every cold caller of a hot
codec, a declaration reading the wire expression, the init body reading an extension, paid for the subtree in the entry
point it calls, or, where it is the one site and the entry point carries no attribute, in itself. The walk's read was
the entry's form held in place where the entry is hot (first amendment), so every walk of a list of a hot entry, a
consumer's iteration and `walk_chain` alike, held the entry's body. Hotness was a property of the site in the closure,
and of the codec again in the entry point and in the walk.

### Decision

1. **A hot body is printed in two forms from its one text.** The template prints the body once per form, each time
   with the fields as that form reads them: the entry points (`read_into`, `read`, `read_with`), whose every read is
   a cold site and calls the entry point of what it holds and the frame reader's out-of-line ZInt read; and the forms
   held in place (`read_into_inline`, `read_inline`, `read_with_inline`, and since 2026-12-26 `read_into_with_inline`,
   ADR 0227; `#[inline(always)]`), whose every read is a hot site and calls the form held in place of what it holds
   and the ZInt read held in place. No entry point calls a form held in place, so a cold read of a hot body, wherever
   it is, expands no hot body: the cold form of a hot codec is the text a cold codec prints. The entry points keep ADR 0137's rule over the cold sites, as section 2 says.
2. **A walk reads by the entry point at every site.** `{Codec}Walk`'s `ListWalk::read_with`, which a consumer's walk of
   a list and every entry point's scan of a chain read by, calls the entry's entry point whatever the entry codec and
   whatever the body that holds the list: a walk is a read a consumer makes of a list after the frame is read, and no
   read of a hot body. A walk of a list's own (`{Codec}{Field}Walk`) reads the same way. `{Codec}ColdScanWalk` is
   withdrawn: the walk is cold itself. The count of ADR 0137 keeps the walk of a list as a site of its entry's view, and
   no hot body holds it, so it places the entry point with the cold sites (`BodyReadSites::count`).
3. **A hot body's form held in place reads its chains held in place by items no list names.** (Amended by ADR 0225,
   D7, eleventh and fifteenth amendments, for the scan of a chain: only of one scanned by a rule of its own type.) Its scan of a chain reads by a walk held in place: `{Codec}HeldWalk`, which the module of a hot codec writes
   beside its walk, `pub(super)`, where the list shares its entry's walk; `{Codec}{Field}HeldWalk`, private to the
   holder's module, where the list has a walk of its own. Its eager read of a chain reads by
   `{Codec}{Field}HeldChain`, private to the holder's module. Each is the item it is held in place of but for the read
   of an entry, the entry's form held in place: a walk held in place carries from one entry to the next by its walk's
   own `advance`, and a rule held in place ends, carries and asks the kinds of an entry by the chain's rule, so the
   two of one chain say these by one text. The chain's rule `{Codec}{Field}Chain` reads an entry by its entry point at
   every site.
4. **Public types stay identical with and without hot roots.** Every item this amendment adds is `pub(super)` or
   private; the first amendment's test of the public face holds unchanged.

### Consequences

- No golden moves: with no codec named a body is printed in its entry points alone, which read as they read, and no
  item held in place is written.
- A codec outside the hot closure prints what it prints with no codec named, with its view and without: a cold scan
  of a chain of a hot entry reads by the list's one walk again.
- Expected, measured by the consumer at the landing: each symbol above shrinks toward the size of the cold body it
  is, a call of each child's entry point and of `read_vle_inner` in place of each child's held body; `read_declare`
  and the init body back toward their size before ADR 0139; `ListIter<ExtEntryWalk>::next` and `walk_chain` over
  `ExtEntryWalk` a call of the entry's entry point per entry. The hot path's text is the form held in place it was, so
  the receive path is not expected to move; `walk_chain` is instantiated once more for each chain a hot body scans,
  over the walk held in place.
- A consumer's walk of a list of a hot entry on its own hot path calls the entry point once per entry, where the first
  amendment held it in place. The build that wants that walk held in place has no type to name for it; that is the
  price of the walk being a read the frame's hot path does not make.
- A consumer that named `{Codec}ColdScanWalk`, visible to the set's modules alone, names nothing in its place.

### Alternatives considered

- **Keep the entry point a call of the form held in place and mark it `#[inline(never)]` at every cold site.** The
  entry point would stay one function, but it would still hold the whole hot subtree, once per hot codec: the size of
  the closure copied into every cold entry point of it. Refused: the cold form is what a cold read asks for.
- **Keep the walk's read held in place for a hot entry** (the first amendment). Measured: `ListIter::next` and
  `walk_chain` over the walk hold the entry's body for every list of the entry, the cold delete's included. Refused: a walk
  is not a read the hot path makes. The first amendment refused the walk reading by the entry point because a
  consumer's walk on its hot path would make a call per entry; the consumer's measurement says the walk is off the path
  it names hot.
- **A rule or walk generic over the form** (a parameter of `ChainRule` or of `ListWalk`). Every view's list type and
  every chain rule would change shape, and with them every golden. Refused: the items held in place are private
  functions of the set, written beside the items they hold in place.

### Acceptance

Accepted on all of these: the Rust goldens are unchanged; the entry point of a hot codec calls no form held in place
and reads its ZInts by the call; its form held in place calls the forms held in place of what it holds; a cold parent
of a hot child calls the child's entry point and holds no form held in place; the walk of a list reads by the entry
point, hot entry or cold; a hot body's form held in place scans a chain by a walk held in place and reads it by a rule
held in place, and its entry point by the list's walk and the chain's rule; the walk of a hot body's list is no hot
site of its entry; a codec outside the hot closure prints what it prints with no codec named, with views and without;
the public declarations of a set are the same text with and without hot roots; the hot sets compile, a chain with a
walk of its own among them.

## Amendment of 2026-12-28: the cursor holds one ZInt read in place, by name

### Context

Section 3 left the cursor's reads in one form, since no generated body reads a ZInt through a cursor and only a
consumer's own code calls them. A downstream consumer has such a place on its hot path: the sequence number of a frame
whose header carries no chain. It is one ZInt, and a frame reader for it would be begun and ended by a call each. So
the 92 bytes of the cursor's shared read run once a frame for that number, and nothing else on the path runs them.

### Decision

`SceCursor::read_vle_u64_inline` answers a ZInt of one or two bytes where it is called and calls the program's one
decode (`read_vle_long`) for any other, as the frame reader's reads held in place do. What it answers, and where it
leaves the cursor, is what `read_vle_u64` answers and leaves. A caller names it; no generated body does, and
`read_vle_u64` is one call at every field as before.

Only the width asked for is held. A `vle_u16` or a `vle_u32` read in place through a cursor has no reader.

### Consequences

A frame whose sequence number is one or two bytes makes no call for it, and one of three bytes or more makes one call
where it made two. Each place that names the read holds the short answer once more. An image that names it nowhere is
the image it was.

### How the result is held

`backends/rust/forge-runtime/src/reader.rs`: the held read answers what the call answers, at every length of chain cut
at every byte (`a_zint_read_in_place_reads_as_its_call_reads_it`), and makes no call for a short ZInt and one for a
longer (`a_frames_zints_call_the_out_of_line_reads_this_many_times`). `codec.rs` holds the text of it to one decode.
