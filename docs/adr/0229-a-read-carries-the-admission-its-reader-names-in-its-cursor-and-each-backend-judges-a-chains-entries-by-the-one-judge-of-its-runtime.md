# ADR 0229 — A read carries the admission its reader names in its cursor, and each backend judges a chain's entries by the one judge of its runtime

- Status: Accepted (2026-12-14), under the owner's standing rule: the most long-term correct, textbook structure, cost
  ignored; decided, not asked.
- Requested by: a downstream consumer, 2026-12-14 (SR17 and SR18 of its requests): the admission of a chain
  (ADR 0173 decision 5, ADR 0199) is printed only by the Rust backend, so a node built on C, C++, Go, Kotlin, Swift or
  Python judges every extension chain by hand, and a Query whose chain carries the flag of a shared memory marker and
  states its admission is refused on every backend.
- Amended: 2026-12-15 (D8: an admission's constant is numbers where its identities allow, and a view's kept places
  are its table's row's; D9: an admission the chains of a set state alike is one constant, whatever bodies it reads),
  at a downstream MCU consumer's request.
- Amended: 2026-12-17 (D9: a shared admission prints no read of a body; each body is read by the runtime's one read
  at its codec's walk, ADR 0199 amendment of 2026-12-17), at a downstream consumer's request.
- Amended: 2026-12-17 (D2: the Rust backend carries a read's admission in its cursor and its reader too, and a hook
  answers nothing of it), at a downstream consumer's request.
- Amended: 2026-12-17 (D8: a view's kept places are a row by the rank its admission answers, and that rank is one
  number in every build), at a downstream consumer's request.
- Amended: 2026-12-26 (D4: a C11 value answers its chain's entries by a count and by the entry at a place, and a C++
  value as one view of them, wherever it holds the chain), at a downstream consumer's report.
- Amends: ADR 0199 (D6, "only a backend that shows a chain's entries to a hook has a participant's read to judge
  them in"; D8, where each construct is printed), ADR 0225 (D1 and D2 speak of the Rust printer; the other backends
  print each set and each chain's rules as constants of the codec's own header, D3 below).
- Related: ADR 0077 section 7 (a node holds less than a frame says; the capacity is answered after every other
  refusal), ADR 0081 (a codec is planned once and each backend prints the plan), ADR 0128 (one reader per frame, its
  first refusal the frame's), ADR 0130 (a chain's entries are shown at a site), ADR 0180 D6 (a view keeps an entry by
  identity).

## Context

ADR 0199 lets a reader hand a read the set it judges a chain by, makes an identity known only in a build with a
feature, reads a known identity's body by a codec, reserves a value of the carrier, and places a chain's entries in the
parts by identity. Each of these the Rust backend prints through its scan table (ADR 0225), and every other backend
refuses the codec by name (`own_chain_admission_refusal`), because ADR 0199 tied the judgement to the hook a Rust view
shows each entry to.

The judgement does not need a hook. It needs, for each entry a read walks, the entry's carrier and its bytes, the
chain's rules, the set the reader named, and what the chain has read before it. Every backend's decode walks a chain
entry by entry over a cursor, and each has a value that holds the entries read.

A second gap is narrower. A zenoh Query's extensions carry the flag of a shared memory marker to the entry after it
(`<sce:entry-flag-bind input previous-entry-id>`) and state their admission. The Rust scan held the state an entry
hands the next as its own, and was written for none, so the document was refused.

## Decision

### D1 (R-C). A chain that states its admission carries one flag from one entry to the next

The scan that judges a chain hands each entry the flag it carries from the entry before, as the walk that decodes it
does, so a chain that states its admission and binds one entry flag is admitted and its view keeps its entries. A
chain that states its admission and binds two is refused by its binds on every backend
(`chain_admission_carry_refusal`): the state one entry hands the next would be two flags, which no document states,
and a chain that states no admission binds as many as it did.

### D2. The admission of a read is carried in its cursor

A read is a participant's when its reader hands it a set, and an observer's otherwise (ADR 0199). On a backend whose
decode is a walk over a cursor, the cursor holds the participant's admission: the set it judges by and the entry it
refused once it refused one. An observer's cursor holds none, and its read judges nothing and reads every frame whole,
as the decode always did.

- A codec whose chains state which entries they admit prints a participant's read beside its decode,
  `<codec>_decode_admitting(cursor, out, set, refused)` on C11, the static `decode_admitting(cursor, ...,
  admission_set, refused_entry)` of the codec's struct on C++, `Decode<Codec>Admitting(cursor, ..., admissionSet,
  refusedEntry)` of the codec's package on Go, `decodeAdmitting(cursor, ..., admissionSet)` of the codec's companion
  on Kotlin, which answers the refused entry beside the decode's answer, the static `decodeAdmitting(&cursor, ...,
  admissionSet:, refusedEntry:)` of the codec's struct on Swift, the class method `decode_admitting(cursor, ...,
  admission_set=None)` of the value's class on Python, whose refusal carries the refused entry: it hands the cursor
  the admission of `set`
  (the document's own rules where `set` is none), decodes, and puts back the admission the cursor held.
- A decode that reads a part of the frame through a cursor of its own (a body bounded by a length) makes that cursor
  from its parent's (`sce_forge_cursor_part` on C11, `SceCursor::part` on C++, `SceCursor.Part` on Go,
  `SceCursor.part` on Kotlin, Swift and Python), which inherits the admission. A
  body embedded in place is read by the parent's cursor. So one read judges every chain it reads, the chains of the
  bodies it holds among them, by the one set its reader named, in the order the frame holds them, and its first
  refusal is the frame's (ADR 0128).
- The read refuses with a status of its own (`SCE_FORGE_CODEC_CHAIN_ENTRY_REFUSED` on C11,
  `CodecError::ChainEntryRefused` on C++, `codec.ErrChainEntryRefused` on Go, `CodecError.ChainEntryRefused` on
  Kotlin, `CodecError.chainEntryRefused` on Swift, `ChainEntryRefused`, a `CodecError`, on Python), and the refused
  entry
  is its chain's site (the codec's name and the chain's), its place among the chain's entries, its identity, whole,
  its mark and why (ADR 0199, D5), and the status the body's codec answered where that is why.

The cursor is the one value every decode of a frame is handed and hands on, so it is where a fact of the whole read
belongs: no decode signature changes, and a codec that holds no chain that states its admission reads exactly as
before.

**Amended 2026-12-17: the Rust backend carries it so.** The Rust view kept the shape ADR 0199 gave it: the hook a
read was handed chose the set per chain (`ChainHook::admission`), said whether it judged at all
(`ChainHook::ADMITS`), and was handed the refusal (`ChainHook::refused`). A fact of the whole read was asked of a
value generic over the codec's entry types, so each generated hook trait printed three answers beside the one that
shows an entry, each scan's instance carried the questions, and a caller that chose a set wrapped its hook
(`Admitting`) and so made another instance of every read. The Rust read now has the shape of the others:

- A `SceCursor` carries `Option<&'static AdmissionSet>` and the entry its last frame was refused for. A cursor made
  by `SceCursor::new` carries `AdmissionSet::DOCUMENT`, as a read whose hook chose no set was judged.
  `SceCursor::admitting(set)` names the participant's set, `SceCursor::observing()` names none, and
  `SceCursor::refused()` answers `Option<(ChainSite, RefusedEntry)>`. `SceReader` and `Records` answer the same.
- The reader of a frame holds a copy of its cursor's, and hands the refusal back with the frame. A reader of a part
  of the frame (`SceReader::begin_within`, `begin_frame`) is made from the frame's and inherits the set; the entry
  it refused is the frame's where the frame had not failed, so the first offender is the frame's as it was. The
  reader records an entry only while it has recorded no fault, and the fault with it, so the two can not disagree.
- `ChainAdmit::admit` is handed the reader: it reads the set there, and records there what it refuses. A reader that
  carries no set is judged nothing, its entries shown, each with the rank of its identity.
- `ChainHook` is `entry` alone, and so is `TableHook`; a generated `{Codec}Hook` answers `show_table_entry` alone.
  `ChainHook::{ADMITS, admission, refused}`, `TableHook::{admits, admission, refused}`, the hook trait's
  `table_admits`, `table_admission` and `table_refused`, and `Admitting` are gone.
- One set judges one read. A hook could answer a set per chain; a cursor can not, on any backend. A frame whose
  chains of several codecs need rules of their own states them in one set: each rule speaks of what a chain itself
  states (its mark, its reserved value, its bodies by site), so one set says them for every chain.
- What was judged by the document's rules whatever the hook said stays so: a record of `Records` skipped unread
  (`Records` reads past it with no hook), the body an identity names, which its chain's rules read by a reader of its
  own, and a second reading of a span already admitted (`ListView::iter`). No frame is judged otherwise than it was.

Verdicts and wire bytes are unchanged. A cursor and a reader each grow by one reference and by the room for one
refused entry, held on the stack of the read.

**Amended 2026-12-18: that room is four words of a 32-bit target.** It was an `Option<(ChainSite, RefusedEntry)>`,
forty bytes there, and a decode holds it twice, beside its cursor and beside its reader, whether it refuses an entry or
not: each decode of the MCU frame probe (`scripts/codec_frame_probe.sh`) took 88 to 96 bytes more of its stack, and
three of them more than the list they decode, which the probe refuses. The room holds the site by its place, since a
site is data of its codec, and the identity as two words, which no alignment pads (`HeldRefusal`,
`backends/rust/forge-runtime/src/records.rs`, its size asserted where it is compiled for a 32-bit target). So a scan
is handed its site as `&'static ChainSite`, as a table's chain always was, and `refused()` answers what it answered.
Since docs/adr/0225, D7, sixteenth amendment (2026-12-26), a site is a number of 32 bits, held there by value in the
word its place took, and `SceCursor::refused()` answers that number.
A room the caller lends instead (a reference the cursor carries) was not taken: the cursor has one lifetime, the
frame's, so a view read from it could not outlive the room.

### D3. One judge per runtime, the rules of each chain data of its codec

Each runtime has one function that judges an entry (`sce_forge_chain_admit` of `sce/c/forge/codec.h`,
`::SCE::Forge::chain_admit` of `sce/forge/codec.h`, `codec.ChainAdmit` of the Go runtime's `codec/admission.go`,
`chainAdmit` of the Kotlin runtime's `Admission.kt` and of the Swift runtime's `Admission.swift`, `chain_admit` of
the Python runtime's `sce_forge_runtime.admission`, as `ChainAdmit` is the Rust runtime's). The walk of each chain
that states its admission calls it after each entry it reads, with the chain's rules, the entry's carrier, the bytes
the entry occupies, its place and the known identities the chain has read (`sce_forge_cursor_admit`,
`::SCE::Forge::cursor_admit`, `codec.CursorAdmit`, `cursorAdmit`, `cursor_admit`, which passes where the cursor
holds no admission); the Kotlin, the Swift and the Python walk hold their place and the identities they have read in
a `ChainWalk`.

- The rules of a chain are a constant of its codec: its known identities, whole and ascending, each whether a second
  entry of it refuses the frame and the read of its body where a codec of the document reads it; the range of the
  carrier an identity is read off; the bit that marks an entry mandatory; the reserved value; and the byte a body
  starts at (`AdmissionSpans`, one reading of the document for every backend, `admission_plan.rs`).
- An identity known under a feature (ADR 0199, D3) is a row of the table compiled under that feature's macro (C11 and
  C++ share the preprocessor, the macro and the code that prints the guard, `admission_plan.rs`), so in a
  build without it the identity is unknown; the table ends with a row of no identity, so a table whose every row a
  build leaves out is still an array. Swift gates the row as it gates an arm (ADR 0072, amendment of 2026-11-16): the
  rules append it after `#if !SCE_FEATURE_<NAME>_OFF`, so a build that sets the condition does not know it. Go,
  Kotlin and Python keep every arm a feature decides in every build (ADR 0072), and so know every identity a feature
  decides.
- A set is a constant of the codec whose document names it, and a body it reads by a codec of its own is named by its
  chain's site and the identity, whole.
- The judge reads in the order D5 of ADR 0199 fixes. A body is read from the entry's bytes after its carrier; a body
  whose codec refuses for the capacity a deployment gives its value (ADR 0077 section 7) is no refusal of the entry,
  as the frame is well formed and the node holds less than it.

### D4. A value holds every entry; what a participant is shown and keeps is read off it

The eager value of a codec holds every entry its read walked, so its encode writes the frame it read, the entries a
participant does not know among them. What a participant's read shows and keeps is a pure function of the value:

- an entry is shown where this build of the chain knows its identity (`<codec>_<chain>_shows` on C11, the static
  `chain_shows_<chain>(entry)` on C++, `ChainShows<Chain>(entry)` on Go, `chainShows<Chain>(entry)` of the
  companion on Kotlin, the static `chainShows<Chain>(_:)` on Swift, `chain_shows_<chain>(entry)` of the module on
  Python);
- the entry a kept identity's member names (ADR 0180, D6) is the last entry of that identity the chain holds, none
  where it holds none or where this build does not know the identity (`<codec>_kept_<keep>` on C11, `kept_<keep>()`
  on C++, each over the entries `chain_entries_<chain>()` answers, the method `Kept<Keep>()` on Go, over the entries
  `ChainEntries<Chain>()` answers, `kept<Keep>()` on Kotlin and Swift, over the entries `chainEntries<Chain>()`
  answers, `kept_<keep>()` on Python, over the entries `chain_entries_<chain>()` answers).

A value read by a read that refused is no value a participant keeps.

**Amended 2026-12-26: a C11 value answers how many entries a chain holds and the entry at a place.** It answered them as
a pointer and a length (`<codec>_<chain>_entries(self, &len)`), read off the member the value holds the chain in.
Where a gate group holds the chain (ADR 0065, section 6, R4 and R6), the value has no such member and the header did not
compile; and no pointer and length could answer it, since the arm of a gate on a bare entry holds the others and the
entry's place (R6a), so the chain is nowhere one array. `<codec>_<chain>_entry_count(self)` and
`<codec>_<chain>_entry_at(self, at)` read every form alike:

- the member of its own, or the arm of the group that holds the chain, by one function of the printer
  (`held_entries`, `c11_source.rs`), which decides each form an arm holds a chain in;
- in the arm that holds a bare entry as its place, the entry at that place is a constant of the function, its
  identifier and the arm it selects, the flag that ends the chain clear, as the encode writes that flag. A header whose
  function no unit calls holds no such constant, and one that does holds one entry's size of read-only data;
- past the last entry, and in a value that holds no chain, `entry_at` answers `NULL` and `entry_count` 0.

`<codec>_kept_<keep>` reads the entries through the two, from the last back to the first of the identity it meets.
Refusing the form by name was not taken: the codec's read judges the chain and its encode writes it, so only the reader
of its entries was missing.

**A C++ value had the same gap, and answers a chain's entries as one view.** `chain_entries_<chain>()` answered a
`Span` read off an accessor the value has none of where a group holds the chain. It answers a
`::SCE::Forge::ChainEntries` (`sce/forge/membership.h`): a size, the entry at a place and an iteration, over the
entries of a list and, where the chain holds one as its place, that one where it stands. The runtime's `entries_of`
reads it off each form a value holds a chain in, one overload for each, and the printer names only the arm
(`entries_read`, `cpp_source.rs`), so a form a value gains later has its reader beside its type or does not compile.

**Of the others, only Go had it, for the one group its printer writes.** A Go value printed from its plan holds a chain
one flag decides with another field in an arm, and `ChainEntries<Chain>()` read a method it has none of; it reads the
arm as the encode does (`chain_read`, `go_source.rs`). A codec whose gates ask what a chain holds keeps Go's template,
and one whose chain a group holds keeps Kotlin's and Swift's, whose value holds each member of a group in a field of
its own. Python read the arm already.

### D5. A chain placed by identity stays the Rust backend's

A chain whose parts place its entries by identity (ADR 0199, D7) changes the parts, not the read: its parts hold the
entry of each known identity in a member of its own and the entries forwarded unread. Only the Rust backend's parts
are written that way, so every other backend refuses such a chain by its place
(`placed_chain_refusal`, `prints_placed_chain`), a backend that prints a chain's admission among them, until its
parts are written so.

### D6. Every backend is held to the one corpus of verdicts

`tests/forge/conformance/binary_model.py` states, for each frame of each codec whose chains state their admission,
what a participant's read answers by the document's rules and by each set the document names: the entry it refuses, or
the places of the entries it shows of each of the codec's own chains and the place of the entry each kept identity
names. The Rust harness reads the oracle's rows itself; for every other backend the conformance render folds them
(`fold_admission_cases`) into `admissions`, spelled with the names that backend's header gives the set, the read and
the chain's functions, and the backend's harness fragment runs each.

### D7. The backends print it one at a time

`prints_chain_admission` names the backends that print a chain's admission; each joins it in the commit that prints
it, its refusal sweeps and the acceptance document's section 2.24 changed with it, in this order: C11, then C++, Go,
Kotlin, Swift and Python. A backend that has not joined refuses the codec by name, and the conformance schedule reads
the same sentence (`codec_construct_refusal`), so no lane runs a case its backend refuses.

### D8. An admission's constant is numbers where its identities allow

Amendment of 2026-12-15, at a downstream MCU consumer's request, measured on its position-independent `no_std`
image. Each Rust `ChainAdmit` was 64 bytes holding three references (its list of known identities, the places a
table keeps entries in, its rules) and each `ChainRules` one (its bodies). A constant that holds a reference is placed
in `.data.rel.ro`, which such an image copies into RAM and relocates at start-up: 2,024 bytes of it for the
consumer's admissions and rules, besides 16 bytes of read-only data per known identity, every identity of that
consumer lying below 0x80 and every repeat rule `Last`.

- `ChainAdmit` holds what it judges by as numbers. Where every identity its chain reads lies below 128 (the
  identity's mask below 0x80), it holds the identities it knows as the bits of two words and those whose second entry
  refuses the frame as the bits of one word, by their rank among the known ones; the rank is the bit a scan notes the
  identity by (`Seen`), as its place in the list was. Where an identity may lie past 127 it holds the list, as
  before. `ChainAdmit::new` chooses the form from the identities the constant states, the shared plan's
  (`AdmissionSpans`), where the constant is made: it is a `const fn`, evaluated when the generated crate is built,
  so the rule that picks the form is stated once, beside the judge that reads both forms, no printer states it again,
  and a constant written by hand takes the same form. The dense form keeps no reference to the list, which is then
  in no image.
- The reserved range and value, the mark's bit and the byte a body starts at are fields of the admission.
  `ChainAdmit::ruled` copies them out of the `ChainRules` it is handed and keeps a reference to the rules only
  where the document reads a known identity's body by a codec, the one part of them that is a table of functions.
- The places a view its table reads keeps entries in (ADR 0180, D6) are a fact of the view, not of what its chain
  admits: `table::Form::Chain` names them (`kept`) beside the admission, and `CodecTable::new` refuses a place
  of an identity the admission does not know, an identity kept twice, and a place of a chain that states no
  admission. `ChainAdmit::keeping` is gone.

An admission whose identities lie below 128 and whose document reads no body by a codec is then numbers alone, at
most seven words (56 bytes on a 64-bit target), held as read-only data no relocation writes. No verdict moves:
`chain::tests` holds both forms to the stated list for every carrier from 0 to 255, each read after every other,
under each repeat rule, and the corpus of verdicts (D6) is unchanged. An admission no rules were handed now asks the
set for a body it names of the chain, where it asked none; no generated set names one, since a set that reads a body
of a chain rules the chain (ADR 0199, amendment of 2026-12-10).

Amendment of 2026-12-17, at a downstream consumer's request (SR27): one judge of an entry decides what is kept and
what is noted, and it decides the same in every build. ADR 0225 D2, amended the same day, had the scan of a printed
view keep and note by the rank its admission reads. Three places still asked a second time which entry one is: the
table's walker looked a kept entry up by its identity, a view declared a judge of its own (`Noted`) beside its
scan where it judged by a law too, and a gate on an identity known under a feature was noted by a test of each
entry, since a build without the feature had no rank for it.

- The rank of an identity is its place among those the document states, not among those the build knows.
  `ChainAdmit` is made of every stated identity, with no `cfg` on one, and `ChainAdmit::lacking` is told those the
  build leaves out, one word of bits by rank. An identity a build leaves out is judged as before: unknown, refused
  where its entry is marked and the set refuses such an entry, read past otherwise, shown to no hook and kept
  nowhere (ADR 0199, D3). It is noted in the scan's `seen` and its rank is answered, so a gate that asks for it
  reads what the frame holds. The shape of what follows a chain is what the sender laid out by the marker it
  wrote; a build that does not know the marker reads that shape like any other.
- `table::Form::Chain` names its kept places as `KeptPlaces`, a slot for each rank and the places, `None` where the
  view keeps none. `KeptEntry` names no identity. The table of the slots is made in a constant by
  `ChainAdmit::kept_by_rank`, which gives an identity the build leaves out `NO_PLACE`, and the table of the kinds a
  gate asks for by `ChainAdmit::by_rank`, which gives every stated identity its kind. A table that places an identity
  the chain does not state, or one twice, or is of another count than the stated identities, does not compile, and
  `CodecTable::new` refuses a row whose slots are of another count, name no place, or name one twice.
- A walk clears the field of every kept identity before its chain is read, in every build. In a build without an
  identity's feature the walker wrote that identity's field nowhere, so it held what its place held before the read.
- No view declares a judge. What a scan is handed beside its kept entries is the runtime's: the law's, the first
  entry's (`KeepFirst`), the kinds' where the chain states no admission or the gate asks for part of an identity
  (`NoteKinds`), or a pair of them, which `Judge` is for. The kinds are said to `NoteKinds` by a type, `Asked`,
  with the runtime's `EntryKinds`, as the eager read is told them (ADR 0136), and not by a closure, so the scan is
  handed no function.

No verdict moves, and no value a build read before. An admission holds one word more. Held by
`an_identity_a_build_leaves_out_keeps_its_rank_and_is_kept_nowhere` and
`a_build_without_a_feature_notes_the_identity_it_leaves_out_and_shows_none_of_it` of the runtime's `chain.rs`, by
`a_view_keeps_no_entry_of_an_identity_its_build_leaves_out` of its `table/walker_tests.rs`, and by
`forge_chain_gated_marker.rs` of the conformance crate, which reads the same frames in a build with the feature and in
one without.


### D9. An admission the chains of a set state alike is one constant, whatever bodies it reads

Amendment of 2026-12-15, beside D8. ADR 0225 D1 prints once, in the entry codec's module, an admission two chains or
more of a set state alike, and left with its chain every admission that reads a body by a codec its document names,
since the read of the body was a function of that chain's module. A downstream MCU consumer's set states several
admissions alike, one of them by three chains and two others by two chains each, and each of those chains printed its
own admission, its rules and the read of each body.

- Such an admission is one item of the set's module of shared bodies (ADR 0225, D6): the read of each body, the
  rules that name the reads, and the admission, named `CHAIN_ADMIT_` and the digest of its value as D1 names one,
  each read named by that digest and its identity. Each chain that states it hands the item up
  (`SharedItem::admission`) and names the admission there, `super::shared_bodies::CHAIN_ADMIT_<digest>`, for its
  scan and its keep, and prints no admission, rules or read of its own. It is printed there and not in the entry
  codec's module because it names each body's codec, which the entry codec does not import and a build may leave out
  under a feature of its own: the module of shared bodies is where an item that names codecs of the set goes (D6),
  and every item of it a build may not call is allowed to be unused.
- The value two admissions are compared and named by (`SharedAdmission`) holds each body's codec by its name, not by
  the alias a document imports it under, so two documents that read one codec under two aliases state one
  admission. An admission that reads no body by a codec has the value, the name and the place it had.
- The rule such a chain is scanned by is shared whatever the chain admits, in the same module: a scan is handed its
  admission beside its rule (docs/adr/0225, D3, amendment of 2026-12-17).
- A codec whose bodies are its own (`render_codec_sharing_bodies`, where an item would name something of the
  codec's module) prints such an admission itself, as it prints every other body.
- The table of a chain's view (ADR 0180) names the shared admission in its row too, whether the view is read by it
  or printed beside it, and states no admission, rules or read of its own (a constant names a `static` from Rust
  1.83, below the runtime's 1.85); this replaces ADR 0225 D1's table that judges by its own constants.

One body read and one rules constant per distinct admission, and one admission, are then what a set holds, however
many chains state it.

Amendment of 2026-12-17, at a downstream consumer's request (SR20). The module of shared bodies no longer prints the
read of each body: an admission it holds names, for each body, `read_body` at the walk of the body's codec, the
one read of a body the runtime states for every codec (ADR 0199, amendment of 2026-12-17), by the path of that
codec's module. The item is then the rules and the admission alone; what makes it an item of that module, that it
names each body's codec, is unchanged. One read of each body codec, and one rules constant and one admission per
distinct admission, are what a set holds.

Amendment of 2026-12-20 (docs/adr/0225, D7, second amendment of 2026-12-20): an admission holds no read of a body,
which a type of the chain's own module reads, so it names no codec besides its entry codec and is printed once in
its entry codec's module as D1 prints one, whatever bodies its chains read. The item of the module of shared bodies
this decision added is gone.

## Consequences

- A C11 node reads a frame as a participant through `<codec>_decode_admitting` and as an observer through
  `<codec>_decode`, which reads as it did. The C11 cursor gains a member, which `sce_forge_cursor_init` sets to
  none; a consumer that writes a cursor by hand starts it from `sce_forge_cursor_init`.
- The rules of a chain are printed per codec on C11 rather than shared by a set's codecs as the Rust backend's are
  (ADR 0225, D1): a C11 image holds each codec's header as one translation unit's static data, and sharing them would
  need a unit of the set no C11 tree has.
- The C11 decode of a chain that states its admission notes where each entry starts and calls the judge once an entry
  is read: one test of the cursor for an observer's read.
- A C++ node reads as a participant through the static `decode_admitting` of the codec's struct. The rules, the sets
  and the body reads are static members of the struct, each a function-local constant, so a program holds one copy of
  each whatever the units that include the header. `SceCursor` gains a member, `nullptr` from its constructor, and
  `part`; `CodecError` gains `ChainEntryRefused`. `sce/forge/codec.h` is an input of the embed manifest, so the
  commit that changes it emits `embed/MANIFEST.json` again.
- A Go node reads as a participant through `Decode<Codec>Admitting` of the codec's package. The rules and the sets
  are values of the package, each answered by a function; the value answers its chain's entries and kept entries by
  methods, an entry of a value printed from its plan (ADR 0081) as the source the decode read. `codec.SceCursor` gains
  a field, nil from `codec.NewSceCursor`, and `Part`; the codec package gains `ErrChainEntryRefused`.
- A Kotlin node reads as a participant through `decodeAdmitting` of the codec's companion, whose `Admitted` answers
  the refused entry beside the decode's `Decoded`, so no parameter is written through. The rules and the sets are
  values of the companion; the value answers its chain's entries and kept entries by methods, an entry of a value
  printed from its plan as the source the decode read. A codec printed from its plan whose such chain a group of its
  memberships holds, in the classes of the kinds each arm says (ADR 0065), keeps the template's encode, whose value
  holds the chain's entries as the frame does. `SceCursor` gains `admission` and `part`; `CodecError` gains
  `ChainEntryRefused`.
- A Swift node reads as a participant through the static `decodeAdmitting` of the codec's struct, which throws as the
  decode does and writes the refused entry through `refusedEntry`, an `inout` that is written whether the decode threw
  or not. The admission is a final class every copy of the read's cursor shares, its refused entry behind a `Mutex`,
  so the entry a decode refused through the copy it reads by survives the copy it discards when it throws. The rules
  and the sets are static members of the struct; the value answers its chain's entries and kept entries by methods,
  the entry codec's own values both where the value is printed from its plan and where it is not. A codec printed from
  its plan whose such chain a group of its memberships holds keeps the template, as on Kotlin. `SceCursor` gains
  `admission`, `part` and a readable `position`; `CodecError` gains `chainEntryRefused`.
- A Python node reads as a participant through the class method `decode_admitting` of the value's class. The Python
  cursor holds the set alone: a Python refusal is an exception that leaves every decode between the judge and the
  reader, as no decode catches a `CodecError`, so the refused entry is the `entry` of the `ChainEntryRefused` the
  judge raises, and the first refusal is the read's. The rules, the sets and whether a read shows an entry are
  constants and a function of the codec's module, as its `encode_source` is; the value answers its chain's entries and
  kept entries by methods. Every Python codec is printed from its plan, so a chain a gate group of its memberships
  holds is read off the arm the value holds, as its encode reads it. `SceCursor` gains `admission`, `part` and
  `since`; `sce_forge_runtime.codec` gains `ChainEntryRefused` and the runtime the module `admission`.

- A Rust admission whose identities lie below 128 and whose document reads no body by a codec, and every rules
  constant, is read-only data with no relocation (D8). One whose document reads a body by a codec keeps one reference,
  so it stays in `.data.rel.ro` on a position-independent image. A scan's rule points at no admission (docs/adr/0225,
  D3, amendment of 2026-12-17).
  A consumer that builds a `table::Form::Chain` by hand names `kept`.
- The C11 and C++ lanes owe D8: a C11 `sce_forge_chain_rules_t` holds its site's two strings and its table of
  known identities by pointer, and so do the C++ rules, so a position-independent C or C++ image places every
  chain's rules in `.data.rel.ro` too. Their dense form is printed by the generator from the same plan, the bits of
  the known identities and of their repeat rules as literals, since a C11 compiler evaluates no function to build an
  array; a C++ printer may compute them in a `constexpr` constructor as Rust does. The Go, Kotlin, Swift and Python
  runtimes hold their rules as values of a managed heap or of the module, where a reference costs no start-up
  relocation, and owe nothing for this.
- A Rust set holds one admission, one rules constant and one read of each body per distinct admission (D9). A
  consumer whose set shared no item before may now have a module of shared bodies to compile, `shared_bodies.rs`,
  beside its codec modules, as ADR 0225 D6 states for every item of it.
- The lanes owe D9 as follows. A C11 `sce_forge_chain_rules_t` and the C++ rules hold their chain's site, so the
  chains of a set cannot share one until the site is handed beside the rules, as ADR 0225 D3 hands it beside a Rust
  scan table; that move comes first, then one constant per distinct admission in a module of the set's. (The site in
  the C11 and the C++ rules is a number since ADR 0225, D7, sixteenth amendment, 2026-12-26, and holds no address; it
  is in the rules still, so both debts stand.) The Go,
  Kotlin, Swift and Python rules are values of their runtime's heap or module, one per chain, which cost no start-up
  relocation; sharing them is no requirement there.

## Alternatives considered

- **A hook on every backend, as the Rust view has.** Rejected: a hook is a Rust view's way to show a chain's entries
  to a reader that keeps none of them; a backend whose value holds every entry has them, and the judgement needs the
  set, not a callback.
- **An admission parameter on every decode.** Rejected: every decode signature, and every call of a held codec's,
  would change for a fact only some reads have; the cursor already travels with the read.
- **A judge printed per chain.** Rejected for the reason ADR 0225 gives for Rust: the judgement is one algorithm over
  data, and printing it per chain multiplies the code by the chains and lets two printers disagree.
