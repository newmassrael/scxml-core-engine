# ADR 0128 — A frame's reads are total and its verdict is read once

- Status: Accepted (2026-11-25), under the owner's standing rule: the most long-term correct, textbook structure, cost
  ignored.
- Amends: ADR 0049 (a decoded Rust codec is a view over its wire bytes): a view is built once as a value, and a walk
  reads its entries with the scan's total read. ADR 0077 §7 (a value past a capacity): the capacity is noted in the
  frame's reader, not in a local of each decode.
- Related: ADR 0081 (a codec is planned once and each backend prints the plan), ADR 0099 (every runtime answers the
  same kinds of refusal), ADR 0065 §6 (what a decode refuses).
- Amended by: ADR 0137 (2026-11-26): `SceCursor::read_frame` answers the value the read returns, its verdict is one
  function of the runtime, a view's `decode` is the read of its frame (sections 2 and 4), and a refusal is recorded
  by one out-of-line call (section 1).
- Amended by: ADR 0227 (2026-12-12): a view read into a place its caller names (`decode_into`, `decode_with`,
  `read_into`, `read_into_with`) writes each field there once and reads each body it holds where it stands, in place
  where the place holds it and as a value moved in once where it holds another arm or none, never a default
  (sections 4 and 5).
- Amended by: ADR 0227, amendment of 2026-12-13: a view that holds a body it reads where it stands is read by one
  body, its read into place, and its value read is that read into its default; an arm the place does not hold is made
  holding its body's default and read into (section 4).
- Amended 2026-12-26 (section "Amendment, 2026-12-26"): a list a read makes is held in no `Result`; its construction
  answers an `Option` whose refusal the reader records (sections 1 and 3).
- Requested by: a downstream bare-metal consumer, 2026-11-25.

## Context

A Rust codec's decode read each field through a call that answers `Result`: `cursor.peek_array::<N>()?`,
`cursor.read_vle_u16()?`, `Body::decode_into(cursor, ..)?`, `.ok_or(CodecError::..)?`. Each `?` is a test and an
early return, and every nested decode returned its own `Result` to its parent, which tested it again. The consumer
profiled its image: the decode of one extension entry of a view (`CodecZenohExtEntryView::decode_into`) is 117
instructions a record, most of them the tests and the returns, and a walk of a `ListView`
(`backends/rust/forge-runtime/src/view.rs`, `ListIter::next`) decodes each entry again through the same fallible
decode, so a walk the scan already verified pays every test again. ADR 0049 chose to hold a list as its bytes and read
it again on each walk, which keeps a view's size independent of its lists; that choice stays.

The disassembly showed two writes more than the frame asks for. A variant arm of a decode was installed holding its
body's default (`_out.body = Variant(X::default())`) and then read into in place, so every byte of the body was written
twice; and an optional list was made present with `_out.extensions.insert(Default::default())`, which copies a constant
of the whole list (287 bytes in the consumer's lent `Push` and `Declare` decodes) for each record, over a list the
destination may already hold.

## Decision

### 1. A frame is read through one reader, every read total, the first refusal sticky

The forge runtime gains `SceReader<'a>` (`backends/rust/forge-runtime/src/reader.rs`, re-exported from `codec`): the
bytes a frame is read from, how far it has read, the first refusal recorded and whether a value was past a capacity.
Every read is total: `take_array::<N>()` returns `N` bytes, `take_slice(n)` `n`, `peek_u8()` a byte, `read_vle_u16()`
a number; where the frame cannot give them it returns the zero of the type (`N` zero bytes for an array, so an index
of a constant below `N` still has no bounds check) and records the refusal. The first refusal recorded is the frame's;
recording one ends the input, so every later read is a no-op that returns zero and consumes nothing.

This is the textbook sticky error of a decoder's state, as upb's parse state and Go's `bufio.Scanner` keep it. A
decode is one straight line of reads with no test after each, and it answers exactly what a decode that returns at its
first refusal answers: `Ok` for the same frames, the same first error for every other, and the same bytes consumed on
success.

A step that can refuse and is not a read (`Bounded::new`, an enum's `from_underlying`, a UTF-8 check, a narrowing of
a length) is settled into the reader (`settle`, `settle_with`): its value, or its type's zero with the refusal
recorded. One that makes a list, or refines one, is required of the reader (`require`, amendment of 2026-12-26). A
refusal a decode states itself (a count past its bound, a chain cut short, an arm the build leaves out) is recorded
(`fail`); the failure table's statement for Rust is that call (`CodecFailure::raise_stmt`).

### 2. The verdict is read once

A codec's `decode_into(cursor, out, ..)` is `cursor.read_frame(|cursor| Self::read_into(cursor, out, ..))`:
`SceCursor::read_frame` makes a reader where the cursor stands, runs the read, and answers the reader's verdict, with
the value the read returns (ADR 0137: a view's `decode` is `cursor.read_frame(|cursor| Self::read(cursor))`, and the
verdict is one function, `end_frame`, for every codec). The
body is `read_into` (`read` for a codec built as a value), which returns nothing. A codec that embeds or dispatches
to another reads it through its own reader (`Body::read_into(cursor, ..)`), so a frame has one verdict however deep it
nests, and no parent tests a child's answer.

The cursor moves past a frame read whole: on `Ok`, and on `CapacityExceeded`, whose frame is well formed and read to
its end. On any other refusal it does not move, which is the contract `decode` always stated (a caller that receives
`NeedMoreBytes` reads again from the same place once more bytes have arrived) and which a decode that returned
mid-frame did not keep.

### 3. Loops test the failure at their head; a capacity is noted, not refused

A loop whose count the frame says (a repeat's count, a chain's depth, a scan) leaves where the reader has failed
(`if cursor.failed() { break; }`), and one to the end of the frame reads `remaining()`, which is zero once the frame has
failed. A count read before a refusal therefore makes no long loop of reads that read nothing: the cost of a refused
frame is bounded by the code, not by what the frame says.

A value past what a storage profile holds is not a refusal of the frame (ADR 0077 §7). The reader notes it
(`note_capacity`, `hold`, `hold_with`) and the reads go on; its verdict is `CapacityExceeded` only where nothing was
refused. A list's fill answers its capacity to the list it fills (`Bounded::refill`, `decode_chain_in`), as before, and
the reader holds that answer. A group whose construction relies on what the gates the reads found (`Chain::new(..)`,
`Aligned::new(..)`) is built only on a frame read with no refusal and no capacity (`cursor.clean()`), as it was built
only with no capacity before: a total read gives such a construction no input its type does not describe. The
construction still answers whether it holds, and the reader records where it does not (`require`), and a branch the
gates leave no frame to take (an arm that does not hold what they read, a chain read again that lacks the kinds it was
read with) records `PresentIfMismatch` (`fail`), so no panic path is added and no `?` either.

### 4. A view is built once as a value, and its walk reads with the same total read

A view is a value of a few words (ADR 0049). Its `read` reads each field into a local and builds the view once, as a
struct literal of what its reads returned; a variant arm is `Arm(BodyView::read(cursor, ..))`, so no arm is made
holding a default body before its body is read and no byte of a view is written twice.

`ListWalk::read` replaces `ListWalk::decode`: an entry is read with the entry view's total read, which the generated
walk inlines (`#[inline(always)]`). The scan verified the entries, so a walk tests no refusal field by field; it tests
the reader once an entry, and ends where it failed (a span a caller built by hand need not be one a scan read), never
yielding the entry a refused read made and never panicking.

### 5. The eager form writes no whole default over what its destination holds

The eager form builds its lists in place (ADR 0049: a `heapless::Vec` moved copies its whole capacity), so it keeps
reading a body where it lives. It installs an arm holding its body's default only where the destination holds another
arm (`if !matches!(_out.body, Arm(_))`), and makes an optional list or body present only where it holds none
(`get_or_insert_with`); the fill then clears the list, and the read writes every field of the body. A destination a
caller reads frame after frame into, which `decode_into` exists for, is never overwritten by a default. Safe Rust
cannot make an enum hold an arm, or an `Option` hold a value, without writing the payload, and a read that built the
body as a value and moved it in would copy its lists' whole capacity; so the one write left is the payload of an arm
or an optional the destination did not hold, and a caller that reads into a fresh destination each time can take the
view, which writes nothing twice.

### 6. Scope

The Rust printer's decode of a layout codec, eager and view alike (ADR 0081 prints one plan), and the forge runtime's
reader, list walk and cursor. The cursor's fallible readers stay for hand-written readers of a stream, and `decode`,
`decode_into` and their signatures do not change. The CBOR and content-line codecs read self-describing items through
readers of their own and keep them. Other backends are unchanged. No unsafe code is added, and no panic path.

## Consequences

- A decode body has no `?` and no `return Err`; a nested body returns nothing. The per-field branch and early return,
  and the test of each nested answer, are gone.
- `decode_into` leaves the cursor where it was on a refusal other than `CapacityExceeded`.
- `codec::note_held` is removed: a storing decode holds a value through `SceReader::hold`.
- Every Rust golden under `tests/forge/expected/` and `tests/forge/expected/views/`, and every committed tree of
  generated Rust codecs, is generated again.

## Alternatives considered

- **Verify the frame, then read it unchecked** (the FlatBuffers verifier). A layout of fixed offsets can be verified
  once and read by index. A frame of ZInts, length-prefixed fields and chains has no extents until it is parsed: the
  verifier is a second full parse, and the reads after it still need bounds to stay free of panics. Refused.
- **Cache the entries a scan read.** A view would then grow with its lists, which ADR 0049 refused: its size depends
  on neither the bound nor the entry. Refused.
- **Keep the sticky state in `SceCursor`.** The cursor is the caller's place in its input, and resumable: a refused
  frame must leave it where it was. A per-frame reader whose state is dropped with the frame keeps the two apart, and
  leaves the cursor's fallible readers for hand-written code. Refused.
- **Read every arm and optional body as a value and move it in.** It writes each byte of a view once, which the view
  does; on the eager form it moves bodies that hold lists inline, copying their whole capacity, which ADR 0049
  measured and removed. Refused for the eager form.

## Amendment, 2026-11-27: a length reaches the reader in its field's own type

A body bounded by a length was read by `within(len as usize, ..)`: on a target whose `usize` is 32 bits a 64-bit
length was cut to its low bits, and a negative one of a signed field wrapped, so the frame read a different body
than the wire named. `SceReader::within` takes the length in its field's own integer type through `WireLength`
(the byte count it names, or none for a negative one), and the reader refuses a length the target cannot hold as
`LengthOutOfRange`. Where `usize` is 64 bits wide and the field unsigned, the test folds away; the generated read
is `cursor.within(len, ..)` with no conversion.

## Amendment, 2026-12-26: a list is held in no `Result`

The same consumer read in its x86_64 listings that the reads of its views store one word of each chain in four pieces,
two of one byte, one of two and one of four. Read against the generated text, the word is each time the length of the
list's bytes, and what splits it is the `Result` the list was made through. A `Result<Bounded<ListView>, CodecError>`
is as large as the list: it is told apart by the address of the list's bytes, which is never null, and an error is
written as one byte over the word after the address, the length. A compiler that takes the value apart into its words
takes that one apart into the byte an error would be and the rest, and once it is apart it is stored, loaded and moved
so, wherever the read hands it: the word is `settle(Bounded::new(..).ok_or(..))`'s where the view holds the list, and
where a group refines it, the `Result`s of `Chain::from_scan` and of the arm split words of their own. 17 words of the
smallest of its three images are stored so, each at about 30 bytes where one store takes 4 to 8 (counted in the
listing).

- **`SceReader::require(value, refused)`** answers the `Option` it is handed, and records `refused` in the reader where
  it is none. An `Option` of a list writes nothing where the list is not, so no word of it is ever two. It is held in
  place.
- **Every construction of a list, or of what is refined of one, is required and never settled:** `Bounded::new`,
  `NonEmptyListView::scanned`, `Judging::lawful`, `Chain::from_scan`, `Chain::new`, `place_noted`, `place_first` and
  `Aligned::new`. A gated list is the `Option` its construction answers, which is what its field holds; one always
  there is that or its type's default. A group's arm is an `Option` of the arm, none where a construction in it
  refused, and the group is that or its default. A chain an arm may be without is absent in the arm where it was
  refused.
- **What stays settled, and why.** A byte string and a text are an address and a length too, and are settled: in the
  same listings each is handed on as the pair and no word of one is split. A number, an enum's value and a length are
  one word or less, whose `Result` holds the error beside it. The `Result` of a list filled in place holds no list.
- **What does not change.** A frame is accepted, refused, and refused for the same reason, as before: the first refusal
  recorded is the frame's, and a construction the gates make hold refuses no frame. What a refused read left in a
  group is not to be read, as before.

## Amendment, 2026-12-26: a text is checked by words

The same consumer counted 158 instructions in `core::str::from_utf8` for one text of a frame, a key of a few words, all
of it ASCII. `core` reads by words only from an aligned place, two at a time, and every other byte by itself, so a short
text is read byte by byte whatever it holds.

- **`codec::text_of(bytes)`** is the one place the runtime makes a `str` of a frame's bytes: the generated decode of a
  text settles it, and the CBOR reader and the interpreter over a codec's table (ADR 0180) call it. It goes past the
  ASCII the bytes start with, a word at a time from the first, whatever its alignment, and what is left after the last
  whole word by the byte. Where nothing is left the text is ASCII and is taken; else `core::str::from_utf8` judges the
  bytes from there on.
- **What does not change.** The verdict of every byte string is `core`'s, a refusal is `InvalidUtf8`, and no bytes are
  the empty text. A byte below 0x80 is one whole character, so a text is UTF-8 exactly where what follows its ASCII is.
- **The unsafe code.** One call of `from_utf8_unchecked`, after a check the same file holds. The words are read by safe
  code, from arrays the slice splits into. Its tests hold it to `core` at every length to forty bytes and at the eight
  alignments, with a byte past ASCII at every place and with characters of two, three and four bytes, whole and cut,
  over the edge of every word; the `forge-rust` gate runs them under Miri with the interpreter's.
- **The bytes of it, amended 2026-12-27.** As first written the check asked whether the whole text is ASCII, its last
  word read over the end of the one before it and a text of less than a word by its first and last four bytes, and
  handed a text past ASCII to `core` from its start. The compiler held those forms in 251 bytes beside `core`'s 436,
  and the consumer read them in the image it builds without a heap, where each byte is asked for. The two loops above
  stand in their place. Measured of one image of that shape on x86_64 (`-O3`, one message with a text in it, whose
  whole read is counted), in bytes over `core`'s check alone and in instructions by the length of the text:

  | form | bytes | 5 | 8 | 12 | 17 | 32 | 40 |
  |---|---:|---:|---:|---:|---:|---:|---:|
  | `core`'s check alone | 0 | 408 | 423 | 443 | 468 | 470 | 437 |
  | as first written | 251 | 349 | 367 | 367 | 372 | 369 | 380 |
  | words, then `core` for the rest | 29 | 410 | 358 | 412 | 380 | 376 | 382 |
  | words, then bytes | 59 | 372 | 354 | 375 | 366 | 372 | 378 |
  | one loop that asks for a word at each byte | 82 | 404 | 362 | 406 | 384 | 395 | 406 |

  The fourth keeps what the check was written for at every length, for the bytes of one loop more than the third, which
  gives it up where the length is no multiple of a word. No build is asked which it wants.
- **Not taken: `<[u8]>::is_ascii` before `from_utf8`.** What it does with a text shorter than its widest step is each
  Rust release's own, and a build that pins an older one reads the rest of the text byte by byte again.
