# ADR 0227 — A view read into a place its caller names writes each field there once and reads each body it holds where it stands

- Status: Accepted (2026-12-12), under the owner's standing rule: the most long-term correct, textbook structure, cost
  ignored; decided, not asked.
- Amends: ADR 0128 (section 4, a view is built once as a value): a view read into a place its caller names
  (`decode_into`, `decode_with`, `read_into`, `read_into_with`) is read where that place stands, each field written
  there once and each body it holds read in place where the place holds it; a view read as a value (`decode`, `read`,
  `read_with`, the entry of a walk) is built as before. Section 5's fact, that safe Rust writes an arm's whole payload
  to make an enum hold it, now shapes the view too: where the place holds another arm, the body is read as a value and
  moved in once, never a default.
- Amended by: ADR 0225, D4 (2026-12-13): a view its set reads alike with others by one body is read into its place
  as a value stored whole, as a view read by its table is, so the body is printed once for the set.
- Amended 2026-12-13 (section "Amendment of 2026-12-13" below): a view that holds a body it reads where it stands
  is read by one body, its read into place, and its value read is that read into its default; a view that holds none
  is read by its value read, which its read into place stores whole. An arm the place does not hold, and a gated body
  it holds absent, is made holding the body's default and read into, so each body a view holds is read by one call.
  D2's value read on an arm change, D3 for a view, D4's "a site of a body is still one site" and the refusal of
  "Install a default arm and read into it" are withdrawn.
- Amended 2026-12-18 (section "Amendment of 2026-12-18" below): a body whose view is read by its value read is read
  where its place stands by that read, an arm made of it once and a gated body made present holding it, with no default
  of it made first. A body read in place keeps the default on an arm change, which safe Rust cannot drop without
  reading the body as a value; the alternative that would is recorded, and was built, measured by the
  consumer beside the decision, and not taken.
- Amended 2026-12-22 (section "Amendment of 2026-12-22" below): a view that keeps an entry of a chain in a field of
  its own is read by its read into place, and the walk keeps each entry in its field where the place stands, through
  a borrow of it, with no array of slots copied into the fields after the walk.
- Amended 2026-12-26 (section "Amendment of 2026-12-26" below): the scan of a chain reads each entry into one place
  of its own and lends it from there; the header's "the entry of a walk" is now the entry a walk of a list yields, and
  no longer the one a scan reads. ADR 0171's `ListWalkWith` reads into a place where it answered a value.
- Amended 2026-12-27 (section "Amendment of 2026-12-27" below): a body whose view its set reads by the one body of its
  shape, and that keeps no entry of a chain, is made where it stands of that read, with no default of it made first.
- Related: ADR 0049 (a decoded codec is a view over its wire bytes), ADR 0081 (a codec is planned once and each
  backend prints the plan), ADR 0130 (a view's chain hook), ADR 0137 (a body read is placed by its sites), ADR 0140
  (hotness is a property of a site; forms held in place), ADR 0195 (a view no read of which reaches a chain is read by
  one body).
- Requested by: a downstream bare-metal consumer, 2026-12-12.

## Context

The consumer reads each pushed message of its receive path with the push view's `decode_with`, into a view it keeps
from frame to frame. In its image, generated at SCE 3924b0aa64, the disassembly shows two copies a message:

- the put's view (about 200 bytes), which the put's `read_with` returns through a return slot, copied into the
  temporary of the arm that holds it (0xc8 bytes);
- the push's view, which its `read_with` builds, copied into the caller's `*_out` (0xce bytes).

That is 406 bytes moved a message, about 40 to 45 of the roughly 3,877 instructions a message costs. The delete arm,
and every other view that dispatches an arm to a large body view (the body of a request, of a response), pays the
same.

### Where the copies are printed

- The view's dispatch (`tools/codegen/templates/_macros/forge_rust_codec_decode_body.jinja2`, `view_decode`):
  `let body = match tag { X => ViewVariant::Arm(BodyView::read_with(cursor, .., _hook)), .. }` and then
  `Self { .., body }`. The body view is the value of a call, and the arm a second value made of it.
- The view's reads into a place (`tools/codegen/templates/forge/rust/codec.rs.jinja2`): `decode_with` was
  `cursor.read_frame(|cursor| *_out = Self::read_with(cursor, hook))`, and `decode_into` and `read_into` the same over
  `read`. The view is the value of a call, and the caller's place is assigned it.
- An embedded body is printed the same way (`embed_streaming_decode_stmt` of `EmbedDecodeInto::View`, its statement
  read into a local by `rust_view_locals`): `let x = BodyView::read_with(..)`, then `Self { x, .. }`.

ADR 0128 built a view once as a value because a view is a value of a few words (ADR 0049), so moving it moves a few
words. That holds of a view's lists, which a view holds as their bytes and a count. It does not hold of its bodies: a
view holds the view of each arm and of each embedded body whole, so the push's view is as large as the put's view it
holds, and a move of it moves the put.

### Why safe Rust leaves the copies

Safe Rust promises nowhere that a value a function returns is built where its caller puts it. The compiler hands a
large return value a slot its caller provides, and for `let x = f()` that slot is `x`. In `Arm(f())` the call's value
goes to a temporary, which the aggregate then moves into the arm. In `*out = f()` it goes to a temporary that is then
assigned through `out`: the place behind a `&mut` the caller holds keeps its old value until the call has returned,
which a call that wrote there directly would not. Removing either copy is the optimiser's (LLVM's call-slot
optimisation), which must prove that the callee neither reads nor writes the destination through another pointer and
that an early write is not observed; through a pointer a closure captured (`read_frame`'s), into a callee handed other
pointers (the reader, the hook), it does not prove it, and the consumer's image shows it did not. Where the call is
inlined, scalar replacement of aggregates usually removes the temporaries; where it is out of line, as ADR 0137 places a
body two sites read, nothing does.

C++17 guarantees the elision Rust lacks, for initialisation: a prvalue initialises its final object directly
(`T x = f();`, `return T{..};`, a member initialised by a call). It guarantees nothing for assignment (`*out = f();`
move-assigns from a materialised temporary), nor for making a `std::variant` hold an alternative given as a value. A
C++ decoder that reads into an object its caller keeps is therefore handed the object (an out-parameter, as a message
parser that merges into a message is) and constructs an alternative where it lives (`emplace`). Safe Rust has no
placement construction: the placement proposal was withdrawn, and `MaybeUninit` with raw writes is unsafe. In safe
Rust, the one way that guarantees a value is written once where it stands is that the callee is handed the place, a
`&mut T`, and writes it there.

## Decision

### D1. A view read into a place is handed the place

Every view has a read into the place its caller names: `read_into(cursor, _out, ..)`, and with a chain hook
`read_into_with(cursor, _out, .., hook)`, beside `read` and `read_with`. As with those two (ADR 0195), one is the body
and the other a call of it: `read_into` where no read of the view reaches a chain, `read_into_with` where one does. The
body is printed from the text the value read is printed from (one plan, ADR 0081; the macro's `view_in_place`): each
field is read into a local by the same statement, and stored into `_out` where the value read builds a struct literal
of the locals; a group is built from its elements on a frame the reader did not refuse, as the value read builds it. A
view that is its codec (ADR 0049's alias) is read into its place by the codec's own `read_into`, and its
`read_into_with` is a call of it.

`decode_into` is `cursor.read_frame(|cursor| Self::read_into(cursor, _out, ..))`, and `decode_with` is
`cursor.read_frame(|cursor| Self::read_into_with(cursor, _out, .., hook))`. Their names and signatures do not change,
so a consumer's call sites do not. `decode`, `read` and `read_with` answer a value, as before.

### D2. Each body the view holds is read where it stands

An arm of the view's variant is read where `_out.body` stands:

- where `_out.body` holds that arm, its body is read in place:
  `if let Arm(_b) = &mut _out.body { BodyView::read_into_with(cursor, _b, .., _hook); }`; the default arm sets its tag
  and reads its body the same way;
- where it holds another, the body is read as a value and the arm made of it once:
  `_out.body = Arm(BodyView::read_with(cursor, .., _hook))`.

An embedded body is read where its field stands: an ungated one in place,
`BodyView::read_into_with(cursor, &mut _out.x, .., _hook)`, within its length where a length bounds it; a gated one in
place where its `Maybe` holds a body, and read as a value and made present once (`set`) where it holds none; absent,
the field is made absent, as before. The elements of a group are read into the locals its construction takes, as
before.

A destination read into frame after frame, which `decode_into` and `decode_with` exist for, holds the arm the last
frame chose. Where the frames choose the same arm, as a stream of puts does, every byte of the view is written once,
where it stands. A frame that changes the arm moves one value in, where the value read moved two.

### D3. No default is written first

ADR 0128 holds: no arm of a view is made holding a default body, and no field is written with a default and then with
what the frame says. Its section 5 says why its eager form writes an arm's default where the destination holds
another arm: safe Rust cannot make an enum hold an arm without writing the payload. The view writes the payload it read
instead, so where the place holds another arm the one write is the body read as a value, never a default. A refused
frame leaves `_out` holding what the reads made of it, which `decode_into` has always said is not to be read; the read
into place returns before it stores a group on a refused frame, where the value read returns the view's default.

### D4. The read into place is an entry point

It is placed as the view's value read is, by the count of the view's sites (ADR 0137), and it reads what it holds by
entry points (ADR 0140): a body in place by `read_into_with`, a body read as a value by `read_with`. It has no form
held in place, since no hot site reads into a place: a hot body's form held in place (`read_with_inline`) builds its
arms as values within one inlined body, as before. A site of a body is still one site: the read into place calls the
body's read into place, and its value read only where the arm changes; a build links the reads it calls, so the count
of sites still says how many callers a body's read has where it is linked. A view read by its table (ADR 0180, D4) is
built by the table's walker as a value, and its `read_into_with` stores that value whole; a table is the form of a
codec off the hot path.

### D5. How the result is held

- On the generated text, by `sce-build`'s tests: a view's `decode_with` is the one read of its frame into its place
  and its `decode_into` stores no view read elsewhere; a view's read into place tests its arm and its default arm where
  `_out.body` stands, reads each body in place there, makes an arm of a body read as a value only on the other branch,
  and writes no default, builds no `let body = match` and stores no view whole; an ungated embedded body is read in
  place, a gated one in place or made present once, and a bounded one in place within its length
  (`a_frame_is_read_through_one_reader_and_answers_once`); the read into place is placed as the view's read is and
  calls no form held in place (`a_body_read_is_out_of_line_where_its_set_reads_it_twice`).
- On the consumer's image, generated again at the landing: the push's `decode_with` path copies no 0xc8 or 0xce bytes
  for a put read into a destination that held the put arm, and a pushed message costs about the 40 to 45 instructions
  the two copies cost fewer. The consumer measures it on the same image and window as before, and names the figures
  here.

## Consequences

- Every view's `decode_into`, `decode_with` and `read_into` change text, every view gains `read_into_with`, and so does
  every codec that is its own view. No public type changes, and no function that existed changes its signature.
- Every Rust golden under `tests/forge/expected/views/`, and every committed tree of generated Rust codecs with views,
  is generated again.
- A view's body is printed once more, as its read into place. A build links what it calls: a consumer that reads by
  `decode_with` alone links the read into place of each view on its path, and the value read of a body only where an
  arm may change.
- A body named hot by a build is reached by its own `decode` through its entry points (ADR 0140, section 2), so the
  read into place of a root reads its children by their entry points; this record does not change where code is
  placed.

## Alternatives considered

- **Hold the arm's read and `decode_with` in place** (extend ADR 0140's forms held in place to them). After inlining,
  scalar replacement usually builds each field where it lands. Refused as the mechanism: nothing guarantees it, since
  the optimiser leaves an aggregate that escapes, one whose arms lay different types over the same bytes or one past
  its limits; it holds only on a path a build names hot, every cold read keeping both copies; it copies each body into
  each hot site, the size ADR 0140's amendments measured; and a root's `decode` reaches its entry points by ADR 0140's
  own rule. It places code, where the copies are a question of where a value is placed. It composes with this record:
  the place is named by D1 wherever the code is.
- **Install a default arm and read into it** (the eager form's rule, ADR 0128, section 5). It writes a default and
  then overwrites it, which ADR 0128 refuses for a view. Refused.
- **Build the arm's payload in its place through `MaybeUninit`**, in the generated read or in a runtime primitive that
  emplaces an arm. A generated read holds no unsafe code (ADR 0128, section 6), and a primitive would put every
  generated read of a body on uninitialised memory to save the one move an arm change makes. Refused.
- **Hold the arms' bodies outside the enum** (a field for each arm, or a reference). The public type changes, and the
  view grows by every arm. Refused.
- **A new entry point beside `decode_with`.** The consumer would change its call sites, and `decode_with` already names
  the place. Refused.
- **Count the read into place as sites of its own** (ADR 0137). Each site of a body is read by one call of its read
  into place and, where the arm changes, one of its value read, and a build links what it calls. Refused: the count
  of sites is kept.

## Order of the changes

1. This record, with the amendment line of ADR 0128.
2. `sce-build`: the view's read into place in the template and the decode macro, the embedded body's statement in the
   generator, and their tests.
3. The main session generates the view goldens and the committed trees again, and runs the tests of `sce-build`, the
   clippy gate of the view goldens and the round trips.
4. The consumer generates its set again and measures its receive path.

## Acceptance

Accepted on all of these: the tests of D5 pass; the view goldens and the committed trees, generated again, pass
`cargo clippy -D warnings` with `alloc` on; their round trips pass; the consumer measures the two copies gone from the
push's path.

## Amendment of 2026-12-13: a view is read by one body, each body it holds by one call

### Context

The consumer moved its pin from `ed24b34eeb8` to `7ea81952366`, which holds this record (`fd0e2e9e648`), and
measured its generated codecs grow: its no_std image by 2,520 bytes, two other builds by 816 and 1,232. The symbols that
grew are the views' reads into place, each new beside the view's value read, which stayed: `MsgPutView::read_into_with`
by 1,646 bytes, `ReplyView`'s by 717, `MsgDelView`'s by 543, `QueryView`'s by 451, `WireexprView::read_into` by 179,
`DeclFinalView`'s by 144, and the consumer's `read_declare` by 299 and `WireexprLocalIn::read_into` by 292, which a
read into place now reaches out of line.

The cause is two of this record's own sentences. The Consequences say "a view's body is printed once more", and D4 says
"a site of a body is still one site". Neither holds where the build links both reads. The read into place calls a
body's read into place where the arm is held, and its value read where the arm changes, a gated body is absent, or the
body is an entry of a list, so every body on the path is linked twice: each view on the consumer's path, reached by
`decode_with` alone, kept its value read for the arm change and gained its read into place. ADR 0219's rule is that a
read is printed where it costs least in the whole image, not on the path one call takes; a second body of every view
is the cost that rule counts, and this record did not count it. ADR 0225, D4 (2026-12-13) removes it only for views a
set reads alike, and views read by their table store whole already; the views that grew (an admission set, variants,
unique views with embedded bodies) are neither.

### Decision

- **A view that holds a body it reads where it stands is read by one body, its read into place.** Such a view has a
  variant, or an embedded body that is a view read in place. Its read into place (`read_into_with` where a read of it
  reaches a chain, `read_into` where none does, ADR 0195) is the body, placed by its sites as before (ADR 0137). Its
  value read (`read_with`, `read`) is that read into the view's default:
  `let mut _out = Self::default(); Self::read_into_with(cursor, &mut _out, .., _hook); _out`.
- **A view that holds none is read by its value read**, and its read into place stores that value whole,
  `#[inline(always)]`, as a view read by its table or by the shared body of its set already does. A view of scalars
  and lists writes the same bytes either way.
- **Each body the view holds is read by one call.** Where `_out.body` holds the arm the tag names, its body is read in
  place, as D2 says. Where it holds another, the arm is made holding the body's default and the body is read into it:
  `if !matches!(_out.body, V::Arm(_)) { _out.body = V::Arm(BodyView::default()); }`, then the read in place. The
  default arm sets its tag where the place holds it, and is made holding the tag and the body's default where it does
  not. A gated embedded body absent from the place is made present holding the body's default and read into it, by
  `get_or_insert_with(BodyView::default)` on its `Maybe`.

The read into place is the textbook form for a decoder into a reused destination: one body, the value read a call of
it over a fresh value, as the eager form already prints (ADR 0128, section 5). The withdrawn refusal of "Install a
default arm and read into it" weighed one write of a default on an arm change against nothing; its cost is now weighed
against a second body of every view in the image, and a default of a view is a few words of zeroes.

### Consequences

- A view's body is printed once. A build that reads a view only by `decode` links its read into place where it linked
  its value read; one that reads by `decode_with` links the same, and links no value read of a body it holds.
- A value read of a view that holds a body writes its default first, and an arm change writes the body's default
  before it reads the body in place, where D2 moved a body read as a value. A frame that keeps the arm, as a stream of
  puts does, writes every byte of the view once, where it stands, as before.
- The bytes each read accepts, its refusals and their texts are unchanged. On a refused frame a value read returns what
  its read into place made of the default, where it returned the default; the verdict discards it as before, and
  `decode_into` has always said a refused destination is not to be read.
- Every view golden and every committed tree of generated Rust codecs with views is generated again.

### How the result is held

- `a_frame_is_read_through_one_reader_and_answers_once`: a view that holds a body is read by one body, its read into
  place, and its value read is that read into its default, while a view that holds none is read by its value read,
  stored whole (`a_view_is_read_by_one_body`); an arm is read by one call of its read into place, made holding its
  default only where the place holds another (`a_views_arm_is_read_where_its_place_holds_it`); a gated embedded body
  is read into the place made present (`a_views_embedded_body_is_read_where_its_place_holds_it`).
- `a_body_read_is_out_of_line_where_its_set_reads_it_twice`: a view is read by one body, placed by its sites.
- `a_view_shows_each_chain_entry_to_its_hook`: the one body hands its hook to every body it reads.
- The consumer generates its set again and measures the growth gone.

## Amendment of 2026-12-18: a body its view reads by its value read is made where it stands by that read

### Context

The consumer asked (its request SR31) that a read into place make an arm with no default of its body: where
`read_into_with` reads an arm into a destination that holds another, it stores `V::Arm(BodyView::default())` and then
reads the body into it. In its declare read the store costs 86 bytes for each of four arms and 44 for each of three,
about 700 bytes in the read of one declare view. zenoh-pico calls one function per arm and builds no default
(`src/protocol/codec/declarations.c`, lines 323 to 360). Since a read that succeeds writes every field of the arm, and
a destination a frame was refused into is not to be read, it asked that only the discriminant be set and the fields
written where they stand.

### What safe Rust allows

- A place of an enum type holds a whole value of one of its arms wherever safe code can observe it. Safe Rust makes a
  place hold another arm by writing a whole value of that arm; it has no write of the discriminant alone, and
  `core::mem::discriminant` only reads one. C has no such rule for the member of a union, which is how zenoh-pico
  writes the fields of an arm the union did not hold.
- The read into place of a body read in place takes `&mut BodyView`, a reference to a valid value, and reads what the
  place holds before it writes it: a body that holds a variant tests the arm its own place holds (`matches!`), and one
  that holds a gated body whether that body is present (`get_or_insert_with`). A payload left unwritten would be read
  there, which is undefined behaviour in unsafe code as well, not only unsound to state in safe code.
- A refused frame does not write every field: a group is stored only on a frame the reader did not refuse, and an
  undeclared tag is recorded with no arm written. The destination is read again by the next frame and dropped, so it
  must hold a valid value after a refusal too.
- A generated read holds no unsafe code (ADR 0128, section 6), and this record refused a primitive that emplaces an
  arm through `MaybeUninit`.

So an arm whose body is read in place is made holding a whole value of its body before the body is read into it, and
the default is the value at hand. A decoder that reads into a reused destination does the same where the language
holds its values valid: protobuf's C++ `mutable_<field>()` of a oneof constructs a default message before the merge
reads into it, prost merges an arm into `Default::default()` and moves it in, and serde's `deserialize_in_place`
reads a struct in place and an enum as a value.

### Decision

- **A body whose view is read by its value read is read where its place stands by that read, and no default of it is
  made.** Such a view is one of its own that holds no variant and no embedded body (the amendment of 2026-12-13), or
  a codec that is its own view and is read as a value: laid out by position, or of no field. Its read into place is
  that value read stored whole, so the read into place of the view that holds it stores the value read there itself:
  an arm `_out.body = V::Arm(BodyView::read_with(cursor, .., _hook))`, whatever arm the place held, the default arm
  with its tag beside the body; a gated body `_out.x.set(BodyView::read_with(cursor, .., _hook))`. A frame that keeps
  the arm writes what it wrote before, the value read stored whole; a frame that changes it writes no default and
  tests no arm. The value read is the body's one body, so no second body is linked.
- **The rule is the body's own, read from its model** (`rust_view::read_by_value`): the parent's generation asks of
  the body what the body's generation reads its view by. A view its set reads by its value read only for a fact of
  the set (a table, docs/adr/0180, D4; a body shared with views read alike, docs/adr/0225, D4) is read as before, its
  arm made holding its default and its read into place, a store of its value read, called: sound, and no larger than
  it was. (Amended 2026-12-27 for a body shared with views read alike: section "Amendment of 2026-12-27" below.)
- **A body read in place keeps the default on an arm change**, as the amendment of 2026-12-13 decided, for the reasons
  above. The declare bodies the consumer measured are such bodies: each embeds a wire expression, which makes its view
  read in place.

### The alternative, recorded and not taken

A view is read in place where it holds a variant or an embedded body (the amendment of 2026-12-13). Reading a view
that holds no variant, its own or in a body it embeds, by its value read instead would make the declare bodies such
views, and every other body that embeds a body and holds no variant, and their arms would be made by the rule above
with no default. It would move each such body once into its arm on every read, the move D2 and D5 removed for an arm
a destination keeps frame after frame (the consumer's put, about 200 bytes, read message after message). Whether the optimiser builds the value read in the
arm's place (LLVM's call-slot optimisation, which a `&mut` parameter and a build that does not unwind may allow) is not
promised. It trades the time a held arm is read in for the size of an arm change, which only the consumer's image can
weigh; it is a change of one predicate and its tests, and was left to the consumer's measurement.

It is settled since. The alternative was built on a branch of its own, and on 2026-12-18 the consumer generated its set
by both forms, on one base, and measured its image with each. It took the decision above and moved its pin to it; the
alternative did not land. This record holds no figure of that comparison, since none was handed to it.

### Consequences

- Every view golden and every committed tree of generated Rust codecs with views whose variant has an arm, or whose
  view has a gated body, of a body read by its value read is generated again. A body read in place prints as before.
- The bytes each read accepts, its refusals and their texts are unchanged. A destination a frame was refused into is
  not to be read, as before, and the next frame read into it reads as a fresh read does.

### How the result is held

- `a_frame_is_read_through_one_reader_and_answers_once`: an arm whose body is read by its value read is made of that
  read once, with no default, no test of the arm and no read into place
  (`a_views_arm_whose_body_is_read_by_value_is_made_of_that_read_once`); a gated body read by its value read is made
  present holding it, and a gated body read in place is made present holding its default and read in place
  (`a_views_embedded_body_is_read_where_its_place_holds_it`).
- `sce-forge-runtime`'s `view_generated`: the committed view of a variant read into a destination that holds each of
  its arms reads each frame as a fresh read does, and a frame it refuses is refused alike, the cursor not moved, the
  destination read into again as a fresh one is
  (`a_view_read_into_a_place_that_holds_another_arm_reads_as_a_fresh_read`).
- The consumer generates its set again and measures the arms whose bodies are read by their value reads.

## Amendment of 2026-12-22: a view that keeps an entry of a chain is read in place, each entry kept in its field

### Context

The consumer measured a get (its `docs/size/steps/query-decode.md`, section 3; request R2) and found the Query's
read into place to be one line, `*_out = Self::read_with(cursor, _hook);`: the view built in a temporary, its three
kept-entry slots among it, and copied into the message. The read of the view's chain had kept each entry in a local
array of slots first and taken each into its field after the walk (`let [_kept_a, _kept_b] = _slots;`), so each slot
was written in that array, moved into the temporary, and copied into the message. The amendment of 2026-12-13 reads
by value a view that holds no variant and no embedded body, as "a value of a few words". A view that keeps an entry
of a chain in a field of its own (`keep`, docs/adr/0180, D6) is no longer one: each kept field holds an entry's view,
so the consumer's Query is three such views beside its own fields, and its Put two.

### Decision

- **A view that keeps an entry of one of its chains in a field of its own is read by its read into place**, as a view
  that holds a variant or an embedded body is, with the same rule for its value read: that read into its default
  (`view_read_in_place` of `forge/rust/codec.rs.jinja2`). The parent's generation asks the body the same question
  from its model (`CodecModel::keeps_chain_entries`, read by `rust_view::read_by_value`), so an arm or a gated body
  of such a view is read where its place stands.
- **The walk keeps each entry where the view holds it.** The runtime's keep holds its slots as borrows
  (`Kept::keeping(&mut [&mut Maybe<E>])`), not as an array of values: the read into place makes each kept field of
  `_out` none before the chain is read, an absent chain keeping none, and hands the keep a borrow of each field, in
  the order the admission states them; the value read makes each the local its value is built of. No array of slots is
  taken into the fields after the walk, so a kept entry is written once by the walk where it stays.
- A view its set reads by its value read for a fact of the set, a table (docs/adr/0180, D4) or a body shared with
  views read alike (docs/adr/0225, D4), keeps that rule and stores the value it builds whole, as before; its slots are
  the locals its value is built of.

### Consequences

- What each read accepts, its refusals and their order are unchanged, and so is each kept field's value: the last
  entry of its identity the chain holds, none where it holds none.
- A view that keeps an entry and holds no other body now prints its read into place as its one body and its value
  read as that read into its default; an arm of it the place does not hold is made holding the body's default first,
  as the amendment of 2026-12-13 decided for every body read in place. Every view that keeps an entry prints its
  slots as borrows. Every view golden of such a view, and every committed tree of generated Rust codecs with one, is
  generated again; no other view moves.
- `Kept::keeping` takes borrows of the slots. Only generated code calls it; a keep built by hand hands
  `slots.each_mut()` where it handed `slots`.

### How the result is held

- `sce-build`'s `a_chain_states_which_entries_it_admits`: the view that keeps two entries makes each of its fields
  none, hands the keep a borrow of each, takes no array of slots after the walk and stores no value read whole
  (`the_rust_view_keeps_an_entry_from_its_one_scan_of_the_chain`); `rust_view`'s
  `the_slots_of_kept_entries_borrow_the_place_each_entry_is_kept_in` holds the two forms of the slots.
- `sce-forge-conformance`'s chain tests (`forge_chain_kept`, `forge_chain_admission`,
  `forge_chain_admission_query`, `forge_chain_admission_sets`, `forge_chain_placed`): each generated view keeps
  the entries it kept before, by a read into place and by a value read.
- The consumer generates its set again and measures the Query's and the Put's reads into place.

## Amendment of 2026-12-26: a scan reads each entry into one place and lends it from there

### Context

The loop that scans a chain for a view (`walk_chain`, `walk_chain_with` and its straight read, docs/adr/0225, D7) looks
at one entry at a time: it judges the entry's identity, shows the entry to the hook, carries values from it to the next,
hands it to the keep's judge, and moves it to where the view holds it, where the view holds it at all. It read the entry
as a value, `let entry = W::read_with(..)`, which this ADR left as it was. The entry of a chain is a view with a variant
nearly always, so its value read is a read into a default and that place answered (amendment of 2026-12-13): the entry
stood in the place the read filled, was copied out of it into the loop's variable, and, since the keep took the entry to
judge it, was copied again into the place the keep looked at it in. Safe Rust promises neither copy away, and the
compiler that must hand the first place to a function out of line, and may not know that the function forgets it, keeps
them.

A downstream consumer's x86_64 listing shows both. The walk of a Query's extensions, whose entry is a view of 88 bytes,
moves each entry out of the place it was read into and back into the same stack slot, 27 instructions and 157 bytes of
code; the walk every other chain of its set shares moves each out once, 6 instructions and 39 bytes. Nothing between the
two moves writes the entry.

### Decision

- **The loop owns one place for the entry in hand, and the walk reads into it.** `ListWalkWith::read_into_with(reader,
  out, args, hook)` takes the place of `ListWalkWith::read_with(reader, args, hook) -> Entry`: there is one way to read
  an entry for a scan, and it answers no entry. A generated walk calls the entry view's own read into its place
  (`read_into_with`, D1), and the walk held in place at a hot site stores the value its form held in place builds
  (docs/adr/0140), in the body that holds the loop, where the compiler sees both.
- **All that looks at the entry is lent it from there**: the carrier's place, the admission, the hook, `advance` and the
  keep's judge. The keep is asked in two steps: `counted`, which is lent the entry, judges it and notes its kind, and
  `held`, the last thing done with it, which takes it and moves it once, to its slot or to where the view holds the
  chain's first entry. A place made anew for each entry, as the loop's variable is, is what lets it be moved out with no
  copy of it left behind.
- **An entry a scan reads has a default**, which a place holds before it is read into: `ListWalkWith` says so of the
  walk's entry (`ListWalk<K, Entry<'f>: Default>`), so no signature that names a walk repeats it. Every view has one
  (D1). For an entry read where it stands it is the default its value read wrote before, as often. For one read by its
  value read, and in a loop held in place, it is new, and the value stored whole over it is what the compiler drops it
  for: nothing looks at the place between the two.
- The walk of a list a consumer makes after the frame is read (`ListWalk::read`, `ListIter`) yields its entries as
  values, as before: its caller owns the entry, and there is no place to name.

Refused:

- **A provided `read_into_with` beside `read_with`**: two ways to read one entry, and a walk written by hand would
  answer by the copying one with nothing to say so.
- **The place held across entries**, its default written once for the walk: an entry the view keeps would be copied into
  its slot by `Clone`, which a variant's view derives as one copy for each arm, or be taken with a second default
  written in its place.

### Consequences

- What each scan accepts, counts, keeps, shows and refuses is unchanged, and so is the order of its steps.
- Every generated walk's text changes in its hooked read, so every view golden with a walk and every committed tree of
  generated Rust views is generated again. A walk written by hand implements `read_into_with`
  (docs/SCE_CODEC_CONSUMER_MIGRATION.md).
- Expected of that consumer's images, from its listing, with each walk's loop held once (docs/adr/0225, thirteenth
  amendment): about 200 bytes fewer in each, 157 of the Query's walk and 39 of the shared one, and 27 and 6 instructions
  fewer for each entry. Estimated; the consumer measures it.

### How the result is held

- `sce-forge-runtime`'s `chain::tests::a_scan_lends_each_entry_from_the_one_place_it_was_read_into`: the hook and the
  keep's judge are lent each entry at the address its walk read it into, by a rule as a type, by a rule as data judged
  by a set, and by the document's own rules.
- `sce-build`'s `a_walk_reads_its_entries_with_the_total_read` and
  `a_list_names_its_entrys_one_walk_which_reads_by_the_entry_point_at_every_site`: a generated walk with a hook reads
  into the place it is handed and answers no entry, by the entry view's read into its place or, held in place, by the
  value its form builds.
- That the compiler keeps no copy is no test's to say: the size budget of the codec frame probe
  (`scripts/codec_frame_probe.sh`) moves with one.

## Amendment of 2026-12-27: an arm its shape's one body reads is made of that read, with no default made first

### Context

The amendment of 2026-12-18 left a view its set reads by value for a fact of the set as it was: the place that holds it
makes its default first and calls its read into place, "sound, and no larger than it was". Its read into place stores a
value read whole over that default, so the default is looked at by nothing. Since docs/adr/0225, D4, amendments of
2026-12-20 and 2026-12-26, the arms of a dispatcher that are one shape are such views, whatever the build makes of them
and whatever identities each knows; of the nine arms of a declaration, seven are, and four of those keep no entry.

A downstream consumer's image with no heap grew by 1,056 bytes from one base to another, and one of three causes was
this one. On an image of the same form (docs/adr/0225, D4, amendment of 2026-12-27) three arms' defaults and the tests
of the arm before them were 154 to 167 bytes of the dispatcher's read.

### Decision

- **A body its shape's one body reads is made where it stands of that read**, as the amendment of 2026-12-18 decided for
  a body of a value read by its model: an arm `_out.body = V::Arm(BodyView::read_with(cursor, .., _hook))`, the default
  arm with its tag beside the body, a gated body `_out.x.set(BodyView::read_with(cursor, .., _hook))`. The one body
  answers every field of the view, so no field is left to a default.
- **One that keeps an entry of a chain is read where its place stands**, as before: the walk keeps the entry in the
  view's own field (amendment of 2026-12-22), and a value read would move it once more.
- **It is a fact of the build, so the build is asked** (`rust_read_by_value` of `generator.rs`): whether the set prints
  another view of the shape alike. `CodecModel::view_is_read_by_value` stays the answer of the model alone, and a body
  the walk of a chain keeps is stored by that answer, as before: no document of the tree keeps a body whose codec is one
  of a shape.
- **A codec that is its own view is asked of its model alone** (corrected 2026-12-28). It holds no list, no body and no
  variant, so it prints no read of a view and no one body reads it with the others of its shape (docs/adr/0225, D4); its
  set may count such a shape all the same. The build was first asked whether the shape is counted, and answered for such
  a codec too: a dispatcher over two of them made each arm of a value read, which for such a codec is its default, its
  read into it and a move, held in place twice. On a downstream consumer's image the read of a key, two arms of one
  such shape, grew by 275 bytes. It is read where its place stands again, as before this amendment.
- **Two such arms are not read once under both their tags** (measured 2026-12-28). A downstream consumer asked that the
  fields of a shape be read once and the arm stored with them. Joined so, the dispatcher holds the one read by value
  and a move of its fields into each arm: on the image of docs/adr/0225, D4, 195 bytes where it held 74 before this
  amendment, and the images that read a declaration grew by 86 bytes each. The reads of two such codecs differ by the
  names of their types alone, and the linked image holds one function for both, so there was no second read to spare.
- A codec read by its own body, alone in its shape, in its set or by a document generated alone, prints as before.

### Consequences

- What each read accepts, its refusals and their order are unchanged. A destination that holds the arm already has its
  body stored whole, as its read into place stored it.
- Every committed tree and every golden of generated Rust views whose dispatcher, or whose view with a gated body, holds
  a body of a shape is generated again.

### How the result is held

- `sce-build/tests/a_set_reads_the_arms_of_one_shape_by_one_body.rs`: an arm and a gated body of a shape are made of
  the one read, one of a shape of its own by its read into place, and each of them by its read into place where every
  document is generated alone, and one that is its own view by its read into place in both
  (`a_place_that_holds_a_body_of_a_shape_is_made_of_its_one_read`); an arm that keeps an
  entry is read where it stands in every build (`the_arms_of_one_shape_share_one_body_in_every_build`).
- `sce-build/tests/arms_that_know_other_identities_are_read_by_one_body.rs`: of four arms of one shape the three that
  keep a body are read where they stand and the fourth is made of the read; every arm's frames are read as before.
